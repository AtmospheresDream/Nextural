use crate::brush::{P, less, long, plus, times};
use crate::build::{Level, bare, body_mesh, files, level_mesh, path_bytes, rows, triangles};
use crate::check::{Problem, Weight, kinds, no_texture, unknown_textures};
use crate::face::{Model, Object, side_of};
use crate::map::{Map, Mesh, Vec3, Zone, read_files};
use crate::place::{NAMES, Place, joined};
use crate::plan::{Plan, Side};
use crate::shape::{Shape, overlap, wide};
use crate::side::{Coats, holds};
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub air: Place,
    pub place: Place,
    pub side: Side,
    pub normal: Vec3,
    pub texture: String,
    pub spec: String,
    pub first: u32,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Flank {
    pub place: Place,
    pub name: String,
    pub normal: P,
    pub ring: Vec<P>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stuff {
    Air,
    Solid,
    Mover,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Solid {
    pub place: Place,
    pub stuff: Stuff,
    pub min: P,
    pub max: P,
    pub faces: Vec<Vec<P>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Moved {
    pub zone: Zone,
    pub mesh: Mesh,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Geometry {
    pub mesh: Mesh,
    pub faces: Vec<Face>,
    pub flanks: Vec<Flank>,
    pub solids: Vec<Solid>,
    pub movers: Vec<Moved>,
    pub shafts: Vec<Place>,
    pub things: Vec<Zone>,
    pub problems: Vec<Problem>,
}

impl Geometry {
    pub fn face(&self, triangle: u32) -> Option<&Face> {
        let after = self.faces.partition_point(|f| f.first <= triangle);
        let face = self.faces.get(after.checked_sub(1)?)?;
        (triangle < face.first + face.count).then_some(face)
    }

    pub fn flank(&self, triangle: u32, at: Vec3) -> Option<&Flank> {
        let face = self.face(triangle)?;
        let same = |f: &&Flank| {
            f.place == face.place
                && long(less(f.normal, wide(face.normal))) < 0.001
                && holds(&f.ring, f.normal, wide(at))
        };
        self.flanks.iter().find(same)
    }
}

const SOLIDS: [&str; 7] = [
    "stairs", "ramps", "walls", "blocks", "pillars", "hulls", "props",
];

fn buried(shape: &Shape, model: &Model) -> Vec<Problem> {
    if shape.torn {
        return Vec::new();
    }
    let seen: BTreeSet<Place> = model
        .looks
        .iter()
        .filter_map(|look| match look.object {
            Object::Mass(i) => Some(shape.masses[i].place),
            Object::Air(_) => None,
        })
        .collect();
    let mut out: Vec<Problem> = Vec::new();
    for mass in &shape.masses {
        let place = mass.place;
        if seen.contains(&place) || !SOLIDS.contains(&place.list) {
            continue;
        }
        let mut airs = shape.airs.iter().flat_map(|a| &a.parts);
        let meets = airs.any(|air| mass.parts.iter().any(|part| overlap(part, air)));
        if !meets && out.last().is_none_or(|p| p.place != Some(place)) {
            let what = "lies outside every room, so nothing of it is there. A solid part counts only in the air of a room";
            out.push(Problem {
                weight: Weight::Warning,
                code: "solid-outside",
                ..place.fault("", format!("{place}: {what}"))
            });
        }
    }
    out
}

pub fn geometry(value: &Value) -> Geometry {
    geometry_with(value, None)
}

pub fn geometry_with(value: &Value, cuts: Option<&mut crate::Cuts>) -> Geometry {
    make_geometry(value, cuts).0
}

pub struct Prepared(std::sync::Arc<Value>, Model);

pub fn prepare(
    value: &std::sync::Arc<Value>,
    cuts: Option<&mut crate::Cuts>,
) -> (Geometry, Prepared) {
    let (geometry, model) = make_geometry(value, cuts);
    (geometry, Prepared(value.clone(), model))
}

fn make_geometry(value: &Value, cuts: Option<&mut crate::Cuts>) -> (Geometry, Model) {
    let (plan, level, faults) = draft(value, cuts);
    geometry_of(value, plan, level, faults)
}

impl crate::Cuts {
    pub fn light_preview(
        &mut self,
        value: &Value,
        watch: &crate::light::Watch<'_>,
    ) -> Result<(crate::Lit, Geometry), String> {
        let (mut plan, level, faults) = draft(value, Some(self));
        let original = plan.draft;
        plan.draft = true;
        let lit = crate::build::lit_level(&plan, &level, watch)?;
        if !watch(1.) {
            return Err(crate::STOPPED.into());
        }
        plan.draft = original;
        Ok((lit, geometry_of(value, plan, level, faults).0))
    }
}

fn draft(value: &Value, cuts: Option<&mut crate::Cuts>) -> (Plan, Level, crate::place::Faults) {
    let (plan, mut faults) = Plan::open(value);
    let (shape, more) = Shape::draft(&plan);
    faults.0.extend(more.0);
    let model = Model::prepared(&plan, &shape, cuts);
    let level = Level {
        shape,
        model,
        rows: Vec::new(),
    };
    (plan, level, faults)
}

fn geometry_of(
    value: &Value,
    plan: Plan,
    Level { shape, model, .. }: Level,
    mut faults: crate::place::Faults,
) -> (Geometry, Model) {
    let rows = rows(&plan, &shape, &[], &mut faults);
    if !plan.rooms.is_empty() {
        faults.keep(triangles(&model));
    }
    let mut out = Geometry::default();
    let ends;
    (out.mesh, ends) = level_mesh(&shape, &model, None);
    let mut first = 0;
    for (flat, end) in model.flats.iter().zip(ends) {
        let look = &model.looks[flat.look];
        out.faces.push(Face {
            air: shape.airs[look.owner].place,
            place: match look.object {
                Object::Air(i) => shape.airs[i].place,
                Object::Mass(i) => shape.masses[i].place,
            },
            side: side_of(flat.normal),
            normal: flat.normal.map(|v| v as f32),
            texture: look.skin.clone(),
            spec: look.spec.clone(),
            first,
            count: end[1] as u32 - first,
        });
        first = end[1] as u32;
    }
    out.problems = buried(&shape, &model);
    let bare = bare(&plan);
    let (moving, things): (Vec<Zone>, Vec<Zone>) = rows
        .into_iter()
        .map(|(place, row)| Zone::of(row, place))
        .partition(|zone| zone.spec == "mover");
    for (zone, body) in moving.into_iter().zip(&shape.bodies) {
        if crate::shaft::is_shaft(body) {
            out.shafts.push(body.place);
        }
        if !body.path.is_empty() {
            faults.keep(path_bytes(body, None));
        }
        if let Some(mesh) = faults.keep(body_mesh(&bare, body, &shape)) {
            out.movers.push(Moved { zone, mesh });
        }
    }
    out.things = things;
    for z in &out.things {
        if z.tag == 0
            && let Some(place) = z.place
            && place.list == "actors"
            && value
                .pointer(&place.pointer())
                .is_some_and(|row| row["wait"] == "asleep")
        {
            out.problems.push(Problem {
                code: "enemy-uncalled",
                weight: Weight::Warning,
                message: "This enemy sleeps but nobody calls it.".into(),
                place: Some(place),
                at: Some(z.at),
                key: "wait".into(),
            });
        }
    }
    let all = out.things.iter().chain(out.movers.iter().map(|m| &m.zone));
    out.problems.extend(kinds(all));
    out.problems.splice(0..0, faults.0);
    let of = |place: Place, coats: &Coats| -> Vec<Flank> {
        let own = coats.named().map(|piece| Flank {
            place,
            name: piece.name.clone(),
            normal: piece.normal,
            ring: piece.ring.clone(),
        });
        own.collect()
    };
    out.flanks = (shape.airs.iter().flat_map(|a| of(a.place, &a.coats)))
        .chain(shape.masses.iter().flat_map(|m| of(m.place, &m.coats)))
        .collect();
    let airs = shape
        .airs
        .into_iter()
        .map(|a| (a.place, Stuff::Air, a.parts));
    let masses = shape.masses.into_iter();
    let masses = masses.map(|m| (m.place, Stuff::Solid, m.parts));
    let fixed = airs.chain(masses);
    let fixed =
        fixed.flat_map(|(place, stuff, parts)| parts.into_iter().map(move |b| (place, stuff, b)));
    let bodies = shape.bodies.into_iter();
    let bodies = bodies.flat_map(|b| b.pieces.into_iter().zip(b.parts));
    let bodies = bodies.map(|(place, brush)| (place, Stuff::Mover, brush));
    out.solids = fixed
        .chain(bodies)
        .map(|(place, stuff, brush)| Solid {
            place,
            stuff,
            min: brush.min,
            max: brush.max,
            faces: brush.faces,
        })
        .collect();
    let Geometry {
        solids, problems, ..
    } = &mut out;
    located(value, solids, problems);
    (out, model)
}

fn located(plan: &Value, solids: &[Solid], problems: &mut [Problem]) {
    for problem in problems.iter_mut().filter(|p| p.at.is_none()) {
        problem.at = problem.place.and_then(|place| spot(plan, solids, place));
    }
}

fn spot(plan: &Value, solids: &[Solid], place: Place) -> Option<Vec3> {
    if place == Place::PLAN {
        return None;
    }
    let row = plan.pointer(&place.pointer())?;
    if let Some(at) = written(row) {
        return Some(at);
    }
    let of = |s: &&Solid| {
        s.place == place
            || Place {
                part: None,
                ..s.place
            } == place
    };
    let mut own = solids.iter().filter(of);
    if let Some(first) = own.next() {
        let (min, max) = own.fold((first.min, first.max), |(min, max), s| {
            (
                [0, 1, 2].map(|a| min[a].min(s.min[a])),
                [0, 1, 2].map(|a| max[a].max(s.max[a])),
            )
        });
        return Some(times(plus(min, max), 0.5).map(|v| v as f32));
    }
    let room = ["from", "room"].iter().find_map(|k| row.get(k)?.as_str())?;
    let mut rooms = plan.get("rooms")?.as_array()?.iter();
    written(rooms.find(|r| r.get("name").and_then(Value::as_str) == Some(room))?)
}

fn written(row: &Value) -> Option<Vec3> {
    let numbers = |v: &Value| -> Option<Vec<f32>> {
        let list = v.as_array()?.iter();
        list.map(|n| Some(n.as_f64()? as f32)).collect()
    };
    let point = |key: &str| -> Option<Vec3> { numbers(row.get(key)?)?.try_into().ok() };
    let middle = |a: Vec3, b: Vec3| [0, 1, 2].map(|i| f32::midpoint(a[i], b[i]));
    let corner = || {
        let [x, z]: [f32; 2] = numbers(row.get("corners")?.get(0)?)?.try_into().ok()?;
        Some([x, row.get("bottom")?.as_f64()? as f32, z])
    };
    let first = || numbers(row.get("points")?.get(0)?)?.try_into().ok();
    point("at")
        .or_else(|| point("from"))
        .or_else(|| Some(middle(point("min")?, point("max")?)))
        .or_else(corner)
        .or_else(first)
        .filter(|at| at.iter().all(|v| v.is_finite()))
}

const TEXTURES: [&str; 8] = [
    "texture", "floor", "wall", "ceiling", "panel", "glass", "lamp", "edge",
];

fn worn(plan: &Value, skin: &str) -> Option<(Place, String)> {
    fn key(value: &Value, skin: &str) -> Option<String> {
        let mut fields = value
            .as_object()?
            .iter()
            .filter(|(name, _)| *name != "editor");
        fields.find_map(|(name, value)| match value {
            Value::String(word) => {
                (word == skin && TEXTURES.contains(&name.as_str())).then(|| name.clone())
            }
            Value::Object(_) => Some(joined(name, &key(value, skin)?)),
            _ => None,
        })
    }
    NAMES.iter().find_map(|&list| {
        let whole = Place::whole(list);
        match plan.pointer(&whole.pointer())? {
            Value::Array(rows) => rows
                .iter()
                .enumerate()
                .find_map(|(i, row)| Some((Place::row(list, i), key(row, skin)?))),
            Value::Object(fields) if whole == Place::PLAN => TEXTURES
                .iter()
                .find(|key| fields.get(**key).and_then(Value::as_str) == Some(skin))
                .map(|key| (whole, (*key).to_owned())),
            _ => None,
        }
    })
}

pub(crate) fn unlit(plan: &Plan, shape: Shape) -> Result<Map, String> {
    unlit_with(plan, &Level::draft(plan, shape, None))
}

fn unlit_with(plan: &Plan, level: &Level) -> Result<Map, String> {
    let mut map = with_places(read_files(&files(plan, level, None, &|_| true)?)?, level);
    for name in crate::shaft::names(plan) {
        map.files.insert(format!("{name}.png"), 0);
    }
    for picture in &plan.pictures {
        map.files.insert(format!("{}.png", picture.name), 0);
    }
    Ok(map)
}

fn with_places(mut map: Map, level: &Level) -> Map {
    for (zone, (place, _)) in map.zones.iter_mut().zip(&level.rows) {
        zone.place = *place;
    }
    map
}

pub fn named(map: Map, plan: &Plan) -> Map {
    match Level::new(plan) {
        Ok(level) => with_places(map, &level),
        Err(_) => map,
    }
}

const APART: [&str; 4] = ["two-starts", "start-blocked", "start-low", "thing-outside"];

fn stands_alone(plan: &Plan, problem: &Problem) -> bool {
    let list = problem.place.map_or("", |p| p.list);
    problem.weight != Weight::Error
        || matches!(list, "lights" | "start" | "exit" | "trims")
        || matches!(list, "actors" | "triggers") && !plan.rows.lost(list)
}

pub fn inspect(value: &Value, textures: &[String]) -> Vec<Problem> {
    inspect_told(value, textures, &BTreeSet::new())
}

pub fn inspect_told(value: &Value, textures: &[String], told: &BTreeSet<i64>) -> Vec<Problem> {
    inspect_geometry(value, textures, told, &geometry(value))
}

pub fn inspect_geometry(
    value: &Value,
    textures: &[String],
    told: &BTreeSet<i64>,
    geometry: &Geometry,
) -> Vec<Problem> {
    inspect_with(value, textures, told, geometry, None)
}

pub fn inspect_with(
    value: &Value,
    textures: &[String],
    told: &BTreeSet<i64>,
    geometry: &Geometry,
    prepared: Option<Prepared>,
) -> Vec<Problem> {
    let mut problems = geometry.problems.clone();
    let (plan, _) = Plan::open(value);
    let (shape, _) = Shape::draft(&plan);
    let broken = problems.iter().any(|p| p.weight == Weight::Error);
    if broken && shape.gaps {
        return problems;
    }
    let whole = !shape.torn && problems.iter().all(|p| stands_alone(&plan, p));
    let level = Level::draft(
        &plan,
        shape,
        prepared
            .filter(|p| std::ptr::eq(value, p.0.as_ref()))
            .map(|p| p.1),
    );
    crate::reflection::check_sources(&plan, &level.shape, &level.model, &mut problems);
    let map = match unlit_with(&plan, &level) {
        Ok(map) => map,
        Err(_) if broken => return problems,
        Err(message) => return vec![Place::PLAN.fault("", message)],
    };
    let mut found = crate::told::check_told_all(&map, told);
    found.retain(|p| !matches!(p.code, "no-lightmap" | "unknown-kind"));
    if broken {
        let known = |p: &Problem| p.place.is_some() && problems.iter().any(|q| q.place == p.place);
        found.retain(|p| {
            !matches!(p.code, "no-start" | "no-exit")
                && (whole || APART.contains(&p.code))
                && !known(p)
        });
    }
    problems.extend(found);
    if !textures.is_empty() {
        for skin in unknown_textures(&map, textures) {
            let (place, key) = worn(value, skin).unwrap_or((Place::PLAN, String::new()));
            problems.push(Problem {
                code: "texture",
                ..place.fault(&key, no_texture(skin))
            });
        }
    }
    located(value, &geometry.solids, &mut problems);
    problems.sort_by_key(|p| p.weight);
    problems
}
