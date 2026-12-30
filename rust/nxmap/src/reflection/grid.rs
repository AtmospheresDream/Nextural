use super::{Surroundings, lamp, unit};
use crate::Vec3;
use crate::face::{Model, Object};
use crate::light::Watch;
use crate::probes::{Anchor, DIRECTIONS, Grid, Probe};
use crate::shape::{Shape, limits};
use crate::vector::{add, dot, scaled, sub};
use nxparse::content::reflection::{ANCHORS, GRIDS, PROBES};

const REFLECTION_RANGE: f32 = 2048.;

struct Source {
    anchor: Anchor,
    aim: Vec3,
    reach: f32,
}

fn windows(
    shape: &Shape,
    world: &Surroundings<'_>,
    atlas: &mut super::atlas::Atlas,
    sources: &mut Vec<Source>,
    watch: &Watch<'_>,
) -> Result<(), String> {
    let plan = world.plan;
    for (index, w) in plan.windows.iter().enumerate() {
        let outside = |name: &str| plan.rooms.iter().any(|r| r.name == name && r.sky.is_some());
        let from = outside(&w.from);
        if from == outside(&w.to) {
            continue;
        }
        if !watch(1.) {
            return Err(crate::STOPPED.into());
        }
        let place = plan.place("windows", index);
        let Some(air) = shape.airs.iter().find(|a| a.place == place) else {
            continue;
        };
        let Some((axis, sign)) = crate::shape::window_direction(plan, w, place) else {
            continue;
        };
        let (lo, hi) = limits(&air.parts);
        let [lo, hi] = [lo, hi].map(|v| v.map(|x| x as f32));
        let half = scaled(sub(hi, lo), 0.5);
        let mut normal = [0.; 3];
        normal[axis] = if from { sign as f32 } else { -sign as f32 };
        let at = add(scaled(add(lo, hi), 0.5), scaled(normal, half[axis] + 2.));
        let mut panel = Anchor {
            at,
            normal,
            radius: half[2 - axis].clamp(1., 8192.),
            half_height: half[1].clamp(1., 8192.),
            colour: daylight(plan),
            ..Default::default()
        };
        if let Some(aim) = atlas.panel(world, None, &[], &mut panel, [2. * half[axis] + 4., 48.])? {
            sources.push(Source {
                anchor: panel,
                aim,
                reach: 2048.,
            });
        }
    }
    Ok(())
}

fn daylight(plan: &crate::Plan) -> Vec3 {
    let Some(sky) = &plan.sky else {
        return [0.54, 0.76, 1.];
    };
    let light = add(sky.light, sky.sun);
    scaled(light, 1. / light.into_iter().fold(0.2, f32::max))
}

fn sources(
    shape: &Shape,
    world: &Surroundings<'_>,
    model: &Model,
    atlas: &mut super::atlas::Atlas,
    watch: &Watch<'_>,
) -> Result<Vec<Source>, String> {
    let mut sources = Vec::new();
    let mut hanging = std::collections::BTreeMap::new();
    let mut spot = None;
    for (i, light) in world.plan.lights.iter().enumerate() {
        if light.power <= 0. || !light.name.is_empty() {
            continue;
        }
        let colour = light.color.map(|c| (c * light.power.sqrt()).clamp(0., 1.));
        if !light.lamp.is_empty() {
            hanging.insert(world.plan.place("lights", i), (colour, light.radius));
            continue;
        }
        let radius = (light.size * 0.5).clamp(16., 8192.);
        let mask = match spot {
            Some(k) => k,
            None => *spot.insert(atlas.spot()?),
        };
        sources.push(Source {
            aim: light.at,
            anchor: Anchor {
                at: light.at,
                radius,
                half_height: radius,
                shape: mask,
                softness: 1.,
                colour,
                ..Default::default()
            },
            reach: light.radius,
        });
    }
    let lamps = sources.len();
    let mut panels = vec![None::<Anchor>; lamps];
    let mut edges = vec![None::<Anchor>; lamps];
    let mut surfaces = std::collections::BTreeMap::<_, Vec<usize>>::new();
    let mut first = 0;
    for face in &model.flats {
        let start = first;
        first += face.triangles.len();
        let look = &model.looks[face.look];
        if start == first || lamp(look).is_none_or(|c| c == [0.; 3]) {
            continue;
        }
        if let Object::Mass(i) = look.object
            && shape.masses[i].place.list == "lights"
            && face.normal[1] > -0.99
        {
            continue;
        }
        let distance = crate::brush::dot(face.normal, model.points[face.triangles[0][0]]);
        let plane = face.normal.map(|c| (c * 100000.).round() as i32);
        surfaces
            .entry((face.look, plane, (distance * 128.).round() as i32))
            .or_default()
            .extend(start..first);
    }
    for ((id, plane, _), triangles) in surfaces {
        if !watch(1.) {
            return Err(crate::STOPPED.into());
        }
        let look = &model.looks[id];
        let Some(rgb) = lamp(look) else {
            continue;
        };
        let normal = unit(plane.map(|x| x as f32));
        let [u, v] = crate::directional::axes(normal);
        let mut min = [f32::INFINITY; 2];
        let mut max = [f32::NEG_INFINITY; 2];
        let mut distance = 0.;
        for &tri in &triangles {
            for p in world.mesh.corners(tri) {
                let q = [dot(p.at, u), dot(p.at, v)];
                distance = dot(p.at, normal);
                min = [0, 1].map(|i| min[i].min(q[i]));
                max = [0, 1].map(|i| max[i].max(q[i]));
            }
        }
        let [radius, half_height] = [0, 1].map(|i| ((max[i] - min[i]) * 0.5).clamp(1., 8192.));
        let at = add(
            scaled(normal, distance + 2.),
            add(
                scaled(u, (max[0] + min[0]) * 0.5),
                scaled(v, (max[1] + min[1]) * 0.5),
            ),
        );
        let mut panel = Anchor {
            at,
            normal,
            radius,
            half_height,
            colour: rgb.map(|v| (v / 255.).clamp(0., 1.)),
            ..Default::default()
        };
        let sky = matches!(look.object, Object::Air(i) if shape.airs[i].sky.is_some() && !look.lit() && crate::light::emission(look).is_none());
        if sky && normal[1] > -0.5 {
            continue;
        }
        if sky {
            panel.colour = daylight(world.plan);
        }
        let span = if sky { [0., 224.] } else { [0.; 2] };
        let Some(aim) = atlas.panel(
            world,
            (!sky).then_some(&look.skin),
            &triangles,
            &mut panel,
            span,
        )?
        else {
            continue;
        };
        if let Object::Mass(i) = look.object
            && shape.masses[i].place.list == "lights"
        {
            if let Some(&(tint, reach)) = hanging.get(&shape.masses[i].place) {
                panel.colour = tint;
                sources.push(Source {
                    aim,
                    anchor: panel,
                    reach,
                });
            }
            continue;
        }
        if normal[1].abs() < 0.1 {
            let paired = sources[..lamps]
                .iter()
                .enumerate()
                .filter_map(|(i, s)| {
                    let a = s.anchor;
                    let v = sub(a.at, at);
                    let facing = dot(v, normal);
                    let width = a.radius.max(32.);
                    let d = dot(v, v);
                    (a.normal == [0.; 3]
                        && facing > 0.
                        && facing <= width
                        && d < 4. * width * width
                        && dot(unit(a.colour), unit(rgb)) > 0.8
                        && !world.scene.blocked(at, a.at, &mut 0))
                    .then_some((i, d))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((i, _)) = paired {
                let a = sources[i].anchor;
                let colour = add(scaled(a.colour, 0.15), scaled(panel.colour, 0.85));
                if panels[i].is_none_or(|p| p.radius * p.half_height < radius * half_height) {
                    panels[i] = Some(Anchor { colour, ..panel });
                }
                let rim = [at[0], at[1] - half_height - 2., at[2]];
                if rim[1] < a.at[1]
                    && edges[i].is_none_or(|e| e.at[1] > rim[1])
                    && !world.scene.blocked(at, rim, &mut 0)
                    && !world.scene.blocked(a.at, rim, &mut 0)
                {
                    edges[i] = Some(Anchor {
                        at: rim,
                        normal: [0., -1., 0.],
                        colour: scaled(colour, 0.68),
                        radius,
                        half_height: (radius * 0.22).max(4.),
                        shape: panel.shape,
                        softness: 0.45,
                    });
                }
                continue;
            }
        }
        sources.push(Source {
            aim,
            anchor: panel,
            reach: (radius.max(half_height) * 10.).clamp(512., 4096.),
        });
    }
    for (i, edge) in edges.into_iter().enumerate() {
        if let Some(panel) = panels[i] {
            sources[i].anchor = panel;
            sources[i].aim = panel.at;
        }
        if let Some(anchor) = edge {
            sources.push(Source {
                aim: anchor.at,
                anchor,
                reach: sources[i].reach,
            });
        }
    }
    windows(shape, world, atlas, &mut sources, watch)?;
    sources.retain(|s| s.anchor.at.iter().all(|v| v.abs() <= 65536.));
    Ok(sources)
}

fn nearby(grid: &Grid, sources: &[Source]) -> Vec<usize> {
    let mut ranked = Vec::new();
    for (index, s) in sources.iter().enumerate() {
        let at = s.anchor.at;
        let delta = [0, 1, 2].map(|i| at[i] - at[i].clamp(grid.min[i], grid.max[i]));
        let distance = dot(delta, delta);
        if distance <= s.reach.max(REFLECTION_RANGE).powi(2) {
            ranked.push((distance / s.reach.max(1.).powi(2), index));
        }
    }
    ranked.sort_by(|a, b| a.0.total_cmp(&b.0));
    ranked.into_iter().take(ANCHORS).map(|(_, i)| i).collect()
}

fn sample(world: &Surroundings<'_>, at: Vec3, lights: &[&Source]) -> Probe {
    let mut rgb = DIRECTIONS.map(|d| world.sample(at, d, true));
    let mut visible = 0;
    let mut last = 0;
    for (i, s) in lights.iter().enumerate() {
        let a = s.anchor;
        let toward = sub(a.at, at);
        let distance = dot(toward, toward).sqrt();
        if distance > s.reach.max(REFLECTION_RANGE)
            || dot(a.normal, toward) > 0.
            || world.scene.blocked(at, s.aim, &mut last)
        {
            continue;
        }
        visible |= 1 << i;
        if distance >= s.reach {
            continue;
        }
        let power = 145. * (1. - distance / s.reach.max(1.)).powi(2);
        let way = unit(toward);
        for (colour, dir) in rgb.iter_mut().zip(DIRECTIONS) {
            let gain = dot(dir, way).max(0.).powi(4) * power;
            *colour = add(*colour, scaled(a.colour, gain));
        }
    }
    Probe {
        rgb: rgb.map(|c| c.map(|v| v.round() as u8)),
        visible,
    }
}

fn layout(shape: &Shape, mut step: f32, budget: usize) -> Vec<Grid> {
    let mut grids: Vec<_> = shape
        .airs
        .iter()
        .filter_map(|air| {
            let (lo, hi) = limits(&air.parts);
            let [min, max] = [lo, hi].map(|p| p.map(|v| v as f32));
            (0..3)
                .all(|i| min[i] >= -65536. && max[i] <= 65536. && max[i] > min[i])
                .then_some(Grid {
                    min,
                    max,
                    ..Grid::default()
                })
        })
        .take(GRIDS)
        .collect();
    loop {
        let mut total = 0;
        for grid in &mut grids {
            grid.dims = sub(grid.max, grid.min).map(|v| (v / step).ceil().clamp(1., 128.) as usize);
            total += grid.dims.iter().product::<usize>();
        }
        if total <= budget {
            return grids;
        }
        step *= 1.16;
    }
}

pub(super) fn append(
    out: &mut Vec<u8>,
    shape: &Shape,
    model: &Model,
    world: &Surroundings<'_>,
    quality: u8,
    watch: &Watch<'_>,
) -> Result<(), String> {
    let grids = if world.plan.draft {
        layout(shape, 320., 3072)
    } else {
        layout(shape, if quality == 3 { 96. } else { 160. }, PROBES)
    };
    let mut atlas = super::atlas::Atlas::default();
    let sources = sources(shape, world, model, &mut atlas, watch)?;
    let bytes = crate::crew::each(grids.len(), |i| {
        let g = &grids[i];
        let lights: Vec<_> = nearby(g, &sources)
            .into_iter()
            .map(|n| &sources[n])
            .collect();
        let [nx, ny, nz] = g.dims;
        let mut probes = Vec::with_capacity(nx * ny * nz);
        let mut mask = 0u32;
        for j in 0..nx * ny * nz {
            if j % 16 == 0 && !watch(1.) {
                return None;
            }
            let cell = [j % nx, j / nx % ny, j / (nx * ny)];
            let at = [0, 1, 2].map(|k| {
                g.min[k] + (cell[k] as f32 + 0.5) * (g.max[k] - g.min[k]) / g.dims[k] as f32
            });
            let probe = sample(world, at, &lights);
            mask |= probe.visible;
            probes.push(probe);
        }
        let mut bytes = Vec::new();
        for v in g.min.into_iter().chain(g.max) {
            bytes.extend(v.to_le_bytes());
        }
        bytes.extend(g.dims.map(|n| n as u8));
        bytes.push(mask.count_ones() as u8);
        for (index, s) in lights.iter().enumerate() {
            if mask & (1 << index) == 0 {
                continue;
            }
            let a = s.anchor;
            for v in
                a.at.into_iter()
                    .chain([a.radius])
                    .chain(a.colour)
                    .chain(a.normal)
                    .chain([a.half_height])
            {
                bytes.extend(v.to_le_bytes());
            }
            bytes.extend([(a.softness * 255.).round() as u8, a.shape, 0, 0]);
        }

        for probe in probes {
            let mut visible = 0u32;
            let mut bits = probe.visible;
            while bits != 0 {
                let bit = 1u32 << bits.trailing_zeros();
                visible |= 1 << (mask & (bit - 1)).count_ones();
                bits &= bits - 1;
            }
            bytes.extend(probe.rgb.as_flattened());
            bytes.extend(visible.to_le_bytes());
        }
        Some(bytes)
    })
    .unwrap_or_else(|e| std::panic::resume_unwind(e));
    if bytes.len() != grids.len() {
        return Err(crate::STOPPED.into());
    }
    out.extend((bytes.len() as u32).to_le_bytes());
    for grid in bytes {
        out.extend(grid)
    }
    atlas.write(out);
    Ok(())
}
