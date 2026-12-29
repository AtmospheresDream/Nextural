use super::{Space, grips};
use crate::commands::Do;
use crate::desk::{Desk, Kind, Tool};
use crate::look::{Tint, rgb, thin, view as colour};
use crate::paint::{Area, area};
use crate::parts::space::HALF_VIEW;
use crate::plan::size::{Frame, Limits, middle};
use crate::plan::turn;
use crate::ui::Ui;
use crate::view::Flat;
use crate::window::Shape;
use grips::Grip;

pub const ARM: f32 = 80.0;
pub const RING: f32 = 74.0;
const HEAD: f32 = 17.0;
const ELBOW: f32 = 28.0;
const LEAST: f32 = 16.0;
const NEAR: f64 = 32.0;
const AXES: [Tint; 3] = [rgb(0xf0_3e_2a), rgb(0x3a_cf_52), rgb(0x4a_94_ff)];
const PALE: [Tint; 3] = [rgb(0xff_b4_a8), rgb(0xb4_ff_c0), rgb(0xb8_d8_ff)];
pub const NAMES: [&str; 3] = ["across", "up", "deep"];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    #[default]
    Move,
    Turn,
    Scale,
}

pub const MODES: [(Mode, Do, &str); 3] = [
    (Mode::Move, Do::Move, "strip.move"),
    (Mode::Turn, Do::Spin, "strip.turn"),
    (Mode::Scale, Do::Scale, "strip.scale"),
];

pub fn of(id: Do) -> Option<Mode> {
    MODES.iter().find(|m| m.1 == id).map(|m| m.0)
}

pub fn mode(desk: &Desk) -> Mode {
    match desk.tool {
        Tool::Select => desk.strip.mode,
        _ => Mode::Move,
    }
}

pub fn order(id: Do, desk: &mut Desk) -> bool {
    let Some(mode) = of(id) else {
        return false;
    };
    desk.strip.mode = mode;
    desk.tool = Tool::Select;
    desk.arrows = true;
    desk.say("");
    true
}

pub fn by_quarters(desk: &Desk) -> bool {
    !turn::turns_freely(desk.doc.kept(), desk.doc.chosen())
}

pub fn words(desk: &Desk) -> &'static str {
    let none = grips::target(desk).is_some_and(|t| grips::lacks(desk, &t));
    let chosen = desk.doc.chosen();
    let quarters = by_quarters(desk);
    let room = chosen.iter().any(|p| p.list == "rooms");
    match desk.strip.mode {
        Mode::Turn if none => "This does not turn. W moves, R scales.",
        Mode::Scale if none => "This has a fixed size in the game. W moves, E turns.",
        Mode::Move => "Drag it or an arrow. Shift and an arrow copies it. E turns, R scales.",
        Mode::Turn if quarters && room => {
            "Drag a ring. A box room turns by 90 degrees. W moves, R scales."
        }
        Mode::Turn if quarters => "Drag a ring. This turns by 90 degrees. W moves, R scales.",
        Mode::Turn => "Drag a ring. Hold Ctrl for any angle. W moves, R scales.",
        Mode::Scale => "Drag a handle. Shift keeps the shape, Alt grows from the middle.",
    }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

fn plus(p: [f64; 3], way: [f64; 3], far: f64) -> [f64; 3] {
    [0, 1, 2].map(|i| p[i] + way[i] * far)
}

pub fn unit(axis: usize) -> [f64; 3] {
    let mut out = [0.0; 3];
    out[axis] = 1.0;
    out
}

pub fn along(p: [f64; 3], n: [f64; 3], eye: [f64; 3], ray: [f64; 3]) -> Option<f64> {
    let w = [0, 1, 2].map(|i| p[i] - eye[i]);
    let (b, c) = (dot(n, ray), dot(ray, ray));
    let (d, e) = (dot(n, w), dot(ray, w));
    let under = c - b * b;
    (under > c * 1e-4).then(|| (b * e - c * d) / under)
}

pub fn base(axis: usize) -> [[f64; 3]; 2] {
    match axis {
        0 => [unit(1), unit(2)],
        1 => [[0.0, 0.0, -1.0], [-1.0, 0.0, 0.0]],
        _ => [unit(0), unit(1)],
    }
}

pub fn round(at: [f64; 3], axis: usize, angle: f64, far: f64) -> [f64; 3] {
    let [u, v] = base(axis);
    let (sin, cos) = angle.to_radians().sin_cos();
    [0, 1, 2].map(|i| at[i] + (u[i] * cos + v[i] * sin) * far)
}

pub fn angle(at: [f64; 3], axis: usize, p: [f64; 3]) -> f64 {
    let [u, v] = base(axis);
    let way = [0, 1, 2].map(|i| p[i] - at[i]);
    dot(way, v).atan2(dot(way, u)).to_degrees()
}

#[derive(Clone, Copy)]
pub enum Sight<'a> {
    Flat(&'a Flat),
    Space(&'a Space),
}

impl Sight<'_> {
    pub fn area(&self) -> Area {
        match self {
            Sight::Flat(view) => view.area,
            Sight::Space(view) => view.area,
        }
    }

    pub fn kind(&self) -> Kind {
        match self {
            Sight::Flat(view) => view.kind,
            Sight::Space(_) => Kind::Space,
        }
    }

    pub fn spot(&self, p: [f64; 3]) -> Option<[f32; 2]> {
        match self {
            Sight::Flat(view) => Some(view.to_view(p)),
            Sight::Space(view) => view.to_view(p),
        }
    }

    pub fn per(&self, p: [f64; 3]) -> Option<f64> {
        match self {
            Sight::Flat(view) => Some(1.0 / view.place.zoom),
            Sight::Space(view) => {
                let deep = dot([0, 1, 2].map(|i| p[i] - view.eye.at[i]), view.eye.ahead());
                let half = f64::from(view.area.h) / 2.0 / HALF_VIEW;
                (deep > NEAR).then(|| deep / half)
            }
        }
    }

    pub fn toward(&self, p: [f64; 3]) -> [f64; 3] {
        match self.kind() {
            Kind::Top => unit(1),
            Kind::Front => unit(2),
            Kind::Side => [-1.0, 0.0, 0.0],
            Kind::Space => {
                let Sight::Space(view) = self else {
                    return unit(1);
                };
                let way = [0, 1, 2].map(|i| view.eye.at[i] - p[i]);
                let long = dot(way, way).sqrt().max(1e-6);
                way.map(|v| v / long)
            }
        }
    }

    pub fn deep(&self) -> Option<usize> {
        let (a, b, _) = self.kind().axes();
        (self.kind() != Kind::Space).then_some(3 - a - b)
    }

    pub fn line(&self, mouse: [f32; 2], at: [f64; 3], way: [f64; 3]) -> Option<f64> {
        match self {
            Sight::Space(view) => along(at, way, view.eye.at, view.ray(mouse)),
            Sight::Flat(view) => {
                let (a, b, _) = view.kind.axes();
                let to = view.to_map(mouse);
                let long = way[a] * way[a] + way[b] * way[b];
                let far = (to[a] - at[a]) * way[a] + (to[b] - at[b]) * way[b];
                (long > 0.05).then(|| far / long)
            }
        }
    }

    pub fn plane(&self, mouse: [f32; 2], at: [f64; 3], axis: usize) -> Option<[f64; 3]> {
        match self {
            Sight::Flat(view) => {
                let mut to = view.to_map(mouse);
                to[axis] = at[axis];
                Some(to)
            }
            Sight::Space(view) => {
                let ray = view.ray(mouse);
                let far = (at[axis] - view.eye.at[axis]) / ray[axis];
                let fits = far.is_finite() && far > 0.0 && far < 32_768.0;
                fits.then(|| plus(view.eye.at, ray, far))
            }
        }
    }

    pub fn anchor(&self, (min, max): Limits, desk: &Desk) -> Option<[f64; 3]> {
        let mid = middle((min, max));
        let area = self.area();
        let seen = |p: [f64; 3], less: f32| {
            let fits = self.per(p).is_some() && self.toward(p) != [0.0; 3];
            fits && self.spot(p).is_some_and(|s| area.shrink(less).has(s))
        };
        if seen(mid, 0.0) {
            return Some(mid);
        }
        match self {
            Sight::Flat(view) => {
                let (a, b, _) = view.kind.axes();
                let room = area.shrink(ARM / 2.0);
                let (p, q) = (
                    view.to_map([room.x, room.y]),
                    view.to_map([room.x + room.w, room.y + room.h]),
                );
                let mut at = mid;
                for i in [a, b] {
                    let low = min[i].max(p[i].min(q[i]));
                    let high = max[i].min(p[i].max(q[i]));
                    if low > high {
                        return None;
                    }
                    at[i] = mid[i].clamp(low, high);
                }
                Some(at)
            }
            Sight::Space(_) => {
                let (picks, off) = desk.grasp?;
                let at = [0, 1, 2].map(|i| mid[i] + off[i]);
                (picks == desk.doc.picks() && seen(at, 0.0)).then_some(at)
            }
        }
    }
}

#[derive(Clone, Debug)]
pub enum Form {
    Square,
    Point,
    Arrow([f32; 2]),
    Look([f32; 2]),
    Elbow([[f32; 2]; 3]),
    Plane([[f32; 2]; 4]),
    Ring(Vec<([f32; 2], f32)>),
    Knob([f32; 2]),
    Heart,
}

#[derive(Clone, Debug)]
pub struct Spot {
    pub grip: Grip,
    pub at: [f32; 2],
    pub form: Form,
    pub shape: Shape,
}

pub fn beside(m: [f32; 2], p: [f32; 2], q: [f32; 2]) -> f32 {
    let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
    let long = dx * dx + dy * dy;
    let t = if long > 0.0 {
        (((m[0] - p[0]) * dx + (m[1] - p[1]) * dy) / long).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (m[0] - p[0] - dx * t).hypot(m[1] - p[1] - dy * t)
}

fn inside(m: [f32; 2], ring: &[[f32; 2]]) -> bool {
    let turns = (0..ring.len()).map(|i| {
        let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
        (q[0] - p[0]) * (m[1] - p[1]) - (q[1] - p[1]) * (m[0] - p[0])
    });
    let (mut left, mut right) = (false, false);
    for turn in turns {
        left |= turn > 0.0;
        right |= turn < 0.0;
    }
    left != right
}

impl Spot {
    fn far(&self, m: [f32; 2]) -> Option<(u8, f32)> {
        let box_ = (m[0] - self.at[0]).abs().max((m[1] - self.at[1]).abs());
        let within = |rank: u8, far: f32, reach: f32| (far <= reach).then_some((rank, far));
        match &self.form {
            Form::Square | Form::Point => within(0, box_, 6.0),
            Form::Knob(_) | Form::Heart => within(0, box_, 11.0),
            Form::Arrow(from) => {
                let tip = (m[0] - self.at[0]).hypot(m[1] - self.at[1]);
                within(1, tip, 13.0).or_else(|| within(2, beside(m, *from, self.at), 9.0))
            }
            Form::Look(_) => within(1, (m[0] - self.at[0]).hypot(m[1] - self.at[1]), 12.0),
            Form::Elbow([p, q, r]) => {
                let inner = |p: &[f32; 2]| {
                    let long = (p[0] - q[0]).hypot(p[1] - q[1]).max(1.0);
                    let part = (24.0 / long).min(0.6);
                    [0, 1].map(|i| q[i] + (p[i] - q[i]) * part)
                };
                let far = beside(m, inner(p), *q).min(beside(m, inner(r), *q));
                within(1, far, 7.0)
            }
            Form::Plane(ring) => inside(m, ring).then_some((1, box_)),
            Form::Ring(points) => {
                let ends = (0..points.len()).map(|i| (points[i], points[(i + 1) % points.len()]));
                let front = ends.filter(|(p, _)| p.1 > 0.4);
                let far = front.map(|(p, q)| beside(m, p.0, q.0));
                far.min_by(f32::total_cmp).and_then(|f| within(2, f, 10.0))
            }
        }
    }

    pub fn is_wall(&self, other: &Grip) -> bool {
        let of = |grip: &Grip| match grip {
            Grip::Wall { place, side, .. } => Some((*place, side.clone())),
            _ => None,
        };
        of(&self.grip).is_some_and(|own| of(other) == Some(own))
    }

    fn axis(&self) -> Option<usize> {
        match &self.grip {
            Grip::Arrow(axis) | Grip::Both(axis) | Grip::Ring(axis) => Some(*axis),
            Grip::Side(ways) | Grip::Reach(ways) => {
                let mut all = (0..3).filter(|i| ways[*i] != 0);
                all.next().filter(|_| all.next().is_none())
            }
            Grip::Wall { out, .. } => (0..3).find(|i| out[*i].abs() > 0.99),
            _ => None,
        }
    }

    fn name(&self) -> String {
        let side = |ways: &[i8; 3]| {
            let all = [["west", "east"], ["bottom", "top"], ["north", "south"]];
            let on = [2, 0, 1].into_iter().filter(|i| ways[*i] != 0);
            let on: Vec<&str> = on.map(|i| all[i][usize::from(ways[i] > 0)]).collect();
            on.join("-")
        };
        match &self.grip {
            Grip::Arrow(axis) => NAMES[*axis].into(),
            Grip::Both(axis) => format!("without-{}", NAMES[*axis]),
            Grip::Ring(_) if matches!(self.form, Form::Look(_)) => "look".into(),
            Grip::Ring(axis) => format!("ring-{}", NAMES[*axis]),
            Grip::Side(ways) => side(ways),
            Grip::Reach(ways) => format!("reach-{}", side(ways)),
            Grip::All => "all".into(),
            Grip::Point(i) => format!("point-{i}"),
            Grip::Stop(i) => format!("stop-{i}"),
            Grip::Wall { side, .. } => side.clone(),
            Grip::Whole => "whole".into(),
        }
    }

    fn keeps_free(&self, ui: &mut Ui) {
        let mut push = |p: [f32; 2], r: f32| {
            ui.tags.push(area(p[0] - r, p[1] - r, r * 2.0, r * 2.0));
        };
        match &self.form {
            Form::Square | Form::Point => push(self.at, 6.0),
            Form::Knob(_) | Form::Heart => push(self.at, 7.0),
            Form::Arrow(from) | Form::Look(from) => {
                for i in 0..8 {
                    let t = i as f32 / 7.0;
                    let p = [0, 1].map(|k| from[k] + (self.at[k] - from[k]) * t);
                    push(p, if i == 7 { 9.0 } else { 6.0 });
                }
            }
            Form::Elbow(ring) => ring.iter().for_each(|p| push(*p, 4.0)),
            Form::Plane(ring) => ring.iter().for_each(|p| push(*p, 4.0)),
            Form::Ring(points) => {
                for p in points.iter().step_by(3) {
                    push(p.0, 5.0);
                }
            }
        }
    }

    pub fn show(&self, ui: &mut Ui, lit: bool, held: bool) {
        let axis = self.axis();
        let tint = match axis {
            Some(axis) if lit => PALE[axis],
            Some(axis) => AXES[axis],
            None if lit => colour::CHOSEN,
            None => rgb(0xff_ff_ff),
        };
        let black = rgb(0);
        match &self.form {
            Form::Square => square(ui, self.at, 4.5, tint_of(lit), black),
            Form::Point => diamond(ui, self.at, lit),
            Form::Arrow(from) => arrow(ui, *from, self.at, tint),
            Form::Look(from) => {
                let tint = if lit { rgb(0xff_ff_ff) } else { colour::CHOSEN };
                arrow(ui, *from, self.at, tint);
            }
            Form::Elbow(ring) => {
                let line = |tint| ring.map(|p| (p, tint));
                ui.paint.stroke(&line(black), false, 5.0);
                ui.paint
                    .stroke(&line(tint), false, if lit { 3.5 } else { 2.5 });
            }
            Form::Plane(ring) => {
                ui.paint.soft(ring, thin(tint, if lit { 230 } else { 130 }));
                let edge = |tint| ring.map(|p| (p, tint));
                ui.paint.stroke(&edge(black), true, 3.0);
                ui.paint.stroke(&edge(tint), true, 1.5);
            }
            Form::Ring(points) => {
                let fade = |p: &([f32; 2], f32), tint: Tint| {
                    let part = 50.0 + 205.0 * p.1;
                    (p.0, thin(tint, part as u8))
                };
                let path: Vec<_> = points.iter().map(|p| fade(p, black)).collect();
                ui.paint
                    .stroke(&path, true, if lit || held { 7.0 } else { 5.0 });
                let path: Vec<_> = points.iter().map(|p| fade(p, tint)).collect();
                ui.paint
                    .stroke(&path, true, if lit || held { 4.0 } else { 2.5 });
            }
            Form::Knob(from) => {
                let line = |tint: Tint| [(*from, tint), (self.at, tint)];
                ui.paint.stroke(&line(black), false, 3.5);
                ui.paint.stroke(&line(tint), false, 1.5);
                square(ui, self.at, 6.5, tint, black);
            }
            Form::Heart => square(ui, self.at, 7.5, tint, black),
        }
    }
}

fn tint_of(lit: bool) -> Tint {
    if lit { colour::CHOSEN } else { rgb(0xff_ff_ff) }
}

fn square(ui: &mut Ui, at: [f32; 2], half: f32, tint: Tint, edge: Tint) {
    let [x, y] = at.map(f32::round);
    let box_ = area(x - half, y - half, half * 2.0, half * 2.0);
    ui.paint.fill(box_.shrink(-1.5), edge);
    ui.paint.fill(box_, tint);
}

fn diamond(ui: &mut Ui, at: [f32; 2], lit: bool) {
    let tip = |r: f32| {
        [
            [at[0], at[1] - r],
            [at[0] + r, at[1]],
            [at[0], at[1] + r],
            [at[0] - r, at[1]],
        ]
    };
    ui.paint.shape(&tip(6.5), rgb(0));
    let tint = if lit { rgb(0xff_ff_ff) } else { colour::CHOSEN };
    ui.paint.shape(&tip(5.0), tint);
}

fn arrow(ui: &mut Ui, from: [f32; 2], to: [f32; 2], tint: Tint) {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let long = dx.hypot(dy);
    if long < 4.0 {
        return;
    }
    let (c, s) = (dx / long, dy / long);
    let head = HEAD.min(long * 0.6);
    let neck = [to[0] - c * head, to[1] - s * head];
    let at = |side: f32, more: f32| [neck[0] - s * side - c * more, neck[1] + c * side - s * more];
    let black = rgb(0);
    ui.paint.stroke(&[(from, black), (neck, black)], false, 6.0);
    let tip = [to[0] + c * 3.0, to[1] + s * 3.0];
    ui.paint.soft(&[tip, at(8.5, 1.5), at(-8.5, 1.5)], black);
    ui.paint.stroke(&[(from, tint), (neck, tint)], false, 3.0);
    ui.paint.soft(&[to, at(6.0, 0.0), at(-6.0, 0.0)], tint);
}

pub fn above(spots: &[Spot]) -> f32 {
    let top = |s: &Spot| match &s.form {
        Form::Ring(points) => points.iter().map(|p| p.0[1]).fold(f32::MAX, f32::min),
        _ => s.at[1],
    };
    spots.iter().map(top).fold(f32::MAX, f32::min)
}

pub fn hot(mouse: [f32; 2], spots: &[Spot]) -> Option<usize> {
    let all = spots.iter().enumerate();
    let near = all.filter_map(|(i, s)| Some((i, s.far(mouse)?)));
    near.min_by(|a, b| a.1.0.cmp(&b.1.0).then(a.1.1.total_cmp(&b.1.1)))
        .map(|n| n.0)
}

pub fn draw(ui: &mut Ui, sight: Sight, spots: &[Spot], hot: Option<usize>, held: Option<&Grip>) {
    let name = match sight.kind() {
        Kind::Space => "3d",
        Kind::Top => "top",
        Kind::Front => "front",
        Kind::Side => "side",
    };
    let rank = |s: &Spot| match s.form {
        Form::Ring(_) => 0,
        Form::Plane(_) | Form::Elbow(_) => 1,
        Form::Arrow(_) | Form::Look(_) => 2,
        Form::Knob(_) => 3,
        _ => 4,
    };
    let mut order: Vec<usize> = (0..spots.len()).collect();
    let on = |i: usize| hot == Some(i) || held == Some(&spots[i].grip);
    order.sort_by_key(|i| (on(*i), rank(&spots[*i])));
    for i in order {
        let spot = &spots[i];
        spot.show(ui, on(i), held == Some(&spot.grip));
        spot.keeps_free(ui);
        if ui.places.is_some() {
            let [x, y] = match &spot.form {
                Form::Ring(points) => {
                    let front = points.iter().max_by(|a, b| a.1.total_cmp(&b.1));
                    front.map_or(spot.at, |p| p.0)
                }
                _ => spot.at,
            };
            let place = area(x - 5.0, y - 5.0, 10.0, 10.0);
            ui.name(&format!("hand.{name}.{}", spot.name()), place);
        }
    }
}

fn reached(sight: Sight, from: [f64; 3], way: [f64; 3], far: f64) -> Option<[f32; 2]> {
    let mut to = plus(from, way, far);
    if let Sight::Space(view) = sight {
        let ahead = view.eye.ahead();
        let deep = |p: [f64; 3]| dot([0, 1, 2].map(|i| p[i] - view.eye.at[i]), ahead);
        let (a, b) = (deep(from), deep(to));
        if b < NEAR {
            to = plus(from, way, far * ((a - NEAR) / (a - b)).clamp(0.0, 1.0));
        }
    }
    let (p, q) = (sight.spot(from)?, sight.spot(to)?);
    let room = sight.area().shrink(14.0);
    let mut part = 1.0f32;
    for (i, (low, high)) in [(room.x, room.x + room.w), (room.y, room.y + room.h)]
        .into_iter()
        .enumerate()
    {
        let by = q[i] - p[i];
        let end = if by > 0.0 { high } else { low };
        if by != 0.0 && (p[i] + by * part - end) * by.signum() > 0.0 {
            part = ((end - p[i]) / by).clamp(0.0, part);
        }
    }
    let to = [0, 1].map(|i| p[i] + (q[i] - p[i]) * part);
    ((to[0] - p[0]).hypot(to[1] - p[1]) >= LEAST).then_some(to)
}

pub fn flat_moves(view: &Flat, at: [f64; 3], box_: Area, can: [bool; 3]) -> Vec<Spot> {
    let (a, b, down) = view.kind.axes();
    let home = view.to_view(at);
    let ends = [
        [home[0] - box_.x, box_.x + box_.w - home[0]],
        [home[1] - box_.y, box_.y + box_.h - home[1]],
    ];
    let room = view.area.shrink(8.0);
    let arm = |k: usize| {
        let own = if k == 0 || down > 0.0 { 1.0 } else { -1.0f32 };
        let tried = [own, -own].map(|sign| {
            let edge = ends[k][usize::from(sign > 0.0)];
            let from = if edge < ARM + 20.0 { edge + 14.0 } else { 0.0 };
            let to = if from > 0.0 { from + 54.0 } else { ARM };
            let spot = |far: f32| {
                let mut p = home;
                p[k] += far * sign;
                p
            };
            (sign, from, spot(from), spot(to))
        });
        let [first, second] = tried;
        if !room.has(first.3) && room.has(second.3) {
            second
        } else {
            first
        }
    };
    let arms = [arm(0), arm(1)];
    let mut out = vec![];
    for (k, axis) in [a, b].into_iter().enumerate() {
        if can[axis] {
            let (_, _, from, to) = arms[k];
            out.push(Spot {
                grip: Grip::Arrow(axis),
                at: to,
                form: Form::Arrow(from),
                shape: Shape::Hand,
            });
        }
    }
    if can[a] && can[b] {
        let far = [0, 1].map(|k| {
            let (sign, from, ..) = arms[k];
            home[k] + sign * (from + if from > 0.0 { ELBOW / 2.0 } else { ELBOW })
        });
        out.push(Spot {
            grip: Grip::Both(3 - a - b),
            at: far,
            form: Form::Elbow([[far[0], home[1]], far, [home[0], far[1]]]),
            shape: Shape::Move,
        });
    }
    out
}

pub fn space_moves(sight: Sight, at: [f64; 3], can: [bool; 3]) -> Vec<Spot> {
    let mut out = vec![];
    let (Some(per), Some(home)) = (sight.per(at), sight.spot(at)) else {
        return out;
    };
    let long = per * f64::from(ARM);
    for axis in (0..3).filter(|i| can[*i]) {
        if let Some(to) = sight.spot(plus(at, unit(axis), long))
            && (home[0] - to[0]).hypot(home[1] - to[1]) >= LEAST
        {
            out.push(Spot {
                grip: Grip::Arrow(axis),
                at: to,
                form: Form::Arrow(home),
                shape: Shape::Hand,
            });
        }
    }
    let toward = sight.toward(at);
    for axis in 0..3 {
        let (i, j) = ((axis + 1) % 3, (axis + 2) % 3);
        if !can[i] || !can[j] || toward[axis].abs() < 0.2 {
            continue;
        }
        let corner = |x: f64, y: f64| {
            let p = plus(at, unit(i), long * x * toward[i].signum());
            sight.spot(plus(p, unit(j), long * y * toward[j].signum()))
        };
        let ring = [(0.24, 0.24), (0.48, 0.24), (0.48, 0.48), (0.24, 0.48)];
        if let [Some(p), Some(q), Some(r), Some(s)] = ring.map(|(x, y)| corner(x, y)) {
            out.push(Spot {
                grip: Grip::Both(axis),
                at: [0, 1].map(|k| f32::midpoint(p[k], r[k])),
                form: Form::Plane([p, q, r, s]),
                shape: Shape::Move,
            });
        }
    }
    out
}

const COUNT: usize = 72;

pub fn rings(sight: Sight, at: [f64; 3], can: [bool; 3]) -> Vec<Spot> {
    let (Some(per), Some(home)) = (sight.per(at), sight.spot(at)) else {
        return vec![];
    };
    let far = per * f64::from(RING);
    let toward = sight.toward(at);
    let turned = |axis: usize| {
        let points = (0..COUNT).map(|i| {
            let p = round(at, axis, i as f64 * 360.0 / COUNT as f64, far);
            let way = [0, 1, 2].map(|k| (p[k] - at[k]) / far);
            let front = if toward[axis].abs() > 0.9 {
                1.0
            } else {
                (dot(way, toward) * 6.0 + 0.6).clamp(0.0, 1.0)
            };
            let mut spot = sight.spot(p)?;
            if sight.deep().is_some_and(|d| d != axis) {
                let tilt = dot(way, toward) as f32 * RING * 0.22;
                if (spot[0] - home[0]).abs() < 1.0 && axis != 1 {
                    spot[0] += tilt;
                } else {
                    spot[1] += tilt;
                }
            }
            Some((spot, front as f32))
        });
        points.collect::<Option<Vec<_>>>()
    };
    let all = (0..3).filter(|i| can[*i]);
    let made = all.filter_map(|axis| {
        Some(Spot {
            grip: Grip::Ring(axis),
            at: home,
            form: Form::Ring(turned(axis)?),
            shape: Shape::Hand,
        })
    });
    made.collect()
}

pub fn sides(view: &Flat, frame: &Frame, can: [[bool; 2]; 3], out: f32, all: bool) -> Vec<Spot> {
    let (a, b, _) = view.kind.axes();
    let deep = 3 - a - b;
    let seen: Vec<usize> = (0..3)
        .filter(|i| frame.axis(*i)[deep].abs() < 0.2)
        .collect();
    let mut found = vec![];
    if let [i, j] = seen[..] {
        let ends = [(-1, -1), (1, -1), (1, 1), (-1, 1)];
        found.extend(ends.map(|(x, y)| {
            let mut ways = [0i8; 3];
            (ways[i], ways[j]) = (x, y);
            ways
        }));
    }
    let long = seen.iter().map(|i| frame.half[*i] * 2.0 * view.place.zoom);
    let tiny = long.clone().any(|v| v < 26.0) && long.clone().all(|v| v < 60.0);
    for i in seen.iter().copied().filter(|_| all && !tiny) {
        for way in [-1, 1] {
            let mut ways = [0i8; 3];
            ways[i] = way;
            found.push(ways);
        }
    }
    found.retain(|ways| (0..3).all(|i| ways[i] == 0 || can[i][usize::from(ways[i] > 0)]));
    let more = f64::from(out) / view.place.zoom;
    let spots = found.into_iter().map(|ways| {
        let p = (0..3).fold(frame.mid, |p, i| {
            plus(
                p,
                frame.axis(i),
                (frame.half[i] + more) * f64::from(ways[i]),
            )
        });
        Spot {
            grip: Grip::Side(ways),
            at: view.to_view(p),
            form: Form::Square,
            shape: Shape::Hand,
        }
    });
    spots.collect()
}

pub fn own_sizes(ui: &mut Ui, view: &Flat, frame: &Frame) {
    let (a, b, _) = view.kind.axes();
    let deep = 3 - a - b;
    let wide = [0, 2].map(|k| (frame.axis(k)[a] * frame.half[k]).abs());
    for i in (0..3).filter(|i| frame.axis(*i)[deep].abs() < 0.2) {
        let by = match (deep, i) {
            (1, _) => frame.axis(2 - i).map(|v| v * frame.half[2 - i]),
            (_, 1) => unit(a).map(|v| v * (wide[0] + wide[1])),
            _ => unit(1).map(|v| v * frame.half[1]),
        };
        let home = view.to_view(frame.mid);
        let [p, q] = [1.0, -1.0].map(|way| view.to_view(plus(frame.mid, by, way)));
        let edge = if p[0] - p[1] >= q[0] - q[1] { p } else { q };
        let way = [edge[0] - home[0], edge[1] - home[1]];
        let long = way[0].hypot(way[1]).max(1.0);
        let at = [0, 1].map(|k| edge[k] + way[k] / long * 30.0);
        ui.tag(at, &grips::number(frame.half[i] * 2.0), colour::CHOSEN);
    }
}

pub fn scales(
    sight: Sight,
    at: [f64; 3],
    frame: &Frame,
    can: [[bool; 2]; 3],
    reach: bool,
) -> Vec<Spot> {
    let mut out = vec![];
    let (Some(per), Some(home)) = (sight.per(at), sight.spot(at)) else {
        return out;
    };
    let grip = |ways: [i8; 3]| {
        if reach {
            Grip::Reach(ways)
        } else {
            Grip::Side(ways)
        }
    };
    let from = [0, 1, 2].map(|i| at[i] - frame.mid[i]);
    for i in 0..3 {
        let axis = frame.axis(i);
        let off = dot(from, axis);
        for (k, way) in [(0, -1i8), (1, 1)] {
            if !can[i][k] || sight.deep().is_some_and(|d| axis[d].abs() > 0.8) {
                continue;
            }
            let sign = f64::from(way);
            let wall = frame.half[i] - off * sign;
            let arm = if sight.deep().is_some() { 34.0 } else { ARM };
            let outside = if sight.deep().is_some() { 9.0 } else { 0.0 };
            let far = (wall + per * outside).max(per * f64::from(arm));
            let Some(to) = reached(sight, at, axis.map(|v| v * sign), far) else {
                continue;
            };
            let mut ways = [0; 3];
            ways[i] = way;
            out.push(Spot {
                grip: grip(ways),
                at: to,
                form: Form::Knob(home),
                shape: Shape::Hand,
            });
        }
    }
    if let Sight::Flat(view) = sight
        && !reach
    {
        out.extend(sides(view, frame, can, 9.0, false));
    }
    if (0..3).any(|i| can[i] != [false; 2]) {
        out.push(Spot {
            grip: Grip::All,
            at: home,
            form: Form::Heart,
            shape: Shape::Hand,
        });
    }
    out
}

pub struct Sweep {
    pub at: [f64; 3],
    pub axis: usize,
    pub from: f64,
    pub by: f64,
    pub next: Option<f64>,
}

impl Sweep {
    pub fn show(&self, ui: &mut Ui, sight: Sight, words: &str, above: impl Fn(f32) -> [f32; 2]) {
        let Some(per) = sight.per(self.at) else {
            return;
        };
        let far = per * f64::from(RING);
        let spot = |angle: f64, part: f64| sight.spot(round(self.at, self.axis, angle, far * part));
        let flat = sight.deep().is_none_or(|d| d == self.axis);
        let tint = colour::CHOSEN;
        if flat && let Some(home) = sight.spot(self.at) {
            let steps = ((self.by.abs() / 6.0).ceil() as usize).max(1);
            let at = |i: usize| self.from + self.by * i as f64 / steps as f64;
            for i in 0..steps {
                if let (Some(p), Some(q)) = (spot(at(i), 1.0), spot(at(i + 1), 1.0)) {
                    ui.paint.shape(&[home, p, q], thin(tint, 70));
                }
            }
            let next = self.next.map(|next| (self.from + next, 90));
            let ends = [(self.from, 140), (self.from + self.by, 255)];
            for (angle, part) in ends.into_iter().chain(next) {
                if let Some(to) = spot(angle, 1.0) {
                    let tint = thin(tint, part);
                    ui.paint.stroke(&[(home, tint), (to, tint)], false, 1.5);
                }
            }
        }
        let faces = sight.toward(self.at)[self.axis].abs() > 0.6;
        let beside = spot(self.from + self.by, 1.36).filter(|_| faces);
        let at = beside.or_else(|| sight.spot(self.at).map(|p| above(p[0])));
        if let Some(at) = at {
            ui.tag(at, words, tint);
        }
    }
}

pub fn look(sight: Sight, at: [f64; 3], angle: f64) -> Option<Spot> {
    let far = sight.per(at)? * f64::from(RING);
    let from = sight.spot(at)?;
    let to = sight.spot(round(at, 1, angle, far * 0.8))?;
    let long = (from[0] - to[0]).hypot(from[1] - to[1]);
    (long >= LEAST).then_some(Spot {
        grip: Grip::Ring(1),
        at: to,
        form: Form::Look(from),
        shape: Shape::Hand,
    })
}

pub fn globe(ui: &mut Ui, view: &Space, at: [f64; 3], far: f64) {
    let tint = thin(colour::LIGHT, 150);
    for axis in 0..3 {
        let spot = |i: usize| round(at, axis, i as f64 * 5.0, far);
        for i in 0..COUNT {
            super::space_line(ui, view, spot(i), spot(i + 1), tint);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_ray_beside_a_line_tells_how_far_along_it_is() {
        let far = along(
            [0.0; 3],
            [1.0, 0.0, 0.0],
            [300.0, 200.0, 500.0],
            [0.0, -0.4, -1.0],
        );
        assert!((far.unwrap() - 300.0).abs() < 1e-6);
        assert_eq!(
            along([0.0; 3], [1.0, 0.0, 0.0], [0.0; 3], [2.0, 0.0, 0.0]),
            None
        );
    }

    #[test]
    fn a_ring_turns_the_way_a_thing_turns() {
        let home = [10.0, 20.0, 30.0];
        for axis in 0..3 {
            let from = round(home, axis, 15.0, 80.0);
            let way = [0, 1, 2].map(|i| from[i] - home[i]);
            let to = crate::plan::size::spun_about(way, axis, 40.0);
            let to = [0, 1, 2].map(|i| home[i] + to[i]);
            assert!((angle(home, axis, to) - 55.0).abs() < 1e-6, "{axis}");
        }
        let north = round([0.0; 3], 1, 0.0, 1.0);
        assert!((north[2] + 1.0).abs() < 1e-9);
    }

    #[test]
    fn the_nearest_handle_wins_and_small_ones_win_over_long_ones() {
        let spot = |grip, at, form| Spot {
            grip,
            at,
            form,
            shape: Shape::Hand,
        };
        let all = [
            spot(Grip::Arrow(0), [80.0, 0.0], Form::Arrow([0.0, 0.0])),
            spot(Grip::Arrow(1), [0.0, -80.0], Form::Arrow([0.0, 0.0])),
            spot(Grip::All, [0.0, 0.0], Form::Heart),
            spot(
                Grip::Both(2),
                [30.0, -30.0],
                Form::Plane([[20.0, -20.0], [40.0, -20.0], [40.0, -40.0], [20.0, -40.0]]),
            ),
        ];
        assert_eq!(hot([60.0, 5.0], &all), Some(0));
        assert_eq!(hot([3.0, -70.0], &all), Some(1));
        assert_eq!(hot([5.0, -5.0], &all), Some(2));
        assert_eq!(hot([35.0, -30.0], &all), Some(3));
        assert_eq!(hot([60.0, 30.0], &all), None);
    }
}
