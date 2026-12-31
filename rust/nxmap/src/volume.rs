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
        let target = sub(source, eye);
        let to_light = scaled(target, 1. / dot(target, target).sqrt().max(1.));
        let alignment = fade((dot(axis, forward).abs() - 0.8) / 0.12)
            * fade((dot(to_light, forward) - 0.42) / 0.32)
            * fade((dot(to_light, axis).abs() - 0.48) / 0.30);
        let view = add(scaled(forward, 1. - alignment), scaled(to_light, alignment));
        let forward = scaled(view, 1. / dot(view, view).sqrt());
        let centre = sub(add(source, scaled(extent, 0.5)), eye);
        let side = sub(centre, scaled(axis, dot(axis, centre)));
        let distance = dot(side, side).sqrt();
        let minor = size[u].min(size[v]);
        let towards = dot(centre, forward) / dot(centre, centre).sqrt().max(0.01);
        let turn = fade((distance / minor.max(144.) - 1.25) / 0.5) * fade((towards - 0.1) / 0.3);
        let radial = scaled(side, 1. / distance.max(0.01));
        let normal = add(scaled(forward, 1. - turn), scaled(radial, turn));
        let normal = scaled(normal, 1. / dot(normal, normal).sqrt().max(0.01));
        let axial = dot(axis, normal);
        let aligned = fade((axial.abs() - 0.77) / 0.14);
        let margin = 0.125 * (1. - 0.6 * aligned);

        let depth = dot(sub(source, eye), normal);
        let foot = depth + dot(extent, normal);
        let radius = (size[u] * normal[u].abs() + size[v] * normal[v].abs()) * (1. - 2. * margin);
        let close = (depth - radius).min(foot - radius);
        let span = (depth + radius).max(foot + radius) - close.max(0.);
        let distant = fade((close - 720.) / 1950.);
        let samples = 1.17 * (0.85 + 0.32 * fade(close / 850.)) * (1. - 0.26 * distant);
        let coarse = span / samples;
        let spacing = if quality == 3 {
            (minor * 0.55).clamp(28., 110.)
        } else {
            minor.clamp(28., 152.)
        };
        let spacing = spacing * (0.35 + 0.65 * fade(axial.abs() / 0.7));
        let across = fade((foot - depth).abs() / (0.35 * spacing));
        let step = coarse - (coarse - spacing).max(0.) * across;
        let from = close.max(0.) + 0.5 * (span - samples * step);
        let gain = if quality == 1 { 0.9 } else { 2.20 };
        let gain =
            gain * step * (1. + 0.35 * (-axial).max(0.).powi(4)) * fade((4608. - close) / 1024.);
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

#[cfg(test)]
pub(crate) fn project(
    vertices: &[Vertex],
    eye: Vec3,
    forward: Vec3,
    quality: u8,
    out: &mut Vec<RayCorner>,
) {
    let _ = render(
        vertices,
        eye,
        forward,
        quality,
        out,
        &mut crate::rays::Frame::default(),
    );
}

pub(crate) fn render(
    vertices: &[Vertex],
    eye: Vec3,
    forward: Vec3,
    quality: u8,
    out: &mut Vec<RayCorner>,
    frame: &mut crate::rays::Frame,
) -> Option<()> {
    if quality == 0
        || !(0.98..=1.02).contains(&dot(forward, forward))
        || !eye.iter().all(|v| v.is_finite())
    {
        return Some(());
    }
    if !nxparse::content::valid_beam(vertices.len(), |i| vertices[i].light_uv) {
        return Some(());
    }
    let cells = &vertices.as_chunks::<4>().0[4..];
    let lamp = vertices[3].light_uv[0] < 0.;
    let mut first = 0;
    while first < cells.len() {
        let q = cells[first];
        let a = q[3].light_uv[0] as usize;
        let (u, v) = ((a + 1) % 3, (a + 2) % 3);
        let [start, x, end, y] = q.map(|p| p.at);
        let half = scaled(sub(x, start), 0.5);
        let bottom = scaled(sub(end, y), 0.5);
        let delta = scaled(sub(add(y, end), add(start, x)), 0.5);
        if !(1.0..=4097.).contains(&delta[a].abs())
            || ![half, bottom]
                .iter()
                .all(|h| h[a].abs() < 0.1 && h[u] > 0. && h[v] > 0. && h[u].max(h[v]) < 65536.)
        {
            first += 1;
            continue;
        }
        let planes = Planes::for_pane(&cells[first..], eye, forward, lamp, quality);
        let pane = &cells[first..first + planes.end];
        first += planes.end;
        if !lamp && planes.step <= 0. {
            continue;
        }
        let lo = q[1].light_uv;
        let hi = q[2].light_uv;
        let size = [half[u] / (hi[0] - lo[0]), half[v] / (hi[1] - lo[1])];
        let width = (2. * (size[0] * size[1]).sqrt()).clamp(48., 930.);
        let way = scaled(delta, 1. / delta[a].abs());
        let grid = Grid::new(pane, a);
        frame.charge(grid.n * grid.n * if lamp { 9 } else { 1 })?;
        let margin = planes.margin;
        let flip = (vertices[6].light_uv[0] * 4.) as u8;
        let screen = frame.screen;
        let clip = |at| {
            let p = sub(at, eye);
            let x = dot(p, screen[0]);
            let y = dot(p, screen[1]);
            let z = dot(p, forward) + 1.;
            u8::from(x > z)
                | (u8::from(-x > z) << 1)
                | (u8::from(y > z) << 2)
                | (u8::from(-y > z) << 3)
        };
        let column = |i: usize, j: usize| {
            let length = grid.lengths[j][i];
            let coords = [i, j].map(|k| (k as f32 / grid.n as f32).clamp(margin, 1. - margin));
            let mut at = start;
            let mut dir = way;
            let mut uv = coords;
            for (d, k) in [u, v].into_iter().enumerate() {
                at[k] += 2. * size[d] * (coords[d] - lo[d]);
                if lamp {
                    dir[k] = 0.15 * (2. * coords[d] - 1.);
                }
                uv[d] = ((coords[d] - margin) / (1. - 2. * margin)).clamp(0., 1.);
                if flip & (1 << d) != 0 {
                    uv[d] = 1. - uv[d];
                }
            }

            let point = |at| Point {
                at,
                uv,
                depth: dot(sub(at, eye), planes.normal),
                light: 0.,
            };
            let distance = if lamp { length } else { planes.reach };
            let end = add(at, scaled(dir, distance));
            Column {
                head: point(at),
                foot: point(end),
                outside: clip(at) & clip(end),
                length,
            }
        };
        let mut row = [Column::default(); SIDE];
        for (i, p) in row.iter_mut().enumerate().take(grid.n + 1) {
            *p = column(i, 0);
        }
        for j in 1..=grid.n {
            let mut left = row[0];
            row[0] = column(0, j);
            for i in 1..=grid.n {
                let patch = [left, row[i], column(i, j), row[i - 1]];
                left = row[i];
                row[i] = patch[2];
                if patch.iter().fold(15, |mask, p| mask & p.outside) != 0 {
                    continue;
                }
                if patch[0].head.uv[0] == patch[1].head.uv[0]
                    || patch[0].head.uv[1] == patch[3].head.uv[1]
                {
                    continue;
                }
                let corners = std::array::from_fn(|k| {
                    if k < 4 {
                        patch[k].head
                    } else {
                        patch[k - 4].foot
                    }
                });
                let lengths = patch.map(|p| p.length);
                if let Some(cone) = &planes.cone {
                    cone.draw(&corners, lengths, eye, out);
                } else {
                    planes.draw(&corners, lengths, width, eye, out, frame)?;
                }
            }
        }
    }
    Some(())
}

#[derive(Clone, Copy, Default)]
struct Column {
    outside: u8,
    head: Point,
    foot: Point,
    length: f32,
}

const SIDE: usize = 2 * 6 + 1;

struct Grid {
    n: usize,
    lengths: [[f32; SIDE]; SIDE],
}

impl Grid {
    fn new(pane: &[[Vertex; 4]], axis: usize) -> Self {
        let n = (1..=6)
            .find(|&n| {
                pane.iter().all(|q| {
                    q[1..=2].iter().flat_map(|v| v.light_uv).all(|x| {
                        let t = x * n as f32;
                        (t - t.round()).abs() < 0.001
                    })
                })
            })
            .unwrap_or(6);
        let n = if n == 1 { 1 } else { 2 * n };
        let mut lengths = [[0.; SIDE]; SIDE];
        for q in pane {
            let reach = (q[3].at[axis] - q[0].at[axis]).abs().clamp(1., 4097.);
            let index = |x: f32| (x * n as f32).round() as usize;
            let [left, top] = q[1].light_uv.map(index);
            let [right, bottom] = q[2].light_uv.map(index);
            for row in &mut lengths[top..=bottom] {
                for col in &mut row[left..=right] {
                    if *col == 0. || reach < *col {
                        *col = reach;
                    }
                }
            }
        }
        Self { n, lengths }
    }
}

impl Planes {
    fn draw(
        &self,
        corners: &[Point; 8],
        lengths: [f32; 4],
        width: f32,
        eye: Vec3,
        out: &mut Vec<RayCorner>,
        frame: &mut crate::rays::Frame,
    ) -> Option<()> {
        let Self {
            step,
            from,
            aligned,
            gain,
            ..
        } = *self;
        let close = corners.iter().map(|p| p.depth).fold(f32::MAX, f32::min);
        let far = corners.iter().map(|p| p.depth).fold(f32::MIN, f32::max);
        if far <= 2. || close >= 4608. {
            return Some(());
        }
        let count = (((far.min(4608.) - from) / step) + 0.5).floor() as i32;
        let first = (((close.max(1.) - from) / step) - 0.5).ceil() as i32;
        if first >= count {
            return Some(());
        }
        let sky = fade((width - 576.) / 320.) * fade((self.normal[1] - 0.55) / 0.25);
        let overhead = sky * aligned;
        let density_width = width + (410. - width) * overhead;
        let strength = (gain / density_width.max(385.)).min(1.);
        let mut block = *corners;
        let knee = 0.74 + 0.16 * overhead;
        let top = 0.09 + aligned.max(sky) * ((72. / self.reach).min(0.27) - 0.09);
        let falloff = (knee - top) * self.reach / (self.reach * knee).max(968.);
        let light = 0.56 + sky * 0.44 * (1. - falloff);
        let mut bands = [top; 9];
        for (pair, length) in bands[1..].as_chunks_mut::<2>().0.iter_mut().zip(lengths) {
            let end = length / self.reach;
            pair[0] = if end >= 0.999 { knee } else { 0.5 * end };
            pair[1] = end;
        }
        bands.sort_unstable_by(f32::total_cmp);
        let mut previous = 0.;
        for t in bands {
            if t <= previous {
                continue;
            }
            let blend = ((t - top) / (knee - top)).clamp(0., 1.);
            let level = (1. + (light - 1.) * blend) * (t / top).min(1.);
            for i in 0..4 {
                let length = lengths[i];
                let start_fade = if length >= 0.999 * self.reach {
                    knee
                } else {
                    0.5
                };
                let visible = ((length - t * self.reach) / ((1. - start_fade) * length).max(0.01))
                    .clamp(0., 1.);
                let b = corners[i];
                let c = corners[i + 4];
                block[i + 4] = Point {
                    at: add(b.at, scaled(sub(c.at, b.at), t)),
                    depth: b.depth + (c.depth - b.depth) * t,
                    light: level * visible * fade(length / 40.),
                    uv: b.uv,
                };
            }
            previous = t;
            frame.charge(count.abs_diff(first) as usize)?;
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
                section(&block, mask, z, power, eye, out);
            }
            block.copy_within(4..8, 0);
        }
        Some(())
    }
}
