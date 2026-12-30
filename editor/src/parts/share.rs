use super::play::{LEVELS, State, helper, runs};
use super::reel::Reel;
use super::{campaign, survey, work};
use crate::code;
use crate::commands::Do;
use crate::desk::{Desk, Page};
use crate::doc::{Snapshot, manifest};
use crate::files::{Ask, Files};
use crate::keys;
use crate::live;
use crate::look::view;
use crate::make::{self, Made, Shelf, Which};
use crate::paint::{Area, area};
use crate::plan::mend;
use crate::settings;
use crate::testbed;
use crate::ui::{Field, List, Sheet, Side, Ui};
use crate::window::{Waker, Want, open_link};
use nextural_publish::{
    CLOSED, Event, Facts, Fault, Open, Publication, Recording, Sending, Take, folder,
};
use nxmap::{Weight, letters};
use nxrun::Folder;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

const BEAT: Duration = Duration::from_millis(60);
const LINE: f32 = 26.0;
const FOOT: f32 = 32.0;
const FRIENDS: &str = "\nFriends need Nextural. Unpack the ZIP into the game's mods folder. Choose MODS, the mod, Enable, Start again. Then choose MODS, Campaigns, the campaign, New.";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Aim {
    #[default]
    Publish,
    Zip,
}

type ZipResult = Result<(PathBuf, usize, Vec<String>), Vec<Fault>>;

struct Ready {
    made: Made,
    publication: Result<Publication, Vec<Fault>>,
    zip: Option<ZipResult>,
}

enum Told {
    Part(String, f32),
    Ready(Box<Result<Ready, Vec<Fault>>>),
}

enum Done {
    Part(Result<(), Fault>),
    Takes(Result<Recording, Fault>),
    Sends(Result<Sending, Fault>),
}

#[derive(Default)]
enum Step {
    #[default]
    Rest,
    Makes(String, f32),
    Waits(&'static str),
    Records(Recording, String, u32),
    Sends(Sending, Sent),
}

#[derive(Default)]
struct Sent {
    ask: Option<(String, String)>,
    part: Option<(u64, u64)>,
    checks: bool,
}

struct End {
    words: String,
    page: Option<String>,
}

#[derive(Default)]
pub struct Share {
    aim: Aim,
    from: Page,
    step: Step,
    told: Option<Receiver<Told>>,
    heard: Option<Receiver<(Result<Open, Fault>, bool)>>,
    work: Option<Receiver<(Publication, Done)>>,
    stop: Arc<AtomicBool>,
    folder: Option<PathBuf>,
    zip: Option<Zip>,
    edits: u64,
    facts: Option<Facts>,
    left_out: Vec<String>,
    publication: Option<Publication>,
    faults: Vec<Fault>,
    chosen: usize,
    open: Option<Open>,
    asked: bool,
    never: Option<String>,
    known: bool,
    old: bool,
    person: bool,
    reel: Option<Reel>,
    level: usize,
    say: String,
    end: Option<End>,
    used: f32,
}

fn faults(all: Vec<make::Fault>) -> Vec<Fault> {
    let one = |f: make::Fault| Fault {
        code: "mod",
        text: f.words,
        file: f.file,
    };
    all.into_iter().map(one).collect()
}

fn one(code: &'static str, text: impl Into<String>) -> Vec<Fault> {
    vec![Fault {
        code,
        text: text.into(),
        file: None,
    }]
}

#[derive(Clone)]
struct Zip {
    path: PathBuf,
    replace: bool,
}

impl Zip {
    fn write(&self, bytes: &[u8]) -> std::io::Result<()> {
        if self.replace {
            settings::replace(&self.path, bytes)
        } else {
            settings::create(&self.path, bytes)
        }
    }
}

fn write_zip(folder: &Path, game: &Path, zip: &Zip) -> ZipResult {
    let checker = helper("nextural-check", Some(game));
    let checker = checker.ok_or_else(|| {
        one(
            "mod",
            "Quarry needs nextural-check beside it to check the mod. Unpack the whole download again.",
        )
    })?;
    let (good, lines) = nxrun::check::look(&checker, folder).map_err(|why| one("mod", why))?;
    if !good {
        return Err(lines.iter().flat_map(|l| one("mod", l.as_str())).collect());
    }
    let wrong = |all: Vec<folder::Wrong>| all.into_iter().map(Fault::from).collect::<Vec<_>>();
    let found = folder::read(folder).map_err(wrong)?;
    folder::game(game, &found.files).map_err(wrong)?;
    let packed = folder::pack(&found.summary.id, &found.files, nxmap::deflate)
        .map_err(|why| one("mod", why))?;
    let to = &zip.path;
    zip.write(&packed.archive)
        .map_err(|why| one("disk", format!("{} cannot be written: {why}", to.display())))?;
    let mut needs: BTreeSet<_> = found.summary.needs.into_iter().collect();
    if !needs.is_empty()
        && let Ok(manifest) = std::fs::read_to_string(folder.join("mod.txt"))
    {
        let files = crate::view::assets::for_build(game, folder, &found.summary.id, &manifest);
        needs.extend(files.needs);
    }
    Ok((
        to.clone(),
        packed.archive.len(),
        needs.into_iter().collect(),
    ))
}

type Signals = Vec<(String, BTreeSet<i64>)>;

fn shared_pictures(from: &Snapshot, game: &Path, manifest: &str) -> crate::view::assets::Sources {
    crate::view::assets::Sources::for_plan(Some(game.to_owned()), from, "", manifest)
}

fn unfinished(from: &Snapshot, game: &Path, sent: &Signals) -> Vec<Fault> {
    let mut stock = nxmap::stock_textures(game).unwrap_or_default();
    if let Ok(Some(text)) = from.text("mod.txt") {
        let assets = shared_pictures(from, game, &text);
        stock.extend(assets.textures().map(str::to_owned));
    }
    let of = |(file, sent): &(String, BTreeSet<i64>)| {
        let plan = from.plan(file).ok()??;
        let own = live::own_textures(Some(&from.folder), &from.gone, file, &plan);
        let mut all = survey::check(&plan, sent, &own, &stock).ok()?;
        all.retain(|p| p.weight == Weight::Error);
        let one = |p| Fault {
            code: "map",
            text: mend::sentence(&plan, p),
            file: Some(file.clone()),
        };
        Some(all.iter().map(one).collect::<Vec<_>>())
    };
    sent.iter().filter_map(of).flatten().collect()
}

fn prepare(
    from: &Snapshot,
    sent: &Signals,
    game: &Path,
    zip: Option<&Zip>,
    publish: bool,
    tell: &make::Tell,
) -> Result<Ready, Vec<Fault>> {
    tell("Checking the maps", 0.0);
    let found = unfinished(from, game, sent);
    if !found.is_empty() {
        return Err(found);
    }
    let lights = |title: &str, part: f32| tell(&format!("Lighting {title}"), part);
    let made = Shelf::for_game(game)
        .whole_mod(from, &Which::All, None, &lights)
        .map_err(faults)?;
    tell("Checking the mod", 1.0);
    let zip = zip.map(|to| write_zip(&made.folder, game, to));
    let publication = if publish {
        Publication::new(&made.folder, game, &runs())
    } else {
        Err(vec![])
    };
    Ok(Ready {
        made,
        publication,
        zip,
    })
}

fn size(bytes: u64) -> String {
    if bytes < 1_000_000 {
        format!("{} KB", bytes.div_ceil(1000))
    } else {
        format!("{:.1} MB", bytes as f64 / 1e6)
    }
}

pub fn time(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

pub fn next_version(old: &str) -> String {
    let parts: Vec<u16> = old
        .split('.')
        .filter_map(|p| p.trim().parse().ok())
        .collect();
    match parts[..] {
        [a, b, c] if c < u16::MAX => format!("{a}.{b}.{}", c + 1),
        _ => "1.0.1".into(),
    }
}

fn beside(zip: PathBuf, folder: Option<&Path>) -> PathBuf {
    let inside = folder.filter(|f| zip.starts_with(f));
    let out = inside.and_then(|f| Some(f.parent()?.join(zip.file_name()?)));
    out.unwrap_or(zip)
}

impl Share {
    fn is_busy(&self) -> bool {
        !matches!(self.step, Step::Rest)
    }

    fn comes(&mut self, desk: &mut Desk) {
        if desk.page != Page::Publish {
            self.from = desk.page;
        }
        desk.page = Page::Publish;
        desk.campaign.zips = self.aim == Aim::Zip;
    }

    pub fn publish(&mut self, desk: &mut Desk) {
        self.aim = Aim::Publish;
        self.comes(desk);
        self.asks(desk);
        if !self.is_busy() && (self.publication.is_none() || self.edits != desk.doc.turns()) {
            self.begin(desk);
        }
    }

    fn asks(&mut self, desk: &Desk) {
        let (id, version) = (desk.doc.id(), desk.doc.manifest().version.clone());
        let site = desk.campaign.site.clone();
        let (tell, heard) = channel();
        self.heard = Some(heard);
        let ask = move || {
            let open = nextural_publish::open(&site);
            let known =
                open.is_ok() && nextural_publish::public(&site, &id, &version).unwrap_or(false);
            let _ = tell.send((open, known));
            Waker.wake();
        };
        let _ = std::thread::Builder::new().name("site".into()).spawn(ask);
    }

    pub fn ask_zip(&mut self, desk: &mut Desk, files: &mut Files) {
        let manifest = desk.doc.manifest();
        let folder = desk.doc.folder().and_then(Path::parent);
        let mut file = desk.doc.id();
        if !manifest.version.is_empty() {
            file = format!("{file}-{}", manifest.version);
        }
        files.ask(Ask {
            name: "zip",
            title: "Make ZIP",
            want: Want::Save,
            kinds: &[("ZIP archive", "zip")],
            ending: "zip",
            folder: folder.map(Path::to_path_buf).unwrap_or_default(),
            file: format!("{file}.zip"),
        });
    }

    fn begin(&mut self, desk: &mut Desk) {
        code::fresh(desk);
        let Some(from) = desk.doc.snapshot() else {
            return;
        };
        let script = &desk.script.code;
        let sent = |file: &String| (file.clone(), script.sent_on(&desk.doc, file));
        let sent: Signals = from.plans.iter().map(sent).collect();
        let zip = self.zip.clone().filter(|_| self.aim == Aim::Zip);
        let publish = self.aim == Aim::Publish;
        self.end = None;
        self.reel = None;
        self.publication = None;
        self.facts = None;
        self.faults.clear();
        self.edits = desk.doc.turns();
        self.level = desk.play.level;
        let Some(game) = desk.game.clone() else {
            self.faults = one(
                "game",
                "To check the mod, choose Tools, Folder of Zortch first.",
            );
            return;
        };
        self.stop = Arc::new(AtomicBool::new(false));
        let (stop, (tell, told)) = (self.stop.clone(), channel());
        self.told = Some(told);
        self.step = Step::Makes("Building".into(), 0.0);
        let say = move |told| {
            let _ = tell.send(told);
            Waker.wake();
        };
        let run = move || {
            let tell = |what: &str, part: f32| {
                say(Told::Part(what.into(), part));
                !stop.load(Ordering::Relaxed)
            };
            let ready = prepare(&from, &sent, &game, zip.as_ref(), publish, &tell);
            say(Told::Ready(Box::new(ready)));
        };
        let _ = std::thread::Builder::new().name("share".into()).spawn(run);
    }

    fn with(
        &mut self,
        words: &'static str,
        job: impl FnOnce(&mut Publication) -> Done + Send + 'static,
    ) {
        let Some(mut publication) = self.publication.take() else {
            return;
        };
        let (tell, told) = channel();
        self.work = Some(told);
        self.step = Step::Waits(words);
        let run = move || {
            let done = job(&mut publication);
            let _ = tell.send((publication, done));
            Waker.wake();
        };
        let _ = std::thread::Builder::new().name("share".into()).spawn(run);
    }

    fn film(&mut self, person: bool, desk: &mut Desk) {
        if desk.play.state != State::Rest {
            desk.say("Stop the game first");
            return;
        }
        let maps = self.facts.as_ref().map(|f| f.levels.clone());
        let level = maps.unwrap_or_default().into_iter().nth(self.chosen);
        let Some(level) = level else {
            return;
        };
        let name = LEVELS[self.level].to_lowercase().replace(' ', "_");
        let skill = nxrun::skill(&name).unwrap_or(2) as u8;
        let map = level.map;
        let take = if person {
            Take::Person { map, skill }
        } else {
            Take::Pilot { map, skill }
        };
        self.reel = None;
        self.end = None;
        self.person = person;
        let game = desk.game.clone().unwrap_or_default();
        self.with("The game starts", move |p| {
            let ready = testbed::ready(&game, &|_| {}).and_then(|own| {
                let folder = Folder::open(&own, &runs())?;
                p.game = own;
                testbed::bring(&game, &folder, p.folder(), &p.facts().id)
            });
            Done::Takes(match ready {
                Ok(()) => p.record(&take),
                Err(why) => Err(Fault::new("crashed", why)),
            })
        });
    }

    fn send(&mut self, film: bool) {
        let say = self.say.clone();
        self.end = None;
        self.with("Getting ready", move |p| Done::Sends(p.send(&say, film)));
    }

    fn fails(&mut self, fault: Fault) {
        self.old |= fault.code == "old";
        let words = match fault.code {
            "stopped" => return,
            "old" => {
                "This version of Nextural can't record films. Update it or publish without a film."
                    .into()
            }
            _ => fault.to_string(),
        };
        self.end = Some(End { words, page: None });
    }

    fn ready(&mut self, ready: Ready, desk: &mut Desk) {
        self.left_out = ready.made.left_out;
        match ready.zip {
            Some(Ok((path, bytes, needs))) => {
                if let Some(zip) = &mut self.zip
                    && zip.path == path
                {
                    zip.replace = true;
                }
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                let lacks = |f: &&(String, usize, String, bool)| f.2.starts_with(letters::LACKS);
                let mut words = format!("{name} is ready, {}.", size(bytes as u64));
                if let Some(first) = desk.script.faults.iter().find(lacks) {
                    let (file, line, why, _) = first;
                    words += &format!(" {file}, line {line}: {why}");
                }
                if !needs.is_empty() {
                    words += &format!(" Players also need {}. Look in Get Mods.", needs.join(", "));
                }
                desk.say(&words);
                words += FRIENDS;
                self.end = Some(End { words, page: None });
            }
            Some(Err(faults)) => self.faults = faults,
            None => {}
        }
        match ready.publication {
            Ok(mut publication) => {
                publication.site = desk.campaign.site.clone();
                publication.host.foehn =
                    helper("foehn", desk.game.as_deref()).filter(|_| cfg!(not(windows)));
                self.facts = Some(publication.facts().clone());
                self.publication = Some(publication);
                self.look_at_film();
            }
            Err(faults) if self.aim == Aim::Publish => self.faults = faults,
            Err(_) => {}
        }
    }

    fn look_at_film(&mut self) {
        let Some(publication) = &self.publication else {
            return;
        };
        self.reel = match (publication.run(), publication.film()) {
            (Some(run), Some(film)) => Some(Reel::new(run, film)),
            _ => None,
        };
    }

    pub fn tick(&mut self, ui: &mut Ui, desk: &mut Desk, files: &mut Files) {
        if self.folder.as_deref() != desk.doc.folder() {
            self.stop();
            *self = Share {
                folder: desk.doc.folder().map(Path::to_path_buf),
                ..Share::default()
            };
            if self.folder.is_none() {
                desk.page = Page::Map;
            }
        }
        if let Some(Some(chosen)) = files.take("zip") {
            let path = beside(chosen.clone(), desk.doc.folder());
            if path != chosen && path.symlink_metadata().is_ok() {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                desk.fails(&format!(
                    "{name} already exists beside the mod. Choose another name or save outside the mod."
                ));
                return;
            }
            self.zip = Some(Zip {
                replace: path == chosen && path.exists(),
                path,
            });
            self.aim = Aim::Zip;
            self.comes(desk);
            if self.is_busy() {
                desk.say("Something is still being made. Stop it first.");
            } else {
                self.begin(desk);
            }
        }
        let told: Vec<Told> = self.told.iter().flat_map(|t| t.try_iter()).collect();
        for told in told {
            match told {
                Told::Part(words, part) => {
                    if matches!(self.step, Step::Makes(..)) {
                        self.step = Step::Makes(words, part);
                    }
                }
                Told::Ready(ready) => {
                    self.step = Step::Rest;
                    match *ready {
                        Ok(ready) => self.ready(ready, desk),
                        Err(all) if all.iter().all(|f| f.text == make::STOPPED) => {
                            desk.say("Stopped");
                        }
                        Err(all) => self.faults = all,
                    }
                }
            }
        }
        if let Some((open, known)) = self.heard.as_ref().and_then(|h| h.try_recv().ok()) {
            (self.known, self.asked) = (known, true);
            self.never = open
                .as_ref()
                .err()
                .filter(|f| f.is_final())
                .map(|f| f.text.clone());
            self.open = open.ok();
            self.heard = None;
        }
        if let Some((publication, done)) = self.work.as_ref().and_then(|w| w.try_recv().ok()) {
            self.work = None;
            self.publication = Some(publication);
            self.step = Step::Rest;
            match done {
                Done::Part(done) => {
                    self.end = None;
                    if let Some(reel) = &mut self.reel {
                        reel.fault = done.err().map(|f| f.text);
                    }
                }
                Done::Takes(Ok(recording)) => {
                    self.step = Step::Records(recording, String::new(), 0);
                }
                Done::Sends(Ok(sending)) => {
                    self.step = Step::Sends(sending, Sent::default());
                }
                Done::Takes(Err(fault)) | Done::Sends(Err(fault)) => self.fails(fault),
            }
        }
        self.follows(desk);
        desk.campaign.films = matches!(self.step, Step::Records(..));
        if !matches!(self.step, Step::Rest | Step::Makes(..)) {
            ui.wake_in(BEAT);
        }
    }

    fn follows(&mut self, desk: &mut Desk) {
        let events = match &mut self.step {
            Step::Records(recording, ..) => recording.events(),
            Step::Sends(sending, _) => sending.events(),
            _ => return,
        };
        for event in events {
            let ended = match (event, &mut self.step) {
                (Event::Recorded(seconds), Step::Records(_, _, now)) => {
                    *now = seconds;
                    false
                }
                (Event::Said(line), Step::Records(_, said, _)) => {
                    *said = line;
                    false
                }
                (Event::Browser { address, number }, Step::Sends(_, sent)) => {
                    sent.ask = Some((address, number));
                    false
                }
                (Event::Allowed, Step::Sends(_, sent)) => {
                    sent.ask = None;
                    sent.part = Some((0, 1));
                    false
                }
                (Event::Progress { done, all }, Step::Sends(_, sent)) => {
                    sent.part = Some((done, all));
                    false
                }
                (Event::Checking, Step::Sends(_, sent)) => {
                    sent.checks = true;
                    false
                }
                (Event::Film(end), _) => {
                    match end {
                        Ok(_) => {
                            self.look_at_film();
                            desk.say("The film is ready");
                        }
                        Err(fault) => self.fails(fault),
                    }
                    true
                }
                (Event::Published { id, address }, _) => {
                    let film = self.reel.is_some();
                    let more = "\nThe film will appear once it's converted.";
                    let more = if film { more } else { "" };
                    self.end = Some(End {
                        words: format!("Published. nextural.dev/mods/{id}{more}"),
                        page: Some(address),
                    });
                    self.known = true;
                    desk.say("Published");
                    true
                }
                (Event::Back { why }, _) => {
                    self.end = Some(End {
                        words: format!("Not published: {why}"),
                        page: None,
                    });
                    true
                }
                (Event::Failed(fault), _) => {
                    self.fails(fault);
                    true
                }
                _ => false,
            };
            if ended {
                self.step = Step::Rest;
                return;
            }
        }
    }

    fn stop(&mut self) {
        match &mut self.step {
            Step::Makes(..) => self.stop.store(true, Ordering::Relaxed),
            Step::Records(recording, ..) => recording.stop(),
            Step::Sends(sending, _) => sending.stop(),
            _ => {}
        }
    }

    pub fn is_plain(&self) -> bool {
        self.faults.is_empty() && self.reel.is_none()
    }

    pub fn page(&mut self, ui: &mut Ui, room: Area, desk: &mut Desk) {
        let look = ui.look();
        ui.paint.fill(room, look.field);
        let mut inner = room.shrink(16.0);
        if !self.faults.is_empty() {
            self.shows_faults(ui, inner, desk);
            return;
        }
        if let Some(reel) = &mut self.reel {
            ui.paint.fill(room, view::GROUND);
            if let Some((from, to)) = reel.show(ui, room, self.publication.is_some()) {
                self.with("Checking this part of the film", move |p| {
                    Done::Part(p.part(from, to))
                });
            }
            return;
        }
        let manifest = desk.doc.manifest().clone();
        let head = inner.top(24.0);
        ui.bold([head.x, head.y], &desk.doc.title(), look.ink);
        let author = match manifest.author.as_str() {
            "" => String::new(),
            author => format!(" by {author}"),
        };
        let line = inner.top(22.0);
        let words = format!("Version {}{author}", manifest.version);
        ui.say_in(line, &words, look.ink);
        inner.top(8.0);
        let wide = inner.w.min(640.0);
        let about = if manifest.about.is_empty() {
            if look.is_classic() {
                "To add a description, use About on the campaign page."
            } else {
                "To add a description, use About on the All maps page."
            }
        } else {
            &manifest.about
        };
        let tint = if manifest.about.is_empty() {
            look.dim
        } else {
            look.ink
        };
        for row in ui.wrap(about, wide) {
            let line = inner.top(19.0);
            ui.say([line.x, line.y], &row, tint);
        }
        inner.top(12.0);
        let order = manifest.episodes.iter().flat_map(|e| &e.maps);
        for (i, id) in order.enumerate() {
            if inner.h < 60.0 {
                break;
            }
            let title = manifest.maps.iter().find(|m| m.id == *id);
            let title = title.map_or(id.as_str(), |m| m.title.as_str());
            let line = inner.top(19.0);
            ui.say([line.x, line.y], &format!("{}  {title}", i + 1), look.ink);
        }
        inner.top(12.0);
        if let Some(facts) = &self.facts {
            let line = inner.top(19.0);
            ui.say([line.x, line.y], &size(facts.bytes), look.ink);
            for words in facts.warnings.iter().take(4) {
                let line = inner.top(19.0);
                ui.paint.icon("warn", line.x, line.y, 255);
                ui.say_in(
                    area(line.x + 21.0, line.y, line.w - 21.0, 16.0),
                    words,
                    look.ink,
                );
            }
        }
        if !self.left_out.is_empty() {
            let line = inner.top(19.0);
            let words = format!(
                "Left out because the game can't read them: {}",
                self.left_out.join(", ")
            );
            ui.say_in(line, &words, look.dim);
        }
    }

    fn shows_faults(&mut self, ui: &mut Ui, mut inner: Area, desk: &mut Desk) {
        let look = ui.look();
        let head = inner.top(28.0);
        let words = match self.faults.len() {
            1 => "One thing has to be repaired first".to_owned(),
            n => format!("{n} things have to be repaired first"),
        };
        ui.bold([head.x, head.y], &words, look.ink);
        let place = |fault: &Fault| {
            let file = fault.file.clone()?;
            let mut maps = desk.doc.maps();
            let row = maps.find(|m| {
                m.1 == file || file.starts_with(&format!("{}/", m.0.dir)) || file == m.0.dir
            });
            Some((row.map(|m| (m.0.title.clone(), m.1.to_owned())), file))
        };
        let rows: Vec<_> = self.faults.iter().map(place).collect();
        let list = List {
            high: LINE,
            count: self.faults.len(),
            chosen: None,
            lined: true,
        };
        let pick = ui.list("share.faults", inner, &list, |ui, i, line, _| {
            let y = line.y + 4.0;
            ui.paint.icon("err", line.x + 6.0, y, 255);
            let place = match &rows[i] {
                Some((Some((title, _)), _)) => title.clone(),
                Some((None, file)) => file.clone(),
                None => String::new(),
            };
            ui.say_in(area(line.x + 30.0, y, 150.0, 16.0), &place, look.ink);
            let box_ = area(line.x + 190.0, y, line.w - 230.0, 16.0);
            let words = self.faults[i].text.replace('`', "");
            ui.say_in(box_, &words, look.ink);
            ui.hint(&format!("share.fault.{i}"), line, &words, "", Side::Below);
            if matches!(rows[i], Some((Some(_), _))) {
                ui.paint.icon("mid", line.x + line.w - 26.0, y, 255);
            }
        });
        if let Some(pick) = pick
            && let Some((row, file)) = rows[pick.row].clone()
        {
            match row {
                Some((_, plan)) if desk.doc.maps().any(|m| m.1 == plan) => {
                    if work::open_map(&plan, desk) {
                        desk.pane = Some(crate::desk::Pane::Problems);
                    }
                }
                _ if file.ends_with(".luau") => super::papers::open(desk, &file),
                _ => {}
            }
            ui.again();
        }
    }

    pub fn side(&mut self, ui: &mut Ui, mut room: Area, desk: &mut Desk) {
        let foot = room.bottom(FOOT);
        let used = self.used;
        ui.scroll("share.side", room, used, |ui, room, off| {
            let whole = area(room.x, room.y - off, room.w, used.max(room.h));
            self.sheet(ui, whole, desk);
        });
        if self.used != used {
            ui.again();
        }
        let back = area(foot.x + 8.0, foot.y + 4.0, foot.w - 16.0, 24.0);
        if ui.button("share.back", back, "Back", true) || ui.key(keys::ESC).is_some() {
            desk.page = self.from;
            ui.again();
        }
    }

    fn sheet(&mut self, ui: &mut Ui, room: Area, desk: &mut Desk) {
        let mut rest = room;
        if ui.look().is_classic() {
            rest.top(2.0);
        }
        let zip = self.aim == Aim::Zip;
        let name = if zip { "Make ZIP" } else { "Publish" };
        let (high, open) = ui.heading("share", rest, name);
        rest.top(high);
        if !open {
            self.used = 0.0;
            return;
        }
        let mut sheet = Sheet::new(ui, "share", rest);
        let manifest = desk.doc.manifest().clone();
        let ink = sheet.ui.look().ink;
        sheet.says("Id", &[(&desk.doc.id(), ink)], "", "", false);
        if let Some(words) = sheet.words("Version", &manifest.version, "1.0.0", false) {
            campaign::write(desk, "Version", |text| {
                manifest::set(text, "", "version", &words)
            });
        }
        if let Some(words) = sheet.words("Author", &manifest.author, "your name", false) {
            campaign::write(desk, "Author", |text| {
                manifest::set(text, "", "author", &words)
            });
            desk.campaign.author = words.trim().into();
        }
        let levels = self.facts.as_ref().map(|f| f.levels.clone());
        let levels = levels.unwrap_or_default();
        if !zip && !levels.is_empty() {
            let titles: Vec<&str> = levels.iter().map(|l| l.title.as_str()).collect();
            if let Some(to) = sheet.choice("Film of", &titles, Some(self.chosen), false, false) {
                self.chosen = to;
            }
            if let Some(to) = sheet.choice("Difficulty", &LEVELS, Some(self.level), false, false) {
                self.level = to;
            }
        }
        let y = sheet.ends() + 10.0;
        let mut column = area(room.x + 8.0, y, room.w - 16.0, f32::MAX);
        self.says(ui, &mut column, desk);
        self.buttons(ui, &mut column, desk);
        self.used = column.y + 4.0 - room.y;
    }

    fn says(&mut self, ui: &mut Ui, column: &mut Area, desk: &Desk) {
        let look = ui.look();
        let mut lines: Vec<String> = vec![];
        let mut bar = None;
        let mut number = None;
        match &self.step {
            Step::Rest => {
                if let Some(end) = &self.end {
                    lines.extend(end.words.lines().map(str::to_owned));
                } else if self.edits != desk.doc.turns() && self.facts.is_some() {
                    lines.push("The mod has changed since it was checked.".into());
                } else if self.aim == Aim::Publish && self.facts.is_some() {
                    lines.extend(self.site_words());
                }
            }
            Step::Makes(words, part) => {
                if self.aim == Aim::Publish && self.is_shut() {
                    lines.extend(self.site_words());
                }
                lines.push(words.clone());
                bar = Some(*part);
            }
            Step::Waits(words) => lines.push((*words).into()),
            Step::Records(_, said, seconds) => {
                let words = if self.person {
                    "Play to the exit. The film ends with the level."
                } else {
                    "Quarry records the test player's best run to the exit. You can still use your keyboard and mouse."
                };
                lines.push(words.into());
                if *seconds > 0 {
                    lines.push(format!("{} recorded", time(*seconds)));
                }
                if !said.is_empty() {
                    lines.push(folder::shown(said));
                }
            }
            Step::Sends(_, sent) => {
                if let Some((address, code)) = &sent.ask {
                    lines.push(
                        "Your browser asks whether to publish. Check that it shows this number:"
                            .into(),
                    );
                    number = Some(code.clone());
                    lines.push(String::new());
                    lines.push(format!("If no page came up, open {address}"));
                } else if sent.checks {
                    lines.push("Checking ...".into());
                } else if let Some((done, all)) = sent.part {
                    lines.push(format!("Sending, {} of {}", size(done), size(all)));
                    bar = Some(done as f32 / all.max(1) as f32);
                } else {
                    lines.push("Asking nextural.dev".into());
                }
            }
        }
        for words in lines {
            if words.is_empty()
                && let Some(code) = number.take()
            {
                let box_ = column.top(34.0);
                ui.paint.fill(box_, look.field);
                ui.paint.frame(box_, look.line2);
                let wide = ui.wide(&code);
                ui.bold(
                    [box_.x + (box_.w - wide) / 2.0, box_.y + 9.0],
                    &code,
                    look.ink,
                );
                column.top(8.0);
                continue;
            }
            for row in ui.wrap(&words, column.w) {
                let line = column.top(18.0);
                ui.say([line.x, line.y], &row, look.ink);
            }
            column.top(6.0);
        }
        if let Some(part) = bar {
            ui.progress(column.top(12.0), part);
            column.top(8.0);
        }
    }

    fn is_shut(&self) -> bool {
        self.open == Some(Open::None) || self.never.is_some()
    }

    fn site_words(&self) -> Vec<String> {
        let id = self.facts.as_ref().map_or("", |f| f.id.as_str());
        let version = self.facts.as_ref().map_or("", |f| f.version.as_str());
        if let Some(why) = &self.never {
            return vec![
                why.clone(),
                "Use Make ZIP to pack your mod for friends.".into(),
            ];
        }
        match self.open {
            None if self.asked => vec![
                "No reply from nextural.dev. You can record the film now and publish later.".into(),
            ],
            None => vec![],
            Some(Open::None) => vec![
                CLOSED.into(),
                "Use Make ZIP to pack your mod for friends.".into(),
            ],
            Some(Open::Owner) => {
                vec!["At the moment only the owner of nextural.dev can publish.".into()]
            }
            Some(Open::All) if self.known => {
                vec![format!("Version {version} of {id} is already public.")]
            }
            Some(Open::All) => vec![],
        }
    }

    fn buttons(&mut self, ui: &mut Ui, column: &mut Area, desk: &mut Desk) {
        let mut press = |ui: &mut Ui, name: &str, words: &str, live: bool| {
            let box_ = column.top(24.0);
            column.top(5.0);
            ui.button(&format!("share.{name}"), box_, words, live)
        };
        if self.is_busy() {
            let waits = matches!(self.step, Step::Waits(_));
            if press(ui, "stop", "Stop", !waits) {
                self.stop();
            }
            return;
        }
        let old = self.edits != desk.doc.turns();
        let page = self.end.as_ref().and_then(|e| e.page.clone());
        if let Some(page) = page
            && press(ui, "open", "Open the page", true)
        {
            open_link(&page);
        }
        if self.aim == Aim::Zip {
            if let Some(zip) = self.zip.clone() {
                if self.end.is_some()
                    && let Some(folder) = zip.path.parent()
                    && press(ui, "folder", "Show the folder", true)
                {
                    open_link(&folder.display().to_string());
                }
                if press(ui, "again", "Make it again", true) {
                    self.begin(desk);
                }
            }
            if press(ui, "publish", "Publish...", true) {
                self.publish(desk);
            }
            return;
        }
        if self.publication.is_none() || old || !self.faults.is_empty() {
            if press(ui, "again", "Check again", true) {
                self.asks(desk);
                self.begin(desk);
            }
            if old || !self.faults.is_empty() {
                return;
            }
        }
        if self.known && self.end.is_none() {
            let next = next_version(&desk.doc.manifest().version);
            if press(ui, "version", &format!("Make it version {next}"), true) {
                campaign::write(desk, "Version", |text| {
                    manifest::set(text, "", "version", &next)
                });
                self.asks(desk);
                self.begin(desk);
                return;
            }
        }
        if self.known {
            return;
        }
        let can = self.publication.is_some();
        let may = can && matches!(self.open, Some(Open::All | Open::Owner));
        let level = self.facts.as_ref().and_then(|f| f.levels.get(self.chosen));
        let ends = !self.old && level.is_some_and(|l| l.ends);
        let shut = self.is_shut();
        if shut && press(ui, "zip", "Make ZIP...", can) {
            desk.order(Do::MakeZip);
            return;
        }
        if self.never.is_some() {
            return;
        }
        if let Some(reel) = &self.reel {
            let good = reel.fault.is_none();
            if press(ui, "send", "Publish", may && good) {
                self.send(true);
            } else if press(ui, "pilot", "Again", ends) {
                self.film(false, desk);
            } else if press(ui, "person", "Play it myself", !self.old) {
                self.film(true, desk);
            }
        } else if press(ui, "pilot", "Make the film", can && ends) {
            self.film(false, desk);
        } else if press(
            ui,
            "person",
            "Play it myself",
            can && level.is_some() && !self.old,
        ) {
            self.film(true, desk);
        }
        if shut {
            return;
        }
        if press(ui, "plain", "Publish without a film", may) {
            self.send(false);
        }
        column.top(6.0);
        let look = ui.look();
        let line = column.top(18.0);
        ui.say(
            [line.x, line.y],
            "A word to the owner, if you like",
            look.dim,
        );
        let style = Field {
            hint: "one line",
            ..Field::default()
        };
        if let Some(words) = ui.field("share.say", column.top(22.0), &self.say, &style) {
            self.say = words.chars().take(500).collect();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_marked_for_removal_is_unavailable() -> Result<(), String> {
        let root = nxrun::files::Scratch(std::env::temp_dir().join(nxrun::files::unused()));
        std::fs::create_dir_all(&root.0).map_err(|e| e.to_string())?;
        let folder = crate::doc::disk::create(&root.0, "demo", &crate::doc::starts::ALL[1], "")?;
        let mut doc = crate::doc::Doc::at(root.0.join("home"));
        doc.open(&folder)?;
        let mut from = doc.snapshot().ok_or("no snapshot")?;
        let file = "mapskin/paint.png";
        std::fs::create_dir_all(folder.join("mapskin")).map_err(|e| e.to_string())?;
        std::fs::write(folder.join(file), []).map_err(|e| e.to_string())?;
        let has = |s: &Snapshot| {
            shared_pictures(s, &root.0, "")
                .textures()
                .any(|n| n == "paint")
        };
        assert!(has(&from));
        from.gone.insert(file.into());
        assert!(!has(&from));
        Ok(())
    }

    #[test]
    fn a_zip_made_while_the_maps_build_is_kept() -> std::io::Result<()> {
        let path = std::env::temp_dir().join(format!("quarry-late-{}.zip", std::process::id()));
        let mut zip = Zip {
            path,
            replace: false,
        };
        zip.write(b"first")?;
        let second = zip.write(b"second");
        let kept = std::fs::read(&zip.path)?;
        zip.replace = true;
        zip.write(b"third")?;
        let replaced = std::fs::read(&zip.path)?;
        std::fs::remove_file(zip.path)?;
        assert!(second.is_err());
        assert_eq!(kept, b"first");
        assert_eq!(replaced, b"third");
        Ok(())
    }

    #[test]
    fn a_zip_never_lands_in_the_mod_itself() {
        let to = |zip: &str| beside(zip.into(), Some(Path::new("/a/my_map")));
        assert_eq!(to("/a/my_map/b.zip"), PathBuf::from("/a/b.zip"));
        assert_eq!(
            to("/a/my_map-1.0.0.zip"),
            PathBuf::from("/a/my_map-1.0.0.zip")
        );
        assert_eq!(to("/c/b.zip"), PathBuf::from("/c/b.zip"));
    }

    #[test]
    fn a_site_without_uploads_is_named_and_the_zip_too() {
        let share = Share {
            asked: true,
            open: Some(Open::None),
            ..Share::default()
        };
        let words = share.site_words().join(" ");
        assert!(words.contains("not open yet") && words.contains("Make ZIP"));
        let share = Share {
            open: None,
            ..share
        };
        assert!(share.site_words()[0].contains("No reply from nextural.dev."));
        let share = Share {
            never: Some("This Windows is too old.".into()),
            ..share
        };
        let words = share.site_words().join(" ");
        assert!(words.contains("too old") && words.contains("Make ZIP"));
        assert!(share.is_shut() && !words.contains("later"));
    }

    #[test]
    fn a_public_version_gets_the_next_number() {
        assert_eq!(next_version("1.0.9"), "1.0.10");
        assert_eq!(next_version("2.3.0"), "2.3.1");
        assert_eq!(next_version("x"), "1.0.1");
        assert_eq!((time(5), time(125)), ("0:05".into(), "2:05".into()));
    }
}
