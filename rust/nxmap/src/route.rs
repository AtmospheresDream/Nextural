use crate::field::{Field, length, placed_box, placed_triangles, turned};
use crate::map::{Map, Vec3, Zone};
use crate::measure::Space;
use crate::progress::{self, KEYS};
use crate::track::Pace;
use crate::vector::{dot, sub};
use crate::walk::{
    CELL, CROUCH, EYE, JUMP, KNEE, LEAP, NONE, RADIUS, SPRINT, STAND, STEP, USE, WAYS, Walk, fixed,
    platform, swimming, takes,
};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet};
use std::f32::consts::FRAC_1_SQRT_2;

const CLIMB: f32 = 90.0;
const LEAP_COST: f32 = 400.0;
const BREAK_COST: f32 = 600.0;
const EDGE_COST: f32 = 3.0;
const SHOULDER: f32 = 28.0;
const PERCHED: f32 = 60.0;
const GOALS_MAX: usize = 64;
const HURT_COST: f32 = 10.0;
const DIVE_COST: f32 = 5_000.0;
const ELBOW: f32 = 48.0;
const BANNED: f32 = 100.0;
const MISSED: f32 = 250.0;
const BESIDE: f32 = 56.0;
const TIGHT_MAX: usize = 40;
const LOW_COST: f32 = 600.0;
const INTO_SHAFT: f32 = 420.0;
const SHUNNED: f32 = 8_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Foot,
    Leap,
    Sprint,
    Lift(usize),
    Break(usize),
    Ladder,
    Water,
    Teleport,
    Throw,
    Shaft(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hop {
    pub at: Vec3,
    pub by: By,
    pub node: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Need {
    Force,
    Key(String),
    Tag(i64),
    Power(String),
    Never,
}

pub struct Barrier {
    pub zone: usize,
    pub need: Need,
    pub at: Vec3,
    pub min: Vec3,
    pub max: Vec3,
    nodes: Vec<usize>,
    left: Vec<usize>,
}

struct Carrier {
    by: By,
    boards: Vec<usize>,
    exits: Vec<usize>,
}

struct Link {
    to: u32,
    cost: f32,
    by: By,
}

pub struct Routes<'a> {
    map: &'a Map,
    pub(crate) walk: Walk,
    space: Space,
    pub(crate) solids: Field,
    pub barriers: Vec<Barrier>,
    shut: HashMap<usize, Vec<usize>>,
    carriers: Vec<Carrier>,
    boards: HashMap<usize, Vec<usize>>,
    links: Vec<Option<Vec<Link>>>,
    edge: Vec<Option<bool>>,
    floors: BTreeMap<usize, f32>,
    taken: HashSet<usize>,
    hurts: HashSet<usize>,
    pace: Option<Pace>,
    banned: Vec<(Vec3, Vec3, f32)>,
    missed: Vec<Vec3>,
    tight: Vec<(Vec3, Vec3, f32)>,
    shunned: HashSet<usize>,
    closed: HashSet<usize>,
}

pub fn senders(map: &Map, tag: i64) -> impl Iterator<Item = usize> {
    let sends = move |z: &Zone| tag != 0 && z.sends == tag;
    (0..map.zones.len()).filter(move |&i| map.zones.get(i).is_some_and(sends))
}

pub fn feeders<'a>(map: &'a Map, field: &'a str) -> impl Iterator<Item = usize> + 'a {
    let tag = map
        .zones_of("mover")
        .find(|z| z.kind == "energydoor" && z.name == field)
        .map_or(0, |z| z.tag);
    let zones = map.zones.iter().enumerate();
    let feeds = move |z: &Zone| {
        let power = if tag == 0 {
            z.kind == "xgen"
        } else {
            z.sends == tag
        };
        power || progress::linked_switch(z, field)
    };
    zones.filter(move |(_, z)| feeds(z)).map(|(i, _)| i)
}

fn need(map: &Map, zone: &Zone) -> Option<Need> {
    match progress::need(zone) {
        Some(progress::Need::Key(color)) => Some(Need::Key(KEYS[color].2.to_owned())),
        Some(progress::Need::Tag(_)) if progress::has_switch(map, zone) => {
            Some(Need::Power(zone.name.clone()))
        }
        Some(progress::Need::Tag(tag)) => Some(Need::Tag(tag)),
        Some(progress::Need::Power) => Some(Need::Power(zone.name.clone())),
        Some(progress::Need::Never) => Some(Need::Never),
        None => matches!(zone.kind.as_str(), "glass" | "explowall" | "deco").then_some(Need::Force),
    }
}

impl<'a> Routes<'a> {
    pub fn new(map: &'a Map) -> Self {
        let mut walk = Walk::opened(map);
        let space = Space::new(&walk);
        let floors = walk.float(map);
        let mut triangles = Vec::new();
        let mut barriers = Vec::new();
        for (i, zone) in map.zones.iter().enumerate() {
            let Some(mover) = (zone.spec == "mover")
                .then(|| map.mover(&zone.name))
                .flatten()
            else {
                continue;
            };
            if fixed(zone) {
                placed_triangles(&mover.mesh, zone.at, zone.turn, &mut triangles);
            }
            let bars = zone.kind == "maskmover" && !zone.link.is_empty();
            let frame = map.zones_of("mover").find(|z| bars && z.name == zone.link);
            if let Some(need) = need(map, frame.unwrap_or(zone)) {
                let (min, max) = placed_box(&mover.mesh, zone.at, zone.turn);
                let mut nodes = walk.near(
                    [min[0] - 16.0, min[1] - STAND, min[2] - 16.0],
                    [max[0] + 16.0, max[1] - STEP, max[2] + 16.0],
                );
                let mut left = Vec::new();
                if platform(&zone.kind) && matches!(need, Need::Tag(_)) {
                    let begun = aboard(&walk, min, max);
                    let ends = walk.later.iter().filter(|l| *l.1 == i);
                    let ends: Vec<usize> = ends.map(|l| *l.0).collect();
                    nodes.extend(begun.iter().chain(&ends));
                    if !ends.is_empty() {
                        left = begun;
                    }
                }
                barriers.push(Barrier {
                    zone: i,
                    need,
                    at: [0, 1, 2].map(|a| (min[a] + max[a]) / 2.0),
                    min,
                    max,
                    nodes,
                    left,
                });
            }
        }
        let mut shut: HashMap<usize, Vec<usize>> = HashMap::new();
        for (b, barrier) in barriers.iter().enumerate() {
            for &node in &barrier.nodes {
                shut.entry(node).or_default().push(b);
            }
        }
        let carriers = carriers(map, &walk);
        let mut boards: HashMap<usize, Vec<usize>> = HashMap::new();
        for (c, carrier) in carriers.iter().enumerate() {
            for &node in &carrier.boards {
                boards.entry(node).or_default().push(c);
            }
        }
        let mut edge = vec![None; walk.nodes.len()];
        let (mut taken, mut hurts) = (HashSet::new(), HashSet::new());
        for zone in map.zones_of("zone") {
            let set = match zone.kind.as_str() {
                "nuke" | "lava" => &mut hurts,
                _ if takes(zone) && !landings(map, &walk, zone).is_empty() => &mut taken,
                _ => continue,
            };
            let grown = |side: f32| {
                walk.near(
                    [zone.min[0] - side, zone.min[1] - STAND, zone.min[2] - side],
                    [zone.max[0] + side, zone.max[1], zone.max[2] + side],
                )
            };
            set.extend(grown(0.0));
            grown(ELBOW).iter().for_each(|&i| edge[i] = Some(true));
        }
        for zone in map.zones_of("mover").filter(|z| swings(&z.kind)) {
            let Some(mover) = map.mover(&zone.name) else {
                continue;
            };
            for side in [1.0, -1.0] {
                let [x, y, z, w] = zone.turn.map(|v| v * FRAC_1_SQRT_2);
                let turn = [x + side * z, y + side * w, z - side * x, w - side * y];
                let (min, max) = placed_box(&mover.mesh, zone.at, turn);
                let leaf = walk.near(
                    [min[0] - RADIUS, min[1] - STAND, min[2] - RADIUS],
                    [max[0] + RADIUS, max[1] - STEP, max[2] + RADIUS],
                );
                leaf.into_iter().for_each(|i| edge[i] = Some(true));
            }
        }
        let count = walk.nodes.len();
        Self {
            map,
            solids: Field::sorted(triangles, map.mesh.min, map.mesh.max),
            walk,
            space,
            barriers,
            shut,
            carriers,
            boards,
            links: (0..count).map(|_| None).collect(),
            edge,
            floors,
            taken,
            hurts,
            pace: None,
            banned: Vec::new(),
            missed: Vec::new(),
            tight: Vec::new(),
            shunned: HashSet::new(),
            closed: HashSet::new(),
        }
    }

    pub fn shun(&mut self) {
        let secrets = self.map.zones.iter().filter(|z| z.is("zone", "secret"));
        let beside = |z: &Zone| {
            self.walk.near(
                [z.min[0] - BESIDE, z.min[1] - STAND, z.min[2] - BESIDE],
                [z.max[0] + BESIDE, z.max[1], z.max[2] + BESIDE],
            )
        };
        self.shunned = secrets.flat_map(beside).collect();
    }

    pub fn hurry(&mut self, pace: Option<Pace>) {
        if self.pace != pace {
            self.pace = pace;
            self.links.iter_mut().for_each(|l| *l = None);
        }
        if self.pace.is_some() && !self.carriers.iter().any(|c| matches!(c.by, By::Shaft(_))) {
            for carrier in self.shafts() {
                for &node in &carrier.boards {
                    self.boards
                        .entry(node)
                        .or_default()
                        .push(self.carriers.len());
                }
                self.carriers.push(carrier);
            }
        }
    }

    fn shafts(&self) -> Vec<Carrier> {
        let all = self.map.zones.iter().enumerate();
        let all = all.filter(|(_, z)| z.kind == "boxmover" && z.number("exarg") == 1.0);
        all.filter_map(|(i, zone)| {
            let mover = self.map.mover(&zone.name)?;
            let (min, max) = placed_box(&mover.mesh, zone.at, zone.turn);
            let near = |side: f32, low: f32, high: f32| {
                self.walk.near(
                    [min[0] - side, low, min[2] - side],
                    [max[0] + side, high, max[2] + side],
                )
            };
            let mut boards = near(INTO_SHAFT, min[1] - STEP, max[1] - STAND);
            boards.retain(|&n| {
                let at = self.walk.at(n);
                let to = [0, 2].map(|a| at[a].clamp(min[a], max[a]));
                let head = [at[0], at[1] + JUMP, at[2]];
                let far = (to[0] - at[0]).hypot(to[1] - at[2]);
                let clear = self.walk.field.ray(head, [to[0], head[1], to[1]]).is_none();
                far <= INTO_SHAFT && clear && !self.taken.contains(&n)
            });
            let mut exits = near(RADIUS * 4.0, min[1] + STAND * 2.0, max[1] + JUMP);
            exits.retain(|n| !self.taken.contains(n));
            let middle = [0, 2].map(|a| (min[a] + max[a]) / 2.0);
            let jumps = |n: &usize| {
                let at = self.walk.at(*n);
                let edge = [0, 2].map(|a| at[a].clamp(min[a], max[a]));
                let long = (middle[0] - edge[0]).hypot(middle[1] - edge[1]).max(1.0);
                let deep = (90.0 / long).min(1.0);
                let into = [0, 1].map(|a| edge[a] + (middle[a] - edge[a]) * deep);
                self.arc(at, [into[0], at[1], into[1]])
            };
            if boards.iter().any(jumps) {
                boards.retain(jumps);
            }
            Some(Carrier {
                by: By::Shaft(i),
                boards,
                exits,
            })
        })
        .collect()
    }

    pub fn ban(&mut self, from: Vec3, to: Vec3) {
        let near = self
            .banned
            .iter()
            .filter(|b| length(sub(b.0, from)) < 500.0);
        let wide = BANNED * (1 + near.count()) as f32;
        self.banned.push((from, to, wide));
        self.unlink(from, wide);
    }

    pub fn miss(&mut self, landing: Vec3) {
        self.missed.push(landing);
        self.links.iter_mut().for_each(|l| *l = None);
    }

    fn is_missed(&self, at: Vec3) -> bool {
        self.missed.iter().any(|p| length(sub(*p, at)) < MISSED)
    }

    fn unlink(&mut self, from: Vec3, wide: f32) {
        for node in self
            .walk
            .near(from.map(|v| v - wide), from.map(|v| v + wide))
        {
            self.links[node] = None;
        }
    }

    pub fn forgive(&mut self) {
        if !std::mem::take(&mut self.missed).is_empty() {
            self.links.iter_mut().for_each(|l| *l = None);
        }
        let all = std::mem::take(&mut self.banned);
        for (from, _, wide) in all.into_iter().chain(std::mem::take(&mut self.tight)) {
            self.unlink(from, wide);
        }
    }

    pub fn close(&mut self, near: Vec3) -> bool {
        let map = self.map;
        for zone in map.zones_of("mover").filter(|z| z.kind == "energydoor") {
            let Some(mover) = map.mover(&zone.name) else {
                continue;
            };
            let (min, max) = placed_box(&mover.mesh, zone.at, zone.turn);
            if (0..3).all(|a| (min[a] - 140.0..=max[a] + 140.0).contains(&near[a])) {
                self.closed.extend(self.walk.near(
                    [min[0] - 16.0, min[1] - STAND, min[2] - 16.0],
                    [max[0] + 16.0, max[1], max[2] + 16.0],
                ));
                return true;
            }
        }
        false
    }

    pub fn reopen(&mut self) {
        self.closed.clear();
    }

    pub(crate) fn left_out(&self, node: usize) -> bool {
        self.shut.contains_key(&node) || self.shunned.contains(&node)
    }

    pub fn at(&self, node: usize) -> Vec3 {
        self.walk.at(node)
    }

    pub fn standing(&self, feet: Vec3) -> Option<usize> {
        let gap = |i: usize| {
            let to = sub(self.walk.at(i), feet);
            to[0].hypot(to[2]) + 2.0 * to[1].abs()
        };
        self.walk
            .near(feet.map(|v| v - 160.0), feet.map(|v| v + 160.0))
            .into_iter()
            .min_by(|&a, &b| gap(a).total_cmp(&gap(b)))
    }

    pub fn stands(&self, feet: Vec3) -> Option<usize> {
        let near = |all: Vec<usize>| {
            let far = |i: usize| {
                let to = sub(self.walk.at(i), feet);
                to[0].hypot(to[2]) + 2.0 * to[1].abs()
            };
            all.into_iter().min_by(|&a, &b| far(a).total_cmp(&far(b)))
        };
        let under = |zone: usize| {
            let (nearest, _) = self.nearest_part(zone, feet);
            let top = self.lift(zone, feet[1]).map(|l| l.1);
            (nearest[0] - feet[0]).hypot(nearest[2] - feet[2]) < RADIUS
                && top.is_some_and(|top| (top - feet[1]).abs() < CELL)
        };
        let carried = self.carriers.iter().filter(|c| match c.by {
            By::Lift(zone) => under(zone),
            _ => false,
        });
        let ashore: Vec<usize> = carried
            .flat_map(|c| c.boards.iter().chain(&c.exits).copied())
            .filter(|&i| (self.walk.at(i)[1] - feet[1]).abs() <= STEP)
            .collect();
        let eye = [feet[0], feet[1] + EYE, feet[2]];
        let mut seen = self
            .walk
            .near(feet.map(|v| v - 160.0), feet.map(|v| v + 160.0));
        seen.retain(|&i| {
            let at = self.walk.at(i);
            let open = self.walk.field.ray(eye, [at[0], at[1] + EYE, at[2]]);
            open.is_none()
        });
        near(ashore)
            .or_else(|| near(seen))
            .or_else(|| self.standing(feet))
    }

    fn bounds(&self, zone: usize) -> (Vec3, Vec3) {
        let zone = &self.map.zones[zone];
        if zone.spec == "mover"
            && let Some(mover) = self.map.mover(&zone.name)
            && !mover.mesh.vertices.is_empty()
        {
            return placed_box(&mover.mesh, zone.at, zone.turn);
        }
        (zone.at, zone.at)
    }

    pub fn nearest_part(&self, zone: usize, from: Vec3) -> (Vec3, f32) {
        let (min, max) = self.bounds(zone);
        let nearest = [0, 1, 2].map(|i| from[i].clamp(min[i], max[i]));
        (nearest, length(sub(nearest, from)))
    }

    pub fn outlook(&self, feet: Vec3) -> Vec3 {
        const WAYS: usize = 16;
        const FAR: f32 = 4096.0;
        let eye = [feet[0], feet[1] + EYE, feet[2]];
        let ends: Vec<Vec3> = (0..WAYS)
            .map(|n| {
                let (sin, cos) = (n as f32 * std::f32::consts::TAU / WAYS as f32).sin_cos();
                [eye[0] + sin * FAR, eye[1] - FAR / 20.0, eye[2] - cos * FAR]
            })
            .collect();
        let free: Vec<f32> = ends
            .iter()
            .map(|&to| self.walk.field.ray(eye, to).unwrap_or(1.0))
            .collect();
        let wide = |n: usize| 2.0 * free[n] + free[(n + 1) % WAYS] + free[(n + WAYS - 1) % WAYS];
        let best = (0..WAYS).max_by(|&a, &b| wide(a).total_cmp(&wide(b)));
        let best = best.unwrap_or_default();
        [0, 1, 2].map(|i| eye[i] + (ends[best][i] - eye[i]) * free[best])
    }

    pub fn step_off(&mut self, feet: Vec3) -> Option<Vec3> {
        let floor = self.walk.at(self.standing(feet)?)[1];
        if feet[1] < floor + PERCHED {
            return None;
        }
        let eye = [feet[0], floor + EYE, feet[2]];
        let far = |at: Vec3| (at[0] - feet[0]).hypot(at[2] - feet[2]);
        let mut near = self.walk.near(
            [feet[0] - 200.0, floor - STEP, feet[2] - 200.0],
            [feet[0] + 200.0, floor + STEP, feet[2] + 200.0],
        );
        near.retain(|&i| {
            let at = self.walk.at(i);
            (120.0..200.0).contains(&far(at))
                && self
                    .walk
                    .field
                    .ray(eye, [at[0], at[1] + EYE, at[2]])
                    .is_none()
        });
        near.sort_by(|&a, &b| far(self.walk.at(a)).total_cmp(&far(self.walk.at(b))));
        let node = near.into_iter().find(|&i| self.open_floor(i))?;
        Some(self.walk.at(node))
    }

    pub fn lift(&self, zone: usize, level: f32) -> Option<(Vec3, f32)> {
        let zone = self.map.zones.get(zone)?;
        let mesh = &self.map.mover(&zone.name)?.mesh;
        let (min, max) = placed_box(mesh, zone.at, zone.turn);
        let middle = [(min[0] + max[0]) / 2.0, max[1], (min[2] + max[2]) / 2.0];
        let tops = self.map.mover_path(&zone.name)?.frames.iter();
        let stop = tops
            .map(|f| placed_box(mesh, f.at, f.turn).1[1])
            .min_by(|a, b| (a - level).abs().total_cmp(&(b - level).abs()))?;
        Some((middle, stop))
    }

    pub fn room(&self, node: usize) -> Option<usize> {
        self.space.room_of(node)
    }

    pub fn rooms(&self) -> Vec<(usize, Vec3)> {
        self.space.centres(&self.walk)
    }

    pub(crate) fn open_floor(&mut self, node: usize) -> bool {
        if let Some(edge) = self.edge[node] {
            return !edge;
        }
        let y = self.walk.nodes[node].y;
        let open = WAYS[..4].iter().all(|&way| {
            let later = || self.walk.stepped(node, way, true);
            self.walk
                .walks(node, way)
                .or_else(later)
                .is_some_and(|b| (self.walk.nodes[b].y - y).abs() <= STEP)
        });
        self.edge[node] = Some(!open);
        open
    }

    fn solid_between(&self, a: usize, b: usize) -> bool {
        if self.solids.triangles.is_empty() {
            return false;
        }
        let (from, to) = (self.walk.at(a), self.walk.at(b));
        [100.0, 150.0].iter().any(|up| {
            let lift = |p: Vec3| [p[0], from[1].max(to[1]) + up, p[2]];
            self.solids.ray(lift(from), lift(to)).is_some()
                || self.solids.ray(lift(to), lift(from)).is_some()
        })
    }

    fn fill(&mut self, node: usize) {
        if self.links[node].is_some() {
            return;
        }
        if self.taken.contains(&node) {
            self.links[node] = Some(Vec::new());
            return;
        }
        let here = self.walk.at(node);
        let (edge, leap, sprint) = self
            .pace
            .map_or((EDGE_COST, LEAP_COST, LEAP_COST * 3.0), |p| {
                (p.edge, p.leap, p.sprint)
            });
        let mut out = Vec::new();
        for way in WAYS {
            let long = CELL * ((way.0 * way.0 + way.1 * way.1) as f32).sqrt();
            let found = self.walk.walks(node, way);
            let later = self.walk.stepped(node, way, true);
            for b in found.into_iter().chain(later) {
                if self.solid_between(node, b) {
                    continue;
                }
                let rise = self.walk.nodes[b].y - here[1];
                let leaps = rise > CLIMB;
                out.push(Link {
                    to: b as u32,
                    cost: long + if leaps { leap } else { 0.0 },
                    by: if leaps { By::Leap } else { By::Foot },
                });
            }
        }
        let near: Vec<usize> = self.walk.leaps(node, LEAP).collect();
        let far: Vec<usize> = self.walk.leaps(node, SPRINT).collect();
        let far = far.iter().filter(|b| !near.contains(b));
        let hops = near.iter().map(|&b| (b, By::Leap, leap));
        for (b, by, more) in hops.chain(far.map(|&b| (b, By::Sprint, sprint))) {
            if !self.solid_between(node, b) {
                out.push(Link {
                    to: b as u32,
                    cost: length(sub(self.walk.at(b), here)) + more,
                    by,
                });
            }
        }
        for b in self.walk.swims(node, &self.floors) {
            if !out.iter().any(|l| l.to == b as u32 && l.by == By::Foot) {
                out.push(Link {
                    to: b as u32,
                    cost: length(sub(self.walk.at(b), here)) * 2.0,
                    by: By::Water,
                });
            }
        }
        out.retain(|link| {
            let to = self.walk.at(link.to as usize);
            let walks = link.by == By::Foot && here[1] - to[1] <= STEP && link.cost < leap;
            let near = |a: Vec3, b: Vec3, wide: f32| length(sub(a, b)) < wide;
            if matches!(link.by, By::Leap | By::Sprint) && self.is_missed(to) {
                return false;
            }
            walks
                || !self
                    .banned
                    .iter()
                    .chain(&self.tight)
                    .any(|b| near(b.0, here, b.2) && near(b.1, to, b.2 * 1.5))
        });
        for link in &mut out {
            let risky = matches!(link.by, By::Leap | By::Sprint);
            if risky || !self.open_floor(link.to as usize) {
                link.cost *= edge;
            }
            if self.hurts.contains(&(link.to as usize)) {
                link.cost *= HURT_COST;
            }
            let to = &self.walk.nodes[link.to as usize];
            if self.pace.is_some() && to.roof - to.y < STAND {
                link.cost += LOW_COST;
            }
        }
        self.links[node] = Some(out);
    }

    fn cost_of_barriers(&self, node: usize, opened: &BTreeSet<usize>) -> Option<f32> {
        let mut cost = 0.0;
        for barrier in self.shut.get(&node).into_iter().flatten() {
            if opened.contains(barrier) {
                continue;
            }
            if self.barriers[*barrier].need != Need::Force {
                return None;
            }
            cost += BREAK_COST;
        }
        Some(cost)
    }

    pub fn barriers_on(&self, hops: &[Hop], opened: &BTreeSet<usize>) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        for (from, to) in hops.iter().zip(hops.iter().skip(1)) {
            for at in travelled(from, to) {
                let node = self.standing(at);
                for &b in node.and_then(|n| self.shut.get(&n)).into_iter().flatten() {
                    if !opened.contains(&b) && !out.contains(&b) {
                        out.push(b);
                    }
                }
            }
        }
        out
    }

    pub fn path(
        &mut self,
        from: usize,
        goals: &[usize],
        opened: &BTreeSet<usize>,
        blocked: &[Vec3],
    ) -> Option<Vec<Hop>> {
        let mut found = match self.way(from, goals, opened, blocked) {
            Some(found) => found,
            None if self.tight.is_empty() => return None,
            None => {
                for (from, _, wide) in std::mem::take(&mut self.tight) {
                    self.unlink(from, wide);
                }
                self.way(from, goals, opened, blocked)?
            }
        };
        for _ in 0..if self.pace.is_some() { TIGHT_MAX } else { 0 } {
            let mut tight = found.windows(2).filter(|w| {
                let jumps = matches!(w[1].by, By::Leap | By::Sprint);
                let falls = w[1].by == By::Foot && w[0].at[1] - w[1].at[1] > STEP;
                jumps && self.aim(w[0].at, w[1].at, None).is_none()
                    || falls && self.drop_to(w[0].at, w[1].at).is_none()
            });
            let Some((a, b)) = tight.next().map(|w| (w[0].at, w[1].at)) else {
                break;
            };
            self.tight.push((a, b, CELL * 1.5));
            self.unlink(a, CELL * 1.5);
            let Some(next) = self.way(from, goals, opened, blocked) else {
                break;
            };
            found = next;
        }
        Some(found)
    }

    fn way(
        &mut self,
        from: usize,
        goals: &[usize],
        opened: &BTreeSet<usize>,
        blocked: &[Vec3],
    ) -> Option<Vec<Hop>> {
        let (_, came, end) = self.spread(from, goals, opened, blocked);
        let mut node = end?;
        let mut raw = Vec::new();
        loop {
            let (before, by) = came[node];
            raw.push(Hop {
                at: self.walk.at(node),
                by,
                node,
            });
            if before == NONE {
                break;
            }
            node = before as usize;
        }
        raw.reverse();
        Some(self.straightened(&raw, blocked))
    }

    pub fn aside(&self, at: Vec3, near: f32, far: f32) -> Option<Vec3> {
        let (low, high) = (at.map(|v| v - far), at.map(|v| v + far));
        let gap = |p: Vec3| (p[0] - at[0]).hypot(p[2] - at[2]);
        let spots = self
            .walk
            .near(low, high)
            .into_iter()
            .map(|i| self.walk.at(i));
        spots
            .filter(|&p| (near..far).contains(&gap(p)) && (p[1] - at[1]).abs() < STEP)
            .filter(|&p| self.free(at, p))
            .min_by(|a, b| gap(*a).total_cmp(&gap(*b)))
    }

    pub fn nearest_to(&mut self, from: usize, to: Vec3, opened: &BTreeSet<usize>) -> Option<Vec3> {
        let (cost, ..) = self.spread(from, &[], opened, &[]);
        let gap = |i: usize| length(sub(self.walk.at(i), to));
        (0..cost.len())
            .filter(|&i| cost[i].is_finite())
            .min_by(|&a, &b| gap(a).total_cmp(&gap(b)))
            .map(|i| self.walk.at(i))
    }

    pub fn missing_step(
        &mut self,
        from: usize,
        goals: &[usize],
        opened: &BTreeSet<usize>,
    ) -> Option<String> {
        let (cost, ..) = self.spread(from, &[], opened, &[]);
        for (node, cost) in self.walk.nodes.iter_mut().zip(cost) {
            node.cost = cost;
        }
        self.walk.missing_step(&goals.iter().copied().collect())
    }

    pub fn middle(&self, zone: usize) -> Vec3 {
        let (min, max) = self.bounds(zone);
        [0, 1, 2].map(|a| (min[a] + max[a]) / 2.0)
    }

    fn spread(
        &mut self,
        from: usize,
        goals: &[usize],
        opened: &BTreeSet<usize>,
        blocked: &[Vec3],
    ) -> (Vec<f32>, Vec<(u32, By)>, Option<usize>) {
        let goals: HashSet<usize> = goals.iter().copied().collect();
        let left = opened.iter().filter_map(|&b| self.barriers.get(b));
        let left = left.map(|b| &b.left).filter(|l| !l.contains(&from));
        let left: HashSet<usize> = left.flatten().copied().collect();
        let count = self.walk.nodes.len();
        let mut cost = vec![f32::INFINITY; count];
        let mut came: Vec<(u32, By)> = vec![(NONE, By::Foot); count];
        let mut ridden = vec![false; self.carriers.len()];
        let mut heap = BinaryHeap::new();
        cost[from] = 0.0;
        heap.push((Reverse(0u64), from));
        let mut end = None;
        while let Some((Reverse(rank), i)) = heap.pop() {
            let here = cost[i];
            if rank > (here * 16.0) as u64 {
                continue;
            }
            if goals.contains(&i) {
                end = Some(i);
                break;
            }
            self.fill(i);
            let mut next: Vec<(usize, f32, By)> = self.links[i]
                .iter()
                .flatten()
                .map(|l| (l.to as usize, l.cost, l.by))
                .collect();
            let stays = self.pace.is_none() || !self.taken.contains(&i);
            for &c in self.boards.get(&i).into_iter().flatten() {
                let carries = stays || self.carriers[c].by == By::Teleport;
                if carries && !self.waits(c, opened) && !std::mem::replace(&mut ridden[c], true) {
                    let carrier = &self.carriers[c];
                    let at = self.walk.at(i);
                    let more = if carrier.by == By::Water {
                        DIVE_COST
                    } else {
                        200.0
                    };
                    let kept = |b: &&usize| {
                        !matches!(carrier.by, By::Shaft(_)) || !self.is_missed(self.walk.at(**b))
                    };
                    next.extend(carrier.exits.iter().filter(kept).map(|&b| {
                        let long = length(sub(self.walk.at(b), at));
                        (b, long * 2.0 + more, carrier.by)
                    }));
                }
            }
            for (b, long, by) in next {
                let enters = self.shunned.contains(&b) && !self.shunned.contains(&i);
                let total = here + long + if enters { SHUNNED } else { 0.0 };
                if total >= cost[b] || left.contains(&b) || self.closed.contains(&b) {
                    continue;
                }
                let Some(more) = self.cost_of_barriers(b, opened) else {
                    continue;
                };
                let at = self.walk.at(b);
                if blocked.iter().any(|p| length(sub(*p, at)) < ELBOW) {
                    continue;
                }
                if total + more < cost[b] {
                    cost[b] = total + more;
                    came[b] = (i as u32, by);
                    heap.push((Reverse((cost[b] * 16.0) as u64), b));
                }
            }
        }
        (cost, came, end)
    }

    fn waits(&self, carrier: usize, opened: &BTreeSet<usize>) -> bool {
        let By::Lift(zone) = self.carriers[carrier].by else {
            return false;
        };
        let mut barriers = self.barriers.iter().enumerate();
        barriers.any(|(b, barrier)| {
            let called = barrier.zone == zone && matches!(barrier.need, Need::Tag(_));
            called && !opened.contains(&b)
        })
    }

    fn straightened(&mut self, raw: &[Hop], blocked: &[Vec3]) -> Vec<Hop> {
        let own: HashSet<usize> = raw.iter().map(|h| h.node).collect();
        let mut out: Vec<Hop> = raw.first().copied().into_iter().collect();
        let mut from = 0;
        while from + 1 < raw.len() {
            let mut to = from + 1;
            if raw[to].by == By::Foot && raw[from].at[1] - raw[to].at[1] <= STEP {
                while to + 1 < raw.len()
                    && raw[to + 1].by == By::Foot
                    && raw[to].at[1] - raw[to + 1].at[1] <= STEP
                {
                    if !self.straight(raw[from], raw[to + 1], &own, blocked) {
                        break;
                    }
                    to += 1;
                }
            }
            if raw[to].by == By::Water && self.floors.contains_key(&raw[to].node) {
                while to + 1 < raw.len()
                    && raw[to + 1].by == By::Water
                    && self.floors.contains_key(&raw[to + 1].node)
                    && self.swims_past(&raw[from..=to + 1])
                {
                    to += 1;
                }
            }
            out.push(raw[to]);
            from = to;
        }
        out
    }

    fn swims_past(&self, hops: &[Hop]) -> bool {
        let (Some(a), Some(b)) = (hops.first(), hops.last()) else {
            return false;
        };
        let (way, belly) = (sub(b.at, a.at), CROUCH / 2.0);
        let long = length(way).max(1.0);
        let aside = |hop: &Hop| {
            let to = sub(hop.at, a.at);
            let along = dot(to, way) / long;
            length(to).mul_add(length(to), -along * along).max(0.0)
        };
        let raised = |p: Vec3| [p[0], p[1] + belly, p[2]];
        let (from, to) = (raised(a.at), raised(b.at));
        hops.iter().all(|h| aside(h) < CELL * CELL)
            && self.walk.field.ray(from, to).is_none()
            && self.walk.field.ray(to, from).is_none()
    }

    pub fn low(&self, from: Vec3, to: Vec3) -> bool {
        let head = |p: Vec3| [p[0], p[1] + STAND - 6.0, p[2]];
        let (a, b) = (head(from), head(to));
        let under = |p: Vec3| {
            let node = self.standing(p).map(|i| &self.walk.nodes[i]);
            node.is_some_and(|n| n.roof - n.y < STAND)
        };
        self.walk.field.ray(a, b).is_some()
            || self.walk.field.ray(b, a).is_some()
            || between(from, to).any(under)
    }

    pub fn sunk(&self, at: Vec3) -> Vec<usize> {
        let over = |(&i, &floor): (&usize, &f32)| {
            let node = self.walk.at(i);
            let near = (node[0] - at[0]).abs() < 40.0 && (node[2] - at[2]).abs() < 40.0;
            (near && (floor - STEP..floor + STAND).contains(&at[1]) && at[1] < node[1] - 40.0)
                .then_some(i)
        };
        self.floors.iter().filter_map(over).collect()
    }

    pub fn floor_near(&self, at: Vec3) -> Option<Vec3> {
        let gap = |i: usize| {
            let to = sub(self.walk.at(i), at);
            to[0].hypot(to[2]) + 2.0 * to[1].abs()
        };
        let all = 0..self.walk.nodes.len();
        let near = all.min_by(|&a, &b| gap(a).total_cmp(&gap(b)))?;
        Some(self.walk.at(near))
    }

    pub fn run_up(&self, from: Vec3, to: Vec3, long: f32) -> Vec3 {
        let way = sub(from, to);
        let flat = way[0].hypot(way[2]).max(1.0);
        let back = |far: f32| {
            [
                from[0] + way[0] / flat * far,
                from[1],
                from[2] + way[2] / flat * far,
            ]
        };
        let mut far = 0.0;
        while far < long {
            let at = back(far + CELL);
            let node = self.standing(at).map(|i| self.walk.at(i));
            let firm = |p: Vec3| {
                (p[1] - from[1]).abs() < STEP / 2.0 && (p[0] - at[0]).hypot(p[2] - at[2]) < CELL
            };
            if !node.is_some_and(firm) {
                break;
            }
            far += CELL;
        }
        back(far)
    }

    fn straight(&mut self, a: Hop, b: Hop, own: &HashSet<usize>, blocked: &[Vec3]) -> bool {
        let mut level = a.at[1];
        let mut last = NONE as usize;
        let mut from = a.at;
        let way = sub(b.at, a.at);
        let aside = way.map(|v| v * SHOULDER / way[0].hypot(way[2]).max(1.0));
        for at in between(a.at, b.at) {
            if blocked.iter().any(|p| length(sub(*p, at)) < ELBOW) {
                return false;
            }
            let slot =
                |v: f32, axis: usize| ((v - self.walk.field.min[axis]) / CELL).floor() as i32;
            let level_with = |&i: &usize| (self.walk.nodes[i].y - level).abs() <= STEP;
            let found = self
                .walk
                .in_column(slot(at[0], 0), slot(at[2], 2))
                .filter(level_with)
                .min_by(|&i, &j| {
                    let gap = |i: usize| (self.walk.nodes[i].y - level).abs();
                    gap(i).total_cmp(&gap(j))
                });
            let Some(node) = found else {
                return false;
            };
            if node != last {
                let same = self.shut.get(&node) == self.shut.get(&b.node) || own.contains(&node);
                let strays = self.shunned.contains(&node) && !own.contains(&node);
                if !same || strays || !(own.contains(&node) || self.open_floor(node)) {
                    return false;
                }
                level = level.max(self.walk.nodes[node].y);
                let knee = |p: Vec3, side: f32| {
                    let out = [p[0] - aside[2] * side, 0.0, p[2] + aside[0] * side];
                    [out[0], level + KNEE, out[2]]
                };
                let hits = |side: f32| {
                    let (p, q) = (knee(from, side), knee(at, side));
                    [&self.walk.field, &self.solids]
                        .iter()
                        .any(|f| f.ray(p, q).is_some() || f.ray(q, p).is_some())
                };
                if hits(-1.0) || hits(0.0) || hits(1.0) {
                    return false;
                }
                level = self.walk.nodes[node].y;
                from = at;
                last = node;
            }
        }
        last == b.node
    }

    pub fn crossed(&self, hops: &[Hop]) -> BTreeSet<usize> {
        let mut out = BTreeSet::new();
        let areas: Vec<usize> = (0..self.map.zones.len())
            .filter(|&i| self.map.zones[i].spec == "zone" && self.map.zones[i].kind != "vis")
            .collect();
        for (from, to) in hops.iter().zip(hops.iter().skip(1)) {
            for at in travelled(from, to) {
                out.extend(areas.iter().filter(|&&i| holds(&self.map.zones[i], at)));
            }
        }
        out
    }

    pub fn trigger_entries(&self, hops: &[Hop], mut visit: impl FnMut(usize)) {
        let boxes: Vec<_> = self
            .map
            .zones
            .iter()
            .enumerate()
            .filter(|(_, z)| z.spec == "zone" && z.kind.contains("trig"))
            .collect();
        for pair in hops.windows(2) {
            let mut from = pair[0].at;
            for to in between(from, pair[1].at) {
                for &(i, z) in &boxes {
                    if !holds(z, from) && holds(z, to) {
                        visit(i);
                    }
                }
                from = to;
            }
        }
    }

    pub fn outside(&self, zone: usize) -> Vec<usize> {
        self.walk.outside(&self.map.zones[zone])
    }

    pub fn at_door(&self, i: usize) -> Vec<usize> {
        let z = &self.map.zones[i];
        let Some(mover) = self.map.mover(&z.name) else {
            return Vec::new();
        };
        let (min, max) = placed_box(&mover.mesh, z.at, z.turn);
        let manual = matches!(z.kind.as_str(), "usedoor" | "usedoorstay");
        let range = if manual { USE - 24.0 } else { 48.0 };
        let lo = [min[0] - range, min[1] - STEP, min[2] - range];
        let hi = [max[0] + range, max[1] - EYE, max[2] + range];
        self.walk
            .near(lo, hi)
            .into_iter()
            .filter(|&n| {
                let [x, y, z] = self.at(n);
                let eye = [x, y + EYE, z];
                let (face, distance) = self.nearest_part(i, eye);
                distance <= range
                    && (!manual || distance >= RADIUS && self.walk.field.ray(eye, face).is_none())
            })
            .collect()
    }

    pub fn inside(&self, zone: usize) -> Vec<usize> {
        let zone = &self.map.zones[zone];
        self.walk
            .near([zone.min[0], zone.min[1] - STAND, zone.min[2]], zone.max)
            .into_iter()
            .filter(|&i| holds(zone, self.walk.at(i)))
            .collect()
    }

    pub fn touching(&self, at: Vec3) -> Vec<usize> {
        let mut near = self.walk.near(
            [at[0] - 40.0, at[1] - STAND, at[2] - 40.0],
            [at[0] + 40.0, at[1] + 40.0, at[2] + 40.0],
        );
        near.extend(self.sunk(at));
        near
    }

    pub fn using(&mut self, zone: usize) -> Vec<usize> {
        let thing = &self.map.zones[zone];
        let ahead = turned(thing.turn, [0.0, 0.0, -1.0]);
        let front = [0, 1, 2].map(|i| thing.at[i] + ahead[i] * 12.0);
        let mut found = self.seeing(front, USE - 24.0);
        let facing = |walk: &Walk, i: usize| {
            let to = sub(walk.at(i), thing.at);
            (to[0] * ahead[0] + to[2] * ahead[2]) / to[0].hypot(to[2]).max(1.0)
        };
        found.retain(|&i| facing(&self.walk, i) > 0.0);
        for good in [0.8, 0.5, 0.0] {
            let some: Vec<usize> = found
                .iter()
                .copied()
                .filter(|&i| facing(&self.walk, i) > good && self.open_floor(i))
                .collect();
            if !some.is_empty() {
                return some;
            }
        }
        found
    }

    pub fn seeing(&self, at: Vec3, reach: f32) -> Vec<usize> {
        let down = [at[0] - reach, at[1] - EYE - reach, at[2] - reach];
        let up = [at[0] + reach, at[1] - EYE + reach, at[2] + reach];
        self.walk
            .near(down, up)
            .into_iter()
            .filter(|&i| {
                let feet = self.walk.at(i);
                let eye = [feet[0], feet[1] + EYE, feet[2]];
                length(sub(at, eye)) <= reach && self.walk.field.ray(eye, at).is_none()
            })
            .collect()
    }
}

fn travelled(from: &Hop, to: &Hop) -> impl Iterator<Item = Vec3> {
    let start = if to.by == By::Teleport {
        to.at
    } else {
        from.at
    };
    std::iter::once(from.at).chain(between(start, to.at).skip(1))
}

fn between(from: Vec3, to: Vec3) -> impl Iterator<Item = Vec3> {
    let way = sub(to, from);
    let parts = (way[0].hypot(way[2]) / 12.0).ceil().clamp(1.0, 4096.0);
    (0..=parts as usize).map(move |n| {
        let part = n as f32 / parts;
        [0, 1, 2].map(|i| from[i] + way[i] * part)
    })
}

fn holds(zone: &Zone, feet: Vec3) -> bool {
    let level = feet[1] < zone.max[1] && feet[1] + STAND > zone.min[1];
    level
        && [0, 2]
            .iter()
            .all(|&i| (zone.min[i]..=zone.max[i]).contains(&feet[i]))
}

fn aboard(walk: &Walk, min: Vec3, max: Vec3) -> Vec<usize> {
    let mut found = walk.near(min, [max[0], max[1] + 1.0, max[2]]);
    found.retain(|n| walk.nodes[*n].triangle == NONE && !walk.later.contains_key(n));
    found
}

fn breaks(kind: &str) -> bool {
    let kinds = [
        "maskdeco",
        "glass",
        "explowall",
        "decowood",
        "decorock",
        "decotri",
    ];
    kinds.contains(&kind)
}

fn swings(kind: &str) -> bool {
    matches!(kind, "swingdoor" | "rotdoor" | "wooddoor")
}

fn landings(map: &Map, walk: &Walk, zone: &Zone) -> Vec<usize> {
    let ends = map.zones.iter();
    ends.filter(|z| z.tag == zone.sends && zone.sends != 0)
        .take(GOALS_MAX)
        .filter_map(|z| walk.nearest(z.at, 400.0))
        .collect()
}

fn carriers(map: &Map, walk: &Walk) -> Vec<Carrier> {
    let mut out = Vec::new();
    let grown = |min: Vec3, max: Vec3, side: f32, down: f32, up: f32| {
        walk.near(
            [min[0] - side, min[1] - down, min[2] - side],
            [max[0] + side, max[1] + up, max[2] + side],
        )
    };
    let both = |by: By, nodes: Vec<usize>| Carrier {
        by,
        boards: nodes.clone(),
        exits: nodes,
    };
    for (i, zone) in map.zones.iter().enumerate() {
        let kind = zone.kind.as_str();
        match zone.spec.as_str() {
            "mover" => {
                let Some(mover) = map.mover(&zone.name) else {
                    continue;
                };
                let (min, max) = placed_box(&mover.mesh, zone.at, zone.turn);
                if kind == "teleport" {
                    out.push(Carrier {
                        by: By::Teleport,
                        boards: grown(min, max, 0.0, STAND, 0.0),
                        exits: landings(map, walk, zone),
                    });
                } else if breaks(kind) {
                    let mut under = BTreeMap::new();
                    for i in walk.near([min[0], f32::MIN, min[2]], [max[0], min[1] - STEP, max[2]])
                    {
                        let node = &walk.nodes[i];
                        let top = under.entry((node.x, node.z)).or_insert(i);
                        if walk.nodes[*top].y < node.y {
                            *top = i;
                        }
                    }
                    out.push(Carrier {
                        by: By::Break(i),
                        boards: aboard(walk, min, max),
                        exits: under.into_values().collect(),
                    });
                } else if kind == "boxmover" && zone.number("exarg") == 1.0 {
                    out.push(both(By::Ladder, grown(min, max, 96.0, STEP, JUMP)));
                } else if platform(kind)
                    && let Some(path) = map.mover_path(&zone.name)
                {
                    let boards = aboard(walk, min, max);
                    let last = path.frames.len().saturating_sub(1);
                    let mut exits = Vec::new();
                    for (f, frame) in path.frames.iter().enumerate() {
                        if f == 0 || (frame.wait <= 0 && f != last) {
                            continue;
                        }
                        let (low, high) = placed_box(&mover.mesh, frame.at, frame.turn);
                        if length(sub(low, min)) > STEP {
                            let top = [low[0], high[1], low[2]];
                            let mut found = grown(top, high, 96.0, STEP, STEP);
                            found.retain(|&n| walk.nodes[n].triangle != NONE);
                            let faces = |n: &usize| {
                                let at = walk.at(*n);
                                let inner =
                                    |a: usize| (low[a] + 40.0..high[a] - 40.0).contains(&at[a]);
                                inner(0) || inner(2)
                            };
                            if found.iter().any(faces) {
                                found.retain(faces);
                            }
                            exits.extend(found);
                        }
                    }
                    out.push(Carrier {
                        by: By::Lift(i),
                        boards,
                        exits,
                    });
                }
            }
            "zone" if kind == "telezone" => out.push(Carrier {
                by: By::Teleport,
                boards: grown(zone.min, zone.max, 0.0, STAND, 0.0),
                exits: landings(map, walk, zone),
            }),
            "zone" if swimming(kind) => {
                out.push(both(
                    By::Water,
                    grown(zone.min, zone.max, 96.0, 32.0, 120.0),
                ));
            }
            "zone" if kind.contains("nograv") => {
                out.push(both(
                    By::Ladder,
                    grown(zone.min, zone.max, 64.0, 64.0, 160.0),
                ));
            }
            "actor" if kind == "jumpblob" => out.push(Carrier {
                by: By::Throw,
                boards: grown(zone.at, zone.at, 64.0, 128.0, 32.0),
                exits: grown(zone.at, zone.at, 700.0, 200.0, 900.0),
            }),
            "sharedeco" if kind == "ladder" => {
                out.push(both(
                    By::Ladder,
                    grown(zone.at, zone.at, 96.0, 700.0, 700.0),
                ));
            }
            _ => {}
        }
    }
    for s in map.surfaces.iter().filter(|s| s.skin == "ladderwall") {
        out.push(both(
            By::Ladder,
            grown(s.min, s.max, RADIUS * 2.0, 64.0, JUMP),
        ));
    }
    out
}
