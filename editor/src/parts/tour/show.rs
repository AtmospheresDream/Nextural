use super::places::{self, union};
use super::steps::{self, Target};
use super::{
    Act, DONE, Step, TRIES, Tour, WALK, beat, is_extra, step_at, steps as all_steps, target,
};
use crate::desk::{Desk, Kind, Tool};
use crate::look::{Tint, rgb};
use crate::paint::{Area, area};
use crate::parts::play::State;
use crate::parts::toolbox;
use crate::plan::size::Limits;
use crate::ui::Ui;
use crate::view::Flat;

const WIDE: f32 = 300.0;
const PAD: f32 = 10.0;
const HIGH: f32 = 22.0;
const GAP: f32 = 6.0;
const POINT: f32 = 16.0;
const EDGE: f32 = 6.0;
const LEAST: [f32; 2] = [240.0, 150.0];

const PAPER: Tint = rgb(0xff_ff_e1);
const INK: Tint = rgb(0x00_00_00);
const DIM: Tint = rgb(0x50_50_40);
const RED: Tint = rgb(0xe0_30_10);
const WHITE: Tint = rgb(0xff_ff_ff);
const BLACK: Tint = rgb(0x10_10_10);

const BYE: &str = "The tour is here in Help, if you want to see it again.";
const LOST: &str = "Quarry did not find Zortch on this computer, and without it the map cannot be played. Choose the folder of the game, or skip this step.";
const PLAYS: &str = "In the game W, A, S and D walk, the left mouse button shoots, and E presses the exit. Alt+F4 brings you back here.";

pub struct Link {
    pub name: &'static str,
    pub area: Area,
    pub live: bool,
}

#[derive(Clone, PartialEq)]
pub struct Stands {
    key: String,
    mark: Area,
    size: [f32; 2],
    window: [f32; 2],
    at: Area,
}

struct Word {
    name: &'static str,
    words: &'static str,
    live: bool,
}

struct Note {
    title: String,
    count: String,
    says: String,
    bar: Option<f32>,
    words: Vec<Word>,
}

struct Seen {
    mark: Area,
    says: String,
    goal: Option<Target>,
    lost: bool,
}

fn word(name: &'static str, words: &'static str) -> Word {
    Word {
        name,
        words,
        live: true,
    }
}

fn dashes(ui: &mut Ui, at: Area) {
    ui.paint.ring(at.shrink(-1.0), 5.0, BLACK);
    for long in [true, false] {
        let whole = if long { at.w } else { at.h };
        let count = ((whole + 6.0) / 16.0).round().max(1.0);
        let step = (whole + 6.0) / count;
        for i in 0..count as usize {
            let from = i as f32 * step;
            let part = (step - 6.0).max(3.0);
            for far in [false, true] {
                let dash = match (long, far) {
                    (true, false) => area(at.x + from, at.y, part, 3.0),
                    (true, true) => area(at.x + from, at.y + at.h - 3.0, part, 3.0),
                    (false, false) => area(at.x, at.y + from, 3.0, part),
                    (false, true) => area(at.x + at.w - 3.0, at.y + from, 3.0, part),
                };
                ui.paint.fill(dash, RED);
            }
        }
    }
}

fn frame(ui: &mut Ui, at: Area) {
    ui.paint.ring(at.shrink(-1.0), 5.0, WHITE);
    ui.paint.ring(at, 3.0, RED);
}

fn arrow(ui: &mut Ui, from: [f32; 2], to: [f32; 2]) {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let long = dx.hypot(dy);
    if long < 12.0 {
        return;
    }
    let (x, y) = (dx / long, dy / long);
    let head = 14.0f32.min(long * 0.6);
    let neck = [to[0] - x * head, to[1] - y * head];
    let half = head * 0.5;
    ui.paint.line(from, neck, 3.0, RED);
    let tip = [
        to,
        [neck[0] - y * half, neck[1] + x * half],
        [neck[0] + y * half, neck[1] - x * half],
    ];
    ui.paint.shape(&tip, RED);
}

fn covers(a: &Area, b: &Area) -> f32 {
    let both = a.cross(b);
    both.w.max(0.0) * both.h.max(0.0)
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

fn is_in(view: Area, mark: Area) -> bool {
    mark.x >= view.x
        && mark.y >= view.y
        && mark.x + mark.w <= view.x + view.w
        && mark.y + mark.h <= view.y + view.h
}

pub(super) fn slot_of(ui: &Ui, desk: &Desk, kind: Kind) -> Option<(usize, Area)> {
    let slot = desk.views.iter().position(|k| *k == kind)?;
    let place = ui.place(&format!("view.{}", slot + 1))?;
    Some((slot, place)).filter(|(_, a)| a.w > 40.0 && a.h > 40.0)
}

fn grown(at: Area, least: f32) -> Area {
    let more = |v: f32| ((least - v) / 2.0).max(0.0);
    let (x, y) = (more(at.w), more(at.h));
    area(at.x - x, at.y - y, at.w + x * 2.0, at.h + y * 2.0)
}

fn round(at: Area) -> Area {
    area(at.x.round(), at.y.round(), at.w.round(), at.h.round())
}

fn join(a: Limits, b: Limits) -> Limits {
    (
        [0, 1, 2].map(|i| a.0[i].min(b.0[i])),
        [0, 1, 2].map(|i| a.1[i].max(b.1[i])),
    )
}

fn limits_of(desk: &Desk, goal: Target) -> Option<Limits> {
    Some(match goal {
        Target::Pull(limits) | Target::Wall(limits) | Target::Carry(limits, _) => limits,
        Target::Spot(at) | Target::Look(at, _) => steps::around(at, steps::SQUARE * 0.75),
        Target::Body(place) => {
            let body = desk.live.shape.body(&place)?;
            (body.min, body.max)
        }
    })
}

fn listed(ui: &Ui) -> Option<Area> {
    let rows = ui.places.iter().flatten();
    let rows = rows.filter(|(name, a)| name.starts_with("popup.") && a.w > 0.0 && a.h > 0.0);
    rows.map(|(_, a)| *a).reduce(union)
}

fn paper(ui: &mut Ui, at: Area) {
    ui.paint.fill(at, PAPER);
    ui.paint.frame(at, INK);
}

fn points(ui: &mut Ui, note: Area, mark: Area) {
    let mid = |from: f32, long: f32, own: f32, wide: f32| {
        let (low, high) = (from.max(own), (from + long).min(own + wide));
        let at = if high > low {
            f32::midpoint(low, high)
        } else {
            from + long / 2.0
        };
        at.clamp(own + 14.0, own + wide - 14.0).round()
    };
    let half = 8.0;
    let (right, low) = (note.x + note.w, note.y + note.h);
    let (base, tip) = if mark.x >= right {
        let y = mid(mark.y, mark.h, note.y, note.h);
        ([[right, y - half], [right, y + half]], [mark.x, y])
    } else if mark.x + mark.w <= note.x {
        let y = mid(mark.y, mark.h, note.y, note.h);
        (
            [[note.x, y + half], [note.x, y - half]],
            [mark.x + mark.w, y],
        )
    } else if mark.y >= low {
        let x = mid(mark.x, mark.w, note.x, note.w);
        ([[x + half, low], [x - half, low]], [x, mark.y])
    } else if mark.y + mark.h <= note.y {
        let x = mid(mark.x, mark.w, note.x, note.w);
        (
            [[x - half, note.y], [x + half, note.y]],
            [x, mark.y + mark.h],
        )
    } else {
        return;
    };
    let [a, b] = base;
    let into = [
        (note.x + note.w / 2.0 - tip[0]).signum(),
        (note.y + note.h / 2.0 - tip[1]).signum(),
    ];
    let deep = if a[0] == b[0] {
        [into[0], 0.0]
    } else {
        [0.0, into[1]]
    };
    let sink = |p: [f32; 2]| [p[0] + deep[0] * 1.5, p[1] + deep[1] * 1.5];
    ui.paint.shape(&[sink(a), sink(b), tip], PAPER);
    ui.paint.line(a, tip, 1.2, INK);
    ui.paint.line(b, tip, 1.2, INK);
}

fn answer(ui: &mut Ui, at: [f32; 2], words: &str, off: Option<Area>) -> Area {
    let high = ui.look().sizes.line;
    let lines = ui.wrap(words, WIDE);
    let mut wide: f32 = 0.0;
    for words in &lines {
        wide = wide.max(ui.whole(words));
    }
    let size = [wide + 14.0, lines.len() as f32 * high + 8.0];
    let x = at[0].min(ui.size[0] - size[0] - EDGE).max(EDGE);
    let y = at[1].min(ui.size[1] - size[1] - EDGE).max(EDGE);
    let mut ground = area(x.round(), y.round(), size[0], size[1]);
    if let Some(off) = off.filter(|o| covers(o, &ground) > 0.0) {
        let under = off.y + off.h + 4.0;
        let fits = under + size[1] < ui.size[1] - EDGE;
        ground.y = if fits { under } else { off.y - size[1] - 4.0 };
    }
    paper(ui, ground);
    for (i, words) in lines.iter().enumerate() {
        let y = ground.y + 4.0 + i as f32 * high + (high - 16.0) / 2.0;
        ui.say([ground.x + 7.0, y], words, INK);
    }
    ground
}

impl Note {
    fn size(&self, ui: &mut Ui) -> (Vec<String>, Vec<f32>, [f32; 2]) {
        let high = ui.look().sizes.line;
        let wides = self.words.iter().map(|w| ui.whole(w.words) + 16.0);
        let wides: Vec<f32> = wides.collect();
        let row = wides.iter().sum::<f32>() + GAP * wides.len().saturating_sub(1) as f32;
        let most = (ui.size[0] - EDGE * 2.0 - PAD * 2.0).max(120.0);
        let room = WIDE.max(row).min(most);
        let lines = ui.wrap(&self.says, room);
        let bar = if self.bar.is_some() { 18.0 } else { 0.0 };
        let text = lines.len() as f32 * high;
        let tall = PAD + high + 4.0 + text + bar + 10.0 + HIGH + PAD;
        (lines, wides, [room + PAD * 2.0, tall])
    }
}

fn stand(
    ui: &Ui,
    (mark, steps, dear): (Area, i32, f32),
    [w, h]: [f32; 2],
    hard: &[Area],
    soft: &[Area],
) -> Area {
    let whole = area(0.0, 0.0, ui.size[0], ui.size[1]).shrink(EDGE);
    let lines = |from: f32, long: f32, own: f32, least: f32, most: f32| {
        let most = most.max(least);
        let mid = from + long / 2.0;
        let all = [
            from,
            mid - own / 2.0,
            from + long - own,
            mid - own + 24.0,
            mid - 24.0,
        ];
        all.map(|v| v.clamp(least, most))
    };
    let xs = lines(mark.x, mark.w, w, whole.x, whole.x + whole.w - w);
    let ys = lines(mark.y, mark.h, h, whole.y, whole.y + whole.h - h);
    let mut all = vec![];
    for step in 0..steps {
        let far = POINT + step as f32 * 16.0;
        let more = step as f32 * dear;
        let (right, low) = (mark.x + mark.w + far, mark.y + mark.h + far);
        for y in ys {
            all.push((more, [right, y]));
            all.push((more + 10.0, [mark.x - far - w, y]));
        }
        for x in xs {
            all.push((more + 5.0, [x, low]));
            all.push((more + 15.0, [x, mark.y - far - h]));
        }
    }
    let (right, low) = (mark.x + mark.w - 14.0, mark.y + mark.h - 14.0);
    for x in [mark.x + 14.0, right - w] {
        for y in [low - h, mark.y + 30.0] {
            all.push((1e6, [x, y]));
        }
    }
    let own = |at: [f32; 2]| round(area(at[0], at[1], w, h));
    let over = |own: &Area, all: &[Area]| all.iter().map(|a| covers(own, a)).sum::<f32>();
    let cost = |(more, at): &(f32, [f32; 2])| {
        let own = own(*at);
        let out = if is_in(whole.shrink(-1.0), own) {
            0.0
        } else {
            1e12
        };
        more + out + over(&own, hard) * 1e4 + over(&own, soft)
    };
    let best = all
        .iter()
        .reduce(|a, b| if cost(b) < cost(a) { b } else { a });
    own(best.map_or([whole.x, whole.y], |b| b.1))
}

impl Tour {
    fn buttons(&self, step: &Step, at: (usize, usize), lost: bool, desk: &Desk) -> Vec<Word> {
        if at.0 == WALK {
            let last = at.1 + 1 == all_steps(WALK).len();
            let mut out = vec![Word {
                live: at.1 > 0,
                ..word("tour.back", "Back")
            }];
            out.push(word("tour.skip", if last { "First map" } else { "Next" }));
            if !last {
                out.push(word("tour.walked", "Skip the walk"));
            }
            out.push(word("tour.end", "End the tour"));
            return out;
        }
        let play = step.word == "play";
        if play && desk.play.state != State::Rest || play && desk.play.part.is_some() {
            return vec![word("tour.stop", "Stop")];
        }
        let mut out = vec![word("tour.back", "Back")];
        let again = desk.tour.again.is_some();
        out.push(word("tour.skip", if again { "Next" } else { "Skip" }));
        if lost {
            out.push(word("tour.take", "Show the place"));
        } else if play && desk.game.is_none() {
            out.push(word("tour.game", "Folder of Zortch..."));
        } else if self.helps {
            out.push(word("tour.do", "Do it for me"));
        }
        out.push(word("tour.end", "End the tour"));
        out
    }

    fn seen(&self, ui: &Ui, desk: &Desk, step: &'static Step) -> Option<(Seen, bool)> {
        let now = beat(step, desk);
        let goal = target(now.act, desk);
        let top = slot_of(ui, desk, Kind::Top).map(|v| v.1);
        let here = goal.zip(top).and_then(|(goal, view)| {
            let mark = round(grown(box_in(desk, view, limits_of(desk, goal)?), 26.0));
            let to = match goal {
                Target::Carry(_, to) => is_in(view, box_in(desk, view, to)),
                Target::Look(_, to) => view.has(flat(desk, view, Kind::Top).to_view(to)),
                _ => true,
            };
            (is_in(view, mark) && to).then_some(mark)
        });
        let held = desk.tool == Tool::Light && now.key == "away";
        let key = if held { "lamp" } else { now.key };
        let found = places::find(ui, desk, key, here)?;
        let mut says = found.says.to_owned();
        if now.act == Act::Try {
            let bare = steps::first(desk.doc.kept()).is_none();
            if self.turned {
                says = DONE.into();
            } else if !bare {
                says = says.replace(" It is still empty.", "");
            }
        }
        let on_map = found.part == places::HERE;
        let seen = Seen {
            mark: if on_map {
                found.area
            } else {
                round(found.area)
            },
            says,
            goal: goal.filter(|_| on_map),
            lost: false,
        };
        Some((seen, found.last))
    }

    fn lost(&self, ui: &Ui, desk: &Desk, step: &'static Step) -> Option<Seen> {
        let now = beat(step, desk);
        let kind = match now.act {
            Act::Map(_) | Act::Choose(_) | Act::Drop => Kind::Top,
            _ => Kind::Space,
        };
        let way = places::way(now.key)?;
        Some(Seen {
            mark: slot_of(ui, desk, kind).map(|v| v.1)?,
            says: way.classic.last()?.1.into(),
            goal: None,
            lost: true,
        })
    }

    fn opens(ui: &Ui, desk: &mut Desk, act: Act) -> bool {
        let kind = match act {
            Act::Map(_) | Act::Choose(_) | Act::Drop | Act::Try => Kind::Top,
            Act::Look | Act::Paint => Kind::Space,
            _ => return false,
        };
        if !ui.look().is_classic() {
            return false;
        }
        let seen = |i: usize| {
            let place = ui.place(&format!("view.{}", i + 1));
            place.is_some_and(|a| a.w >= LEAST[0] && a.h >= LEAST[1])
        };
        let slot = desk.views.iter().position(|k| *k == kind);
        let Some(slot) = slot.filter(|i| !seen(*i)) else {
            return false;
        };
        if desk.large.is_none()
            && let Some(there) = (0..4).find(|i| seen(*i))
        {
            desk.views.swap(slot, there);
        } else if desk.large.is_none() && desk.pane.is_some() {
            desk.pane = None;
        } else {
            desk.large = Some(slot);
        }
        true
    }

    fn fits(ui: &Ui, desk: &mut Desk, goal: Target) -> bool {
        let Some((_, view)) = slot_of(ui, desk, Kind::Top) else {
            return false;
        };
        let plan = desk.doc.kept().clone();
        let Some(mark) = limits_of(desk, goal) else {
            return false;
        };
        let mut whole = match goal {
            Target::Carry(from, to) => join(from, to),
            _ => mark,
        };
        let second = steps::second(&plan).filter(|_| !matches!(goal, Target::Pull(_)));
        for room in [steps::first(&plan), second].into_iter().flatten() {
            whole = join(whole, room.limits);
        }
        let shown = box_in(desk, view, whole);
        let free = area(view.x + 20.0, view.y + 26.0, view.w - 40.0, view.h - 46.0);
        let large = shown.w >= view.w * 0.3 || shown.h >= view.h * 0.3;
        if is_in(free, shown) && large {
            return false;
        }
        let [w, d] = [0, 2].map(|i| steps::wide(whole, i).max(64.0));
        let part = if steps::first(&plan).is_none() {
            0.6
        } else {
            0.76
        };
        let zoom = (f64::from(view.w) * part / w).min(f64::from(view.h) * part / d);
        let place = &mut desk.flat.places[Kind::Top as usize];
        place.zoom = zoom.min(0.6);
        place.at[0] = f64::midpoint(whole.0[0], whole.1[0]);
        place.at[2] = f64::midpoint(whole.0[2], whole.1[2]) - 4.0 / place.zoom;
        true
    }

    fn soft(ui: &Ui, desk: &Desk, on_map: bool) -> Vec<Area> {
        let mut out = vec![];
        if let Some((_, view)) = slot_of(ui, desk, Kind::Top) {
            let own = flat(desk, view, Kind::Top);
            for body in &desk.live.shape.bodies {
                let seen = own.box_of(body.min, body.max).cross(&view);
                if seen.w > 0.0 && seen.h > 0.0 {
                    out.push(seen);
                }
            }
        }
        let space = slot_of(ui, desk, Kind::Space).filter(|_| on_map);
        out.extend(space.map(|v| v.1.shrink(v.1.w * 0.12)));
        let more = [
            "column.values",
            "shelf.in",
            "browser.tiles",
            "toolbox",
            "properties",
            "explorer",
        ];
        out.extend(more.iter().filter_map(|n| places::whole(ui, n)));
        if let Some(menu) = places::whole(ui, "menu") {
            let head = area(0.0, 0.0, ui.size[0], menu.y + menu.h);
            out.extend([head; 3]);
        }
        out
    }

    fn brings(&mut self, key: &'static str, ui: &mut Ui, desk: &mut Desk) {
        let part = places::in_toolbox(key).filter(|_| !ui.look().is_classic());
        let Some((part, (group, _))) = part.and_then(|p| Some((p, toolbox::home(p)?))) else {
            self.brought = None;
            return;
        };
        let now = Some((key, desk.windows.folded.contains(group)));
        if self.brought == now {
            return;
        }
        if self.brought.is_none_or(|b| b.0 != key) {
            desk.windows.find.clear();
        }
        self.brought = now;
        desk.windows.wants = Some(part.into());
        ui.again();
    }

    fn marks(ui: &mut Ui, desk: &Desk, seen: &Seen) -> Vec<Area> {
        let mark = seen.mark;
        let mut places = vec![("tour.mark", mark)];
        let mut hard = vec![mark.shrink(-4.0)];
        let view = slot_of(ui, desk, Kind::Top).map(|v| v.1);
        let point = |at: [f32; 2]| area(at[0] - 2.0, at[1] - 2.0, 4.0, 4.0);
        let of_map = |view: Area, at: [f64; 3]| flat(desk, view, Kind::Top).to_view(at);
        let (Some(goal), Some(view)) = (seen.goal, view) else {
            let views = ui.places.iter().flatten();
            let whole = |(n, a): (&String, &Area)| n.starts_with("view.") && *a == mark;
            let inner = views.into_iter().any(whole);
            let whole = area(0.0, 0.0, ui.size[0], ui.size[1]);
            let around = mark.shrink(-4.0).cross(&whole.shrink(1.0));
            frame(ui, if inner { mark } else { around });
            if let Some(all) = &mut ui.places {
                all.insert("tour.mark".into(), mark);
            }
            return hard;
        };
        ui.paint.clip(view);
        dashes(ui, mark);
        match goal {
            Target::Pull(_) => {
                let inset = 30.0f32.min(mark.w * 0.16).min(mark.h * 0.16);
                let from = [mark.x + inset, mark.y + inset];
                let to = [mark.x + mark.w - inset, mark.y + mark.h - inset];
                arrow(ui, from, to);
                places.push(("tour.from", point([mark.x, mark.y])));
                places.push(("tour.to", point([mark.x + mark.w, mark.y + mark.h])));
            }
            Target::Spot(_) | Target::Wall(_) | Target::Body(_) => {}
            Target::Look(from, to) => {
                let (from, to) = (of_map(view, from), of_map(view, to));
                let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
                let long = dx.hypot(dy).max(1.0);
                let out = mark.w / 2.0 + 6.0;
                let far = long.max(out + 34.0);
                let on = |by: f32| [from[0] + dx / long * by, from[1] + dy / long * by];
                arrow(ui, on(out), on(far));
                places.push(("tour.from", point(from)));
                places.push(("tour.to", point(on(far))));
                hard.push(union(mark, point(on(far)).shrink(-10.0)));
            }
            Target::Carry(_, to) => {
                let there = round(grown(box_in(desk, view, to), 26.0));
                dashes(ui, there);
                let (from, to) = (mark.middle(), there.middle());
                let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
                let long = dx.hypot(dy).max(1.0);
                let on = |by: f32| [from[0] + dx / long * by, from[1] + dy / long * by];
                arrow(ui, on(mark.w / 2.0 + 8.0), on(long - there.w / 2.0 - 8.0));
                places.push(("tour.from", point(from)));
                places.push(("tour.to", point(to)));
                hard.push(union(mark, there));
            }
        }
        ui.paint.unclip();
        if let Some(all) = &mut ui.places {
            for (name, place) in places {
                all.insert(name.into(), place);
            }
        }
        hard
    }

    fn draw(
        &mut self,
        ui: &mut Ui,
        desk: &mut Desk,
        key: String,
        note: &Note,
        seen: &Seen,
    ) -> Option<&'static str> {
        ui.hush();
        let popup = listed(ui).filter(|_| !ui.is_free());
        let question = ui
            .place("question")
            .filter(|_| ui.place("question.add-rule").is_some());
        let depth = match (ui.is_free(), popup.is_some() || question.is_some()) {
            (true, _) => 1,
            (_, true) => 4,
            _ => usize::from(ui.is_open("values.colour.colours")),
        };
        let layer = ui.paint.layer(depth);
        let mut hard = Tour::marks(ui, desk, seen);
        hard.extend(popup.map(|p| p.shrink(-6.0)));
        hard.extend(question.map(|p| p.shrink(-6.0)));
        let (lines, wides, size) = note.size(ui);
        let mark = seen.mark;
        let window = ["toolbox", "explorer", "properties"].map(|n| ui.place(n));
        let mut windows = window.into_iter().flatten();
        let window = windows.find(|w| seen.goal.is_none() && w.has(mark.middle()));
        hard.extend(window);
        let beside = window.map_or(mark, |w| area(w.x, mark.y, w.w, mark.h));
        let same = |s: &Stands| {
            s.key == key && s.size == size && s.window == ui.size && {
                let clear = hard.iter().all(|h| covers(h, &s.at) <= 0.0);
                clear && (s.mark == mark || ui.is_held())
            }
        };
        let at = match self.stands.take().filter(same) {
            Some(old) => old.at,
            None => {
                let (steps, dear) = if seen.goal.is_some() {
                    (8, 900.0)
                } else {
                    (5, 2200.0)
                };
                let soft = Tour::soft(ui, desk, seen.goal.is_some());
                stand(ui, (beside, steps, dear), size, &hard, &soft)
            }
        };
        self.stands = Some(Stands {
            key,
            mark,
            size,
            window: ui.size,
            at,
        });
        paper(ui, at);
        points(
            ui,
            at,
            mark.shrink(if seen.goal.is_some() { -1.0 } else { -5.0 }),
        );
        let high = ui.look().sizes.line;
        let (x, mut y) = (at.x + PAD, at.y + PAD);
        let sink = (high - 16.0) / 2.0;
        ui.bold([x, y + sink], &note.title, INK);
        let wide = ui.whole(&note.count);
        ui.say([at.x + at.w - PAD - wide, y + sink], &note.count, DIM);
        y += high + 4.0;
        for words in &lines {
            ui.say([x, y + sink], words, INK);
            y += high;
        }
        if let Some(part) = note.bar {
            ui.progress(area(x, y + 5.0, at.w - PAD * 2.0, 13.0), part);
        }
        let y = at.y + at.h - PAD - HIGH;
        let mut left = x;
        let mut hit = self.pushed.take();
        self.links.clear();
        for (i, word) in note.words.iter().enumerate() {
            let last = i + 1 == note.words.len() && i > 0;
            let from = if last {
                at.x + at.w - PAD - wides[i]
            } else {
                left
            };
            let place = area(from, y, wides[i], HIGH);
            left += wides[i] + GAP;
            if ui.button(word.name, place, word.words, word.live) {
                hit = Some(word.name);
            }
            self.links.push(Link {
                name: word.name,
                area: place,
                live: word.live,
            });
        }
        self.ground = Some(at);
        desk.tour.covers.push(at);
        if let Some(slip) = &self.slip {
            let from = match slip.at {
                Some([x, y]) => [x + 14.0, y + 20.0],
                None => [at.x, at.y + at.h + 4.0],
            };
            let over = answer(ui, from, &slip.words, Some(at));
            desk.tour.covers.push(over);
        }
        if let Some(places) = &mut ui.places {
            places.insert("tour.words".into(), at);
        }
        ui.paint.layer(layer);
        hit
    }

    fn found(&mut self, ui: &mut Ui, desk: &mut Desk, key: &'static str) {
        self.brings(key, ui, desk);
        let Some(found) = places::find(ui, desk, key, None) else {
            self.finds = None;
            return;
        };
        self.reached = found.last;
        self.list = None;
        self.framed = Some(found.area);
        let line = places::FINDS.iter().find(|f| f.1 == key);
        let note = Note {
            title: line.map_or("", |l| l.0).into(),
            count: String::new(),
            says: found.says.into(),
            bar: None,
            words: vec![
                word("tour.list", "Back to the list"),
                word("tour.shut", "Close"),
            ],
        };
        let seen = Seen {
            mark: round(found.area),
            says: String::new(),
            goal: None,
            lost: false,
        };
        let key = format!("{key} {}", found.part);
        if let Some(name) = self.draw(ui, desk, key, &note, &seen) {
            self.acts(name, desk);
            ui.again();
        }
    }

    pub fn show(&mut self, ui: &mut Ui, desk: &mut Desk) {
        (self.ground, self.framed, self.list) = (None, None, None);
        self.reached = false;
        if let Some(key) = self.finds {
            self.found(ui, desk, key);
            return;
        }
        if !desk.tour.shown {
            if self.bye.is_some()
                && let Some(help) = ui.place("menu.help")
            {
                let layer = ui.paint.layer(usize::from(ui.is_free()));
                let at = [help.x, help.y + help.h + POINT];
                let own = answer(ui, at, BYE, None);
                points(ui, own, help);
                ui.paint.layer(layer);
            }
            return;
        }
        let Some((chapter, at)) = desk.tour.at else {
            return;
        };
        let Some(step) = step_at((chapter, at)).filter(|_| self.begun == Some((chapter, at)))
        else {
            return;
        };
        let now = beat(step, desk);
        if self.beat != now.key {
            (self.beat, self.tries) = (now.key, TRIES);
        }
        if self.tries > 0 && !ui.is_held() {
            self.tries -= 1;
            let goal = target(now.act, desk);
            if Tour::opens(ui, desk, now.act) || goal.is_some_and(|g| Tour::fits(ui, desk, g)) {
                ui.again();
                return;
            }
        }
        self.brings(now.key, ui, desk);
        let seen = self.seen(ui, desk, step);
        let last = seen.as_ref().is_some_and(|s| s.1);
        let Some(seen) = seen.map(|s| s.0).or_else(|| self.lost(ui, desk, step)) else {
            return;
        };
        self.reached = last;
        self.framed = Some(seen.mark);
        if last && matches!(now.act, Act::Take(_)) {
            let key = places::find(ui, desk, now.key, None).and_then(|f| f.list);
            self.list = key.or(Some(seen.mark));
        }
        let play = step.word == "play";
        let part = desk.play.part.clone().filter(|_| play);
        let busy = play && desk.play.state != State::Rest;
        let mut says = seen.says.clone();
        if play && desk.game.is_none() {
            says = LOST.into();
        } else if busy || part.is_some() {
            says = PLAYS.into();
        }
        if let Some((what, part)) = &part {
            let gap = if what.ends_with('.') { "" } else { "," };
            says += &if *part < 1.0 {
                format!("\n{what}{gap} {:.0} %", part * 100.0)
            } else {
                format!("\n{what}")
            };
        }
        let all = all_steps(chapter);
        let more = |s: &&Step| !is_extra(s.word) || self.extra || s.word == step.word;
        let count = |all: &[Step]| all.iter().filter(more).count();
        let old = places::OLD.iter().find(|o| o.0 == step.word);
        let old = old.filter(|_| ui.look().is_classic());
        let note = Note {
            title: old.map_or(step.title, |o| o.1).into(),
            count: format!("{} of {}", count(&all[..=at]), count(all)),
            says,
            bar: part.map(|p| p.1),
            words: self.buttons(step, (chapter, at), seen.lost, desk),
        };
        let key = format!("{chapter} {at} {}", seen.says);
        if let Some(name) = self.draw(ui, desk, key, &note, &seen) {
            self.acts(name, desk);
            ui.again();
        }
    }
}
