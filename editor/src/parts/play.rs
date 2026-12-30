mod live;
use super::{Part, story};
use crate::code;
use crate::code::helper::with_line;
use crate::commands::Do;
use crate::desk::{Desk, Page, Pane};
use crate::doc::{Snapshot, disk, manifest};
use crate::files::{Ask, Files};
use crate::look::Theme;
use crate::make::{self, Fault, Shelf, Which};
use crate::paint::{Area, area};
use crate::plan::near;
use crate::settings;
use crate::testbed;
use crate::ui::Ui;
use crate::view::skins::Skins;
use crate::window::viewport::Viewport;
use crate::window::{Waker, Want, clock};
use live::Edit;
use nxrun::{Event, Folder, Host, Place, Plan, Run, Start};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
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
const OLD: &str =
    "Nextural in the game folder is too old to start at the camera. Install the latest version.";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum State {
    #[default]
    Rest,
    Makes,
    Plays,
}

pub struct Shared {
    pub separate: bool,
    pub trial: Option<String>,
    pub from_player: bool,
    view: [f32; 2],
    live: bool,
    pub inside: bool,
    pub split: bool,
    pub from_map: bool,
    pub player: Option<[f64; 3]>,
    fallback: Option<String>,
    origin: Option<PathBuf>,
    level_id: Option<String>,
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
            separate: false,
            trial: None,
            from_player: false,
            view: [0.; 2],
            live: false,
            inside: false,
            split: false,
            from_map: false,
            player: None,
            fallback: None,
            origin: None,
            level_id: None,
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
    Outside(&'static str),
    Position(Option<Position>),
    Stalled,
    Copies(f32),
    Part(String, f32),
    Starts(&'static str),
    Run(Event),
    Failed(Vec<Fault>),
    Script(String),
}

struct Job {
    preview: Option<Arc<AtomicU32>>,
    edits: Receiver<Edit>,
    restart: bool,
    viewport: Option<String>,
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

    fn build(&self, id: &str) -> Result<make::Made, Vec<Fault>> {
        let tell = &self.tell;
        let stop = &self.stop;
        let sent = AtomicU32::new(0);
        let preview = self.preview.as_deref();
        let progress = |what: &str, part: f32| {
            let joined = preview.map_or(0, |p| p.load(Ordering::Relaxed));
            let percent = ((part.clamp(0., 1.) * 100.) as u32).max(joined);
            if sent.fetch_max(percent + 1, Ordering::Relaxed) <= percent {
                let _ = tell.send(Told::Part(what.into(), percent as f32 / 100.));
                Waker.wake();
            }
            !stop.load(Ordering::Relaxed)
        };
        Shelf::for_game(&self.game).whole_mod(&self.from, &self.which, Some(id), &progress)
    }

    fn go(mut self) {
        loop {
            self.restart = false;
            if let Err(faults) = self.play() {
                self.say(Told::Failed(faults));
                return;
            }
            if !self.restart {
                return;
            }
        }
    }

    fn play(&mut self) -> Result<(), Vec<Fault>> {
        let all = |words: String| vec![Fault::new(None, words)];
        if let Some(before) = self.before.take() {
            let _ = before.join();
        }
        if self.stop.load(Ordering::Relaxed) {
            return Err(all(make::STOPPED.into()));
        }
        let copies = |part| self.say(Told::Copies(part));
        let game = testbed::ready(&self.game, &copies).map_err(all)?;
        let folder = Folder::open(&game, &runs()).map_err(all)?;
        let starts = starts(&folder).map_err(all)?;
        let id = free_id(&folder, &self.from.id);
        let made = self.build(&id)?;
        self.preview = None;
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
        for (i, mut start) in starts.iter().cloned().enumerate() {
            if self.stop.load(Ordering::Relaxed) {
                return Err(all(make::STOPPED.into()));
            }
            let private = game != self.game;
            let mut embedded = false;
            if private {
                start.set.push("QUARRY_PLAY=1".into());
            }
            let separate = start.clone();
            if let Some(viewport) = &self.viewport {
                if !private {
                    self.say(Told::Outside("Quarry needs its own copy of the game."));
                } else if start.name == "Wine" {
                    self.say(Told::Outside("Wine needs a separate window on Linux."));
                } else {
                    embedded = true;
                    start.set.push(viewport.clone());
                    if start.name == "Foehn" {
                        start.set.push("SDL_VIDEODRIVER=x11".into());
                    }
                }
            }
            self.say(Told::Starts(start.name));
            let run = folder.play(&start, &id, &plan).map_err(all)?;
            let more = i + 1 < starts.len();
            if self.follow(run, &id, &folder, more, embedded) {
                break;
            }
            if embedded && !self.stop.load(Ordering::Relaxed) {
                self.say(Told::Outside("This game could not start inside Quarry."));
                let run = folder.play(&separate, &id, &plan).map_err(all)?;
                if self.follow(run, &id, &folder, more, false) {
                    break;
                }
            }
        }
        Ok(())
    }

    fn follow(
        &mut self,
        mut run: Run,
        id: &str,
        folder: &Folder,
        more: bool,
        mut embedded: bool,
    ) -> bool {
        let mods = &folder.mods;
        let mut pending: Option<Instant> = None;
        let mut loading = false;
        let mut tail = Tail {
            path: mods.join(id).join("log.txt"),
            at: 0,
            rest: vec![],
        };
        let (mut begun, mut stopped) = (false, false);
        let mut known = scripts(&self.from.folder);
        let mut look = Instant::now() + LOOK;
        let mut playing = false;
        let mut reporting = false;
        let mut last = Instant::now();
        let mut sample = last;
        let mut stamp = 0;
        let mut previous = None;
        let report = mods.join("test_view.txt");
        loop {
            let events = run.events();
            let received = !events.is_empty();
            for event in events {
                if pending.is_some()
                    && matches!(&event, Event::Log(line) if line=="test run: restart needed")
                {
                    self.restart = true;
                    run.stop();
                    return true;
                }
                if pending.is_some()
                    && matches!(&event, Event::Log(line) if line.starts_with("test run: reloading "))
                {
                    loading = true;
                }
                reporting |=
                    matches!(&event,Event::Log(line) if line=="test run: reporting to Quarry");
                if matches!(event, Event::Playing(_)) {
                    pending = None;
                    loading = false;
                    playing = true;
                    last = Instant::now();
                    if embedded && !reporting && !stopped {
                        run.stop();
                        return false;
                    }
                }
                begun |= matches!(event, Event::Log(_));
                let ended = matches!(event, Event::Ended(_));
                if ended && pending.is_some() && !self.stop.load(Ordering::Relaxed) {
                    self.restart = true;
                    return true;
                }
                if ended && !begun && !stopped && (more || embedded) {
                    return false;
                }
                if ended {
                    tail.read()
                        .into_iter()
                        .for_each(|l| self.say(Told::Script(l)));
                }
                let _ = self.tell.send(Told::Run(event));
                if ended {
                    Waker.wake();
                    return true;
                }
            }
            if received {
                Waker.wake();
            }
            if pending.is_some_and(|since| {
                since.elapsed() > Duration::from_secs(if loading { 120 } else { 10 })
            }) && !stopped
            {
                self.restart = true;
                run.stop();
                return true;
            }
            if playing
                && !stopped
                && pending.is_none()
                && !self.stop.load(Ordering::Relaxed)
                && let Ok(edit) = self.edits.try_recv()
            {
                match edit {
                    Edit::Replay(from, place) => {
                        self.from = *from;
                        self.place = place;
                        let order = self.order(&previous);
                        if order == "blocked" {
                            self.place = None;
                        }
                        if self.refresh(folder, id).is_err() || !live::send(mods, order) {
                            self.restart = true;
                            run.stop();
                            return true;
                        }
                        previous = None;
                        last = Instant::now();
                        pending = Some(last);
                        known = scripts(&self.from.folder);
                    }
                    Edit::Try(text) => {
                        if !live::send(mods, &format!("try\n{text}")) {
                            self.say(Told::Run(Event::Log("test run: rule unavailable".into())));
                        }
                    }
                }
            }
            if !playing && begun && !stopped && last.elapsed() >= Duration::from_secs(120) {
                self.say(Told::Stalled);
                self.stop.store(true, Ordering::Relaxed);
            }
            let stopping = self.stop.load(Ordering::Relaxed);
            if playing && reporting && !stopped && (stopping || Instant::now() >= sample) {
                sample = Instant::now() + Duration::from_millis(100);
                if let Some((time, attached, position)) = nxrun::files::read_plain(&report, 384)
                    .as_deref()
                    .and_then(position)
                    && time != stamp
                {
                    stamp = time;
                    last = Instant::now();
                    if embedded && !attached {
                        self.say(Told::Outside(
                            "The game could not use this display inside Quarry.",
                        ));
                        embedded = false;
                    }
                    if position != previous {
                        self.say(Told::Position(position.clone()));
                        previous = position;
                    }
                }
                if !loading && last.elapsed() >= Duration::from_secs(20) {
                    self.say(Told::Stalled);
                    self.stop.store(true, Ordering::Relaxed);
                }
            }
            if !stopped && self.stop.load(Ordering::Relaxed) {
                stopped = true;
                run.stop();
            }
            if look <= Instant::now()
                && begun
                && !stopped
                && pending.is_none()
                && !mods.join(nxrun::watch::ORDERS).exists()
            {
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

type Position = (String, [f64; 3], [f32; 2]);

fn position(data: &[u8]) -> Option<(u32, bool, Option<Position>)> {
    let (line, rest) = std::str::from_utf8(data).ok()?.split_once('\n')?;
    let mut words = line.split_ascii_whitespace();
    let time = words.next()?.parse::<u32>().ok()?;
    let inside = words.next()? == "1";
    let mut at = [0.0_f64; 3];
    for v in &mut at {
        *v = words.next()?.parse().ok()?;
        if !v.is_finite() {
            return None;
        }
    }
    let map = words.next()?;
    if words.next()?.parse::<u32>().ok()? != time || words.next().is_some() {
        return None;
    }
    let mut view = [0_f32; 2];
    if let Some((line, _)) = rest.split_once('\n') {
        let mut fields = line.split_ascii_whitespace();
        for angle in &mut view {
            *angle = fields.next()?.parse().ok()?;
            if !angle.is_finite() {
                return None;
            }
        }
        if fields.next()?.parse::<u32>().ok()? != time || fields.next().is_some() {
            return None;
        }
    }
    Some((time, inside, (map != "-").then(|| (map.into(), at, view))))
}

struct Now {
    edits: Sender<Edit>,
    level: usize,
    gifts: [bool; GIFTS.len()],
    game: PathBuf,
    map: Option<String>,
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
    viewport: Option<Viewport>,
    area: Option<[i32; 4]>,
    stalled: bool,
    follow: bool,
    watching: Option<(u64, Instant)>,
    version: u64,
    available: bool,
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
const CUT: &str = "The script ran out of time. This can happen on a busy computer.";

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
        if let Some(why) = &desk.play.fallback {
            words = format!("{why} Playing in a separate window.");
        } else if desk.play.inside {
            words += ". F10 releases the mouse.";
        } else if desk.theme != Theme::Classic && !desk.tour.on() {
            words += ". Alt+F4 in the game brings you back here.";
        }
        desk.say(&words);
    }
}

impl Shared {
    pub fn resumes(&self, doc: &crate::doc::Doc) -> bool {
        self.from_player && self.can_try(doc)
    }

    pub fn can_try(&self, doc: &crate::doc::Doc) -> bool {
        self.live && self.inside && self.played && self.part.is_none() && self.here(doc).is_some()
    }

    pub fn here(&self, doc: &crate::doc::Doc) -> Option<[f64; 3]> {
        let id = &doc.map_row()?.id;
        (self.origin.as_deref() == doc.folder() && self.level_id.as_ref() == Some(id))
            .then_some(self.player)?
    }
}

impl Drop for Play {
    fn drop(&mut self) {
        if let Some(thread) = self.stop() {
            let _ = thread.join();
        }
    }
}

impl Play {
    pub fn prepare(&mut self, window: &crate::window::Window, desk: &Desk) {
        self.area = None;
        if self.viewport.is_none() && desk.game.is_some() && desk.facts.opened {
            self.viewport = Viewport::open(window);
        }
    }

    pub fn finish(&mut self, ui: &Ui, desk: &Desk) {
        if let Some(viewport) = &mut self.viewport {
            viewport.show(self.area.filter(|_| desk.play.inside && ui.is_free()));
        }
    }

    pub fn picture(&mut self, ui: &mut Ui, mut room: Area, desk: &mut Desk) {
        let look = ui.look();
        if !desk.play.played
            && let Some((words, part)) = &desk.play.part
        {
            let [_, _, w, h] = ui.paint.dots(room);
            self.area = Some([-w, 0, w, h]);
            ui.paint.fill(room, look.ground);
            let width = (room.w - 16.).clamp(0., 320.);
            let x = (room.x + (room.w - width) * 0.5).round();
            let y = (room.y + (room.h - 86.).max(0.) * 0.5).round();
            let label = if *part < 1. {
                format!("{words}    {:.0} %", part * 100.)
            } else {
                words.clone()
            };
            let left = x + ((width - ui.long_bold(&label)) * 0.5).max(0.).round();
            if room.h >= 86. {
                ui.bold_in(area(left, y, width, 20.), &label, look.ink);
                ui.progress(area(x, y + 26., width, 16.), *part);
            }
            let w = width.min(88.);
            let stop = area(
                x + ((width - w) * 0.5).round(),
                y + (room.h - 26.).clamp(0., 58.),
                w,
                26.,
            );
            if ui.button("play.cancel", stop, "Stop", true) {
                desk.order(Do::StopPlay);
            }
            return;
        }
        let mut line = room.top(22.0);
        ui.paint.fill(line, look.ground);
        if self.available && room.w >= 370.0 {
            let name = "Follow my changes";
            let room = line.right(ui.whole(name) + 32.);
            if ui.check(
                "play.follow",
                [room.x + 4., room.y + 5.],
                name,
                self.follow,
                None,
            ) {
                self.follow = !self.follow;
                self.watching = None;
            }
            ui.hint(
                "play.follow",
                room,
                "Reload the game map when you finish an edit",
                "",
                crate::ui::Side::Below,
            );
        }
        let words = if line.w < 280.0 {
            "Click to play. F10 to release."
        } else {
            "Click to play. F10 releases the mouse."
        };
        ui.say_in(
            crate::paint::area(line.x + 5., line.y + 3., line.w - 8., 16.),
            words,
            look.ink,
        );
        ui.name("play.game", room);
        ui.paint.fill(room, look.field);
        self.area = Some(ui.paint.dots(room));
    }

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
            desk.say("Stop recording the film before you play.");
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
        let chosen = chosen.map(|m| m.id.clone());
        let wants = !desk.play.separate && desk.theme != Theme::Classic && !desk.tour.on();
        let viewport = self
            .viewport
            .as_ref()
            .filter(|_| wants)
            .map(Viewport::setting);
        let place = camera.then(|| {
            if desk.play.resumes(&desk.doc)
                && chosen == desk.play.level_id
                && let Some([x, y, z]) = desk.play.here(&desk.doc)
            {
                let [yaw, pitch] = desk.play.view;
                Place {
                    at: [x, y + 80., z].map(|n| n as f32),
                    yaw,
                    pitch,
                }
            } else {
                from_camera(desk)
            }
        });
        self.version = desk.doc.version();
        self.watching = None;
        let replay = self.now.as_ref().filter(|now| {
            viewport.is_some()
                && desk.play.can_try(&desk.doc)
                && (!camera || desk.play.from_player)
                && chosen.is_some()
                && now.map == chosen
                && now.game == game
                && now.gifts == desk.play.gifts
                && now.level == desk.play.level
                && !now.stops()
                && !desk.tour.on()
        });
        if !desk.play.inside {
            desk.play.split = false;
        }
        desk.play.inside = viewport.is_some();
        desk.play.from_map = desk.page == Page::Map;
        if desk.play.inside {
            desk.windows.start = false;
            if desk.play.from_map && desk.pane == Some(Pane::Script) {
                desk.windows.docs[1] = true;
                desk.pane = None;
            }
        }
        let from = if let Some(now) = replay {
            match now.edits.send(Edit::Replay(Box::new(from), place)) {
                Ok(()) => {
                    desk.play.part = Some(("Loading the changed map".into(), 0.));
                    desk.play.errors.clear();
                    desk.say("Loading the changed map");
                    return;
                }
                Err(err) => match err.0 {
                    Edit::Replay(from, _) => *from,
                    Edit::Try(_) => return,
                },
            }
        } else {
            from
        };
        let before = self.stop();
        desk.play.live = false;
        desk.play.from_player = false;
        desk.play.fallback = (wants && !desk.play.inside)
            .then(|| "This display cannot show Zortch inside Quarry.".into());
        self.stalled = false;
        desk.play.player = None;
        desk.play.origin = desk.doc.folder().map(Path::to_owned);
        let (tell, told) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (edits, receive) = channel();
        let preview = if shown
            && !desk.skins.library.busy()
            && let Which::One(file) = &which
        {
            from.plan(file)
                .ok()
                .flatten()
                .and_then(|plan| desk.light.for_play(&plan))
        } else {
            None
        };
        let job = Job {
            preview,
            restart: false,
            edits: receive,
            viewport,
            from,
            chosen: chosen.clone(),
            which,
            game: game.clone(),
            skill: nxrun::skill(&LEVELS[desk.play.level].to_lowercase().replace(' ', "_"))
                .unwrap_or(2),
            place,
            endless: desk.play.gifts[ENDLESS],
            before,
            stop: stop.clone(),
            tell,
        };
        let thread = std::thread::Builder::new().name("play".into());
        self.now = Some(Now {
            edits,
            game,
            map: chosen,
            level: desk.play.level,
            gifts: desk.play.gifts,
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
            Told::Outside(why) => {
                desk.play.inside = false;
                desk.play.fallback = Some(why.into());
                desk.log.lines.push(why.into());
                desk.say(&format!("{why} Playing in a separate window."));
                return;
            }
            Told::Position(position) => {
                desk.play.player = position.and_then(|(map, at, view)| {
                    let (owner, id) = map.split_once("__")?;
                    if now.playing.as_deref() != Some(owner) {
                        return None;
                    }
                    desk.play.level_id = Some(id.into());
                    desk.play.view = view;
                    Some(at)
                });
                return;
            }
            Told::Stalled => {
                self.stalled = true;
                desk.play.inside = false;
                let words =
                    "The game stopped responding. Quarry is stopping it. The log is open below.";
                desk.log.lines.push(words.into());
                desk.fails(words);
                shows_log(desk);
                return;
            }
            Told::Copies(part) => {
                let words = "Copying Zortch for the first test";
                desk.play.part = Some((words.into(), part));
                desk.say(&format!(
                    "Making a one-off test copy of Zortch, {:.0} %",
                    part * 100.0
                ));
                return;
            }
            Told::Part(what, part) => {
                let words = if part == 0. {
                    format!("Building {what}")
                } else if part < 1. {
                    format!("Lighting {what}")
                } else {
                    format!("Finishing {what}")
                };
                desk.say(&format!("{words}, {:.0} %", part * 100.0));
                desk.play.part = Some((words, part));
                return;
            }
            Told::Starts(name) => {
                desk.play.live = false;
                desk.play.state = State::Plays;
                desk.play.part = Some(("Starting the game".into(), 1.0));
                desk.log.lines.push(format!("started with {name}"));
                desk.say("The game starts");
                return;
            }
            Told::Failed(faults) => {
                desk.play.inside = false;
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
                match line.as_str() {
                    "test run: live edits" => {
                        desk.play.live = now.map.is_some();
                        desk.play.from_player = now.map.is_some();
                    }
                    "test run: rule queued" => desk.say("Rule queued. Click the game to continue."),
                    "test run: rule unavailable" => {
                        desk.say("Play this map with Rules enabled, then try again.")
                    }
                    _ => {}
                }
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
                if why != "no place was given" && (now.camera || desk.play.live) {
                    desk.say(&format!("You begin at the start of the map because {why}."));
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
                desk.play.inside = false;
                desk.play.state = State::Rest;
                desk.play.part = None;
                if self.stalled {
                    desk.fails("The game stopped responding. The log is open below.");
                    return;
                }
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
    fn tick(&mut self, ui: &mut Ui, desk: &mut Desk, files: &mut Files) {
        if let Some(Some(path)) = files.take("game.folder") {
            let found = nxrun::games::near(&path);
            desk.first.no_game = found.as_ref().err().cloned().unwrap_or_default();
            match found {
                Ok(game) => {
                    desk.say("Found Zortch. You can now see wall textures and use Play.");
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
        self.available = desk.play.can_try(&desk.doc)
            && self
                .now
                .as_ref()
                .is_some_and(|n| n.map.is_some() && n.map == desk.play.level_id && !n.stops());
        if !desk.play.inside {
            self.follow = false;
        }
        if !self.follow || desk.play.trial.is_some() {
            self.version = desk.doc.version();
            self.watching = None;
        } else if self.available
            && self.version != desk.doc.version()
            && desk.page == Page::Map
            && desk.pane != Some(Pane::Script)
            && ui.is_free()
            && !ui.is_held()
            && ui.typing.is_none()
            && let Some(file) = desk.doc.map().map(str::to_owned)
        {
            let version = desk.doc.version();
            let wait = Duration::from_millis(120);
            match self.watching {
                Some((v, since)) if v == version && since.elapsed() >= wait => {
                    self.version = version;
                    self.watching = None;
                    desk.play.from_player = true;
                    self.start(Which::One(file), true, desk);
                }
                Some((v, since)) if v == version => {
                    ui.wake_in(wait.saturating_sub(since.elapsed()))
                }
                _ => {
                    self.watching = Some((version, Instant::now()));
                    ui.wake_in(wait);
                }
            }
        }
        if let Some(text) = desk.play.trial.take() {
            if text.len() > 16384 {
                desk.say("This rule is too long to try in one go.");
            } else if desk.play.can_try(&desk.doc)
                && self
                    .now
                    .as_ref()
                    .is_some_and(|n| n.edits.send(Edit::Try(text)).is_ok())
            {
                desk.pane = None;
                desk.say("Trying the rule");
            } else {
                desk.say("Start this map inside Quarry to try this rule.");
            }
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
                    desk.play.inside = false;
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
    fn only_complete_player_reports_move_the_camera() {
        assert_eq!(
            position(b"42 1 1.5 8 -70 try__hall 42\n\0"),
            Some((
                42,
                true,
                Some(("try__hall".into(), [1.5, 8., -70.], [0., 0.]))
            ))
        );
        assert_eq!(position(b"93 0 0 0 0 - 93\n"), Some((93, false, None)));
        assert_eq!(
            position(b"42 1 0 0 0 hall 42\n135 -20 42\n")
                .unwrap()
                .2
                .unwrap()
                .2,
            [135., -20.]
        );
        for text in [
            "42 1 0 0 0 hall 42\n135 -20 41\n",
            "42 1 0 0 0 hall 41\n",
            "42 1 nan 0 0 hall 42\n",
            "42 1 1 2 3 hall",
            "42",
        ] {
            assert!(position(text.as_bytes()).is_none());
        }
    }

    #[test]
    fn the_status_follows_the_player_into_the_next_map() {
        let mut desk = Desk::default();
        let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/two_rooms");
        desk.doc.open(&from).unwrap();
        desk.log.level = "Visitor".into();
        let mut play = Play::default();
        play.now = Some(Now {
            edits: channel().0,
            level: 0,
            gifts: [false; GIFTS.len()],
            game: PathBuf::new(),
            map: None,
            stop: Arc::default(),
            told: channel().1,
            thread: None,
            camera: false,
            placed: false,
            endless: false,
            playing: None,
            off: None,
            title: "Two Rooms".into(),
        });
        for line in ["map.load_end map=try__rooms", "map.load_end map=menu1"] {
            play.hears(Told::Run(Event::Log(line.into())), &mut desk);
        }
        assert!(!desk.play.played);
        let first = Event::Playing("try__rooms".into());
        play.hears(Told::Run(first), &mut desk);
        assert_eq!(desk.status.said, "Playing Two Rooms, Visitor");
        desk.play.origin = desk.doc.folder().map(Path::to_owned);
        play.hears(
            Told::Position(Some(("other__rooms".into(), [1., 2., 3.], [0.; 2]))),
            &mut desk,
        );
        assert_eq!(desk.play.here(&desk.doc), None);
        play.hears(
            Told::Position(Some(("try__rooms".into(), [1., 2., 3.], [0.; 2]))),
            &mut desk,
        );
        assert_eq!(desk.play.here(&desk.doc), Some([1., 2., 3.]));
        let second = Event::Log("map.load_end map=try__parts".into());
        play.hears(Told::Run(second), &mut desk);
        assert_eq!(desk.status.said, "Playing Parts, Visitor");
        play.hears(
            Told::Position(Some(("try__parts".into(), [1., 2., 3.], [0.; 2]))),
            &mut desk,
        );
        assert_eq!(desk.play.here(&desk.doc), None);
        play.hears(Told::Stalled, &mut desk);
        assert!(desk.play.failed && desk.status.bad && desk.pane == Some(Pane::Log));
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
