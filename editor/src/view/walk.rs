use super::pick::{strike, wall};
use crate::live::{Body, Shape};
use crate::parts::space::{HALF_VIEW, Shared as Eye};
use crate::plan::Class;
use nxmap::Geometry;

const OFF: f64 = 12.0;
const SKEW: [f64; 3] = [0.31, -0.84, 0.44];

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn is_in_air(geometry: &Geometry, at: [f64; 3]) -> bool {
    let (mut front, mut back) = (f64::MAX, f64::MAX);
    for i in 0..geometry.mesh.triangles.len() {
        let [a, b, c] = geometry.mesh.corners(i).map(|c| c.at);
        if let Some((far, _)) = strike(at, SKEW, [a, b, c]) {
            front = front.min(far);
        } else if let Some((far, _)) = strike(at, SKEW, [a, c, b]) {
            back = back.min(far);
        }
    }
    front < back
}

pub fn goes(shape: &Shape, from: [f64; 3], by: [f64; 3]) -> [f64; 3] {
    let to = |from: [f64; 3], by: [f64; 3]| [0, 1, 2].map(|i| from[i] + by[i]);
    if !is_in_air(&shape.geometry, from) {
        return to(from, by);
    }
    let (mut at, mut left) = (from, by);
    for _ in 0..3 {
        let long = dot(left, left).sqrt();
        if long < 1e-6 {
            break;
        }
        let way = left.map(|v| v / long);
        let hit = wall(shape, at, way).map(|h| (h.far + OFF / dot(way, h.normal), h.normal));
        let Some((far, normal)) = hit.filter(|h| h.0 < long) else {
            return to(at, left);
        };
        let far = far.max(0.0);
        at = to(at, way.map(|v| v * far));
        let rest = way.map(|v| v * (long - far));
        let into = dot(rest, normal);
        left = [0, 1, 2].map(|i| rest[i] - normal[i] * into);
    }
    at
}

pub fn room_near(shape: &Shape, at: [f64; 3]) -> Option<&Body> {
    let far = |b: &&Body| {
        let off = [0, 1, 2].map(|i| (b.min[i] - at[i]).max(at[i] - b.max[i]).max(0.0));
        dot(off, off)
    };
    let rooms = shape.bodies.iter().filter(|b| b.class == Class::Room);
    rooms.min_by(|a, b| far(a).total_cmp(&far(b)))
}

pub fn is_blind(shape: &Shape, eye: &Eye, wide: f64) -> bool {
    if is_in_air(&shape.geometry, eye.at) {
        return false;
    }
    let [right, up, ahead] = eye.axes();
    let spots = (0..35).map(|i| [f64::from(i % 7) / 3.0 - 1.0, f64::from(i / 7) / 2.0 - 1.0]);
    let mut rays = spots.map(|[x, y]| {
        let (x, y) = (x * HALF_VIEW * wide, y * HALF_VIEW);
        [0, 1, 2].map(|i| ahead[i] + right[i] * x + up[i] * y)
    });
    rays.all(|ray| wall(shape, eye.at, ray).is_none())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

    fn shape() -> Shape {
        let plan = json!({
            "rooms": [
                {"name": "a", "min": [-512, 0, -512], "max": [512, 384, 512]},
                {"name": "b", "min": [640, 0, -512], "max": [1664, 384, 512]}
            ],
            "doors": [{"from": "a", "to": "b"}],
            "blocks": [{"min": [-256, 0, -256], "max": [-128, 128, -128]}]
        });
        let geometry = nxmap::geometry(&plan);
        Shape {
            bodies: crate::live::bodies(&plan, &geometry),
            geometry,
            ..Shape::default()
        }
    }

    #[test]
    fn the_rock_is_not_air() {
        let shape = shape();
        for (at, air) in [
            ([0.0, 100.0, 0.0], true),
            ([900.0, 10.0, 0.0], true),
            ([575.0, 60.0, 0.0], true),
            ([575.0, 60.0, 400.0], false),
            ([-200.0, 60.0, -200.0], false),
            ([0.0, -60.0, 0.0], false),
            ([0.0, 700.0, 0.0], false),
        ] {
            assert_eq!(is_in_air(&shape.geometry, at), air, "{at:?}");
        }
    }

    #[test]
    fn a_wall_stops_the_eye_and_lets_it_slide() {
        let shape = shape();
        let from = [0.0, 100.0, 300.0];
        let far = goes(&shape, from, [-9000.0, 0.0, 0.0]);
        assert_eq!(far, [-500.0, 100.0, 300.0]);
        let along = goes(&shape, from, [-9000.0, -9000.0, -100.0]);
        assert!(is_in_air(&shape.geometry, along), "{along:?}");
        assert!((along[0] + 500.0).abs() < 1.0 && (along[1] - 12.0).abs() < 1.0);
        let mut at = [0.0, 60.0, 0.0];
        for _ in 0..200 {
            at = goes(&shape, at, [9.0, -3.0, 0.0]);
        }
        assert!(at[0] > 1600.0, "the door lets it through: {at:?}");
        let mut seed = 7u32;
        let mut at = from;
        for _ in 0..3000 {
            let by = [0; 3].map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                f64::from(seed >> 16) / 65536.0 * 240.0 - 120.0
            });
            at = goes(&shape, at, by);
            assert!(is_in_air(&shape.geometry, at), "{at:?}");
        }
    }

    #[test]
    fn from_the_rock_the_eye_goes_where_it_wants() {
        let shape = shape();
        let from = [0.0, 700.0, 0.0];
        assert_eq!(goes(&shape, from, [0.0, -500.0, 0.0]), [0.0, 200.0, 0.0]);
        let mut eye = Eye {
            at: from,
            yaw: 0.0,
            pitch: -80.0,
        };
        assert!(!is_blind(&shape, &eye, 1.7));
        eye.pitch = 60.0;
        assert!(is_blind(&shape, &eye, 1.7));
        eye.at = [0.0, 200.0, 0.0];
        assert!(!is_blind(&shape, &eye, 1.7));
        assert!(room_near(&shape, from).is_some_and(|b| b.place.to_string() == "rooms[0]"));
    }
}
