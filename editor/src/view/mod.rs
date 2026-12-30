pub mod about;
pub mod assets;
pub mod light;
pub mod links;
pub mod models;
pub mod names;
pub mod pick;
pub mod scene;
pub mod skins;
pub mod sky;
pub mod visibility;
pub mod walk;
pub mod wire;

use crate::desk::{Desk, Kind};
use crate::live::{Body, Shape};
use crate::paint::{Area, stage::Port};
use crate::parts::flat;
use crate::parts::space::Shared as Eye;
use crate::plan::{Class, Place};

#[derive(Clone, Copy)]
pub struct Flat {
    pub kind: Kind,
    pub area: Area,
    pub place: flat::Place,
    pub port: Option<Port>,
}

impl Flat {
    pub fn to_view(&self, p: [f64; 3]) -> [f32; 2] {
        self.place.to_view(self.kind, self.area, p)
    }

    pub fn to_map(&self, p: [f32; 2]) -> [f64; 3] {
        self.place.to_map(self.kind, self.area, p)
    }

    pub fn box_of(&self, min: [f64; 3], max: [f64; 3]) -> Area {
        let (p, q) = (self.to_view(min), self.to_view(max));
        let (x, y) = (p[0].min(q[0]), p[1].min(q[1]));
        crate::paint::area(x, y, (p[0] - q[0]).abs(), (p[1] - q[1]).abs())
    }
}

pub type Limits = ([f64; 3], [f64; 3]);

pub fn around<'a>(bodies: impl Iterator<Item = &'a Body>) -> Option<Limits> {
    bodies
        .map(|b| (b.min, b.max))
        .reduce(|(min, max), (low, high)| {
            (
                [0, 1, 2].map(|i| min[i].min(low[i])),
                [0, 1, 2].map(|i| max[i].max(high[i])),
            )
        })
}

pub fn room_at(shape: &Shape, at: [f64; 3]) -> Option<&Body> {
    room_among(shape.bodies.iter().filter(|b| b.class == Class::Room), at)
}

pub fn room_among<'a>(rooms: impl Iterator<Item = &'a Body>, at: [f64; 3]) -> Option<&'a Body> {
    let holds = |b: &&Body| (0..3).all(|i| at[i] >= b.min[i] - 1.0 && at[i] <= b.max[i] + 1.0);
    let size = |b: &&Body| (0..3).map(|i| b.max[i] - b.min[i]).product::<f64>();
    rooms
        .filter(holds)
        .min_by(|a, b| size(a).total_cmp(&size(b)))
}

pub fn is_near(limits: Option<Limits>, kind: Kind, body: &Body) -> bool {
    let (Some((min, max)), Kind::Front | Kind::Side) = (limits, kind) else {
        return true;
    };
    let (a, b, _) = kind.axes();
    let deep = 3 - a - b;
    let over = body.max[deep].min(max[deep]) - body.min[deep].max(min[deep]);
    over >= if body.class == Class::Room { 1.0 } else { -1.0 }
}

pub fn limits(shape: &Shape, places: &[Place]) -> Option<Limits> {
    let own = |b: &&Body| places.contains(&b.place);
    around(shape.bodies.iter().filter(own))
}

pub fn fit(desk: &mut Desk, (min, max): Limits, close: bool) {
    let middle = [0, 1, 2].map(|i| f64::midpoint(min[i], max[i]));
    for kind in [Kind::Top, Kind::Front, Kind::Side] {
        let [w, h] = desk.flat.sizes[kind as usize];
        let (a, b, _) = kind.axes();
        let place = &mut desk.flat.places[kind as usize];
        place.at = middle;
        let long = [(a, w), (b, h)].map(|(i, room)| f64::from(room) / (max[i] - min[i]).max(1.0));
        let whole = long[0].min(long[1]) * 0.8;
        place.zoom = if close {
            place
                .zoom
                .clamp((whole * 0.5).min(0.5), whole.max(0.002))
                .min(4.0)
        } else {
            whole
        }
        .clamp(0.002, 32.0);
    }
    if let Some(kind) = desk.flat.zoom_kind {
        desk.status.zoom = format!("Zoom {:.2}", desk.flat.places[kind as usize].zoom);
    }
}

fn way_out(from: [f64; 3], way: [f64; 3], (min, max): Limits) -> f64 {
    let sides = (0..3).filter(|i| way[*i].abs() > 1e-6);
    sides
        .map(|i| (if way[i] > 0.0 { max[i] } else { min[i] } - from[i]) / way[i])
        .fold(f64::INFINITY, f64::min)
}

pub fn look_at(desk: &mut Desk, limits: Limits, inside: bool) {
    look_from(desk, limits, inside, (&[], None));
}

const PLENTY: f64 = 320.0;
const LEVEL: f64 = -8.0;

fn ways(eye: Eye, front: Option<[f64; 3]>) -> Vec<Eye> {
    let to = |yaw: f64, pitch: f64| Eye { yaw, pitch, ..eye };
    if let Some([x, _, z]) = front {
        let yaw = (-x).atan2(z).to_degrees();
        return [0.0, 30.0, -30.0, 60.0, -60.0]
            .map(|by| to((yaw + by).rem_euclid(360.0), LEVEL))
            .into();
    }
    let turned = |yaw: f64| ((yaw - eye.yaw + 180.0).rem_euclid(360.0) - 180.0).abs();
    let mut yaws: Vec<f64> = (0..8).map(|i| f64::from(i) * 45.0).collect();
    yaws.sort_by(|a, b| turned(*a).total_cmp(&turned(*b)));
    let level = eye.pitch.clamp(LEVEL, -LEVEL);
    let all = yaws
        .iter()
        .flat_map(|yaw| [to(*yaw, eye.pitch), to(*yaw, level)]);
    [eye, to(eye.yaw, level)].into_iter().chain(all).collect()
}

fn look_from(
    desk: &mut Desk,
    (min, max): Limits,
    inside: bool,
    (own, front): (&[Place], Option<[f64; 3]>),
) {
    let middle = [0, 1, 2].map(|i| f64::midpoint(min[i], max[i]));
    let size = [0, 1, 2].map(|i| max[i] - min[i]);
    let want = (size.iter().map(|v| v * v).sum::<f64>().sqrt() * 1.1).max(192.0);
    let shape = desk.live.shape.clone();
    let out = front.map_or(0.0, |_| size[0].max(size[2]) / 2.0 + 2.0);
    let from = [0, 1, 2].map(|i| middle[i] + front.map_or(0.0, |f| f[i] * out));
    let mut best: Option<(f64, f64, Eye)> = None;
    for eye in ways(desk.space, front) {
        let back = eye.ahead().map(|v| -v);
        let need = if inside {
            want.min((way_out(middle, back, (min, max)) - 24.0).max(0.0))
        } else {
            want
        };
        let far = need.min(pick::free(&shape, own, from, back) - 24.0);
        if best.is_none_or(|b| far > b.0) {
            best = Some((far, need, eye));
        }
        if far >= (need * 0.6).min(PLENTY) {
            break;
        }
    }
    let Some((far, need, eye)) = best else {
        return;
    };
    let (far, eye) = if far > 48.0 {
        (far, eye)
    } else {
        (need, desk.space)
    };
    let back = eye.ahead().map(|v| -v);
    desk.space = eye;
    desk.space.at = [0, 1, 2].map(|i| from[i] + back[i] * far);
}

pub fn look_at_side(desk: &mut Desk, (min, max): Limits, front: [f64; 3]) {
    let size = [0, 1, 2].map(|i| max[i] - min[i]);
    let want = (size.iter().map(|v| v * v).sum::<f64>().sqrt() * 0.8).max(192.0);
    let from = [0, 1, 2].map(|i| f64::midpoint(min[i], max[i]) + front[i] * 4.0);
    let eyes = if front[1].abs() > 0.5 {
        let to = |by: f64| Eye {
            yaw: (desk.space.yaw + by).rem_euclid(360.0),
            pitch: -50.0 * front[1].signum(),
            ..desk.space
        };
        [0.0, 90.0, 180.0, 270.0].map(to).into()
    } else {
        ways(desk.space, Some(front))
    };
    let shape = desk.live.shape.clone();
    let mut best: Option<(f64, Eye)> = None;
    for eye in eyes {
        let back = eye.ahead().map(|v| -v);
        let far = want.min(pick::free(&shape, &[], from, back) - 24.0);
        if best.is_none_or(|b| far > b.0 + 32.0) {
            best = Some((far, eye));
        }
    }
    if let Some((far, eye)) = best {
        let ahead = eye.ahead();
        desk.space = eye;
        desk.space.at = [0, 1, 2].map(|i| from[i] - ahead[i] * far.max(48.0));
    }
}

pub fn shown(desk: &Desk) -> crate::desk::Shown {
    let mut shown = desk.shown;
    shown.clean_lights = desk.theme != crate::look::Theme::Classic;
    shown.lamp_marks |= !shown.clean_lights || desk.tool == crate::desk::Tool::Light;
    shown.triggers |= desk.tool == crate::desk::Tool::Connect
        || matches!(desk.aims(), Some(crate::desk::Want::Thing))
        || desk.tool == crate::desk::Tool::Thing
            && crate::tools::thing::kind(desk).list == "triggers"
        || desk.doc.chosen().iter().any(|p| {
            desk.doc
                .row(p)
                .is_some_and(|row| crate::plan::class(p, row) == Class::Trigger)
        });
    shown
}

pub fn go(desk: &mut Desk, places: &[Place]) -> bool {
    let shape = desk.live.shape.clone();
    let Some(limits) = limits(&shape, places) else {
        return false;
    };
    for body in places.iter().filter_map(|p| shape.body(p)) {
        if body.class != Class::Trigger {
            desk.shown.uncover(body.class);
        }
    }
    fit(desk, limits, true);
    let inside = places.iter().all(|p| p.list == "rooms");
    let front = match places {
        [one] => shape.body(one).and_then(|b| b.stand.as_ref()),
        _ => None,
    };
    let front = front.filter(|s| s.hung).map(|s| s.front);
    look_from(desk, limits, inside, (places, front));
    true
}

pub fn go_to(desk: &mut Desk, at: [f64; 3]) {
    let limits = (at.map(|v| v - 128.0), at.map(|v| v + 128.0));
    fit(desk, limits, true);
    look_at(desk, limits, false);
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::live;
    use serde_json::json;
    use std::sync::Arc;

    fn desk() -> Desk {
        let plan = json!({
            "rooms": [
                {"name": "a", "min": [-512, 0, -512], "max": [512, 384, 512]},
                {"name": "b", "min": [640, 0, -512], "max": [1664, 384, 512]},
                {"name": "far", "min": [-512, 0, -4000], "max": [512, 384, -3000]}
            ],
            "doors": [{"from": "a", "to": "b"}],
            "actors": [
                {"kind": "switch_wheel", "at": [0, 128, -512], "angle": 180},
                {"kind": "beast_gunbot", "at": [480, 0, 480]}
            ]
        });
        let geometry = nxmap::geometry(&plan);
        let mut desk = Desk::default();
        desk.live.shape = Arc::new(Shape {
            bodies: live::bodies(&plan, &geometry),
            geometry,
            ..Shape::default()
        });
        desk
    }

    #[test]
    fn the_camera_stops_before_an_enemy() {
        let desk = desk();
        let shape = &desk.live.shape;
        let body = shape.body(&Place::row("actors", 1)).unwrap();
        let from = [0.0, body.middle()[1], body.middle()[2]];
        assert!(pick::free(shape, &[], from, [1.0, 0.0, 0.0]) <= body.min[0]);
        assert_eq!(pick::free(shape, &[], body.middle(), [1., 0., 0.]), 0.);
    }

    #[test]
    fn go_to_shows_a_room_at_least_half_as_large_as_the_view() {
        let mut desk = desk();
        desk.flat.sizes = [[512.0, 300.0]; 4];
        for place in &mut desk.flat.places {
            place.zoom = 0.01;
        }
        fit(
            &mut desk,
            ([-1344.0, 0.0, -896.0], [1344.0, 1024.0, 896.0]),
            true,
        );
        let zoom = |kind: Kind| desk.flat.places[kind as usize].zoom;
        assert!((zoom(Kind::Top) - 300.0 / 1792.0 * 0.4).abs() < 1e-9);
        assert!((zoom(Kind::Front) - 512.0 / 2688.0 * 0.4).abs() < 1e-9);
    }

    #[test]
    fn go_to_stands_in_the_room_and_before_what_hangs() {
        for yaw in [0.0, 90.0, 180.0, 270.0] {
            for (i, place) in [Place::row("actors", 0), Place::row("actors", 1)]
                .into_iter()
                .enumerate()
            {
                let mut desk = desk();
                desk.space.yaw = yaw;
                go(&mut desk, &[place]);
                let at = desk.space.at;
                let room = room_at(&desk.live.shape, at).map(|b| b.place);
                assert_eq!(room, Some(Place::row("rooms", 0)), "{place} {at:?}");
                let body = desk.live.shape.body(&place).unwrap().middle();
                let far = (0..3).map(|k| (at[k] - body[k]).powi(2)).sum::<f64>();
                assert!(far.sqrt() > 150.0, "{place} {at:?}");
                assert!(i == 1 || at[2] > -512.0 + 150.0, "{at:?}");
            }
        }
    }

    #[test]
    fn a_room_behind_another_is_far_only_from_the_front() {
        let desk = desk();
        let shape = &desk.live.shape;
        let room = |i| shape.body(&Place::row("rooms", i)).unwrap();
        let near = Some((room(0).min, room(0).max));
        assert!(!is_near(near, Kind::Front, room(2)));
        assert!(is_near(near, Kind::Side, room(2)) && is_near(near, Kind::Top, room(2)));
        assert!(is_near(near, Kind::Front, room(1)) && !is_near(near, Kind::Side, room(1)));
        assert!(is_near(None, Kind::Front, room(2)));
        let beside = (room(0).max, room(0).max.map(|v| v + 512.0));
        assert!(
            !is_near(Some(beside), Kind::Front, room(0)),
            "it only touches"
        );
    }
}
