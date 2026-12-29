mod show;
mod steps;

use super::play::{State, misses};
use super::{Part, browser, fresh, space};
use crate::commands::Do;
use crate::desk::{Desk, Kind, Page, Tool};
use crate::files::Files;
use crate::keys;
use crate::look::Theme;
use crate::paint::Area;
use crate::plan::kinds::{Group, KINDS};
use crate::plan::{Place, rows, size};
use crate::tools::{connect, draft, room, thing};
use crate::ui::Ui;
use crate::view;
use crate::window::Button;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use steps::Target;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hand {
    Select,
    Room,
    Light,
    Connect,
    Texture,
    Thing(&'static str),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mark {
    Rock,
    Beside,
    Middle,
    West,
    EastWall,
    BeforeStart,
    BeforeExit,
    Exit,
    EnemyThenDoor,
    Place(&'static str),
}

pub struct Step {
    pub word: &'static str,
    pub says: &'static str,
    pub hand: Hand,
    pub mark: Mark,
}

pub struct Chapter {
    pub title: &'static str,
    pub steps: &'static [Step],
}

const fn step(word: &'static str, says: &'static str, hand: Hand, mark: Mark) -> Step {
    Step {
        word,
        says,
        hand,
        mark,
    }
}

pub const FIRST: [Step; 8] = [
    step(
        "room",
        "Everything is rock. Drag a box here to cut out a room.",
        Hand::Room,
        Mark::Rock,
    ),
    step(
        "light",
        "It is dark in there. Click where a lamp should hang.",
        Hand::Light,
        Mark::Middle,
    ),
    step(
        "inside",
        "Hold the right button in the 3D picture. Then fly with W A S D.",
        Hand::Select,
        Mark::Place("3D"),
    ),
    step(
        "start",
        "Click where the player starts. Drag the way he should look.",
        Hand::Thing("start"),
        Mark::West,
    ),
    step(
        "exit",
        "Now the way out. Click the wall at the other end.",
        Hand::Thing("exit"),
        Mark::EastWall,
    ),
    step(
        "gun",
        "Give him a shotgun. Click in front of him.",
        Hand::Thing("gun_shotgun"),
        Mark::BeforeStart,
    ),
    step(
        "enemy",
        "Put an enemy near the exit. Another kind is in the list.",
        Hand::Thing("beast_brute"),
        Mark::BeforeExit,
    ),
    step(
        "play",
        "Play it. Walk with W A S D and press the exit with E.",
        Hand::Select,
        Mark::Place("map.play"),
    ),
];

pub const CHAPTERS: [Chapter; 3] = [
    Chapter {
        title: "A second room behind a locked door",
        steps: &[
            step(
                "second",
                "Cut a second room beside it. The door comes by itself.",
                Hand::Room,
                Mark::Beside,
            ),
            step(
                "moves",
                "Drag the exit into the new room.",
                Hand::Select,
                Mark::Exit,
            ),
            step(
                "foe",
                "Put an enemy into the first room.",
                Hand::Thing("beast_brute"),
                Mark::BeforeExit,
            ),
            step(
                "opens",
                "Click the enemy, then the door. It opens when he is dead.",
                Hand::Connect,
                Mark::EnemyThenDoor,
            ),
        ],
    },
    Chapter {
        title: "Walls and light",
        steps: &[
            step(
                "walls",
                "Pick a texture. Then right click the walls in 3D.",
                Hand::Texture,
                Mark::Place("browser"),
            ),
            step(
                "colour",
                "Give the lamp a colour.",
                Hand::Select,
                Mark::Place("values.colour"),
            ),
        ],
    },
    Chapter {
        title: "Keep it and hand it on",
        steps: &[
            step(
                "save",
                "Press Ctrl+S to save it.",
                Hand::Select,
                Mark::Place("file.save"),
            ),
            step(
                "zip",
                "File, Make ZIP. Send that file to a friend.",
                Hand::Select,
                Mark::Place("menu.file"),
            ),
        ],
    },
];

pub const LAST: usize = CHAPTERS.len();
const TRIES: u8 = 4;
const ROOM: usize = 0;
const FOES: usize = 2;
const GOES: [&str; LAST] = ["tour.go.0", "tour.go.1", "tour.go.2"];

const SMALL: &str = "He would not fit. Pull further.";
const APART: &str = "Move it beside the first. Then a door fits.";
const INSIDE: &str = "Inside a room, please.";
const QUICK: &str = "He is quick there. A little further away is better.";
const WALK: &str = "Now fly with W A S D, or turn the wheel.";
const TOOK: &str = "That took the texture off the wall. The right button puts one on.";
const STONES: &str = "stone";
const PULL: &str = "Hold the button down and pull to the other corner.";
const HOLD: &str = "Hold the right button while you press W.";
const WRONG: &str = "That was the left button. Use the right one.";
const THERE: &str = "Over there, in the 3D picture.";
const TAKEN: &str = "The next steps need it, so Quarry did it for you.";
const STAYS: Duration = Duration::from_secs(9);
const HIDDEN: &str = "The room is only hidden. U shows it again.";

fn is_extra(word: &str) -> bool {
    word == "foe"
}

fn steps(chapter: usize) -> &'static [Step] {
    match chapter {
        0 => &FIRST,
        n => CHAPTERS.get(n - 1).map_or(&[], |c| c.steps),
    }
}

fn step_at(at: (usize, usize)) -> Option<&'static Step> {
    steps(at.0).get(at.1)
}

#[derive(Default)]
pub struct Shared {
    pub done: bool,
    pub at: Option<(usize, usize)>,
    pub home: Option<PathBuf>,
    pub ticks: u8,
    pub wants: Option<Kind>,
    pub covers: Vec<Area>,
    shown: bool,
    map: Option<String>,
    left: Option<(usize, usize)>,
    past: HashSet<&'static str>,
    again: Option<&'static str>,
    resumes: bool,
}

impl Shared {
    pub fn on(&self) -> bool {
        self.shown
    }

    pub fn is_open(&self, desk: &Desk) -> bool {
        self.home.is_some() && self.home.as_deref() == desk.doc.folder()
    }

    pub fn read(&mut self, words: &str) {
        let parts: Vec<&str> = words.splitn(4, ' ').collect();
        let [chapter, step, ticks, folder] = parts.as_slice() else {
            return;
        };
        let (Ok(chapter), Ok(step), Ok(ticks)) = (
            chapter.parse::<usize>(),
            step.parse::<usize>(),
            ticks.parse::<u8>(),
        ) else {
            return;
        };
        if chapter <= LAST && step <= steps(chapter).len() && !folder.is_empty() {
            self.at = Some((chapter, step));
            self.ticks = ticks & 7;
            self.home = Some(folder.into());
            self.resumes = true;
        }
    }

    pub fn write(&self) -> Option<String> {
        let (chapter, step) = self.at?;
        let home = self.home.as_ref()?.to_str()?;
        let plain = !home.contains(['\n', '\r']);
        plain.then(|| format!("{chapter} {step} {} {home}", self.ticks))
    }

    pub fn goes_on(&self) -> Option<String> {
        let (chapter, step) = self.at?;
        let there = self.home.as_ref()?.join(crate::doc::disk::MANIFEST);
        let all = steps(chapter);
        let count = all.iter().filter(|s| !is_extra(s.word)).count();
        there.is_file().then(|| {
            let words = "Go on with your first map";
            if chapter == 0 && step < all.len() {
                format!("{words}, step {} of {count}", step + 1)
            } else {
                words.into()
            }
        })
    }

    pub fn forgets(&mut self) {
        (self.at, self.left, self.home) = (None, None, None);
    }

    fn is_here(&self, desk: &Desk) -> bool {
        let map = desk.doc.map();
        self.at.is_some()
            && desk.page == Page::Map
            && self.is_open(desk)
            && map.is_some()
            && (self.map.is_none() || self.map.as_deref() == map)
    }
}

struct Slip {
    words: String,
    at: Option<[f32; 2]>,
    since: Instant,
}

#[derive(Default)]
pub struct Tour {
    begun: Option<(usize, usize)>,
    chapter: Option<usize>,
    looks: steps::Looks,
    kept: Option<Value>,
    eye: Option<space::Shared>,
    last: Option<space::Shared>,
    turned: bool,
    slip: Option<Slip>,
    heard: u64,
    seen: Option<(PathBuf, String)>,
    tries: u8,
    helps: bool,
    helped: bool,
    grabs: bool,
    near: bool,
    side: Option<(usize, usize)>,
    stands: Option<([f64; 4], Area)>,
    views: Vec<(Kind, Area)>,
    pressed: Option<(Button, Option<Kind>, u64)>,
    tells: Option<&'static str>,
    extra: bool,
    links: Vec<show::Link>,
    page: Option<Area>,
    bye: Option<show::Bye>,
    stood: Option<[f32; 2]>,
}

fn target(step: &Step, desk: &Desk) -> Option<Target> {
    let plan = desk.doc.kept();
    let spots = || steps::spots(plan);
    Some(match step.mark {
        Mark::Rock | Mark::Beside => Target::Pull(steps::beside(plan)),
        Mark::Middle => Target::Spot(size::middle(steps::first(plan)?.limits)),
        Mark::West => {
            let room = steps::first(plan)?.limits;
            let at = steps::start_in(room);
            let side = steps::far_side(room, at);
            Target::Look(at, steps::towards(at, side, 3.0 * steps::SQUARE))
        }
        Mark::EastWall => Target::Wall(spots()?.wall),
        Mark::BeforeStart => Target::Spot(spots()?.gun),
        Mark::BeforeExit => Target::Spot(spots()?.enemy),
        Mark::Exit => {
            let from = steps::spot(plan, "exit")?;
            let (_, _, to) = steps::exit_next(plan)?;
            Target::Carry(steps::around(from, steps::SQUARE * 0.75), to)
        }
        Mark::EnemyThenDoor => {
            let (foe, _) = steps::enemy(plan)?;
            if desk.doc.is_chosen(&foe) {
                Target::Body(steps::door(plan)?)
            } else {
                Target::Body(foe)
            }
        }
        Mark::Place("3D") => Target::View(Kind::Space),
        Mark::Place("browser") if is_picked(desk) => Target::View(Kind::Space),
        Mark::Place("browser") => Target::Part("browser.tiles"),
        Mark::Place(name) => Target::Part(name),
    })
}

fn wall_of(desk: &Desk) -> String {
    let plan = desk.doc.kept();
    let own = steps::first(plan).and_then(|r| rows::row(plan, &r.place));
    let own = own.map(|row| rows::word(row, "wall")).unwrap_or_default();
    let whole = rows::word(plan, "wall");
    let all = [own, whole, "tile514"];
    let first = all.into_iter().find(|w| !w.is_empty());
    first.unwrap_or_default().to_owned()
}

fn is_picked(desk: &Desk) -> bool {
    !desk.column.texture.is_empty() && desk.column.texture != wall_of(desk)
}

fn in_hand(step: &Step, desk: &Desk) -> bool {
    let own = thing::kind(desk);
    match step.hand {
        Hand::Select => step.word != "moves" || desk.tool == Tool::Select,
        Hand::Room => desk.tool == Tool::Room && desk.strip.room == ROOM,
        Hand::Light => desk.tool == Tool::Light,
        Hand::Connect => desk.tool == Tool::Connect,
        Hand::Texture => desk.tool == Tool::Texture,
        Hand::Thing(kind) => {
            let group = KINDS.iter().find(|k| k.kind == kind).map(|k| k.group);
            let same = match group {
                Some(Group::Ends) | None => own.kind == kind,
                Some(group) => own.group == group,
            };
            desk.tool == Tool::Thing && same
        }
    }
}

fn hand(step: &Step, desk: &mut Desk) {
    desk.column.tab = 0;
    let plan = desk.doc.kept().clone();
    match step.hand {
        Hand::Select => desk.tool = Tool::Select,
        Hand::Room => {
            desk.tool = Tool::Room;
            desk.strip.room = ROOM;
            desk.strip.lit = step.word != "room";
        }
        Hand::Light => desk.tool = Tool::Light,
        Hand::Connect => {
            desk.tool = Tool::Connect;
            desk.doc.choose(&[]);
        }
        Hand::Texture => {
            desk.tool = Tool::Texture;
            desk.doc.choose(&[]);
            if !desk.skins.stock.is_empty() && !is_picked(desk) {
                desk.browser.from = browser::GAME;
                desk.browser.find = STONES.into();
            }
        }
        Hand::Thing(kind) => {
            desk.tool = Tool::Thing;
            if let Some(at) = steps::kind(kind) {
                thing::take(desk, at);
                desk.column.group = if KINDS[at].group == Group::Enemies {
                    FOES
                } else {
                    0
                };
            }
        }
    }
    let spots = steps::spots(&plan);
    desk.strip.angle = match step.word {
        "start" => spots.map_or(0.0, |s| s.looks),
        "enemy" | "foe" => spots.map_or(0.0, |s| s.back),
        _ => 0.0,
    };
    match step.word {
        "light" | "second" => desk.doc.choose(&[]),
        "moves" => desk.doc.choose(&[Place::whole("exit")]),
        "colour" => desk.doc.choose(&[Place::row("lights", 0)]),
        _ => {}
    }
}

fn loose(desk: &mut Desk) {
    desk.strip.lit = true;
    desk.strip.angle = 0.0;
    desk.tour.wants = None;
    desk.tour.covers.clear();
}

fn turned(a: &space::Shared, b: &space::Shared) -> f64 {
    let yaw = ((a.yaw - b.yaw + 180.0).rem_euclid(360.0) - 180.0).abs();
    yaw.max((a.pitch - b.pitch).abs())
}

fn moved(a: &space::Shared, b: &space::Shared) -> f64 {
    let by = [0, 1, 2].map(|i| (a.at[i] - b.at[i]).powi(2));
    by.iter().sum::<f64>().sqrt()
}

impl Tour {
    fn step(&self, desk: &Desk) -> Option<&'static Step> {
        desk.tour.at.and_then(step_at)
    }

    fn slips(&mut self, words: &str, at: [f32; 2]) {
        self.helps = true;
        self.slip = Some(Slip {
            words: words.into(),
            at: (at[0] >= 0.0).then_some(at),
            since: Instant::now(),
        });
    }

    fn quiets(&mut self, ui: &mut Ui) {
        let Some(slip) = self.slip.as_ref().filter(|s| s.words != HIDDEN) else {
            return;
        };
        let since = slip.since.elapsed();
        if ui.acts() || since >= STAYS {
            self.slip = None;
            ui.again();
        } else {
            ui.wake_in(STAYS - since);
        }
    }

    fn slipped(&mut self, step: &Step, ui: &mut Ui, desk: &Desk) {
        let version = desk.doc.version();
        if let Some(which) = ui.presses() {
            let on_words = desk.tour.covers.iter().any(|a| a.has(ui.mouse));
            let kind = self.views.iter().find(|v| v.1.has(ui.mouse)).map(|v| v.0);
            let kind = kind.filter(|_| !on_words);
            self.pressed = Some((which, kind, version));
            return;
        }
        let looks = step.word == "inside";
        if looks && !ui.is_held() && ui.is_down('w' as u32) && self.slip.is_none() {
            self.slips(HOLD, ui.mouse);
            return;
        }
        if ui.is_held() {
            return;
        }
        let Some((which, kind, was)) = self.pressed.take() else {
            return;
        };
        if was != version || draft::is_on(desk) || self.slip.is_some() {
            return;
        }
        let words = match (step.word, which, kind) {
            ("room" | "second", Button::Left, Some(Kind::Top)) => PULL,
            ("inside", Button::Left, Some(Kind::Space)) => WRONG,
            ("inside", Button::Right, Some(kind)) if kind != Kind::Space => {
                ui.shut_popup();
                THERE
            }
            ("inside", Button::Right, Some(Kind::Space)) if !self.turned => {
                ui.shut_popup();
                HOLD
            }
            _ => return,
        };
        self.slips(words, ui.mouse);
    }

    pub fn keys(&mut self, ui: &mut Ui, desk: &mut Desk) {
        if self.bye.is_some() && ui.acts() {
            self.bye = None;
        }
        if !desk.tour.shown {
            return;
        }
        let mut hit = None;
        for link in self.links.iter_mut().filter(|l| l.live) {
            let touch = ui.touch(link.name, link.area);
            link.over = touch.over;
            link.down = touch.over && touch.held.is_some();
            let pushed = ui.pushed(link.name);
            self.helps |= ui.has_focus(link.name);
            if touch.click || pushed {
                hit = Some(link.name);
            }
        }
        if let Some(page) = self.page {
            ui.touch("tour.page", page);
            ui.wheel(page);
        }
        if let Some(name) = hit {
            self.acts(name, desk);
            ui.again();
        } else if self.may_end(ui, desk) && ui.key(keys::ESC).is_some() {
            self.ends(desk);
            ui.again();
        }
    }

    fn may_end(&self, ui: &Ui, desk: &Desk) -> bool {
        let path = desk.tool == Tool::Room && desk.strip.room != ROOM;
        let half = desk.tool == Tool::Connect && !desk.doc.chosen().is_empty();
        let busy = desk.aims().is_some() || desk.preview.is_some() || self.grabs;
        let draws = draft::is_on(desk) || desk.doc.is_sketch() || ui.is_held();
        !(path || half || busy || draws)
    }

    fn acts(&mut self, name: &'static str, desk: &mut Desk) {
        let Some((chapter, at)) = desk.tour.at else {
            return;
        };
        if draft::is_on(desk) {
            draft::keep(desk);
        }
        self.slip = None;
        let step = step_at((chapter, at));
        match name {
            "tour.back" if at == 0 => desk.tour.at = Some((0, FIRST.len())),
            "tour.back" => {
                if let Some(before) = step_at((chapter, at - 1)) {
                    desk.tour.past.remove(before.word);
                    desk.tour.again = Some(before.word);
                    self.kept = Some(steps::print(before.word, desk.doc.kept()));
                }
            }
            "tour.skip" => {
                desk.tour.again = None;
                if let Some(step) = step {
                    let needed =
                        ["room", "light", "start", "exit", "second", "foe"].contains(&step.word);
                    if needed && !steps::is_done(step.word, desk.doc.kept(), &self.looks) {
                        self.does(step, desk);
                        self.tells = Some(TAKEN);
                    }
                    desk.tour.past.insert(step.word);
                }
            }
            "tour.take" => {
                if let Some(step) = step {
                    self.prepares(step, desk);
                }
            }
            "tour.do" => {
                if let Some(step) = step {
                    self.helped = true;
                    self.does(step, desk);
                }
            }
            "tour.end" | "tour.enough" => self.ends(desk),
            "tour.game" => desk.order(Do::Game),
            "tour.stop" => desk.order(Do::StopPlay),
            name => {
                if let Some(n) = GOES.iter().position(|g| *g == name) {
                    for step in steps(n + 1) {
                        desk.tour.past.remove(step.word);
                    }
                    desk.tour.at = Some((n + 1, 0));
                    self.chapter = None;
                }
            }
        }
    }

    fn ends(&mut self, desk: &mut Desk) {
        desk.tour.left = desk.tour.at.take();
        desk.tour.again = None;
        desk.tour.shown = false;
        loose(desk);
        self.bye = self.stood.map(show::Bye::new);
        self.links.clear();
        self.page = None;
        self.slip = None;
        self.begun = None;
    }

    fn does(&mut self, step: &'static Step, desk: &mut Desk) {
        let plan = desk.doc.kept().clone();
        let spots = steps::spots(&plan);
        let puts = |desk: &mut Desk, kind: &str, at: [f64; 3], angle: f64| {
            let kind = steps::kind(kind).and_then(|at| KINDS.get(at));
            if let Some(place) = kind.and_then(|k| thing::put(desk, k, at, angle)) {
                desk.doc.choose(&[place]);
            }
        };
        match (step.word, spots) {
            ("room" | "second", _) => room::cut(desk, steps::beside(&plan)),
            ("light", _) => {
                if let Some(room) = steps::first(&plan) {
                    room::hangs(desk, room.limits);
                }
            }
            ("inside", _) => {
                if let Some(room) = steps::first(&plan) {
                    view::look_at(desk, room.limits, true);
                }
                desk.tour.past.insert(step.word);
            }
            ("start", Some(s)) => puts(desk, "start", s.start, s.looks),
            ("exit", Some(s)) => puts(desk, "exit", s.exit, s.back),
            ("gun", Some(s)) => puts(desk, "gun_shotgun", s.gun, 0.0),
            ("enemy" | "foe", Some(s)) => puts(desk, "beast_brute", s.enemy, s.back),
            ("play", _) => desk.order(Do::PlayStart),
            ("moves", _) => {
                if let Some((at, angle, _)) = steps::exit_next(&plan) {
                    puts(desk, "exit", at, angle);
                }
            }
            ("opens", _) => {
                if let (Some((foe, _)), Some(door)) = (steps::enemy(&plan), steps::door(&plan)) {
                    connect::join(desk, &[foe], door);
                }
            }
            ("walls", _) => {
                let wall = wall_of(desk);
                let floor = rows::word(&plan, "floor").to_owned();
                let usual = if floor.is_empty() { "tile356" } else { &floor };
                let own = desk.column.texture.clone();
                let new = if is_picked(desk) { &own } else { usual };
                if let Some(room) = steps::first(&plan).filter(|_| *new != wall) {
                    desk.doc.change(&format!("Put {new} on"), |plan| {
                        if let Some(row) = rows::row_mut(plan, &room.place) {
                            row["wall"] = json!(new);
                        }
                    });
                }
            }
            ("colour", _) => {
                desk.doc.change("Colour of the light", |plan| {
                    if let Some(row) = rows::row_mut(plan, &Place::row("lights", 0)) {
                        row["color"] = json!([1, 0.55, 0.2]);
                    }
                });
            }
            ("save", _) => desk.order(Do::Save),
            ("zip", _) => desk.order(Do::MakeZip),
            _ => {}
        }
        if desk.doc.kept() == &plan && self.kept.is_some() {
            self.kept = Some(json!(null));
        }
        self.last = Some(desk.space);
    }

    fn prepares(&mut self, step: &'static Step, desk: &mut Desk) {
        let top = matches!(
            target(step, desk),
            Some(
                Target::Pull(_)
                    | Target::Spot(_)
                    | Target::Look(..)
                    | Target::Wall(_)
                    | Target::Carry(..)
                    | Target::Body(_)
            )
        );
        desk.tour.wants = top.then_some(Kind::Top);
        if top {
            match desk.theme {
                Theme::Classic => {}
                Theme::Above => desk.sight.main = Kind::Top,
                Theme::Inside => {
                    desk.sight.flat = Kind::Top;
                    desk.sight.open = desk.sight.open.filter(|open| *open);
                }
            }
        }
        desk.shown.rooms = true;
        desk.shown.lights = true;
        desk.shown.doors = true;
        desk.shown.enemies = true;
        desk.shown.items = true;
        if desk.doc.hidden().iter().any(|p| p.list == "rooms") {
            desk.doc.show_all();
        }
        hand(step, desk);
        self.tries = TRIES;
        self.side = None;
    }

    fn begins(&mut self, at: (usize, usize), step: &'static Step, desk: &mut Desk) {
        let came = self.begun.and_then(step_at).map(|s| s.word);
        self.extra |= is_extra(step.word);
        let plan = desk.doc.kept().clone();
        self.begun = Some(at);
        self.slip = None;
        self.helps = std::mem::take(&mut self.helped);
        self.eye = Some(desk.space);
        self.last = self.eye;
        self.turned = false;
        if at == (0, 0) && steps::first(&plan).is_none() {
            desk.grid.on = true;
            desk.grid.snap = true;
            desk.grid.size = steps::SQUARE as u32;
            self.near = true;
        }
        if step.word == "play" && desk.play.state == State::Rest {
            desk.play.played = false;
        }
        self.prepares(step, desk);
        let shape = desk.live.shape.clone();
        if !view::walk::is_in_air(&shape.geometry, desk.space.at)
            && let Some(room) = steps::first(&plan)
        {
            view::look_at(desk, room.limits, true);
            self.eye = Some(desk.space);
            self.last = self.eye;
        }
        if came == Some("walls") && desk.browser.find == STONES {
            desk.browser.find.clear();
            desk.browser.from = 0;
        }
        if came == Some("enemy") && steps::is_quick(&plan) {
            self.slips(QUICK, [-1.0; 2]);
        }
        if let Some(words) = self.tells.take() {
            self.slips(words, [-1.0; 2]);
            self.helps = false;
        }
    }

    fn hears(&mut self, ui: &Ui, desk: &mut Desk) {
        if std::mem::replace(&mut self.heard, desk.status.count) == desk.status.count {
            return;
        }
        let said = desk.status.said.clone();
        if desk.tour.at.is_none() || !desk.tour.is_open(desk) {
            return;
        }
        let word = self.step(desk).map_or("", |s| s.word);
        if said.contains(".zip is ready") {
            desk.tour.past.insert("zip");
        } else if said == room::NOT_HERE {
            self.slips(&said, ui.mouse);
        } else if said == "Click inside a room." {
            self.slips(INSIDE, ui.mouse);
        } else if word == "walls" && said.starts_with("Right click puts ") {
            self.slips(TOOK, ui.mouse);
        } else if word == "play" && desk.play.state == State::Rest && desk.play.failed {
            self.slips(&said, [-1.0; 2]);
        }
    }

    fn draws(&mut self, step: &'static Step, ui: &Ui, desk: &mut Desk) {
        if !desk.draft.rests || draft::list(desk) != Some("rooms") || ui.is_held() {
            return;
        }
        let Some(limits) = draft::limits(desk) else {
            return;
        };
        let small = !steps::fits(limits);
        let door = desk.draft.more.iter().any(|(list, _)| *list == "doors");
        if small || step.word == "second" && !door {
            draft::drop(desk);
            self.slips(if small { SMALL } else { APART }, ui.mouse);
        } else {
            self.slip = None;
            draft::keep(desk);
        }
    }

    fn flies(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let (Some(eye), now) = (self.eye, desk.space) else {
            return;
        };
        let last = self.last.replace(now).unwrap_or(now);
        self.turned |= turned(&eye, &now) >= 15.0;
        let still = moved(&last, &now) < 0.01 && turned(&last, &now) < 0.01;
        if ui.is_held() || !still || !self.turned {
            return;
        }
        if moved(&eye, &now) >= steps::SQUARE {
            desk.tour.past.insert("inside");
        } else if self.slip.is_none() {
            self.slips(WALK, ui.mouse);
        }
    }

    fn watches(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let Some(step) = self.step(desk) else {
            return;
        };
        self.draws(step, ui, desk);
        self.slipped(step, ui, desk);
        match step.word {
            "inside" => self.flies(ui, desk),
            "light" => {
                let plan = desk.doc.kept();
                let some = plan["lights"].as_array().is_some_and(|l| !l.is_empty());
                let done = steps::is_done("light", plan, &self.looks);
                if some && !done && desk.doc.undo_words() == Some("New light") {
                    desk.doc.undo();
                    self.slips(INSIDE, ui.mouse);
                }
            }
            "play" if desk.play.played && desk.play.state == State::Rest => {
                desk.tour.past.insert("play");
            }
            _ => {}
        }
        let hidden = desk.doc.hidden().iter().any(|p| p.list == "rooms");
        let says = self.slip.as_ref().is_some_and(|s| s.words == HIDDEN);
        if hidden && !says {
            self.slips(HIDDEN, [-1.0; 2]);
        } else if says && !hidden {
            self.slip = None;
        }
    }

    fn goes_on(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let Some((chapter, at)) = desk.tour.at else {
            return;
        };
        let all = steps(chapter);
        if at >= all.len() && misses(desk).is_some() && !ui.is_held() && !desk.doc.is_sketch() {
            for word in ["room", "start", "exit"] {
                desk.tour.past.remove(word);
            }
            desk.tour.at = Some((0, 0));
            ui.again();
            return;
        }
        if at >= all.len() {
            if self.begun != Some((chapter, at)) {
                self.begun = Some((chapter, at));
                self.side = None;
                self.tries = TRIES;
                desk.tool = Tool::Select;
                loose(desk);
            }
            return;
        }
        if ui.is_held() || desk.doc.is_sketch() {
            return;
        }
        let plan = desk.doc.kept().clone();
        if self.chapter.replace(chapter) != Some(chapter) {
            self.looks = steps::looks(&plan);
            self.extra = false;
        }
        if std::mem::take(&mut desk.tour.resumes) {
            for step in &all[..at] {
                if !steps::is_done(step.word, &plan, &self.looks) {
                    desk.tour.past.insert(step.word);
                }
            }
        }
        let saved = !desk.doc.is_unsaved();
        let looks = &self.looks;
        let done = |word: &str| steps::is_done(word, &plan, looks) || word == "save" && saved;
        if let Some(word) = desk.tour.again {
            let anew = self.kept.as_ref() != Some(&steps::print(word, &plan));
            if desk.tour.past.contains(word) || anew && done(word) {
                desk.tour.again = None;
            }
        }
        let next = |desk: &Desk| {
            let open = |s: &Step| match desk.tour.again {
                Some(word) => s.word == word,
                None => {
                    !desk.tour.past.contains(s.word) && !done(s.word) && steps::can(s.word, &plan)
                }
            };
            all.iter().position(open).unwrap_or(all.len())
        };
        let mut to = next(desk);
        if all.get(to).is_some_and(|s| s.word == "play") && misses(desk).is_some() {
            for word in ["room", "start", "exit"] {
                desk.tour.past.remove(word);
            }
            to = next(desk);
        }
        let Some(step) = all.get(to) else {
            if chapter == 0 {
                desk.tour.done = true;
            } else {
                desk.tour.ticks |= 1 << (chapter - 1);
            }
            desk.tour.at = Some((0, FIRST.len()));
            if desk.tour.ticks == 7 && chapter > 0 {
                self.ends(desk);
            }
            ui.again();
            return;
        };
        if self.begun == Some((chapter, to)) {
            return;
        }
        if desk.live.is_fresh(&desk.doc) {
            desk.tour.at = Some((chapter, to));
            self.begins((chapter, to), step, desk);
            ui.again();
        }
    }

    fn empty(&mut self, desk: &mut Desk) {
        let now = desk.doc.folder().zip(desk.doc.map());
        let now = now.map(|(f, m)| (f.to_path_buf(), m.to_owned()));
        if self.seen == now {
            return;
        }
        self.seen = now;
        let bare = self.seen.is_some() && steps::first(desk.doc.kept()).is_none();
        if bare && desk.tool == Tool::Select {
            desk.tool = Tool::Room;
        }
    }
}

impl Part for Tour {
    fn tick(&mut self, ui: &mut Ui, desk: &mut Desk, _: &mut Files) {
        self.empty(desk);
        self.quiets(ui);
        self.hears(ui, desk);
        let was = desk.tour.shown;
        desk.tour.shown = desk.tour.is_here(desk);
        if !desk.tour.shown {
            if was {
                loose(desk);
                self.links.clear();
                self.page = None;
                self.slip = None;
            }
            self.begun = None;
            return;
        }
        self.bye = None;
        if desk.tour.map.is_none() {
            desk.tour.map = desk.doc.map().map(str::to_owned);
        }
        ui.places.get_or_insert_default();
        self.watches(ui, desk);
        self.goes_on(ui, desk);
    }

    fn over(&mut self, ui: &mut Ui, desk: &mut Desk) {
        self.grabs = ui.grab;
        let views = Kind::ALL.into_iter();
        let place = |kind| Some((kind, show::slot_of(ui, desk, kind)?.1));
        self.views = views.filter_map(place).collect();
        desk.tour.covers.clear();
        if desk.tour.shown {
            self.show(ui, desk);
            let first = self.links.first().map(|l| [l.area.x, l.area.y]);
            self.stood = first.or(self.stood);
        } else if let Some(bye) = &self.bye {
            bye.show(ui);
        }
    }

    fn order(&mut self, id: Do, _: &mut Ui, desk: &mut Desk, _: &mut Files) -> bool {
        if id != Do::FirstMap {
            return false;
        }
        self.begun = None;
        self.bye = None;
        if desk.tour.is_open(desk) {
            let at = desk.tour.at.or(desk.tour.left.take());
            desk.tour.at = at.or(Some((0, 0)));
            desk.page = Page::Map;
            return true;
        }
        desk.first.fault.clear();
        if desk.tour.goes_on().is_some() {
            desk.tour.resumes = true;
            desk.tour.map = None;
            desk.wanted.extend(desk.tour.home.clone());
            return true;
        }
        match fresh::first_map(desk) {
            Ok(folder) => {
                desk.tour = Shared {
                    done: desk.tour.done,
                    at: Some((0, 0)),
                    home: Some(folder.clone()),
                    ..Shared::default()
                };
                self.chapter = None;
                desk.wanted.push(folder);
            }
            Err(why) => {
                desk.say(&why);
                desk.first.fault = why;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::kinds::KINDS;

    #[test]
    fn no_step_says_more_than_two_short_sentences() {
        let more = CHAPTERS.iter().flat_map(|c| c.steps);
        for step in FIRST.iter().chain(more) {
            let ends = step.says.matches('.').count();
            assert!(ends <= 2 && step.says.len() <= 64, "{}", step.word);
            if let Hand::Thing(kind) = step.hand {
                let known = |k: &crate::plan::kinds::Kind| k.kind == kind || k.list == kind;
                assert!(KINDS.iter().any(known), "{kind}");
            }
        }
    }

    #[test]
    fn the_place_in_the_tour_outlives_a_restart() {
        let mut old = Shared {
            at: Some((1, 2)),
            home: Some("/tmp/my mods/first map".into()),
            ticks: 5,
            ..Shared::default()
        };
        let words = old.write().unwrap_or_default();
        let mut new = Shared::default();
        new.read(&words);
        assert_eq!((new.at, &new.home, new.ticks), (old.at, &old.home, 5));
        assert!(new.resumes && !new.on());
        old.at = None;
        assert_eq!(old.write(), None);
        for words in ["", "1 2 3", "9 0 0 /a", "0 99 0 /a", "0 x 0 /a", "0 1 0 "] {
            let mut new = Shared::default();
            new.read(words);
            assert_eq!(new.at, None, "{words}");
        }
    }
}
