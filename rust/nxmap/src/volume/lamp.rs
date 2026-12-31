use super::{Point, Vec3, add, dot, fade, scaled, section, sub};
use crate::rays::RayCorner;

#[derive(Clone, Copy, Default)]
struct Cut {
    direction: Vec3,
    distance: f32,
    gain: f32,
}

#[derive(Default)]
pub(super) struct Cone {
    cuts: [Cut; 2],
    pub margin: f32,
}

impl Cone {
    pub fn new(
        source: Vec3,
        axis: Vec3,
        radius: f32,
        length: f32,
        forward: Vec3,
        quality: u8,
    ) -> Self {
        let along = dot(source, axis);
        let radial = sub(source, scaled(axis, along));
        let distance = dot(radial, radial).sqrt();
        let outside = fade((distance / radius - 0.5) / 1.2);
        let direction = add(
            scaled(forward, 1. - outside),
            scaled(radial, outside / distance.max(0.01)),
        );
        let forward = scaled(direction, 1. / dot(direction, direction).sqrt().max(0.01));
        let axial = dot(axis, forward);
        let side = sub(forward, scaled(axis, axial));
        let mag = dot(side, side).sqrt();
        let centre = dot(side, source) / mag.max(0.001);
        let foot = radius + 0.15 * length;
        let offset = distance / foot;
        let inside = 1. - fade((offset - 0.2) / 1.5);
        let vertical = fade((axial.abs() - 0.76 + 0.26 * inside) / (0.2 + 0.16 * inside));
        let margin = 0.195 - 0.045 * vertical;
        let scale = 1. - 2. * margin;
        let start = dot(source, forward);
        let end = start + axial * length;
        let near = (start - radius * mag * scale)
            .min(end - foot * mag * scale)
            .max(0.);
        let far = (start + radius * mag * scale).max(end + foot * mag * scale);
        let extra = if quality >= 3 {
            1. - fade((near - 1150.) / 1150.)
        } else {
            0.
        };
        let brightness = if quality == 1 { 0.45 } else { 1. };
        let overlap = (1. - fade((offset - 0.12) / 0.56)) * (1. - vertical);
        let back_weight = extra * (0.5 + 0.5 * overlap);
        let cuts = [0., 1.].map(|i| {
            let t = 0.5 + (i - 0.5) * 0.45 * extra;
            let at = |width: f32| {
                let r = scale * width;
                let front = (-0.75 * r).max(-centre);
                let back = (0.75 + 0.1 * inside) * r;
                front + (back - front) * t
            };
            let head = at(radius);
            let slope = (at(foot) - head) / length;
            let flat = sub(scaled(side, 1. / mag.max(0.001)), scaled(axis, slope));
            let normal = add(scaled(flat, 1. - vertical), scaled(forward, vertical));
            let norm = dot(normal, normal).sqrt().max(0.01);
            let z = near + (far - near) * t;
            let distance =
                ((centre + head - slope * along) * (1. - vertical) + z * vertical) / norm;
            let weight = if i == 0. {
                1. - back_weight
            } else {
                back_weight
            };
            let near_eye = 1. - fade((distance - 70.) / 128.);
            let density = 0.59 + 1.55 * inside * near_eye;
            let coverage = density + (1.55 - density) * vertical;
            let gain = (brightness * weight * coverage).min(1.)
                * fade((distance - 2.) / 28.)
                * fade((4608. - near) / 1024.);
            Cut {
                direction: scaled(normal, 1. / norm),
                distance,
                gain,
            }
        });
        Self { cuts, margin }
    }

    pub fn draw(
        &self,
        corners: &[Point; 8],
        lengths: [f32; 4],
        eye: Vec3,
        out: &mut Vec<RayCorner>,
    ) {
        for cut in &self.cuts {
            if cut.gain < 0.002 {
                continue;
            }
            let mut block = *corners;
            for p in &mut block {
                p.depth = dot(sub(p.at, eye), cut.direction);
            }
            let ends = block;
            for level in 0..4 {
                for i in 0..4 {
                    let top = (40. / lengths[i]).min(0.08);
                    let bottom = (40. / lengths[i]).min(0.10);
                    let (t, l) = [(top, 1.), (0.5, 0.85), (1. - bottom, 0.56), (1., 0.)][level];
                    let a = ends[i];
                    let b = ends[i + 4];
                    block[i + 4] = Point {
                        at: add(a.at, scaled(sub(b.at, a.at), t)),
                        uv: a.uv,
                        depth: a.depth + (b.depth - a.depth) * t,
                        light: l,
                    };
                }
                let mask = block.iter().enumerate().fold(0u8, |acc, (i, p)| {
                    acc | (u8::from(p.depth < cut.distance) << i)
                });
                if mask != 0 && mask != 255 {
                    section(&block, mask, cut.distance, 255. * cut.gain, eye, out);
                }
                block.copy_within(4..8, 0);
            }
        }
    }
}
