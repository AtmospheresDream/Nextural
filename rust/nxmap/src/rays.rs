use crate::vector::{add, cross, dot, scaled, sub};
use crate::{Vec3, Vertex};

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct RayCorner {
    pub at: Vec3,
    pub uv: [f32; 2],
    pub colour: [u8; 4],
}

fn length(v: Vec3) -> f32 {
    dot(v, v).sqrt().max(0.001)
}
fn unit(v: Vec3) -> Vec3 {
    scaled(v, 1. / length(v))
}
fn fade(x: f32) -> f32 {
    let v = x.clamp(0., 1.);
    v * v * (3. - 2. * v)
}

fn sprite(out: &mut Vec<RayCorner>, a: Vec3, b: Vec3, side: Vec3, strength: f32, spot: bool) {
    if strength < 0.018 {
        return;
    }
    let c = (strength * 230.).min(255.) as u8;
    let points = [sub(a, side), add(a, side), add(b, side), sub(b, side)];
    let uv = crate::shaft::RAY_UV;
    for i in [0, 1, 2, 0, 2, 3] {
        out.push(RayCorner {
            at: points[i],
            uv: [uv[i][0] + if spot { 0.5 } else { 0. }, uv[i][1]],
            colour: [c, c, c, 255],
        });
    }
}

pub fn project(
    vertices: &[Vertex],
    eye: Vec3,
    forward: Vec3,
    time: f32,
    quality: u8,
    out: &mut Vec<RayCorner>,
) {
    Frame::default().project(vertices, eye, forward, time, quality, out);
}

#[derive(Default)]
pub(crate) struct Frame {
    work: usize,
    draws: usize,
    pub(crate) screen: [Vec3; 2],
}

impl Frame {
    const LIMIT: usize = 32768;

    pub(crate) fn next_frame(&mut self) {
        self.draws = 0;
        if self.work <= Self::LIMIT {
            self.work = 0;
        }
    }

    pub(crate) fn charge(&mut self, cost: usize) -> Option<()> {
        self.work = self.work.saturating_add(cost);
        (self.work <= Self::LIMIT).then_some(())
    }

    pub(crate) fn project(
        &mut self,
        vertices: &[Vertex],
        eye: Vec3,
        forward: Vec3,
        time: f32,
        quality: u8,
        out: &mut Vec<RayCorner>,
    ) {
        out.clear();
        if self.draws >= nxparse::content::ZONES_MAX {
            return;
        }
        self.draws += 1;
        if !(16..=160).contains(&vertices.len())
            || !matches!(quality, 1..=3)
            || !(0.0..=1e9).contains(&time)
            || !eye.iter().all(|v| v.abs() <= 1e7)
            || !(0.98..=1.02).contains(&dot(forward, forward))
            || vertices.iter().any(|v| {
                v.at.iter()
                    .chain(&v.uv)
                    .any(|x| !x.is_finite() || x.abs() > 1_000_000.)
            })
        {
            return;
        }
        let quality = quality.min(vertices[3].light_uv[1] as u8);
        if self.work > Self::LIMIT
            || crate::volume::render(vertices, eye, forward, quality, out, self).is_none()
        {
            out.clear();
            if nxparse::content::valid_beam(vertices.len(), |i| vertices[i].light_uv) {
                for ray in vertices[..16].as_chunks::<4>().0 {
                    let start = scaled(add(ray[0].at, ray[1].at), 0.5);
                    let end = scaled(add(ray[2].at, ray[3].at), 0.5);
                    let side = cross(sub(end, start), sub(eye, start));
                    let width = ray[2].light_uv[1];
                    sprite(out, start, end, scaled(unit(side), width), 0.18, false);
                }
            }
            return;
        }
        if !out.is_empty() {
            wisps(&vertices[..16], eye, time, quality, out);
        }
    }
}

fn wisps(vertices: &[Vertex], eye: Vec3, time: f32, quality: u8, out: &mut Vec<RayCorner>) {
    let count = match quality {
        2 => 2,
        3 => 4,
        _ => return,
    };
    for (i, ray) in vertices.as_chunks::<4>().0.iter().take(count).enumerate() {
        let [width, power] = ray[1].light_uv;
        let [seed, size] = ray[2].light_uv;
        let a = scaled(add(ray[0].at, ray[1].at), 0.5);
        let d = sub(scaled(add(ray[2].at, ray[3].at), 0.5), a);
        if !(4.0..=8192.).contains(&length(d)) {
            continue;
        }
        let axis = unit(d);
        let to_eye = sub(eye, a);
        let near = length(sub(
            to_eye,
            scaled(axis, dot(axis, to_eye).clamp(0., length(d))),
        ));
        let distance = 1. - fade((near - 560.) / 880.);
        if distance <= 0. {
            continue;
        }
        let phase = seed * 31. + time * (0.24 + 0.14 * seed);
        let drift = cross(
            axis,
            [phase.sin(), (phase * 0.71).cos(), (phase * 0.83).sin()],
        );
        let extent = if quality == 2 { 0.72 } else { 0.93 };
        let span = add(scaled(d, extent), scaled(drift, width.min(16.) * 0.2));
        let side = cross(span, to_eye);
        let width = (size * 0.31 + width * 0.25)
            .clamp(15., 76.)
            .min(near * if quality == 2 { 0.06 } else { 0.08 });
        let offset = length(side) / length(span);
        let far = length(to_eye).max(length(sub(to_eye, span)));
        let soft_width = width.max(0.01 * far);
        let facing = fade(offset / (width * 2. + 56.)) * fade((offset / far - 0.015) / 0.11);
        let intensity = distance
            * (width / soft_width)
            * facing
            * fade((near - 85.) / 130.)
            * (0.075 + power * 0.029)
            * (0.92 + 0.08 * phase.cos());
        sprite(
            out,
            a,
            add(a, span),
            scaled(unit(side), soft_width),
            intensity,
            false,
        );
        let dust = 1. - fade((near - 380.) / 430.);
        if dust <= 0. {
            continue;
        }
        for j in 0..(count / 2) {
            let t = (seed + 0.39 * j as f32 + time * (0.009 + 0.001 * i as f32)).fract();
            let centre = add(
                add(a, scaled(d, t)),
                scaled(drift, width * (0.21 - 0.47 * j as f32)),
            );
            let n = unit(sub(eye, centre));
            let x = unit(cross(
                n,
                if n[1].abs() < 0.9 {
                    [0., 1., 0.]
                } else {
                    [1., 0., 0.]
                },
            ));
            let r = 1.25 + seed * 1.2;
            let y = scaled(cross(n, x), r);
            let light = dust
                * fade(t * 7.)
                * fade((1. - t) * 7.)
                * fade((length(sub(eye, centre)) - 40.) / 90.)
                * 0.34;
            sprite(
                out,
                sub(centre, y),
                add(centre, y),
                scaled(x, r),
                light,
                true,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn beam_at(tri: &[RayCorner], eye: Vec3, ray: Vec3) -> bool {
        let [a, b, c] = [0, 1, 2].map(|i| sub(tri[i].at, eye));
        let weights = [cross(b, c), cross(c, a), cross(a, b)].map(|n| dot(n, ray));
        let sum = weights.iter().sum::<f32>();
        if sum * dot(a, cross(b, c)) <= 0. {
            return false;
        }
        let w = weights.map(|v| v / sum);
        if w.iter().any(|&v| v < -0.0001) {
            return false;
        }
        let sample = |f: fn(&RayCorner) -> f32| dot(w, [0, 1, 2].map(|i| f(&tri[i])));
        sample(|p| p.colour[0] as f32) > 2.
            && (0.03..0.97).contains(&sample(|p| p.uv[0]))
            && (0.52..0.98).contains(&sample(|p| p.uv[1]))
    }

    #[test]
    fn slanted_beam_covers_its_projected_axis_from_every_side() {
        let mut pane = opening();
        let source = [0., 1086., 0.];
        let travel = [318., -1085., 599.];
        for (i, p) in pane[16..].iter_mut().enumerate() {
            let centre = if i < 2 { source } else { add(source, travel) };
            let sign = if i == 0 || i == 3 { -1. } else { 1. };
            p.at = add(centre, scaled([86., 0., 143.], sign));
        }
        let mut out = Vec::new();
        let mut checked = 0;
        let angles = (0..360).step_by(15).flat_map(|yaw| {
            (-30..=90)
                .step_by(10)
                .map(move |pitch| (yaw as f32, pitch as f32))
        });
        for (yaw, pitch) in std::iter::once((55.95, 28.24)).chain(angles) {
            let (s, c) = yaw.to_radians().sin_cos();
            let (v, h) = pitch.to_radians().sin_cos();
            let forward = [-s * h, v, -c * h];
            for (x, z) in [
                (1737., 411.),
                (0., 0.),
                (86., 0.),
                (-86., 0.),
                (0., 143.),
                (0., -143.),
                (685., 0.),
                (-685., 0.),
                (0., 743.),
                (0., -743.),
            ] {
                let eye = [277. + x, 140., 522. + z];
                let right = [c, 0., -s];
                let mut frame = Frame {
                    screen: [right, cross(right, forward)],
                    ..Frame::default()
                };
                frame.project(&pane, eye, forward, 0., 2, &mut out);
                for i in 3..=17 {
                    let ray = sub(add(source, scaled(travel, i as f32 / 20.)), eye);
                    if dot(ray, forward) < 0.75 * length(ray) || length(ray) < 144. {
                        continue;
                    }
                    checked += 1;
                    assert!(
                        out.as_chunks::<3>()
                            .0
                            .iter()
                            .any(|tri| beam_at(tri, eye, ray)),
                        "gap at {i}/20, eye {eye:?}, yaw {yaw}, pitch {pitch}"
                    );
                }
            }
        }
        assert!(checked > 1000);
    }

    fn opening() -> Vec<Vertex> {
        let mut vertices = Vec::new();
        let mut quad = |corners: [Vec3; 4], attr: [[f32; 2]; 4]| {
            for (i, at) in corners.into_iter().enumerate() {
                vertices.push(Vertex {
                    at,
                    uv: crate::shaft::RAY_UV[i],
                    light_uv: attr[i],
                    color: [255; 4],
                });
            }
        };
        for i in 0..4 {
            let x = i as f32 * 15.;
            quad(
                [
                    [x - 5., 400., 0.],
                    [x + 5., 400., 0.],
                    [x + 5., 0., 0.],
                    [x - 5., 0., 0.],
                ],
                [[0.3125, 0.78125], [5., 0.9], [0.25, 80.], [1., 3.]],
            );
        }
        quad(
            [
                [-80., 400., -80.],
                [80., 400., 80.],
                [80., 0., 80.],
                [-80., 0., -80.],
            ],
            [[0.3125, 0.875], [0., 0.], [1., 1.], [1., 0.5]],
        );
        vertices
    }

    #[test]
    fn a_frame_shares_one_limit_and_keeps_whole_beams_when_overloaded() {
        let mut pane = opening();
        for v in &mut pane {
            v.at[0] *= 2.;
            v.at[2] *= 2.;
            if v.at[1] > 0. {
                v.at[1] = 4097.;
            }
        }
        pane[18].light_uv = [5. / 6.; 2];
        let eye = [20., 0., 30.];
        let up = [0., 1., 0.];
        let mut frame = Frame::default();
        let mut out = Vec::new();
        frame.project(&pane, eye, up, 0., 3, &mut out);
        assert!(out.len() > 24);
        let cost = frame.work;
        frame.next_frame();
        assert_eq!(frame.work, 0);
        for _ in 0..=Frame::LIMIT / cost {
            frame.project(&pane, eye, up, 0., 3, &mut out);
        }
        assert_eq!(out.len(), 24);
        for strip in out.as_chunks::<6>().0 {
            assert_eq!(strip[0].at[1], 4097.);
            assert_eq!(strip[2].at[1], 0.);
        }
        let coarse = out.clone();
        frame.next_frame();
        frame.project(&pane, eye, [0., 0., -1.], 0., 3, &mut out);
        assert_eq!(out, coarse);
        for _ in 1..36 {
            pane.extend_from_within(16..20);
        }
        Frame::default().project(&pane, eye, up, 0., 3, &mut out);
        assert_eq!(out, coarse);
        for _ in 1..nxparse::content::ZONES_MAX {
            frame.project(&pane, eye, up, 0., 3, &mut out);
        }
        assert_eq!(out, coarse);
        frame.project(&pane, eye, up, 0., 3, &mut out);
        assert!(out.is_empty());
        frame.next_frame();
        frame.project(&pane, eye, up, 0., 3, &mut out);
        assert_eq!(out, coarse);
    }

    fn draw(vertices: &[Vertex], time: f32, level: u8) -> Vec<RayCorner> {
        let mut out = vec![];
        project(
            vertices,
            [0., 200., 320.],
            [0., 0., -1.],
            time,
            level,
            &mut out,
        );
        out
    }

    #[test]
    fn a_short_gap_under_the_roof_cannot_draw_a_bright_strip() {
        let mut vertices = opening();
        for p in &mut vertices[18..] {
            p.at[1] = 396.;
        }
        for quality in 2..=3 {
            let mut out = Vec::new();
            crate::volume::project(
                &vertices,
                [0., 398., 320.],
                [0., 0., -1.],
                quality,
                &mut out,
            );
            assert!(out.iter().all(|p| p.colour[0] <= 8));
        }
    }

    #[test]
    fn a_wide_opening_still_has_light_when_looking_up() {
        let mut vertices = opening();
        for p in &mut vertices[16..] {
            for k in [0, 2] {
                p.at[k] *= 6.;
            }
        }
        for p in &mut vertices[18..] {
            p.at[1] = -800.;
        }
        let mut out = Vec::new();
        crate::volume::project(&vertices, [0., 40., 0.], [0., 1., 0.], 3, &mut out);
        assert!(out.iter().any(|p| p.colour[0] >= 160));
        assert!(out.iter().all(|p| p.at[1] > 40. && p.at[1] < 400.));
    }

    #[test]
    fn a_wide_roof_keeps_one_fade_above_two_different_landing_heights() {
        let mut pane = opening();
        for p in &mut pane[16..] {
            p.at[0] *= 6.;
            p.at[2] *= 6.;
        }
        pane.extend_from_within(16..20);
        pane[17].at[0] = 0.;
        pane[18].at[0] = 0.;
        pane[18].light_uv[1] = 0.5;
        pane[20].at[0] = 0.;
        pane[23].at[0] = 0.;
        pane[21].light_uv[1] = 0.5;
        pane[22].at[1] = -800.;
        pane[23].at[1] = -800.;
        let mut out = Vec::new();
        crate::volume::project(&pane, [0., 125., 0.], [0., 0.8, -0.6], 3, &mut out);
        let mut pairs = 0;
        for p in out.iter().filter(|p| p.at[0] < -1. && p.at[1] > 200.) {
            assert!(out.iter().any(|q| q.at[0] > 1.
                && (q.at[1] - p.at[1]).abs() < 0.001
                && (q.at[2] - p.at[2]).abs() < 0.001
                && p.colour == q.colour));
            pairs += 1;
        }
        assert!(pairs > 0);
    }

    #[test]
    fn joined_cells_fade_together_when_seen_from_below() {
        let mut pane = opening();
        pane.extend_from_within(16..20);
        pane[17].at[0] = 0.;
        pane[18].at[0] = 0.;
        pane[18].light_uv[1] = 0.5;
        pane[20].at[0] = 0.;
        pane[23].at[0] = 0.;
        pane[21].light_uv[1] = 0.5;
        for v in &mut pane[22..] {
            v.at[1] = 220.;
        }
        for quality in 1..=3 {
            let mut out = vec![];
            let eye = [0., 10., 0.];
            crate::volume::project(&pane, eye, [0., 1., 0.], quality, &mut out);
            assert!(out.iter().any(|p| p.at[0] < 0. && p.colour[0] > 0));
            assert!(out.iter().any(|p| p.at[0].abs() < 0.001));
            for p in out.iter().filter(|p| p.at[0].abs() < 0.001) {
                if p.at[1] < 220. {
                    assert_eq!(p.colour[0], 0);
                }
                assert!(out.iter().all(|q| q.at != p.at || q.colour == p.colour));
            }
            let mut turned = vec![];
            crate::volume::project(&pane, eye, [0.28, 0.96, 0.], quality, &mut turned);
            assert_eq!(out, turned);
        }
    }

    #[test]
    fn a_blocker_splits_the_beam_without_moving_the_slice_planes() {
        let whole = opening();
        let mut split = whole.clone();
        split.extend_from_slice(&whole[16..]);
        split[17].at[2] = 0.;
        split[18].at[2] = 0.;
        split[18].light_uv[0] = 0.5;
        split[20].at[2] = 0.;
        split[23].at[2] = 0.;
        split[21].light_uv[0] = 0.5;
        split[22].at[1] = 100.;
        split[23].at[1] = 100.;
        let eye = [0., 50., 60.];
        let look = [0., 0.8, -0.6];
        let depth = |p: &RayCorner| dot(sub(p.at, eye), look);
        for level in 1..=3 {
            let mut before = Vec::new();
            let mut after = Vec::new();
            crate::volume::project(&whole, eye, look, level, &mut before);
            crate::volume::project(&split, eye, look, level, &mut after);
            assert!(after.iter().any(|p| p.at[2] < -1.));
            assert!(after.iter().any(|p| p.at[2] > 1.));
            for p in &after {
                assert!(before.iter().any(|q| (depth(p) - depth(q)).abs() < 0.001));
                assert!(p.at[2] < 0.001 || p.at[1] >= 99.999);
            }
        }
    }

    #[test]
    fn slices_fade_as_the_eye_moves_into_their_plane() {
        let vertices = opening();
        let brightest = |offset| {
            let mut out = Vec::new();
            crate::volume::project(&vertices, [offset, 200., 140.], [0., 0., -1.], 3, &mut out);
            assert!(!out.is_empty());
            out.iter().map(|p| p.colour[0]).max().unwrap_or_default()
        };
        assert!(brightest(0.) > brightest(2400.));
        assert!(brightest(2400.) > 0);
        assert_eq!(brightest(16000.), 0);
    }

    #[test]
    fn long_wisps_keep_a_soft_width_and_fade_end_on() {
        let mut vertices = opening();
        vertices[2].at[1] = -3300.;
        vertices[3].at[1] = -3300.;
        let wisp = |offset| {
            let mut out = Vec::new();
            wisps(&vertices[..4], [0., 710., offset], 0., 3, &mut out);
            out.retain(|p| p.uv[0] < 0.5);
            out
        };
        let broad = wisp(420.);
        assert_eq!(broad.len(), 6);
        assert!(length(sub(broad[0].at, broad[1].at)) > 74.);
        assert!(wisp(260.)[0].colour[0] < broad[0].colour[0]);
        assert!(wisp(15.).is_empty());
    }

    #[test]
    fn dust_and_wisps_use_the_game_clock_and_respect_both_caps() {
        let mut vertices = opening();
        let count = |v: &[RayCorner], spot| {
            v.iter()
                .filter(|p| p.uv[1] < 0.5 && (p.uv[0] > 0.5) == spot)
                .count()
                / 6
        };
        for (level, streaks, dust) in [(1, 0, 0), (2, 2, 2), (3, 4, 8)] {
            let frame = draw(&vertices, 0., level);
            assert!(!frame.is_empty());
            assert_eq!(frame, draw(&vertices, 0., level));
            assert_eq!(count(&frame, false), streaks);
            assert_eq!(count(&frame, true), dust);
            assert_eq!(frame == draw(&vertices, 2., level), level == 1);
            assert!(
                frame
                    .iter()
                    .filter(|p| p.uv[1] < 0.5 && p.uv[0] < 0.5)
                    .all(|p| p.colour[0] < 32)
            );
        }
        for i in (3..16).step_by(4) {
            vertices[i].light_uv[1] = 2.;
        }
        assert_eq!(draw(&vertices, 0., 3), draw(&vertices, 0., 2));
    }

    #[test]
    fn no_stale_geometry_or_detached_wisps() {
        let mut vertices = opening();
        let mut out = draw(&vertices, 0., 3);
        assert!(!out.is_empty());
        for (eye, look) in [
            ([0., 200., 320.], [0., 0., 1.]),
            ([0.; 3], [0.; 3]),
            ([f32::NAN; 3], [0., 0., 1.]),
        ] {
            project(&vertices, eye, look, 0., 3, &mut out);
            assert!(out.is_empty());
        }
        assert!(draw(&vertices, 0., 0).is_empty());
        assert!(draw(&vertices, f32::NAN, 3).is_empty());
        assert!(draw(&vertices[..19], 0., 3).is_empty());
        vertices[16].light_uv = [0.; 2];
        assert!(draw(&vertices, 0., 3).is_empty());
    }
}
