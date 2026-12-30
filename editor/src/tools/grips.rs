use super::draft;
use super::handles::{self, Form, Mode, Sight, Spot, mode};
use super::pull::{Pull, breaks, own_angle};
use super::{Space, magnet, select, sides};
use crate::desk::{Desk, Kind, Tool};
use crate::keys;
use crate::live::Body;
use crate::look::{Tint, thin, view as colour};
use crate::paint::{Area, area};
use crate::plan::size::{self, Frame, Limits};
use crate::plan::{Place, near, rows, turn};
use crate::ui::{Touch, Ui};
use crate::view::{Flat, names::is_free, pick};
use crate::window::{Button, Shape};
use serde_json::Value;
use std::collections::HashSet;

const OUT: f32 = 7.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Grip {
    Side([i8; 3]),
    Point(usize),
    Stop(usize),
    Reach([i8; 3]),
    Whole,
    Arrow(usize),
    Both(usize),
    Ring(usize),
    All,
    Wall {
        place: Place,
        side: String,
        out: [f64; 3],
        at: [f64; 3],
    },
}

#[derive(Default)]
pub struct Grips {
    dropped: bool,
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
        live.shape.stamp(),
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
                sized |= is_sized(place)
                    || desk.doc.row(place).is_some_and(|r| {
                        size::frame(place.list, r).is_some() || r.get("parts").is_some()
                    });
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

pub fn one<'a>(desk: &'a Desk, target: &Target) -> Option<(&'static str, &'a Value)> {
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

pub fn across(desk: &Desk, place: &Place) -> Option<usize> {
    rows::opening(desk.doc.plan(), place).map(|o| o.0)
}

pub fn frame(desk: &Desk, target: &Target) -> Option<Frame> {
    let single = one(desk, target);
    if let Some(("lights", row)) = single {
        return Some(Frame {
            mid: size::middle(target.limits),
            half: [size::value(row, "radius", 1200.0); 3],
            turn: 0.0,
        });
    }
    if target.places.len() > 1 && target.places.iter().all(rows::is_way) {
        return None;
    }
    let turned = single.filter(|(kind, _)| *kind != "props" || target.sized);
    let turned = turned.and_then(|(kind, row)| size::frame(kind, row));
    match turned {
        Some(frame) if frame.turn != 0.0 => Some(frame),
        _ => target.sized.then(|| Frame::of(target.limits)),
    }
}

fn goes(desk: &Desk, target: &Target) -> [bool; 3] {
    let mut out = [false; 3];
    for place in &target.places {
        if place.list == "trims" {
            continue;
        }
        match rows::is_way(place).then(|| across(desk, place)) {
            Some(Some(axis)) => out[axis] = true,
            Some(None) => {}
            None => return [true; 3],
        }
    }
    if target.places.is_empty() {
        [true; 3]
    } else {
        out
    }
}

pub fn lacks(desk: &Desk, target: &Target) -> bool {
    match mode(desk) {
        Mode::Move => goes(desk, target) == [false; 3],
        Mode::Turn => turn::can_turn(desk.doc.plan(), &target.places) == [false; 3],
        Mode::Scale => frame(desk, target).is_none(),
    }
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

pub fn set_spot(row: &mut Value, i: usize, by: [f64; 3]) {
    let to = |p: [f64; 3]| [0, 1, 2].map(|k| p[k] + by[k]);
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

pub fn shown_in(view: &Flat, limits: Limits) -> Area {
    view.box_of(limits.0, limits.1)
}

fn slope(x: i8, y: i8) -> Shape {
    match (x, y) {
        (0, _) => Shape::Down,
        (_, 0) => Shape::Across,
        (x, y) if x == y => Shape::Slant,
        _ => Shape::Rise,
    }
}

fn looks(kind: &str, row: &Value) -> Option<f64> {
    own_angle(kind, row).filter(|_| kind != "blocks")
}

pub fn hub(desk: &Desk, target: &Target) -> [f64; 3] {
    if let Some(spin) = desk.draft.spin.as_ref().filter(|s| s.fits(desk)) {
        return spin.hub;
    }
    let mid = size::middle(target.limits);
    match one(desk, target) {
        Some((kind, row)) if kind != "hulls" => {
            size::point(row, "at").map_or(mid, |at| [at[0], mid[1], at[2]])
        }
        _ => mid,
    }
}

pub fn ring_at(sight: Sight, hub: [f64; 3], limits: Limits, desk: &Desk) -> Option<[f64; 3]> {
    let own = sight.anchor((hub, hub), desk);
    own.or_else(|| sight.anchor(limits, desk))
}

impl Grips {
    pub fn is_on(&self) -> bool {
        self.pull.is_some()
    }

    fn at(&self, sight: Sight, target: &Target, desk: &Desk) -> Option<[f64; 3]> {
        let hub = match &self.pull {
            Some(pull) if matches!(pull.grip, Grip::Ring(_)) => {
                if pull.kind == sight.kind() {
                    return Some(pull.at);
                }
                pull.hub
            }
            _ if mode(desk) == Mode::Turn => hub(desk, target),
            _ => return sight.anchor(target.limits, desk),
        };
        ring_at(sight, hub, target.limits, desk)
    }

    fn turned_or_scaled(&self, sight: Sight, target: &Target, desk: &Desk) -> Vec<Spot> {
        let Some(at) = self.at(sight, target, desk) else {
            return vec![];
        };
        if mode(desk) == Mode::Turn {
            let can = turn::can_turn(desk.doc.plan(), &target.places);
            let mut out = handles::rings(sight, at, can);
            let angle = one(desk, target).and_then(|(kind, row)| looks(kind, row));
            out.extend(angle.and_then(|angle| handles::look(sight, at, angle)));
            return out;
        }
        let Some(frame) = frame(desk, target) else {
            return vec![];
        };
        let lamp = matches!(one(desk, target), Some(("lights", _)));
        handles::scales(sight, at, &frame, free(desk, target), lamp)
    }

    fn flat_spots(view: &Flat, desk: &Desk) -> Vec<Spot> {
        Grips::default().flat_all(view, desk)
    }

    fn flat_all(&self, view: &Flat, desk: &Desk) -> Vec<Spot> {
        if !desk.doc.chosen_sides().is_empty() {
            return sides::spots(Sight::Flat(view), desk);
        }
        let Some(target) = target(desk) else {
            return vec![];
        };
        if desk.arrows && mode(desk) != Mode::Move {
            return self.turned_or_scaled(Sight::Flat(view), &target, desk);
        }
        let mut out = vec![];
        let mut put = |grip: Grip, at: [f32; 2], form: Form, shape: Shape| {
            out.push(Spot {
                grip,
                at,
                form,
                shape,
            });
        };
        let (a, b, down) = view.kind.axes();
        if let Some((kind, row)) = one(desk, &target) {
            if kind == "lights" {
                let mut at = size::middle(target.limits);
                at[a] += size::value(row, "radius", 1200.0);
                let mut ways = [0; 3];
                ways[a] = 1;
                put(
                    Grip::Reach(ways),
                    view.to_view(at),
                    Form::Square,
                    Shape::Across,
                );
            }
            if kind == "movers" {
                let mid = size::middle(target.limits);
                for (i, by) in stops(row).into_iter().enumerate() {
                    let at = view.to_view([0, 1, 2].map(|k| mid[k] + by[k]));
                    let home = view.to_view(mid);
                    if (at[0] - home[0]).hypot(at[1] - home[1]) > 14.0 {
                        put(Grip::Stop(i), at, Form::Square, Shape::Move);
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
                    for (i, p) in shown.into_iter().enumerate() {
                        put(Grip::Point(i), p, Form::Point, Shape::Hand);
                    }
                }
            }
        }
        let box_ = shown_in(view, target.limits);
        let own = frame(desk, &target).filter(|_| target.sized);
        if let Some(frame) = own.filter(|f| f.turn != 0.0) {
            out.extend(handles::sides(view, &frame, free(desk, &target), OUT, true));
        } else if own.is_some() {
            let small = box_.w < 26.0 || box_.h < 26.0;
            let at = |x: i8, y: i8| {
                let of = |from: f32, long: f32, way: i8| {
                    from + long * f32::from(way + 1) / 2.0 + f32::from(way) * OUT
                };
                [of(box_.x, box_.w, x), of(box_.y, box_.h, y)]
            };
            let free = free(desk, &target);
            let corners = [(-1, -1), (1, -1), (1, 1), (-1, 1)];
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
                put(Grip::Side(ways), at(x, y), Form::Square, slope(x, y));
            }
        }
        if Grips::arrows(desk)
            && desk.tool == Tool::Select
            && let Some(at) = Sight::Flat(view).anchor(target.limits, desk)
        {
            out.extend(handles::flat_moves(view, at, box_, goes(desk, &target)));
        }
        out
    }

    fn arrows(desk: &Desk) -> bool {
        desk.arrows && works(desk.tool) && desk.doc.chosen_sides().is_empty()
    }

    fn space_spots(&self, view: &Space, desk: &Desk) -> Vec<Spot> {
        let mut out = sides::spots(Sight::Space(view), desk);
        let Some(target) = target(desk).filter(|_| Grips::arrows(desk)) else {
            return out;
        };
        let sight = Sight::Space(view);
        if mode(desk) != Mode::Move {
            return self.turned_or_scaled(sight, &target, desk);
        }
        if let Some(("movers", row)) = one(desk, &target) {
            let mid = size::middle(target.limits);
            for (i, by) in stops(row).into_iter().enumerate() {
                let at = [0, 1, 2].map(|k| mid[k] + by[k]);
                if let Some(at) = view.to_view(at).filter(|p| view.area.has(*p)) {
                    out.push(Spot {
                        grip: Grip::Stop(i),
                        at,
                        form: Form::Square,
                        shape: Shape::Hand,
                    });
                }
            }
        }
        if let Some(at) = sight.anchor(target.limits, desk) {
            out.extend(handles::space_moves(sight, at, goes(desk, &target)));
        }
        out
    }

    pub fn tick(&mut self, ui: &mut Ui, desk: &mut Desk) {
        self.dropped &= ui.holds();
        if self.pull.is_some() && ui.key(keys::ESC).is_some() {
            self.drop(desk);
        }
    }

    pub fn drop(&mut self, desk: &mut Desk) {
        if let Some(pull) = self.pull.take() {
            self.dropped = true;
            match (pull.start, &mut desk.column.fresh) {
                (Some((_, row)), Some(fresh)) => fresh.1 = row,
                _ => desk.doc.drop_sketch(),
            }
            magnet::clear(desk);
            desk.say("");
        }
    }

    fn end(&mut self, desk: &mut Desk) -> bool {
        let Some(pull) = self.pull.take() else {
            return false;
        };
        let moved = pull.has_moved();
        if moved {
            pull.end(desk);
        }
        moved
    }

    fn follow(&mut self, ui: &mut Ui, sight: Sight, touch: &Touch, desk: &mut Desk) -> bool {
        if let Some(pull) = &mut self.pull
            && touch.held == Some(Button::Left)
        {
            pull.go(sight, ui, desk);
            if pull.has_moved() && pull.copy.is_none() {
                desk.say(&pull.says);
            }
            ui.cursor = match pull.grip {
                Grip::Ring(_) | Grip::Arrow(_) => Shape::Hand,
                _ => Shape::Move,
            };
        }
        if touch.drop == Some(Button::Left) {
            ui.again();
            return !self.end(desk);
        }
        false
    }

    pub fn flat(&mut self, ui: &mut Ui, view: &Flat, touch: &Touch, desk: &mut Desk) -> bool {
        let sight = Sight::Flat(view);
        if self.dropped {
            return true;
        }
        if self.pull.is_none() {
            if !(touch.over || touch.press.is_some())
                || touch.held.is_some() && touch.press.is_none()
            {
                return false;
            }
            let spots = Grips::flat_spots(view, desk);
            if let Some(i) = handles::hot(ui.mouse, &spots) {
                let Spot { grip, shape, .. } = spots[i].clone();
                ui.cursor = shape;
                return touch.press == Some(Button::Left) && self.takes(grip, sight, ui, desk);
            }
            let inside = |limits: Limits| {
                let box_ = view.box_of(limits.0, limits.1);
                box_.shrink(-4.0).has(ui.mouse)
            };
            if let Some((grip, shape)) = sides::under(view, ui.mouse, desk) {
                ui.cursor = shape;
                return touch.press == Some(Button::Left) && self.takes(grip, sight, ui, desk);
            }
            let own = draft::limits(desk).or_else(|| own_kind(desk));
            if own.is_some_and(inside) {
                ui.cursor = Shape::Move;
                if touch.press == Some(Button::Left) {
                    self.pull = Pull::new(Grip::Whole, sight, ui.mouse, desk);
                    return self.pull.is_some();
                }
            }
            return false;
        }
        if self.pull.as_ref().is_some_and(|p| p.kind != view.kind) {
            return false;
        }
        if self.follow(ui, sight, touch, desk) {
            if desk.tool != Tool::Select {
                return false;
            }
            let hits = select::hits(ui, view, desk);
            let own = hits.iter().any(|h| desk.doc.is_chosen(&h.place));
            let own = own || !desk.doc.chosen_sides().is_empty();
            if own || keys::ctrl(ui.mods) || hits.first().is_some_and(|h| h.firm) {
                select::click(ui, view, desk);
            }
        }
        true
    }

    fn takes(&mut self, grip: Grip, sight: Sight, ui: &Ui, desk: &mut Desk) -> bool {
        let copies = desk.tool == Tool::Select
            && matches!(grip, Grip::Arrow(_) | Grip::Both(_))
            && keys::shift(ui.mods);
        self.pull = Pull::new(grip, sight, ui.mouse, desk);
        if let Some(pull) = self.pull.as_mut().filter(|_| copies) {
            pull.copy = select::Moves::new([0.0; 3], sight.kind(), true, desk);
            if pull.copy.is_none() {
                self.pull = None;
                self.dropped = true;
            }
        }
        self.is_on() || self.dropped
    }

    pub fn flat_over(&mut self, ui: &mut Ui, view: &Flat, desk: &mut Desk) {
        if !desk.doc.chosen_sides().is_empty() {
            self.sides_over(ui, view, desk);
            return;
        }
        let Some(target) = target(desk) else {
            return;
        };
        ui.paint.clip(view.area);
        let sight = Sight::Flat(view);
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
            pull.show(ui, view, target.limits);
        }
        let spots = self.flat_all(view, desk);
        let moves = |axis: usize| {
            let arrow = spots.iter().find(|s| s.grip == Grip::Arrow(axis));
            arrow.map(|s| s.at)
        };
        if desk.shown.sizes && target.sized && mode(desk) != Mode::Turn {
            let mut around = box_;
            for spot in spots.iter().filter(|s| matches!(s.form, Form::Knob(_))) {
                let [x, y] = spot.at;
                let (right, low) = (around.x + around.w, around.y + around.h);
                (around.x, around.y) = (around.x.min(x - 6.0), around.y.min(y - 6.0));
                (around.w, around.h) = (right.max(x + 6.0) - around.x, low.max(y + 6.0) - around.y);
            }
            let swap = [
                moves(a).is_some_and(|p| p[0] > box_.x + box_.w),
                moves(b).is_some_and(|p| p[1] < box_.y),
            ];
            match frame(desk, &target).filter(|f| f.turn != 0.0) {
                Some(frame) => handles::own_sizes(ui, view, &frame),
                None => {
                    let size = [a, b].map(|i| target.limits.1[i] - target.limits.0[i]);
                    sizes(ui, around, view.area, size, swap);
                }
            }
        }
        self.show(ui, sight, &target, &spots, desk);
        if (drafted || self.pull.is_some()) && matches!(one(desk, &target), Some(("rooms", _))) {
            rulers(ui, view, target.limits, &target.places, desk);
        }
        ui.paint.unclip();
    }

    fn sides_over(&self, ui: &mut Ui, view: &Flat, desk: &Desk) {
        ui.paint.clip(view.area);
        if let Some(pull) = &self.pull {
            pull.show_walls(ui, view);
        }
        sides::flat_over(ui, view, desk);
        let spots = self.flat_all(view, desk);
        let held = self.pull.as_ref();
        let over = held.is_none() && ui.over(view.area);
        let hot = over.then(|| handles::hot(ui.mouse, &spots)).flatten();
        handles::draw(ui, Sight::Flat(view), &spots, hot, held.map(|p| &p.grip));
        let own = |p: &&Pull| p.kind == view.kind && !p.tag.is_empty();
        if let Some(pull) = held.filter(own) {
            let at = spots.iter().find(|s| s.is_wall(&pull.grip));
            let [x, y] = at.map_or(ui.mouse, |s| s.at);
            ui.tag([x + 34.0, y - 14.0], &pull.tag, colour::CHOSEN);
        }
        sides::flat_names(ui, view, desk);
        ui.paint.unclip();
    }

    fn show(&self, ui: &mut Ui, sight: Sight, target: &Target, spots: &[Spot], desk: &Desk) {
        let held = self.pull.as_ref();
        let hot = if held.is_none() && ui.over(sight.area()) {
            handles::hot(ui.mouse, spots)
        } else {
            None
        };
        let here = held.filter(|p| p.kind == sight.kind());
        let at = self.at(sight, target, desk);
        handles::draw(ui, sight, spots, hot, held.map(|p| &p.grip));
        if let Some(at) = at.and_then(|p| sight.spot(p))
            && desk.arrows
            && spots.is_empty()
            && desk.doc.chosen_sides().is_empty()
        {
            let words = match mode(desk) {
                Mode::Move => return,
                Mode::Turn => "This does not turn",
                Mode::Scale => "Fixed size in the game",
            };
            ui.tag([at[0], at[1] + 30.0], words, colour::CHOSEN);
        }
        let Some(pull) = here else {
            return;
        };
        let above = |x: f32| [x, handles::above(spots).max(sight.area().y + 40.0) - 18.0];
        if let Some(sweep) = &pull.sweep {
            sweep.show(ui, sight, &pull.tag, above);
        } else if pull.shows_tag() {
            let own = spots.iter().find(|s| s.grip == pull.grip).map(|s| s.at);
            let mouse = view_has(sight, ui.mouse).then_some(ui.mouse);
            let home = at.and_then(|p| sight.spot(p));
            let spot = match (sight, home) {
                (Sight::Space(_), Some(p)) => Some(above(p[0])),
                _ => own.or(mouse).map(|p| [p[0], p[1] - 26.0]),
            };
            if let Some(p) = spot {
                ui.tag(p, &pull.tag, colour::CHOSEN);
            }
        }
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

    pub fn space(&mut self, ui: &mut Ui, view: &Space, touch: &Touch, desk: &mut Desk) -> bool {
        let sight = Sight::Space(view);
        if self.dropped {
            return true;
        }
        if self.pull.is_none() {
            let presses = touch.press == Some(Button::Left);
            if !presses && !(touch.over && touch.held.is_none()) {
                return false;
            }
            let spots = self.space_spots(view, desk);
            let hot = handles::hot(ui.mouse, &spots).map(|i| spots[i].clone());
            if let Some(spot) = hot {
                ui.cursor = spot.shape;
                return presses && self.takes(spot.grip, sight, ui, desk);
            }
            if presses && keys::shift(ui.mods) {
                let ray = view.ray(ui.mouse);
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
                        let fresh = desk.column.fresh.as_ref().map(|f| f.0);
                        let own =
                            |p: Place| matches!(&grip, Grip::Wall { place, .. } if *place == p);
                        if !fresh.is_none_or(own) {
                            draft::keep(desk);
                        }
                        self.pull = Pull::new(grip, sight, ui.mouse, desk);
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
        if self.follow(ui, sight, touch, desk) {
            if desk.tool != Tool::Select {
                return false;
            }
            let hit = desk.strikes(view.eye.at, view.ray(ui.mouse));
            let place = hit.and_then(|h| desk.now(h.place));
            let other = |p: Place| p.list != "rooms" && !desk.doc.is_chosen(&p);
            let sided = !desk.doc.chosen_sides().is_empty();
            if sided || keys::ctrl(ui.mods) || place.is_some_and(other) {
                select::click_space(ui, view, desk);
            }
        }
        true
    }

    pub fn space_over(&mut self, ui: &mut Ui, view: &Space, desk: &mut Desk) {
        ui.paint.clip(view.area);
        let spots = self.space_spots(view, desk);
        let target = target(desk);
        if let Some(target) = &target {
            let (min, max) = target.limits;
            let mid = size::middle(target.limits);
            let roof = [mid[0], max[1], mid[2]];
            let above = handles::above(&spots);
            let near = view.to_view(roof).map(|p| [p[0], p[1].min(above)]);
            let near = near.filter(|p| view.area.has([p[0], p[1] - 14.0]));
            if let Some(p) = near.filter(|_| self.pull.is_none()) {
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
            if desk.theme == crate::look::Theme::Classic
                && mode(desk) == Mode::Scale
                && let Some(("lights", row)) = one(desk, target)
            {
                let reach = size::value(row, "radius", 1200.0);
                handles::globe(ui, view, mid, reach);
            }
            self.show(ui, Sight::Space(view), target, &spots, desk);
        } else {
            let hot = handles::hot(ui.mouse, &spots).filter(|_| ui.over(view.area));
            let held = self.pull.as_ref();
            handles::draw(ui, Sight::Space(view), &spots, hot, held.map(|p| &p.grip));
            if desk.tool == Tool::Select {
                sides::space_names(ui, view, desk);
            }
        }
        if let Some(pull) = &self.pull
            && let Grip::Wall {
                place, side, at, ..
            } = &pull.grip
            && pull.kind == Kind::Space
        {
            let at = wall_grip(desk, place, side).map_or(*at, |g| g.1);
            let own = spots.iter().find(|s| s.is_wall(&pull.grip));
            if let Some(spot) = own.filter(|s| matches!(s.form, Form::Arrow(_))) {
                if !pull.tag.is_empty() {
                    ui.tag([spot.at[0] + 34.0, spot.at[1]], &pull.tag, colour::CHOSEN);
                }
            } else if let Some(p) = view.to_view(at) {
                ui.grip(p, true);
                if !pull.tag.is_empty() {
                    ui.tag([p[0] + 30.0, p[1]], &pull.tag, colour::CHOSEN);
                }
            }
        }
        ui.paint.unclip();
    }
}

fn view_has(sight: Sight, mouse: [f32; 2]) -> bool {
    mouse != [-1.0; 2] && sight.area().has(mouse)
}

pub fn wall_grip(desk: &Desk, place: &Place, side: &str) -> Option<(Grip, [f64; 3])> {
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

pub fn flat_hot(ui: &Ui, view: &Flat, desk: &Desk) -> bool {
    handles::hot(ui.mouse, &Grips::flat_spots(view, desk)).is_some()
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

fn size_spots(box_: Area, room: Area, half: f32, swap: [bool; 2]) -> [[f32; 2]; 2] {
    let ([x, y], [right, low]) = (box_.middle(), [box_.x + box_.w, box_.y + box_.h]);
    let beside = 18.0 + half;
    let first = |all: [f32; 3], least: f32, most: f32| {
        let fits = all.into_iter().find(|v| (least..=most).contains(v));
        fits.unwrap_or(all[0])
    };
    let mut across = [right + beside, box_.x - beside, right - beside];
    let mut down = [box_.y - 20.0, low + 20.0, box_.y + 20.0];
    if swap[0] {
        across.swap(0, 1);
    }
    if swap[1] {
        down.swap(0, 1);
    }
    let (end, floor) = (room.x + room.w, room.y + room.h);
    [
        [x, first(down, room.y + 8.0, floor - 7.0)],
        [first(across, room.x + half + 3.0, end - half - 3.0), y],
    ]
}

fn sizes(ui: &mut Ui, box_: Area, room: Area, size: [f64; 2], swap: [bool; 2]) {
    let [wide, high] = size.map(number);
    let half = ui.whole(&high) / 2.0;
    let [above, beside] = size_spots(box_, room, half, swap);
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

pub fn side_words(ways: [i8; 3], room: bool) -> String {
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

pub fn other_rooms(desk: &Desk, own: &[Place]) -> Vec<near::Room> {
    let mut rooms = near::rooms(desk.doc.kept());
    rooms.retain(|r| !own.contains(&r.place) && !desk.doc.is_hidden(&r.place));
    rooms
}

pub fn joins_with(rooms: &[near::Room], old: Limits, own: Limits) -> String {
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
    let joined = match desk.doc.chosen() {
        [one] if one.list == "rooms" => target(desk).map_or(String::new(), |t| {
            joins_with(&other_rooms(desk, &[*one]), old, t.limits)
        }),
        _ => String::new(),
    };
    joined + &breaks(desk)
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

pub fn side_title(side: &str, room: bool) -> String {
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

pub fn fit_way(plan: &mut Value, place: &Place, was: Limits, now: Limits) {
    let Some((axis, across)) = rows::opening(plan, place) else {
        return;
    };
    let Some(row) = rows::row(plan, place) else {
        return;
    };
    let Some(([wide, tall], _)) = near::way_size(place.list, row) else {
        return;
    };
    let names = ["from", "to"].map(|k| rows::word(row, k));
    let rooms = near::rooms(plan);
    let own = rooms.iter().filter(|r| names.contains(&r.name.as_str()));
    let (low, high) = own.fold((f64::NEG_INFINITY, f64::INFINITY), |(l, h), r| {
        (l.max(r.limits.0[axis]), h.min(r.limits.1[axis]))
    });
    let went = |i: usize| [now.0[i] - was.0[i], now.1[i] - was.1[i]];
    let moves = |by: f64| by.abs() > 1e-6;
    let Some(row) = rows::row_mut(plan, place) else {
        return;
    };
    let by = went(axis);
    let (from, to) = (across - wide / 2.0 + by[0], across + wide / 2.0 + by[1]);
    let (from, to) = (from.max(low), to.min(high));
    if by.into_iter().any(moves) && to - from >= 16.0 {
        size::set(row, "width", to - from);
        size::set(row, "across", f64::midpoint(from, to));
    }
    let mut by = went(1);
    if place.list == "windows" && moves(by[0]) {
        let sill = size::value(row, "sill", 72.0);
        by[0] = by[0].max(-sill);
        size::set(row, "sill", sill + by[0]);
    }
    if by.into_iter().any(moves) {
        size::set(row, "height", tall + by[1] - by[0]);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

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
            ([512.0, 0.0, 128.0], [640.0, 256.0, 384.0]),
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
            ([512.0, 72.0, 128.0], [640.0, 232.0, 384.0]),
            ([512.0, 100.0, 64.0], [640.0, 300.0, 700.0]),
        );
        assert_eq!(
            plan["windows"][0],
            json!({"from": "a", "to": "b", "width": 448, "across": 288, "sill": 100, "height": 200})
        );
    }

    #[test]
    fn an_opening_between_two_floors_keeps_its_height() {
        let row = json!({"from": "bunks", "to": "stores", "across": 4096, "width": 384, "height": 352, "step": 32});
        let mut plan = json!({
            "rooms": [
                {"name": "bunks", "min": [3136, 768, -2880], "max": [4416, 1280, -1600]},
                {"name": "stores", "min": [3136, 384, -5248], "max": [4672, 896, -3648]}
            ],
            "corridors": [row]
        });
        let place = Place::row("corridors", 0);
        let geometry = nxmap::geometry(&plan);
        let bodies = crate::live::bodies(&plan, &geometry);
        let body = bodies.iter().find(|b| b.place == place).unwrap();
        let was = (body.min, body.max);
        assert_eq!(was.1[1] - was.0[1], 736.0);
        fit_way(&mut plan, &place, was, was);
        assert_eq!(plan["corridors"][0], row);
        let mut now = was;
        now.0[0] -= 119.0;
        fit_way(&mut plan, &place, was, now);
        assert_eq!(plan["corridors"][0]["width"], json!(503));
        assert_eq!(plan["corridors"][0]["height"], json!(352));
        now = was;
        now.1[1] -= 32.0;
        fit_way(&mut plan, &place, was, now);
        assert_eq!(plan["corridors"][0]["height"], json!(320));
    }

    #[test]
    fn a_size_stands_where_the_view_has_room_for_it() {
        let room = area(0.0, 0.0, 400.0, 300.0);
        let spots = |box_| size_spots(box_, room, 15.0, [false; 2]);
        let free = area(100.0, 100.0, 100.0, 100.0);
        assert_eq!(spots(free), [[150.0, 80.0], [233.0, 150.0]]);
        let swapped = size_spots(free, room, 15.0, [true; 2]);
        assert_eq!(swapped, [[150.0, 220.0], [67.0, 150.0]]);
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
