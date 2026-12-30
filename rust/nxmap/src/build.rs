use crate::brush::{P, plus, times};
use crate::check::{UNHEARD, pickup};
use crate::face::{Model, Object, seen, uv};
use crate::light::{self, Baked, SKY, Watch};
use crate::map::{LIGHTMAPS, MESH, Mesh, SURFACES, Vec3, Vertex, ZONES};
use crate::optimise::layout;
use crate::place::{Faults, Place, Result};
use crate::plan::{Exit, Lighting, Plan};
use crate::png::Image;
use crate::sector::Cell;
use crate::shape::{Air, Body, Mass, Shape, Texture, UP, limits, turned, wide};
use crate::side::Coats;
use crate::trace::Scene;
use crate::vector::{add, scaled, sub};
use nxparse::content;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};

pub(crate) fn actor_lift(kind: &str) -> f32 {
    LIFTS
        .iter()
        .find(|(prefix, _)| kind.starts_with(prefix))
        .map_or(4.0, |(_, lift)| *lift)
}

const LIFTS: [(&str, f32); 40] = [
    ("start", 96.0),
    ("food_soda", 24.0),
    ("food_sixpack", 24.0),
    ("food_burger", 2.0),
    ("item_healthkit", 1.0),
    ("item_chocbar", 1.0),
    ("item_heart", 30.0),
    ("item_redkey", 68.0),
    ("item_greenkey", 68.0),
    ("item_bluekey", 68.0),
    ("item_boot", 29.0),
    ("xgen", 274.0),
    ("wgen", 70.0),
    ("item_scuba", 20.0),
    ("item_nightvision", 14.0),
    ("ammo_pistol", 24.0),
    ("ammo_mach", 18.0),
    ("ammo_shell", 17.0),
    ("ammo_shell3", 14.0),
    ("ammo_remote", 30.0),
    ("ammo_grenadebox", 56.0),
    ("ammo_grenade", 21.0),
    ("ammo_flame", 23.0),
    ("ammo_bloop", 26.0),
    ("armor_low", 36.0),
    ("armor_med", 38.0),
    ("armor_high", 36.0),
    ("gun_", 34.0),
    ("powerup_", 68.0),
    ("beast_skull", 128.0),
    ("beast_floater", 192.0),
    ("beast_orbbot", 192.0),
    ("beast_bat", 200.0),
    ("beast_invader", 256.0),
    ("officechair", 80.0),
    ("vent", 64.0),
    ("icecube", 46.0),
    ("statue", 14.0),
    ("ball", 14.0),
    ("cadaver", 10.0),
];
const SCENERY: [&str; 6] = [
    "vending",
    "vending2",
    "vending3",
    "vending_ammo",
    "vent",
    "ventrust",
];
pub const UNSEEN: [&str; 11] = [
    "dmonitor",
    "extingusher",
    "ladder",
    "minicomp",
    "moviecam",
    "post",
    "roadblock",
    "skulltorch",
    "standtorch",
    "toilet",
    "trashcan",
];
const WALL_HEIGHT: f64 = 128.0;
const WALL_FAR: f64 = 512.0;
const FRAMES_MAX: usize = 4096;

pub type Files = Vec<(&'static str, Vec<u8>)>;
type Row = BTreeMap<String, String>;

fn tint(body: &Body) -> [u8; 4] {
    let text = |key: &str| body.row.get(key).map(String::as_str);
    if !matches!(text("type"), Some("glass" | "hardglass")) {
        return [255; 4];
    }
    let clear: f32 = text("alpha").and_then(|a| a.parse().ok()).unwrap_or(0.5);
    let [r, g, b] = if body.skin == "glass" {
        [158, 194, 213]
    } else {
        [255; 3]
    };
    [r, g, b, (clear.clamp(0.0, 1.0) * 255.0) as u8]
}

pub fn bare(plan: &Plan) -> Plan {
    Plan {
        surfaces: Vec::new(),
        ..plan.clone()
    }
}

pub fn body_mesh(bare: &Plan, body: &Body, world: &Shape) -> Result<Mesh> {
    if crate::shaft::is_shaft(body) {
        return Ok(crate::shaft::mesh(body, world, bare));
    }
    let (min, max) = limits(&body.parts);
    let around = crate::brush::Brush::cuboid(min.map(|v| v - 8.0), max.map(|v| v + 8.0));
    let height = max[1] - min[1];
    let texture = Texture {
        base: max[1],
        about: times(plus(min, max), 0.5),
        fit: body.fit.then_some((min, max)),
        ..Texture::default()
    };
    let shape = Shape {
        airs: vec![Air {
            place: body.place,
            parts: around.into_iter().collect(),
            skins: crate::plan::Skins::all(&body.skin),
            base: 0.0,
            sky: None,
            long: false,
            coats: Coats::default(),
        }],
        masses: vec![Mass {
            coats: Coats::default(),
            place: body.place,
            parts: body.parts.clone(),
            skins: crate::plan::Skins::all(&body.skin),
            spec: "none",
            texture,
        }],
        bodies: Vec::new(),
        doors: 0,
        torn: false,
        gaps: false,
    };
    let model = Model::new(bare, &shape);
    let scale = f64::from(bare.scales.get(&body.skin).copied().unwrap_or(bare.scale));
    let mut out = Mesh::default();
    let color = tint(body);
    for flat in &model.flats {
        if matches!(model.looks[flat.look].object, Object::Air(_)) {
            continue;
        }
        let first = out.vertices.len() as u32;
        let mut ids: Vec<usize> = flat.triangles.as_flattened().to_vec();
        ids.sort_unstable();
        ids.dedup();
        for &id in &ids {
            let at = model.points[id];
            let mut from = texture;
            if from.fit.is_some() && flat.normal[1].abs() > 0.5 {
                from.fit = None;
            }
            let scale = if body.fit { height } else { scale };
            let local = plus(at, times(texture.about, -1.0));
            let seen = if from.fit.is_some() {
                at
            } else {
                from.about = [0.0; 3];
                from.base = height / 2.0;
                local
            };
            let own = turned(plus(at, times(body.home, -1.0)), -body.turn).map(|v| v as f32);
            let [x, y, z, w] = tilted(body.axis);
            out.vertices.push(Vertex {
                at: crate::field::turned([-x, -y, -z, w], own),
                uv: uv(&from, seen, flat.normal, scale),
                light_uv: [0.0; 2],
                color,
            });
        }
        for t in &flat.triangles {
            out.triangles
                .push(t.map(|id| first + ids.binary_search(&id).map_or(0, |i| i as u32)));
        }
    }
    if out.triangles.is_empty() {
        return body.place.wrong("", "its shape has no faces");
    }
    (out.min, out.max) = bounds(&out.vertices);
    Ok(out)
}

pub fn mesh_bytes(mesh: &Mesh) -> Vec<u8> {
    let mut out = Vec::with_capacity(80 + mesh.triangles.len() * 12 + mesh.vertices.len() * 32);
    out.extend((mesh.triangles.len() as u32).to_le_bytes());
    out.extend((mesh.vertices.len() as u32).to_le_bytes());
    out.extend(1f32.to_le_bytes());
    for v in mesh.min.iter().chain(&mesh.max) {
        out.extend(v.to_le_bytes());
    }
    out.resize(80, 0);
    for index in mesh.triangles.as_flattened() {
        out.extend(index.to_le_bytes());
    }
    for v in &mesh.vertices {
        for f in v.at.iter().chain(&v.uv).chain(&v.light_uv) {
            out.extend(f.to_le_bytes());
        }
        out.extend(v.color);
    }
    out
}

fn table(tag: &[u8], names: &[&str]) -> Vec<u8> {
    let mut out = tag.to_vec();
    out.resize(32, 0);
    out.extend((names.len() as u32).to_le_bytes());
    for name in names {
        let start = out.len();
        out.extend(name.as_bytes());
        out.resize(start + 32, 0);
    }
    out
}

type Quat = [f32; 4];

pub fn spun(a: Quat, b: Quat) -> Quat {
    let ([ax, ay, az, aw], [bx, by, bz, bw]) = (a, b);
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

fn facing(degrees: Vec3) -> Quat {
    let [x, y, z] = degrees.map(|d| (d.to_radians() / 2.0).sin_cos());
    let (x, y, z) = (
        [x.0, 0.0, 0.0, x.1],
        [0.0, y.0, 0.0, y.1],
        [0.0, 0.0, z.0, z.1],
    );
    spun(spun(y, x), z)
}

fn tilted([x, y, z]: P) -> Quat {
    if y < -0.9999 {
        return [1.0, 0.0, 0.0, 0.0];
    }
    let size = (x * x + z * z + (1.0 + y) * (1.0 + y)).sqrt();
    [z / size, 0.0, -x / size, (1.0 + y) / size].map(|v| v as f32)
}

fn stance(body: &Body) -> Quat {
    spun(facing([0.0, body.turn as f32, 0.0]), tilted(body.axis))
}

pub fn path_bytes(body: &Body, parent: Option<&Body>) -> Result<Vec<u8>> {
    let home = body.home.map(|v| v as f32);
    let start = [0.0, body.turn as f32, 0.0];
    let mut frames = vec![(home, start, true, 0)];
    let (mut last, mut from) = (home, start);
    let once = body
        .row
        .get("type")
        .is_some_and(|k| k == "destpathvator_trig");
    for (n, stop) in body.path.iter().enumerate() {
        let (next, to) = (add(home, stop.by), add(start, stop.turn));
        let count = ((stop.seconds * 60.0).round() as usize).max(1);
        let rest = if once && n + 1 < body.path.len() {
            (stop.wait * 60.0) as usize
        } else {
            0
        };
        if count.saturating_add(rest) > FRAMES_MAX - frames.len() {
            return body.place.wrong(
                "path",
                format!("a path can have at most {FRAMES_MAX} frames at 60 per second. Shorten the path or use fewer stops"),
            );
        }
        for i in 1..=count {
            let part = i as f32 / count as f32;
            let mix = |a: Vec3, b: Vec3| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * part);
            let wait = if i == count {
                (stop.wait * 60.0) as i32
            } else {
                0
            };
            frames.push((mix(last, next), mix(from, to), i == count, wait));
        }
        frames.extend(std::iter::repeat_n((next, to, false, 0), rest));
        (last, from) = (next, to);
    }
    let origin = parent.map_or([0.0; 3], |p| p.home.map(|v| v as f32));
    let [x, y, z, w] = parent.map_or([0.0, 0.0, 0.0, 1.0], stance);
    let back = [-x, -y, -z, w];
    let mut out = (frames.len() as u32).to_le_bytes().to_vec();
    for (at, turn, key, wait) in frames {
        let at = crate::field::turned(back, sub(at, origin));
        for f in at.iter().chain(&spun(back, facing(turn))) {
            out.extend(f.to_le_bytes());
        }
        out.extend(i32::from(key).to_le_bytes());
        out.extend(wait.to_le_bytes());
        out.extend([0; 28]);
    }
    Ok(out)
}

fn number(value: f32) -> String {
    format!("{value:.2}")
}

fn placed(row: &mut Row, at: Vec3, angle: f32) {
    let half = angle.to_radians() / 2.0;
    for (key, value) in ["cx", "cy", "cz"].into_iter().zip(at) {
        row.insert(key.to_owned(), number(value));
    }
    for (key, value) in [
        ("qx", 0.0),
        ("qy", half.sin()),
        ("qz", 0.0),
        ("qw", half.cos()),
    ] {
        row.insert(key.to_owned(), format!("{value:.6}"));
    }
}

fn boxed(row: &mut Row, min: Vec3, max: Vec3) {
    placed(row, scaled(add(min, max), 0.5), 0.0);
    for (key, value) in ["x0", "y0", "z0", "x1", "y1", "z1"]
        .into_iter()
        .zip(min.into_iter().chain(max))
    {
        row.insert(key.to_owned(), number(value));
    }
}

fn row(spec: &str, kind: &str, more: &[(&str, String)]) -> Row {
    let mut out = Row::from([
        ("spec".to_owned(), spec.to_owned()),
        ("type".to_owned(), kind.to_owned()),
    ]);
    out.extend(more.iter().map(|(k, v)| ((*k).to_owned(), v.clone())));
    out
}

fn against_wall(shape: &Shape, at: Vec3, angle: f32, place: Place, what: &str) -> Result<Vec3> {
    let (sin, cos) = f64::from(angle).to_radians().sin_cos();
    let from = plus(wide(at), [0.0, WALL_HEIGHT, 0.0]);
    let back = [sin, 0.0, cos];
    let far = shape.reach(from, back);
    let wall = plus(from, times(back, far)).map(|v| v as f32);
    if far <= WALL_FAR {
        return Ok(wall);
    }
    if shape.torn {
        return Err(Faults::default());
    }
    let found = if far <= 4096.0 {
        format!(
            "the first wall behind it is {far:.0} units away, at [{}]",
            wall.map(crate::decimal).join(", ")
        )
    } else {
        "there is no wall behind it".to_owned()
    };
    place.wrong("at", format!(
        "{what} at [{}] hangs on the wall behind it, and {found}. `angle` is the way it faces, away from its wall. Put it within {WALL_FAR} units of the wall",
        at.map(crate::decimal).join(", ")
    ))
}

fn solid_at(shape: &Shape, at: P, side: f64, own: Place) -> Option<String> {
    let holds = |m: &&Mass| m.place != own && m.parts.iter().any(|b| b.holds(at, side));
    let solid = shape.masses.iter().find(holds)?;
    let (min, max) = limits(&solid.parts);
    Some(format!(
        "is inside a solid part that goes from [{}] to [{}]",
        min.map(crate::decimal).join(", "),
        max.map(crate::decimal).join(", ")
    ))
}

fn usual(kind: &str) -> &'static [(&'static str, &'static str)] {
    match kind {
        "topwater" | "topfogwater" | "flatwater" => &[
            ("alpha", "0.70"),
            ("wname", "water"),
            ("rc", "0"),
            ("gc", "0"),
            ("bc", "1"),
        ],
        "water" => &[("wname", "water")],
        "lava" => &[("wname", "lavapool")],
        "nuke" => &[("wname", "nukepool")],
        "secret" => &[("wname", "secret")],
        _ if kind.contains("trig") => &[("wname", "trigger")],
        _ => &[],
    }
}

fn glow([r, g, b]: [f32; 3]) -> &'static str {
    let (low, high) = (r.min(g).min(b), r.max(g).max(b));
    if high - low < high / 4.0 {
        "f3"
    } else if r == high {
        match (g > r / 3.0 && g > b, b > r / 2.0) {
            (true, _) => "f11",
            (_, true) => "f6",
            _ => "f5",
        }
    } else if g == high {
        "f10"
    } else if r > g && r > b / 3.0 {
        "f6"
    } else {
        "f9"
    }
}

pub fn rows(
    plan: &Plan,
    shape: &Shape,
    sectors: &[Cell],
    faults: &mut Faults,
) -> Vec<(Option<Place>, Row)> {
    let mut rows = Vec::new();
    for (i, light) in plan.lights.iter().enumerate() {
        let at = wide(light.at);
        let place = plan.place("lights", i);
        if !shape.gaps && !shape.open(at) {
            let why = solid_at(shape, at, 0.0, place)
                .unwrap_or_else(|| "is in a wall, or outside every room".to_owned());
            let what = format!(
                "the light at [{}] {why}. Put it in the air of a room",
                light.at.map(crate::decimal).join(", ")
            );
            faults.keep::<()>(place.wrong("at", what));
        }
        let [r, g, b] = light.color.map(number);
        let mut more = vec![
            ("rc", r),
            ("gc", g),
            ("bc", b),
            ("rad", number(light.radius)),
        ];
        let mut kind = "spot";
        if light.flare > 0.0 {
            kind = glow(light.color);
            more.push(("frad", number(light.flare)));
            more.push(("extra", "_add".to_owned()));
        }
        let mut row = row("light", kind, &more);
        placed(&mut row, light.at, 0.0);
        if plan.lighting.modern() && !light.name.is_empty() {
            crate::objects::lamp(&mut row, light);
        }
        rows.push((Some(place), row));
    }
    for (min, max) in sectors {
        let mut vis = row("zone", "vis", &[]);
        boxed(&mut vis, min.map(|v| v as f32), max.map(|v| v as f32));
        rows.push((None, vis));
    }
    let always = [("skill", "255".to_owned())];
    let mut start = row("actor", "start", &always);
    placed(
        &mut start,
        add(plan.start.0, [0.0, 96.0, 0.0]),
        plan.start.1,
    );
    if !plan.rows.lost("start") {
        rows.push((Some(Place::whole("start")), start));
    }
    let place = Place::whole("exit");
    match &plan.exit {
        _ if plan.rows.lost("exit") => {}
        Exit::Button {
            at,
            angle,
            tag,
            label,
        } => {
            let mut exit = row("actor", "exitbutton", &always);
            let wall = against_wall(shape, *at, *angle, place, "the button");
            placed(&mut exit, faults.keep(wall).unwrap_or(*at), *angle);
            if *tag != 0 {
                exit.insert("tag".to_owned(), tag.to_string());
            }
            if !label.is_empty() {
                exit.insert("wname".to_owned(), label.clone());
            }
            rows.push((Some(place), exit));
        }
        Exit::Zone { min, max } => {
            let mut exit = row("zone", "exitzone", &[]);
            boxed(&mut exit, *min, *max);
            rows.push((Some(place), exit));
        }
        Exit::Tag(tag) => {
            let mut exit = row("actor", "exitmap", &always);
            exit.insert("tag".to_owned(), tag.to_string());
            placed(&mut exit, add(plan.start.0, [0.0, 48.0, 0.0]), 0.0);
            rows.push((Some(place), exit));
        }
    }
    for body in &shape.bodies {
        let mut row = row(
            "mover",
            "",
            &[("name", body.name.clone()), ("skin", body.skin.clone())],
        );
        placed(&mut row, body.home.map(|v| v as f32), body.turn as f32);
        if body.axis != UP {
            for (key, value) in ["qx", "qy", "qz", "qw"].into_iter().zip(stance(body)) {
                row.insert(key.to_owned(), format!("{value:.6}"));
            }
        }
        row.extend(body.row.clone());
        if plan.lighting.modern()
            && body.place.list == "movers"
            && let Some(m) = body.place.index.and_then(|i| plan.movers.get(i))
        {
            m.glow.write(&mut row, &m.skin, &m.link, true, true);
        }
        rows.push(((!crate::shaft::is_shaft(body)).then_some(body.place), row));
    }
    let few = shape.few_movers(plan);
    for (i, actor) in plan.actors.iter().enumerate() {
        let place = plan.place("actors", i);
        if UNSEEN.contains(&actor.kind.as_str()) {
            let what = format!(
                "a {} shows nothing in a level made from a plan. Build it from props or blocks. `torchfire` is a flame, and the texture `ladderwall` can be climbed",
                actor.kind
            );
            faults.keep::<()>(place.wrong("kind", what));
        }
        let spec = if actor.kind.starts_with("item_") {
            "item"
        } else if SCENERY.contains(&actor.kind.as_str()) {
            "sharedeco"
        } else if matches!(actor.kind.as_str(), "plant" | "cadaver") {
            "actdeco"
        } else {
            "actor"
        };
        let mut row = row(spec, &actor.kind, &[("skill", actor.skill.to_string())]);
        let mounted = actor.kind.starts_with("switch_") || actor.kind == "numpad";
        let at = if mounted && actor.lift.is_none() {
            let what = format!("the {}", actor.kind);
            let wall = against_wall(shape, actor.at, actor.angle, place, &what);
            faults.keep(wall).unwrap_or(actor.at)
        } else {
            let usual = actor_lift(&actor.kind);
            add(actor.at, [0.0, actor.lift.unwrap_or(usual), 0.0])
        };
        if (actor.kind.starts_with("beast_") || pickup(&actor.kind))
            && let Some(why) = solid_at(shape, wide(at), -1.0, place)
        {
            let what = format!(
                "the {} at [{}] {why}. Put it beside the part, or on top of it",
                actor.kind,
                actor.at.map(crate::decimal).join(", ")
            );
            faults.keep::<()>(place.wrong("at", what));
        }
        placed(&mut row, at, actor.angle);
        for (key, value) in [("tag", actor.tag), ("dtag", actor.sends)] {
            if value != 0 {
                row.insert(key.to_owned(), value.to_string());
            }
        }
        if !actor.link.is_empty() {
            if let Some(body) = shape.bodies.iter().find(|b| b.label == actor.link) {
                row.insert("link".to_owned(), body.name.clone());
            } else if !few {
                let what = format!(
                    "`link` names `{}`, but no mover has that `name`",
                    actor.link
                );
                faults.keep::<()>(place.wrong("link", what));
            }
        }
        row.extend(actor.set.clone());
        actor.glow.write(
            &mut row,
            &actor.kind,
            &actor.link,
            false,
            plan.lighting.modern(),
        );
        rows.push((Some(place), row));
    }
    for (i, trigger) in plan.triggers.iter().enumerate() {
        let mut row = row("zone", &trigger.kind, &[]);
        for (key, value) in usual(&trigger.kind) {
            row.insert((*key).to_owned(), (*value).to_owned());
        }
        boxed(&mut row, trigger.min, trigger.max);
        let sends = match trigger.sends {
            0 if trigger.kind.contains("trig") => UNHEARD,
            number => number,
        };
        for (key, value) in [("tag", trigger.tag), ("dtag", sends)] {
            if value != 0 {
                row.insert(key.to_owned(), value.to_string());
            }
        }
        row.extend(trigger.set.clone());
        rows.push((Some(plan.place("triggers", i)), row));
    }
    for (_, row) in &mut rows {
        if row.contains_key("nxglow") {
            row.insert("nxquality".into(), reflection_level(plan).to_string());
        }
    }
    rows
}

fn zones(rows: &[(Option<Place>, Row)]) -> String {
    let mut out = String::from("<vecsurf>\n");
    for (i, (_, row)) in rows.iter().enumerate() {
        out.push_str("\t<zone");
        if !row.contains_key("name") {
            let _ = write!(out, " name=\"zone_{i}\"");
        }
        for (key, value) in row {
            let _ = write!(out, " {key}=\"{value}\"");
        }
        out.push_str(" />\n");
    }
    out.push_str("</vecsurf>\n");
    out
}

pub struct Level {
    pub shape: Shape,
    pub model: Model,
    pub rows: Vec<(Option<Place>, Row)>,
}

impl Level {
    pub fn new(plan: &Plan) -> std::result::Result<Self, String> {
        let shape = Shape::new(plan).map_err(|e| {
            format!(
                "{e}\nThe things and lights are checked once the rooms and solid parts are right."
            )
        })?;
        let mut faults = Faults::default();
        let rows = rows(plan, &shape, &layout(plan, &shape), &mut faults);
        faults.told()?;
        let model = Model::new(plan, &shape);
        triangles(&model)?;
        Ok(Self { shape, model, rows })
    }

    pub fn draft(plan: &Plan, shape: Shape, prepared: Option<Model>) -> Self {
        let sectors = layout(plan, &shape);
        let rows = rows(plan, &shape, &sectors, &mut Faults::default());
        let model = prepared.unwrap_or_else(|| Model::new(plan, &shape));
        Self { shape, model, rows }
    }
}

pub fn triangles(model: &Model) -> Result<()> {
    let count: usize = model.flats.iter().map(|f| f.triangles.len()).sum();
    if count > content::TRIANGLES_MAX as usize {
        let what = format!(
            "the level has {count} triangles; the loader takes {}. Use fewer or simpler pillars, arches, props and trims",
            content::TRIANGLES_MAX
        );
        return Err(Place::PLAN.fault("", what).into());
    }
    Ok(())
}

pub fn level_mesh(shape: &Shape, model: &Model, light: Option<&Baked>) -> (Mesh, Vec<[usize; 2]>) {
    let mut mesh = Mesh::default();
    let mut ends = Vec::with_capacity(model.flats.len());
    for flat in &model.flats {
        let look = &model.looks[flat.look];
        let first = mesh.vertices.len() as u32;
        let mut ids: Vec<usize> = flat.triangles.as_flattened().to_vec();
        ids.sort_unstable();
        ids.dedup();
        for &id in &ids {
            let at = model.points[id];
            mesh.vertices.push(Vertex {
                at: at.map(|v| v as f32),
                uv: seen(shape, look, at, flat.normal),
                light_uv: light.map_or([0.0; 2], |baked| baked.uv(model, flat.chart, at)),
                color: [255; 4],
            });
        }
        for t in &flat.triangles {
            mesh.triangles
                .push(t.map(|id| first + ids.binary_search(&id).map_or(0, |i| i as u32)));
        }
        ends.push([mesh.vertices.len(), mesh.triangles.len()]);
    }
    (mesh.min, mesh.max) = bounds(&mesh.vertices);
    (mesh, ends)
}

fn clear_parts(dir: &Path) {
    if !fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()) {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut parts = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else { return };
        let name = entry.file_name();
        let Some(n) = name.to_str().and_then(|s| s.parse::<u8>().ok()) else {
            return;
        };
        if n > 70 || name != n.to_string().as_str() {
            return;
        }
        if !entry.file_type().is_ok_and(|t| t.is_file()) {
            return;
        }
        parts.push(entry.path());
    }
    for part in parts {
        let _ = fs::remove_file(part);
    }
    let _ = fs::remove_dir(dir);
}

fn prepare(out: &Path) -> std::io::Result<(fs::File, PathBuf)> {
    let dir = out.canonicalize()?;
    let root = dir.ancestors().find(|p| p.join("mod.txt").is_file());
    let parent = root.and_then(Path::parent).unwrap_or(&dir);
    let base = if parent
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("mods"))
    {
        parent.parent().unwrap_or(parent)
    } else {
        parent
    };
    let mut key = DefaultHasher::new();
    dir.hash(&mut key);
    let name = format!(".nxmap-build-{:016x}", key.finish());
    #[cfg(not(windows))]
    let lock = fs::File::open(&dir)?;
    #[cfg(windows)]
    let lock = {
        use std::os::windows::fs::OpenOptionsExt;
        const DELETE_ON_CLOSE: u32 = 0x04000000;
        const OPEN_REPARSE_POINT: u32 = 0x00200000;
        fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .custom_flags(DELETE_ON_CLOSE | OPEN_REPARSE_POINT)
            .open(base.join(format!("{name}.lock")))?
    };
    lock.lock()?;
    clear_parts(&dir.join(".nxmap-build"));
    let mut i = 0;
    loop {
        let pending = base.join(format!("{name}-{i}"));
        clear_parts(&pending);
        match fs::create_dir(&pending) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => i += 1,
            result => return result.map(|()| (lock, pending)),
        }
    }
}

pub fn write_map(plan: &Plan, out_dir: &Path) -> std::result::Result<Vec<String>, String> {
    let files = map_files(plan)?;
    let failed = |e: std::io::Error| format!("{}: {e}", out_dir.display());
    fs::create_dir_all(out_dir).map_err(failed)?;
    let (_lock, pending) = prepare(out_dir).map_err(failed)?;
    let write = || {
        let mut names = Vec::new();
        let files = files
            .into_iter()
            .map(|(name, data)| (name.to_owned(), data));
        for (name, data) in files.chain(pictures(plan)) {
            let path = out_dir.join(&name);
            let failed = |e: std::io::Error| format!("{}: {e}", path.display());
            let part = pending.join(names.len().to_string());
            let mut file = fs::File::create_new(part).map_err(failed)?;
            match fs::symlink_metadata(&path) {
                Ok(meta) if !meta.is_file() => {
                    return Err(format!("{}: expected a regular file", path.display()));
                }
                Ok(meta) => {
                    fs::File::options()
                        .write(true)
                        .open(&path)
                        .map_err(failed)?;
                    file.set_permissions(meta.permissions()).map_err(failed)?;
                }
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(e) => return Err(failed(e)),
            }
            file.write_all(&data).map_err(failed)?;
            names.push(name);
        }
        for (i, name) in names.iter().enumerate() {
            let path = out_dir.join(name);
            fs::rename(pending.join(i.to_string()), &path)
                .map_err(|e| format!("{}: {e}", path.display()))?;
        }
        if !names.iter().any(|n| n == crate::reflection::FILE) {
            let old = out_dir.join(crate::reflection::FILE);
            if fs::symlink_metadata(&old).is_ok_and(|m| {
                m.is_file() && m.len() <= nxparse::content::reflection::MAX_BYTES as u64
            }) && fs::read(&old)
                .is_ok_and(|data| nxparse::content::reflection::read(&data).is_some())
            {
                fs::remove_file(old).map_err(failed)?;
            }
        }
        Ok(names)
    };
    let result = write();
    fs::remove_dir_all(&pending).map_err(|e| format!("{}: {e}", pending.display()))?;
    result
}

pub fn pictures(plan: &Plan) -> Vec<(String, Vec<u8>)> {
    let paint = |p| crate::paint::paint(p).encode();
    let all = plan.pictures.iter();
    let shafts = crate::shaft::names(plan).into_iter().filter_map(|name| {
        let image = crate::shaft::image(&name)?;
        Some((format!("{name}.png"), image.encode()))
    });
    all.map(|p| (format!("{}.png", p.name), paint(p)))
        .chain(shafts)
        .collect()
}

pub fn map_files(plan: &Plan) -> std::result::Result<Files, String> {
    map_files_watched(plan, &|_| true)
}

pub fn map_files_watched(plan: &Plan, watch: &Watch<'_>) -> std::result::Result<Files, String> {
    map_files_with_light(plan, watch, None)
}

pub fn map_files_with_light(
    plan: &Plan,
    watch: &Watch<'_>,
    saved: Option<Image>,
) -> std::result::Result<Files, String> {
    let level = Level::new(plan)?;
    let baked = if let Some(baked) = saved.and_then(|image| light::reuse(plan, &level.model, image))
    {
        baked
    } else {
        light::bake(
            plan,
            &level.shape,
            &level.model,
            &scene(plan, &level),
            0,
            watch,
        )?
    };
    files(plan, &level, Some(&baked), watch)
}

pub struct Lit {
    pub reflections: Vec<u8>,
    pub image: Image,
    pub mesh: Mesh,
}

pub fn lit(value: &Value, draft: bool, watch: &Watch<'_>) -> std::result::Result<Lit, String> {
    let (mut plan, _) = Plan::open(value);
    plan.draft |= draft;
    let (shape, _) = Shape::draft(&plan);
    let model = Model::new(&plan, &shape);
    let rows = vec![];
    let level = Level { shape, model, rows };
    lit_level(&plan, &level, watch)
}

pub(crate) fn lit_level(
    plan: &Plan,
    level: &Level,
    watch: &Watch<'_>,
) -> std::result::Result<Lit, String> {
    let scene = scene(plan, level);
    let baked = light::bake(plan, &level.shape, &level.model, &scene, SKY, watch)?;
    let (mesh, _) = level_mesh(&level.shape, &level.model, Some(&baked));
    Ok(Lit {
        reflections: crate::reflection::bake(
            plan,
            &level.shape,
            &level.model,
            &mesh,
            &baked.image,
            reflection_level(plan),
            watch,
        )?,
        image: baked.image,
        mesh,
    })
}

pub fn scene(plan: &Plan, Level { shape, model, .. }: &Level) -> Scene {
    let corner = |p: P| p.map(|v| v as f32);
    let points = &model.points;
    let game = plan.lighting != Lighting::Quarry;
    let modern = plan.lighting.modern();
    let lamps = plan.lighting == Lighting::Zlightmap;
    let glows = |of: Object| matches!(of, Object::Mass(i) if shape.masses[i].spec == "unlit");
    let casts = |f: &&crate::face::Flat| {
        let look = &model.looks[f.look];
        !game
            || ((modern || look.skin != "sky")
                && !((lamps || modern) && glows(look.object))
                && !(modern
                    && ["add", "semi", "alpha"]
                        .iter()
                        .any(|s| look.spec.contains(s)))
                && !["noshad", "novis", "blend"]
                    .iter()
                    .any(|s| look.spec.contains(s)))
    };
    let level = model.flats.iter().filter(casts).flat_map(|f| {
        let sky = model.looks[f.look].skin == "sky";
        let tint = if modern {
            light::albedo(&model.looks[f.look].skin)
        } else {
            [1.0; 3]
        };
        let of = move |t: &[usize; 3]| (t.map(|i| corner(points[i])), sky, tint);
        f.triangles.iter().map(of)
    });
    let doors = shape.shutters().flat_map(|b| &b.parts).flat_map(|part| {
        let (faces, shift) = if game {
            let end = part.planes[0];
            let centre = times(plus(part.min, part.max), 0.5);
            (
                &part.faces[..1],
                times(end.normal, end.height(centre) + 0.01),
            )
        } else {
            (&part.faces[..], [0.0; 3])
        };
        faces.iter().flat_map(move |face| {
            (2..face.len()).map(move |i| {
                let tri = [face[0], face[i - 1], face[i]];
                (tri.map(|p| corner(plus(p, shift))), false, [1.0; 3])
            })
        })
    });
    Scene::coloured(level.chain(doors), plan.draft || lamps)
}

fn reflection_level(plan: &Plan) -> u8 {
    match plan.lighting {
        Lighting::Old => 1,
        Lighting::Normal => 2,
        Lighting::High => 3,
        _ => 0,
    }
}

pub fn files(
    plan: &Plan,
    Level { shape, model, rows }: &Level,
    light: Option<&Baked>,
    watch: &Watch<'_>,
) -> std::result::Result<Files, String> {
    let (mesh, ends) = level_mesh(shape, model, light);
    let large = mesh.triangles.len() > content::MODEL_TRIANGLES_MAX as usize
        || mesh.vertices.len() > content::MODEL_VERTICES_MAX as usize
        || rows
            .iter()
            .filter(|(_, r)| r.get("type").is_some_and(|t| t == "vis"))
            .count()
            > content::OLD_VIS_MAX;
    let mut surfaces = String::from("<vecsurf");
    if plan.stream && mesh.triangles.len() > 65536 / 3 && mesh.vertices.len() > 32768 {
        surfaces.push_str(" stream=\"1\"");
    }
    if large {
        surfaces.push_str(" large=\"1\"");
    }
    surfaces.push_str(">\n");
    let mut run = [0, 0];
    let mut count = 0;
    let groups = plan.compact.then(|| crate::optimise::groups(shape));
    let key = |i: usize| {
        let look = &model.looks[model.flats[i].look];
        (
            crate::optimise::group(look, groups.as_deref()),
            look.skin.as_str(),
            look.spec.as_str(),
        )
    };
    for (i, flat) in model.flats.iter().enumerate() {
        if i + 1 < model.flats.len() && key(i + 1) == key(i) {
            continue;
        }
        let end = ends[i];
        if end[1] > run[1] {
            let look = &model.looks[flat.look];
            let (min, max) = bounds(&mesh.vertices[run[0]..end[0]]);
            let _ = writeln!(
                surfaces,
                "\t<mesh id=\"{count}\" skin=\"{}\" spec=\"{}\" start=\"{}\" num=\"{}\" x0=\"{:.2}\" y0=\"{:.2}\" z0=\"{:.2}\" x1=\"{:.2}\" y1=\"{:.2}\" z1=\"{:.2}\" />",
                look.skin,
                look.spec,
                run[1],
                end[1] - run[1],
                min[0],
                min[1],
                min[2],
                max[0],
                max[1],
                max[2]
            );
            count += 1;
        }
        run = end;
    }
    surfaces.push_str("</vecsurf>\n");
    if mesh.triangles.is_empty() {
        return Err("rooms: nothing is left of the level once the solid parts are in".to_owned());
    }

    let names: Vec<&str> = shape.bodies.iter().map(|b| b.name.as_str()).collect();
    let mut meshes = table(b"mdx4vec", &names);
    let bare = bare(plan);
    for body in &shape.bodies {
        meshes.extend(mesh_bytes(&body_mesh(&bare, body, shape)?));
    }
    let moving: Vec<&Body> = shape.bodies.iter().filter(|b| !b.path.is_empty()).collect();
    let names: Vec<&str> = moving.iter().map(|b| b.name.as_str()).collect();
    let mut paths = table(b"vecpath3", &names);
    for body in moving {
        let parent = shape.bodies.iter().find(|b| b.label == body.link);
        paths.extend(path_bytes(body, parent.filter(|_| !body.link.is_empty()))?);
    }

    let mut files = vec![
        (MESH, mesh_bytes(&mesh)),
        (SURFACES, surfaces.into_bytes()),
        (ZONES, zones(rows).into_bytes()),
        ("moverData.mdv4", meshes),
        ("pathMover.pbin", paths),
        ("mover.script", b"func \"setMover\"\nendfunc\n".to_vec()),
    ];
    for (name, data) in &files {
        accepted(name, data, &files[3].1)?;
    }
    if let Some(baked) = light {
        let image = baked.image.encode();
        accepted(LIGHTMAPS[0], &image, &files[3].1)?;
        files.insert(3, (LIGHTMAPS[0], image));
        let reflection = crate::reflection::bake(
            plan,
            shape,
            model,
            &mesh,
            &baked.image,
            reflection_level(plan),
            watch,
        )?;
        if !reflection.is_empty() {
            accepted(crate::reflection::FILE, &reflection, &[])?;
            files.push((crate::reflection::FILE, reflection));
        }
    }
    Ok(files)
}

fn accepted(name: &str, data: &[u8], meshes: &[u8]) -> std::result::Result<(), String> {
    content::accept(&format!("data/map/map_level/{name}"), data, meshes)
        .map(|_| ())
        .map_err(|e| format!("{name}: the loader would refuse this level: {e}"))
}

fn bounds(vertices: &[Vertex]) -> (Vec3, Vec3) {
    vertices.iter().fold(
        ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]),
        |(min, max), v| {
            (
                [0, 1, 2].map(|a| min[a].min(v.at[a])),
                [0, 1, 2].map(|a| max[a].max(v.at[a])),
            )
        },
    )
}

#[cfg(test)]
mod tests {
    use super::glow;

    #[test]
    #[allow(clippy::unwrap_used)]
    fn unfinished_files_stay_out_of_the_mod_list_and_the_zip() {
        let game = std::env::temp_dir().join(format!("nxmap-game-{}", std::process::id()));
        let mods = game.join("mods");
        let folder = mods.join("two_rooms");
        let level = folder.join("maps/map_rooms");
        std::fs::create_dir(&game).unwrap();
        std::fs::create_dir_all(&level).unwrap();
        std::fs::write(folder.join("mod.txt"), "id = two_rooms").unwrap();
        let (lock, pending) = super::prepare(&level).unwrap();
        let part = pending.join("0");
        std::fs::write(&part, "unfinished").unwrap();
        drop(lock);
        let outside = !pending.starts_with(mods.canonicalize().unwrap());
        let (lock, _) = super::prepare(&level).unwrap();
        assert!(!part.exists());
        drop(lock);
        std::fs::remove_dir_all(game).unwrap();
        assert!(outside, "staged files are under mods");
    }

    #[test]
    fn a_flare_has_the_colour_of_its_light() {
        let shown = [
            ([1.0, 0.93, 0.8], "f3"),
            ([1.0, 0.45, 0.15], "f11"),
            ([1.0, 0.1, 0.1], "f5"),
            ([0.2, 1.0, 0.3], "f10"),
            ([0.2, 0.5, 1.0], "f9"),
            ([0.6, 0.2, 1.0], "f6"),
        ];
        for (color, name) in shown {
            assert_eq!(glow(color), name, "{color:?}");
        }
    }
}
