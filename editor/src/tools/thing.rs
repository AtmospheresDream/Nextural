use super::{Hand, Space, magnet};
use crate::desk::{Desk, Tool};
use crate::keys;
use crate::look::{Tint, thin, view as colour};
use crate::plan::kinds::{self, Group, KINDS, Kind};
use crate::plan::size::Limits;
use crate::plan::{Place, class, rows};
use crate::ui::{Touch, Ui};
use crate::view::wire::tint;
use crate::view::{Flat, links::arrow, pick};
use crate::window::Button;
use serde_json::{Value, json};

const MOUNTED: f64 = 512.0;
const TURNS: f32 = 10.0;
const HIGH: f64 = 192.0;
const LEAST: f64 = 16.0;
const OFF: f64 = 24.0;

#[derive(Clone, Copy, Debug)]
struct Spot {
    at: [f64; 3],
    angle: f64,
}

#[derive(Default)]
pub struct Thing {
    on: bool,
    held: Option<Held>,
    over: Option<Spot>,
    last: Option<[f64; 3]>,
    had: usize,
}

struct Held {
    spot: Spot,
    from: [f32; 2],
    kind: Option<crate::desk::Kind>,
    corner: Option<[f64; 3]>,
}

pub fn kind(desk: &Desk) -> &'static Kind {
    let all = kinds::KINDS;
    all.get(desk.column.kind).unwrap_or(&all[0])
}

fn is_box(kind: &Kind) -> bool {
    kind.list == "triggers"
}

fn hangs(kind: &Kind) -> bool {
    kind.group == Group::Switches && kind.kind.starts_with("switch_") || kind.list == "exit"
}

const NONE: Limits = ([0.0; 3], [0.0; 3]);

fn size(kind: &Kind) -> Limits {
    let (half, high) = match kind.group {
        _ if is_box(kind) => return NONE,
        _ if hangs(kind) => (1.0, 32.0),
        Group::Enemies => (40.0, 160.0),
        _ => (24.0, 64.0),
    };
    ([-half, 0.0, -half], [half, high, half])
}

fn room_at(desk: &Desk, at: [f64; 3], axes: [usize; 2], near: f64) -> Option<([f64; 3], [f64; 3])> {
    let rooms = desk.live.shape.bodies.iter().filter(|b| {
        b.place.list == "rooms"
            && axes
                .iter()
                .all(|i| at[*i] >= b.min[*i] && at[*i] <= b.max[*i])
    });
    let other = 3 - axes[0] - axes[1];
    let far = |b: &&crate::live::Body| (b.min[other] - near).max(near - b.max[other]).max(0.0);
    rooms
        .min_by(|a, b| far(a).total_cmp(&far(b)))
        .map(|b| (b.min, b.max))
}

fn off_the_wall(at: f64, min: f64, max: f64, off: f64) -> f64 {
    if max - min < 2.0 * off {
        return f64::midpoint(min, max);
    }
    at.clamp(min + off, max - off)
}

fn floor(desk: &Desk, at: [f64; 3]) -> Option<f64> {
    let hit = pick::wall(&desk.live.shape, at, [0.0, -1.0, 0.0])?;
    (hit.normal[1] > 0.5).then_some(hit.at[1])
}

fn wall_behind(desk: &Desk, at: [f64; 3]) -> Option<f64> {
    let from = [at[0], at[1] + 128.0, at[2]];
    let ways = [
        ([0.0, 0.0, 1.0], 0.0),
        ([1.0, 0.0, 0.0], 90.0),
        ([0.0, 0.0, -1.0], 180.0),
        ([-1.0, 0.0, 0.0], 270.0),
    ];
    let hits = ways.iter().filter_map(|(ray, angle)| {
        let far = pick::wall(&desk.live.shape, from, *ray)?.far;
        (far <= MOUNTED).then_some((far, *angle))
    });
    hits.min_by(|a, b| a.0.total_cmp(&b.0)).map(|h| h.1)
}

fn seat(desk: &Desk, kind: &Kind, spot: Spot) -> [f64; 3] {
    let at = spot.at;
    if !hangs(kind) {
        return at;
    }
    let (sin, cos) = spot.angle.to_radians().sin_cos();
    let from = [at[0], at[1] + 128.0, at[2]];
    let hit = pick::wall(&desk.live.shape, from, [sin, 0.0, cos]);
    let wall = hit.filter(|h| h.far <= MOUNTED).map_or(from, |h| h.at);
    [wall[0], wall[1] - 32.0, wall[2]]
}

fn facing(normal: [f64; 3]) -> f64 {
    (-normal[0])
        .atan2(-normal[2])
        .to_degrees()
        .rem_euclid(360.0)
}

fn first_values(kind: &str) -> Option<Value> {
    Some(match kind {
        "timed_trig" => json!({"value": 60}),
        "trigsound" => json!({"wname": "switch_switch_3"}),
        "ambient" => json!({"wname": "ambhum", "rad": 700}),
        "ambientsound" => json!({"wname": "ambcave"}),
        "setbgm" => json!({"wname": "zortchboss"}),
        "makething" => json!({"wname": "food_burger", "value": 1}),
        "topfogwater" => json!({"alpha": 0.7, "wname": "water"}),
        _ => return None,
    })
}

pub fn put(desk: &mut Desk, kind: &'static Kind, at: [f64; 3], angle: f64) -> Option<Place> {
    let spot = json!(at.map(rows::number));
    let angle = rows::number(angle);
    if matches!(kind.list, "start" | "exit") {
        let words = if kind.list == "start" {
            "Move the player start"
        } else {
            "Move the exit"
        };
        desk.doc.change(words, |plan| {
            let old = plan.get(kind.list).filter(|r| r.get("at").is_some());
            let mut row = old.cloned().unwrap_or_else(|| json!({}));
            row["at"] = spot;
            row["angle"] = angle;
            plan[kind.list] = row;
        });
        return Some(Place::whole(kind.list));
    }
    let mut row = json!({"kind": kind.kind, "at": spot});
    if kind.kind.starts_with("jumpnode") {
        row["lift"] = json!(96);
    } else if angle != json!(0) {
        row["angle"] = angle;
    }
    let skill = kinds::from_level(desk.strip.level);
    if kind.list == "actors" && skill != 255 {
        row["skill"] = json!(skill);
    }
    add(desk, kind, row)
}

fn add(desk: &mut Desk, kind: &'static Kind, mut row: Value) -> Option<Place> {
    if let Some(set) = first_values(kind.kind) {
        row["set"] = set;
    }
    let words = format!("Add {}", kind.name.to_lowercase());
    desk.doc
        .change(&words, |plan| rows::add(plan, kind.list, row))
}

fn put_box(desk: &mut Desk, kind: &'static Kind, a: [f64; 3], b: [f64; 3]) -> Option<Place> {
    let min = [0, 1, 2].map(|i| rows::number(a[i].min(b[i])));
    let max = [0, 1, 2].map(|i| rows::number(a[i].max(b[i])));
    add(
        desk,
        kind,
        json!({"kind": kind.kind, "min": min, "max": max}),
    )
}

fn ink(kind: &Kind) -> Tint {
    let place = if matches!(kind.list, "start" | "exit") {
        Place::whole(kind.list)
    } else {
        Place::row(kind.list, 0)
    };
    tint(class(&place, &json!({"kind": kind.kind})))
}

impl Thing {
    fn spot(&self, view: &Flat, mouse: [f32; 2], desk: &Desk) -> Option<Spot> {
        let kind = kind(desk);
        let (a, b, _) = view.kind.axes();
        let other = 3 - a - b;
        let mut at = view.to_map(mouse);
        let near = self.near(desk);
        let (min, max) = room_at(desk, at, [a, b], near[other])?;
        at[other] = near[other].clamp(min[other], max[other]);
        at = magnet::put(desk, kind.list, at, size(kind), &[a, b], &[], &[]);
        for i in [a, b] {
            at[i] = at[i].clamp(min[i], max[i]);
        }
        if !is_box(kind) {
            for i in [a, b].into_iter().filter(|i| *i != 1) {
                at[i] = off_the_wall(at[i], min[i], max[i], OFF);
            }
        }
        if other == 1 {
            let from = [at[0], max[1] - 1.0, at[2]];
            at[1] = floor(desk, from).unwrap_or(min[1]);
        } else {
            at[other] = off_the_wall(near[other], min[other], max[other], 2.0 * OFF);
            if !is_box(kind) {
                let from = [at[0], at[1].max(min[1] + 1.0), at[2]];
                at[1] = floor(desk, from).unwrap_or(min[1]);
            }
        }
        let mut at = at.map(f64::round);
        if other == 1
            && let Some(plane) = desk.doc.plane
        {
            at[1] = plane[1];
        }
        Some(self.turned(desk, at))
    }

    fn turned(&self, desk: &Desk, at: [f64; 3]) -> Spot {
        let wall = hangs(kind(desk)).then(|| wall_behind(desk, at)).flatten();
        Spot {
            at,
            angle: wall.unwrap_or(desk.strip.angle),
        }
    }

    fn near(&self, desk: &Desk) -> [f64; 3] {
        let chosen = desk.doc.chosen().last();
        let main = chosen.and_then(|p| desk.live.shape.body(p));
        self.last
            .or_else(|| main.map(crate::live::Body::foot))
            .unwrap_or_default()
    }

    fn keep(&mut self, ui: &mut Ui, desk: &mut Desk, place: Option<Place>, at: [f64; 3]) {
        if let Some(place) = place {
            self.last = Some(at);
            desk.doc.choose(&[place]);
            desk.put = desk.doc.picks();
            let again = if matches!(place.list, "start" | "exit") {
                "moves it"
            } else {
                "puts down another one"
            };
            let words = format!("{}: click {again}. Esc ends.", desk.title(&place));
            desk.say(&words);
        }
        ui.again();
    }

    fn corners(&self, view: &Flat, mouse: [f32; 2], desk: &Desk) -> Option<[[f64; 3]; 2]> {
        let held = self.held.as_ref()?;
        let from = held.corner?;
        let (a, b, _) = view.kind.axes();
        let other = 3 - a - b;
        let mut to = view.to_map(mouse);
        to[other] = from[other];
        let to = magnet::put(desk, "triggers", to, NONE, &[a, b], &[], &[]);
        let mut out = [from, from];
        for i in [a, b] {
            out[1][i] = to[i];
        }
        let deep = if other == 1 { HIGH } else { HIGH / 2.0 };
        let (min, max) =
            room_at(desk, from, [a, b], self.near(desk)[other]).unwrap_or((from, from));
        if other == 1 {
            let y = desk.doc.plane.map_or(min[1], |p| p[1]);
            out[0][1] = y;
            out[1][1] = (y + deep).min(max[1].max(y + LEAST));
        } else {
            out[0][other] = held.spot.at[other] - deep;
            out[1][other] = held.spot.at[other] + deep;
        }
        let small = [a, b]
            .iter()
            .all(|i| (out[1][*i] - out[0][*i]).abs() < LEAST);
        if small {
            for i in [a, b] {
                let up = i == 1;
                out[0][i] = from[i] - if up { 0.0 } else { 128.0 };
                out[1][i] = from[i] + if up { HIGH } else { 128.0 };
            }
        }
        [a, b]
            .iter()
            .all(|i| (out[1][*i] - out[0][*i]).abs() >= LEAST)
            .then_some(out)
    }
}

impl Hand for Thing {
    fn tick(&mut self, ui: &mut Ui, desk: &mut Desk) {
        if !std::mem::replace(&mut self.on, true) {
            desk.column.tab = 0;
            let list = kind(desk).list;
            let there = matches!(list, "start" | "exit")
                && desk
                    .doc
                    .row(&Place::whole(list))
                    .is_some_and(|r| r.get("at").is_some());
            let enemy = KINDS.iter().position(|k| k.group == Group::Enemies);
            let same = self.had == desk.column.kind;
            if let Some(enemy) = enemy.filter(|_| there && same) {
                desk.column.kind = enemy;
            }
        }
        self.had = desk.column.kind;
        if desk.aims().is_none() && ui.key(keys::ESC).is_some() {
            if self.held.take().is_none() {
                desk.tool = Tool::Select;
            }
            ui.again();
        }
    }

    fn flat(&mut self, ui: &mut Ui, view: &Flat, touch: &Touch, desk: &mut Desk) {
        let kind = kind(desk);
        if touch.over || self.held.is_some() {
            self.over = self.spot(view, ui.mouse, desk);
        }
        if touch.press == Some(Button::Left) {
            let Some(spot) = self.over else {
                desk.say("Click inside a room.");
                return;
            };
            self.held = Some(Held {
                spot,
                from: ui.mouse,
                kind: Some(view.kind),
                corner: is_box(kind).then_some(spot.at),
            });
        }
        let here = |h: &&mut Held| h.kind == Some(view.kind);
        if let Some(held) = self.held.as_mut().filter(here)
            && touch.held == Some(Button::Left)
            && held.corner.is_none()
        {
            let [dx, dy] = [0, 1].map(|i| ui.mouse[i] - held.from[i]);
            if view.kind == crate::desk::Kind::Top && dx.hypot(dy) > TURNS && !hangs(kind) {
                let step = if keys::shift(ui.mods) { 1.0 } else { 15.0 };
                let angle = f64::from(-dx).atan2(f64::from(-dy)).to_degrees();
                held.spot.angle = ((angle / step).round() * step).rem_euclid(360.0);
            }
            self.over = Some(held.spot);
        }
        if touch.drop == Some(Button::Left) && self.held.is_some() {
            let corners = self.corners(view, ui.mouse, desk);
            let Some(held) = self.held.take() else {
                return;
            };
            let place = match (held.corner, corners) {
                (Some(_), Some([a, b])) => put_box(desk, kind, a, b),
                (Some(_), None) => None,
                _ => put(desk, kind, held.spot.at, held.spot.angle),
            };
            self.keep(ui, desk, place, held.spot.at);
        }
    }

    fn flat_over(&mut self, ui: &mut Ui, view: &Flat, desk: &mut Desk) {
        let Some(spot) = self.over else {
            return;
        };
        let kind = kind(desk);
        let ink = ink(kind);
        ui.paint.clip(view.area);
        if is_box(kind) && self.held.is_some() {
            if self
                .held
                .as_ref()
                .is_some_and(|h| h.kind == Some(view.kind))
                && let Some([a, b]) = self.corners(view, ui.mouse, desk)
            {
                let min = [0, 1, 2].map(|i| a[i].min(b[i]));
                let max = [0, 1, 2].map(|i| a[i].max(b[i]));
                let box_ = view.box_of(min, max);
                ui.paint.fill(box_, thin(ink, 40));
                ui.paint.ring(box_, 2.0, colour::CHOSEN);
                let (x, y, _) = view.kind.axes();
                let words = format!("{:.0} x {:.0}", max[x] - min[x], max[y] - min[y]);
                ui.tag(
                    [box_.x + box_.w / 2.0, box_.y - 12.0],
                    &words,
                    colour::CHOSEN,
                );
            }
        } else if self.last == Some(spot.at) && self.held.is_none() {
            ui.paint.unclip();
            return;
        } else if ui.over(view.area) || self.held.is_some() {
            let half = if kind.group == Group::Enemies {
                40.0
            } else {
                24.0
            };
            let high = if kind.group == Group::Enemies {
                160.0
            } else {
                64.0
            };
            let seat = seat(desk, kind, spot);
            let min = [seat[0] - half, seat[1], seat[2] - half];
            let max = [seat[0] + half, seat[1] + high, seat[2] + half];
            let box_ = view.box_of(min, max);
            ui.paint.fill(box_, thin(ink, 60));
            ui.paint.ring(box_, 1.5, ink);
            if !is_box(kind) {
                let (sin, cos) = spot.angle.to_radians().sin_cos();
                let middle = [seat[0], seat[1] + high / 2.0, seat[2]];
                let long = (f64::from(34.0_f32) / view.place.zoom).max(half * 2.0);
                let to = [middle[0] - sin * long, middle[1], middle[2] - cos * long];
                arrow(ui, view.to_view(middle), view.to_view(to), 1.5, ink);
            }
            if ui.over(view.area) && !is_box(kind) {
                let at = [box_.x + box_.w / 2.0, box_.y + box_.h + 13.0];
                ui.tag(at, kind.name, ink);
            }
        }
        ui.paint.unclip();
    }

    fn space(&mut self, ui: &mut Ui, view: &Space, touch: &Touch, desk: &mut Desk) {
        if !touch.over {
            return;
        }
        let kind = kind(desk);
        let hit = pick::wall(&desk.live.shape, view.eye.at, view.ray(ui.mouse));
        self.over = hit.and_then(|hit| {
            let snap =
                |v, axes: &[usize]| magnet::put(desk, kind.list, v, size(kind), axes, &[], &[]);
            if hit.normal[1] > 0.5 {
                return Some(self.turned(desk, snap(hit.at, &[0, 2]).map(f64::round)));
            }
            let out = if hangs(kind) { OFF } else { 64.0 };
            let at = [0, 1, 2].map(|i| hit.at[i] + hit.normal[i] * out);
            let low = floor(desk, at)?;
            let free = [0, 2].into_iter().filter(|i| hit.normal[*i].abs() < 0.5);
            let at = snap([at[0], low, at[2]], &free.collect::<Vec<usize>>());
            let mut spot = self.turned(desk, at.map(f64::round));
            if hit.normal[1].abs() < 0.5 {
                spot.angle = if hangs(kind) {
                    facing(hit.normal)
                } else {
                    spot.angle
                };
            }
            Some(spot)
        });
        if touch.press == Some(Button::Left) {
            let Some(spot) = self.over else {
                desk.say("Click a floor.");
                return;
            };
            let place = if is_box(kind) {
                let at = spot.at;
                let a = [at[0] - 128.0, at[1], at[2] - 128.0];
                let b = [at[0] + 128.0, at[1] + HIGH, at[2] + 128.0];
                put_box(desk, kind, a, b)
            } else {
                put(desk, kind, spot.at, spot.angle)
            };
            self.keep(ui, desk, place, spot.at);
        }
    }

    fn space_over(&mut self, ui: &mut Ui, view: &Space, desk: &mut Desk) {
        let Some(spot) = self.over.filter(|_| ui.over(view.area)) else {
            return;
        };
        if self.last == Some(spot.at) {
            return;
        }
        let kind = kind(desk);
        let seat = seat(desk, kind, spot);
        let ink = ink(kind);
        ui.paint.clip(view.area);
        let (half, high) = if is_box(kind) {
            (128.0, HIGH)
        } else if kind.group == Group::Enemies {
            (40.0, 160.0)
        } else {
            (24.0, 64.0)
        };
        let at = |x: f64, y: f64, z: f64| {
            let [a, b, c] = seat;
            view.to_view([a + x * half, b + y * high, c + z * half])
        };
        let ring = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        for i in 0..4 {
            let ((x, z), (u, w)) = (ring[i], ring[(i + 1) % 4]);
            let lines = [
                (at(x, 0.0, z), at(u, 0.0, w)),
                (at(x, 1.0, z), at(u, 1.0, w)),
                (at(x, 0.0, z), at(x, 1.0, z)),
            ];
            for (from, to) in lines {
                if let (Some(from), Some(to)) = (from, to) {
                    ui.paint.line(from, to, 1.5, ink);
                }
            }
        }
        let (sin, cos) = spot.angle.to_radians().sin_cos();
        if !is_box(kind)
            && let (Some(from), Some(to)) = (at(0.0, 0.5, 0.0), at(-sin * 2.5, 0.5, -cos * 2.5))
        {
            arrow(ui, from, to, 1.5, ink);
        }
        ui.paint.unclip();
    }

    fn drop(&mut self, desk: &mut Desk) {
        *self = Thing {
            last: self.last,
            had: self.had,
            ..Thing::default()
        };
        desk.say("");
    }
}

pub fn take(desk: &mut Desk, at: usize) {
    desk.column.kind = at;
    if let Some(kind) = kinds::KINDS.get(at) {
        let how = if is_box(kind) {
            "A drag draws it, a click puts one down."
        } else if hangs(kind) {
            "Click close to a wall."
        } else {
            "Click puts it down, a drag turns it."
        };
        let says = kind.says.trim_end_matches('.');
        desk.say(&format!("{says}. {how}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thing_on_the_wall_moves_into_the_room() {
        assert_eq!(off_the_wall(-512.0, -512.0, 512.0, OFF), -488.0);
        assert_eq!(off_the_wall(512.0, -512.0, 512.0, OFF), 488.0);
        assert_eq!(off_the_wall(64.0, -512.0, 512.0, OFF), 64.0);
        assert_eq!(off_the_wall(0.0, 0.0, 32.0, OFF), 16.0);
        assert_eq!(off_the_wall(900.0, 0.0, 64.0, 2.0 * OFF), 32.0);
    }
}
