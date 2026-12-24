use crate::brush::{
    Brush, P, Plane, Points, Stitch, area, cross, dot, less, long, merged, plus, split, times,
    triangles, unit,
};
use crate::plan::{Plan, Side, Skins};
use crate::shape::{Shape, Texture, turned, wide};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Object {
    Air(usize),
    Mass(usize),
}

const SMALL: f32 = 128.0;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Look {
    pub owner: usize,
    pub skin: String,
    pub spec: String,
    pub scale: u32,
    pub object: Object,
}

impl Look {
    pub fn lit(&self) -> bool {
        !matches!(
            self.skin.as_str(),
            "sky" | "fullwhite" | "fullblack" | "rembull"
        ) && !self.spec.contains("light")
            && !self.spec.contains("unlit")
    }
}

pub struct Flat {
    pub normal: P,
    pub look: usize,
    pub ring: Vec<usize>,
    pub triangles: Vec<[usize; 3]>,
    pub chart: usize,
}

pub struct Chart {
    pub origin: P,
    pub u: P,
    pub v: P,
    pub size: [f64; 2],
    pub normal: P,
    pub lit: bool,
    pub rings: Vec<Vec<P>>,
}

pub struct Model {
    pub points: Vec<P>,
    pub looks: Vec<Look>,
    pub flats: Vec<Flat>,
    pub charts: Vec<Chart>,
}

struct Raw {
    poly: Vec<P>,
    normal: P,
    air: usize,
    object: Object,
}

struct Part<'a> {
    brush: &'a Brush,
    object: usize,
}

fn extent(poly: &[P]) -> (P, P) {
    poly.iter()
        .fold(([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]), |(l, h), p| {
            (
                [0, 1, 2].map(|a| l[a].min(p[a])),
                [0, 1, 2].map(|a| h[a].max(p[a])),
            )
        })
}

fn without(polys: &mut Vec<Vec<P>>, brush: &Brush, push: P) {
    let touched = polys.iter().any(|p| {
        let (min, max) = extent(p);
        brush.meets(min, max)
    });
    if !touched {
        return;
    }
    let mut left = Vec::with_capacity(polys.len());
    for poly in polys.drain(..) {
        let (min, max) = extent(&poly);
        if brush.meets(min, max) {
            left.extend(brush.carve(poly, push, 0.0).1);
        } else {
            left.push(poly);
        }
    }
    *polys = left;
}

fn boundary(shape: &Shape) -> Vec<Raw> {
    let airs: Vec<Part<'_>> = shape
        .airs
        .iter()
        .enumerate()
        .flat_map(|(object, a)| a.parts.iter().map(move |brush| Part { brush, object }))
        .collect();
    let masses: Vec<Part<'_>> = shape
        .masses
        .iter()
        .enumerate()
        .flat_map(|(object, m)| m.parts.iter().map(move |brush| Part { brush, object }))
        .collect();
    let mut out = Vec::new();
    for (i, part) in airs.iter().enumerate() {
        for (plane, face) in part.brush.planes.iter().zip(&part.brush.faces) {
            let (outward, inward) = (plane.normal, times(plane.normal, -1.0));
            let (min, max) = extent(face);
            let mut polys = vec![face.clone()];
            for (j, other) in airs.iter().enumerate() {
                if i == j || !other.brush.meets(min, max) {
                    continue;
                }
                without(&mut polys, other.brush, outward);
                if j < i {
                    without(&mut polys, other.brush, inward);
                }
            }
            for mass in masses.iter().filter(|m| m.brush.meets(min, max)) {
                without(&mut polys, mass.brush, outward);
                without(&mut polys, mass.brush, inward);
            }
            out.extend(polys.into_iter().map(|mut poly| {
                poly.reverse();
                Raw {
                    poly,
                    normal: inward,
                    air: part.object,
                    object: Object::Air(part.object),
                }
            }));
        }
    }
    for (i, part) in masses.iter().enumerate() {
        for (plane, face) in part.brush.planes.iter().zip(&part.brush.faces) {
            let (outward, inward) = (plane.normal, times(plane.normal, -1.0));
            let (min, max) = extent(face);
            let mut polys = vec![face.clone()];
            for (j, other) in masses.iter().enumerate() {
                if i == j || !other.brush.meets(min, max) {
                    continue;
                }
                without(&mut polys, other.brush, outward);
                if j > i {
                    without(&mut polys, other.brush, inward);
                }
            }
            for air in airs.iter().filter(|a| a.brush.meets(min, max)) {
                let mut left = Vec::new();
                for poly in polys {
                    let (inside, rest) = air.brush.carve(poly, outward, 0.0);
                    if !inside.is_empty() {
                        out.push(Raw {
                            poly: inside,
                            normal: outward,
                            air: air.object,
                            object: Object::Mass(part.object),
                        });
                    }
                    left.extend(rest);
                }
                polys = left;
            }
        }
    }
    out
}

fn side_of(normal: P) -> Side {
    if normal[1] > 0.5 {
        Side::Floor
    } else if normal[1] < -0.5 {
        Side::Ceiling
    } else {
        Side::Wall
    }
}

fn dressed(plan: &Plan, shape: &Shape, raw: Raw) -> Vec<(Vec<P>, Look)> {
    let side = side_of(raw.normal);
    let of = |s: &Skins| match side {
        Side::Floor => s.floor.clone(),
        Side::Ceiling => s.ceiling.clone(),
        _ => s.wall.clone(),
    };
    let air = &shape.airs[raw.air];
    let own = match raw.object {
        Object::Air(_) => String::new(),
        Object::Mass(i) => of(&shape.masses[i].skins),
    };
    let skin = [own, of(&air.skins), of(&plan.skins)]
        .into_iter()
        .find(|s| !s.is_empty())
        .unwrap_or_default();
    let spec = match raw.object {
        Object::Air(_) => "none",
        Object::Mass(i) => shape.masses[i].spec,
    };
    let look = Look {
        owner: raw.air,
        skin,
        spec: spec.to_owned(),
        scale: 0,
        object: raw.object,
    };
    let mut out = Vec::new();
    match (air.sky, raw.object) {
        (Some(height), Object::Air(_)) if side != Side::Floor => {
            let sky = Look {
                skin: "sky".to_owned(),
                ..look.clone()
            };
            if side == Side::Ceiling {
                out.push((raw.poly, sky));
            } else {
                let level = Plane {
                    normal: [0.0, 1.0, 0.0],
                    at: height,
                };
                let (low, high) = split(&raw.poly, &level);
                out.extend([(low, look), (high, sky)]);
                out.retain(|(poly, _)| !poly.is_empty());
            }
        }
        _ => out.push((raw.poly, look)),
    }
    for patch in &plan.surfaces {
        if patch.side != Side::Any && patch.side != side {
            continue;
        }
        let (low, high) = (wide(patch.min), wide(patch.max));
        let near = |(poly, _): &(Vec<P>, Look)| {
            let (min, max) = extent(poly);
            (0..3).all(|a| min[a] - 2.0 < high[a] && max[a] + 2.0 > low[a])
        };
        if !out.iter().any(near) {
            continue;
        }
        let Some(brush) = Brush::cuboid(low, high) else {
            continue;
        };
        let mut next = Vec::with_capacity(out.len());
        for (poly, look) in out {
            let (min, max) = extent(&poly);
            if !brush.meets(min.map(|v| v - 1.0), max.map(|v| v + 1.0)) {
                next.push((poly, look));
                continue;
            }
            let (inside, rest) = brush.carve(poly, raw.normal, 1.0);
            next.extend(rest.into_iter().map(|p| (p, look.clone())));
            if !inside.is_empty() {
                let mut changed = look;
                if !patch.skin.is_empty() {
                    changed.skin.clone_from(&patch.skin);
                }
                changed.spec.clone_from(&patch.spec);
                changed.scale = patch.scale as u32;
                next.push((inside, changed));
            }
        }
        out = next;
    }
    for (_, look) in &mut out {
        if look.scale == 0 {
            let small = matches!(look.object, Object::Mass(i) if shape.masses[i].texture.small);
            let usual = if small {
                plan.scale.min(SMALL)
            } else {
                plan.scale
            };
            look.scale = plan.scales.get(&look.skin).copied().unwrap_or(usual) as u32;
        }
    }
    out
}

fn key(normal: P, point: P) -> [i64; 4] {
    let [x, y, z] = normal.map(|v| (v * 4096.0).round() as i64);
    [x, y, z, (dot(normal, point) * 16.0).round() as i64]
}

type Rings = (P, Vec<Vec<usize>>);

impl Model {
    pub fn new(plan: &Plan, shape: &Shape) -> Self {
        let mut points = Points::default();
        let mut groups: BTreeMap<(Look, [i64; 4]), Rings> = BTreeMap::new();
        for raw in boundary(shape) {
            let normal = raw.normal;
            for (poly, look) in dressed(plan, shape, raw) {
                let ring: Vec<usize> = poly.iter().map(|&p| points.id(p)).collect();
                groups
                    .entry((look, key(normal, poly[0])))
                    .or_insert_with(|| (normal, Vec::new()))
                    .1
                    .push(ring);
            }
        }
        let points = points.list;
        let mut looks: Vec<Look> = Vec::new();
        let mut flats: Vec<Flat> = Vec::new();
        let mut charted: BTreeMap<(Object, usize, bool, [i64; 4]), Vec<usize>> = BTreeMap::new();
        for ((look, plane), (normal, rings)) in groups {
            if looks.last() != Some(&look) {
                looks.push(look.clone());
            }
            for ring in merged(&points, normal, rings) {
                charted
                    .entry((look.object, look.owner, look.lit(), plane))
                    .or_default()
                    .push(flats.len());
                flats.push(Flat {
                    normal,
                    look: looks.len() - 1,
                    ring,
                    triangles: Vec::new(),
                    chart: 0,
                });
            }
        }
        let used: Vec<usize> = {
            let mut used = vec![false; points.len()];
            for &id in flats.iter().flat_map(|f| &f.ring) {
                used[id] = true;
            }
            (0..points.len()).filter(|&i| used[i]).collect()
        };
        let stitch = Stitch::new(&points, &used);
        for flat in &mut flats {
            let ring = stitch.threaded(&points, &flat.ring);
            flat.triangles = triangles(&points, &ring);
        }
        let mut charts = Vec::new();
        for ((_, _, lit, _), members) in charted {
            let whole = chart(&points, &flats, &members, lit);
            let filled: f64 = whole.rings.iter().map(|r| area(r)).sum();
            if members.len() == 1 || !lit || filled > whole.size[0] * whole.size[1] * 0.4 {
                for &i in &members {
                    flats[i].chart = charts.len();
                }
                charts.push(whole);
                continue;
            }
            for i in members {
                flats[i].chart = charts.len();
                charts.push(chart(&points, &flats, &[i], lit));
            }
        }
        Self {
            points,
            looks,
            flats,
            charts,
        }
    }
}

fn chart(points: &[P], flats: &[Flat], members: &[usize], lit: bool) -> Chart {
    let normal = flats[members[0]].normal;
    let rings: Vec<Vec<P>> = members
        .iter()
        .map(|&i| flats[i].ring.iter().map(|&p| points[p]).collect())
        .collect();
    let corners: Vec<P> = rings.concat();
    let mut best: Option<Chart> = None;
    for ring in &rings {
        for (i, &a) in ring.iter().enumerate() {
            let edge = less(ring[(i + 1) % ring.len()], a);
            if long(edge) < 1.0 {
                continue;
            }
            let u = unit(edge);
            let v = cross(normal, u);
            let range = |way: P| {
                corners
                    .iter()
                    .map(|&p| dot(p, way))
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), x| {
                        (l.min(x), h.max(x))
                    })
            };
            let (ru, rv) = (range(u), range(v));
            let size = [ru.1 - ru.0, rv.1 - rv.0];
            let smaller = best
                .as_ref()
                .is_none_or(|b| size[0] * size[1] < b.size[0] * b.size[1] * 0.999);
            if smaller {
                let level = times(normal, dot(normal, a));
                best = Some(Chart {
                    origin: plus(level, plus(times(u, ru.0), times(v, rv.0))),
                    u,
                    v,
                    size,
                    normal,
                    lit,
                    rings: Vec::new(),
                });
            }
        }
    }
    let mut out = best.unwrap_or(Chart {
        origin: corners[0],
        u: [1.0, 0.0, 0.0],
        v: [0.0, 0.0, 1.0],
        size: [1.0, 1.0],
        normal,
        lit: false,
        rings: Vec::new(),
    });
    out.rings = rings;
    out
}

pub fn uv(texture: &Texture, at: P, normal: P, scale: f64) -> [f32; 2] {
    let at = plus(
        turned(less(at, texture.about), -texture.turn),
        texture.about,
    );
    let normal = turned(normal, -texture.turn);
    let flat = (normal[0] * normal[0] + normal[2] * normal[2]).sqrt();
    if let Some((min, max)) = texture.fit {
        let size = less(max, min).map(|v| v.max(1.0));
        let part = [0, 1, 2].map(|a| (at[a] - min[a]) / size[a]);
        let times = |a: usize, b: usize| (size[a] / size[b]).round().max(1.0);
        if normal[1].abs() > 0.5 {
            let (u, v) = (part[0] * times(0, 2), part[2] * times(2, 0));
            return [u as f32, v as f32];
        }
        let across = usize::from(normal[2].abs() < normal[0].abs()) * 2;
        let up = if texture.stack { times(1, across) } else { 1.0 };
        let times = times(across, 1);
        let sign = if across == 0 { normal[2] } else { -normal[0] };
        let u = if sign < 0.0 {
            1.0 - part[across]
        } else {
            part[across]
        };
        return [(u * times) as f32, ((1.0 - part[1]) * up) as f32];
    }
    let (u, v) = if normal[1].abs() > 0.5 {
        (at[0], at[2] * normal[1].signum())
    } else {
        let along = [normal[2] / flat, -normal[0] / flat];
        (
            at[0] * along[0] + at[2] * along[1],
            (texture.base - at[1]) / flat,
        )
    };
    [(u / scale) as f32, (v / scale) as f32]
}
