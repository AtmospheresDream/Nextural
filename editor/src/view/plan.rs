use super::{Flat, Limits, is_near};
use crate::desk::{Desk, Kind, Shown};
use crate::live::{Body, Shape};
use crate::look::{Look, Theme, Tint, thin, view as hue};
use crate::paint::stage::{Corner, Grid, Line, Mesh, PEN, Pen, moved};
use crate::paint::{Area, Gl, area};
use crate::parts::flat;
use crate::parts::survey::Seen;
use crate::plan::fields::key_of;
use crate::plan::{Class, Place, kinds, rows};
use crate::ui::Ui;
use glow::HasContext;
use nxmap::{Solid, Stuff};
use std::collections::HashSet;
use std::rc::Rc;

pub type Flat2 = [f64; 2];
pub type Ring = Vec<Flat2>;

const TALL: f64 = 160.0;
const HANGS: f64 = 180.0;
const LEAST: f32 = 6.0;
const BAR: f32 = 4.0;

pub fn mix(a: Tint, b: Tint, part: f32) -> Tint {
    let of = |i: usize| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * part).round();
    [0, 1, 2, 3].map(|i| of(i) as u8)
}

pub fn hull(mut all: Ring) -> Ring {
    all.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    all.dedup_by(|a, b| (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01);
    if all.len() < 3 {
        return vec![];
    }
    let left = |o: Flat2, a: Flat2, b: Flat2| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]) > 0.01
    };
    let half = |points: &mut dyn Iterator<Item = Flat2>| {
        let mut out: Ring = vec![];
        for p in points {
            while let [.., a, b] = out[..]
                && !left(a, b, p)
            {
                out.pop();
            }
            out.push(p);
        }
        out.pop();
        out
    };
    let mut out = half(&mut all.iter().copied());
    out.extend(half(&mut all.iter().rev().copied()));
    if out.len() < 3 { vec![] } else { out }
}

fn deep(kind: Kind) -> usize {
    let (a, b, _) = kind.axes();
    3 - a - b
}

fn seen(solid: &Solid, kind: Kind) -> Ring {
    let (a, b, _) = kind.axes();
    hull(solid.faces.iter().flatten().map(|p| [p[a], p[b]]).collect())
}

fn sliced(solid: &Solid, kind: Kind, at: f64) -> Ring {
    let (a, b, _) = kind.axes();
    let deep = deep(kind);
    if solid.min[deep] >= at || solid.max[deep] <= at {
        return vec![];
    }
    let mut out = vec![];
    for face in &solid.faces {
        for (i, p) in face.iter().enumerate() {
            let q = &face[(i + 1) % face.len()];
            let (low, high) = (p[deep] - at, q[deep] - at);
            if low == 0.0 {
                out.push([p[a], p[b]]);
            } else if low * high < 0.0 {
                let part = low / (low - high);
                out.push([a, b].map(|k| p[k] + (q[k] - p[k]) * part));
            }
        }
    }
    hull(out)
}

fn holds(ring: &[Flat2], p: Flat2) -> bool {
    (0..ring.len()).all(|i| {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) >= -0.01
    })
}

fn meets(ring: &[Flat2], box_: &Ring) -> bool {
    let apart = |one: &[Flat2], other: &[Flat2]| {
        (0..one.len()).any(|i| {
            let (a, b) = (one[i], one[(i + 1) % one.len()]);
            other
                .iter()
                .all(|p| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) <= 0.0)
        })
    };
    !apart(ring, box_) && !apart(box_, ring)
}

struct Hole {
    ring: Ring,
    min: Flat2,
    max: Flat2,
}

impl Hole {
    fn new(ring: &Ring) -> Hole {
        let ends = |f: fn(f64, f64) -> f64| {
            let two = |p: Flat2, q: &Flat2| [f(p[0], q[0]), f(p[1], q[1])];
            ring.iter().fold(ring[0], two)
        };
        Hole {
            min: ends(f64::min),
            max: ends(f64::max),
            ring: ring.clone(),
        }
    }

    fn meets(&self, box_: &Hole) -> bool {
        (0..2).all(|i| self.min[i] < box_.max[i] && self.max[i] > box_.min[i])
            && meets(&self.ring, &box_.ring)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ground {
    Room,
    Rock,
    Both,
}

#[derive(PartialEq)]
struct Key {
    shape: u64,
    sketched: u64,
    picks: u64,
    shown: Shown,
    stands: Option<Place>,
    theme: Theme,
}

struct Layer {
    walls: Mesh,
    rooms: Mesh,
    shut: Mesh,
    ledges: Mesh,
    solids: Mesh,
    edges: Mesh,
    hangs: Mesh,
    ways: Mesh,
    far: Mesh,
    most: f32,
    holes: Vec<Hole>,
    masses: Vec<Hole>,
}

impl Layer {
    fn new(gl: &Rc<Gl>) -> Result<Layer, String> {
        Ok(Layer {
            walls: Mesh::lines(gl)?,
            rooms: Mesh::faces(gl)?,
            shut: Mesh::faces(gl)?,
            ledges: Mesh::lines(gl)?,
            solids: Mesh::faces(gl)?,
            edges: Mesh::lines(gl)?,
            hangs: Mesh::lines(gl)?,
            ways: Mesh::lines(gl)?,
            far: Mesh::lines(gl)?,
            most: 1.0,
            holes: vec![],
            masses: vec![],
        })
    }
}

pub struct Filled {
    layers: [Layer; 3],
    floor: Mesh,
    key: Option<Key>,
}

struct Paper {
    kind: Kind,
}

impl Paper {
    fn at(&self, p: Flat2, order: f32) -> [f32; 3] {
        let (a, b, _) = self.kind.axes();
        let mut out = [order; 3];
        (out[a], out[b]) = (p[0] as f32, p[1] as f32);
        out
    }

    fn outline(&self, to: &mut Vec<Line>, ring: &Ring, order: f32, tint: Tint) {
        for (i, p) in ring.iter().enumerate() {
            let q = ring[(i + 1) % ring.len()];
            to.push(Line {
                from: self.at(*p, order),
                to: self.at(q, order),
                tint,
            });
        }
    }

    fn fill(&self, to: &mut Vec<Corner>, ring: &Ring, order: f32, tint: Tint) {
        for i in 2..ring.len() {
            for p in [ring[0], ring[i - 1], ring[i]] {
                to.push(Corner {
                    at: self.at(p, order),
                    from: [0.0; 2],
                    tint,
                });
            }
        }
    }
}

fn whole(place: Place) -> Place {
    Place {
        part: None,
        ..place
    }
}

fn is_step(list: &str) -> bool {
    matches!(
        list,
        "stairs" | "ramps" | "corridors" | "doors" | "windows" | "tunnels" | "rooms" | "pits"
    )
}

struct Piece<'a> {
    solid: &'a Solid,
    place: Place,
    class: Class,
    air: bool,
    glass: bool,
}

fn pieces<'a>(shape: &'a Shape, shown: &Shown, without: &HashSet<Place>) -> Vec<Piece<'a>> {
    let mut out = vec![];
    for solid in &shape.geometry.solids {
        let place = whole(solid.place);
        let Some(row) = rows::row(&shape.plan, &place).filter(|r| !kinds::is_helper(r)) else {
            continue;
        };
        if without.contains(&place) {
            continue;
        }
        let class = kinds::class(&place, row);
        let air = solid.stuff == Stuff::Air;
        if !shown.has(if air { Class::Room } else { class }) {
            continue;
        }
        let glass =
            place.list == "windows" && !(rows::word(row, "glass") == "none" && row["sill"] == 0);
        out.push(Piece {
            solid,
            place,
            class,
            air,
            glass,
        });
    }
    out
}

fn floor(airs: &[&Piece], solid: &Solid) -> Option<f64> {
    let middle = [0, 2].map(|i| f64::midpoint(solid.min[i], solid.max[i]));
    let over = |p: &&&Piece| {
        let s = p.solid;
        middle[0] >= s.min[0]
            && middle[0] <= s.max[0]
            && middle[1] >= s.min[2]
            && middle[1] <= s.max[2]
            && s.max[1] > solid.min[1]
            && s.min[1] < solid.max[1]
    };
    let floors = airs.iter().filter(over).map(|p| p.solid.min[1]);
    let under = floors.clone().filter(|f| *f <= solid.min[1] + 1.0);
    under.reduce(f64::max).or_else(|| floors.reduce(f64::min))
}

fn walked(top: &Solid, hard: &[&Piece], feet: &[[f64; 3]]) -> bool {
    let level = |y: f64| (y - top.max[1]).abs() <= 33.0;
    let steps = |p: &&Piece| {
        matches!(p.place.list, "stairs" | "ramps")
            && level(p.solid.max[1])
            && [0, 2].iter().all(|i| {
                p.solid.min[*i] <= top.max[*i] + 1.0 && p.solid.max[*i] >= top.min[*i] - 1.0
            })
    };
    let stands = |f: &[f64; 3]| {
        level(f[1])
            && [0, 2]
                .iter()
                .all(|i| f[*i] > top.min[*i] && f[*i] < top.max[*i])
    };
    feet.iter().any(stands) || hard.iter().any(steps)
}

fn ledges(airs: &[&Piece], rings: &[Ring]) -> Vec<usize> {
    let over = |a: &Solid, b: &Solid| {
        [0, 2]
            .iter()
            .all(|i| a.min[*i] < b.max[*i] - 1.0 && b.min[*i] < a.max[*i] - 1.0)
    };
    (0..airs.len())
        .filter(|i| {
            let one = airs[*i];
            one.class == Class::Room
                && !rings[*i].is_empty()
                && airs.iter().any(|other| {
                    other.place != one.place
                        && other.class == Class::Room
                        && one.solid.min[1] > other.solid.min[1] + 1.0
                        && over(one.solid, other.solid)
                })
        })
        .collect()
}

fn edges_once(rings: &[&Ring]) -> Vec<[Flat2; 2]> {
    let key = |a: &Flat2, b: &Flat2| {
        let mut key = [a, b].map(|p| p.map(|v| (v * 4.0).round() as i64));
        key.sort_unstable();
        key
    };
    let mut count = std::collections::HashMap::new();
    let all = || {
        rings
            .iter()
            .flat_map(|r| (0..r.len()).map(|i| [r[i], r[(i + 1) % r.len()]]))
    };
    for [a, b] in all() {
        *count.entry(key(&a, &b)).or_insert(0) += 1;
    }
    all().filter(|[a, b]| count[&key(a, b)] == 1).collect()
}

impl Filled {
    pub fn new(gl: &Rc<Gl>) -> Result<Filled, String> {
        Ok(Filled {
            layers: [Layer::new(gl)?, Layer::new(gl)?, Layer::new(gl)?],
            floor: Mesh::lines(gl)?,
            key: None,
        })
    }

    fn layer(&self, kind: Kind) -> &Layer {
        &self.layers[(kind as usize).saturating_sub(1)]
    }

    pub fn ground(&self, view: &Flat, tag: Area) -> Ground {
        let corners = [
            [tag.x, tag.y],
            [tag.x + tag.w, tag.y],
            [tag.x + tag.w, tag.y + tag.h],
            [tag.x, tag.y + tag.h],
        ];
        let (a, b, _) = view.kind.axes();
        let corners = corners.map(|c| {
            let p = view.to_map(c);
            [p[a], p[b]]
        });
        let ring = hull(corners.to_vec());
        if ring.is_empty() {
            return Ground::Both;
        }
        let box_ = Hole::new(&ring);
        let layer = self.layer(view.kind);
        if layer.masses.iter().any(|m| m.meets(&box_)) {
            return Ground::Both;
        }
        let (mut touched, mut inside) = (false, [false; 4]);
        for hole in layer.holes.iter().filter(|h| h.meets(&box_)) {
            touched = true;
            for (inside, corner) in inside.iter_mut().zip(corners) {
                *inside |= holds(&hole.ring, corner);
            }
        }
        match (touched, inside.iter().all(|i| *i)) {
            (false, _) => Ground::Rock,
            (true, true) => Ground::Room,
            (true, false) => Ground::Both,
        }
    }

    fn update(&mut self, look: &Look, desk: &Desk, shown: &Shown, around: Option<Limits>) {
        let shape = &desk.live.shape;
        let free = desk.doc.chosen().is_empty() && !desk.doc.is_sketch();
        let stands = free
            .then(|| super::room_at(shape, desk.space.at))
            .flatten()
            .map(|b| b.place);
        let key = Key {
            shape: shape.version,
            sketched: desk.live.sketched(),
            picks: desk.doc.picks(),
            shown: *shown,
            stands,
            theme: look.theme,
        };
        if self.key.as_ref() == Some(&key) {
            return;
        }
        self.key = Some(key);
        let sketch = &desk.live.sketch;
        let without: HashSet<Place> = sketch
            .iter()
            .filter(|b| !b.fill.is_empty())
            .map(|b| b.place)
            .collect();
        let all = pieces(shape, shown, &without);
        let middle = middle(desk, shape, around);
        let closed = shut(desk);
        let stands = |b: &&Body| matches!(b.class, Class::Enemy | Class::Item);
        let feet: Vec<[f64; 3]> = shape.bodies.iter().filter(stands).map(Body::foot).collect();
        for kind in [Kind::Top, Kind::Front, Kind::Side] {
            let cut = middle.filter(|_| kind != Kind::Top).map(|m| m[deep(kind)]);
            let layer = &mut self.layers[kind as usize - 1];
            draw(layer, look, kind, cut, &all, sketch, (&closed, &feet));
        }
    }
}

pub fn shut(desk: &Desk) -> Vec<Place> {
    let held = |p: &Place| desk.doc.is_sketch() && desk.doc.touched().contains(p);
    let closed = desk.live.shape.closed.iter().copied();
    closed.filter(|p| !held(p)).collect()
}

fn middle(desk: &Desk, shape: &Shape, around: Option<Limits>) -> Option<[f64; 3]> {
    let chosen = |b: &&Body| desk.doc.is_chosen(&b.place);
    let bodies = shape.bodies.iter().filter(chosen);
    let own = super::around(bodies).or_else(|| super::around(desk.live.sketch.iter()));
    let (min, max) = own.or(around)?;
    Some([0, 1, 2].map(|i| f64::midpoint(min[i], max[i])))
}

fn draw(
    layer: &mut Layer,
    look: &Look,
    kind: Kind,
    cut: Option<f64>,
    all: &[Piece],
    sketch: &[Body],
    (closed, feet): (&[Place], &[[f64; 3]]),
) {
    let plan = &look.plan;
    let paper = Paper { kind };
    let ring_of = |piece: &Piece| match cut {
        Some(at) => sliced(piece.solid, kind, at),
        None => seen(piece.solid, kind),
    };
    let airs: Vec<&Piece> = all.iter().filter(|p| p.air).collect();
    let rings: Vec<Ring> = airs.iter().map(|p| ring_of(p)).collect();
    let (mut walls, mut rooms, mut shut, mut far) = (vec![], vec![], vec![], vec![]);
    let mut holes = vec![];
    let pale = thin(plan.out_name, 72);
    for (piece, ring) in airs.iter().zip(&rings) {
        if ring.is_empty() {
            paper.outline(&mut far, &seen(piece.solid, kind), 0.0, pale);
            continue;
        }
        if closed.contains(&piece.place) {
            paper.outline(&mut walls, ring, 1.0, plan.out_name);
            paper.fill(&mut shut, ring, 1.0, plan.shut);
            continue;
        }
        holes.push(Hole::new(ring));
        paper.outline(&mut walls, ring, 1.0, plan.wall);
        let ground = if piece.glass { plan.step } else { plan.room };
        paper.fill(&mut rooms, ring, 1.0, ground);
    }
    for body in sketch.iter().filter(|b| b.class == Class::Room) {
        let (a, b, _) = kind.axes();
        for part in &body.fill {
            let ring = hull(part.map(|p| [f64::from(p[a]), f64::from(p[b])]).to_vec());
            if !ring.is_empty() {
                holes.push(Hole::new(&ring));
                paper.fill(&mut rooms, &ring, 1.0, plan.room);
            }
        }
    }
    let mut ledge = vec![];
    if kind == Kind::Top {
        let mut own: Vec<(Place, Vec<&Ring>)> = vec![];
        for i in ledges(&airs, &rings) {
            match own.iter_mut().find(|o| o.0 == airs[i].place) {
                Some(some) => some.1.push(&rings[i]),
                None => own.push((airs[i].place, vec![&rings[i]])),
            }
        }
        for (_, rings) in own {
            for [p, q] in edges_once(&rings) {
                ledge.push(Line {
                    from: paper.at(p, 1.5),
                    to: paper.at(q, 1.5),
                    tint: thin(plan.edge, 180),
                });
            }
        }
    }
    let mut hard: Vec<&Piece> = all.iter().filter(|p| !p.air).collect();
    hard.sort_by(|a, b| a.solid.max[1].total_cmp(&b.solid.max[1]));
    let (mut faces, mut edges, mut hangs, mut ways) = (vec![], vec![], vec![], vec![]);
    let mut masses = vec![];
    for (i, piece) in hard.iter().enumerate() {
        let order = i as f32 + 2.0;
        let solid = piece.solid;
        if piece.place.list == "doors" && solid.stuff == Stuff::Mover {
            continue;
        }
        if piece.class == Class::Door && piece.place.list == "movers" {
            paper.outline(&mut ways, &seen(solid, kind), order, hue::DOOR);
            continue;
        }
        let ring = ring_of(piece);
        if ring.is_empty() {
            paper.outline(&mut edges, &seen(solid, kind), 1.5, thin(plan.edge, 72));
            continue;
        }
        if kind != Kind::Top {
            masses.push(Hole::new(&ring));
            paper.fill(&mut faces, &ring, order, plan.rock);
            paper.outline(&mut edges, &ring, order + 0.5, plan.wall);
            continue;
        }
        let Some(floor) = floor(&airs, solid) else {
            paper.outline(&mut hangs, &ring, order, thin(plan.out_name, 150));
            continue;
        };
        let (up, high) = (solid.min[1] - floor, solid.max[1] - floor);
        if up > HANGS {
            paper.outline(&mut hangs, &ring, order, thin(plan.edge, 150));
        } else if high >= TALL && !is_step(piece.place.list) && !walked(solid, &hard, feet) {
            masses.push(Hole::new(&ring));
            paper.fill(&mut faces, &ring, order, plan.rock);
            paper.outline(&mut edges, &ring, order + 0.5, plan.wall);
        } else {
            let part = (high / TALL).clamp(0.25, 1.0) as f32;
            paper.fill(&mut faces, &ring, order, mix(plan.room, plan.step, part));
            paper.outline(&mut edges, &ring, order + 0.5, plan.edge);
        }
    }
    layer.most = hard.len() as f32 + 3.0;
    layer.walls.set_lines(&walls);
    layer.rooms.set_faces(&rooms);
    layer.shut.set_faces(&shut);
    layer.ledges.set_lines(&ledge);
    layer.solids.set_faces(&faces);
    layer.edges.set_lines(&edges);
    layer.hangs.set_lines(&hangs);
    layer.ways.set_lines(&ways);
    layer.far.set_lines(&far);
    (layer.holes, layer.masses) = (holes, masses);
}

pub fn show(
    ui: &mut Ui,
    view: &Flat,
    desk: &mut Desk,
    shown: &Shown,
    kept: &mut Option<Filled>,
) -> bool {
    let look = ui.look();
    let Some(port) = view.port else {
        return false;
    };
    if kept.is_none() {
        *kept = Filled::new(&ui.gl).ok();
    }
    let Some(filled) = kept else {
        return false;
    };
    let around = desk.wire.as_ref().and_then(|w| w.around);
    filled.update(&look, desk, shown, around);
    let plain = view.place.grid(view.kind, view.area);
    let grid = desk.grid.on;
    if grid {
        let lines = |tints| {
            flat::grid_lines(
                &view.place,
                view.kind,
                view.area,
                desk.grid.size,
                tints,
                None,
            )
        };
        filled.floor.set_lines(&lines(look.plan.grid));
        ui.stage.lines(&port, &plain, &filled.floor, &PEN);
        filled.floor.set_lines(&lines(look.plan.floor_grid));
    }
    let layer = filled.layer(view.kind);
    let mut sheets: Grid = plain;
    sheets[deep(view.kind) * 4 + 2] = -1.0 / layer.most;
    let stage = &ui.stage;
    let faces = |mesh: &Mesh| stage.faces(&sheets, mesh, 0..mesh.count, None, [255; 4]);
    let thick = |wide: f32| Pen { wide, ..PEN };
    stage.lines(&port, &plain, &layer.far, &PEN);
    stage.lines(&port, &plain, &layer.walls, &thick(3.0));
    stage.depth(true);
    faces(&layer.rooms);
    if grid {
        unsafe { ui.gl.depth_func(glow::GREATER) };
        stage.lines(&port, &plain, &filled.floor, &PEN);
        stage.depth(true);
    }
    faces(&layer.shut);
    stage.lines(&port, &sheets, &layer.ledges, &PEN);
    faces(&layer.solids);
    stage.lines(&port, &sheets, &layer.edges, &PEN);
    stage.depth(false);
    stage.lines(&port, &plain, &layer.hangs, &flat::DASHED);
    stage.lines(&port, &plain, &layer.ways, &thick(2.0));
    doors(ui, view, desk, shown, around);
    things(ui, view, desk, shown, around);
    if let Some(wire) = &desk.wire {
        let lag = moved(&plain, desk.live.lag(&desk.doc));
        let dark = Pen {
            tint: [0, 0, 0, 255],
            ..thick(5.0)
        };
        if look.theme == Theme::Above {
            ui.stage.lines(&port, &lag, &wire.chosen, &dark);
        }
        ui.stage.lines(&port, &lag, &wire.chosen, &thick(2.0));
    }
    true
}

fn least(box_: Area, side: f32) -> Area {
    let [x, y] = box_.middle();
    let (w, h) = (box_.w.max(side).round(), box_.h.max(side).round());
    area((x - w / 2.0).round(), (y - h / 2.0).round(), w, h)
}

fn doors(ui: &mut Ui, view: &Flat, desk: &Desk, shown: &Shown, around: Option<Limits>) {
    if !shown.doors {
        return;
    }
    let shape = &desk.live.shape;
    let mut all: Vec<(Place, Limits)> = vec![];
    for solid in &shape.geometry.solids {
        let place = whole(solid.place);
        if place.list != "doors" || solid.stuff != Stuff::Mover {
            continue;
        }
        match all.iter_mut().find(|a| a.0 == place) {
            Some((_, (min, max))) => {
                for i in 0..3 {
                    min[i] = min[i].min(solid.min[i]);
                    max[i] = max[i].max(solid.max[i]);
                }
            }
            None => all.push((place, (solid.min, solid.max))),
        }
    }
    for (place, (min, max)) in all {
        let Some(body) = shape.body(&place) else {
            continue;
        };
        if !is_near(around, view.kind, body) {
            continue;
        }
        let tint = key_of(&shape.plan, &place).map_or(hue::DOOR, |key| hue::KEYS[key]);
        let box_ = view.box_of(min, max);
        if view.kind == Kind::Top || box_.w.min(box_.h) * 4.0 < box_.w.max(box_.h) {
            ui.paint.fill(least(box_, BAR), tint);
        } else {
            ui.paint.fill(box_, mix(ui.look().plan.room, tint, 0.3));
            ui.paint.ring(box_, 1.5, tint);
        }
    }
}

fn own_light(desk: &Desk, place: &Place) -> Tint {
    let row = desk.doc.row(place);
    let own = row.and_then(|row| rows::numbers::<3>(row.get("color")));
    own.map_or(hue::LIGHT, |rgb| {
        let [r, g, b] = rgb.map(|v| (v * 255.0).round() as u8);
        [r, g, b, 255]
    })
}

pub fn disc(ui: &mut Ui, at: [f32; 2], r: f32, tint: Tint) {
    let turn = std::f32::consts::TAU / 20.0;
    let ring: Vec<[f32; 2]> = (0..20)
        .map(|i| (i as f32 * turn).sin_cos())
        .map(|(s, c)| [at[0] + c * r, at[1] + s * r])
        .collect();
    ui.paint.shape(&ring, tint);
}

fn person(ui: &mut Ui, at: [f32; 2], way: [f32; 2]) {
    let long = way[0].hypot(way[1]).max(1e-6);
    let (c, s) = (way[0] / long, way[1] / long);
    let turn = |x: f32, y: f32| [at[0] + x * c - y * s, at[1] + x * s + y * c];
    for (grow, tint) in [(1.5, [0, 0, 0, 255]), (0.0, [255; 4])] {
        disc(ui, at, 6.0 + grow, tint);
        let g = grow;
        let tip = [
            turn(4.0 - g, -7.0 - g * 1.6),
            turn(15.0 + g * 2.0, 0.0),
            turn(4.0 - g, 7.0 + g * 1.6),
        ];
        ui.paint.shape(&tip, tint);
    }
}

fn things(ui: &mut Ui, view: &Flat, desk: &Desk, shown: &Shown, around: Option<Limits>) {
    let plan = ui.look().plan;
    let shape = &desk.live.shape;
    let sketch = &desk.live.sketch;
    let lag = desk.live.lag(&desk.doc);
    let still = |b: &&Body| !sketch.iter().any(|s| s.place == b.place);
    let bodies = shape.bodies.iter().filter(still).chain(sketch);
    let (a, b, down) = view.kind.axes();
    let mut last = vec![];
    ui.paint.clip(view.area);
    for body in bodies {
        let mine = match body.class {
            Class::Enemy | Class::Item | Class::Light => true,
            Class::Door => matches!(body.place.list, "actors" | "exit"),
            Class::Block => body.place.list == "actors",
            Class::Trigger => true,
            Class::Room => false,
        };
        if !mine || !shown.has(body.class) || !is_near(around, view.kind, body) {
            continue;
        }
        let on = desk.doc.is_chosen(&body.place);
        let by = if on { lag } else { [0.0; 3] };
        let box_ = view.box_of(
            [0, 1, 2].map(|i| body.min[i] + by[i]),
            [0, 1, 2].map(|i| body.max[i] + by[i]),
        );
        let seen = box_.cross(&view.area.shrink(-20.0));
        if seen.w <= 0.0 && seen.h <= 0.0 {
            continue;
        }
        let way = body.stand.as_ref().map(|s| {
            let front = s.front;
            [front[a] as f32, (front[b] * down) as f32]
        });
        let [x, y] = box_.middle();
        match body.class {
            Class::Light => {
                let tint = own_light(desk, &body.place);
                let r = if on { 5.0 } else { 3.5 };
                let four = |r: f32| [[x - r, y], [x, y - r], [x + r, y], [x, y + r]];
                ui.paint.shape(&four(r + 1.0), plan.room);
                ui.paint.shape(&four(r), tint);
            }
            Class::Item if body.place.list == "start" => last.push(([x, y], way)),
            Class::Trigger => {
                for [from, to] in &body.lines {
                    let [p, q] = [from, to].map(|p| {
                        let p = [0, 1, 2].map(|i| f64::from(p[i]) + by[i]);
                        view.to_view(p).map(|v| v.round() + 0.5)
                    });
                    ui.paint.line(p, q, 1.0, hue::TRIGGER);
                }
            }
            class => {
                let key = key_of(&shape.plan, &body.place);
                let tint = match (class, key) {
                    (_, Some(key)) => hue::KEYS[key],
                    (Class::Enemy, _) => hue::ENEMY,
                    (Class::Item, _) => hue::ITEM,
                    (Class::Block, _) => plan.edge,
                    _ => hue::DOOR,
                };
                let box_ = least(box_, LEAST);
                let turned = |w: &[f32; 2]| class != Class::Item && w[0].hypot(w[1]) > 0.2;
                if let Some(way) = way.filter(turned) {
                    let long = box_.w.max(box_.h) / 2.0 + 5.0;
                    let to = [x + way[0] * long, y + way[1] * long];
                    ui.paint.line([x, y], to, 2.0, tint);
                }
                if class == Class::Enemy || body.place.list == "exit" {
                    ui.paint.fill(box_, tint);
                } else {
                    ui.paint.fill(box_, mix(plan.room, tint, 0.3));
                    ui.paint.ring(box_, 1.5, tint);
                }
                if on {
                    ui.paint.ring(box_.shrink(-4.0), 4.0, [0, 0, 0, 255]);
                    ui.paint.ring(box_.shrink(-3.0), 2.0, hue::CHOSEN);
                }
            }
        }
    }
    for (at, way) in last {
        let way = way.filter(|w| w[0].hypot(w[1]) > 0.2);
        person(ui, at, way.unwrap_or([0.0, -1.0]));
    }
    ui.paint.unclip();
}

pub fn picture(ui: &mut Ui, room: Area, seen: &Seen) -> bool {
    let plan = ui.look().plan;
    let long = |i: usize| (seen.max[i] - seen.min[i]).max(1.0);
    let zoom = (f64::from(room.w - 4.0) / long(0)).min(f64::from(room.h - 4.0) / long(2));
    let place = flat::Place {
        at: [0, 1, 2].map(|i| f64::midpoint(seen.min[i], seen.max[i])),
        zoom,
    };
    let at = |p: [f64; 3]| place.to_view(Kind::Top, room, p);
    let spot = |p: &[f32; 3]| at(p.map(f64::from));
    ui.paint.clip(room);
    for [a, b] in &seen.lines {
        ui.paint.line(spot(a), spot(b), 2.0, plan.wall);
    }
    let fills = seen.fill.iter().chain(&seen.ways);
    for [a, b, c] in fills {
        ui.paint.shape(&[spot(a), spot(b), spot(c)], plan.room);
    }
    for [min, max] in &seen.doors {
        let (a, b) = (at(*min), at(*max));
        let box_ = area(a[0], a[1], b[0] - a[0], b[1] - a[1]);
        ui.paint.fill(least(box_, 2.0), hue::DOOR);
    }
    let marks = (seen.enemies.iter().map(|p| (*p, hue::ENEMY)))
        .chain(seen.start.iter().map(|p| (*p, [255; 4])))
        .chain(seen.exit.iter().map(|e| (e.0, hue::DOOR)));
    let size = (zoom * 64.0).round().clamp(3.0, 12.0) as f32;
    let half = (size / 2.0).floor();
    for (p, tint) in marks {
        let [x, y] = at(p).map(f32::round);
        ui.paint.fill(area(x - half, y - half, size, size), tint);
    }
    ui.paint.unclip();
    true
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn solid(min: [f64; 3], max: [f64; 3]) -> Solid {
        let p = |i: usize| [0, 1, 2].map(|k| if i >> k & 1 == 0 { min[k] } else { max[k] });
        let sides: [[usize; 4]; 6] = [
            [0, 4, 6, 2],
            [1, 3, 7, 5],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 2, 3, 1],
            [4, 5, 7, 6],
        ];
        Solid {
            place: Place::row("rooms", 0),
            stuff: Stuff::Air,
            min,
            max,
            faces: sides.map(|s| s.map(p).to_vec()).to_vec(),
        }
    }

    #[test]
    fn a_box_is_a_square_from_above_and_where_it_is_cut() {
        let one = solid([0.0, 0.0, 0.0], [512.0, 256.0, 128.0]);
        let ring = seen(&one, Kind::Top);
        assert_eq!(ring.len(), 4);
        assert!(holds(&ring, [256.0, 64.0]) && !holds(&ring, [256.0, 129.0]));
        let cut = sliced(&one, Kind::Front, 64.0);
        assert_eq!(cut.len(), 4);
        assert!(holds(&cut, [500.0, 250.0]) && !holds(&cut, [500.0, 257.0]));
        assert!(
            sliced(&one, Kind::Front, 128.0).is_empty(),
            "it only touches"
        );
        assert!(sliced(&one, Kind::Side, 600.0).is_empty());
    }

    #[test]
    fn a_name_beside_a_slanted_wall_is_not_in_the_room() {
        let ring = hull(vec![[0.0, 0.0], [100.0, 0.0], [0.0, 100.0], [50.0, 50.0]]);
        assert_eq!(ring.len(), 3, "a point on a side is no corner");
        let tag =
            |x: f64, y: f64| hull(vec![[x, y], [x + 9.0, y], [x + 9.0, y + 9.0], [x, y + 9.0]]);
        assert!(meets(&ring, &tag(10.0, 10.0)) && meets(&ring, &tag(45.0, 45.0)));
        assert!(!meets(&ring, &tag(60.0, 60.0)), "only the boxes meet");
        assert!(hull(vec![[0.0, 0.0], [5.0, 5.0], [9.0, 9.0]]).is_empty());
    }

    #[test]
    fn one_climbs_on_a_block_with_stairs() {
        let mut stair = solid([0.0, 0.0, 128.0], [256.0, 250.0, 192.0]);
        stair.place = Place::row("stairs", 0);
        let top = solid([0.0, 0.0, 0.0], [512.0, 256.0, 128.0]);
        let piece = Piece {
            solid: &stair,
            place: stair.place,
            class: Class::Block,
            air: false,
            glass: false,
        };
        assert!(walked(&top, &[&piece], &[]) && !walked(&top, &[], &[]));
        assert!(walked(&top, &[], &[[40.0, 256.0, 40.0]]));
        assert!(!walked(&top, &[], &[[40.0, 0.0, 40.0]]));
    }
}
