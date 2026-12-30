use crate::desk::{Kind, Shown};
use crate::live::{Body, Shape};
use crate::plan::{Class, Place};
use crate::view::scene::turned;
use nxmap::{Geometry, Zone};

const FAR: f64 = 1e6;
const LOW: f64 = 48.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub place: Place,
    pub firm: bool,
}

fn is_thing(body: &Body) -> bool {
    !matches!(body.class, Class::Room | Class::Block | Class::Trigger)
        && !matches!(body.place.list, "doors" | "windows" | "movers")
}

fn near(line: &[[f32; 3]; 2], a: usize, b: usize, p: [f64; 2]) -> f64 {
    let [u, v] = line.map(|q| [f64::from(q[a]), f64::from(q[b])]);
    let (dx, dy) = (v[0] - u[0], v[1] - u[1]);
    let long = dx * dx + dy * dy;
    let t = if long > 0.0 {
        (((p[0] - u[0]) * dx + (p[1] - u[1]) * dy) / long).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - u[0] - dx * t).hypot(p[1] - u[1] - dy * t)
}

pub fn flat(shape: &Shape, shown: &Shown, kind: Kind, at: [f64; 3], reach: f64) -> Vec<Hit> {
    let (a, b, _) = kind.axes();
    let p = [at[a], at[b]];
    let mut found: Vec<(u8, bool, f64, Hit)> = vec![];
    let mut covered = false;
    for body in shape.bodies.iter().filter(|b| shown.has(b.class)) {
        let room = if is_thing(body) { reach } else { reach * 0.5 };
        let inside = |axis: usize, v: f64, more: f64| {
            v >= body.min[axis] - more && v <= body.max[axis] + more
        };
        if !inside(a, p[0], room) || !inside(b, p[1], room) {
            continue;
        }
        let size = (body.max[a] - body.min[a]) * (body.max[b] - body.min[b]);
        let edge = || body.lines.iter().any(|l| near(l, a, b, p) <= reach);
        let light = body.class == Class::Light;
        let trim = body.place.list == "trims";
        let rank = if is_thing(body) {
            covered |= !light && inside(a, p[0], 0.0) && inside(b, p[1], 0.0);
            0
        } else if edge() {
            1
        } else if trim {
            continue;
        } else if inside(a, p[0], 0.0) && inside(b, p[1], 0.0) {
            2 + u8::from(body.class == Class::Room)
        } else {
            continue;
        };
        let hit = Hit {
            place: body.place,
            firm: rank < 2,
        };
        found.push((rank, light, if trim { f64::MAX } else { size }, hit));
    }
    let key = |f: &(u8, bool, f64, Hit)| (f.0, covered && f.1);
    found.sort_by(|x, y| key(x).cmp(&key(y)).then(x.2.total_cmp(&y.2)));
    found.into_iter().map(|f| f.3).collect()
}

pub fn side(shape: &Shape, place: Place, kind: Kind, at: [f64; 3]) -> Option<(String, f64)> {
    let (a, b, _) = kind.axes();
    let deep = 3 - a - b;
    let far = |flank: &nxmap::Flank| {
        let ring = &flank.ring;
        let edges = ring.iter().zip(ring.iter().cycle().skip(1));
        let edges = edges.map(|(p, q)| [p, q].map(|p| p.map(|v| v as f32)));
        edges
            .map(|line| near(&line, a, b, [at[a], at[b]]))
            .fold(f64::INFINITY, f64::min)
    };
    let own = shape.geometry.flanks.iter();
    let own = own.filter(|f| f.place == place && f.normal[deep].abs() < 0.5);
    let near = own
        .map(|f| (f, far(f)))
        .min_by(|f, g| f.1.total_cmp(&g.1))?;
    Some((near.0.name.clone(), near.1))
}

pub fn frame(shape: &Shape, shown: &Shown, kind: Kind, from: [f64; 3], to: [f64; 3]) -> Vec<Place> {
    let (a, b, _) = kind.axes();
    let holds = |body: &&Body| {
        shown.has(body.class)
            && [a, b].iter().all(|i| {
                body.min[*i] >= from[*i].min(to[*i]) && body.max[*i] <= from[*i].max(to[*i])
            })
    };
    shape.bodies.iter().filter(holds).map(|b| b.place).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Struck {
    pub place: Place,
    pub side: Option<String>,
    pub at: [f64; 3],
    pub normal: [f64; 3],
    pub far: f64,
    pub texture: String,
    pub moves: bool,
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn less(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| a[i] - b[i])
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn strike(from: [f64; 3], ray: [f64; 3], spots: [[f32; 3]; 3]) -> Option<(f64, [f64; 3])> {
    let [a, b, c] = spots.map(|p| p.map(f64::from));
    let (u, v) = (less(b, a), less(c, a));
    let n = cross(u, v);
    let way = dot(n, ray);
    if way >= 0.0 {
        return None;
    }
    let far = dot(n, less(a, from)) / way;
    let p = [0, 1, 2].map(|i| from[i] + ray[i] * far);
    let q = less(p, a);
    let (uu, uv, vv, qu, qv) = (dot(u, u), dot(u, v), dot(v, v), dot(q, u), dot(q, v));
    let whole = uu * vv - uv * uv;
    let s = (vv * qu - uv * qv) / whole;
    let t = (uu * qv - uv * qu) / whole;
    let inside = s >= -1e-9 && t >= -1e-9 && s + t <= 1.0 + 1e-9;
    let long = dot(n, n).sqrt();
    (far > 0.0 && inside && long > 0.0).then(|| (far, n.map(|v| v / long)))
}

pub fn through(min: [f64; 3], max: [f64; 3], from: [f64; 3], ray: [f64; 3]) -> Option<f64> {
    let (mut near, mut end) = (0.0f64, f64::MAX);
    for i in 0..3 {
        if ray[i].abs() < 1e-12 {
            if from[i] < min[i] || from[i] > max[i] {
                return None;
            }
            continue;
        }
        let one = (min[i] - from[i]) / ray[i];
        let two = (max[i] - from[i]) / ray[i];
        near = near.max(one.min(two));
        end = end.min(one.max(two));
    }
    (near <= end && near > 0.0).then_some(near)
}

pub fn wall(shape: &Shape, from: [f64; 3], ray: [f64; 3]) -> Option<Struck> {
    wall_if(shape, from, ray, &|_| true)
}

fn wall_if(
    shape: &Shape,
    from: [f64; 3],
    ray: [f64; 3],
    allowed: &impl Fn(Place) -> bool,
) -> Option<Struck> {
    let geometry = &shape.geometry;
    let mut best: Option<(f64, usize, [f64; 3])> = None;
    for (group, chunk) in geometry.mesh.triangles.chunks(64).enumerate() {
        if !shape.draw.rooms.hits(false, group, from, ray) {
            continue;
        }
        for i in group * 64..group * 64 + chunk.len() {
            let spots = geometry.mesh.corners(i).map(|c| c.at);
            if let Some((far, n)) = strike(from, ray, spots)
                && best.is_none_or(|b| far < b.0)
                && geometry.face(i as u32).is_some_and(|f| allowed(f.place))
            {
                best = Some((far, i, n));
            }
        }
    }
    let (far, i, normal) = best?;
    let at = [0, 1, 2].map(|k| from[k] + ray[k] * far);
    let face = geometry.face(i as u32)?;
    let flank = geometry.flank(i as u32, at.map(|v| v as f32));
    Some(Struck {
        place: face.place,
        side: flank.map(|f| f.name.clone()),
        at,
        normal,
        far,
        texture: face.texture.clone(),
        moves: false,
    })
}

fn moving(
    geometry: &Geometry,
    include: impl Fn(usize) -> bool,
    mut take: impl FnMut(Place, &Zone, [[f32; 3]; 3]),
) {
    for (id, moved) in geometry.movers.iter().enumerate() {
        if !include(id) {
            continue;
        }
        let zone = &moved.zone;
        let Some(place) = zone.place else {
            continue;
        };
        for i in 0..moved.mesh.triangles.len() {
            let spots = moved.mesh.corners(i).map(|c| {
                let p = turned(zone.turn, c.at);
                [0, 1, 2].map(|k| p[k] + zone.at[k])
            });
            take(place, zone, spots);
        }
    }
}

pub fn leaves(
    shape: &Shape,
    from: [f64; 3],
    ray: [f64; 3],
    mut take: impl FnMut(Place, f64, [f64; 3], &str),
) {
    moving(
        &shape.geometry,
        |id| shape.draw.rooms.hits(true, id, from, ray),
        |place, zone, spots| {
            if let Some((far, n)) = strike(from, ray, spots) {
                take(place, far, n, &zone.skin);
            }
        },
    );
}

pub struct Support {
    pub at: [f64; 3],
    pub normal: [f64; 3],
}

impl Support {
    pub fn mark(&self) -> [[f64; 3]; 4] {
        let axis = if self.normal[1].abs() > 0.5 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let u = cross(axis, self.normal);
        let scale = 64.0 / dot(u, u).sqrt();
        let v = cross(u, self.normal);
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(a, b)| [0, 1, 2].map(|i| self.at[i] + scale * (a * u[i] + b * v[i])))
    }
}

#[derive(PartialEq)]
pub enum Target {
    Visible,
    Floor,
    Wall,
}

fn surfaces(geometry: &Geometry, target: Target, mut take: impl FnMut([[f32; 3]; 3])) {
    let visible = target == Target::Visible;
    let solid = |skin: &str, spec: &str| !skin.contains("nocol") && !spec.contains("nocol");
    for face in &geometry.faces {
        if visible || solid(&face.texture, &face.spec) {
            for i in face.first..face.first + face.count {
                take(geometry.mesh.corners(i as usize).map(|c| c.at));
            }
        }
    }
    if target != Target::Wall {
        moving(
            geometry,
            |_| true,
            |_, zone, face| {
                if visible
                    || (!matches!(zone.kind.as_str(), "fakemover" | "addmover")
                        && solid(&zone.skin, zone.text("extra")))
                {
                    take(face);
                }
            },
        );
    }
}

pub fn support(
    geometry: &Geometry,
    from: [f64; 3],
    ray: [f64; 3],
    target: Target,
) -> Option<Support> {
    let mut best = None;
    let mut limit = FAR * 2.0;
    surfaces(geometry, target, |face| {
        if let Some((far, normal)) = strike(from, ray, face)
            && far < limit
        {
            limit = far;
            best = Some(Support {
                at: [0, 1, 2].map(|i| from[i] + ray[i] * far),
                normal,
            });
        }
    });
    best
}

pub fn floors(geometry: &Geometry, spots: &[[f64; 2]]) -> Vec<Vec<[f64; 2]>> {
    let mut found = vec![(vec![], vec![]); spots.len()];
    surfaces(geometry, Target::Floor, |corners| {
        let holds = |axis: usize, v: f64| {
            let all = corners.map(|c| f64::from(c[axis]));
            all.iter().any(|c| *c <= v) && all.iter().any(|c| *c >= v)
        };
        for ([x, z], (floors, roofs)) in spots.iter().zip(&mut found) {
            if !holds(0, *x) || !holds(2, *z) {
                continue;
            }
            let hits = |way: f64| {
                let hit = strike([*x, -way * FAR, *z], [0.0, way, 0.0], corners);
                hit.filter(|h| h.1[1].abs() > 0.5)
                    .map(|h| way * (h.0 - FAR))
            };
            floors.extend(hits(-1.0));
            roofs.extend(hits(1.0));
        }
    });
    let free = |(mut floors, roofs): (Vec<f64>, Vec<f64>)| {
        floors.sort_by(f64::total_cmp);
        floors.dedup_by(|a, b| (*a - *b).abs() < 0.01);
        let roof = |floor: f64| {
            let above = roofs.iter().filter(|r| **r > floor + 0.01);
            above.fold(f64::MAX, |low, r| low.min(*r))
        };
        let all = floors.into_iter().map(|floor| [floor, roof(floor)]);
        all.filter(|[floor, roof]| roof - floor >= LOW).collect()
    };
    found.into_iter().map(free).collect()
}

pub fn free(shape: &Shape, own: &[Place], from: [f64; 3], ray: [f64; 3]) -> f64 {
    let mut out = wall(shape, from, ray).map_or(f64::MAX, |w| w.far);
    leaves(shape, from, ray, |place, far, _, _| {
        if !own.contains(&place) {
            out = out.min(far);
        }
    });
    for body in &shape.bodies {
        if body.class != Class::Enemy || own.contains(&body.place) {
            continue;
        }
        if (0..3).all(|i| body.min[i] <= from[i] && from[i] <= body.max[i]) {
            return 0.0;
        }
        if let Some(far) = through(body.min, body.max, from, ray) {
            out = out.min(far);
        }
    }
    out
}

pub fn space(shape: &Shape, shown: &Shown, from: [f64; 3], ray: [f64; 3]) -> Option<Struck> {
    space_if(shape, shown, from, ray, |_| true)
}

pub fn space_if(
    shape: &Shape,
    shown: &Shown,
    from: [f64; 3],
    ray: [f64; 3],
    allowed: impl Fn(Place) -> bool,
) -> Option<Struck> {
    space_with(shape, shown, from, ray, allowed, |_| false)
}

pub fn space_with(
    shape: &Shape,
    shown: &Shown,
    from: [f64; 3],
    ray: [f64; 3],
    allowed: impl Fn(Place) -> bool,
    fallback: impl Fn(&str) -> bool,
) -> Option<Struck> {
    let mut best = wall_if(shape, from, ray, &allowed);
    let mut take = |place: Place, far: f64, normal: [f64; 3], skin: Option<&str>| {
        if best.as_ref().is_none_or(|b| far < b.far) && allowed(place) {
            best = Some(Struck {
                place,
                side: None,
                at: [0, 1, 2].map(|k| from[k] + ray[k] * far),
                normal,
                far,
                texture: skin.unwrap_or_default().into(),
                moves: skin.is_some(),
            });
        }
    };
    leaves(shape, from, ray, |place, far, n, skin| {
        if shown.clean_lights && super::scene::light_helper(skin) {
            return;
        }
        take(place, far, n, Some(skin));
    });
    for body in shape.bodies.iter().filter(|b| shown.has(b.class)) {
        if (is_thing(body)
            || body.class == Class::Trigger
            || body.place.list == "actors"
                && body.stand.as_ref().is_some_and(|s| fallback(&s.kind)))
            && let Some(far) = through(body.min, body.max, from, ray)
        {
            take(body.place, far, ray.map(|v| -v), None);
        }
    }
    best
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::desk::Desk;
    use crate::live;
    use serde_json::json;

    fn shape() -> Shape {
        shape_of(&json!({
            "start": {"at": [0, 0, 200]},
            "rooms": [
                {"name": "a", "min": [-512, 0, -512], "max": [512, 384, 512]},
                {"name": "b", "min": [640, 0, -512], "max": [1664, 384, 512]}
            ],
            "doors": [{"from": "a", "to": "b"}],
            "blocks": [{"min": [-256, 0, -256], "max": [-128, 128, -128]}],
            "actors": [{"kind": "beast_gunbot", "at": [300, 0, 300]}],
            "lights": [{"at": [0, 300, 0], "radius": 900}, {"at": [280, 300, 280]}]
        }))
    }

    fn shape_of(plan: &serde_json::Value) -> Shape {
        let geometry = nxmap::geometry(plan);
        Shape {
            bodies: live::bodies(plan, &geometry),
            geometry,
            ..Shape::default()
        }
    }

    fn names(hits: Vec<Hit>) -> Vec<(String, bool)> {
        hits.into_iter()
            .map(|h| (h.place.to_string(), h.firm))
            .collect()
    }

    #[test]
    fn filtering_a_ray_finds_a_thing_behind_a_wall() {
        let shape = shape_of(&json!({
            "start": {"at": [300, 0, 200]},
            "rooms": [{"name":"hall","min":[-512,0,-512],"max":[512,384,512]}],
            "blocks": [{"min":[-128,0,-64],"max":[128,384,64]}],
            "actors": [{"kind":"beast_gunbot","at":[0,0,-300]}]
        }));
        let shown = Desk::default().shown;
        let eye = [0.0, 48.0, 300.0];
        let ray = [0.0, 0.0, -1.0];
        assert_eq!(
            space(&shape, &shown, eye, ray).unwrap().place.list,
            "blocks"
        );
        assert_eq!(
            space_if(&shape, &shown, eye, ray, |p| p.list == "actors")
                .unwrap()
                .place,
            Place::row("actors", 0)
        );
        assert!(space_if(&shape, &shown, eye, ray, |_| false).is_none());
    }

    #[test]
    fn walk_through_faces_are_visible_but_do_not_hold_things_up() {
        let g = nxmap::geometry(&json!({
            "rooms":[{"name":"hall","min":[-512,0,-512],"max":[512,384,512]}],
            "blocks":[{"min":[-270,128,-64],"max":[-100,144,64]}],
            "surfaces":[{"min":[-300,120,-72],"max":[-90,155,72],"spec":"nocol"}],
            "movers":[{"kind":"addmover","min":[120,128,-64],"max":[268,144,64]}]
        }));
        for x in [-192.0, 192.0] {
            let hit = support(&g, [x, 215.0, 0.0], [0.0, -1.0, 0.0], Target::Visible).unwrap();
            assert_eq!(hit.at[1], 144.0);
            assert_eq!(floors(&g, &[[x, 0.0]])[0], [[0.0, 384.0]]);
        }
    }

    #[test]
    fn a_floor_has_room_above_it() {
        let shape = shape();
        let spots = [[0.0, 0.0], [-192.0, -192.0], [900.0, 0.0], [5000.0, 0.0]];
        let found = floors(&shape.geometry, &spots);
        assert_eq!(found[0], [[0.0, 384.0]]);
        assert_eq!(found[1], [[128.0, 384.0]], "on the block, not under it");
        assert_eq!(found[2], [[0.0, 384.0]]);
        assert!(found[3].is_empty());
    }

    #[test]
    fn a_trim_is_only_taken_at_its_line() {
        let shape = shape_of(&json!({
            "start": {"at": [0, 0, 200]},
            "rooms": [{"name": "a", "min": [-512, 0, -512], "max": [512, 384, 512]}],
            "trims": [{"room": "a", "at": 100, "deep": 16, "height": 24}]
        }));
        let shown = Desk::default().shown;
        let hits = |kind, at| names(flat(&shape, &shown, kind, at, 8.0));
        let (room, trim) = (String::from("rooms[0]"), String::from("trims[0]"));
        assert_eq!(
            hits(Kind::Top, [100.0, 0.0, 100.0]),
            [(room.clone(), false)]
        );
        let wall = hits(Kind::Top, [-508.0, 0.0, 100.0]);
        assert_eq!(wall, [(room, true), (trim.clone(), true)]);
        assert_eq!(hits(Kind::Front, [100.0, 101.0, 0.0])[0], (trim, true));
    }

    #[test]
    fn a_click_takes_the_smallest_thing_then_what_lies_around_it() {
        let (shape, shown) = (shape(), Desk::default().shown);
        let at = |x: f64, z: f64| names(flat(&shape, &shown, Kind::Top, [x, 0.0, z], 8.0));
        assert_eq!(at(312.0, 312.0)[0], ("actors[0]".into(), true));
        assert_eq!(
            at(281.0, 281.0)[..2],
            [("actors[0]".into(), true), ("lights[1]".into(), true)],
            "a lamp over an enemy does not take its click"
        );
        assert_eq!(
            at(-200.0, -200.0)[..2],
            [("blocks[0]".into(), false), ("rooms[0]".into(), false)]
        );
        assert_eq!(at(-508.0, 100.0), [("rooms[0]".into(), true)]);
        assert_eq!(at(0.0, 5.0)[0], ("lights[0]".into(), true));
        assert_eq!(at(3000.0, 0.0), []);
        let front = names(flat(&shape, &shown, Kind::Front, [300.0, 60.0, 0.0], 8.0));
        assert_eq!(front[0].0, "actors[0]");
        let mut few = shown;
        few.enemies = false;
        assert_eq!(
            names(flat(&shape, &few, Kind::Top, [300.0, 0.0, 310.0], 8.0))[0].0,
            "rooms[0]"
        );
    }

    #[test]
    fn a_closed_door_stops_the_eye_but_not_on_the_way_to_itself() {
        let shape = shape();
        let door = shape.geometry.movers[0].zone.place.unwrap();
        let far = |own: &[Place]| free(&shape, own, [0.0, 100.0, 0.0], [1.0, 0.0, 0.0]);
        assert!(far(&[]) < 700.0, "{}", far(&[]));
        assert_eq!(far(&[door]), 1664.0);
    }

    #[test]
    fn a_frame_takes_what_lies_wholly_inside() {
        let (shape, shown) = (shape(), Desk::default().shown);
        let got = frame(
            &shape,
            &shown,
            Kind::Top,
            [400.0, 0.0, 400.0],
            [-300.0, 0.0, -300.0],
        );
        let got: Vec<String> = got.iter().map(Place::to_string).collect();
        assert_eq!(
            got,
            ["actors[0]", "blocks[0]", "lights[0]", "lights[1]", "start"]
        );
    }

    #[test]
    fn a_ray_finds_the_wall_the_side_and_the_thing_before_it() {
        let (shape, shown) = (shape(), Desk::default().shown);
        let eye = [0.0, 100.0, 0.0];
        let wall = space(&shape, &shown, eye, [0.0, 0.0, -1.0]).unwrap();
        assert_eq!(
            (wall.place.to_string().as_str(), wall.at),
            ("rooms[0]", [0.0, 100.0, -512.0])
        );
        assert_eq!(wall.normal, [0.0, 0.0, 1.0]);
        assert!(wall.side.is_some(), "{wall:?}");
        let thing = space(&shape, &shown, eye, [0.7, 0.0, 0.7]).unwrap();
        assert_eq!(thing.place.to_string(), "actors[0]");
        let block = space(&shape, &shown, eye, [-0.7, 0.0, -0.7]).unwrap();
        assert_eq!(block.place.to_string(), "blocks[0]");
        let door = space(&shape, &shown, eye, [1.0, 0.0, 0.0]).unwrap();
        assert_eq!(door.place.to_string(), "doors[0]");
    }
}
