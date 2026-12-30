mod legacy;

use crate::brush::{Brush, P, less, plus, times};
use crate::map::{Mesh, Vec3, Vertex};
use crate::plan::{Lighting, Plan};
use crate::shape::{Body, Shape, UP};
use crate::{Image, Place};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn sky(plan: &Plan) -> Vec3 {
    plan.sky.as_ref().map_or([0.8, 0.9, 1.0], |s| {
        [0, 1, 2].map(|i| s.light[i].max(s.sun[i]))
    })
}

const SIDE: usize = 128;

fn name(colour: Vec3, quality: Lighting) -> String {
    let exposure = match quality {
        Lighting::Old => 26.0,
        Lighting::High => 66.0,
        _ => 52.0,
    };
    let [r, g, b] = colour.map(|v| (v * exposure).clamp(0.0, 112.0).round() as u8);
    let kind = if quality.modern() {
        "nxshaftv"
    } else {
        "nxshaft"
    };
    format!("{kind}{r:02x}{g:02x}{b:02x}")
}

struct Sources {
    rooms: Vec<Place>,
    windows: Vec<(usize, bool)>,
    lamps: Vec<usize>,
}

fn peak(rgb: Vec3) -> f32 {
    rgb.into_iter().fold(0., f32::max)
}

fn sources(plan: &Plan) -> Sources {
    let mut found = Sources {
        rooms: vec![],
        windows: vec![],
        lamps: vec![],
    };
    if plan.lighting == Lighting::Off {
        return found;
    }
    let auto = plan.lighting.modern() && peak(plan.ambient) < 0.35;
    let daylight = auto && plan.sky.is_some() && peak(sky(plan)) > peak(plan.ambient) + 0.35;
    let mut left = 6;
    for (i, room) in plan.rooms.iter().enumerate() {
        let r = &room.outline;
        let open = || {
            let bounds = [0, 1].map(|axis| {
                let values = r.corners.iter().map(|p| p[axis]);
                let a = values.clone().fold(f32::INFINITY, f32::min);
                let b = values.fold(f32::NEG_INFINITY, f32::max);
                (a + b, b - a)
            });
            if !bounds.iter().all(|(_, size)| (64.0..=1152.).contains(size))
                || r.top - r.bottom > 512.
            {
                return false;
            }
            let at = |y| [bounds[0].0 * 0.5, y, bounds[1].0 * 0.5];
            let outside = room.sky.is_some()
                || plan
                    .rooms
                    .iter()
                    .any(|other| other.sky.is_some() && other.outline.holds(at(r.top + 1.)));
            outside
                && plan
                    .rooms
                    .iter()
                    .any(|other| other.sky.is_none() && other.outline.holds(at(r.bottom - 192.)))
        };
        if room.shaft.unwrap_or_else(|| daylight && left > 0 && open()) {
            found.rooms.push(plan.place("rooms", i));
            if room.shaft.is_none() {
                left -= 1;
            }
        }
    }
    for (i, w) in plan.windows.iter().enumerate() {
        let outside = |name: &str| plan.rooms.iter().any(|r| r.name == name && r.sky.is_some());
        if w.shaft == Some(true) {
            found.windows.push((i, !outside(&w.from) && outside(&w.to)));
            continue;
        }
        if !daylight || left == 0 || w.shaft.is_some() || w.width < 96. || w.height < 96. {
            continue;
        }
        let reverse = outside(&w.to);
        if outside(&w.from) != reverse {
            found.windows.push((i, reverse));
            left -= 1;
        }
    }
    let mut spots = vec![];
    for (i, l) in plan.lights.iter().enumerate() {
        if l.power <= 0. || (plan.lighting.modern() && !l.name.is_empty()) {
            continue;
        }
        if l.shaft == Some(true) {
            found.lamps.push(i);
            continue;
        }
        let flux = peak(l.color) * l.power;
        if !auto
            || left == 0
            || l.shaft.is_some()
            || flux < 1.
            || l.radius < 640.
            || (l.lamp.is_empty() && !l.facing)
        {
            continue;
        }
        let high = plan.rooms.iter().any(|r| {
            r.sky.is_none() && l.at[1] - r.outline.bottom >= 512. && r.outline.holds(l.at)
        });
        if high {
            spots.push((flux, i));
        }
    }
    spots.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut used: Vec<Vec3> = vec![];
    for (_, i) in spots {
        if used.len() == left.min(3) {
            break;
        }
        let at = plan.lights[i].at;
        if used
            .iter()
            .all(|p| (p[0] - at[0]).hypot(p[2] - at[2]) > 768.)
        {
            found.lamps.push(i);
            used.push(at);
        }
    }
    found
}

pub fn names(plan: &Plan) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let sources = sources(plan);
    if !sources.rooms.is_empty() || !sources.windows.is_empty() {
        names.insert(name(sky(plan), plan.lighting));
    }
    for i in sources.lamps {
        let light = &plan.lights[i];
        names.insert(name(
            light.color.map(|v| v * light.power.sqrt()),
            plan.lighting,
        ));
    }
    names
}

pub fn image(name: &str) -> Option<Image> {
    let Some(digits) = name.strip_prefix("nxshaftv") else {
        return legacy::image(name);
    };
    if digits.len() != 6 || !digits.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let [_, r, g, b] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
    let fade = |v: f32| {
        let t = v.clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    let pixels = (0..SIDE * SIDE)
        .map(|i| {
            let x = (i % SIDE) as f32 / (SIDE - 1) as f32;
            let y = (i / SIDE % (SIDE / 2)) as f32 / (SIDE / 2 - 1) as f32;
            let strength = if i < SIDE * SIDE / 2 {
                let side = 2. * ((i % (SIDE / 2)) as f32 / (SIDE / 2 - 1) as f32) - 1.;
                if x < 0.5 {
                    (1. - side * side).powi(3)
                        * fade(16. * y)
                        * fade(5. * (1. - y))
                        * (1.38 - y * 0.95)
                } else {
                    2.35 * (1. - side * side - (2. * y - 1.).powi(2)).max(0.).powi(2)
                }
            } else {
                let cloud = |u: f32, v: f32| {
                    let noise = |i: f32, j: f32| {
                        let mut k = (i as i32 as u32)
                            .wrapping_mul(747796405)
                            .wrapping_add((j as i32 as u32).wrapping_mul(2891336453));
                        k = ((k >> ((k >> 28) + 4)) ^ k).wrapping_mul(277803737);
                        ((k >> 22) ^ k) as f32 * (2. / 4294967296.) - 1.
                    };
                    let (a, b) = (u.floor(), v.floor());
                    let interp = |k| noise(a, k) + (noise(a + 1., k) - noise(a, k)) * fade(u - a);
                    interp(b) + (interp(b + 1.) - interp(b)) * fade(v - b)
                };
                let edge = |s: f32| fade(5.0 * s.min(1. - s));
                let density = 0.93
                    + 0.32 * cloud(6. * x, 6. * y)
                    + 0.27 * cloud(23. * x + 2. * y, 12. * y)
                    + 0.32 * cloud(46. * x, 4. * y + 2. * x)
                    + 0.18 * cloud(3. * x, 27. * y + x);
                edge(x) * edge(y) * density.max(0.12)
            };
            let [r, g, b] = [r, g, b].map(|v| (f32::from(v) * strength).round() as u8);
            [r, g, b, 255]
        })
        .collect();
    Some(Image {
        width: SIDE,
        height: SIDE,
        pixels,
    })
}

pub fn is_shaft(body: &Body) -> bool {
    body.pieces.is_empty()
        && body.skin.starts_with("nxshaft")
        && matches!(body.place.list, "lights" | "windows" | "rooms")
}

fn openings(shape: &Shape, centre: P, half: P, way: P) -> Vec<(P, P)> {
    let Some(axis) = half.iter().position(|&v| v == 0.) else {
        return Vec::new();
    };
    let mut panes = vec![(centre, half)];
    for bar in shape.masses.iter().flat_map(|m| &m.parts) {
        let low = bar.min[axis] - centre[axis];
        let high = bar.max[axis] - centre[axis];
        if low > 96. || high < -96. || high - low > 192. {
            continue;
        }
        for (u, v) in [
            ((axis + 1) % 3, (axis + 2) % 3),
            ((axis + 2) % 3, (axis + 1) % 3),
        ] {
            let shift = |p: f64| p * way[u] / way[axis];
            let a = bar.min[u] - shift(low).max(shift(high));
            let b = bar.max[u] - shift(low).min(shift(high));
            if a >= centre[u] + half[u]
                || b <= centre[u] - half[u]
                || bar.min[v] > centre[v] - 0.9 * half[v]
                || bar.max[v] < centre[v] + 0.9 * half[v]
                || b - a > half[u]
            {
                continue;
            }
            let mut left = Vec::new();
            for (at, size) in panes {
                let (lo, hi) = (at[u] - size[u], at[u] + size[u]);
                for (start, end) in [(lo, hi.min(a)), (lo.max(b), hi)] {
                    if end - start < 8. {
                        continue;
                    }
                    let (mut p, mut h) = (at, size);
                    p[u] = (start + end) * 0.5;
                    h[u] = (end - start) * 0.5;
                    left.push((p, h));
                }
            }
            left.sort_by(|(_, a), (_, b)| (b[u] * b[v]).total_cmp(&(a[u] * a[v])));
            left.truncate(8);
            panes = left;
        }
    }
    panes
}

pub fn add(shape: &mut Shape, plan: &Plan) {
    if plan.lighting == Lighting::Off {
        return;
    }
    let sources = sources(plan);
    for air in &shape.airs {
        let place = air.place;
        let Some(part) = air.parts.first() else {
            continue;
        };
        let (min, max) = (part.min, part.max);
        let mut centre = times(plus(min, max), 0.5);
        let mut half = times(less(max, min), 0.5);
        let mut way = [0.0, -1.0, 0.0];
        match place.list {
            "rooms" if sources.rooms.contains(&place) => {
                centre[1] = if air.sky.is_some() {
                    max[1] - 2.0
                } else {
                    min[1] - 2.0
                };
                half[1] = 0.0;
                if let Some(s) = &plan.sky {
                    let turn = f64::from(s.angle).to_radians();
                    let slope = 1.0 / f64::from(s.height).clamp(20.0, 90.0).to_radians().tan();
                    way = [turn.sin() * slope, -1.0, turn.cos() * slope];
                }
            }
            "windows" => {
                let Some(&(index, reverse)) = sources
                    .windows
                    .iter()
                    .find(|(i, _)| plan.place("windows", *i) == place)
                else {
                    continue;
                };
                let Some((axis, sign)) =
                    crate::shape::window_direction(plan, &plan.windows[index], place)
                else {
                    continue;
                };
                let sign = if reverse { -sign } else { sign };
                centre[axis] += sign * (half[axis] + 1.0);
                half[axis] = 0.0;
                way = [0.0, -0.36, 0.0];
                way[axis] = sign;
            }
            _ => continue,
        }
        let half = half.map(|v| (v - (v * 0.08).min(24.0)).max(0.0));
        let mut shaft: Option<Body> = None;
        for (at, size) in openings(shape, centre, half, way) {
            let length = (shape.reach(at, way) - 2.).min(4096.);
            if let Some(body) = beam(
                place,
                at,
                size,
                way,
                length,
                name(sky(plan), plan.lighting),
                1.,
            ) {
                if let Some(existing) = &mut shaft {
                    existing.parts.extend(body.parts);
                } else {
                    shaft = Some(Body {
                        home: centre,
                        ..body
                    });
                }
            }
        }
        shape.bodies.extend(shaft);
    }
    for i in sources.lamps {
        let light = &plan.lights[i];
        let place = plan.place("lights", i);
        let mut at = light.at.map(f64::from);
        if !light.lamp.is_empty()
            && let Some(panel) = shape
                .masses
                .iter()
                .find(|m| m.place == place)
                .and_then(|m| m.parts.first())
        {
            at[1] = panel.min[1] - 1.0;
        }
        let way = [0.0, -1.0, 0.0];
        let length = if plan.lighting.modern() {
            lamp_reach(shape, plan, at, way)
        } else {
            (shape.reach(at, way) - 1.0).min(f64::from(light.radius))
        };
        if light.shaft.is_none() && length < 384. {
            continue;
        }
        let half = (f64::from(light.size) * 0.5).max(16.0);
        let colour = light.color.map(|v| v * light.power.sqrt());
        if let Some(body) = beam(
            place,
            at,
            [half, 0.0, half],
            way,
            length,
            name(colour, plan.lighting),
            1.0 + length * 0.15 / half,
        ) {
            shape.bodies.push(body);
        }
    }
}

fn beam(
    place: Place,
    from: P,
    half: P,
    way: P,
    length: f64,
    skin: String,
    spread: f64,
) -> Option<Body> {
    if length < 4.0 || skin.ends_with("000000") {
        return None;
    }
    let axis = half.iter().position(|&x| x == 0.0)?;
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    let mut points = Vec::new();
    for (t, s) in [(0.0, 1.0), (length, spread)] {
        for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let mut p = plus(from, times(way, t));
            p[u] += half[u] * a * s;
            p[v] += half[v] * b * s;
            points.push(p);
        }
    }
    let brush = Brush::hull(&points)?;
    Some(Body {
        place,
        name: String::new(),
        pieces: vec![],
        parts: vec![brush],
        home: from,
        turn: 0.0,
        axis: UP,
        skin,
        fit: false,
        path: vec![],
        row: BTreeMap::from([("type".into(), "addmover".into())]),
        label: String::new(),
        link: String::new(),
    })
}

fn shaft_axis(body: &Body) -> usize {
    if body.place.list == "windows" {
        for face in &body.parts[0].faces {
            for edge in face.windows(2) {
                let [x, y, z] = less(edge[1], edge[0]).map(f64::abs);
                if y > 0.01 && x.max(z) > 0.01 {
                    return if x > z { 0 } else { 2 };
                }
            }
        }
    }
    1
}

pub(crate) fn panes(body: &Body) -> impl Iterator<Item = (P, &Brush)> {
    let axis = shaft_axis(body);
    body.parts.iter().filter_map(move |part| {
        let lid = part.faces.iter().find(|face| {
            face.iter()
                .all(|p| (p[axis] - body.home[axis]).abs() < 0.01)
        })?;
        let source = times(
            lid.iter().copied().fold([0.; 3], plus),
            1. / lid.len() as f64,
        );
        Some((source, part))
    })
}

fn lamp_reach(shape: &Shape, plan: &Plan, origin: P, way: P) -> f64 {
    let mut hit = shape.reach(origin, way);
    for pool in &plan.triggers {
        if crate::material::water(&pool.kind, pool.min, pool.max).is_none() {
            continue;
        }
        let d = origin[1] - f64::from(pool.max[1]);
        if d > 0.
            && d < hit
            && [0, 2].into_iter().all(|a| {
                (f64::from(pool.min[a])..=f64::from(pool.max[a]))
                    .contains(&(origin[a] + d * way[a]))
            })
        {
            hit = d;
        }
    }
    (hit - 1.).min(4096.)
}

pub fn mesh(body: &Body, shape: &Shape, plan: &Plan) -> Mesh {
    let quality = plan.lighting;
    if !quality.modern() {
        return legacy::mesh(body);
    }
    let mut mesh = Mesh::default();
    let axis = shaft_axis(body);
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    let lamp = body.place.list == "lights";
    let trace = |origin, dir| {
        if lamp {
            lamp_reach(shape, plan, origin, dir)
        } else {
            (shape.reach(origin, dir) - 1.).min(4096.)
        }
    };
    let count = 4;
    let mut state = body.home.iter().fold(137u32, |s, &p| {
        s.wrapping_mul(31).wrapping_add(p as i32 as u32)
    });
    let mut random = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        f64::from(state >> 8) / 16777216.
    };
    let panes: Vec<_> = panes(body).collect();
    if panes.is_empty() {
        return mesh;
    }
    for i in 0..count {
        let (centre, part) = panes[i % panes.len()];
        let delta = less(plus(part.max, part.min), times(centre, 2.));
        let length = delta[axis].abs();
        let mut half = [u, v].map(|k| (part.max[k] - part.min[k] - delta[k].abs()) * 0.5);
        if lamp {
            half = half.map(|x| x - length * 0.15);
        }
        let mut origin = centre;
        let mut way = times(delta, 1. / length);
        for (k, h) in [(u, half[0]), (v, half[1])] {
            let sample = (random() - 0.5) * 1.86;
            let r = if i == 0 { 0. } else { sample * 0.77 };
            origin[k] += r * h;
            if lamp {
                way[k] += r * 0.15;
            }
        }
        let reach = trace(origin, way);
        let reach = reach.max(2.);
        let start = less(origin, body.home);
        let end = plus(start, times(way, reach));
        let size = (half[0] * half[1]).sqrt().clamp(50., 330.);
        let haze = i % 8 == 0;
        let width = if haze {
            size * 0.34
        } else {
            size * (0.026 + 0.075 * random())
        };
        let strength = if haze {
            0.21
        } else if i % 5 == 1 {
            1.25
        } else {
            0.25 + 0.48 * random()
        };
        let mut side = [0.; 3];
        side[u] = width;
        let first = mesh.vertices.len() as u32;
        let attrs = [
            [0.3125, 0.78125],
            [width as f32, strength as f32],
            [random() as f32, size as f32],
            [
                if lamp {
                    -(panes.len() as f32)
                } else {
                    panes.len() as f32
                },
                match quality {
                    Lighting::High => 3.,
                    Lighting::Normal => 2.,
                    _ => 1.,
                },
            ],
        ];
        for (j, p) in [
            less(start, side),
            plus(start, side),
            plus(end, side),
            less(end, side),
        ]
        .into_iter()
        .enumerate()
        {
            mesh.vertices.push(Vertex {
                at: p.map(|x| x as f32),
                uv: RAY_UV[j],
                light_uv: attrs[j],
                color: [255; 4],
            });
        }
        mesh.triangles
            .extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
    }
    for &(centre, part) in &panes {
        let mut delta = less(plus(part.max, part.min), times(centre, 2.));
        let length = delta[axis].abs();
        if length < 2. {
            continue;
        }
        let mut half = [u, v].map(|k| (part.max[k] - part.min[k] - delta[k].abs()) * 0.5);
        if lamp {
            half = half.map(|x| x - length * 0.15);
            delta[u] = 0.;
            delta[v] = 0.;
        }
        let way = times(delta, 1. / length);
        let point = |x: f64, y: f64, d: f64| {
            let mut p = plus(centre, times(way, d));
            p[u] += (2. * x - 1.) * (half[0] + if lamp { 0.15 * d } else { 0. });
            p[v] += (2. * y - 1.) * (half[1] + if lamp { 0.15 * d } else { 0. });
            p
        };
        let n = match panes.len() {
            1 => 6,
            2 => 4,
            3..=4 => 3,
            _ => 2,
        };
        let mut depth = [[0.; 6]; 6];
        for (j, row) in depth.iter_mut().enumerate().take(n) {
            for (i, cell) in row.iter_mut().enumerate().take(n) {
                let x = (i as f64 + 0.5) / n as f64;
                let y = (j as f64 + 0.5) / n as f64;
                let a = point(x, y, 0.);
                let dir = less(point(x, y, 1.), a);
                *cell = trace(a, dir);
                if !lamp && *cell < 40. {
                    let r = 0.2 / n as f64;
                    let mut around = [(r, 0.), (-r, 0.), (0., r), (0., -r)]
                        .map(|(dx, dy)| trace(point(x + dx, y + dy, 0.), dir));
                    around.sort_by(f64::total_cmp);
                    if around[1] >= 40. {
                        *cell = around[1];
                    }
                }
            }
        }
        for j in 0..n {
            for i in 0..n {
                let mut reach = depth[j][i];
                if reach < 2. {
                    continue;
                }
                let mut right = i + 1;
                while right < n && (depth[j][right] - reach).abs() < 1. {
                    right += 1;
                }
                let mut bottom = j + 1;
                while bottom < n
                    && depth[bottom][i..right]
                        .iter()
                        .all(|d| (d - reach).abs() < 1.)
                {
                    bottom += 1;
                }
                for row in &mut depth[j..bottom] {
                    for cell in &mut row[i..right] {
                        reach = reach.min(*cell);
                        *cell = 0.;
                    }
                }
                let [x, y, w, h] = [i, j, right, bottom].map(|v| v as f64 / n as f64);
                let first = mesh.vertices.len() as u32;
                let corners = [
                    point(x, y, 0.),
                    point(w, h, 0.),
                    point(w, h, reach),
                    point(x, y, reach),
                ];
                let attrs = [
                    [0.3125, 0.875],
                    [x as f32, y as f32],
                    [w as f32, h as f32],
                    [axis as f32, random() as f32],
                ];
                for (k, at) in corners.into_iter().enumerate() {
                    mesh.vertices.push(Vertex {
                        at: less(at, body.home).map(|p| p as f32),
                        uv: RAY_UV[k],
                        light_uv: attrs[k],
                        color: [255; 4],
                    });
                }
                mesh.triangles
                    .extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
            }
        }
    }
    let (min, max) = crate::shape::limits(&body.parts);
    mesh.min = less(min, body.home).map(|x| x as f32);
    mesh.max = less(max, body.home).map(|x| x as f32);
    for v in &mesh.vertices {
        for k in 0..3 {
            mesh.min[k] = mesh.min[k].min(v.at[k]);
            mesh.max[k] = mesh.max[k].max(v.at[k]);
        }
    }
    mesh
}

pub(crate) const RAY_UV: [[f32; 2]; 4] = [
    [0.0078125, 0.0078125],
    [0.4921875, 0.0078125],
    [0.4921875, 0.4921875],
    [0.0078125, 0.4921875],
];

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn inside_and_outside_each_shaft() {
        use crate::vector::{cross, dot, sub};
        let scene = Plan::from_json(&json!({
            "lighting":"high","start":{"at":[0,0,0]},"exit":{"at":[640,0,0]},
            "rooms":[{"name":"main","min":[-1024,0,-1024],"max":[1024,768,1024]}]
        }))
        .unwrap();
        let world = Shape::new(&scene).unwrap();
        for (list, half, way, spread) in [
            ("rooms", [128., 0., 96.], [0., -1., 0.], 1.),
            ("rooms", [128., 0., 96.], [0.45, -1., -0.7], 1.),
            ("windows", [0., 64., 128.], [1., -0.36, 0.], 1.),
            ("windows", [96., 64., 0.], [0., -0.36, -1.], 1.),
            ("lights", [48., 0., 48.], [0., -1., 0.], 2.),
        ] {
            let place = Place {
                list,
                index: Some(0),
                part: None,
            };
            let b = beam(
                place,
                [80., 384., 250.],
                half,
                way,
                300.,
                "nxshaft302315".into(),
                spread,
            )
            .unwrap();

            let drawn = mesh(&b, &world, &scene);
            assert!(nxparse::content::valid_beam(drawn.vertices.len(), |i| {
                drawn.vertices[i].light_uv
            }));
            assert!((20..=160).contains(&drawn.vertices.len()));
            let inside = times(way, 150.).map(|v| v as f32);
            let mut out = Vec::new();
            for (eye, forward) in [
                (inside, [0., 1., 0.]),
                (inside, [1., 0., 0.]),
                (inside, [0., 0., -1.]),
                ([inside[0] - 620., inside[1], inside[2]], [1., 0., 0.]),
            ] {
                for quality in 0..=3 {
                    out.clear();
                    crate::volume::project(&drawn.vertices, eye, forward, quality, &mut out);
                    if quality == 0 {
                        assert!(out.is_empty());
                        continue;
                    }
                    assert!(!out.is_empty(), "{list} {eye:?} {forward:?} {quality}");
                    assert!(out.iter().any(|p| p.colour[0] > 0));
                    for tri in out.as_chunks::<3>().0 {
                        let d = tri.map(|p| sub(p.at, eye));
                        let face = cross(sub(d[1], d[0]), sub(d[2], d[0]));
                        let area = dot(face, face).sqrt();
                        assert!(dot(face, forward).abs() + 0.01 >= area * 0.55);
                        for p in tri {
                            for k in 0..3 {
                                assert!(
                                    (drawn.min[k] - 0.01..=drawn.max[k] + 0.01).contains(&p.at[k])
                                );
                            }
                        }
                        assert!(
                            tri.iter()
                                .all(|p| (0.5..1.).contains(&p.uv[1])
                                    && (0.0..1.).contains(&p.uv[0]))
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn a_manual_beam_without_a_lighting_file_keeps_its_mesh_and_image() {
        for mode in ["quarry", "game", "zlightmap"] {
            let plan = json!({
               "lighting":mode,"rooms":[{"name":"main","min":[-512,0,-512],"max":[512,512,512]}],
               "lights":[{"at":[0,448,0],"color":[1,1,1],"size":80,"power":1,"shaft":true}]
            });
            let scene = crate::geometry(&plan);
            let m = scene
                .movers
                .iter()
                .find(|m| m.zone.skin.starts_with("nxshaft"))
                .unwrap();
            assert_eq!(m.zone.skin, "nxshaft343434");
            assert_eq!(m.mesh.triangles.len(), 10);
            assert!(
                m.mesh
                    .vertices
                    .iter()
                    .all(|v| v.light_uv == [0.3125, 0.84375])
            );
            let picture = image(&m.zone.skin).unwrap();
            assert_ne!(picture.pixels, image("nxshaftv343434").unwrap().pixels);
        }
    }

    #[test]
    fn a_post_near_the_opening_does_not_block_a_whole_cell_but_a_bar_does() {
        for (width, blocked) in [(6, false), (64, true)] {
            let plan = Plan::from_json(&json!({
                "lighting":"high","start":{"at":[0,0,0]},"exit":{"at":[400,0,0]},
                "rooms":[{"name":"hall","min":[-640,0,-640],"max":[640,512,640]}],
                "blocks":[{"min":[74,400,80-width],"max":[86,502,80+width]}]
            }))
            .unwrap();
            let world = Shape::new(&plan).unwrap();
            let opening = beam(
                plan.place("rooms", 0),
                [0., 510., 0.],
                [480., 0., 480.],
                [0., -1., 0.],
                510.,
                "nxshaftvffffff".into(),
                1.,
            )
            .unwrap();
            let drawn = mesh(&opening, &world, &plan);
            let cells = &drawn.vertices[16..];
            assert!(!cells.is_empty());
            let short = cells.as_chunks::<4>().0.iter().any(|q| q[2].at[1] > -40.);
            assert_eq!(short, blocked);
        }
    }

    #[test]
    fn a_crate_shortens_only_the_light_above_it() {
        let scene = crate::geometry(&json!({"lighting":"high","rooms":[
            {"name":"main","min":[-640,0,-640],"max":[640,512,640]},
            {"name":"roof","min":[-192,512,-192],"max":[192,576,192],"shaft":true}],
            "blocks":[{"min":[0,0,-192],"max":[192,224,192]}]}));
        let m = scene
            .movers
            .iter()
            .find(|m| m.zone.skin.starts_with("nxshaft"))
            .unwrap();
        let mut ends = m.mesh.vertices[16..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|q| (q[2].at[1] + m.zone.at[1]).round() as i32)
            .collect::<Vec<_>>();
        ends.sort();
        assert_eq!(ends, [1, 225]);
    }

    #[test]
    fn lamp_rays_land_on_the_first_receiver_beyond_the_radius() {
        let scene = crate::geometry(&json!({"lighting":"high",
            "rooms":[{"name":"hall","min":[-640,0,-640],"max":[640,1600,640]}],
            "lights":[{"at":[0,1400,0],"size":64,"shaft":true,"radius":760}],
            "blocks":[{"min":[0,0,-384],"max":[384,224,384]}],
            "triggers":[{"kind":"topwater","min":[-384,0,0],"max":[0,96,384]}]}));
        let m = scene
            .movers
            .iter()
            .find(|m| m.zone.skin.starts_with("nxshaftv"))
            .unwrap();
        let mut landings: Vec<_> = m.mesh.vertices[16..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|q| (q[2].at[1] + m.zone.at[1]).round() as i32)
            .collect();
        landings.sort();
        landings.dedup();
        assert_eq!(landings, [1, 97, 225]);
    }

    #[test]
    fn narrow_and_wide_lamps_keep_light_at_mid_height_and_near_the_floor() {
        for (height, size) in [(1400, 48), (400, 280), (820, 96)] {
            let scene = crate::geometry(&json!({"lighting":"high",
                "rooms":[{"name":"hall","min":[-1600,0,-1600],"max":[1600,1600,1600]}],
                "lights":[{"at":[0,height,0],"size":size,"shaft":true,"radius":880}]}));
            let m = scene
                .movers
                .iter()
                .find(|m| m.zone.skin.starts_with("nxshaftv"))
                .unwrap();
            let length = height as f32 - 1.;
            let mut out = Vec::new();
            for quality in [2, 3] {
                let eye = [0., 141. - height as f32, 1400.];
                crate::volume::project(
                    &m.mesh.vertices,
                    eye,
                    [0., 0.4, -0.9165151],
                    quality,
                    &mut out,
                );
                let intensity = |at: f32| {
                    out.iter()
                        .filter(|v| (v.at[1] + at).abs() < 0.1)
                        .map(|v| u32::from(v.colour[0]))
                        .max()
                        .unwrap_or_default()
                };
                let top = intensity(40_f32.min(length * 0.08));
                let middle = intensity(length * 0.5);
                let foot = intensity(length - 40_f32.min(length * 0.10));
                assert!(top > middle && middle * 3 >= top * 2);
                assert!(middle > foot && foot * 3 >= top);
                assert_eq!(intensity(length), 0);
                out.clear();
                crate::volume::project(
                    &m.mesh.vertices,
                    [0., eye[1], 0.],
                    [0., 0., -1.],
                    quality,
                    &mut out,
                );
                assert!(out.iter().any(|p| p.colour[0] > 100));
                out.clear();
            }
        }
    }

    #[test]
    fn light_towards_the_opening_and_dark_edges() {
        for mode in [Lighting::Old, Lighting::Normal, Lighting::High] {
            let colour = [0.35, 0.55, 1.];
            let img = image(&name(colour, mode)).unwrap();
            let rgb = |x, y| img.pixels[y * SIDE + x];
            for y in [0, 63, 64, 127] {
                assert_eq!(rgb(64, y), [0, 0, 0, 255]);
            }
            assert!(rgb(64, 96)[2] > rgb(0, 96)[2]);
            assert!(rgb(32, 25)[2] > rgb(32, 52)[2]);
            assert!(rgb(32, 25)[0] < rgb(32, 25)[2]);
        }
    }

    #[test]
    fn a_bar_splits_the_opening_and_beams_end_at_the_floor() {
        let mut plan = json!({
            "lighting":"normal","rooms":[{"name":"hall","min":[-512,0,-512],"max":[512,384,512]},
            {"name":"roof","min":[-160,384,-128],"max":[160,448,128],"shaft":true}],
            "blocks":[{"min":[-14,384,-128],"max":[14,432,128]}]});
        let scene = crate::geometry(&plan);
        let beams: Vec<_> = scene
            .movers
            .iter()
            .filter(|m| m.zone.skin.starts_with("nxshaft"))
            .collect();
        assert_eq!(beams.len(), 1, "{:?}", scene.problems);
        for m in beams {
            let [x, y, _] = m.zone.at;
            assert_eq!(m.mesh.triangles.len(), 12);
            for i in 8..m.mesh.triangles.len() {
                let xs = m.mesh.corners(i).map(|v| x + v.at[0]);
                assert!(xs.iter().all(|&p| p <= -14.) || xs.iter().all(|&p| p >= 14.));
            }
            assert!((0.0..=3.).contains(&(y + m.mesh.min[1])));
        }
        plan["lighting"] = json!("off");
        assert!(crate::geometry(&plan).shafts.is_empty());
    }

    #[test]
    fn automatic_needs_a_source_and_a_dark_receiver() {
        let mut plan = json!({
            "lighting":"normal","ambient":[0.04,0.04,0.06],
            "start":{"at":[0,0,0]},"exit":{"at":[320,0,0]},
            "sky":{"sun":[1,0.9,0.8]},
            "rooms":[{"name":"inside","min":[-512,0,-512],"max":[512,768,512]},
                     {"name":"outside","min":[640,0,-512],"max":[1152,768,512],"sky":0},
                     {"name":"opening","min":[-120,768,-120],"max":[120,832,120],"sky":0}],
            "windows":[{"from":"inside","to":"outside","width":192}],
            "lights":[{"at":[-224,640,0],"lamp":"lightsquare"},{"at":[128,360,0],"lamp":"lightsquare"}]});
        let count = |p: &serde_json::Value| crate::geometry(p).shafts.len();
        let mut explicit = plan.clone();
        explicit["windows"][0]["shaft"] = json!(true);
        let selected = |p| sources(&Plan::from_json(p).unwrap()).windows;
        assert_eq!(selected(&explicit), selected(&plan));
        assert_eq!(count(&plan), 3);
        for level in ["quarry", "game", "zlightmap", "off"] {
            plan["lighting"] = json!(level);
            assert_eq!(count(&plan), 0);
        }
        plan["lighting"] = json!("high");
        plan["lights"][0]["shaft"] = json!(false);
        plan["windows"][0]["shaft"] = json!("off");
        assert_eq!(count(&plan), 1);
        plan["ambient"] = json!([0.6, 0.6, 0.6]);
        assert_eq!(count(&plan), 0);
        plan["lights"][1]["shaft"] = json!("on");
        assert_eq!(count(&plan), 1);
        plan["lights"][1]["shaft"] = json!("typo");
        assert!(Plan::from_json(&plan).is_err());
    }

    #[test]
    fn shafts_are_painted_but_never_make_a_solid_or_a_pick_target() {
        let mut plan = json!({
            "lighting":"normal","start":{"at":[0,0,0]},"exit":{"at":[640,0,0]},
            "rooms":[{"name":"first","min":[-256,0,-256],"max":[256,384,256]},
                     {"name":"second","min":[384,0,-256],"max":[896,384,256]},
                     {"name":"skylight","min":[-128,384,-128],"max":[128,448,128]}],
            "windows":[{"from":"first","to":"second","width":192}],
            "lights":[{"at":[-160,300,0],"color":[1,0.1,0.1],"size":48,"lamp":"lightsquare"}]});
        let original = crate::geometry(&plan);
        for (list, index) in [("rooms", 2), ("windows", 0), ("lights", 0)] {
            plan[list][index]["shaft"] = json!(true);
        }
        let lit = crate::geometry(&plan);
        assert_eq!(original.solids, lit.solids);
        let beams: Vec<_> = lit
            .movers
            .iter()
            .filter(|m| m.zone.place.is_none())
            .collect();
        assert_eq!(beams.len(), 3, "{:?}", lit.problems);
        for beam in beams {
            assert_eq!(beam.zone.kind, "addmover");
            assert!((10..=80).contains(&beam.mesh.triangles.len()));
            assert_eq!(beam.mesh.vertices.len(), beam.mesh.triangles.len() * 2);
            assert!(image(&beam.zone.skin).is_some());
            if beam.zone.at[0] == -160.0 {
                assert!(beam.zone.at[1] > 300.0);
            }
        }
        let plan_read = Plan::from_json(&plan).unwrap();
        assert_eq!(crate::pictures(&plan_read).len(), 2);
        let files = crate::map_files(&plan_read).unwrap();
        let map = crate::read_files(&files).unwrap();
        assert_eq!(
            map.zones_of("mover")
                .filter(|z| z.kind == "addmover")
                .count(),
            3
        );
        plan["lighting"] = json!("off");
        assert_eq!(original.movers.len(), crate::geometry(&plan).movers.len());
    }
}
