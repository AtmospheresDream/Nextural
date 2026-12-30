mod atlas;
mod grid;

use crate::face::{Look, Model, Object};
use crate::material::Pass;
use crate::shape::{Shape, limits, wide};
use crate::trace::Scene;
use crate::vector::{add, cross, dot, scaled, sub};
use crate::{Image, Mesh, Plan, Vec3};
use nxparse::content::reflection::{self, GROUPS, TRIANGLES};
use std::collections::BTreeMap;

pub const FILE: &str = "map.nxr";
const RANGE: f32 = 8192.0;
type Pixel = [u8; 4];
type Reader = Box<dyn Fn(&str) -> Option<Image>>;

thread_local! {
    static TEXTURES: std::cell::RefCell<Option<Reader>> = const { std::cell::RefCell::new(None) };
}

pub fn with_textures<T>(
    read: impl Fn(&str) -> Option<Image> + 'static,
    build: impl FnOnce() -> T,
) -> T {
    struct Restore(Option<Reader>);

    impl Drop for Restore {
        fn drop(&mut self) {
            TEXTURES.set(self.0.take());
        }
    }

    let _restore = Restore(TEXTURES.replace(Some(Box::new(read))));
    build()
}

pub(crate) fn check_sources(
    plan: &Plan,
    shape: &Shape,
    model: &Model,
    problems: &mut Vec<crate::Problem>,
) {
    use crate::plan::Lighting;
    use nxparse::content::reflection::{ANCHORS, GRIDS};

    if !matches!(plan.lighting, Lighting::Normal | Lighting::High) {
        return;
    }
    let mut counts = vec![0; shape.airs.len()];
    for look in &model.looks {
        if matches!(look.object, crate::face::Object::Mass(i) if shape.masses[i].place.list == "lights")
        {
            continue;
        }
        if lamp(look).is_some_and(|c| c != [0.; 3]) {
            counts[look.owner] += 1;
        }
    }
    for (index, air) in shape.airs.iter().enumerate() {
        let place = air.place;
        if index == GRIDS {
            problems.push(crate::Problem {
                weight: crate::Weight::Warning,
                code: "reflection-grids",
                ..place.fault("", format!("Only the first {GRIDS} spaces have directional light. This one uses the lightmap."))
            });
            break;
        }
        if counts[index] + plan.lights.len() <= ANCHORS {
            continue;
        }
        let local = plan
            .lights
            .iter()
            .filter(|l| {
                l.name.is_empty()
                    && l.power > 0.
                    && air.parts.iter().any(|p| p.holds(wide(l.at), 0.))
            })
            .take(ANCHORS + 1)
            .count();
        if counts[index] + local > ANCHORS {
            problems.push(crate::Problem {
                weight: crate::Weight::Warning,
                code: "reflection-sources",
                ..place.fault("", format!("This space has more than {ANCHORS} lights and glowing surfaces. Only {ANCHORS} can have separate reflections. Try fewer lights or split the room."))
            });
        }
    }
}

fn material(skin: &str) -> (u8, u8) {
    if [
        "grate",
        "grating",
        "mesh",
        "cloth",
        "wood",
        "rock",
        "dirt",
        "brick",
        "waterfall",
    ]
    .iter()
    .any(|part| skin.contains(part))
    {
        return (0, 60);
    }
    if skin.contains("water") || skin.starts_with("fluid") {
        return (46, 28);
    }
    if skin.contains("glass") || skin == "ice" {
        return (36, 24);
    }
    if skin.contains("wet") {
        return (48, 32);
    }
    if skin.contains("marble") || skin.contains("polish") {
        return (42, 34);
    }
    match skin {
        "tile01" | "tile135" | "tile153" | "tile157" | "tile187" | "tile188" | "tile191"
        | "tile192" | "tile194" | "tile196" | "tile197" | "tile198" | "tile232" | "tile233"
        | "tile234" | "tile351" | "tile354" | "tile363" | "tile512" | "tile86" | "checker"
        | "checker6" | "chess" | "oldchess" | "meschess" | "meschess3" | "bluetile" => (39, 38),
        "tile02" | "tile07" | "tile12" | "tile15" | "tile91" | "tile93" | "tile100" | "tile113"
        | "tile115" | "tile121" | "tile124" | "tile150" | "tile151" | "tile152" | "tile154"
        | "tile160" | "tile181" | "tile200" | "tile201" | "tile202" | "tile203" | "tile315"
        | "tile319" | "tile321" | "tile325" | "tile338" | "tile350" | "tile355" | "tile514"
        | "tile107" | "tile326" | "duct" | "slide" => (32, 44),
        _ if skin.contains("metal") || skin.contains("steel") => (32, 44),
        _ => (0, 60),
    }
}

fn lamp(look: &Look) -> Option<Vec3> {
    let skin = look.skin.as_str();
    if matches!(skin, "rembull" | "fullblack") {
        return Some([0.; 3]);
    }
    if skin == "sky" {
        return Some([138., 193., 255.]);
    }
    crate::light::emission(look).map(|colour| {
        let peak = colour.into_iter().fold(0.0, f32::max);
        scaled(colour, 345. / peak.clamp(0.16, 1.).sqrt())
    })
}

fn unit(v: Vec3) -> Vec3 {
    scaled(v, 1.0 / dot(v, v).sqrt().max(0.0001))
}

fn ray(face: usize, x: usize, y: usize, side: usize) -> Vec3 {
    let uv = |i| (2.0 * i as f32 + 1.0) / side as f32 - 1.0;
    unit(direction(face, uv(x), uv(y)))
}

fn direction(face: usize, u: f32, v: f32) -> Vec3 {
    match face {
        0 => [1., -v, -u],
        1 => [-1., -v, u],
        2 => [u, 1., v],
        3 => [u, -1., -v],
        4 => [u, -v, 1.],
        _ => [-u, -v, -1.],
    }
}

fn neighbour(face: usize, side: usize, x: i32, y: i32) -> usize {
    if x >= 0 && x < side as i32 && y >= 0 && y < side as i32 {
        return (face * side + y as usize) * side + x as usize;
    }
    let uv = |i| (2. * i as f32 + 1.) / side as f32 - 1.;
    let [a, b, c] = direction(face, uv(x), uv(y));
    let width = a.abs().max(b.abs()).max(c.abs());
    let (other, s, t) = if width == a.abs() {
        if a > 0. { (0, -c, -b) } else { (1, c, -b) }
    } else if width == b.abs() {
        if b > 0. { (2, a, c) } else { (3, a, -c) }
    } else if c > 0. {
        (4, a, -b)
    } else {
        (5, -a, -b)
    };
    let at = |v: f32| (((v / width + 1.) * 0.5 * side as f32) as usize).min(side - 1);
    (other * side + at(t)) * side + at(s)
}

fn join_edges(pixels: &mut [Pixel], side: usize) {
    let n = side as i32;
    for face in 0..6 {
        for x in [0, n - 1] {
            let outside = if x == 0 { -1 } else { n };
            for y in 0..n {
                let index = |x, y| neighbour(face, side, x, y);
                let a = index(x, y);
                let b = index(outside, y);
                if y == 0 || y == n - 1 {
                    let c = index(x, if y == 0 { -1 } else { n });
                    if a < b && a < c {
                        let average = std::array::from_fn(|i| {
                            ((u16::from(pixels[a][i])
                                + u16::from(pixels[b][i])
                                + u16::from(pixels[c][i])
                                + 1)
                                / 3) as u8
                        });
                        pixels[a] = average;
                        pixels[b] = average;
                        pixels[c] = average;
                    }
                } else {
                    for (a, b) in [(a, b), (index(y, x), index(y, outside))] {
                        if a < b {
                            let average =
                                std::array::from_fn(|i| pixels[a][i].midpoint(pixels[b][i]));
                            pixels[a] = average;
                            pixels[b] = average;
                        }
                    }
                }
            }
        }
    }
}

struct Surroundings<'a> {
    scene: Scene,
    surface: Vec<(usize, Option<Vec3>, Vec3)>,
    image: &'a Image,
    mesh: &'a Mesh,
    plan: &'a Plan,
}

impl Surroundings<'_> {
    fn colour(&self, at: Vec3, dir: Vec3) -> Vec3 {
        self.sample(at, dir, false)
    }

    fn sample(&self, at: Vec3, dir: Vec3, incident: bool) -> Vec3 {
        let Some(hit) = self.scene.hit(at, add(at, scaled(dir, RANGE))) else {
            return [8., 10., 14.];
        };
        let (tri, glow, _) = self.surface[hit.source];
        if let Some(light) = glow {
            return light;
        }
        let [a, b, c] = self.mesh.corners(tri);
        let (ab, ac, ap) = (
            sub(b.at, a.at),
            sub(c.at, a.at),
            sub(add(at, scaled(dir, RANGE * hit.part)), a.at),
        );
        let n = cross(ab, ac);
        let area = dot(n, n).max(1e-8);
        let u = (dot(cross(ap, ac), n) / area).clamp(0., 1.);
        let v = (dot(cross(ab, ap), n) / area).clamp(0., 1.);
        let uv =
            [0, 1].map(|i| a.light_uv[i] * (1. - u - v) + b.light_uv[i] * u + c.light_uv[i] * v);
        let rgb = self.image.near(uv);
        if incident {
            return [0, 1, 2].map(|i| f32::from(rgb[i]) * (0.8 + 0.2 * hit.tint[i]));
        }
        [0, 1, 2].map(|i| f32::from(rgb[i]) * hit.tint[i] * (0.32 + 0.19 * hit.normal[1]))
    }

    fn capture(&self, at: Vec3, side: usize) -> Vec<Pixel> {
        if self.plan.draft && side > 8 {
            let small = self.capture(at, 8);
            return (0..6 * side * side)
                .map(|i| {
                    let row = i / side;
                    small[(row * 8 / side) * 8 + (i % side) * 8 / side]
                })
                .collect();
        }
        let mut lamps = Vec::new();
        let mut last = 0;
        for light in &self.plan.lights {
            if self.plan.lighting.modern() && !light.name.is_empty() {
                continue;
            }
            let mut centre = light.at;
            if !light.lamp.is_empty()
                && let Some(hit) = self.scene.hit(centre, add(centre, [0., 1024., 0.]))
            {
                centre[1] += (1024. * hit.part - 1.).max(0.);
            }
            let delta = sub(centre, at);
            let length = dot(delta, delta).sqrt();
            if length < 8.
                || length > light.radius.min(RANGE)
                || light.power <= 0.
                || self.scene.blocked(at, centre, &mut last)
            {
                continue;
            }
            let width = (light.size.max(88.) / length * 0.48).clamp(0.125, 0.35);
            lamps.push((
                unit(delta),
                width * width,
                scaled(light.color, 320. * light.power.min(2.)),
            ));
            if lamps.len() == 24 {
                break;
            }
        }
        let mut dots = Vec::with_capacity(6 * side * side);
        for face in 0..6 {
            for y in 0..side {
                for x in 0..side {
                    let dir = ray(face, x, y, side);
                    let mut rgb = self.colour(at, dir);
                    for &(way, width, colour) in &lamps {
                        let falloff = (1. - (1. - dot(dir, way)) / width).clamp(0., 1.);
                        rgb = add(rgb, scaled(colour, falloff * falloff));
                    }
                    dots.push([rgb[0] as u8, rgb[1] as u8, rgb[2] as u8, 255]);
                }
            }
        }
        dots
    }
}

fn blur(pixels: &[Pixel], side: usize, rough: u8) -> Vec<Pixel> {
    let radius = (usize::from(rough) * side + 500) / 1000;
    let mut out = pixels.to_vec();
    if radius == 0 {
        return out;
    }
    for (dx, dy) in [(1, 0), (0, 1), (0, 0)] {
        let src = out.clone();
        for (i, pixel) in out.iter_mut().enumerate() {
            let x = (i % side) as i32;
            let y = (i / side % side) as i32;
            let face = i / (side * side);
            let mut sum = [0usize; 3];
            let mut total = 0;
            let mut sample = |a, b, weight| {
                let other = src[neighbour(face, side, a, b)];
                for c in 0..3 {
                    sum[c] += weight * usize::from(other[c]);
                }
                total += weight;
            };
            if dx == 0 && dy == 0 {
                let edge = |n| {
                    if n == 0 {
                        -1
                    } else if n == side as i32 - 1 {
                        1
                    } else {
                        0
                    }
                };
                let (sx, sy) = (edge(x), edge(y));
                if sx == 0 && sy == 0 {
                    continue;
                }
                sample(x, y, 1);
                if sx != 0 {
                    sample(x + sx, y, 1);
                }
                if sy != 0 {
                    sample(x, y + sy, 1);
                }
            } else {
                for offset in -(radius as i32)..=radius as i32 {
                    sample(
                        x + dx * offset,
                        y + dy * offset,
                        radius + 1 - offset.unsigned_abs() as usize,
                    );
                }
            }
            for c in 0..3 {
                pixel[c] = (sum[c] / total) as u8;
            }
        }
    }
    out
}

#[derive(Clone, Copy)]
pub(crate) struct Face {
    pub(crate) points: [Vec3; 3],
    pub(crate) strength: u8,
    clear: bool,
}

pub(crate) fn bake(
    plan: &Plan,
    shape: &Shape,
    model: &Model,
    mesh: &Mesh,
    image: &Image,
    quality: u8,
    watch: &crate::light::Watch<'_>,
) -> Result<Vec<u8>, String> {
    if quality == 0 {
        return Ok(vec![]);
    }
    let mut out = b"NXR2".to_vec();
    out.extend([quality, 0, 0, 0]);
    if quality == 1 {
        return Ok(out);
    }
    out[3] = b'3';
    let mut rooms = BTreeMap::<(u8, usize, u8), Vec<Face>>::new();
    let mut defaults = [Vec::new(), Vec::new()];
    let mut surface = Vec::new();
    let mut i = 0;
    let mut left = TRIANGLES;
    let mut tops = BTreeMap::new();
    for flat in &model.flats {
        let look = &model.looks[flat.look];
        if flat.normal[1] > 0.999
            && let Object::Mass(block) = look.object
            && look.reflection.is_some_and(|strength| strength > 0)
        {
            let points: Vec<_> = flat.ring.iter().map(|&i| model.points[i]).collect();
            let area = crate::brush::area(&points);
            let top = tops.entry(block).or_insert((area, look.owner));
            if area > top.0 {
                *top = (area, look.owner);
            }
        }
    }
    for flat in &model.flats {
        let look = &model.looks[flat.look];
        let (strength, rough) = material(&look.skin);
        let floor = flat.normal[1] > 0.5;
        let strength = if rough <= 32 || floor { strength } else { 0 };
        let strength = look.reflection.unwrap_or(strength);
        let rough = look
            .roughness
            .unwrap_or(if strength < 10 { 68 } else { rough });
        let pass = Pass::surface(&look.skin, &look.spec);
        let clear = matches!(pass, Pass::Blend | Pass::Semi);
        let (strength, rough) = if clear
            || look.skin.contains("glass")
            || look.skin.contains("water")
            || look.skin.starts_with("fluid")
        {
            (strength, rough)
        } else {
            let amount = u16::from(strength) * u16::from(plan.reflections);
            (
                ((amount + 50) / 100) as u8,
                rough.max(100 - plan.reflections),
            )
        };
        let skip = look.spec.contains("novis")
            || matches!(pass, Pass::Mask | Pass::Add)
            || look.skin.contains("mask");
        let glow = lamp(look);
        let colour = crate::light::albedo(&look.skin);
        for _ in &flat.triangles {
            if (!skip && !clear) || (pass == Pass::Add && glow.is_some()) {
                surface.push((i, glow, colour));
            }
            if left > 0 && !skip && strength > 0 && look.skin != "sky" && look.skin != "leaf" {
                let points = mesh.corners(i).map(|v| v.at);
                let face = Face {
                    points,
                    strength,
                    clear,
                };
                if look.reflection.is_some() || look.roughness.is_some() {
                    let owner = match look.object {
                        Object::Mass(block) if flat.normal[1] > 0.999 => {
                            tops.get(&block).map_or(look.owner, |top| top.1)
                        }
                        _ => look.owner,
                    };
                    rooms.entry((0, owner, rough)).or_default().push(face);
                    left -= 1;
                } else {
                    let queue = &mut defaults[usize::from(!floor && !clear)];
                    if queue.len() < TRIANGLES {
                        queue.push((look.owner, rough, face));
                    }
                }
            }
            i += 1;
        }
    }
    for body in &shape.bodies {
        if left == 0
            || !body.path.is_empty()
            || !body.link.is_empty()
            || body.row.get("type").is_none_or(|kind| kind != "hardglass")
        {
            continue;
        }
        let (min, max) = limits(&body.parts);
        let centre = [0, 1, 2].map(|i| (min[i] + max[i]) * 0.5);
        let Some(room) = shape
            .airs
            .iter()
            .position(|a| a.parts.iter().any(|p| p.holds(centre, 1.)))
        else {
            continue;
        };
        let (strength, rough) = material("glass");
        for ring in body.parts.iter().flat_map(|part| &part.faces) {
            for i in 2..ring.len() {
                if left == 0 {
                    break;
                }
                let points = [ring[0], ring[i - 1], ring[i]].map(|p| p.map(|x| x as f32));
                rooms.entry((1, room, rough)).or_default().push(Face {
                    points,
                    strength,
                    clear: true,
                });
                left -= 1;
            }
        }
    }
    for pool in &plan.triggers {
        if left < 2 {
            break;
        }
        let Some(top) = crate::material::water(&pool.kind, pool.min, pool.max) else {
            continue;
        };
        let [x, _, z] = pool.min;
        let [u, y, v] = pool.max;
        let middle = wide([(x + u) * 0.5, y, (z + v) * 0.5]);
        let Some(room) = shape
            .airs
            .iter()
            .position(|a| a.parts.iter().any(|p| p.holds(middle, 1.)))
        else {
            continue;
        };
        let (strength, rough) = material("water");
        for points in top {
            rooms.entry((1, room, rough)).or_default().push(Face {
                points,
                strength,
                clear: true,
            });
        }
        left -= 2;
    }
    for (owner, rough, face) in defaults
        .into_iter()
        .flatten()
        .take(left.saturating_sub(TRIANGLES / 3))
    {
        rooms.entry((2, owner, rough)).or_default().push(face);
    }
    if !watch(1.0) {
        return Err(crate::STOPPED.into());
    }
    let scene = Scene::coloured(
        surface
            .iter()
            .map(|(i, _, colour)| (mesh.corners(*i).map(|c| c.at), false, *colour)),
        true,
    );
    let world = Surroundings {
        scene,
        surface,
        image,
        mesh,
        plan,
    };
    let side = if quality == 3 { 32 } else { 16 };
    let mut last = None;
    let mut pixels = Vec::new();
    let mut projection = [[0.; 3]; 3];
    for ((_, owner, rough), faces) in rooms.into_iter().take(GROUPS) {
        if !watch(1.0) {
            return Err(crate::STOPPED.into());
        }
        if last != Some(owner) {
            let Some(air) = shape.airs.get(owner) else {
                continue;
            };
            let (min, max) = limits(&air.parts);
            let mut at = [0, 1, 2].map(|i| (min[i] + max[i]) * 0.5);
            at[1] = min[1] + (max[1] - min[1]).min(360.) * 0.4;
            let inside = |p| {
                air.parts.iter().any(|part| part.holds(p, 0.))
                    && !shape
                        .masses
                        .iter()
                        .any(|m| m.parts.iter().any(|part| part.holds(p, 0.)))
            };
            if !inside(at) {
                let [a, b, c] = faces[0].points;
                at = wide(add(
                    scaled(add(a, add(b, c)), 1. / 3.),
                    scaled(unit(cross(sub(b, a), sub(c, a))), 4.),
                ));
            } else if let Some(light) = plan
                .lights
                .iter()
                .filter(|light| {
                    let delta = sub(light.at, at.map(|v| v as f32));
                    light.name.is_empty()
                        && light.lamp.is_empty()
                        && light.power >= 1.
                        && (0..3).all(|i| {
                            min[i] < f64::from(light.at[i]) && f64::from(light.at[i]) < max[i]
                        })
                        && dot(delta, delta) < light.radius * light.radius
                        && near_corner(delta)
                })
                .max_by(|a, b| a.power.total_cmp(&b.power))
            {
                let axis = if max[0] - min[0] > max[2] - min[2] {
                    0
                } else {
                    2
                };
                let mut offset = at;
                let limit = (max[axis] - min[axis]) * 0.18;
                offset[axis] += (f64::from(light.at[axis]) - at[axis]).clamp(-limit, limit);
                if inside(offset) {
                    at = offset;
                }
            }
            projection = [min, max, at].map(|p| p.map(|x| x as f32));
            let [low, high, eye] = projection;
            if (0..3).any(|i| !(low[i] < eye[i] && eye[i] < high[i])) {
                continue;
            }
            pixels = world.capture(eye, side);
            last = Some(owner);
        }
        out[5] += 1;
        out.extend([rough, 0]);
        out.extend((faces.len() as u16).to_le_bytes());
        for x in projection.into_iter().flatten() {
            out.extend(x.to_le_bytes());
        }
        out.extend(blur(&pixels, side, rough / 2).into_flattened());
        for face in faces {
            for v in face.points.into_iter().flatten() {
                out.extend(v.to_le_bytes());
            }
            out.extend([face.strength, u8::from(face.clear), 0, 0]);
        }
    }
    grid::append(&mut out, shape, model, &world, quality, watch)?;
    Ok(out)
}

pub struct Room {
    pub pixels: Vec<Pixel>,
    pub(crate) rough: u8,
    local: bool,
    pub(crate) faces: Vec<Face>,
    pub(crate) projection: Option<[[f32; 3]; 3]>,
    high: bool,
}

#[derive(Default)]
pub struct Reflections {
    pub field: crate::probes::Field,
    pub rooms: Vec<Room>,
    pub side: usize,
    pub quality: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Corner {
    pub at: Vec3,
    pub way: Vec3,
    pub strength: Vec3,
}

impl Reflections {
    pub fn read(bytes: &[u8], limit: u8) -> Option<Self> {
        let picture = reflection::read(bytes)?;
        let quality = limit.min(picture.quality);
        let side = if quality == 3 { 32 } else { 16 };
        let mut result = Self {
            field: if quality >= 2 {
                crate::probes::Field::from_grids(picture.grids, picture.masks)
            } else {
                crate::probes::Field::default()
            },
            rooms: vec![],
            side,
            quality,
        };
        if quality < 2 {
            return Some(result);
        }
        let total: usize = picture.rooms.iter().map(|r| r.faces.len()).sum();
        let mut extra = TRIANGLES.saturating_sub(total);
        for room in picture.rooms {
            let pixels = if picture.quality > quality {
                let mut dots = Vec::with_capacity(6 * side * side);
                for rows in room.pixels.chunks_exact(4 * side) {
                    for x in (0..2 * side).step_by(2) {
                        dots.push([0, 1, 2, 3].map(|k| {
                            let values = [x, x + 1, x + side * 2, x + side * 2 + 1];
                            (values.iter().map(|&i| u16::from(rows[i][k])).sum::<u16>() / 4) as u8
                        }));
                    }
                }
                dots
            } else {
                room.pixels.to_vec()
            };
            let mut faces: Vec<_> = room
                .faces
                .iter()
                .map(|face| {
                    let words = face.as_chunks::<4>().0;
                    let points =
                        [0, 1, 2].map(|i| [0, 1, 2].map(|j| f32::from_le_bytes(words[i * 3 + j])));
                    Face {
                        points,
                        strength: face[36],
                        clear: face[37] != 0,
                    }
                })
                .collect();
            let filter = if quality == 2 {
                let weight = if room.projection.is_some() {
                    u16::from(room.roughness)
                } else {
                    100
                };
                Some((65 + room.roughness / 2, weight, 100))
            } else if room.projection.is_some() && (16..32).contains(&room.roughness) {
                Some((room.roughness, 2, 3))
            } else {
                None
            };
            let mut pixels = if let Some((radius, weight, total)) = filter {
                let mut soft = blur(&pixels, side, radius);
                for (pixel, source) in soft.iter_mut().zip(pixels) {
                    for c in 0..3 {
                        pixel[c] = ((weight * u16::from(pixel[c])
                            + (total - weight) * u16::from(source[c])
                            + total / 2)
                            / total) as u8;
                    }
                }
                soft
            } else {
                pixels
            };
            if room.projection.is_some() {
                join_edges(&mut pixels, side);
            }
            let projection = room.projection.filter(|_| {
                if !result.field.rooms.is_empty() {
                    return true;
                }
                let limit = if room.roughness > 60 { 512. } else { 160. };
                refine(&mut faces, &mut extra, limit) || refine(&mut faces, &mut extra, limit * 2.)
            });
            result.rooms.push(Room {
                rough: room.roughness,
                local: !result.field.rooms.is_empty(),
                pixels,
                faces,
                projection,
                high: quality == 3,
            });
        }
        Some(result)
    }
}

fn refine(faces: &mut Vec<Face>, extra: &mut usize, limit: f32) -> bool {
    if *extra == 0 {
        return false;
    }
    let mut pieces = faces.clone();
    let mut i = 0;
    while i < pieces.len() {
        let face = pieces[i];
        let [a, b, c] = face.points;
        let [u, v, w] = [sub(a, b), sub(b, c), sub(c, a)].map(|d| dot(d, d));
        if u.max(v).max(w) <= limit * limit {
            i += 1;
            continue;
        }
        if pieces.len() - faces.len() == *extra {
            return false;
        }
        let [a, b, c] = if v > u && v >= w {
            [b, c, a]
        } else if w > u {
            [c, a, b]
        } else {
            [a, b, c]
        };
        let mid = scaled(add(a, b), 0.5);
        pieces[i].points = [a, mid, c];
        pieces.push(Face {
            points: [mid, b, c],
            ..face
        });
    }
    *extra -= pieces.len() - faces.len();
    *faces = pieces;
    true
}

fn near_corner(delta: Vec3) -> bool {
    let [x, y, z] = delta.map(f32::abs);
    x.min(y).min(z) > x.max(y).max(z) * std::f32::consts::FRAC_1_SQRT_2
}

fn project([min, max, at]: [Vec3; 3], p: Vec3, ray: Vec3) -> (Vec3, usize) {
    let mut reach = 1e6;
    let mut next = reach;
    let mut side = 6;
    for i in 0..3 {
        let wall = if ray[i] > 0. { max[i] } else { min[i] };
        if ray[i].abs() > 0.001 {
            let t = ((wall - p[i]) / ray[i]).max(0.);
            if t < reach {
                next = reach;
                reach = t;
                side = i * 2 + usize::from(ray[i] > 0.);
            } else if t < next {
                next = t;
            }
        }
    }
    if next < 1.25 * reach {
        let overlap = 1.25 * reach - next;
        reach -= overlap * overlap / reach;
    }
    let scale = 1. / (1. + reach);
    (
        add(scaled(sub(p, at), scale), scaled(ray, 1. - scale)),
        side,
    )
}

fn crossings(
    corners: [(Corner, usize); 3],
    sample: &impl Fn(Vec3) -> (Corner, usize),
    depth: u8,
    left: &mut usize,
    out: &mut Vec<Corner>,
) {
    let [a, b, c] = corners;
    if depth == 0 || *left < 3 || (a.1 == b.1 && b.1 == c.1) {
        out.extend([a.0, b.0, c.0]);
        return;
    }
    *left -= 3;
    let [ab, bc, ca] =
        [(a, b), (b, c), (c, a)].map(|(x, y)| sample(scaled(add(x.0.at, y.0.at), 0.5)));
    for piece in [[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]] {
        crossings(piece, sample, depth - 1, left, out);
    }
}

pub(crate) fn outside(points: [Vec3; 3], grid: &[f32; 16]) -> bool {
    let mut common = 15;
    for [x, y, z] in points {
        let axis = |i: usize| grid[i] * x + grid[4 + i] * y + grid[8 + i] * z + grid[12 + i];
        let (u, v, w) = (axis(0), axis(1), axis(3) + 0.5);
        common &= u8::from(u < -w)
            | (u8::from(u > w) << 1)
            | (u8::from(v < -w) << 2)
            | (u8::from(v > w) << 3);
        if common == 0 {
            return false;
        }
    }
    true
}

impl Room {
    pub fn vertices(&self, eye: Vec3, grid: &[f32; 16], clear: bool, output: &mut Vec<Corner>) {
        output.clear();
        if self.local && !self.high {
            return;
        }
        if !eye.iter().all(|v| v.is_finite() && v.abs() < 2e6) {
            return;
        }
        let nearby = self.projection.is_some() && !self.high;
        let mut amount = 1.;
        if let Some([min, max, _]) = self.projection {
            let distance = (0..3)
                .map(|i| (min[i] - eye[i]).max(eye[i] - max[i]))
                .fold(0., f32::max);
            let range = if self.high { 2048. } else { 1024. };
            if distance >= range {
                return;
            }
            amount = (2. - 2. * distance / range).min(1.);
        }
        let mut left = (TRIANGLES - self.faces.len()).min(self.faces.len() * 6);
        for face in &self.faces {
            if face.clear != clear || outside(face.points, grid) {
                continue;
            }
            let [a, b, c] = face.points;
            if nearby
                && face.points.iter().all(|&p| {
                    let d = sub(p, eye);
                    dot(d, d) >= 2560. * 2560.
                })
            {
                continue;
            }
            let normal = unit(cross(sub(b, a), sub(c, a)));
            let distance = dot(normal, sub(eye, a));
            if !(0.001..RANGE).contains(&distance) {
                continue;
            }
            let mirrored = sub(eye, scaled(normal, 2. * distance));
            let strength =
                f32::from(face.strength) * 0.01 * (2. - 2. * distance / RANGE).min(1.) * amount;
            let sample = |at| {
                let ray = sub(at, mirrored);
                let length = dot(ray, ray).sqrt().max(distance);
                let grazing = 1. - distance / length;
                let gain = if self.local {
                    0.23
                } else if self.high {
                    1.32
                } else {
                    1.06
                };
                let fade = if nearby {
                    ((2560. - length) / 1024.).clamp(0., 1.)
                } else {
                    1.
                };
                let strength = (strength * gain * (0.8 + 1.45 * grazing * grazing)).min(1.) * fade;
                let (way, side) = self
                    .projection
                    .map_or((ray, 6), |bounds| project(bounds, at, ray));
                (
                    Corner {
                        at,
                        way,
                        strength: [strength; 3],
                    },
                    side,
                )
            };
            let corners = face.points.map(sample);
            if !self.local
                && face.strength >= 10
                && self.projection.is_some()
                && (self.high || distance < 512.)
            {
                crossings(
                    corners,
                    &sample,
                    if self.high { 3 } else { 1 },
                    &mut left,
                    output,
                );
            } else {
                output.extend(corners.map(|p| p.0));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_or_three_faces_at_each_join_have_one_colour() {
        for side in [16, 32] {
            let mut pixels: Vec<_> = (0..6 * side * side).map(|i| [(i % 251) as u8; 4]).collect();
            join_edges(&mut pixels, side);
            let n = side as i32;
            for face in 0..6 {
                let get = |x, y| pixels[neighbour(face, side, x, y)];
                for p in 0..n {
                    assert_eq!(get(-1, p), get(0, p));
                    assert_eq!(get(n, p), get(n - 1, p));
                    assert_eq!(get(p, -1), get(p, 0));
                    assert_eq!(get(p, n), get(p, n - 1));
                }
            }
        }
    }

    #[test]
    fn discard_only_triangles_wholly_outside_a_view_plane() {
        let mut grid = [0.; 16];
        grid[0] = 1.;
        grid[5] = 1.;
        grid[11] = -1.;
        let a = [-3., 3., -2.];
        let b = [3., 3., -2.];
        assert!(outside([a, b, [0., 4., -2.]], &grid));
        assert!(!outside([a, b, [0., -3., -2.]], &grid));
        assert!(!outside([a, b, [0., 0., -2.]], &grid));
        assert!(outside([[0., 0., 2.]; 3], &grid));
    }

    #[test]
    fn lamp_stays_above_its_reflection_as_the_eye_moves() {
        let bounds = [[-400., 0., -900.], [400., 400., 500.], [0., 150., -200.]];
        let lamp = [120., 400., -600.];
        for eye in [[0., -100., 400.], [-240., -100., 100.]] {
            let floor = add(eye, scaled(sub(lamp, eye), 0.2));
            let (direction, _) = project(bounds, floor, sub(floor, eye));
            assert!(dot(unit(direction), unit(sub(lamp, bounds[2]))) > 0.99999);
        }
    }

    #[test]
    fn overlapping_grids_keep_the_halls_highlight() {
        use crate::probes::{Anchor, Grid, Probe};
        let mut map = Reflections {
            quality: 2,
            ..Default::default()
        };
        let mut hall = Grid {
            min: [-256., 0., -256.],
            max: [256.; 3],
            dims: [1; 3],
            probes: vec![Probe {
                visible: 1,
                ..Default::default()
            }],
            ..Default::default()
        };
        map.rooms.push(Room {
            rough: 40,
            local: false,
            pixels: vec![],
            faces: vec![Face {
                points: [[-120., 0., -120.], [-120., 0., 120.], [120., 0., 0.]],
                strength: 40,
                clear: false,
            }],
            projection: Some([hall.min, hall.max, [0., 128., 0.]]),
            high: false,
        });
        let inner = Grid {
            min: [-32., 96., -32.],
            max: [32., 160., 32.],
            ..hall.clone()
        };
        hall.anchors.push(Anchor {
            at: [0., 128., 0.],
            radius: 32.,
            colour: [1.; 3],
            ..Default::default()
        });
        map.field.rooms = vec![inner, hall];
        let mut out = vec![];
        map.highlights([0., 96., 0.], &[0.; 16], &mut out);
        assert!(!out.is_empty());
    }

    #[test]
    fn projected_reflections_fade_in_the_distance_on_normal() {
        let mut room = Room {
            rough: 40,
            local: false,
            pixels: vec![],
            faces: vec![Face {
                points: [[0.; 3], [0., 0., 50.], [50., 0., 0.]],
                strength: 40,
                clear: false,
            }],
            projection: Some([[-512., 0., -512.], [512., 400., 3200.], [0., 144., 0.]]),
            high: false,
        };
        let mut corners = vec![];
        room.vertices([0., 144., 900.], &[0.; 16], false, &mut corners);
        let near = corners[0].strength;
        assert!(near[0] > 0.5 && near == [near[0]; 3]);
        room.vertices([0., 144., 2048.], &[0.; 16], false, &mut corners);
        assert!(corners[0].strength[0] < near[0]);
        let far = [0., 144., 3000.];
        room.vertices(far, &[0.; 16], false, &mut corners);
        assert!(corners.is_empty());
        room.high = true;
        room.vertices(far, &[0.; 16], false, &mut corners);
        assert!(!corners.is_empty());
    }

    #[test]
    fn refine_only_the_edges_of_the_room() {
        let sample = |at: Vec3| {
            (
                Corner {
                    at,
                    ..Corner::default()
                },
                usize::from(at[0] > 0.),
            )
        };
        let mut budget = 15;
        let mut out = vec![];
        let a = sample([0., 0., 0.]);
        let b = sample([0., 0., 2.]);
        crossings(
            [a, b, sample([-2., 0., 0.])],
            &sample,
            3,
            &mut budget,
            &mut out,
        );
        assert_eq!((out.len(), budget), (3, 15));
        out.clear();
        crossings(
            [a, b, sample([2., 0., 0.])],
            &sample,
            3,
            &mut budget,
            &mut out,
        );
        assert_eq!((out.len(), budget), (48, 0));
        assert!(out.iter().any(|p| p.at[0] == 0.25));
    }

    #[test]
    fn subdivision_keeps_whole_surfaces_and_the_triangle_limit() {
        let floor = Face {
            points: [[0.; 3], [0., 0., 1024.], [64., 0., 0.]],
            strength: 42,
            clear: false,
        };
        let mut faces = vec![floor];
        let mut extra = 4;
        assert!(!refine(&mut faces, &mut extra, 132.));
        assert_eq!((faces.len(), extra), (1, 4));
        extra = TRIANGLES - 1;
        assert!(refine(&mut faces, &mut extra, 132.));
        assert_eq!(faces.len() + extra, TRIANGLES);
        let area: f32 = faces
            .iter()
            .map(|face| {
                let [a, b, c] = face.points;
                let size = cross(sub(b, a), sub(c, a))[1];
                assert!(size > 0.);
                size
            })
            .sum();
        assert_eq!(area, 65536.);
    }

    #[test]
    fn reflection_direction_and_quality() -> Result<(), &'static str> {
        let mut bytes = b"NXR1\x03\x01\0\0\x28\0\x01\0".to_vec();
        bytes.resize(12 + 6 * 32 * 32 * 4, 48);
        for n in [0f32, 0., 0., 0., 0., 1., 1., 0., 0.] {
            bytes.extend(n.to_le_bytes());
        }
        bytes.extend([12, 0, 0, 0]);
        let mut output = vec![];
        for level in 0..=3 {
            let result = Reflections::read(&bytes, level).ok_or("rejected valid room")?;
            if level < 2 {
                assert!(result.rooms.is_empty());
                continue;
            }
            let room = &result.rooms[0];
            assert_eq!(room.pixels.len(), 6 * result.side * result.side);
            assert!(room.pixels.iter().all(|p| *p == [48; 4]));
            room.vertices([1., 2., 3.], &[0.; 16], false, &mut output);
            assert_eq!(output.len(), 3);
            assert_eq!(output[0].way, [-1., 2., -3.]);
            room.vertices([-2., 2., 3.], &[0.; 16], false, &mut output);
            assert_eq!(output[0].way, [2., 2., -3.]);
            room.vertices([1., -2., 3.], &[0.; 16], false, &mut output);
            assert!(output.is_empty());
        }
        Ok(())
    }

    #[test]
    fn common_finishes_need_no_override() {
        for skin in [
            "tile157",
            "tile153",
            "tile107",
            "tile326",
            "marble",
            "polished_stone",
            "metal",
            "steel",
            "wet_tile",
            "glass",
            "water",
        ] {
            let (strength, rough) = material(skin);
            assert!((30..=50).contains(&strength), "{skin}");
            assert!((20..=45).contains(&rough), "{skin}");
        }
        for skin in [
            "tile137",
            "tile17",
            "tile18",
            "tile336",
            "stone",
            "rock",
            "dirt",
            "wood",
            "cloth",
            "grate",
            "metal_grate",
            "steel_mesh",
            "wet_wood",
            "waterfall",
        ] {
            assert_eq!(material(skin).0, 0, "{skin}");
        }
    }

    #[test]
    fn map_quality_and_side_override() -> Result<(), String> {
        use serde_json::json;
        let mut plan = json!({
            "start":{"at":[0,0,256]},
            "exit":{"at":[0,0,-256],"angle":180,"label":"leave"},
            "rooms":[{"name":"room","min":[-512,0,-512],"max":[512,384,512],
                      "faces":{"floor":{"reflection":32,"roughness":15}}}],
            "lights":[{"at":[0,320,0],"color":[1.0,0.2,0.1],"radius":768,"size":96}],
            "floor":"dirt","wall":"dirt","ceiling":"dirt","draft":true,"lightmap":256,
            "reflections":100
        });
        for mode in ["quarry", "off", "old", "normal", "high"] {
            plan["lighting"] = json!(mode);
            let files = crate::map_files(&Plan::from_json(&plan)?)?;
            let bytes = files.iter().find(|(name, _)| *name == FILE);
            if matches!(mode, "quarry" | "off") {
                assert!(bytes.is_none());
                continue;
            }
            let (_, bytes) = bytes.ok_or("missing reflection file")?;
            let result = Reflections::read(bytes, 3).ok_or("bad reflection file")?;
            if mode == "old" {
                assert!(result.rooms.is_empty());
                continue;
            }
            assert_eq!(result.side, if mode == "high" { 32 } else { 16 });
            assert_eq!(result.rooms.len(), 1);
            let room = &result.rooms[0];
            assert!(room.faces.iter().all(|f| f.strength == 32));
            assert!(room.pixels.iter().any(|p| p[0] > 150 && p[1] < 110));
        }
        for bad in [json!(-1), json!(101), json!(0.5), json!("25"), json!(true)] {
            plan["reflections"] = bad;
            assert!(Plan::from_json(&plan).is_err());
        }
        plan["reflections"] = json!(25);
        for key in ["reflection", "roughness"] {
            for bad in [json!(-1), json!(101), json!(0.5), json!("high")] {
                plan["rooms"][0]["faces"]["floor"][key] = bad;
                assert!(Plan::from_json(&plan).is_err());
            }
            plan["rooms"][0]["faces"]["floor"][key] = json!(0);
        }
        Ok(())
    }

    #[test]
    fn map_reflections_scale_solid_finishes_only() -> Result<(), String> {
        use serde_json::json;
        let mut value = json!({
            "lighting":"normal","draft":true,"lightmap":256,
            "start":{"at":[0,0,256]},
            "exit":{"at":[0,0,-256],"angle":180,"label":"leave"},
            "rooms":[{"name":"room","min":[-512,0,-512],"max":[512,384,512],
                "faces":{"ceiling":{"reflection":60,"roughness":15},
                         "north":{"reflection":20},"south":{"texture":"glass"}}}],
            "lights":[{"at":[0,320,0],"radius":768,"size":96}],
            "floor":"tile157","wall":"dirt","ceiling":"dirt",
            "triggers":[{"kind":"topwater","min":[-320,0,-64],"max":[-128,32,64]}]
        });
        assert_eq!(Plan::from_json(&value)?.reflections, 25);
        let mut fixed = None;
        for (amount, expected) in [
            (25, vec![5, 10, 15, 36, 46]),
            (0, vec![36, 46]),
            (100, vec![20, 36, 39, 46, 60]),
        ] {
            value["reflections"] = json!(amount);
            let mut files = crate::map_files(&Plan::from_json(&value)?)?;
            let i = files
                .iter()
                .position(|(name, _)| *name == FILE)
                .ok_or("missing reflections")?;
            let bytes = files.remove(i).1;
            let picture = reflection::read(&bytes).ok_or("bad reflections")?;
            let mut strengths: Vec<_> = picture
                .rooms
                .iter()
                .flat_map(|room| room.faces.iter().map(|face| face[36]))
                .collect();
            strengths.sort_unstable();
            strengths.dedup();
            assert_eq!(strengths, expected);
            let transparent: Vec<_> = picture
                .rooms
                .iter()
                .filter(|room| matches!(room.roughness, 24 | 28))
                .map(|room| (room.pixels.to_vec(), room.faces.to_vec()))
                .collect();
            let probes: Vec<_> = picture
                .grids
                .iter()
                .map(|grid| grid.probes.to_vec())
                .collect();
            assert!(!probes.is_empty());
            let unchanged = (files, transparent, probes);
            if let Some(first) = &fixed {
                assert!(first == &unchanged);
            } else {
                fixed = Some(unchanged);
            }
        }
        Ok(())
    }

    #[test]
    fn roughness_spreads_a_lamp() {
        let mut dots = vec![[0, 0, 0, 255]; 6 * 16 * 16];
        dots[52] = [255; 4];
        assert_eq!(blur(&dots, 16, 0), dots);
        let soft = blur(&dots, 16, 75);
        assert!(soft[52][0] < 255 && soft[53][0] > 0);
        dots[8 * 16 + 15] = [255; 4];
        let soft = blur(&dots, 16, 75);
        let next = neighbour(0, 16, 16, 8);
        assert_eq!(next, 5 * 16 * 16 + 8 * 16);
        assert!(soft[next][0] > 0);
        assert_eq!(soft[8 * 16 + 15], soft[next]);
        assert_eq!(material("dirt").0, 0);
        assert!(material("tile157").0 > 0);
    }
}
