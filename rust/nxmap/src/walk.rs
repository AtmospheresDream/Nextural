use crate::field::{FLOOR, Field, Triangle, length, passable, placed_box, placed_triangles};
use crate::map::{Map, Mesh, Vec3, Zone};
use crate::png::Image;
use crate::vector::{add, cross, sub};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

pub const CELL: f32 = 32.0;
pub const STAND: f32 = 160.0;
pub const EYE: f32 = 141.0;
pub const USE: f32 = 180.0;
pub const WALK_SPEED: f32 = 897.0;
pub const NONE: u32 = u32::MAX;
pub const CROUCH: f32 = 96.0;
pub const STEP: f32 = 96.0;
pub const JUMP: f32 = 145.0;
pub const LEDGE: f32 = 132.0;
pub const LEAP: f32 = 850.0;
pub const SPRINT: f32 = 1200.0;
pub const FLOAT: f32 = 105.0;
const BANK: f32 = 225.0;
const RISING: f32 = 22.3;
const PULL: f32 = 0.3;
const TALL: f32 = 640.0;
const WIDEST: f32 = 1_500.0;
pub const RADIUS: f32 = 32.0;
const NODES_MAX: usize = 1 << 21;
const MEMBERS_MAX: usize = 1 << 24;
const GOALS_MAX: usize = 64;
pub const KNEE: f32 = 100.0;
pub const BODY: f32 = 16.0;

pub struct Node {
    pub x: u32,
    pub z: u32,
    pub y: f32,
    pub roof: f32,
    pub triangle: u32,
    pub up: f32,
    pub cost: f32,
    pub links: [u32; 4],
}

pub struct Walk {
    pub start: Option<usize>,
    pub field: Field,
    pub nodes: Vec<Node>,
    wide: usize,
    deep: usize,
    first: Vec<u32>,
    barrier: Option<Field>,
    pub ridden: BTreeSet<usize>,
    pub later: BTreeMap<usize, usize>,
}

#[derive(PartialEq)]
pub struct Rule {
    pub leap: f32,
    pub shut: BTreeSet<usize>,
    pub called: Option<BTreeSet<usize>>,
}

impl Default for Rule {
    fn default() -> Self {
        Self {
            leap: LEAP,
            shut: BTreeSet::new(),
            called: None,
        }
    }
}

struct Region {
    zone: usize,
    min: Vec3,
    max: Vec3,
    entry: Option<(Vec3, Vec3)>,
    goals: Vec<Vec3>,
    shaft: Option<(Vec3, Vec3)>,
    sweep: Option<(Vec3, Vec3)>,
    open: bool,
    takes: bool,
}

pub const WAYS: [(i32, i32); 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];

const HOPS: [(i32, i32); 16] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
    (2, 1),
    (2, -1),
    (-2, 1),
    (-2, -1),
    (1, 2),
    (1, -2),
    (-1, 2),
    (-1, -2),
];

fn beside(hop: (i32, i32)) -> usize {
    let near = (hop.0.signum(), hop.1.signum());
    WAYS.iter().position(|&w| w == near).unwrap_or_default()
}

pub fn reach(flat: f32, rise: f32) -> f32 {
    if rise > LEDGE {
        return 0.0;
    }
    let falling = |rise: f32| ((JUMP - rise) / PULL).sqrt();
    flat * ((RISING + falling(rise)) / (RISING + falling(0.0))).powf(1.2)
}

pub fn takes(zone: &Zone) -> bool {
    zone.is("zone", "telezone") && zone.tag == 0 && zone.sends != 0
}

pub fn platform(kind: &str) -> bool {
    !kind.contains("door") && !matches!(kind, "teleport" | "boxmover")
}

pub fn fixed(zone: &Zone) -> bool {
    zone.spec == "mover"
        && zone.link.is_empty()
        && zone.tag == 0
        && !passable(&zone.skin, zone.text("extra"))
        && matches!(zone.kind.as_str(), "harddeco" | "hardglass" | "maskmover")
}

pub fn swimming(kind: &str) -> bool {
    kind.contains("water") || matches!(kind, "nuke" | "lava")
}

impl Walk {
    pub fn new(map: &Map) -> Self {
        Self::over(map, &platforms(map))
    }

    fn over(map: &Map, platforms: &Field) -> Self {
        let field = Field::new(map);
        let wide = ((field.max[0] - field.min[0]) / CELL).ceil().max(1.0) as usize;
        let deep = ((field.max[2] - field.min[2]) / CELL).ceil().max(1.0) as usize;
        let mut out = Self {
            start: None,
            field,
            nodes: Vec::new(),
            wide,
            deep,
            first: Vec::with_capacity(wide * deep + 1),
            barrier: None,
            ridden: BTreeSet::new(),
            later: BTreeMap::new(),
        };
        for z in 0..deep {
            for x in 0..wide {
                out.first.push(out.nodes.len() as u32);
                if out.nodes.len() < NODES_MAX {
                    out.fill(x, z, platforms);
                }
            }
        }
        out.first.push(out.nodes.len() as u32);
        out
    }

    fn spot(&self, x: usize, z: usize) -> (f32, f32) {
        (
            self.field.min[0] + (x as f32 + 0.49) * CELL,
            self.field.min[2] + (z as f32 + 0.51) * CELL,
        )
    }

    fn fill(&mut self, cx: usize, cz: usize, platforms: &Field) {
        let (x, z) = self.spot(cx, cz);
        let mut heights: Vec<(f32, f32, usize)> = self
            .field
            .heights(x, z)
            .into_iter()
            .map(|(y, i)| {
                (
                    y,
                    self.field.triangles[i].normal[1],
                    self.field.triangles[i].index,
                )
            })
            .collect();
        if !platforms.triangles.is_empty() {
            heights.extend(
                platforms
                    .heights(x, z)
                    .into_iter()
                    .filter(|&(_, i)| platforms.triangles[i].normal[1] >= FLOOR)
                    .map(|(y, _)| (y, 1.0, usize::MAX)),
            );
            heights.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        for (i, &(y, up, triangle)) in heights.iter().enumerate() {
            if up < FLOOR
                || heights
                    .get(i + 1)
                    .is_some_and(|next| next.0 - y < 1.0 && next.1 > 0.0)
            {
                continue;
            }
            let level = |h: &&(f32, f32, usize)| h.2 != usize::MAX;
            let above = heights[i + 1..]
                .iter()
                .filter(level)
                .find(|h| h.0 > y + 1.0);
            let under_a_floor = above.is_some_and(|&(top, ..)| {
                let near = |h: &&(f32, f32, usize)| (h.0 - top).abs() < 1.0;
                heights.iter().filter(level).filter(near).all(|h| h.1 > 0.0)
            });
            let on_a_mover = triangle == usize::MAX;
            let below = heights[..i].iter().rev().find(level);
            let outside = above.is_none() || below.is_none_or(|h| h.1 < 0.0);
            if under_a_floor || (on_a_mover && outside) {
                continue;
            }
            let roof = heights[i + 1..]
                .iter()
                .find(|h| h.1 < 0.0 && h.0 > y + 1.0)
                .map_or(f32::INFINITY, |h| h.0);
            if roof - y < CROUCH {
                continue;
            }
            let body = [x, y + KNEE.min((roof - y) * 0.9), z];
            let fits = [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]].iter().all(|&way| {
                let back = way.map(|v: f32| -v);
                self.field.free(body, way, RADIUS * 2.0) + self.field.free(body, back, RADIUS * 2.0)
                    >= RADIUS * 2.0 - 2.0
            });
            if fits {
                self.nodes.push(Node {
                    x: cx as u32,
                    z: cz as u32,
                    y,
                    roof,
                    triangle: triangle as u32,
                    up,
                    cost: f32::INFINITY,
                    links: [NONE; 4],
                });
            }
        }
    }

    pub fn at(&self, node: usize) -> Vec3 {
        let n = &self.nodes[node];
        let (x, z) = self.spot(n.x as usize, n.z as usize);
        [x, n.y, z]
    }

    pub fn in_column(&self, x: i32, z: i32) -> std::ops::Range<usize> {
        if x < 0 || z < 0 || x as usize >= self.wide || z as usize >= self.deep {
            return 0..0;
        }
        let cell = z as usize * self.wide + x as usize;
        self.first[cell] as usize..self.first[cell + 1] as usize
    }

    pub fn near(&self, min: Vec3, max: Vec3) -> Vec<usize> {
        let slot = |v: f32, axis: usize| ((v - self.field.min[axis]) / CELL).floor() as i32;
        let limit = |v: i32, n: usize| v.clamp(-1, n as i32);
        let (x0, x1) = (
            limit(slot(min[0], 0), self.wide),
            limit(slot(max[0], 0), self.wide),
        );
        let (z0, z1) = (
            limit(slot(min[2], 2), self.deep),
            limit(slot(max[2], 2), self.deep),
        );
        let mut out = Vec::new();
        for z in z0..=z1 {
            for x in x0..=x1 {
                out.extend(
                    self.in_column(x, z)
                        .filter(|&i| (min[1]..=max[1]).contains(&self.nodes[i].y)),
                );
            }
        }
        out
    }

    pub fn nearest(&self, at: Vec3, range: f32) -> Option<usize> {
        let far = |i: usize| length(sub(self.at(i), at));
        self.near(at.map(|v| v - range), at.map(|v| v + range))
            .into_iter()
            .min_by(|&a, &b| far(a).total_cmp(&far(b)))
            .filter(|&i| far(i) <= range)
    }

    fn floors_below(&self, low: Vec3, high: Vec3) -> Vec<usize> {
        let columns = self.near([low[0], f32::MIN, low[2]], [high[0], low[1], high[2]]);
        let mut out: Vec<usize> = Vec::new();
        for i in columns {
            let spot = |n: &Node| (n.x, n.z);
            match out.last_mut() {
                Some(last) if spot(&self.nodes[*last]) == spot(&self.nodes[i]) => *last = i,
                _ => out.push(i),
            }
        }
        out
    }

    fn clear(&self, a: usize, b: usize) -> bool {
        let (na, nb) = (&self.nodes[a], &self.nodes[b]);
        let floor = na.y.max(nb.y);
        let roof = na.roof.min(nb.roof);
        if roof - floor < CROUCH {
            return false;
        }
        let (from, to) = self.knees(a, b);
        self.field.ray(from, to).is_none() && self.field.ray(to, from).is_none()
    }

    fn knees(&self, a: usize, b: usize) -> (Vec3, Vec3) {
        let (na, nb) = (&self.nodes[a], &self.nodes[b]);
        let floor = na.y.max(nb.y);
        let y = floor + KNEE.min((na.roof.min(nb.roof) - floor) * 0.9);
        let (mut from, mut to) = (self.at(a), self.at(b));
        (from[1], to[1]) = (y, y);
        (from, to)
    }

    fn sees(&self, node: usize, (low, high): (Vec3, Vec3)) -> bool {
        let feet = self.at(node);
        let room = self.nodes[node].roof - feet[1];
        [16.0, KNEE.min(room * 0.9)].into_iter().any(|up| {
            let eye = [feet[0], feet[1] + up, feet[2]];
            let edge = [0, 1, 2].map(|i| eye[i] + (eye[i].clamp(low[i], high[i]) - eye[i]) * 0.9);
            self.field.ray(eye, edge).is_none() && self.field.ray(edge, eye).is_none()
        })
    }

    pub fn shooting_distance(&self, goal: Vec3) -> f32 {
        self.near(goal.map(|v| v - 1024.0), goal.map(|v| v + 1024.0))
            .into_iter()
            .filter(|&i| self.nodes[i].cost.is_finite())
            .find_map(|i| {
                let eye = add(self.at(i), [0.0, EYE, 0.0]);
                let clear = |f: &Field| f.ray(eye, goal).is_none() && f.ray(goal, eye).is_none();
                (clear(&self.field) && self.barrier.as_ref().is_none_or(clear))
                    .then_some(self.nodes[i].cost)
            })
            .unwrap_or(f32::INFINITY)
    }

    fn barred(&self, a: usize, b: usize) -> bool {
        self.barrier.as_ref().is_some_and(|shut| {
            let (from, to) = self.knees(a, b);
            shut.ray(from, to).is_some()
        })
    }

    pub fn walks(&self, a: usize, way: (i32, i32)) -> Option<usize> {
        self.stepped(a, way, false)
    }

    pub fn stepped(&self, a: usize, way: (i32, i32), later: bool) -> Option<usize> {
        let node = &self.nodes[a];
        self.in_column(node.x as i32 + way.0, node.z as i32 + way.1)
            .rev()
            .filter(|b| self.later.contains_key(b) == later)
            .filter(|&b| self.nodes[b].y - node.y <= JUMP)
            .find(|&b| self.clear(a, b))
    }

    pub fn explored(map: &Map) -> Self {
        Self::new(map).begun(map)
    }

    pub fn opened(map: &Map) -> Self {
        let now = platforms(map);
        let ends = ends(map);
        let both = now.triangles.iter().chain(&ends).copied().collect();
        let mut walk = Self::over(map, &Field::sorted(both, now.min, now.max));
        let ends = Field::sorted(ends, now.min, now.max);
        for i in (0..walk.nodes.len()).filter(|&i| walk.nodes[i].triangle == NONE) {
            let [x, y, z] = walk.at(i);
            let level = |found: Vec<(f32, usize)>| {
                let same = found.into_iter().find(|h| (h.0 - y).abs() < 1.0);
                same.map(|h| h.1)
            };
            if level(now.heights(x, z)).is_none()
                && let Some(end) = level(ends.heights(x, z))
            {
                walk.later.insert(i, ends.triangles[end].index);
            }
        }
        walk.begun(map)
    }

    pub fn float(&mut self, map: &Map) -> BTreeMap<usize, f32> {
        let mut floors = BTreeMap::new();
        for zone in map.zones_of("zone").filter(|z| swimming(&z.kind)) {
            let surface = zone.max[1];
            for i in self.near([zone.min[0], f32::MIN, zone.min[2]], zone.max) {
                let node = &mut self.nodes[i];
                let top = if node.roof > surface {
                    surface - FLOAT
                } else {
                    node.roof - CROUCH - BODY
                };
                if top > node.y && node.y + STAND > zone.min[1] {
                    floors.entry(i).or_insert(node.y);
                    node.y = top;
                }
            }
        }
        floors
    }

    pub fn swims(&self, a: usize, floors: &BTreeMap<usize, f32>) -> Vec<usize> {
        let Some(&floor) = floors.get(&a) else {
            return Vec::new();
        };
        let here = self.at(a);
        let node = &self.nodes[a];
        let columns = WAYS[..4]
            .iter()
            .flat_map(|way| self.in_column(node.x as i32 + way.0, node.z as i32 + way.1));
        columns
            .filter(|&b| {
                let other = &self.nodes[b];
                let roof = node.roof.min(other.roof);
                let level = match floors.get(&b) {
                    Some(&low) => floor.max(low).max(node.y.min(other.y)),
                    None if other.y <= here[1] + BANK => floor.max(other.y),
                    None => return false,
                };
                let there = self.at(b);
                let (from, to) = (
                    [here[0], level + CROUCH / 2.0, here[2]],
                    [there[0], level + CROUCH / 2.0, there[2]],
                );
                roof - level >= CROUCH
                    && self.field.ray(from, to).is_none()
                    && self.field.ray(to, from).is_none()
            })
            .collect()
    }

    pub fn placed(map: &Map) -> Self {
        Self::new(map).starting(map)
    }

    fn starting(mut self, map: &Map) -> Self {
        self.start = map.start().and_then(|start| self.under(start.at, 32.0));
        self
    }

    fn begun(self, map: &Map) -> Self {
        let mut walk = self.starting(map);
        if let Some(node) = walk.start {
            walk.explore(map, node, &Rule::default());
        }
        walk
    }

    pub fn reached(&self) -> impl Iterator<Item = usize> {
        (0..self.nodes.len()).filter(|&i| self.nodes[i].cost.is_finite())
    }

    pub fn under(&self, at: Vec3, side: f32) -> Option<usize> {
        let level = |i: usize| (at[1] - self.nodes[i].y).max(0.0);
        let aside = |i: usize| {
            let p = self.at(i);
            (p[0] - at[0]).hypot(p[2] - at[2])
        };
        self.near(
            [at[0] - side, f32::MIN, at[2] - side],
            [at[0] + side, at[1] + 64.0, at[2] + side],
        )
        .into_iter()
        .min_by(|&a, &b| (level(a) + aside(a)).total_cmp(&(level(b) + aside(b))))
    }

    pub fn reaches(&self, at: Vec3) -> bool {
        self.near(
            [at[0] - 64.0, at[1] - 3000.0, at[2] - 64.0],
            [at[0] + 64.0, at[1] + 64.0, at[2] + 64.0],
        )
        .into_iter()
        .filter(|&i| self.nodes[i].cost.is_finite() && at[1] < self.nodes[i].roof)
        .any(|i| {
            let [x, y, z] = self.at(i);
            let high = at[1].max(y + KNEE);
            self.field.ray([x, high, z], [at[0], high, at[2]]).is_none()
        })
    }

    pub fn pit(&self, sealed: &Field, node: usize) -> Option<Vec3> {
        let here = self.at(node);
        let n = &self.nodes[node];
        let body = [
            here[0],
            here[1] + KNEE.min((n.roof - here[1]) * 0.9),
            here[2],
        ];
        WAYS[..4].iter().find_map(|way| {
            let (x, z) = (way.0 as f32, way.1 as f32);
            let out = [-BODY, 0.0, BODY].iter().all(|side| {
                let from = add(body, [z * side, 0.0, x * side]);
                let next = add(from, [x * (CELL + BODY), 0.0, z * (CELL + BODY)]);
                sealed.ray(from, next).is_none()
                    && sealed
                        .ray(next, add(next, [0.0, -100_000.0, 0.0]))
                        .is_none()
            });
            out.then(|| add(body, [x * CELL, 0.0, z * CELL]))
        })
    }

    pub fn around(&self, zone: &Zone) -> BTreeSet<usize> {
        let found = if zone.spec == "zone" {
            self.near([zone.min[0], zone.min[1] - 64.0, zone.min[2]], zone.max)
        } else {
            let side = USE + CELL;
            let at = zone.at;
            let mut found = self.near(
                [at[0] - side, at[1] - EYE - USE, at[2] - side],
                [at[0] + side, at[1] - EYE + USE, at[2] + side],
            );
            found.retain(|&i| {
                let p = self.at(i);
                length(sub([p[0], p[1] + EYE, p[2]], at)) <= USE + CELL
            });
            let seeing = |&i: &usize| {
                let p = self.at(i);
                let eye = [
                    p[0],
                    p[1] + EYE.min((self.nodes[i].roof - p[1]) * 0.9),
                    p[2],
                ];
                let near = [0, 1, 2].map(|k| eye[k] + (at[k] - eye[k]) * 0.9);
                self.field.ray(eye, near).is_none() || self.sees(i, (at, at))
            };
            let seen: Vec<usize> = found.iter().copied().filter(seeing).collect();
            if seen.is_empty() { found } else { seen }
        };
        found.into_iter().collect()
    }

    pub fn near_mover(&self, map: &Map, zone: &Zone) -> Option<Vec<usize>> {
        let mover = map.mover(&zone.name)?;
        let (lo, hi) = placed_box(&mover.mesh, zone.at, zone.turn);
        Some(self.near(lo.map(|v| v - USE), hi.map(|v| v + USE)))
    }

    pub fn outside(&self, z: &Zone) -> Vec<usize> {
        self.near(z.min.map(|v| v - STAND), z.max.map(|v| v + STAND))
            .into_iter()
            .filter(|&i| {
                let at = self.at(i);
                [0, 2]
                    .iter()
                    .any(|&k| at[k] < z.min[k] - RADIUS || at[k] > z.max[k] + RADIUS)
            })
            .collect()
    }

    pub fn cost_to(&self, zone: &Zone) -> f32 {
        let cost = |i: usize| self.nodes[i].cost;
        let around = self.around(zone).into_iter();
        around.map(cost).fold(f32::INFINITY, f32::min)
    }

    pub fn explore(&mut self, map: &Map, start: usize, rule: &Rule) {
        for node in &mut self.nodes {
            node.cost = f32::INFINITY;
            node.links = [NONE; 4];
        }
        self.ridden.clear();
        self.barrier = barrier(map, &rule.shut);
        let mut regions = regions(map, rule);
        let mut around: Vec<Vec<u32>> = vec![Vec::new(); self.nodes.len()];
        let mut members: Vec<Vec<usize>> = Vec::new();
        let mut total = 0;
        for (r, region) in regions.iter().enumerate() {
            let beside = |min, max| {
                let mut nodes = self.near(min, max);
                if let Some(sweep) = region.sweep {
                    nodes.retain(|&i| self.sees(i, sweep));
                }
                nodes
            };
            let inside = beside(region.min, region.max);
            total += inside.len();
            if total > MEMBERS_MAX {
                break;
            }
            let entry = region.entry.map(|(low, high)| beside(low, high));
            for &i in entry.as_ref().unwrap_or(&inside) {
                around[i].push(r as u32);
            }
            members.push(if region.goals.is_empty() {
                let falls = region.shaft.map(|(low, high)| self.floors_below(low, high));
                inside
                    .into_iter()
                    .chain(falls.unwrap_or_default())
                    .collect()
            } else {
                region
                    .goals
                    .iter()
                    .filter_map(|&g| self.nearest(g, 400.0))
                    .collect()
            });
        }
        let mut heap = BinaryHeap::new();
        self.nodes[start].cost = 0.0;
        heap.push((Reverse(0u64), start));
        while let Some((Reverse(rank), i)) = heap.pop() {
            let cost = self.nodes[i].cost;
            if rank > (cost * 16.0) as u64 {
                continue;
            }
            let here = self.at(i);
            let mut next: Vec<(usize, f32)> = Vec::new();
            let taken = around[i].iter().any(|&r| regions[r as usize].takes);
            let mut edge = [false; 8];
            for (w, way) in WAYS.into_iter().enumerate().filter(|_| !taken) {
                let long = CELL * ((way.0 * way.0 + way.1 * way.1) as f32).sqrt();
                let found = self.walks(i, way).filter(|&b| !self.barred(i, b));
                if let Some(b) = found {
                    next.push((b, long));
                    if w < 4 {
                        self.nodes[i].links[w] = b as u32;
                    }
                }
                edge[w] = found.is_none_or(|b| self.nodes[b].y < here[1] - STEP);
            }
            for hop in HOPS.into_iter().filter(|&hop| edge[beside(hop)]) {
                let land = self.leap(i, hop, rule.leap);
                let land = land.filter(|&b| !self.barred(i, b));
                next.extend(land.map(|b| (b, length(sub(self.at(b), here)))));
            }
            for &r in &around[i] {
                if !std::mem::replace(&mut regions[r as usize].open, true) {
                    self.ridden.insert(regions[r as usize].zone);
                    let far = |b: usize| length(sub(self.at(b), here));
                    next.extend(members[r as usize].iter().map(|&b| (b, far(b))));
                }
            }
            for (b, long) in next {
                if cost + long < self.nodes[b].cost {
                    self.nodes[b].cost = cost + long;
                    heap.push((Reverse(((cost + long) * 16.0) as u64), b));
                }
            }
        }
    }

    pub fn leaps(&self, a: usize, flat: f32) -> impl Iterator<Item = usize> {
        let edge = WAYS.map(|way| {
            let found = self.walks(a, way);
            found.is_none_or(|b| self.nodes[b].y < self.nodes[a].y - STEP)
        });
        let hops = HOPS.into_iter().filter(move |&hop| edge[beside(hop)]);
        hops.filter_map(move |hop| self.leap(a, hop, flat))
    }

    fn leap(&self, a: usize, way: (i32, i32), flat: f32) -> Option<usize> {
        self.landing(a, way, reach(flat, -TALL), |rise| reach(flat, rise))
    }

    fn landing(
        &self,
        a: usize,
        way: (i32, i32),
        limit: f32,
        most: impl Fn(f32) -> f32,
    ) -> Option<usize> {
        let here = self.at(a);
        let node = &self.nodes[a];
        let head = here[1] + JUMP.min(node.roof - here[1] - 1.0);
        let from = [here[0], head, here[2]];
        let stride = (way.0 as f32).hypot(way.1 as f32);
        let dir = [way.0 as f32 / stride, 0.0, way.1 as f32 / stride];
        let mut below = f32::INFINITY;
        for n in 1.. {
            let far = CELL * stride * n as f32;
            if far > limit {
                break;
            }
            let column = self.in_column(node.x as i32 + way.0 * n, node.z as i32 + way.1 * n);
            let mut open = column.rev().filter(|b| !self.later.contains_key(b));
            let floor = open.find(|&b| self.nodes[b].y <= head && self.nodes[b].roof > head);
            let Some(b) = floor else {
                below = f32::NEG_INFINITY;
                continue;
            };
            let level = self.nodes[b].y;
            let rise = level - here[1];
            let lands = rise >= -STEP || level > below + STEP;
            below = level;
            if n > 1 && lands {
                let clear = far <= most(rise) && self.field.free(from, dir, far) >= far;
                return clear.then_some(b);
            }
        }
        None
    }

    pub fn missing(&self, goals: &BTreeSet<usize>) -> Option<(usize, usize)> {
        let known = |i: usize| self.nodes[i].cost.is_finite();
        let mut cost = vec![u32::MAX; self.nodes.len()];
        let mut first: Vec<(u32, u32)> = vec![(NONE, NONE); self.nodes.len()];
        let mut heap = BinaryHeap::new();
        for i in self.reached() {
            cost[i] = 0;
            heap.push((Reverse(0u32), i));
        }
        while let Some((Reverse(rank), i)) = heap.pop() {
            if rank > cost[i] {
                continue;
            }
            if goals.contains(&i) {
                let (a, b) = first[i];
                return (a != NONE).then_some((a as usize, b as usize));
            }
            let here = self.at(i);
            let walks = WAYS.map(|way| self.walks(i, way));
            let mut next: Vec<(usize, u32)> = Vec::new();
            next.extend(walks.iter().flatten().map(|&b| (b, 1)));
            next.extend(self.leaps(i, LEAP).map(|b| (b, 12)));
            for hop in HOPS {
                let level = |b: usize| self.nodes[b].y >= here[1] - STEP;
                if walks[beside(hop)].is_some_and(level) {
                    continue;
                }
                next.extend(self.tall(i, hop).map(|(b, far)| {
                    let rise = (self.nodes[b].y - here[1]).max(0.0);
                    (b, 10_000 + (far + 4.0 * rise) as u32)
                }));
            }
            for (b, long) in next.into_iter().filter(|n| !known(n.0)) {
                let total = rank.saturating_add(long);
                if total < cost[b] {
                    cost[b] = total;
                    first[b] = match first[i] {
                        (NONE, _) => (i as u32, b as u32),
                        begun => begun,
                    };
                    heap.push((Reverse(total), b));
                }
            }
        }
        None
    }

    fn tall(&self, a: usize, way: (i32, i32)) -> Option<(usize, f32)> {
        let here = self.at(a);
        let node = &self.nodes[a];
        let stride = CELL * (way.0 as f32).hypot(way.1 as f32);
        (1..=(2.0 * WIDEST / stride) as i32).find_map(|n| {
            self.in_column(node.x as i32 + way.0 * n, node.z as i32 + way.1 * n)
                .find(|&b| {
                    let at = self.at(b);
                    let high = here[1].max(at[1]) + CROUCH;
                    let (from, to) = ([here[0], high, here[2]], [at[0], high, at[2]]);
                    (here[1] - STEP..=here[1] + TALL).contains(&at[1])
                        && high < node.roof
                        && self.field.ray(from, to).is_none()
                        && self.field.ray(to, from).is_none()
                })
                .map(|b| (b, stride * n as f32))
        })
    }

    pub fn between_walls(&self, node: usize, along_x: bool) -> Option<f32> {
        let mut from = self.at(node);
        from[1] += EYE;
        let way = if along_x {
            [0.0, 0.0, 1.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let far = 640.0;
        let sides = [way, way.map(|v: f32| -v)].map(|way| self.field.free(from, way, far));
        sides.iter().all(|&d| d < far).then(|| sides[0] + sides[1])
    }

    pub fn gap(&self, node: usize, way: usize) -> Option<f32> {
        let next = self.nodes[node].links[way];
        let drops = next == NONE || self.nodes[next as usize].y < self.nodes[node].y - STEP;
        let level = |rise: f32| if rise.abs() <= STEP { LEAP } else { 0.0 };
        let land = drops
            .then(|| self.landing(node, WAYS[way], LEAP, level))
            .flatten()?;
        let (a, b) = (self.at(node), self.at(land));
        Some((a[0] - b[0]).hypot(a[2] - b[2]) - CELL)
    }

    pub fn beyond(&self, node: usize) -> Vec<(usize, f32)> {
        let edge = WAYS.map(|way| {
            let found = self.walks(node, way);
            found.is_none_or(|b| self.nodes[b].y < self.nodes[node].y - STEP)
        });
        let far = |rise: f32| if rise <= LEDGE { WIDEST } else { 0.0 };
        let hops = HOPS.into_iter().filter(|&hop| edge[beside(hop)]);
        hops.filter_map(|hop| {
            let land = self.landing(node, hop, WIDEST, far)?;
            Some((land, self.across(node, land) - CELL))
        })
        .collect()
    }

    pub fn missing_step(&self, goals: &BTreeSet<usize>) -> Option<String> {
        let (from, to) = self.missing(goals)?;
        let spot = |i: usize| self.at(i).map(|v| v.round() as i64);
        let (across, rise) = (self.across(from, to), self.nodes[to].y - self.nodes[from].y);
        let why = if rise > LEDGE {
            format!("which is {rise:.0} higher, and he jumps up {LEDGE:.0} at most")
        } else {
            let up = if rise > 1.0 {
                format!(" and {rise:.0} up")
            } else {
                String::new()
            };
            format!(
                "{across:.0} across{up}, where a jump covers {:.0} and a sprint {:.0}",
                reach(LEAP, rise),
                reach(SPRINT, rise)
            )
        };
        Some(format!(
            "The way ends at {:?}: next comes {:?}, {why}",
            spot(from),
            spot(to)
        ))
    }

    pub fn across(&self, a: usize, b: usize) -> f32 {
        let way = sub(self.at(b), self.at(a));
        way[0].hypot(way[2])
    }

    pub fn patch(&self, from: usize, most: usize) -> BTreeSet<usize> {
        let mut out = BTreeSet::from([from]);
        let mut todo = vec![from];
        while let Some(i) = todo.pop()
            && out.len() < most
        {
            let near = WAYS[..4].iter().filter_map(|&way| self.walks(i, way));
            for b in near.collect::<Vec<_>>() {
                if out.insert(b) {
                    todo.push(b);
                }
            }
        }
        out
    }

    pub fn flight(&self, node: usize, way: usize) -> Option<(f32, f32, f32, f32)> {
        let from = self.at(node);
        let (x, z) = (WAYS[way].0 as f32, WAYS[way].1 as f32);
        let mut level = from[1];
        let mut risers: Vec<(f32, f32)> = Vec::new();
        for n in 1..512 {
            let far = n as f32 * 4.0;
            if far - risers.last().map_or(0.0, |r| r.0) > 160.0 {
                break;
            }
            let floor = self
                .field
                .heights(from[0] + x * far, from[2] + z * far)
                .into_iter()
                .rfind(|&(y, i)| y <= level + STEP && self.field.triangles[i].normal[1] >= FLOOR);
            let Some((floor, triangle)) = floor else {
                break;
            };
            if floor < level - 4.0 || self.field.triangles[triangle].normal[1] < 0.99 {
                break;
            }
            if floor - level >= 4.0 {
                risers.push((far, floor - level));
            }
            level = floor;
        }
        if risers.len() < 3 {
            return None;
        }
        let middle = |mut values: Vec<f32>| {
            values.sort_by(f32::total_cmp);
            values[values.len() / 2]
        };
        let rise = middle(risers.iter().map(|r| r.1).collect());
        let run = middle(risers.windows(2).map(|r| r[1].0 - r[0].0).collect());
        let along = from[0] * x + from[2] * z + risers[0].0;
        Some((rise, run, risers.len() as f32, along))
    }

    pub fn floor_light(&self, map: &Map, node: usize) -> Option<f32> {
        let image = map.lightmap.as_ref()?;
        let triangle = self.nodes[node].triangle as usize;
        if triangle >= map.mesh.triangles.len() {
            return None;
        }
        Some(floor_light(&map.mesh, image, triangle, self.at(node)))
    }
}

pub(crate) fn floor_light(mesh: &Mesh, image: &Image, triangle: usize, at: Vec3) -> f32 {
    let c = mesh.corners(triangle);
    let area = |a: Vec3, b: Vec3, c: Vec3| cross(sub(b, a), sub(c, a))[1];
    let whole = area(c[0].at, c[1].at, c[2].at);
    let parts = [
        area(at, c[1].at, c[2].at) / whole,
        area(c[0].at, at, c[2].at) / whole,
        area(c[0].at, c[1].at, at) / whole,
    ];
    let uv = [0, 1].map(|i| (0..3).map(|n| c[n].light_uv[i] * parts[n]).sum::<f32>());
    brightness(image.near(uv))
}

impl crate::Lit {
    pub fn dark_floor(&self, geometry: &crate::Geometry) -> Option<f32> {
        let mesh = &self.mesh;
        let solid = geometry
            .faces
            .iter()
            .filter(|f| f.texture != "sky" && !passable(&f.texture, &f.spec));
        let mut triangles = Vec::new();
        for face in solid {
            let end = face.first.saturating_add(face.count) as usize;
            for i in face.first as usize..end.min(mesh.triangles.len()) {
                triangles.extend(Triangle::new(mesh.corners(i).map(|v| v.at), i));
            }
        }
        if triangles.is_empty() {
            return None;
        }
        let field = Field::sorted(triangles, mesh.min, mesh.max);
        let span = sub(mesh.max, mesh.min);
        let along = |i: usize| {
            let count = (span[i] / CELL).ceil().clamp(1.0, 128.0);
            let step = span[i] / count;
            (0..count as usize).map(move |n| mesh.min[i] + (n as f32 + 0.5) * step)
        };
        let (mut dark, mut total) = (0usize, 0usize);
        for x in along(0) {
            for z in along(2) {
                let mut previous = None;
                for (y, index) in field.heights(x, z) {
                    let floor = &field.triangles[index];
                    if floor.normal[1] < FLOOR || previous == Some(y.round()) {
                        continue;
                    }
                    previous = Some(y.round());
                    let eye = [x, y + EYE, z];
                    if field.ray([x, y + 1.0, z], [x, y + STAND, z]).is_some()
                        || WAYS[..4].iter().any(|&(dx, dz)| {
                            let end = [x + dx as f32 * RADIUS, eye[1], z + dz as f32 * RADIUS];
                            field.ray(eye, end).is_some()
                        })
                    {
                        continue;
                    }
                    let light = floor_light(mesh, &self.image, floor.index, [x, y, z]);
                    dark += usize::from(light < 0.25);
                    total += 1;
                }
            }
        }
        (total > 0).then(|| dark as f32 / total as f32)
    }
}

pub fn brightness([r, g, b, _]: [u8; 4]) -> f32 {
    (0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b)) / 255.0
}

impl Image {
    pub fn shade(&self) -> f32 {
        let sum: f64 = self.pixels.iter().map(|&p| f64::from(brightness(p))).sum();
        (sum / self.pixels.len().max(1) as f64) as f32
    }
}

fn platforms(map: &Map) -> Field {
    let mut triangles = Vec::new();
    for zone in map.zones_of("mover").filter(|z| platform(&z.kind)) {
        if let Some(mover) = map.mover(&zone.name) {
            placed_triangles(&mover.mesh, zone.at, zone.turn, &mut triangles);
        }
    }
    triangles.retain(|t| t.normal[1] >= FLOOR);
    Field::sorted(triangles, map.mesh.min, map.mesh.max)
}

fn ends(map: &Map) -> Vec<Triangle> {
    let mut out = Vec::new();
    for (index, zone) in map.zones.iter().enumerate() {
        if !zone.is("mover", "destpathvator_trig") || !zone.link.is_empty() {
            continue;
        }
        let last = map.mover_path(&zone.name).and_then(|p| p.frames.last());
        if let (Some(mover), Some(last)) = (map.mover(&zone.name), last) {
            let from = out.len();
            placed_triangles(&mover.mesh, last.at, last.turn, &mut out);
            out[from..].iter_mut().for_each(|t| t.index = index);
        }
    }
    out.retain(|t| t.normal[1] >= FLOOR);
    out
}

fn barrier(map: &Map, shut: &BTreeSet<usize>) -> Option<Field> {
    let mut triangles = Vec::new();
    let closed = shut.iter().filter_map(|&i| map.zones.get(i));
    for zone in closed.chain(map.zones.iter().filter(|z| fixed(z))) {
        if let Some(mover) = map.mover(&zone.name)
            && !passable(&zone.skin, zone.text("extra"))
        {
            placed_triangles(&mover.mesh, zone.at, zone.turn, &mut triangles);
        }
    }
    (!triangles.is_empty()).then(|| Field::sorted(triangles, map.mesh.min, map.mesh.max))
}

fn regions(map: &Map, rule: &Rule) -> Vec<Region> {
    let grown = |min: Vec3, max: Vec3, side: f32, down: f32, up: f32| Region {
        min: [min[0] - side, min[1] - down, min[2] - side],
        max: [max[0] + side, max[1] + up, max[2] + side],
        zone: usize::MAX,
        entry: None,
        goals: Vec::new(),
        shaft: None,
        sweep: None,
        open: false,
        takes: false,
    };
    let targets = |zone: &Zone| {
        map.zones
            .iter()
            .filter(|z| z.tag == zone.sends && zone.sends != 0)
            .take(GOALS_MAX)
            .map(|z| z.at)
            .collect::<Vec<_>>()
    };
    let mut out = Vec::new();
    for (index, zone) in map.zones.iter().enumerate() {
        if rule.shut.contains(&index) {
            continue;
        }
        let known = out.len();
        let kind = zone.kind.as_str();
        match zone.spec.as_str() {
            "mover" => {
                let Some(mover) = map.mover(&zone.name) else {
                    continue;
                };
                let (mut min, mut max) = placed_box(&mover.mesh, zone.at, zone.turn);
                if fixed(zone) && max[1] - min[1] > STEP {
                    continue;
                }
                if let Some(path) = map.mover_path(&zone.name) {
                    for frame in &path.frames {
                        let (low, high) = placed_box(&mover.mesh, frame.at, frame.turn);
                        for axis in 0..3 {
                            min[axis] = min[axis].min(low[axis]);
                            max[axis] = max[axis].max(high[axis]);
                        }
                    }
                }
                if kind == "airplank" {
                    out.push(grown(min, max, 1500.0, 1500.0, 1500.0));
                } else if kind == "teleport" {
                    out.push(Region {
                        goals: targets(zone),
                        ..grown(min, max, 64.0, 64.0, 64.0)
                    });
                } else {
                    let rest = placed_box(&mover.mesh, zone.at, zone.turn);
                    let waits = kind == "vator"
                        && rule.called.as_ref().is_some_and(|c| !c.contains(&index))
                        || kind == "destpathvator_trig" && rule.called.is_some();
                    let near = grown(rest.0, rest.1, 96.0, STEP, JUMP);
                    let stand = if platform(kind) { STEP } else { 0.0 };
                    out.push(Region {
                        shaft: platform(kind).then_some(rest),
                        sweep: Some((min, [max[0], max[1] + stand, max[2]])),
                        entry: waits.then_some((near.min, near.max)),
                        ..grown(min, max, 96.0, STEP, JUMP)
                    });
                }
            }
            "zone" if kind == "telezone" => out.push(Region {
                takes: takes(zone) && !targets(zone).is_empty(),
                goals: targets(zone),
                ..grown(zone.min, zone.max, 0.0, STAND, 0.0)
            }),
            "zone" if swimming(kind) => out.push(grown(zone.min, zone.max, 128.0, 32.0, 200.0)),
            "zone" if kind.contains("nograv") => {
                out.push(grown(zone.min, zone.max, 96.0, 64.0, 200.0));
            }
            "actor" if kind == "jumpblob" => out.push(grown(zone.at, zone.at, 700.0, 200.0, 900.0)),
            "sharedeco" if kind == "ladder" => {
                out.push(grown(zone.at, zone.at, 160.0, 700.0, 700.0))
            }
            _ => {}
        }
        if let Some(region) = out.get_mut(known) {
            region.zone = index;
        }
    }
    for s in map.surfaces.iter().filter(|s| s.skin == "ladderwall") {
        out.push(grown(s.min, s.max, 128.0, 64.0, 200.0));
    }
    out
}
