use crate::brush::{Brush, P, Plane, TOUCH, area, cross, dot, less, long, plus, times, unit};
use crate::face::{Object, repeat, skin};
use crate::place::Place;
use crate::plan::{Lay, Plan};
use crate::shape::{Mass, Shape, Texture};
use crate::side::{Coat, Piece, Print, middle};
use serde_json::{Map, Value, json};

const EVEN: f64 = 1e-6;
const SEEN: f64 = 1e-4;
const THIN: f64 = 1.0;
const CORNERS: usize = 32;
const POINTS: usize = 64;
const SOLIDS: [&str; 3] = ["blocks", "ramps", "hulls"];
const OUTLINE: [&str; 13] = [
    "min",
    "max",
    "corners",
    "bottom",
    "top",
    "turn",
    "points",
    "flat",
    "from",
    "to",
    "width",
    "thickness",
    "faces",
];

type Made<T> = Result<T, String>;
type Worn<'a> = (&'a Piece, Option<&'a Coat>);

fn round(v: f64, parts: f64) -> f64 {
    (v * parts).round() / parts
}

fn number(v: f64) -> Value {
    if v == v.trunc() {
        json!(v as i64)
    } else {
        json!(v)
    }
}

fn point(p: P) -> Value {
    p.map(|v| number(round(v, 1000.0))).to_vec().into()
}

fn written(lay: &Lay, into: &mut Map<String, Value>) {
    if let Some([across, up]) = lay.scale {
        let scale = if across == up {
            number(across)
        } else {
            json!([number(across), number(up)])
        };
        into.insert("scale".to_owned(), scale);
    }
    if lay.turn != 0.0 {
        into.insert("turn".to_owned(), number(lay.turn));
    }
    if lay.shift != [0.0; 2] || (lay.scale.is_none() && lay.turn == 0.0) {
        into.insert("shift".to_owned(), json!(lay.shift.map(number)));
    }
}

fn mapped(texture: &Texture, piece: &Piece, coat: Option<&Coat>) -> Print {
    coat.and_then(|c| c.print)
        .unwrap_or_else(|| Print::usual(texture, piece.normal, piece.ring[0]))
}

fn alike(a: &Print, b: &Print, ring: &[P], repeat: f64) -> bool {
    let apart = |p: &P| {
        let (a, b) = (a.uv(*p, repeat), b.uv(*p, repeat));
        [a[0] - b[0], a[1] - b[1]]
    };
    let whole = apart(&ring[0]).map(f64::round);
    ring.iter().map(apart).all(|d| {
        d.iter()
            .zip(whole)
            .all(|(d, whole)| (d - whole).abs() < SEEN)
    })
}

fn solved(
    target: &Print,
    texture: &Texture,
    piece: &Piece,
    (near, keep): (P, P),
    repeat: f64,
) -> Lay {
    let plain = Print::plain(texture, piece.normal, piece.ring[0]);
    let scale = target.scale.unwrap_or([repeat; 2]);
    let (mut u, mut v) = (
        times(target.u, 1.0 / scale[0]),
        times(target.v, 1.0 / scale[1]),
    );
    let (wide, high) = (long(u), long(v));
    if dot(u, v).abs() > EVEN * wide * high || dot(cross(u, v), piece.normal) > 0.0 {
        let (a, b) = (dot(u, keep), dot(v, keep));
        let aside = cross(piece.normal, keep);
        u = plus(times(keep, a), times(aside, b));
        v = less(times(keep, b), times(aside, a));
    }
    let own = [u, v].map(|way| {
        let size = 1.0 / long(way).max(1e-9);
        let parts = 10f64.powf(6.0 - size.log10().ceil());
        round(size, parts)
    });
    let usual = own.iter().all(|v| (v / repeat - 1.0).abs() < EVEN);
    let scale = (target.scale.is_some() || !usual).then_some(own);
    let turn = (-dot(u, plain.v)).atan2(dot(u, plain.u)).to_degrees();
    let mut lay = Lay {
        shift: [0.0; 2],
        scale,
        turn: round(turn, 10_000.0),
        fit: None,
    };
    let still = Print::lay(texture, piece, &[], &lay);
    let (seen, wanted) = (still.uv(near, repeat), target.uv(near, repeat));
    let off = [0, 1].map(|i| {
        let off = wanted[i] - seen[i];
        (off - off.round()) * own[i]
    });
    let (sin, cos) = lay.turn.to_radians().sin_cos();
    lay.shift = [
        round(-(off[0] * cos + off[1] * sin), 1000.0),
        round(off[1] * cos - off[0] * sin, 1000.0),
    ];
    lay
}

fn sides<'a>(
    shape: &'a Shape,
    (place, name): (Place, &str),
) -> Made<(Object, Texture, Vec<Worn<'a>>)> {
    let airs = shape.airs.iter().enumerate();
    let airs = airs.map(|(i, a)| (a.place, Object::Air(i), a.texture(), &a.coats));
    let masses = shape.masses.iter().enumerate();
    let masses = masses.map(|(i, m)| (m.place, Object::Mass(i), m.texture, &m.coats));
    let mut names: Vec<&str> = Vec::new();
    for (_, object, texture, coats) in airs.chain(masses).filter(|a| a.0 == place) {
        let own = coats.pieces.iter().filter(|(p, _)| p.name == name);
        let own: Vec<_> = own
            .map(|(p, coat)| (p, coat.map(|i| &coats.list[i])))
            .collect();
        if !own.is_empty() {
            return Ok((object, texture, own));
        }
        for piece in coats.named() {
            if !names.contains(&piece.name.as_str()) {
                names.push(&piece.name);
            }
        }
    }
    Err(if names.is_empty() {
        format!("{place}: it has no sides that take a texture of their own")
    } else {
        format!(
            "{place}: there is no side `{name}`; it has {}",
            names.join(", ")
        )
    })
}

fn air(shape: &Shape, piece: &Piece) -> Option<usize> {
    let middle = middle(&piece.ring);
    let near = piece
        .ring
        .iter()
        .map(|&p| times(plus(p, times(middle, 3.0)), 0.25));
    let off = |p: P| plus(p, times(piece.normal, 0.5));
    let inside =
        |p: P| (shape.airs.iter()).position(|air| air.parts.iter().any(|b| b.holds(p, 0.0)));
    std::iter::once(middle)
        .chain(near)
        .find_map(|p| inside(off(p)))
}

fn rolled(a: &Piece, print: &Print, b: &Piece) -> Option<(Print, P, P)> {
    let edge = cross(a.normal, b.normal);
    let turn = dot(a.normal, b.normal);
    let start = middle(&b.ring);
    if long(edge) < EVEN {
        return (turn > 0.0).then_some((*print, start, unit(print.u)));
    }
    let (on_a, on_b) = (dot(a.normal, a.ring[0]), dot(b.normal, b.ring[0]));
    let part = 1.0 - turn * turn;
    let foot = plus(
        times(a.normal, (on_a - turn * on_b) / part),
        times(b.normal, (on_b - turn * on_a) / part),
    );
    let along = unit(edge);
    let near = plus(foot, times(along, dot(less(start, foot), along)));
    let tip = |p: P| {
        let once = cross(edge, p);
        plus(p, plus(once, times(cross(edge, once), 1.0 / (1.0 + turn))))
    };
    let (u, v) = (tip(print.u), tip(print.v));
    let at = [
        dot(near, print.u) + print.at[0] - dot(near, u),
        dot(near, print.v) + print.at[1] - dot(near, v),
    ];
    Some((Print { u, v, at, ..*print }, near, along))
}

pub fn wrap(plan: &Value, from: (Place, &str), to: (Place, &str)) -> Made<Value> {
    let (read, _) = Plan::open(plan);
    let (shape, _) = Shape::draft(&read);
    let (object, texture, ones) = sides(&shape, from)?;
    let (destination, other, twos) = sides(&shape, to)?;
    let apart = |a: &Piece, b: &Piece| {
        let near = |p: &P| {
            let all = a.ring.iter().map(|&q| long(less(*p, q)));
            all.fold(f64::INFINITY, f64::min)
        };
        let mut all: Vec<f64> = b.ring.iter().map(near).collect();
        all.sort_by(f64::total_cmp);
        all.iter().take(2).sum::<f64>()
    };
    let pairs = ones.iter().flat_map(|a| twos.iter().map(move |b| (a, b)));
    let ((one, coat), (two, old)) = pairs
        .min_by(|x, y| apart(x.0.0, x.1.0).total_cmp(&apart(y.0.0, y.1.0)))
        .ok_or_else(|| format!("{}: this side has no area", from.0))?;
    let inside = match object {
        Object::Air(i) => Some(i),
        Object::Mass(_) => air(&shape, one),
    };
    let skin = skin(&read, &shape, object, inside, one.normal, *coat);
    let source = f64::from(repeat(&read, &shape, object, &skin));
    let repeat = f64::from(repeat(&read, &shape, destination, &skin));
    let mut print = mapped(&texture, one, *coat);
    if source != repeat && print.scale.is_none() {
        print.scale = Some([source; 2]);
    }
    let Some((print, near, along)) = rolled(one, &print, two) else {
        return Err(format!(
            "{} `{}` and {} `{}` look away from each other, so no picture runs from one to the other",
            from.0, from.1, to.0, to.1
        ));
    };
    let mut entry = Map::new();
    entry.insert("texture".to_owned(), json!(skin));
    if let Some(value) = old.and_then(|c| c.emission) {
        entry.insert("emission".into(), json!(value));
    }
    if let Some(glows) = old.and_then(|c| c.glows) {
        entry.insert("glows".to_owned(), json!(glows));
    }
    if let Some(value) = old.and_then(|c| c.reflection) {
        entry.insert("reflection".into(), json!(value));
    }
    if let Some(value) = old.and_then(|c| c.roughness) {
        entry.insert("roughness".into(), json!(value));
    }
    let usual = Print::usual(&other, two.normal, two.ring[0]);
    if !alike(&print, &usual, &two.ring, repeat) {
        written(
            &solved(&print, &other, two, (near, along), repeat),
            &mut entry,
        );
    }
    Ok(entry.into())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lie {
    pub right: P,
    pub down: P,
    pub at: [f64; 2],
    pub size: [f64; 2],
}

impl Lie {
    pub fn uv(&self, p: P) -> [f64; 2] {
        [
            (dot(p, self.right) + self.at[0]) / self.size[0],
            (dot(p, self.down) + self.at[1]) / self.size[1],
        ]
    }

    pub fn moved(&self, by: P) -> Self {
        Self {
            at: [
                self.at[0] - dot(by, self.right),
                self.at[1] - dot(by, self.down),
            ],
            ..*self
        }
    }

    fn print(&self) -> Print {
        Print {
            u: self.right,
            v: self.down,
            at: self.at,
            scale: Some(self.size),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub place: Place,
    pub name: String,
    pub normal: P,
    pub ring: Vec<P>,
    pub texture: String,
    pub usual: f64,
    pub lie: Lie,
}

impl Sheet {
    pub fn shows(&self, lie: &Lie) -> bool {
        alike(&self.lie.print(), &lie.print(), &self.ring, self.usual)
    }
}

pub struct Tailor {
    plan: Plan,
    shape: Shape,
}

impl Tailor {
    pub fn new(plan: &Value) -> Self {
        let (plan, _) = Plan::open(plan);
        let (shape, _) = Shape::draft(&plan);
        Self { plan, shape }
    }

    pub fn names(&self, place: Place) -> Vec<String> {
        let airs = self.shape.airs.iter().map(|a| (a.place, &a.coats));
        let masses = self.shape.masses.iter().map(|m| (m.place, &m.coats));
        let mut out: Vec<String> = Vec::new();
        for (_, coats) in airs.chain(masses).filter(|a| a.0 == place) {
            for piece in coats.named() {
                if !out.contains(&piece.name) {
                    out.push(piece.name.clone());
                }
            }
        }
        out
    }

    pub fn sheets(&self, place: Place, name: &str) -> Made<Vec<Sheet>> {
        let (object, texture, worn) = sides(&self.shape, (place, name))?;
        let sheet = |(piece, coat): Worn<'_>| {
            let inside = match object {
                Object::Air(i) => Some(i),
                Object::Mass(_) => air(&self.shape, piece),
            };
            let skin = skin(&self.plan, &self.shape, object, inside, piece.normal, coat);
            let usual = f64::from(repeat(&self.plan, &self.shape, object, &skin));
            let print = mapped(&texture, piece, coat);
            let size = print.scale.unwrap_or([usual; 2]);
            let (wide, high) = (long(print.u).max(1e-9), long(print.v).max(1e-9));
            Sheet {
                place,
                name: name.to_owned(),
                normal: piece.normal,
                ring: piece.ring.clone(),
                texture: skin,
                usual,
                lie: Lie {
                    right: times(print.u, 1.0 / wide),
                    down: times(print.v, 1.0 / high),
                    at: [print.at[0] / wide, print.at[1] / high],
                    size: [size[0] / wide, size[1] / high],
                },
            }
        };
        Ok(worn.into_iter().map(sheet).collect())
    }

    pub fn laid(&self, sheet: &Sheet, lie: &Lie) -> Made<Value> {
        let (_, texture, _) = sides(&self.shape, (sheet.place, &sheet.name))?;
        let piece = Piece::flat(&sheet.name, sheet.normal, sheet.ring.clone());
        let usual = Print::usual(&texture, piece.normal, piece.ring[0]);
        let print = lie.print();
        let mut out = Map::new();
        if !alike(&print, &usual, &piece.ring, sheet.usual) {
            let near = (middle(&piece.ring), unit(print.u));
            let mut lay = solved(&print, &texture, &piece, near, sheet.usual);
            let own = |v: &f64| (v / sheet.usual - 1.0).abs() > EVEN;
            lay.scale = lay.scale.filter(|s| s.iter().any(own));
            written(&lay, &mut out);
        }
        Ok(out.into())
    }
}

fn alone(list: &'static str, row: &Value, place: Place) -> Made<Mass> {
    let (plan, read) = Plan::open(&json!({ list: [row] }));
    let (shape, built) = Shape::draft(&plan);
    let own = Place::row(list, 0);
    if let Some(fault) = [read, built]
        .iter()
        .flat_map(|f| &f.0)
        .find(|p| p.place == Some(own))
    {
        let words = fault.message.trim_start_matches(&own.to_string());
        return Err(format!("{place}{words}"));
    }
    let mut made = shape.masses.into_iter();
    made.next()
        .ok_or_else(|| format!("{place}: there is nothing to cut"))
}

fn depth(brush: &Brush) -> f64 {
    let points = || brush.faces.iter().flatten();
    let one = |plane: &Plane| points().map(|&p| -plane.height(p)).fold(0.0, f64::max);
    brush.planes.iter().map(one).fold(f64::INFINITY, f64::min)
}

fn size(brush: &Brush) -> f64 {
    let from = brush.faces[0][0];
    let one = |(plane, face): (&Plane, &Vec<P>)| -plane.height(from) * area(face) / 3.0;
    brush.planes.iter().zip(&brush.faces).map(one).sum()
}

fn halves(brush: &Brush, cut: Plane) -> [Option<Brush>; 2] {
    let back = Plane {
        normal: times(cut.normal, -1.0),
        at: -cut.at,
    };
    [cut, back].map(|own| Brush::new(&[brush.planes.as_slice(), &[own]].concat()))
}

fn snapped(brush: &Brush, cut: Plane, grid: f64) -> Option<Plane> {
    let mut points: Vec<P> = Vec::new();
    for face in &brush.faces {
        for (i, &a) in face.iter().enumerate() {
            let b = face[(i + 1) % face.len()];
            let (from, to) = (cut.height(a), cut.height(b));
            if from.abs() <= TOUCH {
                points.push(a);
            }
            if from < -TOUCH && to > TOUCH {
                let way = less(b, a);
                let axis = (0..3).max_by(|&i, &j| way[i].abs().total_cmp(&way[j].abs()))?;
                let at = a[axis] + way[axis] * from / (from - to);
                let part = ((at / grid).round() * grid - a[axis]) / way[axis];
                let edge = TOUCH / long(way);
                if part < edge || part > 1.0 - edge {
                    return None;
                }
                points.push(plus(a, times(way, part)));
            }
        }
    }
    let mut best = [0.0; 3];
    for (i, &b) in points.iter().enumerate() {
        for &c in &points[i + 1..] {
            let normal = cross(less(b, points[0]), less(c, points[0]));
            if long(normal) > long(best) {
                best = normal;
            }
        }
    }
    if long(best) < THIN {
        return None;
    }
    let plane = Plane::through(times(best, dot(best, cut.normal).signum()), points[0]);
    let flat = points.iter().all(|&p| plane.height(p).abs() < TOUCH / 10.0);
    (flat && dot(plane.normal, cut.normal) > 0.5).then_some(plane)
}

fn outlined(brush: &Brush, row: &Map<String, Value>) -> Made<(&'static str, Map<String, Value>)> {
    let mut out: Map<String, Value> = row.clone();
    out.retain(|key, _| !OUTLINE.contains(&key.as_str()));
    let mut add = |key: &str, value: Value| out.insert(key.to_owned(), value);
    let flat = |axis: usize| {
        let own = |p: &&Plane| p.normal[axis].abs() > 1.0 - 1e-9;
        brush.planes.iter().filter(own).count() == 2
    };
    if brush.planes.len() == 6 && (0..3).all(flat) {
        add("min", point(brush.min));
        add("max", point(brush.max));
        return Ok(("blocks", out));
    }
    let upright = |p: &Plane| p.normal[1].abs() < 1e-9;
    let sides = brush.planes.iter().filter(|p| upright(p)).count();
    let roof = brush.planes.iter().position(|p| p.normal[1] > 1.0 - 1e-9);
    if let Some(roof) = roof.filter(|_| flat(1) && sides + 2 == brush.planes.len()) {
        let ring = &brush.faces[roof];
        let long_enough =
            (0..ring.len()).all(|i| long(less(ring[(i + 1) % ring.len()], ring[i])) > 1.01);
        if ring.len() <= CORNERS && long_enough {
            let corner = |p: &P| json!([number(round(p[0], 1000.0)), number(round(p[2], 1000.0))]);
            add("corners", ring.iter().map(corner).collect());
            add("bottom", number(round(brush.min[1], 1000.0)));
            add("top", number(round(brush.max[1], 1000.0)));
            return Ok(("blocks", out));
        }
    }
    let mut points: Vec<P> = Vec::new();
    for &p in brush.faces.iter().flatten() {
        if points.iter().all(|&q| long(less(p, q)) > TOUCH) {
            points.push(p);
        }
    }
    if points.len() > POINTS {
        return Err(format!(
            "a part would get {} points, and a hull holds {POINTS}",
            points.len()
        ));
    }
    add("points", points.into_iter().map(point).collect());
    Ok(("hulls", out))
}

fn under<'a>(
    whole: &'a Mass,
    piece: &Piece,
    place: Place,
    texture: &dyn Fn(Worn<'_>) -> (String, f64),
) -> Made<Option<Worn<'a>>> {
    let glows = |coat: Option<&Coat>| coat.and_then(|c| c.glows).unwrap_or(whole.spec == "unlit");
    let print = |(side, coat): Worn<'_>| mapped(&whole.texture, side, coat);
    let coats = &whole.coats;
    let mut found: Option<Worn<'a>> = None;
    for (old, coat) in &coats.pieces {
        let off = |p: &P| dot(old.normal, less(*p, old.ring[0])).abs();
        let flat = dot(old.normal, piece.normal) > 1.0 - 2.0 * EVEN
            && piece.ring.iter().all(|p| off(p) < 2.0 * TOUCH);
        if !flat || old.over(piece.ring.clone()).0.is_empty() {
            continue;
        }
        let side = (old, coat.map(|i| &coats.list[i]));
        if let Some(first) = found {
            let (skin, repeat) = texture(first);
            if skin != texture(side).0
                || glows(first.1) != glows(side.1)
                || first.1.and_then(|c| c.emission) != side.1.and_then(|c| c.emission)
                || first.1.and_then(|c| c.reflection) != side.1.and_then(|c| c.reflection)
                || first.1.and_then(|c| c.roughness) != side.1.and_then(|c| c.roughness)
                || !alike(&print(first), &print(side), &piece.ring, repeat)
            {
                return Err(format!(
                    "{place}: the sides `{}` and `{}` lie in one plane and look different, and a part would need both on one side; give them the same look first",
                    first.0.name, old.name
                ));
            }
        } else {
            found = Some(side);
        }
    }
    Ok(found)
}

fn sewn(
    whole: &Mass,
    row: &Map<String, Value>,
    place: Place,
    (list, part): (&'static str, &mut Map<String, Value>),
    texture: &dyn Fn(Worn<'_>) -> (String, f64),
) -> Made<()> {
    let bare = alone(list, &json!(part), place)?;
    let links: Vec<Option<Worn<'_>>> = bare
        .coats
        .named()
        .map(|piece| under(whole, piece, place, texture))
        .collect::<Made<_>>()?;
    let mut faces = Map::new();
    for (piece, link) in bare.coats.named().zip(&links) {
        let old = link.and_then(|(_, coat)| row.get("faces")?.get(&coat?.name));
        faces.extend(old.map(|entry| (piece.name.clone(), entry.clone())));
    }
    part.insert("faces".to_owned(), json!(faces));
    let now = alone(list, &json!(part), place)?;
    for ((piece, coat), link) in now.coats.pieces.iter().zip(links) {
        let Some((old, worn)) = link else {
            continue;
        };
        let target = mapped(&whole.texture, old, worn);
        let (_, repeat) = texture((old, worn));
        let own = mapped(&now.texture, piece, coat.map(|i| &now.coats.list[i]));
        if alike(&target, &own, &piece.ring, repeat) {
            continue;
        }
        let entry = faces.entry(piece.name.clone()).or_insert(json!({}));
        let Value::Object(entry) = entry else {
            continue;
        };
        entry.retain(|key, _| !["shift", "scale", "turn", "fit"].contains(&key.as_str()));
        let usual = Print::usual(&now.texture, piece.normal, piece.ring[0]);
        if !alike(&target, &usual, &piece.ring, repeat) {
            let level = cross([0.0, 1.0, 0.0], piece.normal);
            let keep = if long(level) > 0.1 {
                unit(level)
            } else {
                unit(cross([0.0, 0.0, 1.0], piece.normal))
            };
            let near = (middle(&piece.ring), keep);
            written(&solved(&target, &now.texture, piece, near, repeat), entry);
        }
    }
    if faces.is_empty() {
        part.remove("faces");
    } else {
        part.insert("faces".to_owned(), json!(faces));
    }
    Ok(())
}

pub fn cut(
    plan: &Value,
    place: Place,
    at: [f64; 3],
    normal: [f64; 3],
    grid: f64,
) -> Made<[(&'static str, Value); 2]> {
    let list = place.part.map_or(place.list, |(list, _)| list);
    let row = plan.pointer(&place.pointer()).and_then(Value::as_object);
    let Some(row) = row.filter(|_| place.index.is_some() && SOLIDS.contains(&list)) else {
        return Err(format!(
            "{place}: only a block, a ramp or a hull can be cut"
        ));
    };
    let most = normal.iter().fold(0.0f64, |most, v| most.max(v.abs()));
    if !normal.iter().chain(&at).all(|v| v.is_finite()) || most == 0.0 {
        return Err("a cut needs a point and a direction in numbers".to_owned());
    }
    let whole = alone(list, &json!(row), place)?;
    let [brush] = whole.parts.as_slice() else {
        return Err(format!(
            "{place}: it has a corner that bends inwards; make it out of blocks without such corners first, then cut those"
        ));
    };
    let plane = Plane::through(times(normal, 1.0 / most), at);
    let heights = || brush.faces.iter().flatten().map(|&p| plane.height(p));
    if !heights().any(|h| h > TOUCH) || !heights().any(|h| h < -TOUCH) {
        return Err(format!("{place}: the cut does not go through it"));
    }
    let least = THIN.min(depth(brush)) - TOUCH;
    let parted = |plane: Plane| match halves(brush, plane) {
        [Some(a), Some(b)] if depth(&a) >= least && depth(&b) >= least => Some([a, b]),
        _ => None,
    };
    let even = (grid.is_finite() && grid > 0.0).then(|| snapped(brush, plane, grid));
    let parts = even.flatten().and_then(parted).or_else(|| parted(plane));
    let Some(parts) = parts else {
        return Err(format!(
            "{place}: the cut would leave a splinter less than {THIN} unit thick; move it further inside"
        ));
    };
    let read = Plan::open(plan).0;
    let shape = Shape::draft(&read).0;
    let index = shape.masses.iter().position(|m| m.place == place);
    let texture = |(piece, coat): Worn<'_>| {
        let Some(index) = index else {
            return (coat.map(|c| c.skin.clone()).unwrap_or_default(), 512.0);
        };
        let object = Object::Mass(index);
        let inside = air(&shape, piece);
        let skin = skin(&read, &shape, object, inside, piece.normal, coat);
        let scale = f64::from(repeat(&read, &shape, object, &skin));
        (skin, scale)
    };
    let mut volume = 0.0;
    let mut made = Vec::new();
    for part in parts {
        let (list, mut fields) = outlined(&part, row).map_err(|what| format!("{place}: {what}"))?;
        let whole_numbers = |p: &P| p.iter().all(|v| (v - v.round()).abs() < 5e-4);
        let exact = part.faces.iter().flatten().all(whole_numbers);
        if list == "hulls"
            && (!exact
                || alone(list, &json!(fields), place)?.parts[0].planes.len() != part.planes.len())
        {
            fields.insert("flat".to_owned(), json!(true));
        }
        if place.part.is_none() {
            sewn(&whole, row, place, (list, &mut fields), &texture)?;
        }
        let row = json!(fields);
        volume += alone(list, &row, place)?
            .parts
            .iter()
            .map(size)
            .sum::<f64>();
        made.push((list, row));
    }
    let skin = brush.faces.iter().map(|f| area(f)).sum::<f64>();
    if (volume - size(brush)).abs() > skin * TOUCH {
        return Err(format!(
            "{place}: this cut cannot be written with points of three decimals; move or turn it a little"
        ));
    }
    <[_; 2]>::try_from(made).map_err(|_| format!("{place}: the cut failed"))
}
