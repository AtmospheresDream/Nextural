use super::draw::{Draw, room_at};
use super::light::{BELOW, Light};
use super::{Hand, Space, draft, grips, magnet};
use crate::commands::Do;
use crate::desk::{Desk, Kind};
use crate::keys;
use crate::look::{thin, view as colour};
use crate::plan::near::{self, Link, Way};
use crate::plan::size::{self, Limits};
use crate::plan::{rows, size::list};
use crate::ui::{Touch, Ui};
use crate::view::Flat;
use crate::window::{Button, Shape};
use serde_json::{Value, json};
use std::collections::HashMap;

const BOX: usize = 0;
const CORNERS: usize = 1;
const ROUND: usize = 2;
const TUNNEL: usize = 3;
const PIT: usize = 4;
const CLOSES: f32 = 8.0;
const NONE: Limits = ([0.0; 3], [0.0; 3]);

pub const NOT_HERE: &str = "Draw on the plan. 3D only shows it.";

struct Offer {
    name: String,
    link: Link,
    on: bool,
}

#[derive(Default)]
pub struct Room {
    draw: Draw,
    offers: Vec<Offer>,
    wanted: HashMap<String, bool>,
    last: Option<String>,
    path: Vec<[f64; 3]>,
    aim: Option<(Kind, [f64; 3])>,
    seen: Option<Value>,
    lit: bool,
}

fn lamp(desk: &Desk, row: &Value, (min, max): Limits) -> Option<Value> {
    let middle = size::middle((min, max));
    if let Some(corners) = size::corners(row) {
        let mut inside = false;
        for (i, a) in corners.iter().enumerate() {
            let b = corners[(i + 1) % corners.len()];
            let across = (a[1] > middle[2]) != (b[1] > middle[2]);
            if across && middle[0] < a[0] + (b[0] - a[0]) * (middle[2] - a[1]) / (b[1] - a[1]) {
                inside = !inside;
            }
        }
        if !inside {
            return None;
        }
    }
    let game = size::fades_evenly(desk.doc.kept());
    let (high, reach) = if game {
        size::room_light((min, max))
    } else {
        let wide = (max[0] - min[0]).max(max[2] - min[2]);
        let reach = (((wide * 1.25).max(2.5 * (max[1] - min[1])) / 64.0).ceil() * 64.0)
            .clamp(512.0, 4096.0);
        let high = (max[1] - BELOW).max(f64::midpoint(min[1], max[1]));
        (high, reach)
    };
    let at = [middle[0].round(), high, middle[2].round()];
    let mut lamp = Light::row(desk, at, reach);
    if game {
        lamp["power"] = rows::number(size::value(&lamp, "power", 1.0) * size::ROOM_POWER);
    }
    Some(lamp)
}

fn name(desk: &Desk) -> String {
    let rooms = near::rooms(desk.doc.kept());
    let taken = |name: &str| rooms.iter().any(|r| r.name == name);
    (rooms.len() + 1..)
        .map(|n| format!("room {n}"))
        .find(|n| !taken(n))
        .unwrap_or_default()
}

impl Room {
    fn row(desk: &Desk, limits: Limits) -> (&'static str, Value) {
        let (min, max) = limits;
        match desk.strip.room {
            ROUND => {
                let sides = desk.strip.corners.clamp(3.0, 32.0) as usize;
                let ring = size::ring(limits, sides);
                let ring: Value = ring.iter().map(|c| list(c)).collect();
                let row = json!({
                    "name": name(desk),
                    "corners": ring,
                    "bottom": rows::number(min[1]),
                    "top": rows::number(max[1]),
                });
                ("rooms", row)
            }
            PIT => ("pits", json!({"min": list(&min), "max": list(&max)})),
            _ => (
                "rooms",
                json!({"name": name(desk), "min": list(&min), "max": list(&max)}),
            ),
        }
    }

    fn offer(&mut self, desk: &mut Desk) {
        if let Some(name) = desk.draft.turns.take() {
            let on = self.offers.iter().any(|o| o.on && o.name == name);
            self.wanted.insert(name, !on);
            self.seen = None;
        }
        let lit = desk.strip.lit;
        if self.seen.as_ref() == draft::row(desk) && self.lit == lit && !desk.draft.more.is_empty()
        {
            return;
        }
        self.lit = lit;
        self.seen = draft::row(desk).cloned();
        self.offers.clear();
        let own = draft::limits(desk).filter(|_| draft::list(desk) == Some("rooms"));
        if let Some(own) = own {
            let plan = desk.doc.kept().clone();
            let rooms = near::rooms(&plan);
            let title = draft::row(desk).map(|r| rows::word(r, "name").to_owned());
            let new = near::Room {
                place: rows::next(&plan, "rooms"),
                name: title.unwrap_or_default(),
                limits: own,
            };
            let mut near = near::neighbours(&rooms, own);
            near.retain(|g| !desk.doc.is_hidden(&g.room.place));
            let mine = |g: &near::Gap| Some(&g.room.name) == self.last.as_ref();
            near.sort_by(|a, b| {
                let nearer = a.walk(own).total_cmp(&b.walk(own));
                nearer.then(mine(b).cmp(&mine(a)))
            });
            for gap in near {
                let door = near::link(
                    &plan,
                    &gap.room,
                    &new,
                    None,
                    Way::Door,
                    desk.script.code.sent(),
                );
                if let Some(link) = door.filter(|l| clear(&rooms, l)) {
                    let name = gap.room.name;
                    let on = *self.wanted.get(&name).unwrap_or(&self.offers.is_empty());
                    self.offers.push(Offer { name, link, on });
                }
            }
        }
        let doors = self.offers.iter().map(|o| (o.name.clone(), o.on));
        desk.draft.doors = doors.collect();
        let on = self.offers.iter().filter(|o| o.on);
        desk.draft.more = on.map(|o| (o.link.list, o.link.row.clone())).collect();
        let light = draft::row(desk).zip(own).filter(|_| lit);
        if let Some(light) = light.and_then(|(row, own)| lamp(desk, row, own)) {
            desk.draft.more.push(("lights", light));
        }
    }

    fn toggles(&mut self, ui: &Ui, view: &Flat, touch: &Touch) -> bool {
        if touch.press != Some(Button::Left) {
            return false;
        }
        let hit = self
            .offers
            .iter_mut()
            .find(|o| view.box_of(o.link.limits.0, o.link.limits.1).has(ui.mouse));
        if let Some(offer) = hit {
            self.wanted.insert(offer.name.clone(), !offer.on);
            self.seen = None;
            return true;
        }
        false
    }

    fn aims(&self, ui: &Ui, view: &Flat, desk: &Desk) -> [f64; 3] {
        let tunnel = desk.strip.room == TUNNEL;
        let (a, b, _) = view.kind.axes();
        let mut p = view.to_map(ui.mouse);
        let last = self.path.last().copied();
        let floor = || room_at(desk, p, &[a, b]).map(|r| r.limits.0);
        let usual = last.or_else(floor).unwrap_or_default();
        let deep = 3 - a - b;
        p[deep] = usual[deep];
        if deep == 1
            && last.is_none()
            && let Some(at) = desk.doc.plane
        {
            p[1] = at[1];
        }
        let list = if tunnel { "tunnels" } else { "rooms" };
        p = magnet::put(desk, list, p, NONE, &[a, b], &self.path, &[]);
        let first = self.path.first().map(|f| view.to_view(*f));
        if first.is_some_and(|f| (0..2).all(|i| (f[i] - ui.mouse[i]).abs() <= CLOSES)) {
            magnet::clear(desk);
            p = self.path[0];
        }
        p
    }

    fn click(&mut self, ui: &mut Ui, view: &Flat, desk: &mut Desk) {
        let tunnel = desk.strip.room == TUNNEL;
        if !tunnel && view.kind != Kind::Top {
            desk.say("Click the corners in Top.");
            return;
        }
        if draft::is_on(desk) {
            self.path = draft::row(desk)
                .map(|r| grips::spots("", r))
                .unwrap_or_default();
            if self.path.is_empty() {
                draft::keep(desk);
                self.clears();
            }
        }
        let p = self.aims(ui, view, desk);
        if self.path.len() > 2 && self.path.first() == Some(&p) && !tunnel {
            draft::keep(desk);
            self.clears();
            return;
        }
        if self.path.contains(&p) {
            return;
        }
        self.path.push(p);
        self.trace(desk);
        ui.again();
    }

    fn trace(&mut self, desk: &mut Desk) {
        let tunnel = desk.strip.room == TUNNEL;
        if self.path.len() < if tunnel { 2 } else { 3 } {
            desk.say(if tunnel {
                "Click the next point of the way."
            } else {
                "Click the next corner."
            });
            return;
        }
        if tunnel {
            let points: Value = self.path.iter().map(|p| list(p)).collect();
            let old = draft::row(desk);
            let of = |key: &str| old.map_or(256.0, |r| size::value(r, key, 256.0));
            let row = json!({
                "points": points,
                "width": rows::number(of("width")),
                "height": rows::number(of("height")),
            });
            draft::begin(desk, "tunnels", row);
        } else {
            let corners: Value = self.path.iter().map(|p| list(&[p[0], p[2]])).collect();
            let floor = self.path[0][1];
            let old = draft::row(desk).cloned();
            let mut row = old.unwrap_or_else(|| {
                json!({
                    "name": name(desk),
                    "bottom": rows::number(floor),
                    "top": rows::number(floor + 384.0),
                })
            });
            row["corners"] = corners;
            draft::begin(desk, "rooms", row);
        }
        desk.say("Click the next one, or Enter keeps it, Esc drops it.");
    }

    fn clears(&mut self) {
        self.path.clear();
        self.wanted.clear();
        self.offers.clear();
        self.seen = None;
        self.draw.stop();
    }
}

pub fn cut(desk: &mut Desk, limits: Limits) {
    let (list, row) = Room::row(desk, limits);
    draft::begin(desk, list, row);
    Room::default().offer(desk);
    draft::keep(desk);
}

pub fn hangs(desk: &mut Desk, limits: Limits) {
    if let Some(row) = lamp(desk, &json!({}), limits) {
        let made = desk
            .doc
            .change("New light", |plan| rows::add(plan, "lights", row));
        desk.doc.choose(made.as_slice());
    }
}

fn clear(rooms: &[near::Room], link: &Link) -> bool {
    let (min, max) = link.limits;
    let names = ["from", "to"].map(|k| rows::word(&link.row, k));
    let hits = |r: &&near::Room| {
        !names.contains(&r.name.as_str())
            && (0..3).all(|i| r.limits.0[i] < max[i] && r.limits.1[i] > min[i])
    };
    !rooms.iter().any(|r| hits(&r))
}

impl Hand for Room {
    fn tick(&mut self, ui: &mut Ui, desk: &mut Desk) {
        self.draw.remember(desk);
        if !self.path.is_empty() && !draft::is_on(desk) && ui.key(keys::ESC).is_some() {
            self.clears();
            desk.say("");
        }
        if let [one] = desk.doc.chosen()
            && one.list == "rooms"
        {
            self.last = desk.doc.row(one).map(|r| rows::word(r, "name").to_owned());
        }
        if draft::is_on(desk) {
            self.offer(desk);
        } else if self.seen.is_some() {
            self.clears();
        }
    }

    fn flat(&mut self, ui: &mut Ui, view: &Flat, touch: &Touch, desk: &mut Desk) {
        if draft::is_on(desk) && !self.draw.is_on() && self.toggles(ui, view, touch) {
            ui.again();
            return;
        }
        if matches!(desk.strip.room, CORNERS | TUNNEL) {
            ui.cursor = Shape::Cross;
            if draft::is_on(desk) {
                self.path = draft::row(desk)
                    .map(|r| grips::spots("", r))
                    .unwrap_or_default();
            }
            let can = view.kind == Kind::Top || desk.strip.room == TUNNEL;
            if touch.over && can && touch.held.is_none() {
                self.aim = Some((view.kind, self.aims(ui, view, desk)));
            } else if self.aim.is_some_and(|a| a.0 == view.kind) {
                self.aim = None;
            }
            if touch.click {
                self.click(ui, view, desk);
            }
            return;
        }
        let list = if desk.strip.room == PIT {
            "pits"
        } else {
            "rooms"
        };
        let version = desk.doc.version();
        let drawn = self.draw.flat(ui, view, touch, desk, list);
        if desk.doc.version() != version {
            self.wanted.clear();
        }
        if let Some(drawn) = drawn {
            let (list, mut row) = Room::row(desk, drawn.limits);
            if let Some(old) = draft::row(desk).filter(|_| desk.strip.room == BOX) {
                let name = rows::word(old, "name");
                if !name.is_empty() {
                    row["name"] = json!(name);
                }
            }
            draft::begin(desk, list, row);
            let rooms = near::rooms(desk.doc.kept());
            let near = near::gaps(&rooms, drawn.limits);
            let rock: Vec<&str> = near
                .iter()
                .filter(|g| g.far == near::ROCK)
                .map(|g| g.room.name.as_str())
                .collect();
            let joined = near::joined(&rooms, drawn.limits);
            desk.say(&match (list, joined.as_slice(), rock.as_slice()) {
                ("pits", ..) | (_, [], []) => "Let go: it stays. Esc drops it.".into(),
                (_, [], rock) => {
                    let all = rock.join(" and to ");
                    format!("Let go: it stays, with a door. 128 of rock to {all}.")
                }
                (_, all, _) => format!("Touches {}, becomes one room.", all.join(" and ")),
            });
        }
    }

    fn flat_over(&mut self, ui: &mut Ui, view: &Flat, desk: &mut Desk) {
        ui.paint.clip(view.area);
        if draft::is_on(desk) {
            for offer in &self.offers {
                let limits = offer.link.limits;
                let box_ = view.box_of(limits.0, limits.1).cross(&view.area);
                if box_.w < 3.0 || box_.h < 3.0 {
                    continue;
                }
                let part = if offer.on { 80 } else { 22 };
                ui.paint.fill(box_, thin(colour::DOOR, part));
                if !offer.on {
                    grips::ghost(ui, view, limits, thin(colour::DOOR, 170));
                }
                let [x, y] = [box_.middle()[0], box_.y - 10.0];
                let words = match (offer.on, offer.link.kind) {
                    (true, Way::Opening) => "Steps",
                    (true, Way::Balcony) => "Balcony",
                    (true, _) => "Door",
                    _ => "Door here?",
                };
                ui.tag([x, y], words, colour::DOOR);
            }
        }
        let clicks = matches!(desk.strip.room, CORNERS | TUNNEL);
        let free = ui.over(view.area) && !grips::flat_hot(ui, view, desk);
        let aim = self.aim.filter(|a| clicks && free && a.0 == view.kind);
        let aim = aim.map(|a| view.to_view(a.1));
        if !self.path.is_empty() && clicks {
            let path = match draft::row(desk) {
                Some(row) => grips::spots("", row),
                None => self.path.clone(),
            };
            let spots: Vec<[f32; 2]> = path.iter().map(|p| view.to_view(*p)).collect();
            if !draft::is_on(desk) {
                for pair in spots.windows(2) {
                    ui.paint.line(pair[0], pair[1], 2.0, colour::CHOSEN);
                }
                for p in &spots {
                    ui.grip(*p, false);
                }
            }
            if let Some((last, aim)) = spots.last().zip(aim) {
                let tint = thin(colour::CHOSEN, 130);
                ui.paint.line(*last, aim, 1.0, tint);
            }
        }
        if let Some([x, y]) = aim {
            let dot = crate::paint::area(x.round() - 2.0, y.round() - 2.0, 5.0, 5.0);
            ui.paint.fill(dot, colour::CHOSEN);
        }
        ui.paint.unclip();
    }

    fn space(&mut self, ui: &mut Ui, _: &Space, touch: &Touch, desk: &mut Desk) {
        let far = (0..2).any(|i| (ui.mouse[i] - touch.from[i]).abs() > 3.0);
        if touch.drop == Some(Button::Left) && far {
            desk.say(NOT_HERE);
        }
    }

    fn order(&mut self, id: Do, _: &mut Ui, desk: &mut Desk) -> bool {
        if id == Do::Undo && !self.path.is_empty() {
            self.path.pop();
            draft::drop(desk);
            self.seen = None;
            if !self.path.is_empty() {
                self.trace(desk);
            }
            return true;
        }
        false
    }

    fn drop(&mut self, desk: &mut Desk) {
        draft::keep(desk);
        self.clears();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_high_ceiling_gets_a_longer_reach() {
        let desk = Desk::default();
        let radius = |height| {
            let limits = ([0.; 3], [1024., height, 896.]);
            lamp(&desk, &json!({}), limits).map(|row| row["radius"].clone())
        };
        assert_eq!(radius(384.), Some(json!(1280)));
        assert_eq!(radius(704.), Some(json!(1792)));
    }
}
