use crate::Vec3;
use crate::moving::Corner;
use crate::probes::{DIRECTIONS, Grid, Probe};
use crate::reflection::{Reflections, outside};
use crate::vector::{add, cross, dot, scaled, sub};

fn unit(v: Vec3) -> Vec3 {
    scaled(v, 1. / dot(v, v).max(1e-10).sqrt())
}

fn contains(g: &Grid, p: Vec3) -> bool {
    (0..3).all(|i| p[i] >= g.min[i] - 0.01 && p[i] <= g.max[i] + 0.01)
}

fn nodes(g: &Grid, p: Vec3) -> [(&Probe, f32); 8] {
    let stride = [1, g.dims[0], g.dims[0] * g.dims[1]];
    let mut first = 0;
    let mut step = [0; 3];
    let mut t = [0.; 3];
    for i in 0..3 {
        let end = g.dims[i] - 1;
        let v = ((p[i] - g.min[i]) * g.dims[i] as f32 / (g.max[i] - g.min[i]) - 0.5)
            .clamp(0., end as f32);
        let j = v as usize;
        first += j * stride[i];
        if j < end {
            step[i] = stride[i];
        }
        t[i] = v - j as f32;
    }
    std::array::from_fn(|k| {
        let mut index = first;
        let mut weight = 1.;
        for i in 0..3 {
            if k & (1 << i) != 0 {
                index += step[i];
                weight *= t[i];
            } else {
                weight *= 1. - t[i];
            }
        }
        (&g.probes[index], weight)
    })
}

fn radiance(nodes: &[(&Probe, f32); 8], k: usize) -> Vec3 {
    let mut rgb = [0.; 3];
    for &(probe, w) in nodes {
        rgb = add(rgb, scaled(probe.rgb[k].map(f32::from), w * (1. / 255.)));
    }
    rgb
}

fn incoming(nodes: &[(&Probe, f32); 8], ray: Vec3) -> Vec3 {
    let mut sum = [0.; 3];
    let mut total = 0.;
    for (k, d) in DIRECTIONS.iter().enumerate() {
        let w = dot(*d, ray) - 0.39;
        if w > 0. {
            sum = add(sum, scaled(radiance(nodes, k), w * w));
            total += w * w;
        }
    }
    scaled(sum, 1. / total.max(0.001))
}

pub(crate) fn axes(normal: Vec3) -> [Vec3; 2] {
    let side = if normal[1].abs() > std::f32::consts::FRAC_1_SQRT_2 {
        unit(cross(normal, [0., 0., 1.]))
    } else {
        unit(cross(normal, [0., 1., 0.]))
    };
    [side, cross(normal, side)]
}

fn footprint(
    source: &crate::probes::Anchor,
    direction: Vec3,
    height: f32,
    h: f32,
    rough: f32,
    high: bool,
) -> Option<(Vec3, Vec3, f32, f32)> {
    let normal = source.normal;
    let omni = normal == [0.; 3];
    let cosine = if omni { 1. } else { -dot(normal, direction) };
    if cosine <= 0.01 {
        return None;
    }
    let facing = (cosine * 4.).min(1.);
    let normal = if omni { scaled(direction, -1.) } else { normal };
    let [side, vertical] = axes(normal);
    let softness = (rough + source.softness * 0.42 + if high { 0. } else { 0.20 }).min(1.);
    let band = if softness < 0.36 {
        0.
    } else if softness < 0.50 {
        1.
    } else if softness < 0.69 {
        2.
    } else {
        3.
    };
    let size = if omni { 1.8 } else { 1.24 + 0.24 * softness };
    let blur = height * (0.012 + softness * softness * 0.22);
    let axis = |v, radius: f32| {
        let slope = dot(v, direction) / cosine;
        let width =
            (radius * size * (h / (h + height)) + blur * (1. + slope.abs() * 0.35)).clamp(7., 420.);
        scaled(add(v, scaled(normal, slope)), 0.5 / width)
    };
    Some((
        axis(side, source.radius),
        axis(vertical, source.half_height),
        band,
        facing,
    ))
}
fn patch(
    points: [Vec3; 3],
    uv: [[f32; 2]; 3],
    colour: Vec3,
    tile: [f32; 3],
    out: &mut Vec<Corner>,
) {
    let empty = Corner {
        at: [0.; 3],
        uv: [0.; 2],
        face: 0,
        colour,
    };
    let mut a = [empty; 10];
    let mut b = a;
    for i in 0..3 {
        a[i].at = points[i];
        a[i].uv = uv[i];
    }
    let mut len = 3;
    for axis in 0..2 {
        for edge in [0., 1.] {
            let mut count = 0;
            let mut prev = a[len - 1];
            for &next in &a[..len] {
                let da = prev.uv[axis] - edge;
                let db = next.uv[axis] - edge;
                if da * db < 0. {
                    let t = da / (da - db);
                    if count >= b.len() {
                        return;
                    }
                    b[count] = Corner {
                        at: add(prev.at, scaled(sub(next.at, prev.at), t)),
                        uv: [0, 1].map(|i| prev.uv[i] + t * (next.uv[i] - prev.uv[i])),
                        ..empty
                    };
                    count += 1;
                }
                if (edge == 0. && db >= 0.) || (edge == 1. && db <= 0.) {
                    if count >= b.len() {
                        return;
                    }
                    b[count] = next;
                    count += 1;
                }
                prev = next;
            }
            if count < 3 {
                return;
            }
            std::mem::swap(&mut a, &mut b);
            len = count;
        }
    }
    for p in &mut a[..len] {
        let [band, row, step] = tile;
        p.uv = [(band + p.uv[0]) * 0.25, (row + p.uv[1]) * step];
    }
    for j in 2..len {
        out.extend([a[0], a[j - 1], a[j]]);
    }
}
impl Reflections {
    pub fn receiver(&self, at: Vec3) -> Option<[Vec3; 2]> {
        if self.quality < 2 {
            return None;
        }
        let g = self.field.rooms.iter().find(|g| contains(g, at))?;
        let near = nodes(g, at);
        let mut rgb = [0.; 3];
        let mut direction = [0.; 3];
        for (k, d) in DIRECTIONS.iter().enumerate() {
            let colour = radiance(&near, k);
            rgb = add(rgb, colour);
            direction = add(direction, scaled(*d, dot(colour, [0.3, 0.59, 0.11])));
        }
        Some([scaled(rgb, 1. / 12.), scaled(direction, 1. / 12.)])
    }

    pub fn highlights(&self, eye: Vec3, grid: &[f32; 16], out: &mut Vec<Corner>) {
        out.clear();
        if self.quality < 2
            || self.field.rooms.is_empty()
            || !eye.iter().all(|v| v.is_finite() && v.abs() < 2e6)
        {
            return;
        }
        let high = self.quality == 3;
        let step = 4096. / self.field.masks.len().max(1) as f32;
        let mut budget = 32768usize;
        for room in &self.rooms {
            let Some([lo, hi, _]) = room.projection else {
                continue;
            };
            let middle = scaled(add(lo, hi), 0.5);
            let Some(g) = self.field.rooms.iter().find(|g| contains(g, middle)) else {
                continue;
            };
            let rough = f32::from(room.rough) * 0.01;
            for face in &room.faces {
                if outside(face.points, grid) {
                    continue;
                }
                let [a, b, c] = face.points;
                let n = unit(cross(sub(b, a), sub(c, a)));
                let h = dot(sub(eye, a), n);
                if !(0.001..4096.).contains(&h) {
                    continue;
                }
                let mirror = sub(eye, scaled(n, 2. * h));
                let strength = f32::from(face.strength) * 0.01;
                for (index, source) in g.anchors.iter().enumerate() {
                    if budget == 0 || out.len() > 24528 {
                        return;
                    }
                    budget -= 1;
                    let height = dot(sub(source.at, a), n);
                    if !(0.01..=3072.).contains(&height) {
                        continue;
                    }
                    let path = sub(source.at, mirror);
                    let centre = add(mirror, scaled(path, h / (height + h)));
                    let direction = unit(path);
                    let cosine = dot(n, direction);
                    let grazing = 1. - cosine;
                    let Some((u, v, band, facing)) =
                        footprint(source, direction, height, h, rough, high)
                    else {
                        continue;
                    };
                    let uv = face
                        .points
                        .map(|p| [dot(sub(p, centre), u) + 0.5, dot(sub(p, centre), v) + 0.5]);
                    let margin = if high && band < 2. { 0.11 } else { 0. };
                    if (0..2).any(|i| {
                        uv.iter().all(|p| p[i] < -margin) || uv.iter().all(|p| p[i] > 1. + margin)
                    }) {
                        continue;
                    }
                    let near = nodes(g, centre);
                    let visible = near
                        .iter()
                        .filter(|(p, _)| p.visible & (1 << index) != 0)
                        .map(|(_, w)| *w)
                        .sum::<f32>();
                    if visible < 0.005 {
                        continue;
                    }
                    let lobe = incoming(&near, direction);
                    let range = dot(path, path);
                    let fade = 1. / (1. + range * range * 0.00000000000042);
                    let gain = visible.sqrt()
                        * fade
                        * facing
                        * (if high { 1.46 } else { 1.04 })
                        * strength.sqrt()
                        * (1. - rough * 0.5)
                        * (0.8 + grazing * grazing * 0.92)
                        * (1. - height / 3072.);
                    let raw = [0, 1, 2].map(|i| source.colour[i] * gain * (0.63 + 0.7 * lobe[i]));
                    let peak = raw.into_iter().fold(0.0, f32::max);
                    let colour = scaled(raw, 0.82 / peak.max(0.82));
                    if high && band < 2. && peak > 0.16 {
                        let spread = uv.map(|p| p.map(|x| (x - 0.5) * 0.82 + 0.5));
                        let glow = (peak - 0.16).min(0.64) * 0.58;
                        patch(
                            face.points,
                            spread,
                            scaled(colour, glow),
                            [3., f32::from(source.shape), step],
                            out,
                        );
                    }
                    patch(
                        face.points,
                        uv,
                        colour,
                        [band, f32::from(source.shape), step],
                        out,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probes::{Anchor, Field};

    fn room() -> Reflections {
        let probes = [0, 255].map(|v| Probe {
            rgb: [[v, 0, 0]; 12],
            visible: 1,
        });
        let g = Grid {
            min: [0.; 3],
            max: [2., 1., 1.],
            dims: [2, 1, 1],
            probes: probes.to_vec(),
            anchors: vec![],
        };
        Reflections {
            quality: 2,
            field: Field {
                rooms: vec![g],
                masks: vec![],
            },
            ..Default::default()
        }
    }

    #[test]
    fn room_light_moves_continuously_between_samples() {
        let mut map = room();
        for i in 0..=100 {
            let t = i as f32 / 100.;
            let [rgb, d] = map.receiver([0.5 + t, 0., 0.]).unwrap_or_default();
            assert!((rgb[0] - t).abs() < 0.00001);
            assert!(dot(d, d) < 0.00001);
        }
        assert!(map.receiver([2.1, 0., 0.]).is_none());
        map.quality = 1;
        assert!(map.receiver([1., 0., 0.]).is_none());
    }

    #[test]
    fn colour_has_no_step_between_two_directions() {
        let mut map = room();
        map.field.rooms[0].probes[0].rgb[0] = [0, 128, 255];
        let close = nodes(&map.field.rooms[0], [0.; 3]);
        let mut last = incoming(&close, DIRECTIONS[0]);
        for i in 1..=400 {
            let t = i as f32 / 400.;
            let way = unit(add(scaled(DIRECTIONS[0], 1. - t), scaled(DIRECTIONS[4], t)));
            let next = incoming(&close, way);
            assert!((next[2] - last[2]).abs() < 0.02);
            assert!(next[2] + 0.001 >= next[1]);
            last = next;
        }
        assert!(last[2] < 0.02);
    }

    #[test]
    fn broad_panel_has_a_front_and_a_back() -> Result<(), &'static str> {
        let anchor = Anchor {
            radius: 96.,
            half_height: 24.,
            normal: [0., 0., 1.],
            ..Default::default()
        };
        let dir = [0., 0., -1.];
        let (u, v, band, _) = footprint(&anchor, dir, 120., 120., 0.2, true).ok_or("panel")?;
        assert!(dot(v, v) > 8. * dot(u, u));
        let (_, _, soft, _) = footprint(&anchor, dir, 120., 120., 0.2, false).ok_or("soft")?;
        assert!(soft > band);
        assert!(footprint(&anchor, [0., 0., 1.], 120., 120., 0.2, true).is_none());
        Ok(())
    }

    #[test]
    fn clipped_patch_cannot_draw_outside_the_material_or_sample_the_next_shape() {
        let mut out = vec![];
        patch(
            [[-2., 0., -2.], [5., 0., -2.], [-2., 0., 5.]],
            [[-2., -2.], [5., -2.], [-2., 5.]],
            [1.; 3],
            [2., 2., 0.125],
            &mut out,
        );
        assert_eq!(out.len(), 6);
        for p in out {
            assert!((0.50..=0.75).contains(&p.uv[0]));
            assert!((0.25..=0.375).contains(&p.uv[1]));
            assert!(p.at[1] == 0.);
        }
    }
}
