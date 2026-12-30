use crate::brush::{Brush, P, TOUCH, convex_parts, dot, less, long, plus, times, turning, unit};
use crate::map::Vec3;
use crate::place::{Faults, Place, Result};
use crate::plan::{
    Block, Faces, Frame, Hulk, Light, Moving, Opening, Opens, Outline, Panel, Parts, Passage,
    Pillar, Plan, Prop, Ramp, Room, Skins, Stair, Stop, Trim, Wall,
};
use crate::side::{self, Coats, Piece};
use std::collections::{BTreeMap, BTreeSet};

type Flat = [f64; 2];

const SLIDING: [&str; 9] = [
    "closedoor",
    "fastdoor",
    "keepdoor",
    "usedoor",
    "usedoorstay",
    "keydoor_red",
    "keydoor_green",
    "keydoor_blue",
    "destpathvator_trig",
];
const SWINGING: [&str; 3] = ["swingdoor", "rotdoor", "wooddoor"];
pub const OWN_LIGHT: f32 = 0.35;
const FIELD: &str = "energydoor";
const PATH_KINDS: [&str; 6] = [
    "vator",
    "vator_backforth",
    "destpathvator_trig",
    "pathvator",
    "pathvator_backforth",
    "keepdoor",
];
pub const UP: P = [0.0, 1.0, 0.0];
const LIP: f64 = 16.0;
const ARC: usize = 8;
const PANE: f64 = 8.0;
const LAMP: f64 = 8.0;

pub struct Air {
    pub place: Place,
    pub parts: Vec<Brush>,
    pub skins: Skins,
    pub base: f64,
    pub sky: Option<f64>,
    pub long: bool,
    pub coats: Coats,
}

impl Air {
    pub fn texture(&self) -> Texture {
        foot(self.base)
    }
}

pub struct Mass {
    pub place: Place,
    pub parts: Vec<Brush>,
    pub skins: Skins,
    pub spec: &'static str,
    pub texture: Texture,
    pub coats: Coats,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Texture {
    pub base: f64,
    pub turn: f64,
    pub about: P,
    pub fit: Option<(P, P)>,
    pub stack: bool,
    pub small: bool,
}

pub struct Body {
    pub place: Place,
    pub name: String,
    pub pieces: Vec<Place>,
    pub parts: Vec<Brush>,
    pub home: P,
    pub turn: f64,
    pub axis: P,
    pub skin: String,
    pub fit: bool,
    pub path: Vec<Stop>,
    pub row: BTreeMap<String, String>,
    pub label: String,
    pub link: String,
}

pub struct Shape {
    pub airs: Vec<Air>,
    pub masses: Vec<Mass>,
    pub bodies: Vec<Body>,
    pub doors: usize,
    pub torn: bool,
    pub gaps: bool,
}

pub fn wide(v: Vec3) -> P {
    v.map(f64::from)
}

pub fn turned(p: P, degrees: f64) -> P {
    if degrees == 0.0 {
        return p;
    }
    let (sin, cos) = degrees.to_radians().sin_cos();
    [p[0] * cos + p[2] * sin, p[1], p[2] * cos - p[0] * sin]
}

fn sound(brush: Option<Brush>, place: Place) -> Result<Brush> {
    match brush {
        Some(brush) => Ok(brush),
        None => place.wrong("", "the shape is flat or too thin to build"),
    }
}

fn upright(corners: &[Flat], bottom: f64, top: f64) -> Option<Brush> {
    let ring: Vec<P> = corners.iter().map(|c| [c[0], bottom, c[1]]).collect();
    Brush::tube(&ring, [0.0, top - bottom, 0.0])
}

fn outline(o: &Outline, turn: f64, place: Place) -> Result<Vec<Brush>> {
    let corners: Vec<Flat> = o.corners.iter().map(|c| c.map(f64::from)).collect();
    let Some(parts) = convex_parts(&corners) else {
        return place.wrong(
            "corners",
            "`corners` must go once around the shape without crossing, with sides of 1 unit or more",
        );
    };
    let middle = centre(&corners);
    parts
        .iter()
        .map(|part| {
            let part: Vec<Flat> = part
                .iter()
                .map(|c| {
                    let [x, _, z] = turned([c[0] - middle[0], 0.0, c[1] - middle[1]], turn);
                    [x + middle[0], z + middle[1]]
                })
                .collect();
            sound(upright(&part, f64::from(o.bottom), f64::from(o.top)), place)
        })
        .collect()
}

pub fn centre(corners: &[Flat]) -> Flat {
    [0, 1].map(|a| {
        let of = corners.iter().map(|c| c[a]);
        let (low, high) = of.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| {
            (l.min(v), h.max(v))
        });
        f64::midpoint(low, high)
    })
}

fn profile(from: f64, to: f64, bottom: f64, height: f64, arch: f64) -> Vec<Flat> {
    let mut ring = vec![[from, bottom], [to, bottom], [to, bottom + height - arch]];
    if arch > 0.0 {
        let (middle, half) = (f64::midpoint(from, to), (to - from) / 2.0);
        ring.extend((1..ARC).map(|i| {
            let (sin, cos) = (std::f64::consts::PI * i as f64 / ARC as f64).sin_cos();
            [middle + half * cos, bottom + height - arch + arch * sin]
        }));
    }
    ring.push([from, bottom + height - arch]);
    ring
}

fn offset(line: &[Flat], closed: bool, by: f64) -> Vec<Flat> {
    let n = line.len();
    let normal = |a: Flat, b: Flat| {
        let (x, y) = (b[0] - a[0], b[1] - a[1]);
        let long = (x * x + y * y).sqrt();
        [y / long, -x / long]
    };
    (0..n)
        .map(|i| {
            let before = (closed || i > 0).then(|| normal(line[(i + n - 1) % n], line[i]));
            let after = (closed || i + 1 < n).then(|| normal(line[i], line[(i + 1) % n]));
            let (a, b) = match (before, after) {
                (Some(a), Some(b)) => (a, b),
                (Some(a), None) | (None, Some(a)) => (a, a),
                (None, None) => return line[i],
            };
            let scale = by / (1.0 + a[0] * b[0] + a[1] * b[1]).max(0.25);
            [
                line[i][0] + (a[0] + b[0]) * scale,
                line[i][1] + (a[1] + b[1]) * scale,
            ]
        })
        .collect()
}

struct Footprint {
    corners: Vec<Flat>,
    min: Flat,
    max: Flat,
    floor: f64,
}

impl Footprint {
    fn new(room: &Room) -> Self {
        let corners: Vec<Flat> = room
            .outline
            .corners
            .iter()
            .map(|c| c.map(f64::from))
            .collect();
        let low = |a: usize| corners.iter().map(|c| c[a]).fold(f64::INFINITY, f64::min);
        let high = |a: usize| {
            corners
                .iter()
                .map(|c| c[a])
                .fold(f64::NEG_INFINITY, f64::max)
        };
        Self {
            min: [low(0), low(1)],
            max: [high(0), high(1)],
            floor: f64::from(room.outline.bottom),
            corners,
        }
    }

    fn edge(&self, axis: usize, sign: f64, from: f64, to: f64) -> Option<(f64, f64)> {
        let side = 1 - axis;
        let mut at: Vec<f64> = vec![from + 0.01, to - 0.01];
        for c in &self.corners {
            at.extend([c[side] - 0.01, c[side] + 0.01]);
        }
        let mut out = (f64::INFINITY, f64::NEG_INFINITY);
        for s in at.into_iter().filter(|s| (from..=to).contains(s)) {
            let mut most: Option<f64> = None;
            for (i, a) in self.corners.iter().enumerate() {
                let b = self.corners[(i + 1) % self.corners.len()];
                if (a[side] > s) != (b[side] > s) {
                    let part = (s - a[side]) / (b[side] - a[side]);
                    let hit = (a[axis] + (b[axis] - a[axis]) * part) * sign;
                    most = Some(most.map_or(hit, |m| m.max(hit)));
                }
            }
            let most = most?;
            out = (out.0.min(most), out.1.max(most));
        }
        let near = |v: f64| {
            let round = (v * 16.0).round() / 16.0;
            if (round - v).abs() < 0.02 { round } else { v }
        };
        Some((near(out.0) * sign, near(out.1) * sign))
    }
}

struct Way {
    axis: usize,
    sign: f64,
    side: (f64, f64),
    near: (f64, f64),
    far: (f64, f64),
    floors: (f64, f64),
}

impl Way {
    fn point(&self, side: f64, y: f64, along: f64) -> P {
        if self.axis == 0 {
            [along, y, side]
        } else {
            [side, y, along]
        }
    }

    fn tube(&self, ring: &[Flat], from: f64, to: f64, rise: f64) -> Option<Brush> {
        let ring: Vec<P> = ring.iter().map(|c| self.point(c[0], c[1], from)).collect();
        let mut way = self.point(0.0, rise, to - from);
        way[1] = rise;
        Brush::tube(&ring, way)
    }
}

fn called(plan: &Plan, place: Place, key: &str, name: &str) -> Result<usize> {
    match plan.rooms.iter().position(|r| r.name == name) {
        Some(index) => Ok(index),
        None if plan.rows.lost("rooms") => Err(Faults::default()),
        None => place.wrong(key, format!("there is no room called `{name}`")),
    }
}

pub(crate) fn window_direction(plan: &Plan, p: &Passage, place: Place) -> Option<(usize, f64)> {
    way(plan, p, place).ok().map(|w| (w.axis, w.sign))
}

fn way(plan: &Plan, p: &Passage, place: Place) -> Result<Way> {
    let a = Footprint::new(&plan.rooms[called(plan, place, "from", &p.from)?]);
    let b = Footprint::new(&plan.rooms[called(plan, place, "to", &p.to)?]);
    let width = f64::from(p.width);
    let mut outside = None;
    for axis in [0, 1] {
        let side = 1 - axis;
        let (low, high) = (a.min[side].max(b.min[side]), a.max[side].min(b.max[side]));
        if high - low < width {
            continue;
        }
        for sign in [1.0, -1.0] {
            let apart = if sign > 0.0 {
                b.min[axis] - a.max[axis]
            } else {
                a.min[axis] - b.max[axis]
            };
            let facing = if sign > 0.0 {
                b.max[axis] > a.max[axis]
            } else {
                b.min[axis] < a.min[axis]
            };
            let slanted = a.corners.len() > 4 || b.corners.len() > 4 || !boxed(&a) || !boxed(&b);
            if apart <= 0.0 && !(slanted && facing) {
                continue;
            }
            let middle = p
                .across
                .map_or_else(|| f64::midpoint(low, high).round(), f64::from);
            let strip = (middle - width / 2.0, middle + width / 2.0);
            let edges = a
                .edge(axis, sign, strip.0, strip.1)
                .zip(b.edge(axis, -sign, strip.0, strip.1));
            let Some((near, far)) = edges.filter(|_| strip.0 >= low && strip.1 <= high) else {
                outside = Some(format!(
                    "`across` {} puts the opening outside the wall the rooms share ({} to {})",
                    crate::decimal(middle),
                    crate::decimal(low),
                    crate::decimal(high)
                ));
                continue;
            };
            if (far.1 - near.1) * sign <= 0.0 {
                continue;
            }
            return Ok(Way {
                axis: axis * 2,
                sign,
                side: strip,
                near,
                far,
                floors: (a.floor, b.floor),
            });
        }
    }
    let key = if outside.is_some() { "across" } else { "to" };
    place.wrong(key, outside.unwrap_or_else(|| format!(
        "rooms `{}` and `{}` need a wall between them along x or z and must face each other over at least {} units; `tunnels` go any other way",
        p.from, p.to, crate::decimal(p.width)
    )))
}

fn boxed(f: &Footprint) -> bool {
    f.corners
        .iter()
        .all(|c| (0..2).all(|a| c[a] == f.min[a] || c[a] == f.max[a]))
}

struct Made {
    way: Way,
    bottom: f64,
}

fn passage(plan: &Plan, p: &Passage, place: Place, out: &mut Shape) -> Result<Made> {
    let way = way(plan, p, place)?;
    let (height, arch, step) = (f64::from(p.height), f64::from(p.arch), f64::from(p.step));
    let bottom = if p.window {
        way.floors.0.max(way.floors.1) + f64::from(p.sill)
    } else {
        way.floors.0
    };
    let rise = if p.window {
        0.0
    } else {
        way.floors.1 - way.floors.0
    };
    if p.panel.is_some() && rise != 0.0 {
        return place.wrong("to", "a door needs the same floor height on both sides; join rooms at different heights with a corridor");
    }
    let long = (way.far.1 - way.near.1).abs();
    let steps = if p.slope {
        1
    } else {
        ((rise.abs() / step).ceil() as usize).max(1)
    };
    let tread = (way.far.1 - way.near.1) / steps as f64;
    if p.slope && rise.abs() > long * 1.2 {
        return place.wrong("slope", format!(
            "climbing {} units over {} is too steep to walk; leave at least {} units between the rooms",
            crate::decimal(rise.abs()), crate::decimal(long),
            (rise.abs() / 1.2).ceil()
        ));
    }
    if !p.slope && rise != 0.0 && tread.abs() < step * 0.75 {
        return place.wrong(
            "step",
            format!(
                "climbing {} units over {} is too steep; leave at least {} units between the rooms",
                crate::decimal(rise.abs()),
                crate::decimal(long),
                (steps as f64 * step * 0.75).ceil()
            ),
        );
    }
    let (from, to) = way.side;
    let mut parts = Vec::new();
    for i in 0..steps {
        let mut floor = way.floors.0 + rise * i as f64 / steps as f64;
        if !p.slope {
            floor += rise.min(0.0) / steps as f64;
        }
        if p.window {
            floor = bottom;
        }
        let tall = if rise != 0.0 && !p.slope {
            height + step
        } else {
            height
        };
        let ends = [
            way.near.1 + tread * i as f64,
            way.near.1 + tread * (i + 1) as f64,
        ];
        let ring = profile(from, to, floor, tall, arch);
        let slope = if p.slope { rise } else { 0.0 };
        parts.push(sound(way.tube(&ring, ends[0], ends[1], slope), place)?);
        for (inner, outer, last, up) in [
            (way.near.0, way.near.1, i == 0, 0.0),
            (way.far.0, way.far.1, i + 1 == steps, slope),
        ] {
            if last && (inner - outer).abs() > TOUCH {
                let ring = profile(from, to, floor + up, tall, arch);
                parts.push(sound(way.tube(&ring, inner, outer, 0.0), place)?);
            }
        }
    }
    out.airs.push(Air {
        place,
        parts,
        skins: p.skins.clone(),
        base: way.floors.0,
        sky: None,
        long: false,
        coats: Coats::default(),
    });
    if let Some(frame) = &p.frame {
        let (extra, each) = if rise != 0.0 && !p.slope {
            (step, rise / steps as f64)
        } else {
            (0.0, 0.0)
        };
        for (edge, floor, sign, tall) in [
            (way.near, bottom, -way.sign, height + extra + each.min(0.0)),
            (
                way.far,
                bottom + rise,
                way.sign,
                height + extra - each.max(0.0),
            ),
        ] {
            let ring = profile(from, to, floor, tall, arch);
            surround(&way, frame, &ring, edge, sign, p, out, place)?;
        }
    }
    Ok(Made { way, bottom })
}

#[allow(clippy::too_many_arguments)]
fn surround(
    way: &Way,
    frame: &Frame,
    ring: &[Flat],
    edge: (f64, f64),
    sign: f64,
    p: &Passage,
    out: &mut Shape,
    place: Place,
) -> Result<()> {
    if (edge.0 - edge.1).abs() > TOUCH {
        return place.wrong(
            "frame",
            "a `frame` needs a wall that is square to the opening on both sides",
        );
    }
    let mut line = ring[1..].to_vec();
    line.push(ring[0]);
    let rim = offset(&line, p.window, f64::from(frame.width));
    let depth = f64::from(frame.depth) * sign;
    let count = if p.window { line.len() } else { line.len() - 1 };
    let mut parts = Vec::new();
    for i in 0..count {
        let next = (i + 1) % line.len();
        let quad = [line[i], rim[i], rim[next], line[next]];
        parts.push(sound(way.tube(&quad, edge.1, edge.1 + depth, 0.0), place)?);
    }
    let skins = if frame.skin.is_empty() {
        p.skins.clone()
    } else {
        Skins::all(&frame.skin)
    };
    out.masses.push(Mass {
        coats: Coats::default(),
        place,
        texture: standing(&parts),
        parts,
        skins,
        spec: "none",
    });
    Ok(())
}

fn foot(base: f64) -> Texture {
    Texture {
        base,
        ..Texture::default()
    }
}

fn standing(parts: &[Brush]) -> Texture {
    foot(limits(parts).0[1])
}

fn worn(
    faces: &Faces,
    place: Place,
    faults: &mut Faults,
    pieces: impl FnOnce() -> Vec<Piece>,
) -> Vec<Piece> {
    if place.part.is_some() {
        if !faces.is_empty() {
            let what = "a mover has one `texture` for all of it; `faces` goes with things that stand still";
            faults.keep::<()>(place.wrong("faces", what));
        }
        return Vec::new();
    }
    let pieces = pieces();
    if let Err(what) = side::check(faces, &pieces) {
        faults.keep::<()>(place.wrong("faces", what));
    }
    pieces
}

pub fn limits(parts: &[Brush]) -> (P, P) {
    parts.iter().fold(
        ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
        |(min, max), b| {
            (
                [0, 1, 2].map(|a| min[a].min(b.min[a])),
                [0, 1, 2].map(|a| max[a].max(b.max[a])),
            )
        },
    )
}

fn leaves(made: &Made, p: &Passage, panel: &Panel, place: Place) -> Result<Vec<Body>> {
    let kind = panel.kind.as_str();
    let swings = SWINGING.contains(&kind);
    if !swings && kind != FIELD && !SLIDING.contains(&kind) {
        return place.wrong(
            "kind",
            format!(
                "`kind` must be one of {}, {}, {FIELD}",
                SLIDING.join(", "),
                SWINGING.join(", ")
            ),
        );
    }
    if kind == "destpathvator_trig" && panel.tag == 0 {
        return place.wrong(
            "tag",
            "a `destpathvator_trig` door opens when something sends its tag, so it needs a `tag`",
        );
    }
    let way = &made.way;
    let thick = if kind == FIELD {
        1.0
    } else {
        f64::from(panel.thickness)
    };
    let depth = (way.far.1 - way.near.1).abs();
    if depth < thick {
        return place.wrong(
            "thickness",
            format!(
                "the wall is {} units thick and the door {}",
                crate::decimal(depth),
                crate::decimal(thick)
            ),
        );
    }
    let thick = thick.min((depth - 2.0 * SUNK).max(depth / 2.0));
    let middle = f64::midpoint(way.near.1, way.far.1);
    let (from, to) = way.side;
    let (height, arch) = (f64::from(p.height), f64::from(p.arch));
    let double = panel.leaves == 2;
    if double && panel.opens != Opens::Side && !swings {
        return place.wrong(
            "leaves",
            "two `leaves` go with `opens` side or a door that swings",
        );
    }
    let halves = if double {
        let half = f64::midpoint(from, to);
        vec![(from, half, false), (half, to, true)]
    } else {
        vec![(from, to, panel.right)]
    };
    let mut out = Vec::new();
    for (low, high, right) in halves {
        let mut ring = profile(from, to, made.bottom, height, arch);
        if double {
            let cut = if right { low } else { high };
            ring = halved(&ring, cut, right);
        }
        let near = middle - way.sign * thick / 2.0;
        let part = sound(way.tube(&ring, near, near + way.sign * thick, 0.0), place)?;
        let (min, max) = (part.min, part.max);
        let mut home = times(plus(min, max), 0.5);
        let mut turn = 0.0;
        let mut path = Vec::new();
        if swings {
            let hinge = if right { high } else { low };
            home = way.point(hinge, home[1], middle);
            let quarter = if way.axis == 0 { -90.0 } else { 0.0 };
            turn = quarter + if right { 180.0 } else { 0.0 };
        } else if kind != FIELD {
            let mut by = [0.0; 3];
            let across = 2 - way.axis;
            match panel.opens {
                Opens::Up => by[1] = height - LIP,
                Opens::Down => by[1] = LIP - height,
                Opens::Side => {
                    by[across] = (high - low - LIP) * if double && !right { -1.0 } else { 1.0 };
                }
            }
            let twice = if kind == "destpathvator_trig" {
                1.0
            } else {
                2.0
            };
            path.push(Stop {
                by: by.map(|v| v as f32),
                turn: [0.0; 3],
                seconds: panel.seconds * twice,
                wait: 0.0,
            });
        }
        let mut row = BTreeMap::from([("type".to_owned(), panel.kind.clone())]);
        if kind != FIELD {
            row.insert("extra".to_owned(), "_blockview".to_owned());
        }
        if kind != FIELD && panel.light < 1.0 {
            row.insert("extra".to_owned(), "_blockview_vertlight".to_owned());
            for key in ["rc", "gc", "bc"] {
                row.insert(key.to_owned(), format!("{:.3}", panel.light / OWN_LIGHT));
            }
        }
        if panel.tag != 0 {
            row.insert("tag".to_owned(), panel.tag.to_string());
        }
        if p.sends != 0 && out.is_empty() {
            row.insert("dtag".to_owned(), p.sends.to_string());
        }
        row.extend(panel.set.clone());
        out.push(Body {
            place,
            name: String::new(),
            pieces: vec![place],
            parts: vec![part],
            home,
            turn,
            axis: UP,
            skin: panel.skin.clone(),
            fit: kind != FIELD,
            path,
            row,
            label: String::new(),
            link: String::new(),
        });
    }
    Ok(out)
}

fn halved(ring: &[Flat], cut: f64, right: bool) -> Vec<Flat> {
    let sign = if right { 1.0 } else { -1.0 };
    let mut out = Vec::new();
    for (i, a) in ring.iter().enumerate() {
        let b = ring[(i + 1) % ring.len()];
        let (da, db) = ((a[0] - cut) * sign, (b[0] - cut) * sign);
        if da >= 0.0 {
            out.push(*a);
        }
        if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
            out.push([cut, a[1] + (b[1] - a[1]) * da / (da - db)]);
        }
    }
    out
}

pub fn heading(from: P, to: P) -> Option<(P, P, f64)> {
    let flat = [to[0] - from[0], 0.0, to[2] - from[2]];
    let run = long(flat);
    (run > 1.0).then(|| {
        let ahead = unit(flat);
        (ahead, [-ahead[2], 0.0, ahead[0]], run)
    })
}

fn stair(s: &Stair, place: Place) -> Result<Mass> {
    let (from, to) = (wide(s.from), wide(s.to));
    let rise = to[1] - from[1];
    let Some((ahead, right, run)) = heading(from, to).filter(|_| rise > 0.0) else {
        return place.wrong(
            "to",
            "`from` is the foot and `to` the top edge, further on and higher up",
        );
    };
    let step = f64::from(s.step);
    let steps = (rise / step).ceil() as usize;
    let tread = run / steps as f64;
    if tread < step * 0.75 {
        return place.wrong(
            "to",
            format!(
                "too steep; it needs a length of at least {}",
                (steps as f64 * step * 0.75).ceil()
            ),
        );
    }
    let half = times(right, f64::from(s.width) / 2.0);
    let parts = (0..steps)
        .map(|n| {
            let near = plus(from, times(ahead, tread * n as f64));
            let far = [to[0], from[1], to[2]];
            let ring = [
                less(near, half),
                plus(near, half),
                plus(far, half),
                less(far, half),
            ];
            let up = rise * (n + 1) as f64 / steps as f64;
            sound(Brush::tube(&ring, [0.0, up, 0.0]), place)
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Mass {
        coats: Coats::default(),
        place,
        parts,
        skins: s.skins.clone(),
        spec: "none",
        texture: Texture {
            base: from[1],
            turn: square(ahead),
            about: from,
            ..Texture::default()
        },
    })
}

fn square(ahead: P) -> f64 {
    let turn = (-ahead[0]).atan2(-ahead[2]).to_degrees();
    let rest = turn.rem_euclid(90.0);
    if rest.min(90.0 - rest) < 0.01 {
        0.0
    } else {
        turn
    }
}

fn ramp(r: &Ramp, place: Place) -> Result<Mass> {
    let (mut from, mut to) = (wide(r.from), wide(r.to));
    if from[1] > to[1] {
        std::mem::swap(&mut from, &mut to);
    }
    let thick = f64::from(r.thickness);
    let Some((ahead, right, _)) = heading(from, to) else {
        return place.wrong(
            "to",
            "`from` and `to` are the middle of the lower and the upper edge, apart along the floor",
        );
    };
    if thick == 0.0 && to[1] - from[1] < 1.0 {
        return place.wrong(
            "thickness",
            "a level one needs a `thickness`; a ramp without one stands on the height of its foot",
        );
    }
    let half = times(right, f64::from(r.width) / 2.0);
    let ring = if thick == 0.0 {
        vec![from, to, [to[0], from[1], to[2]]]
    } else {
        let down = [0.0, -thick, 0.0];
        vec![from, to, plus(to, down), plus(from, down)]
    };
    let ring: Vec<P> = ring.into_iter().map(|p| less(p, half)).collect();
    let part = sound(Brush::tube(&ring, times(half, 2.0)), place)?;
    Ok(Mass {
        coats: Coats::default(),
        place,
        texture: Texture {
            base: part.min[1],
            turn: square(ahead),
            about: from,
            ..Texture::default()
        },
        parts: vec![part],
        skins: r.skins.clone(),
        spec: "none",
    })
}

fn around(at: P, y: f64, radius: f64, sides: usize, turn: f64) -> Vec<P> {
    let part = std::f64::consts::TAU / sides as f64;
    let radius = radius / (part / 2.0).cos();
    (0..sides)
        .map(|i| {
            let (sin, cos) = ((i as f64 + 0.5) * part + turn.to_radians()).sin_cos();
            [at[0] + radius * sin, y, at[2] + radius * cos]
        })
        .collect()
}

fn pillar(p: &Pillar, place: Place) -> Result<Mass> {
    let at = wide(p.at);
    let (radius, top, height) = (f64::from(p.radius), f64::from(p.top), f64::from(p.height));
    let foot = around(at, at[1], radius, p.sides, f64::from(p.turn));
    let part = if radius == top {
        Brush::tube(&foot, [0.0, height, 0.0])
    } else {
        let mut points = foot;
        if top < 1.0 {
            points.push([at[0], at[1] + height, at[2]]);
        } else {
            points.extend(around(at, at[1] + height, top, p.sides, f64::from(p.turn)));
        }
        Brush::hull(&points)
    };
    Ok(Mass {
        coats: Coats::default(),
        place,
        parts: vec![sound(part, place)?],
        skins: p.skins.clone(),
        spec: "none",
        texture: Texture {
            base: at[1],
            turn: f64::from(p.turn),
            about: at,
            ..Texture::default()
        },
    })
}

fn wall(w: &Wall, place: Place) -> Result<Mass> {
    let (from, to) = (wide(w.from), wide(w.to));
    if from[1] != to[1] {
        return place.wrong(
            "to",
            "a wall stands on one height; use a narrow ramp for a sloping one",
        );
    }
    let Some((ahead, right, run)) = heading(from, to) else {
        return place.wrong("to", "`from` and `to` are the two ends of the wall");
    };
    let thick = times(right, f64::from(w.thickness));
    let corner = less(from, times(thick, 0.5));
    let height = f64::from(w.height);
    let mut holes: Vec<(usize, &Opening)> = w.openings.iter().enumerate().collect();
    holes.sort_by(|a, b| a.1.at.total_cmp(&b.1.at));
    let mut parts = Vec::new();
    let mut slab = |ring: &[Flat]| -> Result<()> {
        let ring: Vec<P> = ring
            .iter()
            .map(|c| plus(plus(corner, times(ahead, c[0])), [0.0, c[1], 0.0]))
            .collect();
        parts.push(sound(Brush::tube(&ring, thick), place)?);
        Ok(())
    };
    let plain = |a: f64, b: f64, low: f64, high: f64| [[a, low], [b, low], [b, high], [a, high]];
    let mut done = 0.0;
    for (i, hole) in holes {
        let half = f64::from(hole.width) / 2.0;
        let (a, b) = (f64::from(hole.at) - half, f64::from(hole.at) + half);
        if a < done || b > run {
            return place.wrong(&format!("openings[{i}].at"), format!(
                "the opening at {} does not fit; `at` is the distance from `from` to its middle, and openings must not overlap",
                crate::decimal(hole.at)
            ));
        }
        if a - done > TOUCH {
            slab(&plain(done, a, 0.0, height))?;
        }
        let sill = f64::from(hole.sill);
        let top = sill + f64::from(hole.height);
        if sill > 0.0 {
            slab(&plain(a, b, 0.0, sill))?;
        }
        if height - top > TOUCH {
            slab(&plain(a, b, top, height))?;
        }
        if hole.arch > 0.0 {
            let ring = profile(a, b, sill, f64::from(hole.height), f64::from(hole.arch));
            for pair in ring[2..].windows(2) {
                slab(&[pair[0], pair[1], [pair[1][0], top], [pair[0][0], top]])?;
            }
        }
        done = b;
    }
    if run - done > TOUCH {
        slab(&plain(done, run, 0.0, height))?;
    }
    Ok(Mass {
        coats: Coats::default(),
        place,
        parts,
        skins: w.skins.clone(),
        spec: "none",
        texture: Texture {
            base: from[1],
            turn: square(right),
            about: from,
            ..Texture::default()
        },
    })
}

fn block(b: &Block, place: Place) -> Result<Mass> {
    let parts = outline(&b.outline, f64::from(b.turn), place)?;
    let corners: Vec<Flat> = b.outline.corners.iter().map(|c| c.map(f64::from)).collect();
    let [x, z] = centre(&corners);
    Ok(Mass {
        coats: Coats::default(),
        place,
        parts,
        skins: b.skins.clone(),
        spec: "none",
        texture: Texture {
            base: f64::from(b.outline.bottom),
            turn: f64::from(b.turn),
            about: [x, 0.0, z],
            ..Texture::default()
        },
    })
}

struct Kit {
    size: P,
    main: Vec<Brush>,
    edge: Vec<Brush>,
    glow: Vec<Brush>,
}

impl Kit {
    fn cuboid(&self, min: P, max: P) -> Option<Brush> {
        let place = |p: P| [p[0] - self.size[0] / 2.0, p[1], p[2] - self.size[2] / 2.0];
        Brush::cuboid(place(min), place(max))
    }

    fn main(&mut self, min: P, max: P) {
        self.main.extend(self.cuboid(min, max));
    }

    fn edge(&mut self, min: P, max: P) {
        self.edge.extend(self.cuboid(min, max));
    }
}

const SUNK: f64 = 2.0;
const PROPS: [(&str, P, &str, &str); 11] = [
    ("crate", [96.0, 96.0, 96.0], "tile305", ""),
    ("barrel", [64.0, 96.0, 64.0], "tile320", "tile332"),
    ("table", [160.0, 80.0, 80.0], "tile218", "tile124"),
    ("bench", [160.0, 48.0, 48.0], "tile104", "tile124"),
    ("shelf", [160.0, 208.0, 48.0], "tile104", "tile124"),
    ("couch", [208.0, 96.0, 88.0], "tile125", "tile94"),
    ("console", [128.0, 112.0, 56.0], "targcomp", ""),
    ("rail", [256.0, 96.0, 12.0], "tile218", "tile124"),
    ("pipe", [256.0, 40.0, 40.0], "tile325", "tile94"),
    ("beam", [512.0, 48.0, 48.0], "tile315", ""),
    ("lamp", [48.0, 208.0, 48.0], "lightsquare", "tile124"),
];

pub fn prop_size(kind: &str) -> Option<[f64; 3]> {
    PROPS.iter().find(|k| k.0 == kind).map(|k| k.1)
}

pub fn size(p: &Prop) -> P {
    p.size.map_or(prop_size(&p.kind).unwrap_or_default(), wide)
}

fn prop(p: &Prop, place: Place) -> Result<Vec<Mass>> {
    let Some((kind, _, skin, edge)) = PROPS.iter().find(|k| k.0 == p.kind) else {
        return place.wrong(
            "kind",
            format!("`kind` must be one of {}", PROPS.map(|k| k.0).join(", ")),
        );
    };
    let size = size(p);
    let [w, h, d] = size;
    let mut kit = Kit {
        size,
        main: Vec::new(),
        edge: Vec::new(),
        glow: Vec::new(),
    };
    match *kind {
        "crate" | "beam" => kit.main([0.0; 3], size),
        "barrel" => {
            let radius = w.min(d) / 2.0;
            let rim = (h / 16.0).max(2.0);
            let ring = |y: f64, r: f64, tall: f64| {
                Brush::tube(&around([0.0; 3], y, r, 10, 0.0), [0.0, tall, 0.0])
            };
            kit.main.extend(ring(0.0, radius * 0.94, h - rim / 2.0));
            for y in [0.0, h / 3.0, h * 2.0 / 3.0, h - rim] {
                kit.edge.extend(ring(y, radius, rim));
            }
        }
        "table" | "bench" => {
            let (top, leg) = ((h / 10.0).max(4.0), (d / 8.0).max(4.0));
            kit.main([0.0, h - top, 0.0], size);
            for x in [leg, w - leg * 2.0] {
                if *kind == "bench" {
                    kit.edge([x, 0.0, leg], [x + leg, h - top, d - leg]);
                } else {
                    for z in [leg, d - leg * 2.0] {
                        kit.edge([x, 0.0, z], [x + leg, h - top, z + leg]);
                    }
                }
            }
        }
        "shelf" => {
            let board = 6.0;
            kit.edge([0.0; 3], [board, h, d]);
            kit.edge([w - board, 0.0, 0.0], size);
            kit.edge([board, 0.0, 0.0], [w - board, h, board]);
            let count = (h / 56.0).round().max(1.0);
            for i in 0..=count as usize {
                let y = (h - board) * i as f64 / count;
                kit.main([board, y, board], [w - board, y + board, d]);
            }
        }
        "couch" => {
            let (arm, seat) = ((w / 9.0).max(8.0), h * 0.45);
            kit.main([arm, 0.0, d * 0.3], [w - arm, seat, d]);
            kit.main([arm, 0.0, 0.0], [w - arm, h, d * 0.3]);
            kit.edge([0.0; 3], [arm, h * 0.7, d]);
            kit.edge([w - arm, 0.0, 0.0], [w, h * 0.7, d]);
        }
        "console" => {
            let ring = [
                [-w / 2.0, 0.0, -d / 2.0],
                [-w / 2.0, 0.0, d * 0.35],
                [-w / 2.0, h * 0.6, d / 2.0],
                [-w / 2.0, h, -d * 0.1],
                [-w / 2.0, h, -d / 2.0],
            ];
            kit.main.extend(Brush::tube(&ring, [w, 0.0, 0.0]));
        }
        "rail" => {
            let gaps = (w / 128.0).ceil();
            let post = d.min(w / 4.0);
            for i in 0..=gaps as usize {
                let x = (w - post) * i as f64 / gaps;
                kit.edge([x, 0.0, 0.0], [x + post, h, d]);
            }
            for y in [h * 0.45, h - post] {
                kit.main([post, y, d * 0.2], [w - post, y + post * 0.8, d * 0.8]);
            }
        }
        "pipe" => {
            let tube = |radius: f64, from: f64, to: f64| {
                let ring: Vec<P> = around([0.0; 3], 0.0, radius, 8, 0.0)
                    .iter()
                    .map(|p| [from, p[0] + h / 2.0, p[2]])
                    .collect();
                Brush::tube(&ring, [to - from, 0.0, 0.0])
            };
            let (radius, collar) = (h.min(d) / 2.0, h.min(w) / 4.0);
            kit.main.extend(tube(radius * 0.86, -w / 2.0, w / 2.0));
            for x in [-w / 2.0, w / 2.0 - collar] {
                kit.edge.extend(tube(radius, x, x + collar));
            }
        }
        _ => {
            let (base, head) = (h / 24.0, h / 6.0);
            let (x, z) = (w * 0.42, d * 0.42);
            kit.edge([w * 0.1, 0.0, d * 0.1], [w * 0.9, base, d * 0.9]);
            kit.edge([x, base, z], [w - x, h - head, d - z]);
            kit.glow.extend(kit.cuboid([0.0, h - head, 0.0], size));
        }
    }
    let at = wide(p.at);
    let turn = f64::from(p.angle) + 180.0;
    let mut out = Vec::new();
    let pick = |own: &str, usual: &str| Skins::all(if own.is_empty() { usual } else { own });
    let edge_skin = if p.edge.is_empty() && !p.skin.is_empty() {
        &p.skin
    } else {
        &p.edge
    };
    for (list, skins, spec) in [
        (&kit.main, pick(&p.skin, skin), "none"),
        (&kit.edge, pick(edge_skin, edge), "none"),
        (&kit.glow, pick(&p.skin, skin), "unlit"),
    ] {
        if list.is_empty() {
            continue;
        }
        let (min, max) = limits(list);
        let parts = list
            .iter()
            .map(|b| sound(b.moved(|q| plus(turned(q, turn), at)), place))
            .collect::<Result<Vec<_>>>()?;
        let fits = matches!(*kind, "crate" | "console" | "lamp") || spec == "unlit";
        out.push(Mass {
            coats: Coats::default(),
            place,
            parts,
            skins,
            spec,
            texture: Texture {
                base: at[1],
                turn,
                about: at,
                fit: fits.then(|| (plus(min, at), plus(max, at))),
                stack: *kind == "crate",
                small: true,
            },
        });
    }
    Ok(out)
}

fn hull(h: &Hulk, place: Place) -> Result<Mass> {
    let points: Vec<P> = h.points.iter().map(|&p| wide(p)).collect();
    let part = if h.flat {
        Brush::even(&points)
    } else {
        Brush::hull(&points)
    };
    let parts = vec![sound(part, place)?];
    Ok(Mass {
        coats: Coats::default(),
        place,
        texture: standing(&parts),
        parts,
        skins: h.skins.clone(),
        spec: "none",
    })
}

fn masses(
    parts: &Parts,
    named: impl Fn(&'static str, usize) -> Place,
    faults: &mut Faults,
) -> Vec<Mass> {
    let named = |list, i| named(list, parts.rows.of(list, i));
    let mut out = Vec::new();
    let mut keep = |made: Result<Mass>,
                    faces: &Faces,
                    faults: &mut Faults,
                    pieces: &dyn Fn(&[Brush]) -> Vec<Piece>| {
        let Some(mut mass) = faults.keep(made) else {
            return;
        };
        let pieces = worn(faces, mass.place, faults, || pieces(&mass.parts));
        mass.coats = Coats::new(faces, &mass.texture, &pieces);
        out.push(mass);
    };
    for (i, s) in parts.stairs.iter().enumerate() {
        let made = stair(s, named("stairs", i));
        keep(made, &s.faces, faults, &|parts| side::stair(s, parts));
    }
    for (i, r) in parts.ramps.iter().enumerate() {
        let made = ramp(r, named("ramps", i));
        keep(made, &r.faces, faults, &|parts| side::ramp(r, parts));
    }
    for (i, w) in parts.walls.iter().enumerate() {
        let made = wall(w, named("walls", i));
        keep(made, &w.faces, faults, &|parts| side::wall(w, parts));
    }
    for (i, b) in parts.blocks.iter().enumerate() {
        let made = block(b, named("blocks", i));
        keep(made, &b.faces, faults, &|_| {
            side::around(&b.outline, f64::from(b.turn), true)
        });
    }
    for (i, p) in parts.pillars.iter().enumerate() {
        let made = pillar(p, named("pillars", i));
        keep(made, &p.faces, faults, &|parts| side::pillar(p, parts));
    }
    for (i, h) in parts.hulls.iter().enumerate() {
        let made = hull(h, named("hulls", i));
        keep(made, &h.faces, faults, &|parts| side::hull(h, parts));
    }
    for (i, p) in parts.props.iter().enumerate() {
        let place = named("props", i);
        let mut made = faults.keep(prop(p, place)).unwrap_or_default();
        worn(&p.faces, place, faults, || {
            made.iter().flat_map(|m| side::prop(p, &m.parts)).collect()
        });
        for mass in made.iter_mut().filter(|_| place.part.is_none()) {
            mass.coats = Coats::new(&p.faces, &mass.texture, &side::prop(p, &mass.parts));
        }
        out.extend(made);
    }
    out
}

fn moving(m: &Moving, place: Place, faults: &mut Faults) -> Result<Body> {
    if m.path.is_empty() == PATH_KINDS.contains(&m.kind.as_str()) {
        return place.wrong(
            "path",
            format!(
                "`path` goes with the kinds {} and no others",
                PATH_KINDS.join(", ")
            ),
        );
    }
    let axis = unit(wide(m.axis));
    if axis != UP && !m.path.is_empty() {
        return place.wrong(
            "axis",
            "`axis` goes with the kinds that turn by themselves; a `path` turns with `turn`",
        );
    }
    let before = faults.0.len();
    let named = |list, i| Place {
        part: (!m.boxed).then_some((list, i)),
        ..place
    };
    let (pieces, parts): (Vec<Place>, Vec<Brush>) = masses(&m.parts, named, faults)
        .into_iter()
        .flat_map(|m| m.parts.into_iter().map(move |brush| (m.place, brush)))
        .unzip();
    if parts.is_empty() {
        if faults.0.len() > before || m.parts.rows.any() {
            return Err(Faults::default());
        }
        return place.wrong("parts", "`parts` has no shape in it");
    }
    let (min, max) = limits(&parts);
    let mut row = BTreeMap::from([("type".to_owned(), m.kind.clone())]);
    for (key, value) in [("tag", m.tag), ("dtag", m.sends)] {
        if value != 0 {
            row.insert(key.to_owned(), value.to_string());
        }
    }
    row.extend(m.set.clone());
    Ok(Body {
        place,
        name: String::new(),
        home: m.pivot.map_or_else(|| times(plus(min, max), 0.5), wide),
        pieces,
        parts,
        turn: f64::from(m.angle),
        axis,
        skin: m.skin.clone(),
        fit: false,
        path: m.path.clone(),
        row,
        label: m.name.clone(),
        link: m.link.clone(),
    })
}

fn tunnel(t: &crate::plan::Tunnel, place: Place) -> Result<Vec<Brush>> {
    let points: Vec<P> = t.points.iter().map(|&p| wide(p)).collect();
    let mut ways = Vec::new();
    for pair in points.windows(2) {
        let Some((ahead, _, run)) = heading(pair[0], pair[1]) else {
            return place.wrong("points", "two `points` lie on top of each other");
        };
        if (pair[1][1] - pair[0][1]).abs() > run * 1.2 {
            return place.wrong(
                "points",
                format!(
                    "the piece from [{}] to [{}] is too steep to walk",
                    pair[0].map(crate::decimal).join(", "),
                    pair[1].map(crate::decimal).join(", ")
                ),
            );
        }
        ways.push(ahead);
    }
    let half = f64::from(t.width) / 2.0;
    let mut cuts = Vec::new();
    for (i, &p) in points.iter().enumerate() {
        let before = ways[i.saturating_sub(1)];
        let after = ways[i.min(ways.len() - 1)];
        let bend = dot(before, after);
        if bend < -0.2 {
            return place.wrong(
                "points",
                format!(
                    "the bend at [{}] is too sharp",
                    p.map(crate::decimal).join(", ")
                ),
            );
        }
        let both = unit(plus(before, after));
        let aside = [-both[2], 0.0, both[0]];
        let reach = half / dot(both, before).max(0.5);
        cuts.push([less(p, times(aside, reach)), plus(p, times(aside, reach))]);
    }
    let up = [0.0, f64::from(t.height), 0.0];
    cuts.windows(2)
        .map(|pair| {
            let low = [pair[0][0], pair[0][1], pair[1][0], pair[1][1]];
            let mut all = low.to_vec();
            all.extend(low.map(|p| plus(p, up)));
            sound(Brush::hull(&all), place)
        })
        .collect()
}

impl Shape {
    pub fn new(plan: &Plan) -> Result<Self> {
        let (shape, faults) = Self::draft(plan);
        faults.told()?;
        Ok(shape)
    }

    pub fn draft(plan: &Plan) -> (Self, Faults) {
        let mut out = Self {
            airs: Vec::new(),
            masses: Vec::new(),
            bodies: Vec::new(),
            doors: 0,
            torn: false,
            gaps: false,
        };
        let mut faults = Faults::default();
        let mut rooms = Vec::new();
        for (i, room) in plan.rooms.iter().enumerate() {
            let place = plan.place("rooms", i);
            if plan.rooms[..i].iter().any(|r| r.name == room.name) {
                let what = format!("`{}` is used twice", room.name);
                faults.keep::<()>(place.wrong("name", what));
            }
            let Some(parts) = faults.keep(outline(&room.outline, 0.0, place)) else {
                continue;
            };
            let pieces = worn(&room.faces, place, &mut faults, || {
                side::around(&room.outline, 0.0, false)
            });
            let base = f64::from(room.outline.bottom);
            rooms.push(room.name.as_str());
            out.airs.push(Air {
                place,
                parts,
                skins: room.skins.clone(),
                base,
                sky: room.sky.map(|h| base + f64::from(h)),
                long: false,
                coats: Coats::new(&room.faces, &foot(base), &pieces),
            });
        }
        let mut reach = Vec::new();
        for (list, key) in [
            (&plan.corridors, "corridors"),
            (&plan.doors, "doors"),
            (&plan.windows, "windows"),
        ] {
            for (i, p) in list.iter().enumerate() {
                let place = plan.place(key, i);
                let Some(made) = faults.keep(passage(plan, p, place, &mut out)) else {
                    continue;
                };
                if let Some(panel) = &p.panel {
                    let hung = faults.keep(leaves(&made, p, panel, place));
                    for body in hung.into_iter().flatten() {
                        let (mut min, mut max) = limits(&body.parts);
                        for stop in &body.path {
                            for axis in 0..3 {
                                min[axis] += f64::from(stop.by[axis]).min(0.0);
                                max[axis] += f64::from(stop.by[axis]).max(0.0);
                            }
                        }
                        reach.push((place, min, max));
                        out.bodies.push(body);
                    }
                } else if p.window && !p.glass.is_empty() {
                    out.bodies.extend(faults.keep(pane(&made, p, place)));
                }
            }
        }
        for (place, min, max) in reach {
            let inner = [0, 1, 2].map(|a| (min[a] + 1.0, max[a] - 1.0));
            let Some(swept) =
                Brush::cuboid(inner.map(|r| r.0.min(r.1)), inner.map(|r| r.1.max(r.0)))
            else {
                continue;
            };
            for (air, room) in out.airs.iter().zip(&rooms) {
                let stuck = air.parts.iter().any(|b| overlap(b, &swept));
                if stuck {
                    let what = format!(
                        "the open door would stick into room `{room}`; choose another `opens`"
                    );
                    faults.keep::<()>(place.wrong("opens", what));
                }
            }
        }
        for (i, pit) in plan.pits.iter().enumerate() {
            let place = plan.place("pits", i);
            let made = faults.keep(outline(&pit.outline, 0.0, place));
            let pieces = worn(&pit.faces, place, &mut faults, || {
                side::around(&pit.outline, 0.0, false)
            });
            let base = f64::from(pit.outline.bottom);
            out.airs.extend(made.map(|parts| Air {
                place,
                parts,
                skins: pit.skins.clone(),
                base,
                sky: None,
                long: false,
                coats: Coats::new(&pit.faces, &foot(base), &pieces),
            }));
        }
        for (i, t) in plan.tunnels.iter().enumerate() {
            let place = plan.place("tunnels", i);
            let made = faults.keep(tunnel(t, place));
            out.airs.extend(made.map(|parts| Air {
                place,
                parts,
                skins: t.skins.clone(),
                base: f64::from(t.points[0][1]),
                sky: None,
                long: true,
                coats: Coats::default(),
            }));
        }
        let lists = [
            (plan.rooms.len(), "rooms"),
            (plan.corridors.len(), "corridors"),
            (plan.doors.len(), "doors"),
            (plan.windows.len(), "windows"),
            (plan.pits.len(), "pits"),
            (plan.tunnels.len(), "tunnels"),
        ];
        out.torn = lists.iter().any(|(_, list)| plan.rows.lost(list))
            || lists.iter().map(|(count, _)| count).sum::<usize>() > out.airs.len();
        let made: BTreeSet<Place> = out.airs.iter().map(|a| a.place).collect();
        out.gaps = lists
            .iter()
            .filter(|(_, list)| !matches!(*list, "doors" | "windows"))
            .any(|&(count, list)| {
                let gone = |i| !made.contains(&plan.place(list, i));
                plan.rows.lost(list) || (0..count).any(gone)
            });
        out.doors = out.bodies.len();
        for (i, trim) in plan.trims.iter().enumerate() {
            let made = out.trim(plan, trim, plan.place("trims", i));
            out.masses.extend(faults.keep(made).flatten());
        }
        out.masses
            .extend(masses(&plan.parts, Place::row, &mut faults));
        for (i, m) in plan.movers.iter().enumerate() {
            let made = moving(m, plan.place("movers", i), &mut faults);
            out.bodies.extend(faults.keep(made));
        }
        for (i, light) in plan.lights.iter().enumerate() {
            if !light.lamp.is_empty() {
                let made = out.lamp(light, plan.place("lights", i));
                out.masses.extend(faults.keep(made));
            }
        }
        crate::shaft::add(&mut out, plan);
        out.chain(plan, &mut faults);
        (out, faults)
    }

    fn chain(&mut self, plan: &Plan, faults: &mut Faults) {
        for i in 0..self.bodies.len() {
            self.bodies[i].name = format!("mover_{}", i + 1);
        }
        let few = self.few_movers(plan);
        for i in 0..self.bodies.len() {
            let wanted = self.bodies[i].link.clone();
            if wanted.is_empty() {
                continue;
            }
            let found = self.bodies[..i].iter().find(|b| b.label == wanted);
            if let Some(name) = found.map(|b| b.name.clone()) {
                self.bodies[i].row.insert("link".to_owned(), name);
            } else if !few {
                let what = format!("`link` names `{wanted}`, but no earlier mover has that `name`");
                faults.keep::<()>(self.bodies[i].place.wrong("link", what));
            }
        }
    }

    pub fn shutters(&self) -> impl Iterator<Item = &Body> {
        let shuts = |b: &&Body| b.row.get("extra").is_some_and(|e| e.contains("blockview"));
        self.bodies[..self.doors].iter().filter(shuts)
    }

    pub fn few_movers(&self, plan: &Plan) -> bool {
        plan.rows.lost("movers") || self.bodies.len() - self.doors < plan.movers.len()
    }

    fn trim(&self, plan: &Plan, trim: &Trim, place: Place) -> Result<Option<Mass>> {
        let index = called(plan, place, "room", &trim.room)?;
        let own = plan.place("rooms", index);
        let Some(room) = self.airs.iter().position(|a| a.place == own) else {
            return Err(Faults::default());
        };
        let outline = &plan.rooms[index].outline;
        let (bottom, top) = (f64::from(outline.bottom), f64::from(outline.top));
        let (at, tall) = (f64::from(trim.at), f64::from(trim.height));
        let low = if at < 0.0 { top + at } else { bottom + at };
        if low < bottom || low + tall > top {
            return place.wrong("at", "the strip does not fit between floor and ceiling");
        }
        let mut corners: Vec<Flat> = outline.corners.iter().map(|c| c.map(f64::from)).collect();
        if turning(&corners) > 0.0 {
            corners.reverse();
        }
        let inner = offset(&corners, true, f64::from(trim.depth));
        let mut parts = Vec::new();
        for (k, a) in corners.iter().enumerate() {
            let next = (k + 1) % corners.len();
            let b = corners[next];
            let ends = ([a[0], low, a[1]], [b[0], low, b[1]]);
            let Some((ahead, _, run)) = heading(ends.0, ends.1) else {
                continue;
            };
            let inward = {
                let [x, z] = [ahead[2], -ahead[0]];
                [x, 0.0, z]
            };
            let walls = self.walled(room, ends.0, ahead, inward, run, low, low + tall);
            for (from, to) in walls {
                let foot = |t: f64| plus(ends.0, times(ahead, t));
                let lifted = |t: f64, corner: Flat, end: bool| {
                    if end {
                        [corner[0], low, corner[1]]
                    } else {
                        plus(foot(t), times(inward, f64::from(trim.depth)))
                    }
                };
                let ring = [
                    foot(from),
                    foot(to),
                    lifted(to, inner[next], to >= run - TOUCH),
                    lifted(from, inner[k], from <= TOUCH),
                ];
                parts.push(sound(Brush::tube(&ring, [0.0, tall, 0.0]), place)?);
            }
        }
        if parts.is_empty() {
            return Ok(None);
        }
        Ok(Some(Mass {
            coats: Coats::default(),
            place,
            parts,
            skins: trim.skins.clone(),
            spec: "none",
            texture: Texture {
                base: low,
                ..Texture::default()
            },
        }))
    }

    #[allow(clippy::too_many_arguments)]
    fn walled(
        &self,
        room: usize,
        from: P,
        ahead: P,
        inward: P,
        run: f64,
        low: f64,
        high: f64,
    ) -> Vec<(f64, f64)> {
        let mut stops = vec![0.0, run];
        for (i, air) in self.airs.iter().enumerate() {
            if i == room {
                continue;
            }
            for p in air.parts.iter().flat_map(|b| &b.faces).flatten() {
                let part = dot(less(*p, from), ahead);
                if part > TOUCH && part < run - TOUCH {
                    stops.push(part);
                }
            }
        }
        for mass in &self.masses {
            for p in mass.parts.iter().flat_map(|b| &b.faces).flatten() {
                let off = less(*p, from);
                let part = dot(off, ahead);
                if part > TOUCH && part < run - TOUCH && dot(off, inward).abs() < TOUCH {
                    stops.push(part);
                }
            }
        }
        stops.sort_by(f64::total_cmp);
        let mut out: Vec<(f64, f64)> = Vec::new();
        for pair in stops.windows(2) {
            if pair[1] - pair[0] < 1.0 {
                continue;
            }
            let middle = plus(from, times(ahead, f64::midpoint(pair[0], pair[1])));
            let clear = [low + 0.5, f64::midpoint(low, high), high - 0.5]
                .iter()
                .any(|&y| {
                    let behind = less([middle[0], y, middle[2]], times(inward, 0.5));
                    let before = plus([middle[0], y, middle[2]], times(inward, 0.5));
                    let framed = self
                        .masses
                        .iter()
                        .flat_map(|m| &m.parts)
                        .any(|b| b.holds(before, 0.0));
                    let gap = self
                        .airs
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| *i != room)
                        .any(|(_, a)| a.parts.iter().any(|b| b.holds(behind, 0.0)));
                    framed || gap
                });
            if clear {
                continue;
            }
            match out.last_mut() {
                Some(last) if (last.1 - pair[0]).abs() < 1.0 => last.1 = pair[1],
                _ => out.push((pair[0], pair[1])),
            }
        }
        out
    }

    fn lamp(&self, light: &Light, place: Place) -> Result<Mass> {
        let at = wide(light.at);
        let up = self.reach(at, [0.0, 1.0, 0.0]);
        if !up.is_finite() || up > 1024.0 {
            if self.torn {
                return Err(Faults::default());
            }
            return place.wrong(
                "lamp",
                "a `lamp` hangs on the ceiling above the light, and there is none within 1024 units",
            );
        }
        let half = (f64::from(light.size) / 2.0).max(16.0);
        let top = at[1] + up;
        let min = [at[0] - half, top - LAMP, at[2] - half];
        let max = [at[0] + half, top, at[2] + half];
        Ok(Mass {
            coats: Coats::default(),
            place,
            parts: vec![sound(Brush::cuboid(min, max), place)?],
            skins: Skins::all(&light.lamp),
            spec: "unlit",
            texture: Texture {
                base: top,
                fit: Some((min, max)),
                ..Texture::default()
            },
        })
    }

    pub fn open(&self, at: P) -> bool {
        let within = |parts: &[Brush], slack: f64| parts.iter().any(|b| b.holds(at, slack));
        self.airs.iter().any(|a| within(&a.parts, 0.0))
            && !self.masses.iter().any(|m| within(&m.parts, -TOUCH))
    }

    pub fn reach(&self, from: P, way: P) -> f64 {
        let spans = |parts: &[Brush]| -> Vec<(f64, f64)> {
            parts.iter().filter_map(|b| span(b, from, way)).collect()
        };
        let mut air: Vec<(f64, f64)> = self.airs.iter().flat_map(|a| spans(&a.parts)).collect();
        air.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut far = 0.0;
        for (near, end) in air {
            if near <= far + TOUCH {
                far = f64::max(far, end);
            }
        }
        for (near, end) in self.masses.iter().flat_map(|m| spans(&m.parts)) {
            if end > TOUCH && near > -TOUCH {
                far = far.min(near.max(0.0));
            }
        }
        far
    }
}

fn span(brush: &Brush, from: P, way: P) -> Option<(f64, f64)> {
    let (mut near, mut far) = (f64::NEG_INFINITY, f64::INFINITY);
    for plane in &brush.planes {
        let (height, slope) = (plane.height(from), dot(plane.normal, way));
        if slope.abs() < 1e-9 {
            if height > 0.0 {
                return None;
            }
        } else if slope > 0.0 {
            far = far.min(-height / slope);
        } else {
            near = near.max(-height / slope);
        }
    }
    (near < far).then_some((near, far))
}

pub fn overlap(a: &Brush, b: &Brush) -> bool {
    a.meets(b.min, b.max)
        && Brush::new(&[a.planes.as_slice(), b.planes.as_slice()].concat()).is_some()
}

fn pane(made: &Made, p: &Passage, place: Place) -> Result<Body> {
    let way = &made.way;
    let middle = f64::midpoint(way.near.1, way.far.1);
    let depth = (way.far.1 - way.near.1).abs();
    let thick = PANE.min(depth);
    let (from, to) = way.side;
    let ring = profile(
        from,
        to,
        made.bottom,
        f64::from(p.height),
        f64::from(p.arch),
    );
    let near = middle - way.sign * thick / 2.0;
    let part = sound(way.tube(&ring, near, near + way.sign * thick, 0.0), place)?;
    let mut row = BTreeMap::from([
        ("type".to_owned(), "glass".to_owned()),
        ("alpha".to_owned(), "0.50".to_owned()),
    ]);
    if p.sends != 0 {
        row.insert("dtag".to_owned(), p.sends.to_string());
    }
    Ok(Body {
        place,
        name: String::new(),
        home: times(plus(part.min, part.max), 0.5),
        pieces: vec![place],
        parts: vec![part],
        turn: 0.0,
        axis: UP,
        skin: p.glass.clone(),
        fit: false,
        path: Vec::new(),
        row,
        label: String::new(),
        link: String::new(),
    })
}
