use super::steps::{self, Target};
use super::{CHAPTERS, GOES, Step, Tour, in_hand, is_extra, step_at, steps as all_steps, target};
use crate::desk::{Desk, Kind};
use crate::look::{Look, Theme, Tint, rgb, thin, view as hue};
use crate::paint::{Area, area};
use crate::parts::play::State;
use crate::plan::size::Limits;
use crate::ui::{Style, Ui};
use crate::view::Flat;

const AWAY: f32 = 36.0;
const EDGE: f32 = 8.0;
const HEAD: f32 = 24.0;
const NARROW: f32 = 420.0;
const LOW: f32 = 280.0;
const LONGEST: f32 = 640.0;
const LEAST: [f32; 2] = [240.0, 150.0];
const BYE: &str = "You find this tour again under Help.";
const BACK: &str = "Alt+F4 brings you back.";
const LOST: &str = "Zortch was not found. Choose its folder, or go on without it.";

pub struct Link {
    pub name: &'static str,
    pub area: Area,
    pub live: bool,
    pub over: bool,
    pub down: bool,
}

pub struct Bye {
    at: [f32; 2],
}

struct Ink {
    ink: Tint,
    dim: Tint,
    off: Tint,
    line: Tint,
    ground: Tint,
    over: Tint,
    down: Tint,
}

struct Word {
    name: &'static str,
    words: String,
    key: &'static str,
    live: bool,
}

struct Block {
    style: Style,
    lines: Vec<String>,
    high: f32,
    count: String,
    rows: Vec<Vec<(usize, f32)>>,
    words: Vec<Word>,
    size: [f32; 2],
}

struct Seen {
    view: Area,
    mark: Area,
    inside: bool,
    whole: bool,
}

fn ink(look: &Look) -> Ink {
    let plan = look.plan;
    match look.theme {
        Theme::Classic => Ink {
            ink: rgb(0xff_ff_ff),
            dim: hue::NAME,
            off: rgb(0x8a_90_93),
            line: hue::NAME,
            ground: plan.rock,
            over: rgb(0x2a_2e_31),
            down: rgb(0x40_45_49),
        },
        _ => Ink {
            ink: look.ink,
            dim: look.dim,
            off: look.off,
            line: look.line2,
            ground: plan.rock,
            over: look.changed,
            down: look.on,
        },
    }
}

fn stroke(look: &Look, dark: bool) -> (Tint, Option<Tint>) {
    if look.theme == Theme::Above && !dark {
        (look.ink, None)
    } else {
        (hue::CHOSEN, Some(rgb(0x12_0a_0e)))
    }
}

fn dashes(ui: &mut Ui, at: Area, (tint, edge): (Tint, Option<Tint>)) {
    if let Some(edge) = edge {
        ui.paint.ring(at.shrink(-2.0), 7.0, edge);
    }
    for long in [true, false] {
        let whole = if long { at.w } else { at.h };
        let count = ((whole + 8.0) / 22.0).round().max(1.0);
        let step = (whole + 8.0) / count;
        for i in 0..count as usize {
            let from = i as f32 * step;
            let part = (step - 8.0).max(3.0);
            for far in [false, true] {
                let dash = match (long, far) {
                    (true, false) => area(at.x + from, at.y, part, 3.0),
                    (true, true) => area(at.x + from, at.y + at.h - 3.0, part, 3.0),
                    (false, false) => area(at.x, at.y + from, 3.0, part),
                    (false, true) => area(at.x + at.w - 3.0, at.y + from, 3.0, part),
                };
                ui.paint.fill(dash, tint);
            }
        }
    }
}

fn frame(ui: &mut Ui, at: Area, (tint, edge): (Tint, Option<Tint>)) {
    if let Some(edge) = edge {
        ui.paint.ring(at.shrink(-7.0), 7.0, edge);
    }
    ui.paint.ring(at.shrink(-5.0), 3.0, tint);
}

const SOFT: [(f32, u8); 4] = [(0.7, 40), (0.4, 80), (0.1, 150), (-0.2, 255)];

fn line(ui: &mut Ui, from: [f32; 2], to: [f32; 2], wide: f32, tint: Tint) {
    for (more, part) in SOFT {
        let wide = wide + more * 2.0 / ui.paint.scale();
        ui.paint.line(from, to, wide, thin(tint, part));
    }
}

fn arrow(ui: &mut Ui, from: [f32; 2], to: [f32; 2], tint: Tint) {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let long = dx.hypot(dy);
    if long < 12.0 {
        return;
    }
    let (x, y) = (dx / long, dy / long);
    let head = 14.0f32.min(long * 0.6);
    let neck = [to[0] - x * head, to[1] - y * head];
    let half = head * 0.45;
    line(ui, from, neck, 3.0, tint);
    let tip = |half: f32, to: [f32; 2]| {
        [
            to,
            [neck[0] - y * half, neck[1] + x * half],
            [neck[0] + y * half, neck[1] - x * half],
        ]
    };
    for (more, part) in SOFT {
        let soft = more / ui.paint.scale();
        let more = [to[0] + x * soft * 2.0, to[1] + y * soft * 2.0];
        ui.paint.shape(&tip(half + soft, more), thin(tint, part));
    }
}

fn covers(a: &Area, b: &Area) -> f32 {
    let both = a.cross(b);
    both.w.max(0.0) * both.h.max(0.0)
}

fn open(view: Area, off: f32) -> Area {
    let mut out = view.shrink(off);
    out.bottom(24.0_f32.min(out.h / 4.0));
    out
}

fn high_of(size: f32) -> f32 {
    (size * 1.25 / 4.0).ceil() * 4.0
}

fn flat(desk: &Desk, area: Area, kind: Kind) -> Flat {
    Flat {
        kind,
        area,
        place: desk.flat.places[kind as usize],
        port: None,
    }
}

fn box_in(desk: &Desk, view: Area, limits: Limits) -> Area {
    flat(desk, view, Kind::Top).box_of(limits.0, limits.1)
}

fn kind_of(ui: &Ui, desk: &Desk, view: Area) -> Kind {
    let own = |i: &usize| ui.place(&format!("view.{}", i + 1)) == Some(view);
    let slot = (0..4).find(own);
    slot.map_or(Kind::Top, |i| desk.views[i])
}

fn is_in(view: Area, mark: Area) -> bool {
    mark.x >= view.x
        && mark.y >= view.y
        && mark.x + mark.w <= view.x + view.w
        && mark.y + mark.h <= view.y + view.h
}

fn apart(a: Area, b: Area) -> f32 {
    let far = |a: f32, w: f32, b: f32, v: f32| (b - a - w).max(a - b - v).max(0.0);
    far(a.x, a.w, b.x, b.w).hypot(far(a.y, a.h, b.y, b.h))
}

pub(super) fn slot_of(ui: &Ui, desk: &Desk, kind: Kind) -> Option<(usize, Area)> {
    let slot = desk.views.iter().position(|k| *k == kind)?;
    let place = ui.place(&format!("view.{}", slot + 1))?;
    Some((slot, place)).filter(|(_, a)| a.w > 40.0 && a.h > 40.0)
}

fn part(ui: &Ui, name: &str) -> Option<Area> {
    let under = format!("{name}.");
    let rows = ui.places.iter().flatten();
    let rows = rows.filter(|(own, a)| own.starts_with(&under) && a.w > 0.0 && a.h > 0.0);
    let all = rows.map(|(_, a)| *a).reduce(union);
    ui.place(name).or(all)
}

fn union(a: Area, b: Area) -> Area {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    let right = (a.x + a.w).max(b.x + b.w);
    let low = (a.y + a.h).max(b.y + b.h);
    area(x, y, right - x, low - y)
}

fn largest(ui: &Ui, but: Option<Area>, near: Area) -> Option<Area> {
    let all = (1..=4).filter_map(|i| ui.place(&format!("view.{i}")));
    let all: Vec<Area> = all.filter(|a| but.is_none_or(|b| b != *a)).collect();
    let most = all.iter().map(|a| a.w * a.h).fold(0.0, f32::max);
    let large = all.into_iter().filter(|a| a.w * a.h >= most * 0.6);
    large.min_by(|a, b| apart(*a, near).total_cmp(&apart(*b, near)))
}

fn grown(at: Area, least: f32) -> Area {
    let more = |v: f32| ((least - v) / 2.0).max(0.0);
    let (x, y) = (more(at.w), more(at.h));
    area(at.x - x, at.y - y, at.w + x * 2.0, at.h + y * 2.0)
}

impl Bye {
    pub fn new(at: [f32; 2]) -> Bye {
        Bye { at }
    }

    pub fn show(&self, ui: &mut Ui) {
        let look = ui.look();
        note(ui, &ink(&look), self.at, BYE, None);
    }
}

fn note(ui: &mut Ui, ink: &Ink, at: [f32; 2], words: &str, off: Option<Area>) -> Area {
    let look = ui.look();
    let lines = ui.wrap(words, 380.0);
    let mut wide: f32 = 0.0;
    for words in &lines {
        wide = wide.max(ui.whole(words));
    }
    let high = look.sizes.line;
    let size = [wide + 16.0, lines.len() as f32 * high + 10.0];
    let x = at[0].min(ui.size[0] - size[0] - 8.0).max(8.0);
    let y = at[1].min(ui.size[1] - size[1] - 8.0).max(8.0);
    let mut ground = area(x.round(), y.round(), size[0], size[1]);
    if let Some(off) = off.filter(|o| covers(o, &ground) > 0.0) {
        let under = off.y + off.h + 4.0;
        let fits = under + size[1] < ui.size[1] - 8.0;
        ground.y = if fits { under } else { off.y - size[1] - 4.0 };
    }
    ui.paint.fill(ground, ink.ground);
    ui.paint.frame(ground, ink.ink);
    for (i, words) in lines.iter().enumerate() {
        let y = ground.y + 5.0 + i as f32 * high + (high - 16.0) / 2.0;
        ui.say([ground.x + 8.0, y], words, ink.ink);
    }
    ground
}

fn sentences(words: &str) -> Vec<&str> {
    words.split_inclusive(". ").map(str::trim).collect()
}

impl Block {
    fn new(
        ui: &mut Ui,
        style: Style,
        says: &str,
        count: &str,
        words: Vec<Word>,
        room: f32,
    ) -> Block {
        let sizes = ui.look().sizes;
        let size = match style {
            Style::Big => sizes.big,
            Style::Head => sizes.head.max(sizes.text),
            _ => sizes.text,
        };
        let room = (room - EDGE * 4.0).min(LONGEST);
        let mut lines = vec![];
        let parts = sentences(says);
        for part in &parts {
            lines.extend(ui.wrap_in(style, part, room));
        }
        let whole = ui.wrap_in(style, says, room);
        if lines.len() > parts.len() && whole.len() < lines.len() {
            lines = whole;
        }
        let mut wide: f32 = 0.0;
        for words in &lines {
            wide = wide.max(ui.long(style, words));
        }
        let mut rows = vec![vec![]];
        let mut x = if count.is_empty() {
            0.0
        } else {
            ui.whole(count) + HEAD
        };
        for (i, word) in words.iter().enumerate() {
            let mut long = ui.whole(&word.words);
            if !word.key.is_empty() {
                long += 8.0 + ui.whole(word.key);
            }
            if x > 0.0 && x + long > room {
                rows.push(vec![]);
                x = 0.0;
            }
            if let Some(row) = rows.last_mut() {
                row.push((i, x));
            }
            wide = wide.max(x + long);
            x += long + HEAD;
        }
        let high = high_of(size);
        let foot = rows.len() as f32 * (sizes.line + 4.0);
        Block {
            style,
            high,
            size: [wide.ceil(), lines.len() as f32 * high + foot],
            lines,
            count: count.into(),
            rows,
            words,
        }
    }

    fn at(&self, at: [f32; 2]) -> Area {
        area(at[0], at[1], self.size[0], self.size[1])
    }

    fn show(&self, ui: &mut Ui, at: [f32; 2], ink: &Ink, old: &[Link]) -> (Area, Vec<Link>) {
        let own = self.at(at);
        let mut ground = own.shrink(-EDGE);
        if self.style == Style::Big {
            ground.top(4.0);
        }
        ui.paint.fill(ground, ink.ground);
        for (i, words) in self.lines.iter().enumerate() {
            let y = own.y + i as f32 * self.high;
            ui.write_in(self.style, [own.x, y], words, ink.ink);
        }
        let top = own.y + self.lines.len() as f32 * self.high;
        (ground, self.row(ui, [own.x, top], ink, old))
    }

    fn row(&self, ui: &mut Ui, at: [f32; 2], ink: &Ink, old: &[Link]) -> Vec<Link> {
        let look = ui.look();
        let high = look.sizes.line + 4.0;
        let mut links = vec![];
        let own = at[0];
        let top = at[1] + 6.0;
        ui.say([own, top + 2.0], &self.count, ink.dim);
        for (k, row) in self.rows.iter().enumerate() {
            let y = top + k as f32 * high;
            for (i, x) in row {
                let word = &self.words[*i];
                let wide = ui.whole(&word.words);
                let place = area(own + x, y, wide, look.sizes.line);
                let was = old.iter().find(|l| l.name == word.name);
                let (over, down) = was.map_or((false, false), |l| (l.over, l.down));
                let (over, down) = (over && word.live, down && word.live);
                if over {
                    let tint = if down { ink.down } else { ink.over };
                    ui.paint.fill(place.shrink(-3.0), tint);
                }
                let tint = if word.live { ink.ink } else { ink.off };
                ui.say([place.x, y + 2.0], &word.words, tint);
                if word.live {
                    ui.paint
                        .across(place.x, y + look.sizes.line, wide, ink.line);
                }
                if !word.key.is_empty() {
                    ui.say([place.x + wide + 8.0, y + 2.0], word.key, ink.dim);
                }
                if ui.is_by_key(word.name) {
                    ui.paint.ring(place.shrink(-5.0), 2.0, ink.ink);
                }
                links.push(Link {
                    name: word.name,
                    area: place,
                    live: word.live,
                    over,
                    down,
                });
            }
        }
        links
    }
}

fn word(name: &'static str, words: &str, live: bool) -> Word {
    Word {
        name,
        words: words.into(),
        key: "",
        live,
    }
}

impl Tour {
    fn words(&self, step: &Step, at: (usize, usize), lost: Option<&str>, desk: &Desk) -> Vec<Word> {
        let play = step.word == "play";
        let mut out = vec![];
        if play && desk.game.is_none() {
            out.push(word("tour.game", "Folder of Zortch...", true));
        }
        out.push(word("tour.back", "Back", at != (0, 0)));
        let again = desk.tour.again.is_some();
        out.push(word(
            "tour.skip",
            if again { "Go on" } else { "Skip" },
            true,
        ));
        if let Some(words) = lost {
            out.push(word("tour.take", words, true));
        }
        if self.helps && !(play && desk.game.is_none()) {
            out.push(word("tour.do", "Do it for me", true));
        }
        out.push(Word {
            key: "Esc",
            ..word("tour.end", "End the tour", true)
        });
        out
    }

    fn says(step: &Step, desk: &Desk) -> &'static str {
        if step.word != "play" {
            step.says
        } else if desk.game.is_none() {
            LOST
        } else if desk.play.state == State::Plays {
            BACK
        } else {
            step.says
        }
    }

    pub fn show(&mut self, ui: &mut Ui, desk: &mut Desk) {
        self.page = None;
        let old = std::mem::take(&mut self.links);
        let Some((chapter, at)) = desk.tour.at else {
            return;
        };
        let Some(step) = step_at((chapter, at)) else {
            self.next(ui, desk, &old);
            return;
        };
        if step.word == "play" && desk.play.part.is_some() {
            self.waits(ui, desk, &old);
            return;
        }
        let look = ui.look();
        let ink = ink(&look);
        let goal = target(step, desk);
        let seen = goal.and_then(|g| self.seen(ui, desk, g));
        let hides = self.opens(ui, desk, goal);
        if hides && self.tries > 0 {
            self.tries -= 1;
            ui.again();
            self.links = old;
            return;
        }
        let lost = if self.tries > 0 {
            None
        } else if !in_hand(step, desk) {
            Some("Take the tool again")
        } else if seen.is_none() && goal.is_some() {
            Some("Show the place")
        } else {
            None
        };
        let all = all_steps(chapter);
        let more = |s: &&Step| !is_extra(s.word) || self.extra || s.word == step.word;
        let count = |all: &[Step]| all.iter().filter(more).count();
        let count = format!("{} of {}", count(&all[..=at]), count(all));
        let says = Tour::says(step, desk);
        let plain = !matches!(goal, Some(Target::View(_) | Target::Part(_)));
        let top = slot_of(ui, desk, Kind::Top).filter(|_| plain).map(|v| v.1);
        let first = || largest(ui, None, area(0.0, 0.0, 1.0, 1.0));
        let view = seen.as_ref().map(|s| s.view);
        let Some(view) = view.or(top).or_else(first) else {
            return;
        };
        let style = if view.w < NARROW || view.h < LOW {
            Style::Head
        } else {
            Style::Big
        };
        let words = |tour: &Tour| tour.words(step, (chapter, at), lost, desk);
        let styles = [Style::Big, Style::Head, Style::Bold];
        let blocks: Vec<Block> = styles
            .into_iter()
            .skip_while(|s| *s != style)
            .map(|s| Block::new(ui, s, says, &count, words(self), view.w))
            .collect();
        let plan = matches!(kind_of(ui, desk, view), Kind::Top);
        let part = plain && seen.as_ref().is_none_or(|s| !s.whole) && self.tries > 0;
        let near = std::mem::take(&mut self.near) && seen.is_some();
        if plan && (near || part) {
            self.tries = self.tries.saturating_sub(1);
            self.fits(desk, goal, view, &blocks);
            ui.again();
            self.links = old;
            return;
        }
        let place = match &seen {
            Some(seen) if seen.inside => self.finds(ui, desk, seen, &blocks, plain),
            _ => None,
        };
        if place.is_none() && plain && seen.is_some() && self.tries > 0 {
            self.tries -= 1;
            self.fits(desk, goal, view, &blocks);
            ui.again();
            self.links = old;
            return;
        }
        self.tries = 0;
        let (which, at) = place.unwrap_or_else(|| self.rests(ui, desk, &seen, view, &blocks));
        let block = &blocks[which];
        if let (Some(goal), Some(seen)) = (goal, &seen) {
            self.marks(ui, desk, &look, goal, seen, step);
        }
        let (ground, links) = block.show(ui, at, &ink, &old);
        self.links = links;
        desk.tour.covers.push(ground);
        if !in_hand(step, desk)
            && let Some(tool) = crate::desk::TOOLS
                .iter()
                .copied()
                .flatten()
                .find(|t| t.0 == wanted(step))
            && let Some(place) = ui.place(crate::commands::of(tool.1).word)
        {
            frame(ui, place.shrink(3.0), stroke(&look, false));
        }
        if let Some(slip) = &self.slip {
            let at = match slip.at {
                Some([x, y]) => [x + 16.0, y + 18.0],
                None => [ground.x, ground.y + ground.h + 4.0],
            };
            let over = note(ui, &ink, at, &slip.words, Some(ground));
            desk.tour.covers.push(over);
        }
        let shown = &mut ui.places;
        if let Some(places) = shown {
            places.insert("tour.words".into(), ground);
        }
    }

    fn seen(&self, ui: &Ui, desk: &Desk, goal: Target) -> Option<Seen> {
        let limits = match goal {
            Target::View(kind) => {
                let (_, view) = slot_of(ui, desk, kind)?;
                let inside = view.w >= NARROW && view.h >= LOW;
                let other = largest(ui, Some(view), view);
                return Some(Seen {
                    view: if inside { view } else { other.unwrap_or(view) },
                    mark: view,
                    inside,
                    whole: true,
                });
            }
            Target::Part(name) => {
                let mark = part(ui, name)?;
                return Some(Seen {
                    mark,
                    view: largest(ui, None, mark)?,
                    inside: false,
                    whole: true,
                });
            }
            Target::Pull(limits) | Target::Wall(limits) | Target::Carry(limits, _) => limits,
            Target::Spot(at) | Target::Look(at, _) => steps::around(at, steps::SQUARE * 0.75),
            Target::Body(place) => {
                let body = desk.live.shape.body(&place)?;
                (body.min, body.max)
            }
        };
        let (_, view) = slot_of(ui, desk, Kind::Top)?;
        let mark = grown(box_in(desk, view, limits), 26.0);
        let mark = area(
            mark.x.round(),
            mark.y.round(),
            mark.w.round(),
            mark.h.round(),
        );
        let whole = match goal {
            Target::Carry(_, to) => is_in(view, box_in(desk, view, to)),
            _ => true,
        };
        view.has(mark.middle()).then_some(Seen {
            view,
            mark,
            inside: true,
            whole: whole && is_in(view, mark),
        })
    }

    fn opens(&self, ui: &Ui, desk: &mut Desk, goal: Option<Target>) -> bool {
        let kind = match goal {
            Some(Target::View(kind)) => kind,
            Some(Target::Part(_)) | None => return false,
            Some(_) => Kind::Top,
        };
        let seen = |i: usize| {
            let place = ui.place(&format!("view.{}", i + 1));
            place.is_some_and(|a| a.w >= LEAST[0] && a.h >= LEAST[1])
        };
        let slot = desk.views.iter().position(|k| *k == kind);
        let Some(slot) = slot.filter(|i| !seen(*i)) else {
            return false;
        };
        if self.tries == 0 {
            return slot_of(ui, desk, kind).is_none();
        }
        match desk.theme {
            Theme::Above => desk.sight.main = kind,
            Theme::Inside if kind == Kind::Space => return false,
            Theme::Inside => {
                desk.sight.flat = kind;
                desk.sight.open = Some(true);
            }
            Theme::Classic => {
                if desk.large.is_none()
                    && let Some(there) = (0..4).find(|i| seen(*i))
                {
                    desk.views.swap(slot, there);
                } else if desk.large.is_none() && desk.pane.is_some() {
                    desk.pane = None;
                } else {
                    desk.large = Some(slot);
                }
            }
        }
        true
    }

    fn taken(ui: &Ui, desk: &Desk, view: Area) -> (Vec<Area>, Vec<Area>) {
        let kind = kind_of(ui, desk, view);
        let own = flat(desk, view, kind);
        let bodies = desk.live.shape.bodies.iter();
        let (rooms, mut things): (Vec<_>, Vec<_>) = bodies
            .filter(|b| b.place.list != "lights" && kind != Kind::Space)
            .map(|b| (b.place.list == "rooms", own.box_of(b.min, b.max)))
            .partition(|b| b.0);
        for i in 1..=4 {
            let name = ui.place(&format!("view.{i}.name"));
            things.extend(name.map(|n| (false, n.shrink(-4.0))));
        }
        let boxes = |all: Vec<(bool, Area)>| all.into_iter().map(|b| b.1).collect();
        (boxes(rooms), boxes(things))
    }

    fn finds(
        &mut self,
        ui: &mut Ui,
        desk: &Desk,
        seen: &Seen,
        blocks: &[Block],
        plain: bool,
    ) -> Option<(usize, [f32; 2])> {
        let free = open(seen.view, EDGE * 2.0);
        if !plain {
            let y = seen.view.y + 34.0;
            return Some((0, [free.x, y]));
        }
        let (rooms, things) = Tour::taken(ui, desk, seen.view);
        let mark = seen.mark;
        let around = rooms
            .iter()
            .filter(|r| covers(&r.shrink(-6.0), &mark) > 0.0)
            .fold(mark, |a, r| union(a, *r));
        let spot = |block: &Block, way: usize| {
            let [w, h] = block.size;
            let x = mark.x.min(free.x + free.w - w).max(free.x);
            let y = mark.y.min(free.y + free.h - h).max(free.y);
            match way {
                0 => [x, around.y - AWAY - h],
                1 => [x, around.y + around.h + AWAY],
                2 => [around.x + around.w + AWAY, y],
                _ => [around.x - AWAY - w, y],
            }
        };
        let fits = |block: &Block, at: [f32; 2]| {
            let own = block.at(at);
            let whole = own.x >= free.x - 0.5
                && own.y >= free.y - 0.5
                && own.x + own.w <= free.x + free.w + 0.5
                && own.y + own.h <= free.y + free.h + 0.5;
            let ground = own.shrink(-EDGE);
            whole
                && rooms
                    .iter()
                    .chain(&things)
                    .all(|t| covers(t, &ground) <= 0.0)
                && covers(&mark, &ground) <= 0.0
        };
        let ways = (0..blocks.len()).flat_map(|b| (0..4).map(move |w| (b, w)));
        let place = desk.flat.places[Kind::Top as usize];
        let [x, y, z] = place.at;
        let stands = Some(([x, y, z, place.zoom], seen.view));
        let moves = std::mem::replace(&mut self.stands, stands) != stands;
        if moves {
            ui.again();
        }
        let all = self
            .side
            .filter(|_| moves || ui.is_held())
            .into_iter()
            .chain(ways);
        for (which, way) in all.filter(|(b, _)| *b < blocks.len()) {
            let at = spot(&blocks[which], way).map(f32::round);
            if fits(&blocks[which], at) {
                self.side = Some((which, way));
                return Some((which, at));
            }
        }
        None
    }

    fn rests(
        &self,
        ui: &Ui,
        desk: &Desk,
        seen: &Option<Seen>,
        view: Area,
        blocks: &[Block],
    ) -> (usize, [f32; 2]) {
        let which = match seen {
            Some(seen) if seen.inside => blocks.len() - 1,
            _ => 0,
        };
        let block = &blocks[which];
        let free = open(view, EDGE * 2.0 + 4.0);
        let [w, h] = block.size;
        let (left, right) = (free.x, (free.x + free.w - w).max(free.x));
        let (top, low) = (free.y + 24.0, (free.y + free.h - h).max(free.y + 24.0));
        let mark = seen.as_ref().map(|s| s.mark);
        let [x, y] = mark.map_or([left, top], |m| m.middle());
        let near = [
            (x - w / 2.0).clamp(left, right),
            (y - h / 2.0).clamp(top, low),
        ];
        let (rooms, things) = Tour::taken(ui, desk, view);
        let cost = |at: &[f32; 2]| {
            let own = block.at(*at).shrink(-EDGE);
            let over = |all: &[Area]| all.iter().map(|t| covers(&own, t)).sum::<f32>();
            let part = mark.map_or(0.0, |m| covers(&own, &m) * 20.0 + apart(own, m));
            part + over(&things) * 4.0 + over(&rooms)
        };
        let all = [near, [left, top], [right, top], [left, low], [right, low]];
        let best = all
            .into_iter()
            .reduce(|a, b| if cost(&b) < cost(&a) { b } else { a });
        (which, best.unwrap_or([left, top]).map(f32::round))
    }

    fn fits(&self, desk: &mut Desk, goal: Option<Target>, view: Area, blocks: &[Block]) {
        let left = |b: &&Block| view.h - 56.0 - b.size[1] - AWAY - EDGE * 2.0;
        let roomy = blocks.iter().find(|b| left(b) >= view.h * 0.35);
        let Some(block) = roomy.or(blocks.last()) else {
            return;
        };
        let plan = desk.doc.kept().clone();
        let mark = match goal {
            Some(Target::Pull(limits) | Target::Wall(limits)) => Some(limits),
            Some(Target::Carry(from, to)) => Some(join(from, to)),
            _ => None,
        };
        let more = steps::second(&plan).filter(|_| matches!(goal, Some(Target::Body(_))));
        let mark = mark.or(more.map(|r| r.limits));
        let room = steps::first(&plan).map(|r| r.limits);
        let whole = match (mark, room) {
            (Some(a), Some(b)) => join(a, b),
            (Some(a), None) | (None, Some(a)) => a,
            (None, None) => return,
        };
        let [w, d] = [0, 2].map(|i| steps::wide(whole, i).max(64.0));
        let high = left(&block);
        let part = if room.is_none() { 0.5 } else { 0.82 };
        let across = f64::from(view.w) * part / w;
        let down = f64::from(high.max(view.h * 0.25)) / d;
        let zoom = across.min(down).min(0.6);
        let place = &mut desk.flat.places[Kind::Top as usize];
        place.zoom = zoom;
        let box_ = (d * zoom) as f32;
        let all = block.size[1] + AWAY + box_;
        let top = 28.0 + ((view.h - 56.0 - EDGE - all) / 2.0).max(0.0);
        let mid = top + block.size[1] + AWAY + box_ / 2.0;
        place.at[0] = f64::midpoint(whole.0[0], whole.1[0]);
        place.at[2] = f64::midpoint(whole.0[2], whole.1[2]) - f64::from(mid - view.h / 2.0) / zoom;
    }

    fn marks(&self, ui: &mut Ui, desk: &Desk, look: &Look, goal: Target, seen: &Seen, step: &Step) {
        let mark = seen.mark;
        let mut places = vec![("tour.mark", mark)];
        let point = |at: [f32; 2]| area(at[0] - 2.0, at[1] - 2.0, 4.0, 4.0);
        ui.paint.clip(if seen.inside {
            seen.view
        } else {
            area(0.0, 0.0, ui.size[0], ui.size[1])
        });
        let dark = !matches!(goal, Target::Pull(_));
        let own = stroke(look, dark);
        let of_map = |at: [f64; 3]| flat(desk, seen.view, Kind::Top).to_view(at);
        match goal {
            Target::Pull(_) => {
                dashes(ui, mark, own);
                let inset = 34.0f32.min(mark.w * 0.16).min(mark.h * 0.16);
                let from = [mark.x + inset, mark.y + inset];
                let to = [mark.x + mark.w - inset, mark.y + mark.h - inset];
                arrow(ui, from, to, own.0);
                let ink = ink(look).ink;
                let words = ["Drag from here", "to here"];
                if step.word == "room" && !ui.is_held() && mark.h > 110.0 && mark.w > 200.0 {
                    ui.say([mark.x + 12.0, mark.y + 9.0], words[0], ink);
                    let wide = ui.whole(words[1]);
                    let at = [mark.x + mark.w - 12.0 - wide, mark.y + mark.h - 27.0];
                    ui.say(at, words[1], ink);
                }
                places.push(("tour.from", point([mark.x, mark.y])));
                places.push(("tour.to", point([mark.x + mark.w, mark.y + mark.h])));
            }
            Target::Spot(_) | Target::Wall(_) | Target::Body(_) => dashes(ui, mark, own),
            Target::Look(from, to) => {
                dashes(ui, mark, own);
                let (from, to) = (of_map(from), of_map(to));
                let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
                let long = dx.hypot(dy).max(1.0);
                let out = mark.w / 2.0 + 6.0;
                let far = long.max(out + 34.0);
                let on = |by: f32| [from[0] + dx / long * by, from[1] + dy / long * by];
                arrow(ui, on(out), on(far), own.0);
                places.push(("tour.from", point(from)));
                places.push(("tour.to", point(on(far))));
            }
            Target::Carry(_, to) => {
                let there = grown(box_in(desk, seen.view, to), 26.0);
                dashes(ui, mark, own);
                dashes(ui, there, own);
                let (from, to) = (mark.middle(), there.middle());
                let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
                let long = dx.hypot(dy).max(1.0);
                let on = |by: f32| [from[0] + dx / long * by, from[1] + dy / long * by];
                arrow(
                    ui,
                    on(mark.w / 2.0 + 8.0),
                    on(long - there.w / 2.0 - 8.0),
                    own.0,
                );
                places.push(("tour.from", point(from)));
                places.push(("tour.to", point(to)));
            }
            Target::View(_) if seen.inside => {
                dashes(ui, mark.shrink(3.0), own);
            }
            Target::View(_) | Target::Part(_) => {
                frame(ui, mark, stroke(look, matches!(goal, Target::View(_))));
            }
        }
        ui.paint.unclip();
        if let Some(all) = &mut ui.places {
            for (name, place) in places {
                all.insert(name.into(), place);
            }
        }
    }

    fn waits(&mut self, ui: &mut Ui, desk: &mut Desk, old: &[Link]) {
        let look = ui.look();
        let top = ui.place("window.title").map_or(0.0, |t| t.y + t.h);
        let page = area(0.0, top, ui.size[0], ui.size[1] - top);
        let (what, part) = desk.play.part.clone().unwrap_or_default();
        let layer = ui.paint.layer(usize::from(ui.is_free()));
        ui.paint.fill(page, look.ground);
        let left = 32.0f32.max(page.w * 0.12).round();
        let mut y = (page.y + page.h * 0.32).round();
        let wide = (page.w - left * 2.0).min(560.0);
        let high = high_of(look.sizes.big);
        ui.write_in(Style::Big, [left, y], BACK, look.ink);
        y += high + 20.0;
        ui.paint.fill(area(left, y, wide, 6.0), look.line);
        let done = (wide * part.clamp(0.0, 1.0)).round();
        ui.paint.fill(area(left, y, done, 6.0), look.ink);
        y += 16.0;
        let gap = if what.ends_with('.') { "" } else { "," };
        let words = format!("{what}{gap} {:.0} %", part * 100.0);
        let whole = part <= 0.0 || part >= 1.0;
        ui.say([left, y], if whole { &what } else { &words }, look.dim);
        y += look.sizes.line + 16.0;
        let ink = Ink {
            ink: look.ink,
            dim: look.dim,
            off: look.off,
            line: look.line2,
            ground: look.ground,
            over: look.changed,
            down: look.on,
        };
        let stop = vec![word("tour.stop", "Stop", true)];
        let block = Block::new(ui, Style::Head, "", "", stop, wide);
        self.links = block.row(ui, [left, y], &ink, old);
        self.page = Some(page);
        ui.paint.layer(layer);
        ui.hush();
    }

    fn next(&mut self, ui: &mut Ui, desk: &mut Desk, old: &[Link]) {
        let look = ui.look();
        let ink = ink(&look);
        let play = ui.place("map.play").unwrap_or(area(0.0, 0.0, 1.0, 1.0));
        let Some(view) = largest(ui, None, play) else {
            return;
        };
        let style = if view.w < NARROW || view.h < LOW {
            Style::Head
        } else {
            Style::Big
        };
        let says = "That was your map. What next?";
        let place = desk.doc.folder().map(|f| {
            let mut last = f.iter().rev().map(|n| n.to_string_lossy().into_owned());
            let (own, over) = (last.next(), last.next());
            let two = [over, own].map(Option::unwrap_or_default);
            format!("It is in {}", two.join(std::path::MAIN_SEPARATOR_STR))
        });
        let place = place.unwrap_or_default();
        let row = look.sizes.row.max(22.0) + 6.0;
        let list = CHAPTERS.len() as f32 * row + 12.0;
        let mut block = None;
        for style in [style, Style::Head, Style::Bold] {
            let enough = vec![word("tour.enough", "That is enough", true)];
            let own = Block::new(ui, style, says, &place, enough, view.w);
            let fits = own.size[1] + list <= view.h - 48.0;
            block = Some(own);
            if fits {
                break;
            }
        }
        let Some(block) = block else {
            return;
        };
        let mut wide = block.size[0];
        for chapter in &CHAPTERS {
            wide = wide.max(ui.long(Style::Bold, chapter.title) + 34.0);
        }
        let size = [wide, block.size[1] + list];
        let all = (1..=4).filter_map(|i| ui.place(&format!("view.{i}")));
        let mut best: Option<(f32, [f32; 2])> = None;
        for own in all.filter(|a| a.w * a.h >= view.w * view.h * 0.6) {
            let free = open(own, EDGE * 3.0);
            let (rooms, _) = Tour::taken(ui, desk, own);
            let dark = kind_of(ui, desk, own) == Kind::Space;
            let (left, right) = (free.x, (free.x + free.w - size[0]).max(free.x));
            let top = free.y + 24.0;
            let low = (free.y + free.h - size[1]).max(top);
            for at in [[left, top], [left, low], [right, top], [right, low]] {
                let ground = area(at[0], at[1], size[0], size[1]).shrink(-EDGE);
                let over = rooms.iter().map(|r| covers(&ground, r)).sum::<f32>();
                let out = if is_in(own, ground) { 0.0 } else { 1e5 };
                let far = if own == view { 0.0 } else { 1.0 };
                let cost = over + out + far + if dark { 2000.0 } else { 0.0 };
                if best.is_none_or(|b| cost < b.0) {
                    best = Some((cost, at));
                }
            }
        }
        let Some((_, at)) = best else {
            return;
        };
        let at = at.map(f32::round);
        let ground = area(at[0], at[1], size[0], size[1]).shrink(-EDGE);
        ui.paint.fill(ground, ink.ground);
        let mut y = at[1];
        for words in &block.lines {
            ui.write_in(block.style, [at[0], y], words, ink.ink);
            y += block.high;
        }
        y += 8.0;
        let mut links = vec![];
        for (i, chapter) in CHAPTERS.iter().enumerate() {
            let place = area(at[0] - EDGE, y, size[0] + EDGE * 2.0, row);
            let was = old.iter().find(|l| l.name == GOES[i]);
            let (over, down) = was.map_or((false, false), |l| (l.over, l.down));
            if over {
                let tint = if down { ink.down } else { ink.over };
                ui.paint.fill(place, tint);
            }
            ui.paint.across(at[0], y, size[0], ink.line);
            let line = y + (row - 16.0) / 2.0;
            ui.bold([at[0], line], chapter.title, ink.ink);
            if desk.tour.ticks >> i & 1 == 1 {
                ui.tick([at[0] + size[0] - 16.0, line + 1.0], ink.ink);
            }
            if ui.is_by_key(GOES[i]) {
                ui.paint.ring(place, 2.0, ink.ink);
            }
            links.push(Link {
                name: GOES[i],
                area: place,
                live: true,
                over,
                down,
            });
            y += row;
        }
        ui.paint.across(at[0], y, size[0], ink.line);
        let foot = [at[0], y + 2.0];
        let more = block.row(ui, foot, &ink, old);
        links.extend(more);
        self.links = links;
        desk.tour.covers.push(ground);
        if let Some(slip) = &self.slip {
            let at = [ground.x, ground.y + ground.h + 4.0];
            let over = note(ui, &ink, at, &slip.words, None);
            desk.tour.covers.push(over);
        }
    }
}

fn wanted(step: &Step) -> crate::desk::Tool {
    use super::Hand;
    use crate::desk::Tool;
    match step.hand {
        Hand::Select => Tool::Select,
        Hand::Room => Tool::Room,
        Hand::Light => Tool::Light,
        Hand::Connect => Tool::Connect,
        Hand::Texture => Tool::Texture,
        Hand::Thing(_) => Tool::Thing,
    }
}

fn join(a: Limits, b: Limits) -> Limits {
    (
        [0, 1, 2].map(|i| a.0[i].min(b.0[i])),
        [0, 1, 2].map(|i| a.1[i].max(b.1[i])),
    )
}
