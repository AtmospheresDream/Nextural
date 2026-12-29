use super::{Part, story};
use crate::code;
use crate::code::helper::with_line;
use crate::commands::Do;
use crate::desk::{Desk, Page, Pane};
use crate::doc::{Snapshot, disk, manifest};
use crate::files::{Ask, Files};
use crate::look::Theme;
use crate::make::{self, Fault, Light, Shelf, Which};
use crate::plan::near;
use crate::settings;
use crate::testbed;
use crate::ui::Ui;
use crate::view::skins::Skins;
use crate::window::{Waker, Want, clock};
use nxrun::{Event, Folder, Host, Place, Plan, Run, Start};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

pub const LEVELS: [&str; 7] = [
    "Visitor",
    "Pushover",
    "Warrior",
    "Dominator",
    "Subjugator",
    "Maxed",
    "Not That Maxed",
];
type Gift = (&'static str, &'static [&'static str]);

pub const GIFTS: [Gift; 4] = [
    (
        "Weapons",
        &[
            "gun_pistol",
            "gun_shotgun",
            "gun_subgun",
            "gun_remote",
            "gun_launcher",
            "gun_flame",
            "gun_bloop",
            "ammo_pistol",
            "ammo_shell3",
            "ammo_mach",
            "ammo_remote",
            "ammo_grenadebox",
            "ammo_flame",
            "ammo_tripmine",
            "ammo_bloop",
        ],
    ),
    ("Armour", &["armor_high"]),
    ("Keys", &["item_redkey", "item_bluekey", "item_greenkey"]),
    ("Endless health", &[]),
];
const ENDLESS: usize = GIFTS.len() - 1;
const GIVES: &str = "quarry_gifts";
const POLL: Duration = Duration::from_millis(30);
const LOOK: Duration = Duration::from_millis(700);
const LINES: usize = 4000;
const TAIL: u64 = 1 << 20;
const OLD: &str = "The Nextural in the game folder is older than this editor and cannot start a map at the camera. Install the newest one.";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum State {
    #[default]
    Rest,
    Makes,
    Plays,
}

pub struct Shared {
    pub level: usize,
    pub gifts: [bool; GIFTS.len()],
    pub state: State,
    pub errors: Vec<(String, usize, String)>,
    pub played: bool,
    pub failed: bool,
    pub part: Option<(String, f32)>,
    pub game: Option<PathBuf>,
}

impl Default for Shared {
    fn default() -> Self {
        Shared {
            level: 2,
            gifts: [false; GIFTS.len()],
            state: State::Rest,
            errors: vec![],
            played: false,
            failed: false,
            part: None,
            game: None,
        }
    }
}

pub fn misses(desk: &Desk) -> Option<&'static str> {
    let plan = desk.doc.kept();
    if near::rooms(desk.doc.plan()).is_empty() && desk.theme != Theme::Classic {
        Some("no room yet")
    } else if plan.pointer("/start/at").is_none() {
        Some("no player start yet")
    } else if !plan.get("exit").is_some_and(serde_json::Value::is_object) {
        Some("no exit yet")
    } else {
        None
    }
}

enum Told {
    Copies(f32),
    Part(String, f32),
    Starts(&'static str),
    Run(Event),
    Failed(Vec<Fault>),
    Script(String),
}

struct Job {
    from: Snapshot,
    which: Which,
    chosen: Option<String>,
    game: PathBuf,
    skill: usize,
    place: Option<Place>,
    endless: bool,
    before: Option<JoinHandle<()>>,
    stop: Arc<AtomicBool>,
    tell: Sender<Told>,
}

pub fn helper(name: &str, game: Option<&Path>) -> Option<PathBuf> {
    let name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let own = std::env::current_exe().ok();
    let beside = own.as_deref().and_then(Path::parent).map(Path::to_path_buf);
    let installed = if cfg!(windows) {
        game.map(|g| g.join("nextural"))
    } else {
        settings::data().parent().map(|d| d.join("nextural"))
    };
    let all = [beside, installed].into_iter().flatten();
    all.map(|dir| dir.join(&name)).find(|p| p.is_file())
}

pub fn runs() -> PathBuf {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
    let shared = home.map(|h| PathBuf::from(h).join("nextural-mods"));
    shared
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| settings::data().join("runs"))
}

pub fn starts(folder: &Folder) -> Result<Vec<Start>, String> {
    let foehn = helper("foehn", Some(&folder.game)).filter(|_| cfg!(not(windows)));
    let own = Host {
        foehn,
        ..Host::default()
    };
    let mut out = own
        .starts(&folder.game, &folder.work, false)
        .unwrap_or_default();
    match Host::default().starts(&folder.game, &folder.work, false) {
        Ok(more) => {
            let new = |s: &Start| !out.iter().any(|o| o.name == s.name);
            let more: Vec<Start> = more.into_iter().filter(new).collect();
            out.extend(more);
        }
        Err(why) if out.is_empty() => return Err(why),
        Err(_) => {}
    }
    Ok(out)
}

fn is_taken(folder: &Folder, id: &str) -> bool {
    let mark = nxrun::install::record(&folder.work, id);
    let ours = std::fs::read_to_string(mark).is_ok_and(|m| m == folder.mods.display().to_string());
    folder.mods.join(id).exists() && !ours
}

pub fn free_id(folder: &Folder, id: &str) -> String {
    let short: String = id.chars().take(26).collect();
    let short = short.trim_end_matches('_');
    let more = (2..10).map(|n| format!("try{n}_{short}"));
    let mut all = [id.to_owned(), format!("try_{short}")]
        .into_iter()
        .chain(more);
    all.find(|id| !is_taken(folder, id))
        .unwrap_or_else(|| id.into())
}

type Stamps = Vec<(PathBuf, Option<SystemTime>, u64)>;

fn stamps(dir: &Path, out: &mut Stamps) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        match entry.metadata() {
            Ok(meta) if meta.is_dir() => stamps(&entry.path(), out),
            Ok(meta) => out.push((entry.path(), meta.modified().ok(), meta.len())),
            Err(_) => {}
        }
    }
}

fn scripts(folder: &Path) -> Stamps {
    let mut out = vec![];
    stamps(&folder.join("scripts"), &mut out);
    out.sort();
    out
}

impl Job {
    fn say(&self, told: Told) {
        let _ = self.tell.send(told);
        Waker.wake();
    }

    fn go(mut self) {
        if let Err(faults) = self.play() {
            self.say(Told::Failed(faults));
        }
    }

    fn play(&mut self) -> Result<(), Vec<Fault>> {
        let all = |words: String| vec![Fault::new(None, words)];
        let copies = |part| self.say(Told::Copies(part));
        let game = testbed::ready(&self.game, &copies).map_err(all)?;
        let folder = Folder::open(&game, &runs()).map_err(all)?;
        let starts = starts(&folder).map_err(all)?;
        let id = free_id(&folder, &self.from.id);
        let tell = |what: &str, part: f32| {
            self.say(Told::Part(what.into(), part));
            !self.stop.load(Ordering::Relaxed)
        };
        let made =
            Shelf::default().whole_mod(&self.from, &self.which, Light::Draft, Some(&id), &tell)?;
        if let Some(before) = self.before.take() {
            let _ = before.join();
        }
        if self.stop.load(Ordering::Relaxed) {
            return Err(all(make::STOPPED.into()));
        }
        let _ = folder.recover();
        folder.install(&made.folder, &id).map_err(all)?;
        testbed::bring(&self.game, &folder, &made.folder, &id).map_err(all)?;
        let map = match &self.which {
            Which::All => made.maps.first(),
            Which::One(file) => made
                .maps
                .iter()
                .filter(|m| m.file == *file)
                .min_by_key(|m| self.chosen.as_ref() != Some(&m.id)),
        };
        let map = map.map_or("", |m| m.id.as_str());
        let map = format!("{id}__{map}");
        let plan = Plan::Author {
            map: &map,
            skill: self.skill,
            place: self.place,
            endless: self.endless,
            film: false,
        };
        for (i, start) in starts.iter().enumerate() {
            self.say(Told::Starts(start.name));
            let run = folder.play(start, &id, &plan).map_err(all)?;
            if self.follow(run, &id, &folder.mods, i + 1 < starts.len()) {
                break;
            }
        }
        Ok(())
    }

    fn follow(&self, mut run: Run, id: &str, mods: &Path, more: bool) -> bool {
        let mut tail = Tail {
            path: mods.join(id).join("log.txt"),
            at: 0,
            rest: vec![],
        };
        let (mut begun, mut stopped) = (false, false);
        let mut known = scripts(&self.from.folder);
        let mut look = Instant::now() + LOOK;
        loop {
            for event in run.events() {
                begun |= matches!(event, Event::Log(_));
                let ended = matches!(event, Event::Ended(_));
                if ended && !begun && !stopped && more {
                    return false;
                }
                if ended {
                    tail.read()
                        .into_iter()
                        .for_each(|l| self.say(Told::Script(l)));
                }
                self.say(Told::Run(event));
                if ended {
                    return true;
                }
            }
            if !stopped && self.stop.load(Ordering::Relaxed) {
                stopped = true;
                run.stop();
            }
            if look <= Instant::now() && begun && !stopped {
                look = Instant::now() + LOOK;
                tail.read()
                    .into_iter()
                    .for_each(|l| self.say(Told::Script(l)));
                let now = scripts(&self.from.folder);
                if now != known {
                    known = now;
                    if let Err(why) = run.read_scripts(&self.from.folder, id) {
                        self.say(Told::Run(Event::ScriptsKept(why)));
                    }
                }
            }
            std::thread::sleep(POLL);
        }
    }
}

struct Now {
    stop: Arc<AtomicBool>,
    told: Receiver<Told>,
    thread: Option<JoinHandle<()>>,
    camera: bool,
    placed: bool,
    endless: bool,
    off: Option<String>,
    playing: Option<String>,
    title: String,
}

#[derive(Default)]
pub struct Play {
    now: Option<Now>,
}

struct Tail {
    path: PathBuf,
    at: u64,
    rest: Vec<u8>,
}

impl Tail {
    fn read(&mut self) -> Vec<String> {
        let Ok(mut file) = std::fs::File::open(&self.path) else {
            return vec![];
        };
        if file.metadata().is_ok_and(|m| m.len() < self.at) {
            self.at = 0;
            self.rest.clear();
        }
        let read = file
            .seek(SeekFrom::Start(self.at))
            .and_then(|_| file.take(TAIL).read_to_end(&mut self.rest));
        self.at += read.unwrap_or(0) as u64;
        let end = self
            .rest
            .iter()
            .rposition(|b| *b == b'\n')
            .map_or(0, |i| i + 1);
        let whole: Vec<u8> = self.rest.drain(..end).collect();
        let whole = String::from_utf8_lossy(&whole);
        whole.lines().map(|l| l.replace('\t', "  ")).collect()
    }
}

fn quiet(line: &str) -> bool {
    line.starts_with("script error: ")
        || line.contains(": script error in ")
        || line.starts_with("entry ") && line.ends_with(" verified")
        || line.contains(": hook ") && line.ends_with(" installed")
}

fn time(seconds: u64) -> String {
    match (seconds / 60, seconds % 60) {
        (0, s) => format!("{s} s"),
        (m, s) => format!("{m} min {s} s"),
    }
}

const MORTAL: &str = ". Endless health needs a newer Nextural in the game";
const CUT: &str = "The script took too long and was cut short. A busy computer can do that too.";

fn is_cut(message: &str) -> bool {
    message == "(no message)" || message.ends_with("CPU budget exceeded")
}

fn switched_off(line: &str) -> Option<String> {
    let why = line.split_once(": script stopped (")?.1.split(')').next()?;
    Some(match why {
        "CPU budget" => "The game switched off all scripts of this mod because they took too long. A busy computer can do that too. Start the test again.".into(),
        why => format!("The game switched off all scripts of this mod: {why}. The log says more."),
    })
}

fn from_camera(desk: &Desk) -> Place {
    let [x, y, z] = desk.space.at.map(|v| v as f32);
    Place {
        at: [x, y, z],
        yaw: (360.0 - desk.space.yaw).rem_euclid(360.0) as f32,
        pitch: desk.space.pitch as f32,
    }
}

fn give(from: &mut Snapshot, on: [bool; GIFTS.len()]) -> Result<(), String> {
    let all = GIFTS.iter().zip(on).filter(|g| g.1).flat_map(|g| g.0.1);
    let all: Vec<String> = all.map(|name| format!("\"{name}\"")).collect();
    if all.is_empty() {
        return Ok(());
    }
    let script = include_str!("../../starts/gifts.luau").replace("GIFTS", &all.join(", "));
    let own = format!("scripts/{GIVES}.luau");
    let main = from.manifest.script.clone();
    if main.is_empty() {
        let text = manifest::set(&from.about()?, "", "script", &own);
        from.put(disk::MANIFEST, &text);
    } else if let Some(text) = from.text(&main)? {
        let line = format!("require(\"{GIVES}\")");
        let text = with_line(&text, GIVES);
        from.put(
            &main,
            &text.replacen(&format!("{line}\n"), &format!("{line} "), 1),
        );
    }
    from.put(&own, &script);
    Ok(())
}

impl Now {
    fn stops(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn playing_title(&self, desk: &mut Desk, map: &str) {
        if self.off.is_some() {
            return;
        }
        let id = map.split_once("__").map_or("", |m| m.1);
        let row = desk.doc.manifest().maps.iter().find(|m| m.id == id);
        let name = row.map_or(&self.title, |m| &m.title);
        let mortal = if self.endless { MORTAL } else { "" };
        let mut words = format!("Playing {name}, {}{mortal}", desk.log.level);
        if desk.theme != Theme::Classic && !desk.tour.on() {
            words += ". Alt+F4 in the game brings you back here.";
        }
        desk.say(&words);
    }
}

impl Play {
    fn stop(&mut self) -> Option<JoinHandle<()>> {
        let now = self.now.as_mut()?;
        now.stop.store(true, Ordering::Relaxed);
        now.thread.take()
    }

    fn start(&mut self, which: Which, camera: bool, desk: &mut Desk) {
        if which == Which::All && desk.doc.maps().all(|(map, _)| map.id.is_empty()) {
            desk.say("This mod has no maps to play.");
            return;
        }
        let Some(game) = desk.game.clone() else {
            desk.say("Zortch was not found. Choose the folder where it is installed.");
            desk.order(Do::Game);
            return;
        };
        if desk.campaign.films {
            desk.say("The film is being made with the game. Stop that first.");
            return;
        }
        let shown = matches!(&which, Which::One(file) if desk.doc.map() == Some(file));
        if let Some(lacks) = misses(desk).filter(|_| shown) {
            desk.say(&format!(
                "This map has {lacks}. The list below puts one in."
            ));
            desk.pane = Some(Pane::Problems);
            return;
        }
        code::fresh(desk);
        let Some(mut from) = desk.doc.snapshot() else {
            return;
        };
        if let Err(why) = give(&mut from, desk.play.gifts) {
            desk.say(&why);
            return;
        }
        let chosen = match &which {
            Which::One(file) => chosen_map(desk, file),
            Which::All => None,
        };
        if camera && let Some(map) = chosen {
            from.leave_out(&story::file(&map.id));
        }
        let title = match &which {
            Which::All => from.title.clone(),
            Which::One(file) => title_of(desk, file),
        };
        let before = self.stop();
        let (tell, told) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let job = Job {
            from,
            chosen: chosen.map(|m| m.id.clone()),
            which,
            game,
            skill: nxrun::skill(&LEVELS[desk.play.level].to_lowercase().replace(' ', "_"))
                .unwrap_or(2),
            place: camera.then(|| from_camera(desk)),
            endless: desk.play.gifts[ENDLESS],
            before,
            stop: stop.clone(),
            tell,
        };
        let thread = std::thread::Builder::new().name("play".into());
        self.now = Some(Now {
            stop,
            told,
            thread: thread.spawn(move || job.go()).ok(),
            camera,
            placed: false,
            endless: desk.play.gifts[ENDLESS],
            playing: None,
            off: None,
            title: title.clone(),
        });
        desk.play.state = State::Makes;
        desk.play.played = false;
        desk.play.failed = false;
        desk.play.part = Some((format!("Building {title}"), 0.0));
        desk.play.errors.clear();
        let run = format!("Run of {title}, {}", clock());
        desk.log.begin(run, LEVELS[desk.play.level].into());
        desk.say(&format!("Building {title}"));
    }

    fn hears(&mut self, told: Told, desk: &mut Desk) {
        let Some(now) = &mut self.now else {
            return;
        };
        let title = now.title.clone();
        let event = match told {
            Told::Copies(part) => {
                let words = "Copying Zortch for tests. Only this once.";
                desk.play.part = Some((words.into(), part));
                desk.say(&format!(
                    "Copying Zortch for tests, only this once, {:.0} %",
                    part * 100.0
                ));
                return;
            }
            Told::Part(what, part) => {
                desk.play.part = Some((format!("Building {what}"), part));
                desk.say(&format!("Building {what}, {:.0} %", part * 100.0));
                return;
            }
            Told::Starts(name) => {
                desk.play.state = State::Plays;
                desk.play.part = Some(("The game starts".into(), 1.0));
                desk.log.lines.push(format!("started with {name}"));
                desk.say("The game starts");
                return;
            }
            Told::Failed(faults) => {
                desk.play.state = State::Rest;
                desk.play.part = None;
                if faults.iter().all(|f| f.words == make::STOPPED) {
                    desk.say("Stopped");
                    return;
                }
                for fault in &faults {
                    let at = fault
                        .file
                        .as_deref()
                        .map(|f| format!("{}: ", title_of(desk, f)));
                    let line = format!("{}{}", at.unwrap_or_default(), fault.words);
                    desk.log.lines.extend(line.lines().map(str::to_owned));
                }
                desk.say(&desk.log.lines.last().cloned().unwrap_or_default());
                shows_log(desk);
                return;
            }
            Told::Script(line) => {
                let own = crate::code::state::has_own_helper(desk);
                if own || !line.contains("] error: scripts/map.luau:") {
                    desk.log.add(line, LINES);
                }
                return;
            }
            Told::Run(event) => event,
        };
        match event {
            Event::Log(line) => {
                if let Some(map) = line.strip_prefix("map.load_end map=")
                    && let Some((owner, id)) = map.split_once("__")
                    && now.playing.as_deref() == Some(owner)
                    && desk.doc.maps().any(|(row, _)| row.id == id)
                {
                    now.playing_title(desk, map);
                }
                if let Some(why) = switched_off(&line) {
                    desk.say(&why);
                    now.off = Some(why);
                }
                if line.starts_with("test run: health is filled up") {
                    now.endless = false;
                }
                if !quiet(&line) && desk.log.lines.len() < LINES {
                    desk.log.lines.push(line);
                }
            }
            Event::Playing(map) => {
                desk.play.played = true;
                desk.play.part = None;
                now.playing = map.split_once("__").map(|m| m.0.to_owned());
                now.playing_title(desk, &map);
            }
            Event::Standing(_) => now.placed = true,
            Event::StartPoint(why) => {
                now.placed = true;
                if now.camera {
                    desk.say(&format!("You begin at the start of the map: {why}"));
                }
            }
            Event::ScriptError {
                file,
                line,
                message,
                ..
            } => {
                let cut = is_cut(&message);
                let message = if cut { CUT.into() } else { message };
                desk.say(&match line {
                    0 => format!("{file}: {message}"),
                    line => format!("{file}, line {line}: {message}"),
                });
                desk.play.errors.push((file, line as usize, message));
            }
            Event::ScriptsRead(errors) => {
                if errors == 0 {
                    now.off = None;
                    desk.play.errors.clear();
                    desk.say("The game has read the scripts again");
                }
            }
            Event::ScriptsKept(why) => desk.say(&format!("The scripts were not read again: {why}")),
            Event::Ended(end) => {
                desk.play.state = State::Rest;
                desk.play.part = None;
                let begun = desk
                    .log
                    .lines
                    .iter()
                    .any(|l| l.starts_with("test run: playing"));
                match end {
                    Err(why) => {
                        desk.log.lines.push(why.clone());
                        desk.say(&why);
                        shows_log(desk);
                    }
                    Ok(answer) if answer.ended != "crashed" && !begun && now.stops() => {
                        desk.say("Stopped");
                    }
                    Ok(answer) if answer.ended == "crashed" || !begun => {
                        let after = time(answer.seconds);
                        let output = answer.output.lines().map(str::to_owned);
                        desk.log.lines.extend(output);
                        let log = if desk.tour.on() {
                            "F8 shows the log."
                        } else {
                            "The log is open below."
                        };
                        desk.say(&if begun {
                            format!("The game crashed after {after}. {log}")
                        } else {
                            format!("The game ended after {after}, before {title} began. {log}")
                        });
                        shows_log(desk);
                    }
                    Ok(_) if now.camera && !now.placed => desk.say(OLD),
                    Ok(answer) => {
                        let off = now.off.take().map(|why| format!(". {why}"));
                        let long = time(answer.seconds);
                        desk.say(&format!("Played for {long}{}", off.unwrap_or_default()));
                    }
                }
            }
        }
    }
}

fn shows_log(desk: &mut Desk) {
    desk.play.failed = true;
    if !desk.tour.on() {
        desk.pane = Some(Pane::Log);
    }
}

fn chosen_map<'a>(desk: &'a Desk, file: &str) -> Option<&'a crate::doc::manifest::MapRow> {
    if desk.page == Page::Map && desk.doc.map() == Some(file) {
        return desk.doc.map_row();
    }
    let row = desk
        .doc
        .row_index(file, desk.campaign.chosen_id.as_deref())?;
    desk.doc.manifest().maps.get(row)
}

fn title_of(desk: &Desk, file: &str) -> String {
    chosen_map(desk, file).map_or(file.to_owned(), |m| m.title.clone())
}

impl Part for Play {
    fn tick(&mut self, _: &mut Ui, desk: &mut Desk, files: &mut Files) {
        if let Some(Some(path)) = files.take("game.folder") {
            let found = nxrun::games::near(&path);
            desk.first.no_game = found.as_ref().err().cloned().unwrap_or_default();
            match found {
                Ok(game) => {
                    desk.say("Zortch is there. The walls get their pictures now, and Play works.");
                    desk.play.game = Some(game.clone());
                    desk.game = Some(game);
                    desk.skins = Skins::default();
                }
                Err(why) => desk.fails(&why),
            }
        }
        let told: Vec<Told> = self
            .now
            .iter()
            .flat_map(|now| now.told.try_iter())
            .collect();
        for one in told {
            self.hears(one, desk);
        }
    }

    fn order(&mut self, id: Do, _: &mut Ui, desk: &mut Desk, files: &mut Files) -> bool {
        if id == Do::Game {
            files.ask(Ask {
                name: "game.folder",
                title: "Folder of Zortch",
                want: Want::Folder,
                kinds: &[],
                ending: "",
                folder: desk.game.clone().unwrap_or_default(),
                file: String::new(),
            });
            return true;
        }
        if desk.sample {
            return false;
        }
        let chosen = match desk.page {
            Page::Map => None,
            _ => desk.campaign.chosen.clone(),
        };
        let file = chosen.or(desk.doc.map().map(str::to_owned));
        match (id, file) {
            (Do::Play, Some(file)) => {
                let start = std::mem::take(&mut desk.tour.plays) || desk.tour.on();
                let camera = desk.page == Page::Map && !start;
                self.start(Which::One(file), camera, desk);
            }
            (Do::PlayStart, Some(file)) => self.start(Which::One(file), false, desk),
            (Do::PlayCampaign, _) => self.start(Which::All, false, desk),
            (Do::StopPlay, _) => {
                if let Some(now) = &self.now {
                    now.stop.store(true, Ordering::Relaxed);
                    if let Some(part) = &mut desk.play.part {
                        *part = ("The game ends".into(), 1.0);
                    }
                    desk.say("The game ends");
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::code::host::Checker;
    use crate::doc::Doc;

    #[test]
    fn the_status_follows_the_player_into_the_next_map() {
        let mut desk = Desk::default();
        let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/two_rooms");
        desk.doc.open(&from).unwrap();
        desk.log.level = "Visitor".into();
        let mut play = Play {
            now: Some(Now {
                stop: Arc::default(),
                told: channel().1,
                thread: None,
                camera: false,
                placed: false,
                endless: false,
                playing: None,
                off: None,
                title: "Two Rooms".into(),
            }),
        };
        for line in ["map.load_end map=try__rooms", "map.load_end map=menu1"] {
            play.hears(Told::Run(Event::Log(line.into())), &mut desk);
        }
        assert!(!desk.play.played);
        let first = Event::Playing("try__rooms".into());
        play.hears(Told::Run(first), &mut desk);
        assert_eq!(desk.status.said, "Playing Two Rooms, Visitor");
        let second = Event::Log("map.load_end map=try__parts".into());
        play.hears(Told::Run(second), &mut desk);
        assert_eq!(desk.status.said, "Playing Parts, Visitor");
    }

    #[test]
    fn gifts_come_with_the_test_copy_and_leave_the_mod_alone() {
        let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/two_rooms");
        let place = std::env::temp_dir().join(format!("quarry-gifts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&place);
        let mut doc = Doc::at(place.join("home"));
        doc.open(&from).unwrap();
        let mut plain = doc.snapshot().unwrap();
        give(&mut plain, [false, false, false, true]).unwrap();
        assert_eq!(plain.unsaved().count(), 0);
        let own = format!("scripts/{GIVES}.luau");
        let script = |s: &Snapshot| manifest::read(&s.about().unwrap()).script;

        let mut bare = doc.snapshot().unwrap();
        give(&mut bare, [true; 4]).unwrap();
        assert_eq!(script(&bare), own);
        let text = bare.text(&own).unwrap().unwrap();
        assert!(text.contains("\"gun_launcher\"") && text.contains("\"item_bluekey\""));
        let checker = Checker::new().unwrap();
        checker.put(GIVES, Some(&text));
        let rows = checker.check(GIVES);
        assert!(rows.is_empty(), "{rows:?}");

        let mut mine = doc.snapshot().unwrap();
        let about = manifest::set(&mine.about().unwrap(), "", "script", "scripts/main.luau");
        mine.manifest = manifest::read(&about);
        mine.put(disk::MANIFEST, &about);
        mine.put("scripts/main.luau", "-- mine\nlocal a = 1\nerror(a)\n");
        give(&mut mine, [false, true, false, false]).unwrap();
        assert_eq!(script(&mine), "scripts/main.luau");
        assert_eq!(
            mine.text("scripts/main.luau").unwrap().unwrap(),
            "-- mine\nrequire(\"quarry_gifts\") local a = 1\nerror(a)\n",
            "the lines keep their numbers"
        );
        let text = mine.text(&own).unwrap().unwrap();
        assert!(text.contains("local gifts = { \"armor_high\" }\n"));
        assert!(!doc.is_unsaved());
        let _ = std::fs::remove_dir_all(place);
    }

    #[test]
    fn a_script_that_was_switched_off_is_told_in_words() {
        let line = "My Mod: script stopped (CPU budget), the rest of the mod stays on";
        assert!(switched_off(line).unwrap().contains("took too long"));
        let line = "My Mod: script stopped (error at start), the rest of the mod stays on";
        assert!(switched_off(line).unwrap().contains(": error at start."));
        assert_eq!(switched_off("My Mod: script started"), None);
        assert!(is_cut("(no message)") && is_cut("ui_draw handler stopped: CPU budget exceeded"));
        assert!(!is_cut("attempt to index nil"));
    }

    #[test]
    fn the_game_looks_the_way_the_camera_looks() {
        let mut desk = Desk::default();
        (desk.space.yaw, desk.space.pitch) = (90.0, -10.0);
        let place = from_camera(&desk);
        assert_eq!((place.yaw, place.pitch), (270.0, -10.0));
        let ahead = desk.space.ahead();
        assert!(ahead[0] > 0.9, "the camera looks towards +x");
        assert_eq!(nxrun::skill("not_that_maxed"), Some(7));
        let all = LEVELS.map(|l| nxrun::skill(&l.to_lowercase().replace(' ', "_")));
        assert!(all.iter().all(Option::is_some), "{all:?}");
        assert_eq!(time(192), "3 min 12 s");
    }
}
