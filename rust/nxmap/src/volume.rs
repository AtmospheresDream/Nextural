mod lamp;

use crate::rays::RayCorner;
use crate::vector::{add, dot, scaled, sub};
use crate::{Vec3, Vertex};

#[derive(Clone, Copy, Default)]
struct Point {
    at: Vec3,
    uv: [f32; 2],
    depth: f32,
    light: f32,
}

fn fade(value: f32) -> f32 {
    let t = value.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn section(p: &[Point; 8], mask: u8, z: f32, power: f32, eye: Vec3, out: &mut Vec<RayCorner>) {
    const EDGES: [(usize, usize, u8); 12] = [
        (0, 1, 5),
        (1, 2, 9),
        (2, 3, 17),
        (3, 0, 33),
        (4, 5, 6),
        (5, 6, 10),
        (6, 7, 18),
        (7, 4, 34),
        (0, 4, 36),
        (1, 5, 12),
        (2, 6, 24),
        (3, 7, 48),
    ];
    let empty = RayCorner {
        at: [0.; 3],
        uv: [0.; 2],
        colour: [0; 4],
    };
    let mut corners = [(0u8, empty); 6];
    let mut n = 0;
    for (i, j, faces) in EDGES {
        if ((mask >> i) ^ (mask >> j)) & 1 == 0 {
            continue;
        }
        if n == corners.len() {
            return;
        }
        let (a, b) = (p[i], p[j]);
        let t = (z - a.depth) / (b.depth - a.depth);
        let at = add(a.at, scaled(sub(b.at, a.at), t));
        let view = sub(at, eye);
        let facing = fade((z / dot(view, view).sqrt() - 0.015) / 0.1);
        let value = (facing * power * (a.light + (b.light - a.light) * t)).round() as u8;
        let uv = [0, 1].map(|k| a.uv[k] + (b.uv[k] - a.uv[k]) * t);
        corners[n] = (
            faces,
            RayCorner {
                at,
                uv: [0.0078125 + uv[0] * 0.984375, 0.5078125 + uv[1] * 0.484375],
                colour: [value, value, value, 255],
            },
        );
        n += 1;
    }
    for i in 1..n {
        let Some(j) = (i..n).find(|&j| corners[j].0 & corners[i - 1].0 != 0) else {
            return;
        };
        corners.swap(i, j);
    }
    for i in 2..n {
        out.extend([corners[0].1, corners[i - 1].1, corners[i].1]);
    }
}

#[derive(Default)]
struct Planes {
    cone: Option<lamp::Cone>,
    end: usize,
    normal: Vec3,
    margin: f32,
    aligned: f32,
    step: f32,
    from: f32,
    gain: f32,
    reach: f32,
}

impl Planes {
    fn for_pane(cells: &[[Vertex; 4]], eye: Vec3, forward: Vec3, lamp: bool, quality: u8) -> Self {
        let q = cells[0];
        let a = q[3].light_uv[0] as usize;
        let (u, v) = ((a + 1) % 3, (a + 2) % 3);
        let [lo, hi] = [q[1].light_uv, q[2].light_uv];
        let [start, x, end, y] = q.map(|p| p.at);
        let mut size = scaled(sub(x, start), 0.5);
        let mut source = add(start, size);
        let mut delta = scaled(sub(add(y, end), add(start, x)), 0.5);
        for (d, k) in [u, v].into_iter().enumerate() {
            size[k] /= hi[d] - lo[d];
            source[k] = start[k] + (1. - 2. * lo[d]) * size[k];
            if lamp {
                delta[k] = 0.;
            }
        }
        let mut reach = delta[a].abs();
        let mut end = 1;
        for cell in &cells[1..] {
            let low = cell[1].light_uv;
            if low == [0.; 2]
                || cell[3].light_uv[0] != a as f32
                || (cell[0].at[a] - source[a]).abs() > 0.1
                || [u, v].into_iter().enumerate().any(|(d, k)| {
                    let expected = source[k] + (2. * low[d] - 1.) * size[k];
                    (cell[0].at[k] - expected).abs() > 0.1
                })
            {
                break;
            }
            end += 1;
            reach = reach.max((cell[3].at[a] - cell[0].at[a]).abs().min(4097.));
        }
        let extent = scaled(delta, reach / delta[a].abs());
        let axis = scaled(delta, 1. / dot(delta, delta).sqrt());
        if lamp {
            let cone = lamp::Cone::new(
                sub(source, eye),
                axis,
                (size[u] * size[v]).sqrt(),
                reach,
                forward,
                quality,
            );
            return Self {
                end,
                margin: cone.margin,
                cone: Some(cone),
                ..Self::default()
            };
        }
        let axial = dot(axis, forward);
        let centre = sub(add(source, scaled(extent, 0.5)), eye);
        let side = sub(centre, scaled(axis, dot(axis, centre)));
        let facing = fade((dot(side, side).sqrt() - 90.) / 205.);
        let turn = facing * fade((0.87 - axial.abs()) / 0.25);
        let normal = sub(forward, scaled(axis, turn * axial));
        let normal = scaled(normal, 1. / dot(normal, normal).sqrt());
        let aligned =
            fade((axial.abs() - 0.77) / 0.14) * fade((1650. - dot(centre, centre).sqrt()) / 700.);
        let margin = if quality <= 2 { 0.125 } else { 0.095 };
        let margin = margin * (1. - 0.6 * aligned);

        let depth = dot(sub(source, eye), normal);
        let foot = depth + dot(extent, normal);
        let radius = (size[u] * normal[u].abs() + size[v] * normal[v].abs()) * (1. - 2. * margin);
        let close = (depth - radius).min(foot - radius);
        let span = (depth + radius).max(foot + radius) - close.max(0.);
        let distant = fade((close - 720.) / 1950.);
        let samples = {
            let base = match quality {
                1 => 1.,
                2 => 1.17,
                _ => 2.35,
            };
            base * (0.85 + 0.32 * fade(close / 850.)) * (1. - 0.26 * distant)
        };
        let fixed = if quality == 3 { 132. } else { 258. };
        let step = (span / samples) * (1. - aligned) + fixed * aligned;
        let from = close.max(0.) * (1. - aligned);

        let gain = if quality == 1 { 0.72 } else { 2.20 };

        let gain = gain
            * step
            * (1. + 0.35 * (-axial).max(0.).powi(4) + 0.7 * turn * axial * axial)
            * fade((4608. - close) / 1024.);
        Self {
            cone: None,
            end,
            normal,
            margin,
            aligned,
            step,
            from,
            gain,
            reach,
        }
    }
}

pub(crate) fn project(
    vertices: &[Vertex],
    eye: Vec3,
    forward: Vec3,
    quality: u8,
    out: &mut Vec<RayCorner>,
) {
    if quality == 0
        || !(0.98..=1.02).contains(&dot(forward, forward))
        || !eye.iter().all(|v| v.is_finite())
    {
        return;
    }
    let Some(cells) = vertices.as_chunks::<4>().0.get(4..) else {
        return;
    };
    let cells = &cells[..cells.len().min(36)];
    let lamp = vertices[3].light_uv[0] < 0.;
    let mut planes = Planes::default();
    for (index, q) in cells.iter().enumerate() {
        if q[0].light_uv != [0.3125, 0.875] || !q.iter().all(|v| v.at.iter().all(|x| x.abs() < 2e6))
        {
            continue;
        }
        let [id, seed] = q[3].light_uv;
        if !matches!(id, 0. | 1. | 2.) || !(0.0..=1.).contains(&seed) {
            continue;
        }
        let a = id as usize;
        let (u, v) = ((a + 1) % 3, (a + 2) % 3);
        let [lo, hi] = [q[1].light_uv, q[2].light_uv];
        if !(0..2).all(|i| lo[i] >= 0. && hi[i] <= 1. && hi[i] - lo[i] > 0.01) {
            continue;
        }
        let [start, x, end, y] = q.map(|p| p.at);
        let half = scaled(sub(x, start), 0.5);
        let bottom = scaled(sub(end, y), 0.5);
        let delta = scaled(sub(add(y, end), add(start, x)), 0.5);
        let length = delta[a].abs();
        if !(1.0..=4097.).contains(&length)
            || ![half, bottom]
                .iter()
                .all(|h| h[a].abs() < 0.1 && h[u] > 0. && h[v] > 0. && h[u].max(h[v]) < 65536.)
        {
            continue;
        }
        if index >= planes.end {
            planes = Planes::for_pane(&cells[index..], eye, forward, lamp, quality);
            planes.end += index;
        }
        let Planes {
            normal,
            margin,
            aligned,
            step,
            from,
            gain,
            ..
        } = planes;
        if planes.cone.is_none() && step <= 0. {
            continue;
        }
        if (0..2).any(|d| hi[d] <= margin || lo[d] >= 1. - margin) {
            continue;
        }
        let mut close = f32::MAX;
        let mut far = f32::MIN;
        let mut corners = [Point::default(); 8];
        for (i, p) in corners.iter_mut().enumerate() {
            let mut at = if i < 4 { start } else { y };
            let h = if i < 4 { half } else { bottom };
            let mut uv = lo;
            for (k, d, set) in [(u, 0, matches!(i % 4, 1 | 2)), (v, 1, i % 4 >= 2)] {
                let low = (margin - lo[d]).max(0.) / (hi[d] - lo[d]);
                let high = (hi[d] + margin - 1.).max(0.) / (hi[d] - lo[d]);
                at[k] += 2. * h[k] * if set { 1. - high } else { low };
                if set {
                    uv[d] = hi[d];
                }
                uv[d] = ((uv[d] - margin) / (1. - 2. * margin)).clamp(0., 1.);
                if quality == 1 {
                    uv[d] = 0.09 + 0.82 * uv[d];
                }
                if (vertices[6].light_uv[0] * 4.) as u8 & (1 << d) != 0 {
                    uv[d] = 1. - uv[d];
                }
            }
            let depth = dot(sub(at, eye), normal);
            close = close.min(depth);
            far = far.max(depth);
            *p = Point {
                at,
                uv,
                depth,
                light: 0.,
            };
        }
        if let Some(cone) = &planes.cone {
            cone.draw(&corners, length, eye, out);
            continue;
        }
        if far <= 2. || close >= 4608. {
            continue;
        }
        let w = (half[u] + bottom[u]) / (hi[0] - lo[0]);
        let h = (half[v] + bottom[v]) / (hi[1] - lo[1]);
        let width = (w * h).sqrt().clamp(48., 930.);
        let count = (((far - from) / step) + 0.5).floor().min(12.) as usize;
        let first = (((close - from) / step) - 0.5).ceil().max(0.) as usize;
        let broad = fade((width - 576.) / 320.);
        let sky = if a == 1 && delta[a] < 0. {
            broad * fade((forward[1] - 0.55) / 0.25)
        } else {
            0.
        };
        let overhead = sky * aligned;
        let density_width = width + (410. - width) * overhead;
        let strength = (gain / density_width.max(385.)).min(1.) * fade(length / 40.);
        let mut block = corners;
        let top = 0.09 + aligned.max(sky) * ((72. / length).min(0.27) - 0.09);
        let knee = 0.74 + 0.16 * overhead;
        let falloff = (knee - top) * length / (planes.reach * knee).max(968.);
        let light = 0.56 + sky * 0.44 * (1. - falloff);
        for (t, l) in [(top, 1.), (knee, light), (1., 0.)] {
            for i in 0..4 {
                let b = corners[i];
                let c = corners[i + 4];
                block[i + 4] = Point {
                    at: add(b.at, scaled(sub(c.at, b.at), t)),
                    depth: b.depth + (c.depth - b.depth) * t,
                    light: l,
                    uv: b.uv,
                };
            }
            for j in first..count {
                let z = from + (j as f32 + 0.5) * step;
                if z <= 1. {
                    continue;
                }
                if z >= far {
                    break;
                }
                let mask = block
                    .iter()
                    .enumerate()
                    .fold(0u8, |acc, (i, p)| acc | (u8::from(p.depth < z) << i));
                if mask == 0 || mask == 255 {
                    continue;
                }
                let power = 255. * strength * fade(z / 88.) * (1. - aligned * 0.15);
                let edge = (z - close).min(far - z);
                let coverage = 1. - broad * (1. - fade(edge / (width / 128.)));
                section(&block, mask, z, power * coverage, eye, out);
            }
            block.copy_within(4..8, 0);
        }
    }
}
