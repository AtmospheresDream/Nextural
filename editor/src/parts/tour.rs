pub mod lists;
pub mod places;
mod show;
mod steps;

use super::play::{State, misses};
use super::{Part, fresh, space};
use crate::commands::{self, Do};
use crate::desk::{Desk, Kind, Page, TOOLS, Tool};
use crate::files::Files;
use crate::keys;
use crate::paint::Area;
use crate::plan::kinds::{Group, KINDS};
use crate::plan::{Place, links, rows, size};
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
    Foe,
    Door,
    Lamp,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    See,
    Try,
    Take(Hand),
    Choose(Mark),
    Map(Mark),
    Look,
    Pick,
    Paint,
    Drop,
    Press,
}

pub struct Beat {
    pub key: &'static str,
    pub act: Act,
}

pub struct Step {
    pub word: &'static str,
    pub title: &'static str,
    pub beats: &'static [Beat],
}

pub struct Chapter {
    pub title: &'static str,
    pub steps: &'static [Step],
}

macro_rules! steps {
    ($($word:literal $title:literal { $($key:literal $act:expr),+ })+) => {
        &[$(Step {
            word: $word,
            title: $title,
            beats: &[$(Beat { key: $key, act: $act }),+],
        }),+]
    };
}

const FOE: Hand = Hand::Thing("beast_brute");

pub const CHAPTERS: [Chapter; 6] = [
    Chapter {
        title: "Your first map",
        steps: steps! {
            "room" "A room" {
                "room" Act::Take(Hand::Room), "room.here" Act::Map(Mark::Rock)
            }
            "light" "A lamp" {
                "light" Act::Take(Hand::Light), "light.here" Act::Map(Mark::Middle)
            }
            "inside" "Look round" {
                "away" Act::Take(Hand::Select), "inside" Act::Look
            }
            "bright" "A brighter lamp" {
                "away" Act::Take(Hand::Select), "bright.here" Act::Choose(Mark::Lamp), "bright" Act::Press
            }
            "undo" "Take it back" {
                "undo.here" Act::Choose(Mark::Lamp), "undo.drop" Act::Drop, "undo" Act::Press
            }
            "start" "The player" {
                "start" Act::Take(Hand::Thing("start")), "start.here" Act::Map(Mark::West)
            }
            "exit" "The exit" {
                "exit" Act::Take(Hand::Thing("exit")), "exit.here" Act::Map(Mark::EastWall)
            }
            "gun" "A weapon" {
                "gun" Act::Take(Hand::Thing("gun_shotgun")), "gun.here" Act::Map(Mark::BeforeStart)
            }
            "enemy" "A monster" {
                "enemy" Act::Take(FOE), "enemy.here" Act::Map(Mark::BeforeExit)
            }
            "play" "Play it" { "play" Act::Press }
        },
    },
    Chapter {
        title: "A second room and a locked door",
        steps: steps! {
            "second" "Another room" {
                "second" Act::Take(Hand::Room), "second.here" Act::Map(Mark::Beside)
            }
            "moves" "The exit moves" {
                "away" Act::Take(Hand::Select), "moves.here" Act::Map(Mark::Exit)
            }
            "foe" "A monster" {
                "enemy" Act::Take(FOE), "foe.here" Act::Map(Mark::BeforeExit)
            }
            "opens" "The locked door" {
                "connect" Act::Take(Hand::Connect), "opens.foe" Act::Choose(Mark::Foe), "opens.door" Act::Map(Mark::Door)
            }
        },
    },
    Chapter {
        title: "Walls and light",
        steps: steps! {
            "walls" "Other walls" {
                "texture" Act::Take(Hand::Texture), "walls.pick" Act::Pick, "walls.here" Act::Paint
            }
            "colour" "A coloured lamp" {
                "away" Act::Take(Hand::Select), "colour.here" Act::Choose(Mark::Lamp), "colour" Act::Press
            }
        },
    },
    Chapter {
        title: "Save it and give it away",
        steps: steps! {
            "save" "Save it" { "save" Act::Press }
            "zip" "For a friend" { "zip" Act::Press }
        },
    },
    Chapter {
        title: "A walk through the window",
        steps: steps! {
            "walk.tools" "Toolbox" { "walk.tools" Act::See }
            "walk.map" "Your map from above" { "walk.map" Act::Try }
            "walk.values" "Properties" { "walk.values" Act::See }
            "walk.maps" "Map Explorer" { "walk.maps" Act::See }
            "walk.faults" "Problems" { "walk.faults" Act::See }
            "walk.play" "Play" { "walk.play" Act::See }
            "walk.help" "Help" { "walk.help" Act::See }
        },
    },
    Chapter {
        title: "Your first rule",
        steps: steps! {
            "rules.open" "Open Rules" { "rules.open" Act::Press }
            "rules.add" "A message at the start" { "rules.add" Act::Press }
            "rules.words" "Your own words" { "rules.words" Act::Press }
        },
    },
];

pub const FIRST: usize = 0;
const GIVE: usize = 3;
pub const WALK: usize = 4;
pub const RULES: usize = 5;
pub const ORDER: [usize; 6] = [WALK, FIRST, 1, 2, 3, RULES];
const TRIES: u8 = 4;
const ROOM: usize = 0;

const SMALL: &str = "That is too small for anybody to walk in. Pull further.";
const APART: &str = "It is too far away for a door. Put it closer to the first room.";
const INSIDE: &str = "That is still rock. Click inside the room.";
const QUICK: &str =
    "He is close to the player and finds him at once. A little further away is easier.";
const ON_FOOT: &str = "Good. Now press W as well, and you walk.";
const TOOK: &str =
    "That took the picture off the wall and into your hand. The right button puts one on.";
const SAME: &str = "That one is on the walls already. Take another one.";
const PULL: &str = "Hold the left mouse button down and pull to the other corner. Then let go.";
const ELSEWHERE: &str = "Not here. Pull the room out in the red frame.";
const HOLD: &str = "Hold the right mouse button down, and press W as well.";
const TURN: &str = "Good, you walk. Now move the mouse as well, and you look round.";
const WRONG: &str = "That was the left button. Use the right one.";
const THERE: &str = "Not here. Do it in the picture with 3D in its corner.";
const LATER: &str = "Not in the map yet. First click what is in the red frame.";
const LAMP: &str = "That is not the lamp. It is the small one in the red frame.";
const FIRST_FOE: &str = "First the monster, then the door.";
const FREED: &str = "The door called something when it opens. Quarry took that away, because now the door has to wait.";
const OTHER_PAIR: &str = "That tied two other things together, so Quarry took it back. First the monster, then the door.";
const TAKEN: &str = "The map needs that, so Quarry did it for you.";
const BUILT: &str = "Quarry has built the first room for you, so that you can begin here.";
const BRIGHTER: &str = "Change brightness";
const HIDDEN: &str = "The room is only hidden. Press U, and you see it again.";
pub const DONE: &str = "That is all there is to it. Now click Next.";
const STAYS: Duration = Duration::from_secs(9);

fn is_extra(word: &str) -> bool {
    word == "foe"
}

fn steps(chapter: usize) -> &'static [Step] {
    CHAPTERS.get(chapter).map_or(&[], |c| c.steps)
}

fn step_at(at: (usize, usize)) -> Option<&'static Step> {
    steps(at.0).get(at.1)
}

fn over() -> (usize, usize) {
    (FIRST, steps(FIRST).len())
}

struct Guest {
    folder: PathBuf,
    at: Option<(usize, usize)>,
    left: Option<(usize, usize)>,
}

#[derive(Default)]
pub struct Shared {
    pub done: bool,
    pub at: Option<(usize, usize)>,
    pub home: Option<PathBuf>,
    pub ticks: u8,
    pub plays: bool,
    pub covers: Vec<Area>,
    pub drops_pair: bool,
    guest: Option<Guest>,
    asks: Option<usize>,
    row: Option<usize>,
    shown: bool,
    map: Option<String>,
    left: Option<(usize, usize)>,
    past: HashSet<&'static str>,
    again: Option<&'static str>,
    resumes: bool,
    clicked: bool,
}

impl Shared {
    pub fn on(&self) -> bool {
        self.shown
    }

    pub fn is_open(&self, desk: &Desk) -> bool {
        let guest = self.guest.as_ref().map(|g| g.folder.as_path());
        let folder = desk.doc.folder();
        folder.is_some() && (self.home.as_deref() == folder || guest == folder)
    }

    pub fn stays(&self, desk: &Desk) -> bool {
        self.is_open(desk) || self.visits(desk)
    }

    fn visits(&self, desk: &Desk) -> bool {
        self.asks == Some(GIVE) && desk.facts.map && !self.is_open(desk)
    }

    fn own(&self) -> Option<(usize, usize)> {
        self.guest.as_ref().map_or(self.at, |g| g.at)
    }

    fn comes_home(&mut self) -> bool {
        let guest = self.guest.take();
        if let Some(guest) = &guest {
            (self.at, self.left) = (guest.at, guest.left);
        }
        guest.is_some()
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
        if chapter < CHAPTERS.len() && step <= steps(chapter).len() && !folder.is_empty() {
            self.at = Some((chapter, step));
            self.ticks = ticks & ((1 << (CHAPTERS.len() - 1)) - 1);
            self.home = Some(folder.into());
            self.resumes = true;
        }
    }

    pub fn write(&self) -> Option<String> {
        let (chapter, step) = self.own()?;
        let home = self.home.as_ref()?.to_str()?;
        let plain = !home.contains(['\n', '\r']);
        plain.then(|| format!("{chapter} {step} {} {home}", self.ticks))
    }

    fn is_there(&self) -> bool {
        let home = self.home.as_ref();
        home.is_some_and(|h| h.join(crate::doc::disk::MANIFEST).is_file())
    }

    pub fn goes_on(&self) -> Option<String> {
        let (chapter, step) = self.own()?;
        let count = steps(chapter).len();
        self.is_there().then(|| {
            let words = "Go on with your first map";
            match chapter {
                WALK => format!("{words}, stop {} of {count} of the walk", step + 1),
                FIRST if step < count => format!("{words}, step {} of {count}", step + 1),
                _ => words.into(),
            }
        })
    }

    pub fn is_whole(&self, desk: &Desk) -> bool {
        self.done && self.is_open(desk) && misses(desk).is_none()
    }

    pub fn forgets(&mut self) {
        (self.at, self.left, self.home) = (None, None, None);
    }

    fn ticks(&mut self, chapter: usize) {
        match chapter.checked_sub(1) {
            Some(bit) => self.ticks |= 1 << bit,
            None => self.done = true,
        }
    }

    fn has(&self, chapter: usize) -> bool {
        let bit = |bit: usize| self.ticks >> bit & 1 == 1;
        chapter.checked_sub(1).map_or(self.done, bit)
    }

    fn goes_to(&mut self, chapter: usize) {
        for step in steps(chapter) {
            self.past.remove(step.word);
        }
        self.at = Some((chapter, 0));
        (self.left, self.again) = (None, None);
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

struct Pressed {
    which: Button,
    view: Option<Kind>,
    framed: bool,
    version: u64,
    tool: Tool,
    kind: usize,
    texture: String,
    chosen: Vec<Place>,
}

#[derive(Default)]
struct Before {
    rules: usize,
    turns: u64,
    lamps: Vec<f64>,
    travels: u64,
    top: ([f64; 3], f64),
}

#[derive(Default)]
pub struct Tour {
    begun: Option<(usize, usize)>,
    chapter: Option<usize>,
    looks: steps::Looks,
    kept: Option<Value>,
    before: Before,
    eye: Option<space::Shared>,
    last: Option<space::Shared>,
    turned: bool,
    slip: Option<Slip>,
    heard: u64,
    seen: Option<(PathBuf, String)>,
    tries: u8,
    beat: &'static str,
    helps: bool,
    pushed: Option<&'static str>,
    helped: bool,
    grabs: bool,
    types: bool,
    views: Vec<(Kind, Area)>,
    pressed: Option<Pressed>,
    tells: Option<&'static str>,
    extra: bool,
    links: Vec<show::Link>,
    ground: Option<Area>,
    framed: Option<Area>,
    stands: Option<show::Stands>,
    finds: Option<&'static str>,
    brought: Option<(&'static str, bool)>,
    reached: bool,
    list: Option<Area>,
    page: usize,
    bye: Option<Instant>,
}

fn rule_count(desk: &Desk) -> usize {
    crate::code::state::map_file(&desk.doc)
        .and_then(|f| desk.script.code.paper(&f))
        .map_or(0, |p| {
            p.rules
                .iter()
                .filter(|e| matches!(e, crate::code::rules::Entry::Sentence(_)))
                .count()
        })
}

fn beat(step: &'static Step, desk: &Desk) -> &'static Beat {
    let done = |b: &&Beat| !is_past(b.act, desk);
    let last = &step.beats[step.beats.len() - 1];
    step.beats.iter().find(done).unwrap_or(last)
}

fn is_past(act: Act, desk: &Desk) -> bool {
    let chosen = desk.doc.chosen();
    match act {
        Act::Take(hand) => in_hand(hand, desk),
        Act::Choose(Mark::Lamp) => chosen.iter().any(|p| p.list == "lights") || is_gone(desk),
        Act::Drop => is_gone(desk),
        Act::Choose(Mark::Foe) => {
            steps::enemy(desk.doc.kept()).is_some_and(|(foe, _)| desk.doc.is_chosen(&foe))
        }
        Act::Pick => is_picked(desk),
        _ => false,
    }
}

fn is_gone(desk: &Desk) -> bool {
    let last = desk.doc.undo_words();
    last.is_some_and(|w| w.starts_with("Delete"))
}

fn target(act: Act, desk: &Desk) -> Option<Target> {
    let plan = desk.doc.kept();
    let spots = || steps::spots(plan);
    let mark = match act {
        Act::Choose(mark) | Act::Map(mark) => mark,
        Act::Drop => Mark::Lamp,
        _ => return None,
    };
    Some(match mark {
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
        Mark::Foe => Target::Body(steps::enemy(plan)?.0),
        Mark::Door => Target::Body(steps::door(plan)?),
        Mark::Lamp => Target::Body(steps::lamp(plan)?),
    })
}

fn unties(desk: &mut Desk) -> bool {
    let plan = desk.doc.kept();
    let Some(door) = steps::door(plan) else {
        return false;
    };
    let count = links::out(plan, &door).len();
    if count == 0 {
        return false;
    }
    let told = connect::told(desk);
    desk.doc.change("Disconnect the door", |plan| {
        for _ in 0..count {
            let Some(link) = links::out(plan, &door).into_iter().next() else {
                break;
            };
            let foe = link.at;
            if links::cut(plan, door, link, &told).is_err() {
                break;
            }
            if links::into(plan, &foe).is_empty()
                && let Some(row) = rows::row_mut(plan, &foe).filter(|r| links::waiting(r))
                && let Some(fields) = row.as_object_mut()
            {
                fields.remove("wait");
            }
        }
    });
    true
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

fn tool_of(hand: Hand) -> Tool {
    match hand {
        Hand::Select => Tool::Select,
        Hand::Room => Tool::Room,
        Hand::Light => Tool::Light,
        Hand::Connect => Tool::Connect,
        Hand::Texture => Tool::Texture,
        Hand::Thing(_) => Tool::Thing,
    }
}

fn in_hand(hand: Hand, desk: &Desk) -> bool {
    let kind = match hand {
        Hand::Thing(kind) => kind,
        _ => return desk.tool == tool_of(hand),
    };
    let own = thing::kind(desk);
    let clicked = desk.tour.clicked;
    let same = steps::kind(kind).is_some_and(|i| KINDS[i].group == own.group);
    let right = own.kind == kind && (kind != "start" || clicked);
    let other = same && clicked && own.group != Group::Ends;
    desk.tool == Tool::Thing && (right || other)
}

fn name_of(tool: Tool, desk: &Desk) -> &'static str {
    let mut all = TOOLS.iter().copied().flatten();
    let own = all.find(|t| t.0 == tool);
    own.map_or("", |t| commands::of(t.1).called(desk.theme))
}

fn takes(hand: Hand, desk: &mut Desk) {
    desk.tool = tool_of(hand);
    if let Hand::Thing(kind) = hand
        && let Some(at) = steps::kind(kind)
    {
        thing::take(desk, at);
        desk.column.group = 0;
        desk.tour.clicked = true;
    }
}

fn loose(desk: &mut Desk) {
    desk.strip.lit = true;
    desk.strip.angle = 0.0;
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
        if let Some(since) = self.bye {
            let since = since.elapsed();
            if ui.acts() || since >= STAYS {
                self.bye = None;
                ui.again();
            } else {
                ui.wake_in(STAYS - since);
            }
        }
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

    fn presses(&mut self, ui: &Ui, desk: &mut Desk) {
        let Some(which) = ui.presses() else {
            return;
        };
        if self.ground.is_some_and(|g| g.has(ui.mouse)) {
            return;
        }
        let view = self.views.iter().find(|v| v.1.has(ui.mouse)).map(|v| v.0);
        let framed = self.framed.is_some_and(|f| f.has(ui.mouse));
        if ui.is_free() && self.list.is_some_and(|l| l.has(ui.mouse)) {
            desk.tour.clicked = true;
        }
        self.pressed = Some(Pressed {
            which,
            view,
            framed,
            version: desk.doc.version(),
            tool: desk.tool,
            kind: desk.column.kind,
            texture: desk.column.texture.clone(),
            chosen: desk.doc.chosen().to_vec(),
        });
    }

    fn slipped(&mut self, step: &'static Step, ui: &mut Ui, desk: &mut Desk) {
        if ui.presses().is_some() {
            return;
        }
        let now = beat(step, desk);
        let looks = now.act == Act::Look;
        if looks && !ui.is_held() && ui.is_down('w' as u32) && self.slip.is_none() {
            self.slips(HOLD, ui.mouse);
            return;
        }
        if ui.is_held() || !ui.is_free() && !looks {
            return;
        }
        let Some(was) = self.pressed.take() else {
            return;
        };
        let last = desk.doc.undo_words();
        if step.word == "opens"
            && was.version != desk.doc.version()
            && last.is_some_and(|w| w.starts_with("Connect "))
            && !steps::waits(desk.doc.kept())
        {
            desk.doc.undo();
            desk.doc.choose(&[]);
            desk.tour.drops_pair = true;
            self.slips(OTHER_PAIR, ui.mouse);
            return;
        }
        if was.version != desk.doc.version() || draft::is_on(desk) || self.slip.is_some() {
            return;
        }
        if let Some(words) = self.answer(now.act, &was, desk) {
            if words == THERE || words == HOLD {
                ui.shut_popup();
            }
            self.slips(&words, ui.mouse);
        }
    }

    fn answer(&self, act: Act, was: &Pressed, desk: &mut Desk) -> Option<String> {
        let words = match (act, was.which, was.view) {
            (Act::Take(hand), Button::Left, None) => {
                let wants = tool_of(hand);
                let own = if desk.tool != was.tool && desk.tool != wants {
                    name_of(desk.tool, desk)
                } else if wants == Tool::Thing && desk.column.kind != was.kind && !was.framed {
                    thing::kind(desk).name
                } else {
                    return None;
                };
                return Some(format!("That is {own}. Click the one in the red frame."));
            }
            (Act::Take(_) | Act::Pick, Button::Left, Some(_)) => LATER,
            (Act::Map(Mark::Rock | Mark::Beside), Button::Left, Some(Kind::Top)) => PULL,
            (Act::Choose(Mark::Lamp), Button::Left, Some(_)) => {
                let now = desk.doc.chosen();
                let thing = now != was.chosen && !now.is_empty();
                return (thing || !desk.doc.chosen_sides().is_empty()).then(|| LAMP.into());
            }
            (Act::Choose(Mark::Foe), Button::Left, Some(_)) => {
                if desk.doc.chosen().is_empty() {
                    return None;
                }
                desk.doc.choose(&[]);
                desk.tour.drops_pair = true;
                FIRST_FOE
            }
            (Act::Pick, Button::Left, None) if desk.column.texture == wall_of(desk) => {
                let again = was.framed && was.tool == desk.tool;
                return again.then(|| SAME.into());
            }
            (Act::Look, Button::Left, Some(Kind::Space)) => WRONG,
            (Act::Look, Button::Right, Some(kind)) if kind != Kind::Space => THERE,
            (Act::Look, Button::Right, Some(Kind::Space)) if !self.turned => {
                let far = self.eye.map_or(0.0, |eye| moved(&eye, &desk.space));
                if far >= steps::SQUARE / 2.0 {
                    TURN
                } else {
                    HOLD
                }
            }
            (Act::Paint, Button::Left, Some(Kind::Space)) if desk.column.texture == was.texture => {
                WRONG
            }
            _ => return None,
        };
        Some(words.into())
    }

    pub fn keys(&mut self, ui: &mut Ui, desk: &mut Desk) {
        if self.ground.is_none() {
            return;
        }
        for link in self.links.iter().filter(|l| l.live) {
            ui.touch(link.name, link.area);
            if ui.pushed(link.name) {
                self.pushed = Some(link.name);
            }
            self.helps |= ui.has_focus(link.name);
        }
        if let Some(ground) = self.ground {
            ui.touch("tour.note", ground);
        }
        if self.may_end(ui, desk) && ui.key(keys::ESC).is_some() {
            if self.finds.take().is_none() {
                self.ends(desk);
            }
            ui.again();
        }
    }

    fn may_end(&self, ui: &Ui, desk: &Desk) -> bool {
        let path = desk.tool == Tool::Room && desk.strip.room != ROOM;
        let half = desk.tool == Tool::Connect && !desk.doc.chosen().is_empty();
        let busy = desk.aims().is_some() || desk.preview.is_some() || self.grabs || self.types;
        let draws = draft::is_on(desk) || desk.doc.is_sketch() || ui.is_held();
        !(path || half || busy || draws)
    }

    fn acts(&mut self, name: &'static str, desk: &mut Desk) {
        match name {
            "tour.shut" => {
                self.finds = None;
                return;
            }
            "tour.list" => {
                self.finds = None;
                desk.order(Do::TourWhere);
                return;
            }
            "tour.game" => return desk.order(Do::Game),
            "tour.stop" => return desk.order(Do::StopPlay),
            "tour.end" => return self.ends(desk),
            _ => {}
        }
        let Some((chapter, at)) = desk.tour.at else {
            return;
        };
        if draft::is_on(desk) {
            draft::keep(desk);
        }
        self.slip = None;
        let Some(step) = step_at((chapter, at)) else {
            return;
        };
        match name {
            "tour.back" => self.goes_back(chapter, at, desk),
            "tour.skip" => {
                desk.tour.again = None;
                let needed =
                    ["room", "light", "start", "exit", "second", "foe"].contains(&step.word);
                if needed && !steps::is_done(step.word, desk.doc.kept(), &self.looks) {
                    self.does(step, desk);
                    self.tells = Some(TAKEN);
                }
                desk.tour.past.insert(step.word);
            }
            "tour.walked" => {
                for step in steps(WALK) {
                    desk.tour.past.insert(step.word);
                }
            }
            "tour.take" => self.tries = TRIES,
            "tour.do" => {
                self.helped = true;
                match beat(step, desk).act {
                    Act::Take(hand) => takes(hand, desk),
                    Act::Choose(mark) => {
                        if let Some(Target::Body(place)) = target(Act::Choose(mark), desk) {
                            desk.doc.choose(&[place]);
                        }
                    }
                    Act::Drop => desk.order(Do::Delete),
                    _ => self.does(step, desk),
                }
                self.helps = true;
            }
            _ => {}
        }
    }

    fn goes_back(&mut self, chapter: usize, at: usize, desk: &mut Desk) {
        let mut to = at;
        while to > 0 {
            to -= 1;
            let word = steps(chapter)[to].word;
            desk.tour.past.remove(word);
            if !is_extra(word) || self.extra {
                break;
            }
        }
        if to == at && desk.tour.guest.is_some() {
            self.ends(desk);
            return;
        }
        if to == at {
            desk.tour.at = Some(if chapter == FIRST {
                let last = steps(WALK).len() - 1;
                desk.tour.past.remove(steps(WALK)[last].word);
                (WALK, last)
            } else {
                over()
            });
            return;
        }
        let word = steps(chapter)[to].word;
        if word == "bright" && desk.doc.undo_words() == Some(BRIGHTER) {
            desk.doc.undo();
        }
        desk.tour.again = (chapter != WALK).then_some(word);
        self.kept = Some(steps::print(word, desk.doc.kept()));
    }

    fn ends(&mut self, desk: &mut Desk) {
        if !desk.tour.comes_home() {
            desk.tour.left = desk.tour.at.take();
        }
        desk.tour.again = None;
        desk.tour.shown = false;
        loose(desk);
        self.bye = Some(Instant::now());
        self.quits();
    }

    fn quits(&mut self) {
        self.links.clear();
        self.ground = None;
        self.framed = None;
        self.stands = None;
        self.slip = None;
        self.begun = None;
        self.pressed = None;
        self.brought = None;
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
            ("bright", _) => {
                if let Some(lamp) = steps::lamp(&plan) {
                    desk.doc.change(BRIGHTER, |plan| {
                        if let Some(row) = rows::row_mut(plan, &lamp) {
                            row["power"] = json!(2);
                        }
                    });
                }
            }
            ("undo", _) => desk.order(Do::Undo),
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
                    unties(desk);
                    connect::join(desk, &[foe], door);
                }
            }
            ("walls", _) => self.papers(&plan, desk),
            ("colour", _) => {
                if let Some(lamp) = steps::lamp(&plan) {
                    desk.doc.change("Change colour", |plan| {
                        if let Some(row) = rows::row_mut(plan, &lamp) {
                            row["color"] = json!([1, 0.55, 0.2]);
                        }
                    });
                }
            }
            ("rules.open", _) => desk.order(Do::Rules),
            ("rules.add", _) => {
                super::script::rules::open(desk);
                desk.script.new_rule = Some(crate::code::rules::Clause::new("start", vec![]));
            }
            ("rules.words", _) => {
                desk.tour.past.insert("rules.words");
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

    fn papers(&mut self, plan: &Value, desk: &mut Desk) {
        let floor = rows::word(plan, "floor").to_owned();
        let usual = if floor.is_empty() { "tile356" } else { &floor };
        if !is_picked(desk) {
            desk.column.texture = usual.to_owned();
            return;
        }
        let new = desk.column.texture.clone();
        if let Some(room) = steps::first(plan) {
            desk.doc.change(&format!("Put {new} on"), |plan| {
                if let Some(row) = rows::row_mut(plan, &room.place) {
                    row["wall"] = json!(new);
                }
            });
        }
    }

    fn builds(&mut self, desk: &mut Desk) {
        let wants = ["room", "light", "start", "exit"];
        for step in steps(FIRST).iter().filter(|s| wants.contains(&s.word)) {
            if !steps::is_done(step.word, desk.doc.kept(), &self.looks) {
                self.does(step, desk);
                self.tells = Some(BUILT);
            }
        }
        if self.tells == Some(BUILT)
            && let Some(room) = steps::first(desk.doc.kept())
        {
            view::look_at(desk, room.limits, true);
        }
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
        self.tries = TRIES;
        let place = &desk.flat.places[Kind::Top as usize];
        self.before = Before {
            rules: rule_count(desk),
            turns: desk.doc.turns(),
            lamps: steps::lamps(&plan),
            travels: desk.doc.travels(),
            top: (place.at, place.zoom),
        };
        desk.tour.clicked = false;
        if at == (FIRST, 0) && steps::first(&plan).is_none() {
            desk.grid.on = true;
            desk.grid.snap = true;
            desk.grid.size = steps::SQUARE as u32;
        }
        if step.word == "play" && desk.play.state == State::Rest {
            desk.play.played = false;
        }
        if desk.tour.guest.is_some() {
            return;
        }
        if step.word == "opens" && unties(desk) {
            self.tells = Some(FREED);
        }
        self.readies(step, &plan, desk);
        let shape = desk.live.shape.clone();
        if !view::walk::is_in_air(&shape.geometry, desk.space.at)
            && let Some(room) = steps::first(&plan)
        {
            view::look_at(desk, room.limits, true);
            self.eye = Some(desk.space);
            self.last = self.eye;
        }
        if came == Some("enemy") && steps::is_quick(&plan) {
            self.slips(QUICK, [-1.0; 2]);
        }
        if let Some(words) = self.tells.take() {
            self.slips(words, [-1.0; 2]);
            self.helps = false;
        }
    }

    fn readies(&self, step: &'static Step, plan: &Value, desk: &mut Desk) {
        let maps = |b: &Beat| matches!(b.act, Act::Map(_) | Act::Choose(_));
        let top = step.beats.iter().any(maps);
        if top {
            desk.windows.flat = Kind::Top;
        }
        desk.shown.rooms = true;
        desk.shown.lights = true;
        desk.shown.doors = true;
        desk.shown.enemies = true;
        desk.shown.items = true;
        if desk.doc.hidden().iter().any(|p| p.list == "rooms") {
            desk.doc.show_all();
        }
        desk.strip.lit = step.word != "room";
        if matches!(step.word, "room" | "second") {
            desk.strip.room = ROOM;
        }
        let spots = steps::spots(plan);
        desk.strip.angle = match step.word {
            "start" => spots.map_or(0.0, |s| s.looks),
            "enemy" | "foe" => spots.map_or(0.0, |s| s.back),
            _ => 0.0,
        };
        desk.column.find.clear();
        if matches!(
            step.word,
            "light" | "inside" | "bright" | "second" | "moves" | "opens" | "colour"
        ) {
            desk.doc.choose(&[]);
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
            self.slips(ELSEWHERE, ui.mouse);
        } else if said == "Click inside a room." {
            self.slips(INSIDE, ui.mouse);
        } else if word == "walls" && said.starts_with("Right click puts ") && self.on_space(ui) {
            self.slips(TOOK, ui.mouse);
        } else if word == "play" && desk.play.state == State::Rest && desk.play.failed {
            self.slips(&said, [-1.0; 2]);
        }
    }

    fn on_space(&self, ui: &Ui) -> bool {
        let mut all = self.views.iter();
        all.any(|(kind, a)| *kind == Kind::Space && a.has(ui.mouse))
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
            self.slips(ON_FOOT, ui.mouse);
        }
    }

    fn watches(&mut self, ui: &mut Ui, desk: &mut Desk) {
        self.presses(ui, desk);
        let Some(step) = self.step(desk) else {
            return;
        };
        self.draws(step, ui, desk);
        self.slipped(step, ui, desk);
        let rests = !ui.is_held() && !desk.doc.is_sketch();
        match step.word {
            "walk.map" => {
                let place = &desk.flat.places[Kind::Top as usize];
                self.turned |= self.before.top != (place.at, place.zoom);
            }
            "rules.open" if desk.script.rules && desk.pane == Some(crate::desk::Pane::Script) => {
                desk.tour.past.insert("rules.open");
            }
            "rules.add" if self.begun.is_some() && rule_count(desk) > self.before.rules => {
                desk.tour.past.insert("rules.add");
            }
            "rules.words"
                if self.before.turns != desk.doc.turns()
                    && desk.doc.undo_words() == Some("Edit rule") =>
            {
                desk.tour.past.insert("rules.words");
            }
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
            "bright" if rests && self.begun.is_some() => {
                let now = steps::lamps(desk.doc.kept());
                if now.len() == self.before.lamps.len() && now != self.before.lamps {
                    desk.tour.past.insert("bright");
                }
            }
            "undo"
                if self.begun.is_some()
                    && self.before.travels != desk.doc.travels()
                    && steps::lamp(desk.doc.kept()).is_some() =>
            {
                desk.tour.past.insert("undo");
            }
            "play" if desk.play.played && desk.play.state == State::Rest => {
                desk.tour.past.insert("play");
            }
            _ => {}
        }
        let own = desk.tour.guest.is_none();
        let hidden = own && desk.doc.hidden().iter().any(|p| p.list == "rooms");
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
        if at >= all.len() {
            if self.begun != Some((chapter, at)) {
                self.begun = Some((chapter, at));
                desk.tool = Tool::Select;
                loose(desk);
                ui.open_dialog(lists::CHAPTERS);
                ui.focus("tour.go");
            } else if ui.is_free() {
                desk.tour.left = desk.tour.at.take();
                desk.tour.shown = false;
                desk.tour.plays = true;
                self.quits();
            }
            return;
        }
        if ui.is_held() || desk.doc.is_sketch() {
            return;
        }
        if self.chapter != Some(chapter) {
            if !desk.live.is_fresh(&desk.doc) {
                return;
            }
            self.chapter = Some(chapter);
            desk.tool = Tool::Select;
            if ((1..WALK).contains(&chapter) || chapter == RULES) && desk.tour.guest.is_none() {
                self.builds(desk);
            }
            self.looks = steps::looks(desk.doc.kept());
            self.extra = false;
        }
        if self
            .begun
            .and_then(step_at)
            .is_some_and(|s| s.word == "undo")
            && is_gone(desk)
        {
            return;
        }
        let plan = desk.doc.kept().clone();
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
                    let can = steps::can(s.word, &plan);
                    !desk.tour.past.contains(s.word) && !done(s.word) && can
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
            desk.tour.ticks(chapter);
            if desk.tour.guest.is_some() {
                self.ends(desk);
                return;
            }
            if chapter == WALK && !desk.tour.is_whole(desk) {
                desk.tour.goes_to(FIRST);
            } else {
                desk.tour.at = Some(over());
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
        if bare && desk.tool == Tool::Select && desk.tour.at.is_none() {
            desk.tool = Tool::Room;
        }
    }

    fn starts(&mut self, desk: &mut Desk) {
        self.begun = None;
        self.chapter = None;
        self.bye = None;
        self.finds = None;
        let visits = desk.tour.visits(desk);
        let asks = desk.tour.asks.take();
        if let Some(folder) = desk.doc.folder().filter(|_| visits) {
            let guest = Guest {
                folder: folder.to_path_buf(),
                at: desk.tour.at,
                left: desk.tour.left,
            };
            desk.tour.goes_to(GIVE);
            desk.tour.guest = Some(guest);
            desk.tour.map = None;
            desk.page = Page::Map;
            desk.windows.start = false;
            return;
        }
        if desk.tour.is_open(desk) {
            let left = desk.tour.at.or(desk.tour.left.take());
            match asks {
                Some(chapter) => desk.tour.goes_to(chapter),
                None => desk.tour.at = left.or(Some((WALK, 0))),
            }
            desk.tour.map = None;
            desk.page = Page::Map;
            return;
        }
        desk.first.fault.clear();
        let again = asks.is_some_and(|c| c != FIRST) && desk.tour.is_there();
        if desk.tour.goes_on().is_some() || again {
            if let Some(chapter) = asks {
                desk.tour.goes_to(chapter);
            }
            desk.tour.resumes = asks.is_none();
            desk.tour.map = None;
            desk.wanted.extend(desk.tour.home.clone());
            return;
        }
        match fresh::first_map(desk) {
            Ok(folder) => {
                desk.tour = Shared {
                    done: desk.tour.done,
                    ticks: desk.tour.ticks,
                    at: Some((asks.unwrap_or(WALK), 0)),
                    home: Some(folder.clone()),
                    ..Shared::default()
                };
                desk.wanted.push(folder);
            }
            Err(why) => {
                desk.say(&why);
                desk.first.fault = why;
            }
        }
    }
}

impl Part for Tour {
    fn tick(&mut self, ui: &mut Ui, desk: &mut Desk, _: &mut Files) {
        let folder = desk.doc.folder();
        let guest = desk.tour.guest.as_ref();
        if guest.is_some_and(|g| Some(g.folder.as_path()) != folder) {
            desk.tour.comes_home();
        }
        self.empty(desk);
        self.quiets(ui);
        self.hears(ui, desk);
        let was = desk.tour.shown;
        desk.tour.shown = desk.tour.is_here(desk);
        if desk.tour.shown || self.finds.is_some() || self.bye.is_some() {
            ui.places.get_or_insert_default();
        }
        if self.finds.is_some() {
            let shut = self.reached && ui.presses().is_some() && ui.is_free();
            let on_note = self.ground.is_some_and(|g| g.has(ui.mouse));
            if shut && !on_note || desk.page != Page::Map || !desk.facts.map {
                self.finds = None;
            }
        }
        if !desk.tour.shown {
            if was {
                loose(desk);
                self.quits();
            }
            self.begun = None;
            return;
        }
        self.bye = None;
        if desk.tour.map.is_none() {
            desk.tour.map = desk.doc.map().map(str::to_owned);
        }
        self.watches(ui, desk);
        self.goes_on(ui, desk);
    }

    fn over(&mut self, ui: &mut Ui, desk: &mut Desk) {
        self.grabs = ui.grab;
        self.types = ui.typing.is_some();
        let views = Kind::ALL.into_iter();
        let place = |kind| Some((kind, show::slot_of(ui, desk, kind)?.1));
        self.views = views.filter_map(place).collect();
        desk.tour.covers.clear();
        if desk.tour.shown && ui.is_open("question") {
            ui.show_question();
        }
        self.show(ui, desk);
        lists::chapters(ui, desk);
        if let Some(key) = lists::finds(ui, &mut self.page) {
            self.finds = Some(key);
            (self.stands, self.brought) = (None, None);
            desk.page = Page::Map;
            ui.again();
        }
    }

    fn order(&mut self, id: Do, ui: &mut Ui, desk: &mut Desk, _: &mut Files) -> bool {
        match id {
            Do::FirstMap => self.starts(desk),
            Do::Tour => {
                desk.tour.asks = None;
                ui.open_dialog(lists::CHAPTERS);
                ui.focus("tour.go");
            }
            Do::TourWhere => {
                ui.open_dialog(lists::FINDS);
                ui.focus("tour.lines");
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_begins_with_the_place_in_the_window() {
        let mut words = HashSet::new();
        for step in CHAPTERS.iter().flat_map(|c| c.steps) {
            assert!(words.insert(step.word), "{}", step.word);
            let maps = |b: &Beat| matches!(b.act, Act::Map(_) | Act::Paint | Act::Look);
            let first = &step.beats[0];
            assert!(!maps(first), "{}", step.word);
            for beat in step.beats {
                if let Act::Take(Hand::Thing(kind)) = beat.act {
                    assert!(steps::kind(kind).is_some(), "{kind}");
                }
            }
        }
        assert_eq!(steps(FIRST).len(), 10);
        assert_eq!(steps(WALK).len(), 7);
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
        assert!(new.has(1) && !new.has(2) && new.has(3) && !new.has(FIRST) && !new.has(WALK));
        new.ticks(WALK);
        new.ticks(FIRST);
        assert!(new.has(WALK) && new.has(FIRST) && new.done);
        new.ticks(RULES);
        let mut resumed = Shared::default();
        resumed.read(&new.write().unwrap_or_default());
        assert!(resumed.has(RULES));
        old.at = None;
        assert_eq!(old.write(), None);
        for words in ["", "1 2 3", "9 0 0 /a", "0 99 0 /a", "0 x 0 /a", "0 1 0 "] {
            let mut new = Shared::default();
            new.read(words);
            assert_eq!(new.at, None, "{words}");
        }
    }
}
