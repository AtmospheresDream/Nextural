use crate::files::{open_plain, real_dir, write_atomic};
use crate::games;
use crate::host::Start;
use crate::install::{install, install_scripts, only_built};
use crate::system::own_group;
use crate::watch::{self, LoaderLogs, ORDERS};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::env;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const SKILLS: [&str; 7] = [
    "visitor",
    "pushover",
    "warrior",
    "dominator",
    "subjugator",
    "maxed",
    "not_that_maxed",
];
const UNSET: [&str; 12] = [
    "QUARRY_PLAY",
    "QUARRY_WIN32",
    "QUARRY_X11",
    "QUARRY_ATTACHED",
    "SESSION_MANAGER",
    "DESKTOP_AUTOSTART_ID",
    "SteamAppId",
    "SteamGameId",
    "SteamOverlayGameId",
    "SteamClientLaunch",
    "SteamEnv",
    "LD_PRELOAD",
];
const READ_MAX: u64 = 1 << 20;
const PARTING: &str = "shutdown";

pub fn skill(name: &str) -> Option<usize> {
    let n = SKILLS.iter().position(|s| *s == name)?;
    Some(if n == 6 { 7 } else { n })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub at: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
}

pub enum Plan<'a> {
    Tool {
        map: &'a str,
        skill: usize,
        seconds: u64,
        shots: u64,
        route: u64,
        limit: u64,
    },
    Take {
        map: &'a str,
        skill: usize,
        seconds: u64,
        route: u64,
        film: bool,
        limit: u64,
    },
    Author {
        map: &'a str,
        skill: usize,
        place: Option<Place>,
        endless: bool,
        film: bool,
    },
}

fn filmed(film: bool) -> &'static str {
    if film { "film = 1\n" } else { "" }
}

impl Plan<'_> {
    pub fn text(&self) -> String {
        match self {
            Plan::Tool {
                map,
                skill,
                seconds,
                shots,
                route,
                ..
            } => format!(
                "map = {map}\nskill = {skill}\nseconds = {seconds}\nshots = {shots}\nroute = {route}\n"
            ),
            Plan::Take {
                map,
                skill,
                seconds,
                route,
                film,
                ..
            } => format!(
                "map = {map}\nskill = {skill}\nseconds = {seconds}\nroute = {route}\nhold = 1\n{}",
                filmed(*film)
            ),
            Plan::Author {
                map,
                skill,
                place,
                endless,
                film,
            } => {
                let mut text = format!("map = {map}\nskill = {skill}\nplay = 1\n{}", filmed(*film));
                if *endless {
                    text.push_str("keep = 200\n");
                }
                if let Some(Place { at, yaw, pitch }) = place {
                    let [x, y, z] = at;
                    let _ = write!(
                        text,
                        "at = {x:.3} {y:.3} {z:.3}\nview = {yaw:.3} {pitch:.3}\n"
                    );
                }
                text
            }
        }
    }
}

pub fn needed(
    id: &str,
    requires: impl Fn(&str) -> Result<Vec<String>, String>,
) -> Result<Vec<String>, String> {
    let mut found = BTreeSet::new();
    let mut open = vec![id.to_owned()];
    while let Some(id) = open.pop() {
        open.extend(requires(&id)?.into_iter().filter(|r| !found.contains(r)));
        found.insert(id);
    }
    Ok(found.into_iter().collect())
}

#[derive(Clone)]
pub struct Folder {
    pub game: PathBuf,
    pub mods: PathBuf,
    pub work: PathBuf,
    note: PathBuf,
}

impl Folder {
    pub fn open(game: &Path, work: &Path) -> Result<Self, String> {
        let game = games::folder(game)?;
        let mods = game.join("mods");
        if !real_dir(&mods) {
            return Err("No mods folder found. Run the Nextural installer to create it.".into());
        }
        let note = watch::note(work, &mods)?;
        Ok(Self {
            game,
            mods,
            work: work.to_owned(),
            note,
        })
    }

    pub fn recover(&self) -> Result<Option<String>, String> {
        watch::recover(&self.mods, &self.note)
    }

    pub fn requires(&self, id: &str) -> Result<Vec<String>, String> {
        let text = crate::files::read_plain(&self.mods.join(id).join("mod.txt"), 65536)
            .ok_or_else(|| format!("{id} is not installed."))?;
        Ok(nxparse::mods::summary(id, &text)?.requires)
    }

    pub fn install(&self, from: &Path, id: &str) -> Result<Vec<String>, String> {
        let ready = only_built(from, id)?;
        install(from, id, &self.mods, &self.work, Some(&ready.manifest))?;
        Ok(ready.left_out)
    }

    pub fn play(&self, start: &Start, id: &str, plan: &Plan) -> Result<Run, String> {
        self.start(start, &needed(id, |id| self.requires(id))?, plan)
    }

    pub fn start(&self, start: &Start, enabled: &[String], plan: &Plan) -> Result<Run, String> {
        let _ = self.recover();
        if watch::game_open(&self.game) {
            return Err(
                "The game is already open from this folder. Close it, then run again.".into(),
            );
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let limit = match plan {
            Plan::Tool { limit, .. } | Plan::Take { limit, .. } => Some(*limit),
            Plan::Author { .. } => None,
        };
        let job = json!({
            "game": self.game.display().to_string(),
            "note": self.note.display().to_string(),
            "run": format!("{}-{now}", std::process::id()),
            "limit": limit,
            "ask": limit.is_none(),
            "mods": enabled,
            "active": format!("format = 1\nenabled = {}\n", enabled.join(", ")),
            "plan": plan.text(),
            "command": start.command,
            "set": start.set,
            "unset": UNSET,
        });
        Run::new(&job, &self.mods)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub ended: String,
    pub seconds: u64,
    pub output: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Log(String),
    Playing(String),
    Standing([f32; 3]),
    StartPoint(String),
    ScriptError {
        id: String,
        file: String,
        line: u32,
        message: String,
    },
    ScriptsRead(u32),
    ScriptsKept(String),
    Ended(Result<Answer, String>),
}

pub fn read_line(line: &str) -> Option<Event> {
    if let Some(error) = line.strip_prefix("script error: ") {
        let (id, rest) = error.split_once(' ')?;
        let (place, message) = rest.split_once(": ")?;
        let (file, number) = place.rsplit_once(':')?;
        return Some(Event::ScriptError {
            id: id.to_owned(),
            file: file.to_owned(),
            line: number.parse().ok()?,
            message: message.to_owned(),
        });
    }
    let told = line.strip_prefix("test run: ")?;
    if let Some(map) = told.strip_prefix("playing ") {
        return Some(Event::Playing(map.to_owned()));
    }
    if let Some(at) = told.strip_prefix("standing at ") {
        let mut at = at.split(' ').map_while(|n| n.parse().ok());
        return Some(Event::Standing([at.next()?, at.next()?, at.next()?]));
    }
    if let Some(why) = told.strip_prefix("start point of the map: ") {
        return Some(Event::StartPoint(why.to_owned()));
    }
    if let Some(why) = told.strip_prefix("scripts not read again: ") {
        return Some(Event::ScriptsKept(why.to_owned()));
    }
    let errors = told.strip_prefix("scripts read again, errors ")?;
    Some(Event::ScriptsRead(errors.parse().ok()?))
}

#[derive(Default)]
struct Follow {
    file: Option<File>,
    rest: Vec<u8>,
}

impl Follow {
    fn lines(&mut self, log: &Path) -> Vec<String> {
        if self.file.is_none() {
            self.file = open_plain(log);
        }
        if let Some(file) = &mut self.file {
            let _ = file.take(READ_MAX).read_to_end(&mut self.rest);
        }
        let whole = self
            .rest
            .iter()
            .rposition(|b| *b == b'\n')
            .map_or(0, |n| n + 1);
        let lines: Vec<u8> = self.rest.drain(..whole).collect();
        String::from_utf8_lossy(&lines)
            .lines()
            .map(|l| {
                l.chars()
                    .filter(|c| *c == '\t' || !c.is_control())
                    .collect()
            })
            .collect()
    }
}

pub struct Run {
    order: Option<ChildStdin>,
    child: Child,
    answers: Receiver<String>,
    mods: PathBuf,
    logs: LoaderLogs,
    log: Follow,
    ended: Option<Result<Answer, String>>,
    told: bool,
    parted: bool,
    author: bool,
}

impl Run {
    fn new(job: &Value, mods: &Path) -> Result<Self, String> {
        let logs = LoaderLogs::before(mods);
        let me = env::current_exe().map_err(|e| format!("Cannot find this program: {e}"))?;
        let mut watcher = Command::new(me);
        watcher
            .arg("--watch")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        let mut child = own_group(&mut watcher)
            .spawn()
            .map_err(|e| format!("Cannot start the watcher: {e}"))?;
        let mut order = child.stdin.take().ok_or("The watcher has no input.")?;
        let out = child.stdout.take().ok_or("The watcher has no output.")?;
        let sent = writeln!(order, "{job}");
        let (send, answers) = channel();
        let run = Self {
            order: Some(order),
            child,
            answers,
            mods: mods.to_owned(),
            logs,
            log: Follow::default(),
            ended: None,
            told: false,
            parted: false,
            author: job.get("ask") == Some(&json!(true)),
        };
        sent.map_err(|e| format!("The watcher stopped: {e}"))?;
        std::thread::spawn(move || {
            let mut line = String::new();
            let _ = BufReader::new(out).read_line(&mut line);
            let _ = send.send(line);
        });
        Ok(run)
    }

    pub fn wait(&mut self, time: Duration) -> Option<&Result<Answer, String>> {
        if self.ended.is_none() {
            self.ended = match self.answers.recv_timeout(time) {
                Ok(line) => Some(answer(&line)),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => Some(answer("")),
            };
        }
        self.ended.as_ref()
    }

    pub fn loader_log(&self) -> Option<&'static str> {
        self.logs.current(&self.mods)
    }

    pub fn events(&mut self) -> Vec<Event> {
        let over = self.wait(Duration::ZERO).is_some();
        let mut found = Vec::new();
        if self.told {
            return found;
        }
        let lines = self
            .loader_log()
            .map(|name| self.log.lines(&self.mods.join(name)));
        for line in lines.into_iter().flatten() {
            let more = read_line(&line);
            self.parted |= line == PARTING;
            found.push(Event::Log(line));
            found.extend(more);
        }
        if over {
            self.told = true;
            if self.author {
                self.part();
            }
            let mut end = self.ended.clone();
            if let Some(Ok(answer)) = &mut end
                && answer.ended == "closed"
                && self.author
                && !self.parted
            {
                answer.ended = "crashed".into();
            }
            found.extend(end.map(Event::Ended));
        }
        found
    }

    pub fn read_scripts(&self, from: &Path, id: &str) -> Result<usize, String> {
        let changed = install_scripts(from, id, &self.mods)?;
        write_atomic(&self.mods.join(ORDERS), b"scripts\n")
            .map_err(|e| format!("Cannot ask the game to read the scripts again: {e}"))?;
        Ok(changed)
    }

    pub fn stop(&mut self) {
        if let Some(order) = &mut self.order {
            let _ = writeln!(order, "stop");
        }
    }

    fn part(&mut self) {
        drop(self.order.take());
        let _ = self.child.wait();
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        self.part();
    }
}

fn answer(line: &str) -> Result<Answer, String> {
    let answer: Value = serde_json::from_str(line)
        .map_err(|_| "The watcher ended without an answer. The game was stopped.")?;
    if let Some(e) = answer.get("error").and_then(Value::as_str) {
        return Err(e.to_owned());
    }
    let text = |name: &str| {
        answer
            .get(name)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    Ok(Answer {
        ended: text("ended"),
        seconds: answer
            .get("seconds")
            .and_then(Value::as_u64)
            .unwrap_or_default(),
        output: text("output"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::bench;

    #[test]
    fn plans_are_written_as_the_loader_reads_them() {
        let tool = Plan::Tool {
            map: "demo__yard",
            skill: 2,
            seconds: 6,
            shots: 1,
            route: 0,
            limit: 60,
        };
        assert_eq!(
            tool.text(),
            "map = demo__yard\nskill = 2\nseconds = 6\nshots = 1\nroute = 0\n"
        );
        let take = Plan::Take {
            map: "demo__yard",
            skill: 2,
            seconds: 600,
            route: 9,
            film: true,
            limit: 780,
        };
        assert_eq!(
            take.text(),
            "map = demo__yard\nskill = 2\nseconds = 600\nroute = 9\nhold = 1\nfilm = 1\n"
        );
        let mut author = Plan::Author {
            map: "demo__yard",
            skill: 7,
            place: None,
            endless: false,
            film: false,
        };
        assert_eq!(author.text(), "map = demo__yard\nskill = 7\nplay = 1\n");
        if let Plan::Author { place, endless, .. } = &mut author {
            *endless = true;
            *place = Some(Place {
                at: [1.0, -2.5, 3e5],
                yaw: 90.0,
                pitch: -10.25,
            });
        }
        assert!(author.text().ends_with(
            "play = 1\nkeep = 200\nat = 1.000 -2.500 300000.000\nview = 90.000 -10.250\n"
        ));
        assert_eq!(
            (skill("visitor"), skill("not_that_maxed")),
            (Some(0), Some(7))
        );
        assert_eq!(skill("god"), None);
    }

    #[test]
    fn a_log_that_grows_is_read_once_line_by_line() {
        let root = bench("follow");
        let log = root.0.join(watch::LOG);
        let mut follow = Follow::default();
        assert!(follow.lines(&log).is_empty());
        let Ok(mut file) = File::create(&log) else {
            unreachable!("the log")
        };
        assert!(file.write_all(b"one\ntest run: play").is_ok());
        assert_eq!(follow.lines(&log), ["one"]);
        assert!(follow.lines(&log).is_empty());
        assert!(file.write_all(b"ing demo__yard\n\x1b[31mred\r\n").is_ok());
        assert_eq!(
            follow.lines(&log),
            ["test run: playing demo__yard", "[31mred"]
        );
    }

    #[test]
    fn lines_of_the_loader_are_understood() {
        let error = |file: &str, line, message: &str| {
            Some(Event::ScriptError {
                id: "demo".into(),
                file: file.into(),
                line,
                message: message.into(),
            })
        };
        for (line, wanted) in [
            (
                "test run: playing demo__yard",
                Some(Event::Playing("demo__yard".into())),
            ),
            (
                "test run: standing at 1.5 -20.0 300.0",
                Some(Event::Standing([1.5, -20.0, 300.0])),
            ),
            ("test run: standing at here", None),
            (
                "test run: start point of the map: no floor below 1 2 3",
                Some(Event::StartPoint("no floor below 1 2 3".into())),
            ),
            (
                "test run: scripts read again, errors 2",
                Some(Event::ScriptsRead(2)),
            ),
            (
                "test run: scripts not read again: a session is open",
                Some(Event::ScriptsKept("a session is open".into())),
            ),
            (
                "script error: demo scripts/main.luau:12: attempt to index nil: x",
                error("scripts/main.luau", 12, "attempt to index nil: x"),
            ),
            ("script error: demo what", None),
            ("mod demo: playing", None),
        ] {
            assert_eq!(read_line(line), wanted, "{line}");
        }
    }
}
