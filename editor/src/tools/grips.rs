use super::draft;
use super::{Space, select};
use crate::desk::{Desk, Kind, Tool};
use crate::keys;
use crate::live::Body;
use crate::look::{Tint, rgb, thin, view as colour};
use crate::paint::{Area, area};
use crate::plan::size::{self, Limits};
use crate::plan::turn::{self, How};
use crate::plan::{Place, near, rows};
use crate::ui::{Touch, Ui};
use crate::view::{Flat, names::is_free, pick};
use crate::window::{Button, Shape};
use serde_json::{Value, json};
use std::collections::HashSet;

const REACH: f32 = 6.0;
const OUT: f32 = 7.0;
const LONG: f32 = 74.0;
const AXES: [Tint; 3] = [rgb(0xe8_36_22), rgb(0x2f_c4_4c), rgb(0x3a_8c_ff)];
const PALE: [Tint; 3] = [rgb(0xff_a8_9c), rgb(0xa6_ff_b4), rgb(0xa8_cf_ff)];

#[derive(Clone, Debug, PartialEq)]
pub enum Grip {
    Side([i8; 3]),
    Point(usize),
    Stop(usize),
    Reach,
    Turn,
    Whole,
    Arrow(usize),
    Wall {
        place: Place,
        side: String,
        out: [f64; 3],
        at: [f64; 3],
    },
}

struct Pull {
    grip: Grip,
    kind: Kind,
    from: [f64; 3],
    old: Limits,
    start: Option<(&'static str, Value)>,
    places: Vec<Place>,
    words: String,
    says: String,
    seen: Option<([f64; 3], [f64; 3], bool, u32)>,
    rail: Option<Rail>,
}

#[derive(Clone, Copy)]
struct Rail {
    from: f32,
    per: f64,
}

#[derive(Default)]
pub struct Grips {
    pull: Option<Pull>,
}

pub struct Target {
    pub places: Vec<Place>,
    pub limits: Limits,
    pub sized: bool,
}

pub fn number(v: f64) -> String {
    let v = (v * 10.0).round() / 10.0;
    if v == 0.0 { "0".into() } else { format!("{v}") }
}

pub fn signed(v: f64) -> String {
    let sign = if v > 0.0 { "+" } else { "" };
    format!("{sign}{}", number(v))
}

pub fn works(tool: Tool) -> bool {
    !matches!(
        tool,
        Tool::Thing | Tool::Connect | Tool::Texture | Tool::Cut
    )
}

fn body_limits(desk: &Desk, body: &Body, lag: [f64; 3]) -> Limits {
    let moved = |p: [f64; 3]| [0, 1, 2].map(|i| p[i] + lag[i]);
    if desk.doc.is_chosen(&body.place) {
        (moved(body.min), moved(body.max))
    } else {
        (body.min, body.max)
    }
}

fn is_sized(place: &Place) -> bool {
    rows::is_way(place) || place.list == "props"
}

pub fn limits_of(desk: &Desk, place: &Place) -> Option<(Limits, bool)> {
    if let Some(limits) = size::limits(place.list, desk.doc.row(place)?) {
        return Some((limits, true));
    }
    let new = desk.live.sketch.iter().find(|b| b.place == *place);
    let own = match new {
        Some(body) => (body.min, body.max),
        None => body_limits(desk, desk.live.shape.body(place)?, desk.live.lag(&desk.doc)),
    };
    Some((own, is_sized(place)))
}

type Key = (u64, u64, u64, u64, u64);

#[derive(Default)]
pub struct Around {
    key: Key,
    found: Option<(Limits, bool)>,
}

fn around(desk: &Desk) -> Option<(Limits, bool)> {
    let live = &desk.live;
    let key = (
        desk.doc.version(),
        desk.doc.picks(),
        live.shape.version,
        live.sketched(),
        desk.models.version,
    );
    if desk.draft.around.borrow().key == key {
        return desk.draft.around.borrow().found;
    }
    let (mut whole, mut sized): (Option<Limits>, bool) = (None, false);
    let mut put = |(min, max): Limits| {
        let ends = whole.map_or(vec![], |(p, q)| vec![p, q]);
        whole = size::around(ends.into_iter().chain([min, max]));
    };
    let mut rest: HashSet<Place> = HashSet::new();
    for place in desk.doc.chosen() {
        match desk.doc.row(place).map(|r| size::limits(place.list, r)) {
            Some(Some(limits)) => {
                sized = true;
                put(limits);
            }
            Some(None) => {
                sized |= is_sized(place);
                rest.insert(*place);
            }
            None => {}
        }
    }
    for body in live.sketch.iter().filter(|b| rest.remove(&b.place)) {
        put((body.min, body.max));
    }
    if !rest.is_empty() {
        let lag = live.lag(&desk.doc);
        let moved = |p: [f64; 3]| [0, 1, 2].map(|i| p[i] + lag[i]);
        for body in &live.shape.bodies {
            if rest.contains(&body.place) {
                put((moved(body.min), moved(body.max)));
            }
        }
    }
    let found = whole.map(|w| (w, sized));
    *desk.draft.around.borrow_mut() = Around { key, found };
    found
}

pub fn target(desk: &Desk) -> Option<Target> {
    if draft::is_on(desk) {
        let limits = draft::limits(desk)?;
        return Some(Target {
            places: vec![],
            limits,
            sized: true,
        });
    }
    let (limits, sized) = around(desk)?;
    Some(Target {
        places: desk.doc.chosen().to_vec(),
        limits,
        sized,
    })
}

fn one<'a>(desk: &'a Desk, target: &Target) -> Option<(&'static str, &'a Value)> {
    match target.places.as_slice() {
        [] => Some((draft::list(desk)?, draft::row(desk)?)),
        [place] => Some((place.list, desk.doc.row(place)?)),
        _ => None,
    }
}

fn own_kind(desk: &Desk) -> Option<Limits> {
    let [one] = desk.doc.chosen() else {
        return None;
    };
    let own = match desk.tool {
        Tool::Light => one.list == "lights",
        Tool::Door => rows::is_way(one),
        Tool::Lift => one.list == "movers",
        _ => false,
    };
    own.then(|| limits_of(desk, one).map(|l| l.0))?
}

fn free(desk: &Desk, target: &Target) -> [[bool; 2]; 3] {
    if let [place] = target.places.as_slice()
        && rows::is_way(place)
    {
        let across = rows::opening(desk.doc.plan(), place).map(|o| o.0);
        let mut out = [[false; 2]; 3];
        if let Some(axis) = across {
            out[axis] = [true; 2];
            out[1] = [place.list == "windows", true];
        }
        return out;
    }
    [[true; 2]; 3]
}

fn slants(kind: &str, row: &Value) -> bool {
    matches!(kind, "stairs" | "ramps" | "walls") && size::limits(kind, row).is_none()
}

pub fn spots(kind: &str, row: &Value) -> Vec<[f64; 3]> {
    if let Some(corners) = size::corners(row) {
        let y = size::value(row, "bottom", 0.0);
        return corners.iter().map(|c| [c[0], y, c[1]]).collect();
    }
    if let Some(points) = size::points(row) {
        return points;
    }
    if slants(kind, row) {
        let ends = ["from", "to"].iter().filter_map(|k| size::point(row, k));
        return ends.collect();
    }
    vec![]
}

fn set_spot(row: &mut Value, i: usize, by: [f64; 3], snap: impl Fn(f64) -> f64) {
    let to = |p: [f64; 3]| {
        [0, 1, 2].map(|k| {
            if by[k] == 0.0 {
                p[k]
            } else {
                snap(p[k] + by[k])
            }
        })
    };
    if let Some(corners) = size::corners(row) {
        if let Some(c) = corners.get(i) {
            let p = to([c[0], 0.0, c[1]]);
            row["corners"][i] = size::list(&[p[0], p[2]]);
        }
    } else if let Some(points) = size::points(row) {
        if let Some(p) = points.get(i) {
            row["points"][i] = size::list(&to(*p));
        }
    } else {
        let key = if i == 0 { "from" } else { "to" };
        if let Some(p) = size::point(row, key) {
            row[key] = size::list(&to(p));
        }
    }
}

pub fn stops(row: &Value) -> Vec<[f64; 3]> {
    let path = row.get("path").and_then(Value::as_array);
    let path = path.into_iter().flatten();
    path.map(|s| size::point(s, "by").unwrap_or_default())
        .collect()
}

fn dashes(ui: &mut Ui, box_: Area, tint: Tint) {
    let hair = ui.paint.hair();
    let mut x = 0.0;
    while x < box_.w {
        let long = 4.0f32.min(box_.w - x);
        ui.paint.across(box_.x + x, box_.y, long, tint);
        ui.paint
            .across(box_.x + x, box_.y + box_.h - hair, long, tint);
        x += 8.0;
    }
    let mut y = 0.0;
    while y < box_.h {
        let long = 4.0f32.min(box_.h - y);
        ui.paint.down(box_.x, box_.y + y, long, tint);
        ui.paint
            .down(box_.x + box_.w - hair, box_.y + y, long, tint);
        y += 8.0;
    }
}

pub fn ghost(ui: &mut Ui, view: &Flat, limits: Limits, tint: Tint) {
    let box_ = view.box_of(limits.0, limits.1).cross(&view.area);
    if box_.w > 0.0 || box_.h > 0.0 {
        dashes(ui, box_, tint);
    }
}

fn shown_in(view: &Flat, limits: Limits) -> Area {
    view.box_of(limits.0, limits.1)
}

type Spot = (Grip, [f32; 2], Shape);

fn slope(x: i8, y: i8) -> Shape {
    match (x, y) {
        (0, _) => Shape::Down,
        (_, 0) => Shape::Across,
        (x, y) if x == y => Shape::Slant,
        _ => Shape::Rise,
    }
}

impl Grips {
    pub fn is_on(&self) -> bool {
        self.pull.is_some()
    }

    fn flat_spots(view: &Flat, desk: &Desk) -> Vec<Spot> {
        let mut out: Vec<Spot> = vec![];
        let Some(target) = target(desk) else {
            return out;
        };
        let (a, b, down) = view.kind.axes();
        let single = one(desk, &target);
        if let Some((kind, row)) = single {
            if kind == "lights" {
                let mut at = size::middle(target.limits);
                at[a] += size::value(row, "radius", 1200.0);
                out.push((Grip::Reach, view.to_view(at), Shape::Across));
            }
            if kind == "movers" {
                let mid = size::middle(target.limits);
                for (i, by) in stops(row).into_iter().enumerate() {
                    let at = view.to_view([0, 1, 2].map(|k| mid[k] + by[k]));
                    let home = view.to_view(mid);
                    if (at[0] - home[0]).hypot(at[1] - home[1]) > 14.0 {
                        out.push((Grip::Stop(i), at, Shape::Move));
                    }
                }
            }
            let own = spots(kind, row);
            if view.kind == Kind::Top || size::corners(row).is_none() {
                let shown: Vec<[f32; 2]> = own.iter().map(|p| view.to_view(*p)).collect();
                let near = (1..shown.len()).any(|i| {
                    let (p, q) = (shown[i - 1], shown[i]);
                    (p[0] - q[0]).hypot(p[1] - q[1]) < 12.0
                });
                if !near || shown.len() <= 2 {
                    let spot = |(i, p)| (Grip::Point(i), p, Shape::Hand);
                    out.extend(shown.into_iter().enumerate().map(spot));
                }
            }
        }
        let turns = desk.tool == Tool::Select && desk.strip.turning;
        let looks = single.is_some_and(|(kind, row)| {
            matches!(kind, "actors" | "start" | "exit" | "props") && row.get("at").is_some()
        });
        let box_ = shown_in(view, target.limits);
        let small = box_.w < 26.0 || box_.h < 26.0;
        let at = |x: i8, y: i8| {
            let of = |from: f32, long: f32, way: i8| {
                from + long * f32::from(way + 1) / 2.0 + f32::from(way) * OUT
            };
            [of(box_.x, box_.w, x), of(box_.y, box_.h, y)]
        };
        let corners = [(-1, -1), (1, -1), (1, 1), (-1, 1)];
        if turns || !target.sized {
            if view.kind == Kind::Top && (turns || looks) {
                out.extend(corners.map(|(x, y)| (Grip::Turn, at(x, y), Shape::Hand)));
            }
            return out;
        }
        let free = free(desk, &target);
        let mid = [(0, -1), (1, 0), (0, 1), (-1, 0)];
        for (x, y) in corners.into_iter().chain(mid) {
            let deep = y * down as i8;
            let can = |axis: usize, way: i8| way == 0 || free[axis][usize::from(way > 0)];
            let edge = x == 0 || y == 0;
            if !can(a, x) || !can(b, deep) || edge && small && box_.w.max(box_.h) < 60.0 {
                continue;
            }
            let mut ways = [0; 3];
            (ways[a], ways[b]) = (x, deep);
            out.push((Grip::Side(ways), at(x, y), slope(x, y)));
        }
        out
    }

    fn hot(ui: &Ui, spots: &[Spot]) -> Option<usize> {
        let far = |p: [f32; 2]| (p[0] - ui.mouse[0]).abs().max((p[1] - ui.mouse[1]).abs());
        let near = spots.iter().enumerate().filter(|s| far(s.1.1) <= REACH);
        near.min_by(|a, b| far(a.1.1).total_cmp(&far(b.1.1)))
            .map(|s| s.0)
    }

    fn begin(&mut self, grip: Grip, kind: Kind, from: [f64; 3], desk: &Desk) {
        let place = match &grip {
            Grip::Wall { place, .. } => Some(*place),
            _ => None,
        };
        let known = place.map(|p| {
            let row = desk.doc.row(&p);
            let limits = row.and_then(|r| size::limits(p.list, r));
            Target {
                places: vec![p],
                limits: limits.unwrap_or_default(),
                sized: true,
            }
        });
        let Some(target) = known.or_else(|| target(desk)) else {
            return;
        };
        let start = draft::list(desk).zip(draft::row(desk).cloned());
        self.pull = Some(Pull {
            grip,
            kind,
            from,
            old: target.limits,
            start,
            places: target.places,
            words: String::new(),
            says: String::new(),
            seen: None,
            rail: None,
        });
    }

    pub fn tick(&mut self, ui: &mut Ui, desk: &mut Desk) {
        if self.pull.is_some() && ui.key(keys::ESC).is_some() {
            self.drop(desk);
        }
    }

    pub fn drop(&mut self, desk: &mut Desk) {
        if let Some(pull) = self.pull.take() {
            match (pull.start, &mut desk.column.fresh) {
                (Some((_, row)), Some(fresh)) => fresh.1 = row,
                _ => desk.doc.drop_sketch(),
            }
            desk.say("");
        }
    }

    fn end(&mut self, desk: &mut Desk) -> bool {
        let Some(pull) = self.pull.take() else {
            return false;
        };
        if pull.start.is_none() && pull.seen.is_some() {
            desk.doc.keep(&pull.words);
        }
        pull.seen.is_some()
    }

    pub fn flat(&mut self, ui: &mut Ui, view: &Flat, touch: &Touch, desk: &mut Desk) -> bool {
        if self.pull.is_none() {
            if !(touch.over || touch.press.is_some())
                || touch.held.is_some() && touch.press.is_none()
            {
                return false;
            }
            let spots = Grips::flat_spots(view, desk);
            if let Some(i) = Grips::hot(ui, &spots) {
                let (grip, _, shape) = spots[i].clone();
                ui.cursor = shape;
                if touch.press == Some(Button::Left) {
                    self.begin(grip, view.kind, view.to_map(ui.mouse), desk);
                    return true;
                }
                return false;
            }
            let inside = |limits: Limits| {
                let box_ = view.box_of(limits.0, limits.1);
                box_.shrink(-4.0).has(ui.mouse)
            };
            let own = draft::limits(desk).or_else(|| own_kind(desk));
            if own.is_some_and(inside) {
                ui.cursor = Shape::Move;
                if touch.press == Some(Button::Left) {
                    self.begin(Grip::Whole, view.kind, view.to_map(ui.mouse), desk);
                    return true;
                }
            }
            return false;
        }
        if self.pull.as_ref().is_some_and(|p| p.kind != view.kind) {
            return false;
        }
        if touch.held == Some(Button::Left) {
            let to = view.to_map(ui.mouse);
            if let Some(pull) = &mut self.pull {
                let by = [0, 1, 2].map(|i| to[i] - pull.from[i]);
                pull.go(by, to, desk);
                desk.say(&pull.says);
                ui.cursor = Shape::Move;
            }
        }
        if touch.drop == Some(Button::Left) {
            ui.again();
            return self.end(desk);
        }
        true
    }

    pub fn flat_over(&mut self, ui: &mut Ui, view: &Flat, desk: &mut Desk) {
        ui.paint.clip(view.area);
        walls(ui, view, desk);
        ui.paint.unclip();
        let Some(target) = target(desk) else {
            return;
        };
        ui.paint.clip(view.area);
        let drafted = draft::is_on(desk);
        let tint = colour::CHOSEN;
        let (a, b, _) = view.kind.axes();
        let box_ = shown_in(view, target.limits);
        if drafted && draft::row(desk).is_some_and(|r| spots("", r).is_empty()) {
            ui.paint.fill(box_.cross(&view.area), thin(tint, 34));
        }
        if let Some((kind, row)) = one(desk, &target) {
            self.stops(ui, view, target.limits, row);
            if kind == "lights" {
                let mid = size::middle(target.limits);
                let reach = size::value(row, "radius", 1200.0);
                ring(ui, view, mid, reach, thin(colour::LIGHT, 170));
            }
        }
        if let Some(pull) = &self.pull {
            let own = match &pull.grip {
                Grip::Wall { place, .. } => limits_of(desk, place).map(|l| l.0),
                _ => Some(target.limits),
            };
            pull.show(ui, view, own.unwrap_or(target.limits), desk);
        }
        if desk.shown.sizes && target.sized {
            sizes(
                ui,
                box_,
                view.area,
                [a, b].map(|i| target.limits.1[i] - target.limits.0[i]),
            );
        }
        if self.pull.is_none() {
            let spots = Grips::flat_spots(view, desk);
            let hot = if ui.over(view.area) {
                Grips::hot(ui, &spots)
            } else {
                None
            };
            for (i, (grip, at, _)) in spots.iter().enumerate() {
                match grip {
                    Grip::Turn if desk.strip.turning => {
                        let [x, y] = *at;
                        let spot = area(x - 6.0, y - 6.0, 12.0, 12.0);
                        ui.tags.push(spot);
                        let ink = if hot == Some(i) { rgb(0xffffff) } else { tint };
                        for (r, colour) in [(6.0, rgb(0)), (5.0, ink), (2.5, rgb(0))] {
                            let points = std::array::from_fn::<_, 16, _>(|i| {
                                let (s, c) = (i as f32 * std::f32::consts::TAU / 16.0).sin_cos();
                                [x + c * r, y + s * r]
                            });
                            ui.paint.shape(&points, colour);
                        }
                    }
                    Grip::Point(_) => dot(ui, *at, hot == Some(i)),
                    _ => ui.grip(*at, hot == Some(i)),
                }
            }
        }
        if (drafted || self.pull.is_some()) && matches!(one(desk, &target), Some(("rooms", _))) {
            rulers(ui, view, target.limits, &target.places, desk);
        }
        ui.paint.unclip();
    }

    fn stops(&self, ui: &mut Ui, view: &Flat, limits: Limits, row: &Value) {
        let mut last = size::middle(limits);
        let home = last;
        for by in stops(row) {
            let moved = |p: [f64; 3]| [0, 1, 2].map(|i| p[i] + by[i]);
            ghost(ui, view, (moved(limits.0), moved(limits.1)), colour::DOOR);
            let next = moved(home);
            let ends = [view.to_view(last), view.to_view(next)];
            ui.paint
                .line(ends[0], ends[1], 1.0, thin(colour::DOOR, 200));
            last = next;
        }
    }

    fn rails(&mut self, ui: &Ui, view: &Space) {
        let Some(pull) = &mut self.pull else {
            return;
        };
        let Some((at, way)) = pull.line() else {
            return;
        };
        let ahead = view.eye.ahead();
        let toward: f64 = (0..3).map(|i| way[i] * ahead[i]).sum();
        if toward.abs() > 0.85 {
            let deep: f64 = (0..3).map(|i| (at[i] - view.eye.at[i]) * ahead[i]).sum();
            let half = f64::from(view.area.h) / 2.0 / crate::parts::space::HALF_VIEW;
            pull.rail = Some(Rail {
                from: ui.mouse[1],
                per: deep.max(64.0) / half * toward.signum(),
            });
        } else {
            let start = along(at, way, view.eye.at, view.ray(ui.mouse));
            pull.from = [start.unwrap_or(0.0); 3];
        }
    }

    fn arrows(view: &Space, desk: &Desk) -> Option<([f64; 3], f64)> {
        let shown = !(desk.tool == Tool::Select && desk.strip.turning)
            && desk.arrows
            && works(desk.tool)
            && desk.doc.chosen_sides().is_empty();
        let target = target(desk).filter(|_| shown)?;
        let mid = size::middle(target.limits);
        let ahead = view.eye.ahead();
        let deep: f64 = (0..3).map(|i| (mid[i] - view.eye.at[i]) * ahead[i]).sum();
        let half = f64::from(view.area.h) / 2.0 / crate::parts::space::HALF_VIEW;
        (deep > 16.0).then(|| (mid, deep / half * f64::from(LONG)))
    }

    fn space_spots(view: &Space, desk: &Desk) -> Vec<(Grip, [f32; 2], [f32; 2])> {
        let mut out = vec![];
        for (place, side) in desk.doc.chosen_sides() {
            if let Some((grip, at)) = wall_grip(desk, place, side)
                && let Some(spot) = view.to_view(at)
            {
                out.push((grip, spot, spot));
            }
        }
        if let Some((mid, long)) = Grips::arrows(view, desk) {
            for axis in 0..3 {
                let mut tip = mid;
                tip[axis] += long;
                if let (Some(from), Some(to)) = (view.to_view(mid), view.to_view(tip)) {
                    out.push((Grip::Arrow(axis), from, to));
                }
            }
        }
        out
    }

    fn space_hot(mouse: [f32; 2], spots: &[(Grip, [f32; 2], [f32; 2])]) -> Option<usize> {
        let far = |i: usize| {
            let (_, p, q) = &spots[i];
            let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
            let long = dx * dx + dy * dy;
            let t = if long > 0.0 {
                (((mouse[0] - p[0]) * dx + (mouse[1] - p[1]) * dy) / long).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (mouse[0] - p[0] - dx * t).hypot(mouse[1] - p[1] - dy * t)
        };
        let all = (0..spots.len()).filter(|i| far(*i) <= 8.0);
        all.min_by(|a, b| far(*a).total_cmp(&far(*b)))
    }

    pub fn space(&mut self, ui: &mut Ui, view: &Space, touch: &Touch, desk: &mut Desk) -> bool {
        let ray = view.ray(ui.mouse);
        if self.pull.is_none() {
            if touch.press != Some(Button::Left) {
                if touch.over && touch.held.is_none() {
                    let spots = Grips::space_spots(view, desk);
                    if Grips::space_hot(ui.mouse, &spots).is_some() {
                        ui.cursor = Shape::Hand;
                    }
                }
                return false;
            }
            let spots = Grips::space_spots(view, desk);
            if let Some(i) = Grips::space_hot(ui.mouse, &spots) {
                let grip = spots[i].0.clone();
                self.begin(grip, Kind::Space, [0.0; 3], desk);
                self.rails(ui, view);
                return true;
            }
            if keys::shift(ui.mods) {
                let hit = pick::space_if(&desk.live.shape, &desk.shown, view.eye.at, ray, |p| {
                    desk.can_pick(p)
                });
                let hit = hit.and_then(|h| Some((desk.now(h.place)?, h.side?, h.at)));
                let grip = hit.and_then(|(place, side, at)| {
                    let (mut grip, _) = wall_grip(desk, &place, &side)?;
                    if let Grip::Wall { at: spot, .. } = &mut grip {
                        *spot = at;
                    }
                    Some(grip)
                });
                match grip {
                    Some(grip) => {
                        self.begin(grip, Kind::Space, [0.0; 3], desk);
                        self.rails(ui, view);
                    }
                    None => desk.say("This side cannot be pushed"),
                }
                return true;
            }
            return false;
        }
        if self.pull.as_ref().is_some_and(|p| p.kind != Kind::Space) {
            return false;
        }
        if touch.held == Some(Button::Left)
            && let Some(pull) = &mut self.pull
        {
            let Some(line) = pull.line() else {
                return false;
            };
            let far = match pull.rail {
                Some(rail) => Some(f64::from(rail.from - ui.mouse[1]) * rail.per),
                None => along(line.0, line.1, view.eye.at, ray).map(|f| f - pull.from[0]),
            };
            if let Some(far) = far {
                let by = line.1.map(|v| v * far.clamp(-16384.0, 16384.0));
                pull.go(by, [0.0; 3], desk);
                desk.say(&pull.says);
            }
            ui.cursor = Shape::Hand;
        }
        if touch.drop == Some(Button::Left) {
            ui.again();
            return self.end(desk);
        }
        true
    }

    pub fn space_over(&mut self, ui: &mut Ui, view: &Space, desk: &mut Desk) {
        ui.paint.clip(view.area);
        if let Some(target) = target(desk) {
            let (min, max) = target.limits;
            let mid = size::middle(target.limits);
            let roof = [mid[0], max[1], mid[2]];
            let tip = Grips::arrows(view, desk).and_then(|(mut mid, long)| {
                mid[1] += long;
                view.to_view(mid)
            });
            let above = tip.map_or(f32::MAX, |t| t[1]);
            let near = view.to_view(roof).map(|p| [p[0], p[1].min(above)]);
            let near = near.filter(|p| view.area.has([p[0], p[1] - 14.0]));
            if let Some(p) = near {
                let words = if draft::is_on(desk) {
                    let size = [0, 1, 2].map(|i| number(max[i] - min[i]));
                    Some(format!("{} x {} x {}", size[0], size[2], size[1]))
                } else if let [one] = target.places.as_slice() {
                    let room = matches!(one.list, "rooms" | "pits" | "tunnels");
                    (desk.shown.names && !room).then(|| desk.title(one))
                } else {
                    None
                };
                if let Some(words) = words {
                    ui.tag([p[0], p[1] - 14.0], &words, colour::CHOSEN);
                }
            }
        }
        let spots = Grips::space_spots(view, desk);
        let hot = if self.pull.is_none() && ui.over(view.area) {
            Grips::space_hot(ui.mouse, &spots)
        } else {
            None
        };
        for (i, (grip, from, to)) in spots.iter().enumerate() {
            let held = self.pull.as_ref().is_some_and(|p| p.grip == *grip);
            match grip {
                Grip::Arrow(axis) => {
                    let tint = if hot == Some(i) || held {
                        PALE[*axis]
                    } else {
                        AXES[*axis]
                    };
                    arrow(ui, *from, *to, tint);
                }
                _ => ui.grip(*from, hot == Some(i) || held),
            }
        }
        if let Some(pull) = &self.pull
            && pull.kind == Kind::Space
        {
            let at = match &pull.grip {
                Grip::Wall {
                    place, side, at, ..
                } => wall_grip(desk, place, side).map_or(*at, |g| g.1),
                _ => target(desk).map_or([0.0; 3], |t| size::middle(t.limits)),
            };
            if let Some(p) = view.to_view(at) {
                if matches!(pull.grip, Grip::Wall { .. }) {
                    ui.grip(p, true);
                }
                let words = pull.says.rsplit(' ').next().unwrap_or("").to_owned();
                if words.starts_with(['+', '-']) {
                    ui.tag([p[0] + 30.0, p[1]], &words, colour::CHOSEN);
                }
            }
        }
        ui.paint.unclip();
    }
}

fn walls(ui: &mut Ui, view: &Flat, desk: &Desk) {
    let sides = desk.doc.chosen_sides();
    if sides.is_empty() {
        return;
    }
    let shape = &desk.live.shape;
    for flank in &shape.geometry.flanks {
        let on = |s: &&(Place, String)| s.1 == flank.name && desk.now(flank.place) == Some(s.0);
        if sides.iter().any(|s| on(&s)) {
            for (i, p) in flank.ring.iter().enumerate() {
                let q = flank.ring[(i + 1) % flank.ring.len()];
                let ends = [view.to_view(*p), view.to_view(q)];
                ui.paint.line(ends[0], ends[1], 2.0, colour::CHOSEN);
            }
        }
    }
}

fn unit(axis: usize) -> [f64; 3] {
    let mut out = [0.0; 3];
    out[axis] = 1.0;
    out
}

fn along(p: [f64; 3], n: [f64; 3], eye: [f64; 3], ray: [f64; 3]) -> Option<f64> {
    let dot = |a: [f64; 3], b: [f64; 3]| (0..3).map(|i| a[i] * b[i]).sum::<f64>();
    let w = [0, 1, 2].map(|i| p[i] - eye[i]);
    let (b, c) = (dot(n, ray), dot(ray, ray));
    let (d, e) = (dot(n, w), dot(ray, w));
    let under = c - b * b;
    (under > c * 1e-4).then(|| (b * e - c * d) / under)
}

fn wall_grip(desk: &Desk, place: &Place, side: &str) -> Option<(Grip, [f64; 3])> {
    let row = desk.doc.row(place)?;
    let flanks = &desk.live.shape.geometry.flanks;
    let is = |f: &&nxmap::Flank| f.name == side && desk.now(f.place) == Some(*place);
    let flank = flanks.iter().find(is)?;
    let air = matches!(place.list, "rooms" | "pits");
    let out = if air {
        flank.normal.map(|v| -v)
    } else {
        flank.normal
    };
    if !size::push(place.list, &mut row.clone(), side, out, 1.0) {
        return None;
    }
    let mut at = size::around(flank.ring.iter().copied()).map(size::middle)?;
    if let Some((min, max)) = size::limits(place.list, row) {
        for i in 0..3 {
            if out[i].abs() > 0.99 {
                at[i] = if out[i] > 0.0 { max[i] } else { min[i] };
            }
        }
    }
    let grip = Grip::Wall {
        place: *place,
        side: side.to_owned(),
        out,
        at,
    };
    Some((grip, at))
}

fn arrow(ui: &mut Ui, from: [f32; 2], to: [f32; 2], tint: Tint) {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let long = dx.hypot(dy);
    if long < 4.0 {
        return;
    }
    let (c, s) = (dx / long, dy / long);
    let head = 13.0f32.min(long * 0.6);
    let neck = [to[0] - c * head, to[1] - s * head];
    let at = |side: f32| [neck[0] - s * side, neck[1] + c * side];
    let black = rgb(0);
    ui.paint.line(from, neck, 4.0, black);
    let grown = [
        [to[0] + c * 2.0, to[1] + s * 2.0],
        [at(6.5)[0] - c, at(6.5)[1] - s],
        [at(-6.5)[0] - c, at(-6.5)[1] - s],
    ];
    ui.paint.shape(&grown, black);
    ui.paint.line(from, neck, 2.0, tint);
    ui.paint.shape(&[to, at(5.0), at(-5.0)], tint);
}

fn dot(ui: &mut Ui, at: [f32; 2], hot: bool) {
    let tip = |r: f32| {
        [
            [at[0], at[1] - r],
            [at[0] + r, at[1]],
            [at[0], at[1] + r],
            [at[0] - r, at[1]],
        ]
    };
    ui.paint.shape(&tip(6.5), rgb(0));
    let tint = if hot { rgb(0xff_ff_ff) } else { colour::CHOSEN };
    ui.paint.shape(&tip(5.0), tint);
}

pub fn flat_hot(ui: &Ui, view: &Flat, desk: &Desk) -> bool {
    Grips::hot(ui, &Grips::flat_spots(view, desk)).is_some()
}

pub fn ring(ui: &mut Ui, view: &Flat, mid: [f64; 3], reach: f64, tint: Tint) {
    let [x, y] = view.to_view(mid);
    let r = (reach * view.place.zoom) as f32;
    let count = 72;
    let at = |i: usize| {
        let (sin, cos) = (i as f32 / count as f32 * std::f32::consts::TAU).sin_cos();
        [x + r * cos, y + r * sin]
    };
    let near = view.area.shrink(-8.0);
    for i in 0..count {
        let (p, q) = (at(i), at(i + 1));
        if near.has(p) || near.has(q) {
            ui.paint.line(p, q, 1.0, tint);
        }
    }
}

fn size_spots(box_: Area, room: Area, half: f32) -> [[f32; 2]; 2] {
    let ([x, y], [right, low]) = (box_.middle(), [box_.x + box_.w, box_.y + box_.h]);
    let beside = 18.0 + half;
    let first = |all: [f32; 3], least: f32, most: f32| {
        let fits = all.into_iter().find(|v| (least..=most).contains(v));
        fits.unwrap_or(all[0])
    };
    let across = [right + beside, box_.x - beside, right - beside];
    let down = [box_.y - 20.0, low + 20.0, box_.y + 20.0];
    let (end, floor) = (room.x + room.w, room.y + room.h);
    [
        [x, first(down, room.y + 8.0, floor - 7.0)],
        [first(across, room.x + half + 3.0, end - half - 3.0), y],
    ]
}

fn sizes(ui: &mut Ui, box_: Area, room: Area, size: [f64; 2]) {
    let [wide, high] = size.map(number);
    let half = ui.whole(&high) / 2.0;
    let [above, beside] = size_spots(box_, room, half);
    ui.tag(above, &wide, colour::CHOSEN);
    ui.tag(beside, &high, colour::CHOSEN);
}

fn rulers(ui: &mut Ui, view: &Flat, own: Limits, skip: &[Place], desk: &Desk) {
    let (a, b, _) = view.kind.axes();
    let mut rooms = near::rooms(desk.doc.kept());
    rooms.retain(|r| !skip.contains(&r.place));
    let mut done = vec![];
    for gap in near::gaps(&rooms, own) {
        let way = (gap.axis, gap.up);
        if gap.far <= 0.0 || gap.far > 512.0 || done.contains(&way) || ![a, b].contains(&gap.axis) {
            continue;
        }
        done.push(way);
        let side = if gap.axis == a { b } else { a };
        let low = own.0[side].max(gap.room.limits.0[side]);
        let high = own.1[side].min(gap.room.limits.1[side]);
        let mut p = own.0;
        p[side] = low + (high - low) * 0.9;
        p[gap.axis] = if gap.up {
            own.1[gap.axis]
        } else {
            own.0[gap.axis]
        };
        let mut q = p;
        q[gap.axis] += if gap.up { gap.far } else { -gap.far };
        let (p, q) = (view.to_view(p), view.to_view(q));
        let tint = colour::CHOSEN;
        ui.paint.line(p, q, 1.0, tint);
        let flat = gap.axis == a;
        for end in [p, q] {
            let (dx, dy) = if flat { (0.0, 4.0) } else { (4.0, 0.0) };
            let ends = [[end[0] - dx, end[1] - dy], [end[0] + dx, end[1] + dy]];
            ui.paint.line(ends[0], ends[1], 1.0, tint);
        }
        let [x, y] = [0, 1].map(|i| f32::midpoint(p[i], q[i]));
        let words = number(gap.far);
        let wide = ui.whole(&words) + 6.0;
        let beside = wide / 2.0 + 6.0;
        let all = if flat {
            [13.0, -13.0, 30.0, -30.0].map(|by| [x, y + by])
        } else {
            [beside, -beside, beside + 20.0, -beside - 20.0].map(|by| [x + by, y])
        };
        let free = |at: &&[f32; 2]| {
            let tag = area(at[0] - wide / 2.0, at[1] - 8.0, wide, 15.0);
            is_free(&tag, &ui.tags)
        };
        let at = all.iter().find(free).unwrap_or(&all[0]);
        ui.tag(*at, &words, tint);
    }
}

fn side_words(ways: [i8; 3], room: bool) -> String {
    let what = if room { "wall" } else { "side" };
    let name = match ways {
        [-1, 0, 0] => "West",
        [1, 0, 0] => "East",
        [0, 0, -1] => "North",
        [0, 0, 1] => "South",
        [0, -1, 0] => return if room { "Floor" } else { "Bottom" }.into(),
        [0, 1, 0] => return if room { "Ceiling" } else { "Top" }.into(),
        _ => return "Corner".into(),
    };
    format!("{name} {what}")
}

impl Pull {
    fn line(&self) -> Option<([f64; 3], [f64; 3])> {
        match &self.grip {
            Grip::Wall { out, at, .. } => Some((*at, *out)),
            Grip::Arrow(axis) => Some((size::middle(self.old), unit(*axis))),
            _ => None,
        }
    }

    fn change(&self, desk: &mut Desk, f: impl FnOnce(&mut Value, &[Place])) {
        if let Some((list, row)) = &self.start {
            let mut small = json!({ *list: [row] });
            f(&mut small, &[Place::row(list, 0)]);
            if let Some(fresh) = &mut desk.column.fresh {
                fresh.1 = small[*list][0].take();
            }
        } else {
            let places = self.places.clone();
            let sized = matches!(
                self.grip,
                Grip::Side(_) | Grip::Point(_) | Grip::Wall { .. }
            );
            let pins = if sized {
                near::pins(desk.doc.kept(), &places)
            } else {
                vec![]
            };
            desk.doc.sketch(&places, |plan| {
                f(plan, &places);
                near::pin(plan, &pins);
            });
        }
    }

    fn rooms(&self, desk: &Desk) -> Vec<near::Room> {
        other_rooms(desk, &self.places)
    }

    fn rock(&self, desk: &Desk) -> Vec<near::Room> {
        if desk.grid.snap {
            self.rooms(desk)
        } else {
            vec![]
        }
    }

    fn what(&self, desk: &Desk) -> String {
        match (&self.start, self.places.as_slice()) {
            (Some((list, row)), _) => draft::noun(list, row),
            (None, [one]) => desk.title(one),
            (None, all) => format!("{} things", all.len()),
        }
    }

    fn is_room(&self) -> bool {
        match (&self.start, self.places.as_slice()) {
            (Some((list, _)), _) => *list == "rooms",
            (None, [one]) => one.list == "rooms",
            _ => false,
        }
    }

    fn joins(&self, desk: &Desk) -> String {
        let now = target(desk).filter(|_| self.is_room());
        let Some(now) = now else {
            return String::new();
        };
        joins_with(&self.rooms(desk), self.old, now.limits)
    }

    fn go(&mut self, by: [f64; 3], mouse: [f64; 3], desk: &mut Desk) {
        let seen = Some((by, mouse, desk.grid.snap, desk.grid.size));
        if self.seen == seen || self.seen.is_none() && by == [0.0; 3] {
            return;
        }
        self.seen = seen;
        let what = self.what(desk);
        let grip = self.grip.clone();
        match grip {
            Grip::Side(ways) => self.side(ways, by, &what, desk),
            Grip::Whole | Grip::Arrow(_) => self.whole(by, &what, desk),
            Grip::Point(i) => {
                let (snap, size) = (desk.grid.snap, f64::from(desk.grid.size));
                let to = move |v: f64| {
                    if snap {
                        (v / size).round() * size
                    } else {
                        v.round()
                    }
                };
                self.change(desk, |plan, all| {
                    if let Some(row) = all.first().and_then(|p| rows::row_mut(plan, p)) {
                        set_spot(row, i, by, to);
                    }
                });
                self.words = format!("Corner of {what}");
                self.says = format!("Corner {}", i + 1);
            }
            Grip::Stop(i) => {
                let stop = |row: &Value| stops(row).get(i).copied().unwrap_or_default();
                let row = match (&self.start, self.places.first()) {
                    (Some((_, row)), _) => Some(row),
                    (None, Some(place)) => rows::row(desk.doc.kept(), place),
                    _ => None,
                };
                let was = row.map(stop).unwrap_or_default();
                let base = [self.old.0[0], self.old.1[1], self.old.0[2]];
                let to = [0, 1, 2].map(|k| {
                    if by[k] == 0.0 {
                        was[k]
                    } else {
                        desk.snapped(base[k] + was[k] + by[k]) - base[k]
                    }
                });
                self.change(desk, |plan, all| {
                    if let Some(row) = all.first().and_then(|p| rows::row_mut(plan, p)) {
                        row["path"][i]["by"] = size::list(&to);
                    }
                });
                self.words = format!("Way of {what}");
                self.says = format!("Goes {}", select::says(to));
            }
            Grip::Reach => {
                let mid = size::middle(self.old);
                let (a, b) = match self.kind {
                    Kind::Space => (0, 2),
                    kind => (kind.axes().0, kind.axes().1),
                };
                let far = (mouse[a] - mid[a]).hypot(mouse[b] - mid[b]);
                let far = desk.snapped(far).clamp(16.0, 65_536.0);
                self.change(desk, |plan, all| {
                    if let Some(row) = all.first().and_then(|p| rows::row_mut(plan, p)) {
                        size::set(row, "radius", far);
                    }
                });
                self.words = format!("Reach of {what}");
                self.says = format!("Reach {}", number(far));
            }
            Grip::Turn => self.turn(mouse, &what, desk),
            Grip::Wall {
                place,
                side,
                out,
                at,
            } => self.wall(place, &side, out, at, by, &what, desk),
        }
    }

    fn side(&mut self, ways: [i8; 3], by: [f64; 3], what: &str, desk: &mut Desk) {
        let (mut min, mut max) = self.old;
        for i in 0..3 {
            if ways[i] < 0 {
                min[i] = desk.snapped(min[i] + by[i]).min(max[i] - 1.0);
            } else if ways[i] > 0 {
                max[i] = desk.snapped(max[i] + by[i]).max(min[i] + 1.0);
            }
        }
        let mut new = (min, max);
        if self.is_room() {
            new = near::keeps_rock(&self.rock(desk), new, ways);
        }
        let old = self.old;
        self.change(desk, |plan, all| {
            for place in all {
                if rows::is_way(place) && all.len() == 1 {
                    fit_way(plan, place, new);
                } else if let Some(row) = rows::row_mut(plan, place) {
                    if all.len() == 1 {
                        size::fit(place.list, row, old, new);
                    } else {
                        size::stretch(place.list, row, old, new);
                    }
                }
            }
        });
        let grown: Vec<f64> = (0..3)
            .filter(|i| ways[*i] != 0)
            .map(|i| (new.1[i] - new.0[i]) - (old.1[i] - old.0[i]))
            .collect();
        self.words = format!("Size of {what}");
        let name = side_words(ways, self.is_room());
        let far: Vec<String> = grown.iter().map(|v| signed(*v)).collect();
        let now = match ways {
            [0, -1, 0] => format!(", now at {}", number(new.0[1])),
            [0, 1, 0] => format!(", now at {}", number(new.1[1])),
            _ => String::new(),
        };
        self.says = format!("{name} {}{now}{}", far.join(", "), self.joins(desk));
    }

    fn whole(&mut self, by: [f64; 3], what: &str, desk: &mut Desk) {
        let from = if self.start.is_some() {
            self.old.0
        } else {
            select::anchor(desk)
        };
        let base = match &self.start {
            Some(("pillars", row)) => size::point(row, "at").unwrap_or(self.old.0),
            _ => self.old.0,
        };
        let by = [0, 1, 2].map(|i| {
            if by[i].abs() < 1e-9 {
                0.0
            } else if self.start.is_some() {
                desk.snapped(base[i] + by[i]) - base[i]
            } else {
                desk.snapped(from[i] + by[i]) - from[i]
            }
        });
        if self.start.is_some() {
            let mut by = by;
            if self.is_room() {
                let moved = |p: [f64; 3]| [0, 1, 2].map(|i| p[i] + by[i]);
                by = off_rooms(&self.rock(desk), (moved(self.old.0), moved(self.old.1)), by);
            }
            let lock = desk.lock;
            self.change(desk, |plan, all| rows::shift_all(plan, all, by, lock));
        } else {
            desk.doc.slide(by);
        }
        let more = if self.start.is_some() {
            String::new()
        } else {
            select::along(desk)
        };
        self.words = format!("Move {what}");
        self.says = format!("{}{}{more}", select::says(by), self.joins(desk));
    }

    fn turn(&mut self, mouse: [f64; 3], what: &str, desk: &mut Desk) {
        let mid = size::middle(self.old);
        let angle = |p: [f64; 3]| (mid[0] - p[0]).atan2(mid[2] - p[2]).to_degrees();
        let turned = angle(mouse) - angle(self.from);
        let free = self.start.is_none() && turn::turns_freely(desk.doc.kept(), &self.places);
        let step = if free { desk.strip.turn_by } else { 90.0 };
        let by = turn::even((turned / step.max(1.0)).round() * step.max(1.0));
        let about = match (&self.start, self.places.as_slice()) {
            (None, [one]) => rows::row(desk.doc.kept(), one).and_then(|r| size::point(r, "at")),
            _ => None,
        };
        let about = about.unwrap_or(mid);
        let slip = if free || by.rem_euclid(180.0) == 0.0 {
            [0.0; 3]
        } else {
            settle(self.old, desk)
        };
        let lock = desk.lock;
        let places = desk.doc.with_inside(&self.places, &[]);
        self.change(desk, |plan, all| {
            let all = if self.start.is_some() { all } else { &places };
            turn::turn(plan, all, [about[0], about[2]], How::Turn(by));
            if slip != [0.0; 3] {
                rows::shift_all(plan, all, slip, lock);
            }
        });
        self.words = format!("Turn {what}");
        self.says = format!("Turned by {}\u{b0}", signed(by));
    }

    #[allow(clippy::too_many_arguments)]
    fn wall(
        &mut self,
        place: Place,
        side: &str,
        out: [f64; 3],
        at: [f64; 3],
        by: [f64; 3],
        what: &str,
        desk: &mut Desk,
    ) {
        let axis = (0..3).find(|i| out[*i].abs() > 0.99);
        let far: f64 = (0..3).map(|i| out[i] * by[i]).sum();
        let far = match axis {
            Some(i) => {
                let base = if self.old == Limits::default() {
                    at[i]
                } else if out[i] > 0.0 {
                    self.old.1[i]
                } else {
                    self.old.0[i]
                };
                (desk.snapped(base + out[i] * far) - base) * out[i].signum()
            }
            None => desk.snapped(far),
        };
        let mut way = [0; 3];
        if let Some(i) = axis {
            way[i] = if out[i] > 0.0 { 1 } else { -1 };
        }
        let rooms = self.rock(desk);
        let room = self.is_room();
        let mut went = far;
        self.change(desk, |plan, all| {
            let Some(row) = all.first().and_then(|p| rows::row_mut(plan, p)) else {
                return;
            };
            let before = row.clone();
            size::push(place.list, row, side, out, far);
            let new = size::limits(place.list, row).filter(|_| room);
            if let (Some(new), Some(i)) = (new, axis) {
                let off = near::keeps_rock(&rooms, new, way);
                let back = if way[i] > 0 {
                    new.1[i] - off.1[i]
                } else {
                    off.0[i] - new.0[i]
                };
                if back != 0.0 {
                    went = far - back;
                    *row = before;
                    size::push(place.list, row, side, out, went);
                }
            }
        });
        let name = side_title(side, room);
        self.words = format!("Push {what}");
        let joins = self.joins(desk);
        self.says = if joins.is_empty() {
            format!("{name} {}", signed(went))
        } else {
            format!("{name}{joins} {}", signed(went))
        };
    }

    fn show(&self, ui: &mut Ui, view: &Flat, now: Limits, desk: &Desk) {
        let tint = colour::CHOSEN;
        match &self.grip {
            Grip::Side(_) | Grip::Wall { .. } if self.old != Limits::default() => {
                let (old, new) = (shown_in(view, self.old), shown_in(view, now));
                let ends = |a: Area| [a.x, a.x + a.w, a.y, a.y + a.h];
                let ([x0, x1, y0, y1], [u0, u1, v0, v1]) = (ends(old), ends(new));
                let fill = thin(tint, 64);
                for (from, to) in [(x0, u0), (x1, u1)] {
                    if (from - to).abs() > 0.5 {
                        let part = area(from.min(to), v0, (from - to).abs(), v1 - v0);
                        ui.paint.fill(part.cross(&view.area), fill);
                    }
                }
                for (from, to) in [(y0, v0), (y1, v1)] {
                    if (from - to).abs() > 0.5 {
                        let part = area(u0, from.min(to), u1 - u0, (from - to).abs());
                        ui.paint.fill(part.cross(&view.area), fill);
                    }
                }
                ghost(ui, view, self.old, tint);
                if let Grip::Side(ways) = self.grip {
                    let (a, b, down) = view.kind.axes();
                    let far =
                        |i: usize| signed((now.1[i] - now.0[i]) - (self.old.1[i] - self.old.0[i]));
                    let [mx, my] = [f32::midpoint(u0, u1), f32::midpoint(v0, v1)];
                    if ways[a] != 0 && far(a) != "0" {
                        let x = if ways[a] < 0 { u0 - 34.0 } else { u1 + 64.0 };
                        ui.tag([x, my - 18.0], &far(a), tint);
                    }
                    if ways[b] != 0 && far(b) != "0" {
                        let low = (f64::from(ways[b]) * down) > 0.0;
                        let y = if low { v1 + 18.0 } else { v0 - 38.0 };
                        ui.tag([mx, y], &far(b), tint);
                    }
                    let spots = Grips::flat_spots(view, desk);
                    for (grip, at, _) in spots {
                        if let Grip::Side(own) = grip {
                            ui.grip(at, own == ways);
                        }
                    }
                }
            }
            Grip::Whole | Grip::Arrow(_) => {
                let by = [0, 1, 2].map(|i| now.0[i] - self.old.0[i]);
                went(ui, view, now, by);
            }
            Grip::Point(_) | Grip::Reach | Grip::Turn | Grip::Stop(_) => {
                let spot = [ui.mouse[0], ui.mouse[1] - 22.0];
                if ui.mouse != [-1.0; 2] && view.area.has(ui.mouse) {
                    ui.tag(spot, &self.says, tint);
                }
            }
            _ => {}
        }
    }
}

pub fn went(ui: &mut Ui, view: &Flat, now: Limits, by: [f64; 3]) {
    if by == [0.0; 3] {
        return;
    }
    let back = |p: [f64; 3]| [0, 1, 2].map(|i| p[i] - by[i]);
    ghost(
        ui,
        view,
        (back(now.0), back(now.1)),
        thin(colour::CHOSEN, 150),
    );
    let (a, b, _) = view.kind.axes();
    let parts: Vec<String> = [a, b]
        .iter()
        .filter(|i| by[**i] != 0.0)
        .map(|i| signed(by[*i]))
        .collect();
    if !parts.is_empty() {
        let box_ = shown_in(view, now);
        let at = [box_.x + box_.w / 2.0, box_.y + box_.h + 42.0];
        ui.tag(at, &parts.join(", "), colour::CHOSEN);
    }
}

pub fn middle_of(desk: &Desk) -> Option<[f64; 3]> {
    target(desk).map(|t| size::middle(t.limits))
}

fn other_rooms(desk: &Desk, own: &[Place]) -> Vec<near::Room> {
    let mut rooms = near::rooms(desk.doc.kept());
    rooms.retain(|r| !own.contains(&r.place) && !desk.doc.is_hidden(&r.place));
    rooms
}

fn joins_with(rooms: &[near::Room], old: Limits, own: Limits) -> String {
    let before = near::joined(rooms, old);
    let mut now = near::joined(rooms, own);
    now.retain(|name| !before.contains(name));
    match now.as_slice() {
        [] => String::new(),
        [one] => format!(", touches {one}, becomes one room"),
        all => format!(", touches {}, becomes one room", all.join(" and ")),
    }
}

pub fn joins(desk: &Desk, old: Limits) -> String {
    match desk.doc.chosen() {
        [one] if one.list == "rooms" => target(desk).map_or(String::new(), |t| {
            joins_with(&other_rooms(desk, &[*one]), old, t.limits)
        }),
        _ => String::new(),
    }
}

pub fn keeps_off(desk: &Desk, old: Limits, by: [f64; 3], copy: bool) -> [f64; 3] {
    if !desk.grid.snap {
        return by;
    }
    let own = if copy { &[] } else { desk.doc.chosen() };
    let to = |p: [f64; 3]| [0, 1, 2].map(|i| p[i] + by[i]);
    let moved = (to(old.0), to(old.1));
    let rooms = other_rooms(desk, own);
    let new = off_rooms(&rooms, moved, by);
    let to = |p: [f64; 3]| [0, 1, 2].map(|i| p[i] + new[i]);
    let still = off_rooms(&rooms, (to(old.0), to(old.1)), new) == new;
    if still { new } else { by }
}

fn off_rooms(rooms: &[near::Room], moved: Limits, by: [f64; 3]) -> [f64; 3] {
    let way = by.map(|v| if v > 0.0 { 1 } else { -i8::from(v < 0.0) });
    let off = near::keeps_rock(rooms, moved, way);
    [0, 1, 2].map(|i| {
        let back = if way[i] > 0 {
            off.1[i] - moved.1[i]
        } else {
            off.0[i] - moved.0[i]
        };
        by[i] + back
    })
}

pub fn settle((min, max): Limits, desk: &Desk) -> [f64; 3] {
    let half = [0, 2].map(|i| (max[i] - min[i]) / 2.0);
    let mid = [0, 2].map(|i| f64::midpoint(min[i], max[i]));
    let new = [mid[0] - half[1], mid[1] - half[0]];
    let on = |v: f64| desk.snapped(v) == v;
    let to = |v: f64, was: f64| {
        if on(was) {
            desk.snapped(v) - v
        } else {
            v.round() - v
        }
    };
    [to(new[0], min[0]), 0.0, to(new[1], min[2])]
}

fn side_title(side: &str, room: bool) -> String {
    let mut words = match side
        .strip_prefix("wall")
        .and_then(|n| n.parse::<usize>().ok())
    {
        Some(n) => format!("wall {}", n + 1),
        None => side.to_owned(),
    };
    if ["north", "east", "south", "west"].contains(&side) {
        words.push_str(if room { " wall" } else { " side" });
    } else if side.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        words = "side".into();
    }
    let mut letters = words.chars();
    letters
        .next()
        .map_or(String::new(), |c| c.to_uppercase().chain(letters).collect())
}

fn fit_way(plan: &mut Value, place: &Place, (min, max): Limits) {
    let Some((axis, _)) = rows::opening(plan, place) else {
        return;
    };
    let names = ["from", "to"].map(|k| {
        rows::row(plan, place)
            .map(|r| rows::word(r, k).to_owned())
            .unwrap_or_default()
    });
    let rooms = near::rooms(plan);
    let own: Vec<&near::Room> = rooms.iter().filter(|r| names.contains(&r.name)).collect();
    let floors = own.iter().map(|r| r.limits.0[1]);
    let foot = floors.fold(f64::NEG_INFINITY, f64::max);
    let (low, high) = own
        .iter()
        .fold((f64::NEG_INFINITY, f64::INFINITY), |(l, h), r| {
            (l.max(r.limits.0[axis]), h.min(r.limits.1[axis]))
        });
    let (from, to) = (min[axis].max(low), max[axis].min(high));
    let Some(row) = rows::row_mut(plan, place) else {
        return;
    };
    if to - from >= 16.0 {
        size::set(row, "width", to - from);
        size::set(row, "across", f64::midpoint(from, to));
    }
    let base = if place.list == "windows" {
        size::set(row, "sill", (min[1] - foot).max(0.0));
        min[1].max(foot)
    } else {
        foot.min(min[1])
    };
    size::set(row, "height", max[1] - base);
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn only_a_new_join_is_announced() {
        let room = near::Room {
            place: Place::row("rooms", 1),
            name: "cage".into(),
            limits: ([0.; 3], [256.; 3]),
        };
        let old = ([-256., 0., 0.], [0., 256., 256.]);
        let now = ([-512., 0., 0.], old.1);
        assert!(joins_with(std::slice::from_ref(&room), old, now).is_empty());
        let apart = (old.0, [-128., 256., 256.]);
        assert!(joins_with(&[room], apart, now).contains("touches cage"));
    }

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
    fn a_pulled_door_changes_its_width_and_place() {
        let mut plan = json!({
            "rooms": [
                {"name": "a", "min": [0, 0, 0], "max": [512, 384, 512]},
                {"name": "b", "min": [640, 0, 0], "max": [1152, 384, 512]}
            ],
            "doors": [{"from": "a", "to": "b"}],
            "windows": [{"from": "a", "to": "b"}]
        });
        let door = Place::row("doors", 0);
        fit_way(
            &mut plan,
            &door,
            ([512.0, 0.0, 64.0], [640.0, 300.0, 384.0]),
        );
        assert_eq!(
            plan["doors"][0],
            json!({"from": "a", "to": "b", "width": 320, "across": 224, "height": 300})
        );
        let window = Place::row("windows", 0);
        fit_way(
            &mut plan,
            &window,
            ([512.0, 100.0, 64.0], [640.0, 300.0, 700.0]),
        );
        assert_eq!(
            plan["windows"][0],
            json!({"from": "a", "to": "b", "width": 448, "across": 288, "sill": 100, "height": 200})
        );
    }

    #[test]
    fn a_size_stands_where_the_view_has_room_for_it() {
        let room = area(0.0, 0.0, 400.0, 300.0);
        let spots = |box_| size_spots(box_, room, 15.0);
        let free = area(100.0, 100.0, 100.0, 100.0);
        assert_eq!(spots(free), [[150.0, 80.0], [233.0, 150.0]]);
        let corner = area(290.0, 10.0, 90.0, 100.0);
        assert_eq!(spots(corner), [[335.0, 130.0], [257.0, 60.0]]);
        let whole = area(5.0, 5.0, 390.0, 290.0);
        assert_eq!(spots(whole), [[200.0, 25.0], [362.0, 150.0]]);
    }

    #[test]
    fn numbers_are_short() {
        assert_eq!((number(128.0), number(0.125)), ("128".into(), "0.1".into()));
        assert_eq!(
            (signed(64.0), signed(-64.0), signed(0.0)),
            ("+64".into(), "-64".into(), "0".into())
        );
        assert_eq!(side_title("wall2", true), "Wall 3");
        assert_eq!(side_title("north", false), "North side");
        assert_eq!(side_title("0-1-4", false), "Side");
    }
}
