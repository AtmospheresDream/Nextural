use crate::check::pickup;
use crate::field::{FLOOR, length, placed_box};
use crate::map::{Map, Surface, Vec3, Zone, read_map, stock_maps, stock_shades};
use crate::plan::Room;
use crate::vector::sub;
use crate::walk::{
    CELL, CROUCH, EYE, JUMP, LEAP, NONE, RADIUS, STAND, STEP, USE, WALK_SPEED, Walk, brightness,
};
use nxparse::gamedata;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

pub type Stats = Value;

const NARROW: f32 = 512.0;
const ROOM_CELLS: usize = 64;
const LONGEST: f32 = 4096.0;
const NEAR_SECRET: f32 = 256.0;
const AROUND: f32 = 1024.0;
pub const DIFFICULTIES: [(&str, i64); 7] = [
    ("visitor", 1),
    ("pushover", 2),
    ("warrior", 4),
    ("dominator", 8),
    ("subjugator", 16),
    ("maxed", 32),
    ("not_that_maxed", 128),
];

const HEALTH: [(&str, f32); 5] = [
    ("food_soda", 20.0),
    ("food_burger", 30.0),
    ("food_sixpack", 120.0),
    ("item_chocbar", 200.0),
    ("item_heart", 500.0),
];
const FIRST_AID: f32 = 100.0;
const ARMOUR: [(&str, f32); 3] = [
    ("armor_low", 100.0),
    ("armor_med", 200.0),
    ("armor_high", 300.0),
];
pub fn given(kind: &str) -> Option<(&'static str, f32)> {
    let of = |what, table: &[(&str, f32)]| Some((what, table.iter().find(|r| r.0 == kind)?.1));
    of("health", &HEALTH)
        .or_else(|| of("armour", &ARMOUR))
        .or_else(|| of("health_when_used", &[("item_healthkit", FIRST_AID)]))
}

pub const AMMUNITION: [(&str, &str, f32, f32); 18] = [
    ("gun_pistol", "pistol", 20.0, 39.0),
    ("gun_shotgun", "shells", 20.0, 117.0),
    ("gun_subgun", "bullets", 30.0, 19.0),
    ("gun_remote", "tnt", 1.0, 370.0),
    ("gun_launcher", "grenades", 6.0, 170.0),
    ("gun_flame", "gasoline", 60.0, 80.0),
    ("gun_bloop", "charge", 50.0, 290.0),
    ("ammo_pistol", "pistol", 20.0, 39.0),
    ("ammo_shell", "shells", 20.0, 117.0),
    ("ammo_shell3", "shells", 3.0, 117.0),
    ("ammo_mach", "bullets", 50.0, 19.0),
    ("ammo_remote", "tnt", 5.0, 370.0),
    ("ammo_grenade", "grenades", 6.0, 170.0),
    ("ammo_grenade3", "grenades", 1.0, 170.0),
    ("ammo_grenadebox", "grenades", 8.0, 170.0),
    ("ammo_flame", "gasoline", 20.0, 80.0),
    ("ammo_tripmine", "mines", 3.0, 250.0),
    ("ammo_bloop", "charge", 20.0, 290.0),
];
pub const BOX: [(&str, f32, f32); 8] = [
    ("pistol", 30.0, 39.0),
    ("shells", 10.0, 117.0),
    ("bullets", 60.0, 19.0),
    ("tnt", 5.0, 370.0),
    ("grenades", 13.0, 170.0),
    ("gasoline", 40.0, 80.0),
    ("mines", 3.0, 250.0),
    ("charge", 20.0, 290.0),
];

fn num(v: f32) -> Value {
    if v.is_finite() {
        json!((f64::from(v) * 1000.0).round() / 1000.0)
    } else {
        Value::Null
    }
}

fn triple(v: Vec3) -> Value {
    v.map(num).into_iter().collect()
}

#[derive(Default)]
struct Spread(Vec<(f32, f32)>);

impl Spread {
    fn add(&mut self, value: f32, weight: f32) {
        if value.is_finite() && weight > 0.0 {
            self.0.push((value, weight));
        }
    }

    fn middle(mut self) -> f32 {
        self.0.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.0.get(self.0.len() / 2).map_or(f32::NAN, |v| v.0)
    }

    fn json(mut self) -> Value {
        if self.0.is_empty() {
            return Value::Null;
        }
        self.0.sort_by(|a, b| a.0.total_cmp(&b.0));
        let total: f64 = self.0.iter().map(|v| f64::from(v.1)).sum();
        let at = |share: f64| {
            let mut sum = 0.0;
            let past = |v: &&(f32, f32)| {
                sum += f64::from(v.1);
                sum >= share * total
            };
            num(self
                .0
                .iter()
                .find(past)
                .or(self.0.last())
                .map_or(f32::NAN, |v| v.0))
        };
        json!({
            "least": num(self.0[0].0),
            "p10": at(0.1),
            "median": at(0.5),
            "p90": at(0.9),
            "most": num(self.0[self.0.len() - 1].0),
        })
    }
}

impl FromIterator<f32> for Spread {
    fn from_iter<I: IntoIterator<Item = f32>>(values: I) -> Self {
        let mut out = Self::default();
        values.into_iter().for_each(|v| out.add(v, 1.0));
        out
    }
}

pub fn measure(map: &Map) -> Stats {
    measured(map, &mut Walk::explored(map))
}

pub fn measure_rooms(map: &Map, rooms: &[Room]) -> Stats {
    let mut walk = Walk::explored(map);
    let rooms = named(map, &walk, rooms);
    let mut out = measured(map, &mut walk);
    out["named_rooms"] = rooms;
    out
}

fn named(map: &Map, walk: &Walk, rooms: &[Room]) -> Value {
    let seen = shades(map);
    let row = |room: &Room| {
        let cells: Vec<usize> = walk
            .reached()
            .filter(|&i| room.outline.holds(walk.at(i)))
            .collect();
        let light = |i: usize| {
            let light = walk.floor_light(map, i).filter(|_| !glows(map, walk, i))?;
            Some((light, shade(&seen, walk, i)))
        };
        let lights: Vec<(f32, Option<f32>)> = cells.iter().filter_map(|&i| light(i)).collect();
        let count = |test: &dyn Fn(&Zone) -> bool| {
            let inside = |z: &&Zone| z.thing() && test(z) && room.outline.holds(z.at);
            map.zones.iter().filter(inside).count()
        };
        json!({
            "room": room.name,
            "floor_light": num(lights.iter().map(|l| l.0).collect::<Spread>().middle()),
            "floor_seen": num(lights.iter().filter_map(|l| Some(l.0 * l.1?)).collect::<Spread>().middle()),
            "walked_area": num(cells.len() as f32 * CELL * CELL),
            "seconds_from_start": num(cells.iter().map(|&i| walk.nodes[i].cost).fold(f32::INFINITY, f32::min) / WALK_SPEED),
            "enemies": count(&Zone::opponent),
            "waiting": count(&|z| z.opponent() && z.waiting_enemy()),
            "pickups": count(&|z| pickup(&z.kind)),
        })
    };
    rooms.iter().map(row).collect()
}

fn shades(map: &Map) -> Vec<Option<f32>> {
    let mut out = vec![None; map.mesh.triangles.len()];
    for s in &map.surfaces {
        let shade = map.shades.get(&s.skin.to_ascii_lowercase()).copied();
        let end = (s.first.saturating_add(s.count) as usize).min(out.len());
        if let Some(run) = out.get_mut(s.first as usize..end) {
            run.fill(shade);
        }
    }
    out
}

fn glows(map: &Map, walk: &Walk, node: usize) -> bool {
    let triangle = walk.nodes[node].triangle;
    let on = |s: &&Surface| (s.first..s.first.saturating_add(s.count)).contains(&triangle);
    let surface = map.surfaces.iter().find(on);
    surface.is_some_and(|s| s.spec.contains("unlit"))
}

fn shade(shades: &[Option<f32>], walk: &Walk, node: usize) -> Option<f32> {
    *shades.get(walk.nodes[node].triangle as usize)?
}

fn measured(map: &Map, walk: &mut Walk) -> Stats {
    let space = Space::new(walk);
    let route = map
        .exits()
        .map(|e| walk.cost_to(e))
        .filter(|c| c.is_finite())
        .fold(f32::NAN, f32::max);
    let kinds = |test: &dyn Fn(&Zone) -> bool| map.zones.iter().filter(|z| test(z)).count();
    let mut stats = json!({
        "name": map.name,
        "counts": {
            "triangles": map.mesh.triangles.len(),
            "vertices": map.mesh.vertices.len(),
            "surfaces": map.surfaces.len(),
            "rows": map.zones.len(),
            "things": kinds(&|z| z.thing()),
            "movers": kinds(&|z| z.spec == "mover"),
            "scenery": kinds(&|z| z.spec == "sharedeco" || z.spec == "actdeco"),
            "lights": kinds(&|z| z.spec == "light"),
            "vis_boxes": kinds(&|z| z.is("zone", "vis")),
            "triggers": kinds(&|z| z.spec == "zone" && z.kind.contains("trig")),
            "secrets": kinds(&|z| z.is("zone", "secret")),
            "keys": kinds(&|z| z.spec == "item" && z.kind.ends_with("key")),
            "key_doors": kinds(&|z| z.spec == "mover" && z.kind.starts_with("keydoor")),
        },
        "kinds": {"movers": kinds_of(map, "mover"), "zones": kinds_of(map, "zone")},
        "size": triple(sub(map.mesh.max, map.mesh.min)),
        "walk": {
            "area": num(walk.reached().count() as f32 * CELL * CELL),
            "route": num(route),
            "route_seconds": num(route / WALK_SPEED),
        },
        "doors": doors(map),
        "corridors": space.corridors(walk),
        "rooms": space.rooms(walk),
        "stairs": stairs(walk),
        "jumps": jumps(walk),
        "lifts": lifts(map),
        "enemies": enemies(map, walk, &space, route),
        "secrets": secrets(map),
        "supplies": supplies(map, walk, &space),
        "light": light(map, walk, &space),
        "textures": textures(map),
    });
    if foes(map).any(Zone::waiting_enemy)
        && let Some(start) = walk.start
    {
        stats["enemies"]["first_seconds"] =
            num(crate::progress::first_fight(map, walk, start) / WALK_SPEED);
    }
    stats
}

pub(crate) fn at_place(map: &Map, at: Vec3) -> Value {
    let walk = Walk::explored(map);
    let space = Space::new(&walk);
    let Some(id) = walk
        .under(at, 64.0)
        .map(|i| space.group[i])
        .filter(|&id| id != NONE)
    else {
        return Value::Null;
    };
    let id = id as usize;
    let inside = |z: &&Zone| {
        let node = walk.under(z.at, 64.0);
        node.is_some_and(|i| space.group[i] == id as u32)
    };
    let there: Vec<&Zone> = foes(map).filter(inside).collect();
    let mut out = space.shape(&walk, id).json();
    let around: Spread = space.groups[id]
        .cells
        .iter()
        .filter(|&&i| length(sub(walk.at(i), at)) <= AROUND)
        .filter_map(|&i| walk.floor_light(map, i))
        .collect();
    out["light"] = num(around.middle());
    out["ways"] = json!(space.ways(&walk, id));
    out["enemies"] = json!(there.len());
    out["waiting"] = json!(there.iter().filter(|z| z.waiting_enemy()).count());
    out["enemy_health"] = num(there.iter().filter_map(|z| enemy_health(&z.kind)).sum());
    out["pickups"] = json!(
        map.zones
            .iter()
            .filter(|z| z.thing() && pickup(&z.kind))
            .filter(inside)
            .count()
    );
    out
}

pub fn enemy_health(kind: &str) -> Option<f32> {
    kind.strip_prefix("beast_")?;
    gamedata::keys()
        .find(|k| k.section == kind && k.key == "health")
        .map(|k| k.vanilla as f32)
}

fn lifts(map: &Map) -> Value {
    let (mut travel, mut speed, mut side) = <(Spread, Spread, Spread)>::default();
    for zone in map.zones_of("mover").filter(|z| z.kind.contains("vator")) {
        let (Some(mover), Some(path)) = (map.mover(&zone.name), map.mover_path(&zone.name)) else {
            continue;
        };
        let (min, max) = placed_box(&mover.mesh, zone.at, zone.turn);
        let across = (max[0] - min[0]).min(max[2] - min[2]);
        let heights: Vec<f32> = path.frames.iter().map(|f| f.at[1]).collect();
        let low = heights.iter().copied().fold(f32::INFINITY, f32::min);
        let high = heights.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        if across < 4.0 * RADIUS || high - low <= STEP {
            continue;
        }
        let mut steps: Vec<f32> = heights
            .windows(2)
            .map(|h| (h[1] - h[0]).abs())
            .filter(|s| *s > 0.01)
            .collect();
        steps.sort_by(f32::total_cmp);
        let rate = match zone.number("speed") as f32 {
            0.0 => 1.0,
            v => v,
        };
        travel.add(high - low, 1.0);
        speed.add(steps[steps.len() / 2] * rate * 60.0, 1.0);
        side.add(across, 1.0);
    }
    json!({
        "count": travel.0.len(),
        "travel": travel.json(),
        "speed": speed.json(),
        "side": side.json(),
    })
}

fn doors(map: &Map) -> Value {
    struct Leaf {
        min: Vec3,
        max: Vec3,
        way: Vec3,
        seconds: f32,
    }
    let mut leaves: Vec<Leaf> = Vec::new();
    for zone in map.zones_of("mover") {
        if !zone.kind.contains("door") || zone.kind.contains("energy") {
            continue;
        }
        let Some(mover) = map.mover(&zone.name) else {
            continue;
        };
        let (min, max) = placed_box(&mover.mesh, zone.at, zone.turn);
        let mut leaf = Leaf {
            min,
            max,
            way: [0.0; 3],
            seconds: f32::NAN,
        };
        if let Some(path) = map.mover_path(&zone.name)
            && let (Some(first), Some(last)) = (path.frames.first(), path.frames.last())
        {
            leaf.way = sub(last.at, first.at);
            let speed = match zone.kind.as_str() {
                "closedoor" => 2.0,
                "fastdoor" => 3.0,
                _ => 1.0,
            } * match zone.number("speed") as f32 {
                0.0 => 1.0,
                v => v,
            };
            leaf.seconds = path.frames.len() as f32 / speed / 60.0;
        }
        leaves.push(leaf);
    }
    let mut openings: Vec<(Vec3, Vec3)> = Vec::new();
    for leaf in &leaves {
        let near = |a: Vec3, b: Vec3| (0..3).all(|i| a[i] <= b[i] + 8.0);
        let flat = |min: Vec3, max: Vec3| max[0] - min[0] < max[2] - min[2];
        match openings.iter_mut().find(|(min, max)| {
            near(leaf.min, *max)
                && near(*min, leaf.max)
                && flat(leaf.min, leaf.max) == flat(*min, *max)
        }) {
            Some((min, max)) => {
                for i in 0..3 {
                    min[i] = min[i].min(leaf.min[i]);
                    max[i] = max[i].max(leaf.max[i]);
                }
            }
            None => openings.push((leaf.min, leaf.max)),
        }
    }
    let side = |(min, max): &(Vec3, Vec3)| (max[0] - min[0], max[2] - min[2]);
    let mut ways: BTreeMap<&str, usize> = BTreeMap::new();
    for leaf in &leaves {
        let [x, y, z] = leaf.way;
        let way = match () {
            () if length(leaf.way) < 1.0 => "swings or stays",
            () if y.abs() >= x.hypot(z) && y > 0.0 => "up",
            () if y.abs() >= x.hypot(z) => "down",
            () => "sideways",
        };
        *ways.entry(way).or_default() += 1;
    }
    let slides = || leaves.iter().map(|l| length(l.way)).filter(|v| *v >= 1.0);
    json!({
        "openings": openings.len(),
        "leaves": leaves.len(),
        "width": openings.iter().map(|o| side(o).0.max(side(o).1)).collect::<Spread>().json(),
        "height": openings.iter().map(|(min, max)| max[1] - min[1]).collect::<Spread>().json(),
        "thickness": openings.iter().map(|o| side(o).0.min(side(o).1)).collect::<Spread>().json(),
        "travel": slides().collect::<Spread>().json(),
        "seconds": leaves.iter().map(|l| l.seconds).collect::<Spread>().json(),
        "ways": ways,
    })
}

pub(crate) struct Space {
    width: Vec<[f32; 2]>,
    group: Vec<u32>,
    groups: Vec<Group>,
}

struct Group {
    narrow: bool,
    cells: Vec<usize>,
}

struct Shape {
    short: f32,
    long: f32,
    height: f32,
    area: f32,
}

impl Shape {
    fn json(&self) -> Value {
        json!({
            "short_side": num(self.short),
            "long_side": num(self.long),
            "height": num(self.height),
            "area": num(self.area),
        })
    }
}

impl Space {
    pub(crate) fn room_of(&self, node: usize) -> Option<usize> {
        let id = *self.group.get(node)?;
        (id != NONE && self.is_room(id as usize)).then_some(id as usize)
    }

    pub(crate) fn centres(&self, walk: &Walk) -> Vec<(usize, Vec3)> {
        let centre = |id: usize| {
            let cells = &self.groups[id].cells;
            let middle = |axis: usize| {
                cells.iter().map(|&i| walk.at(i)[axis]).sum::<f32>() / cells.len() as f32
            };
            let (x, z) = (middle(0), middle(2));
            let gap = |i: usize| (walk.at(i)[0] - x).hypot(walk.at(i)[2] - z);
            let nearest = cells.iter().min_by(|&&a, &&b| gap(a).total_cmp(&gap(b)));
            nearest.map(|&i| (id, walk.at(i)))
        };
        (0..self.groups.len())
            .filter(|&id| self.is_room(id))
            .filter_map(centre)
            .collect()
    }

    pub(crate) fn new(walk: &Walk) -> Self {
        let count = walk.nodes.len();
        let mut runs = vec![[1u32; 4]; count];
        for (way, forward) in [true, false, true, false].into_iter().enumerate() {
            let mut visit = |i: usize| {
                let next = walk.nodes[i].links[way];
                if next != NONE {
                    runs[i][way] = runs[next as usize][way] + 1;
                }
            };
            if forward {
                (0..count).rev().for_each(&mut visit);
            } else {
                (0..count).for_each(&mut visit);
            }
        }
        let width: Vec<[f32; 2]> = runs
            .iter()
            .map(|r| {
                [[r[0], r[1]], [r[2], r[3]]].map(|[a, b]| ((a + b - 1) as f32 * CELL).min(LONGEST))
            })
            .collect();
        let narrow = |i: usize| {
            let [x, z] = width[i];
            x.min(z) <= NARROW && x.max(z) >= 2.0 * x.min(z)
        };
        let mut out = Self {
            group: vec![NONE; count],
            groups: Vec::new(),
            width: Vec::new(),
        };
        for first in walk.reached() {
            if out.group[first] != NONE {
                continue;
            }
            let id = out.groups.len() as u32;
            let kind = narrow(first);
            let mut cells = vec![first];
            out.group[first] = id;
            let mut next = 0;
            while next < cells.len() {
                let i = cells[next];
                next += 1;
                for link in walk.nodes[i].links {
                    if link == NONE {
                        continue;
                    }
                    let to = link as usize;
                    let level = (walk.nodes[to].y - walk.nodes[i].y).abs() <= STEP;
                    if level && out.group[to] == NONE && narrow(to) == kind {
                        out.group[to] = id;
                        cells.push(to);
                    }
                }
            }
            out.groups.push(Group {
                narrow: kind,
                cells,
            });
        }
        out.width = width;
        out
    }

    fn passage(&self, walk: &Walk, group: &Group) -> Option<(f32, f32)> {
        if !group.narrow || group.cells.len() < 8 {
            return None;
        }
        let mut across: Vec<f32> = group
            .cells
            .iter()
            .filter_map(|&i| walk.between_walls(i, self.width[i][0] > self.width[i][1]))
            .collect();
        if across.len() * 2 < group.cells.len() {
            return None;
        }
        across.sort_by(f32::total_cmp);
        let width = across[across.len() / 2];
        Some((width, group.cells.len() as f32 * CELL * CELL / width))
    }

    fn headroom(walk: &Walk, group: &Group) -> f32 {
        let mut heights: Vec<f32> = group
            .cells
            .iter()
            .map(|&i| walk.nodes[i].roof - walk.nodes[i].y)
            .collect();
        heights.sort_by(f32::total_cmp);
        heights[heights.len() / 2]
    }

    fn corridors(&self, walk: &Walk) -> Value {
        let (mut width, mut height, mut long, mut gaps) =
            <(Spread, Spread, Spread, Spread)>::default();
        let mut count = 0;
        for group in &self.groups {
            match self.passage(walk, group) {
                Some((w, l)) if l >= 2.0 * w => {
                    count += 1;
                    width.add(w, 1.0);
                    height.add(Self::headroom(walk, group), 1.0);
                    long.add(l, 1.0);
                }
                Some((w, _)) => gaps.add(w, 1.0),
                None => {}
            }
        }
        json!({
            "count": count,
            "width": width.json(),
            "height": height.json(),
            "length": long.json(),
            "gap_width": gaps.json(),
        })
    }

    fn is_room(&self, id: usize) -> bool {
        !self.groups[id].narrow && self.groups[id].cells.len() >= ROOM_CELLS
    }

    fn shape(&self, walk: &Walk, id: usize) -> Shape {
        let group = &self.groups[id];
        let mut low = [f32::INFINITY; 2];
        let mut high = [f32::NEG_INFINITY; 2];
        for &i in &group.cells {
            let at = walk.at(i);
            for (side, axis) in [0, 2].into_iter().enumerate() {
                low[side] = low[side].min(at[axis]);
                high[side] = high[side].max(at[axis]);
            }
        }
        let [x, z] = [0, 1].map(|i| high[i] - low[i] + CELL);
        Shape {
            short: x.min(z),
            long: x.max(z),
            height: Self::headroom(walk, group),
            area: group.cells.len() as f32 * CELL * CELL,
        }
    }

    fn holds(&self, walk: &Walk, zone: &Zone) -> Option<usize> {
        let id = self.group[walk.under(zone.at, 64.0)?];
        (id != NONE && self.is_room(id as usize)).then_some(id as usize)
    }

    fn light(&self, map: &Map, walk: &Walk, id: usize) -> Spread {
        let cells = &self.groups[id].cells;
        cells
            .iter()
            .filter_map(|&i| walk.floor_light(map, i))
            .collect()
    }

    fn leads_on(&self, walk: &Walk, id: u32, first: usize) -> bool {
        let mut seen = BTreeSet::from([first]);
        let mut next = vec![first];
        while let Some(i) = next.pop() {
            if seen.len() >= ROOM_CELLS {
                return true;
            }
            for link in walk.nodes[i].links {
                let to = link as usize;
                if link != NONE && self.group[to] != id && seen.insert(to) {
                    next.push(to);
                }
            }
        }
        false
    }

    fn ways(&self, walk: &Walk, id: usize) -> usize {
        let edge: BTreeSet<(i32, i32)> = self.groups[id]
            .cells
            .iter()
            .filter(|&&i| {
                walk.nodes[i].links.into_iter().any(|link| {
                    link != NONE
                        && self.group[link as usize] != id as u32
                        && self.leads_on(walk, id as u32, link as usize)
                })
            })
            .map(|&i| (walk.nodes[i].x as i32, walk.nodes[i].z as i32))
            .collect();
        let mut left = edge;
        let mut count = 0;
        while let Some(first) = left.pop_first() {
            count += 1;
            let mut next = vec![first];
            while let Some((x, z)) = next.pop() {
                for dx in -2..=2 {
                    for dz in -2..=2 {
                        if left.remove(&(x + dx, z + dz)) {
                            next.push((x + dx, z + dz));
                        }
                    }
                }
            }
        }
        count
    }

    fn rooms(&self, walk: &Walk) -> Value {
        let (mut short, mut long, mut height, mut area) =
            <(Spread, Spread, Spread, Spread)>::default();
        let ids: Vec<usize> = (0..self.groups.len())
            .filter(|&i| self.is_room(i))
            .collect();
        for &id in &ids {
            let shape = self.shape(walk, id);
            short.add(shape.short, 1.0);
            long.add(shape.long, 1.0);
            height.add(shape.height, 1.0);
            area.add(shape.area, 1.0);
        }
        json!({
            "count": ids.len(),
            "short_side": short.json(),
            "long_side": long.json(),
            "height": height.json(),
            "area": area.json(),
        })
    }
}

fn stairs(walk: &Walk) -> Value {
    type Flight = (f32, f32, f32, usize);
    let mut flights: BTreeMap<(usize, i32, i32), Flight> = BTreeMap::new();
    let mut ramps = 0usize;
    for i in walk.reached() {
        let n = &walk.nodes[i];
        if n.up < 0.99 {
            ramps += 1;
        }
        for way in 0..4 {
            let next = n.links[way] as usize;
            if n.links[way] == NONE || !(4.0..=STEP).contains(&(walk.nodes[next].y - n.y)) {
                continue;
            }
            let mut back = i;
            let lower = (0..5).any(|_| {
                let behind = walk.nodes[back].links[way ^ 1];
                if behind != NONE {
                    back = behind as usize;
                }
                n.y - walk.nodes[back].y >= 4.0
            });
            if lower {
                continue;
            }
            if let Some((rise, run, steps, first)) = walk.flight(i, way) {
                let key = (
                    way,
                    (first / 16.0).round() as i32,
                    (n.y / 8.0).round() as i32,
                );
                let flight = flights.entry(key).or_insert((rise, run, steps, 0));
                flight.3 += 1;
            }
        }
    }
    let flights: Vec<_> = flights.values().filter(|f| f.3 >= 2).collect();
    json!({
        "flights": flights.len(),
        "rise": flights.iter().map(|f| f.0).collect::<Spread>().json(),
        "run": flights.iter().map(|f| f.1).collect::<Spread>().json(),
        "steps": flights.iter().map(|f| f.2).collect::<Spread>().json(),
        "width": flights.iter().map(|f| f.3 as f32 * CELL).collect::<Spread>().json(),
        "ramp_share": num(ramps as f32 / walk.reached().count().max(1) as f32),
    })
}

fn jumps(walk: &Walk) -> Value {
    let mut gaps = Spread::default();
    let mut ledges = Spread::default();
    for i in walk.reached() {
        for way in 0..4 {
            let next = walk.nodes[i].links[way];
            if next != NONE {
                let rise = walk.nodes[next as usize].y - walk.nodes[i].y;
                if rise > STEP && rise <= JUMP {
                    ledges.add(rise, 1.0);
                }
            }
            if let Some(gap) = walk.gap(i, way) {
                gaps.add(gap, 1.0);
            }
        }
    }
    json!({
        "gap_cells": gaps.0.len(),
        "gap": gaps.json(),
        "ledge_cells": ledges.0.len(),
        "ledge": ledges.json(),
    })
}

fn foes(map: &Map) -> impl Iterator<Item = &Zone> {
    map.zones.iter().filter(|z| z.opponent())
}

fn kinds_of(map: &Map, spec: &str) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for zone in map.zones_of(spec) {
        *out.entry(zone.kind.clone()).or_default() += 1;
    }
    out
}

fn secrets(map: &Map) -> Value {
    let places: Vec<&Zone> = map
        .zones
        .iter()
        .filter(|z| z.is("zone", "secret"))
        .collect();
    let goods: Vec<&Zone> = map
        .zones
        .iter()
        .filter(|z| z.thing() && pickup(&z.kind))
        .collect();
    let beside = |place: &Zone, thing: &Zone| {
        (0..3).all(|i| {
            (place.min[i] - NEAR_SECRET..=place.max[i] + NEAR_SECRET).contains(&thing.at[i])
        })
    };
    let holding = |place: &&&Zone| goods.iter().any(|g| beside(place, g));
    json!({
        "count": places.len(),
        "with_pickup": num(places.iter().filter(holding).count() as f32 / places.len() as f32),
        "pickups": goods.iter().filter(|g| places.iter().any(|p| beside(p, g))).count(),
    })
}

fn first_seconds<'a>(walk: &Walk, zones: impl Iterator<Item = &'a Zone>) -> Value {
    let cost = |z: &Zone| {
        walk.under(z.at, 64.0)
            .map_or(f32::INFINITY, |i| walk.nodes[i].cost)
    };
    num(zones.map(cost).fold(f32::INFINITY, f32::min) / WALK_SPEED)
}

fn enemies(map: &Map, walk: &Walk, space: &Space, route: f32) -> Value {
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    let mut rooms: BTreeMap<usize, (usize, f32)> = BTreeMap::new();
    let (mut health, mut elsewhere) = (0.0, 0usize);
    let mut unknown: Vec<&str> = Vec::new();
    for zone in foes(map) {
        *kinds.entry(&zone.kind).or_default() += 1;
        let own = enemy_health(&zone.kind);
        match own {
            Some(hp) => health += hp,
            None => unknown.push(&zone.kind),
        }
        if let Some(id) = space.holds(walk, zone) {
            let room = rooms.entry(id).or_default();
            room.0 += 1;
            room.1 += own.unwrap_or(0.0);
        } else {
            elsewhere += 1;
        }
    }
    unknown.sort_unstable();
    unknown.dedup();
    let count: usize = kinds.values().sum();
    let share_on: serde_json::Map<String, Value> = DIFFICULTIES
        .iter()
        .map(|&(name, bit)| {
            let there = foes(map).filter(|z| z.skill & bit != 0);
            (
                name.to_owned(),
                num(there.count() as f32 / count.max(1) as f32),
            )
        })
        .collect();
    let (mut short, mut long, mut height, mut area, mut each, mut ways, mut light, mut hold) =
        <(
            Spread,
            Spread,
            Spread,
            Spread,
            Spread,
            Spread,
            Spread,
            Spread,
        )>::default();
    for (&id, &(n, hp)) in &rooms {
        let shape = space.shape(walk, id);
        short.add(shape.short, 1.0);
        long.add(shape.long, 1.0);
        height.add(shape.height, 1.0);
        area.add(shape.area, 1.0);
        each.add(shape.area / n as f32, 1.0);
        ways.add(space.ways(walk, id) as f32, 1.0);
        light.add(space.light(map, walk, id).middle(), 1.0);
        hold.add(hp, 1.0);
    }
    json!({
        "count": count,
        "kinds": kinds,
        "health": num(health),
        "without_known_health": unknown,
        "rooms_with_enemies": rooms.len(),
        "per_room": rooms.values().map(|r| r.0 as f32).collect::<Spread>().json(),
        "outside_rooms": elsewhere,
        "per_minute": num(count as f32 / (route / WALK_SPEED / 60.0)),
        "area_each": num(walk.reached().count() as f32 * CELL * CELL / count as f32),
        "waiting": foes(map).filter(|z| z.waiting_enemy()).count(),
        "first_seconds": first_seconds(walk, foes(map)),
        "share_on": share_on,
        "fights": {
            "short_side": short.json(),
            "long_side": long.json(),
            "height": height.json(),
            "area": area.json(),
            "area_each": each.json(),
            "ways": ways.json(),
            "light": light.json(),
            "health": hold.json(),
        },
    })
}

pub(crate) fn worth() -> Value {
    let health = HEALTH.iter().map(|r| (r.0, r.1));
    let rounds = AMMUNITION.iter().map(|r| (r.0, r.2 * r.3));
    health
        .chain([("item_healthkit", FIRST_AID)])
        .chain(rounds)
        .map(|(kind, much)| (kind.to_owned(), num(much)))
        .collect::<serde_json::Map<_, _>>()
        .into()
}

fn supplies(map: &Map, walk: &Walk, space: &Space) -> Value {
    let guarded: BTreeSet<usize> = foes(map).filter_map(|z| space.holds(walk, z)).collect();
    let offered: Vec<&Zone> = map
        .zones
        .iter()
        .filter(|z| z.thing() && pickup(&z.kind))
        .collect();
    let beside = offered
        .iter()
        .filter(|z| space.holds(walk, z).is_some_and(|id| guarded.contains(&id)))
        .count();
    let guns_there = offered
        .iter()
        .copied()
        .filter(|z| z.kind.starts_with("gun_"));
    let first_gun = first_seconds(walk, guns_there);
    let mut rounds: BTreeMap<&str, f32> = BTreeMap::new();
    let mut guns: BTreeMap<&str, usize> = BTreeMap::new();
    let (mut health, mut armour, mut damage, mut count) = (0.0, 0.0, 0.0, 0usize);
    let mut foes = 0.0;
    for zone in map.zones.iter().filter(|z| z.thing()) {
        let kind = zone.kind.as_str();
        foes += zone
            .opponent()
            .then(|| enemy_health(kind))
            .flatten()
            .unwrap_or(0.0);
        count += usize::from(pickup(kind));
        let worth = |table: &[(&str, f32)]| {
            let same = |row: &&(&str, f32)| row.0 == kind;
            table.iter().find(same).map_or(0.0, |r| r.1)
        };
        health += if kind.starts_with("food_soda") {
            HEALTH[0].1
        } else if kind == "item_healthkit" {
            FIRST_AID
        } else {
            worth(&HEALTH)
        };
        armour += worth(&ARMOUR);
        if kind.starts_with("gun_") {
            *guns.entry(kind).or_default() += 1;
        }
        if let Some(&(_, name, n, each)) = AMMUNITION.iter().find(|r| r.0 == kind) {
            *rounds.entry(name).or_default() += n;
            damage += n * each;
        }
        if kind == "ammo_box" {
            for (name, n, each) in BOX {
                *rounds.entry(name).or_default() += n;
                damage += n * each;
            }
        }
    }
    let rounds: serde_json::Map<String, Value> = rounds
        .iter()
        .map(|(k, v)| ((*k).to_owned(), num(*v)))
        .collect();
    json!({
        "pickups": count,
        "in_rooms_with_enemies": num(beside as f32 / count.max(1) as f32),
        "first_gun_seconds": first_gun,
        "health": num(health),
        "armour": num(armour),
        "guns": guns,
        "rounds": rounds,
        "ammunition_damage": num(damage),
        "health_per_100_enemy_health": num(health * 100.0 / foes),
        "ammunition_per_enemy_health": num(damage / foes),
    })
}

fn light(map: &Map, walk: &Walk, space: &Space) -> Value {
    let floors: Spread = walk
        .reached()
        .filter_map(|i| walk.floor_light(map, i))
        .collect();
    let shades = shades(map);
    let seen: Spread = walk
        .reached()
        .filter_map(|i| Some(walk.floor_light(map, i)? * shade(&shades, walk, i)?))
        .collect();
    let mut all = Spread::default();
    if let Some(image) = &map.lightmap {
        for i in 0..map.mesh.triangles.len() {
            let c = map.mesh.corners(i);
            let area = length(crate::vector::cross(
                sub(c[1].at, c[0].at),
                sub(c[2].at, c[0].at),
            ));
            let uv = [0, 1].map(|a| (c[0].light_uv[a] + c[1].light_uv[a] + c[2].light_uv[a]) / 3.0);
            all.add(brightness(image.near(uv)), area);
        }
    }
    json!({
        "lightmap": map.lightmap.as_ref().map(|i| [i.width, i.height]),
        "floors": floors.json(),
        "seen": seen.json(),
        "rooms": (0..space.groups.len())
            .filter(|&id| space.is_room(id))
            .map(|id| space.light(map, walk, id).middle())
            .collect::<Spread>()
            .json(),
        "surfaces": all.json(),
    })
}

fn textures(map: &Map) -> Value {
    let mut units = Spread::default();
    let mut skins: BTreeMap<&str, (f32, Spread)> = BTreeMap::new();
    let mut total = 0.0;
    for s in &map.surfaces {
        let end = s.first.saturating_add(s.count) as usize;
        for i in s.first as usize..end.min(map.mesh.triangles.len()) {
            let c = map.mesh.corners(i);
            let twice = length(crate::vector::cross(
                sub(c[1].at, c[0].at),
                sub(c[2].at, c[0].at),
            ));
            let uv = |n: usize| [c[n].uv[0] - c[0].uv[0], c[n].uv[1] - c[0].uv[1]];
            let (a, b) = (uv(1), uv(2));
            let repeat = (twice / (a[0] * b[1] - a[1] * b[0]).abs()).sqrt();
            if twice <= 0.01 || !repeat.is_finite() || repeat > 65_536.0 {
                continue;
            }
            total += twice / 2.0;
            units.add(repeat, twice);
            let entry = skins.entry(&s.skin).or_default();
            entry.0 += twice / 2.0;
            entry.1.add(repeat, twice);
        }
    }
    let count = skins.len();
    let mut skins: Vec<_> = skins.into_iter().collect();
    skins.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
    skins.truncate(12);
    json!({
        "count": count,
        "units_per_repeat": units.json(),
        "most_used": skins
            .into_iter()
            .map(|(skin, (area, repeat))| json!({
                "skin": skin,
                "share": num(area / total),
                "units_per_repeat": repeat.json()["median"],
            }))
            .collect::<Value>(),
    })
}

const DEFINITIONS: [(&str, &str); 52] = [
    (
        "least, p10, median, p90, most",
        "the spread of the values: the smallest, the one a tenth of the way up, the middle one, the one nine tenths up, the largest",
    ),
    (
        "summary",
        "the spread over the fifteen episode levels e1m1 to e5m3 of each number below. For a number that is itself a spread, such as doors.width.median, it is the spread of the levels' medians",
    ),
    (
        "walk grid",
        "the level is sampled every 32 units. A cell counts when it has a floor with a normal of 0.63 or more, 96 units of height and 64 of width. The player gets from cell to cell by steps up to 145 (a jump), drops, jumps of up to 850 between ledges, lifts, ladders, water and teleports. Closed and locked doors are treated as open",
    ),
    (
        "counts",
        "rows and records as they stand in the level's files. things: actor and item rows. scenery: sharedeco and actdeco rows; the props of a plan are part of the walls and not counted here. triggers: zones whose type contains trig, so lava, slime, water and secrets are not among them. secrets: zones of type secret. keys, key_doors: item rows that end in key, and mover rows that start with keydoor",
    ),
    ("size", "x, y and z size of the mesh"),
    (
        "kinds.movers, zones",
        "number of mover rows and of zone rows of each type",
    ),
    (
        "walk.area",
        "floor the walk grid reaches from the start, in square units",
    ),
    (
        "walk.route",
        "shortest way over the walk grid from the start to the exit; the farthest exit when there are several. It ignores keys and locks, so a player walks farther",
    ),
    (
        "walk.route_seconds",
        "walk.route at the walking speed of 897 units a second",
    ),
    (
        "doors.leaves",
        "mover rows whose type contains door, without force fields",
    ),
    (
        "doors.openings",
        "leaves that touch each other and lie in one plane count as one opening",
    ),
    (
        "doors.width, height, thickness",
        "size of the closed opening: the longer side on the floor, the height, the shorter side",
    ),
    (
        "doors.travel",
        "distance between the first and last frame of a leaf's path",
    ),
    (
        "doors.seconds",
        "time to open: path frames / (speed x 60), where closedoor runs at 2 and fastdoor at 3 times the speed",
    ),
    ("doors.ways", "direction the leaves move in when they open"),
    (
        "corridors",
        "connected cells that are at most 512 wide one way and at least twice as far the other way, when most of them have a wall on both sides at eye height and the piece is at least twice as long as wide",
    ),
    (
        "corridors.width, height, length",
        "middle distance between the walls, middle headroom, and area divided by width, of each corridor",
    ),
    (
        "corridors.gap_width",
        "distance between the walls of the shorter narrow pieces: doorways, and gaps beside pillars",
    ),
    (
        "rooms",
        "connected cells that are not narrow, where every step is at most 96 high and the area is at least 256 x 256",
    ),
    (
        "rooms.short_side, long_side",
        "sides of the box around the room's cells",
    ),
    (
        "rooms.height",
        "middle headroom over the room's cells. Under an open sky it reaches to the sky surface",
    ),
    ("rooms.area", "floor of the room in square units"),
    (
        "stairs.flights",
        "runs of three or more flat steps that each rise 4 to 96, at least 64 wide",
    ),
    (
        "stairs.rise, run, steps, width",
        "middle height and depth of a flight's steps, their number, and the width of the flight",
    ),
    (
        "stairs.ramp_share",
        "share of the reached floor that slopes, with a normal below 0.99",
    ),
    (
        "jumps.gap",
        "distance from a ledge to the nearest floor straight ahead that is at most 96 higher or lower, up to 850. One value per 32 units of ledge, whether or not the way needs the jump",
    ),
    (
        "jumps.ledge",
        "height of ledges from 96 to 145, which need a jump. One value per 32 units",
    ),
    (
        "lifts",
        "mover rows whose type contains vator, whose path climbs more than 96 and whose shorter side is at least 128",
    ),
    (
        "lifts.travel, speed, side",
        "height of the path, middle speed in units a second while it moves, and shorter side of the platform",
    ),
    (
        "enemies.count, kinds",
        "actor rows whose type starts with beast_, for all difficulties together",
    ),
    (
        "enemies.health",
        "sum of their starting health without mods, before the difficulty changes it",
    ),
    (
        "enemies.per_room",
        "enemies standing in, or floating above, each room that has any",
    ),
    (
        "enemies.outside_rooms",
        "enemies that stand in none of the measured rooms, because they are in a corridor, on stairs or a ledge, on a mover, or in a space too small to be a room",
    ),
    (
        "enemies.per_minute",
        "enemies.count for each minute of walk.route_seconds. A player takes longer, so compare it between levels only",
    ),
    ("enemies.area_each", "walk.area divided by enemies.count"),
    (
        "enemies.first_seconds, supplies.first_gun_seconds",
        "shortest walk from the start to the floor below the nearest enemy or gun, at 897 units a second",
    ),
    (
        "enemies.share_on",
        "share of all enemy rows that appear on each difficulty, from the bits of skill",
    ),
    (
        "enemies.fights",
        "the rooms that hold an enemy: their sides, headroom, area, area for each enemy, middle floor light and the sum of the enemies' health",
    ),
    (
        "enemies.fights.ways",
        "ways out: separate stretches of the room's edge from which the player gets to at least 256 x 256 of other floor without crossing the room",
    ),
    (
        "supplies.health",
        "health of all food and hearts, and 100 for each first-aid kit",
    ),
    (
        "secrets.with_pickup, pickups",
        "share of the secret zones with a pick-up in them or within 256, and the number of those pick-ups",
    ),
    (
        "supplies.in_rooms_with_enemies",
        "share of the pick-ups that lie in a room that holds an enemy",
    ),
    (
        "supplies.rounds",
        "rounds of each kind in all guns, ammunition and ammo boxes, as given to a player who owns every gun",
    ),
    (
        "supplies.ammunition_damage",
        "rounds x damage: pistol 39, shell 117, bullet 19, TNT 370, grenade 170, gasoline 80, mine 250, charge 290. Every shot is taken to hit once",
    ),
    (
        "supplies.health_per_100_enemy_health",
        "supplies.health x 100 / enemies.health",
    ),
    (
        "supplies.ammunition_per_enemy_health",
        "supplies.ammunition_damage / enemies.health",
    ),
    (
        "light.floors, surfaces",
        "brightness of the baked light from 0 to 1 (0.2126 red + 0.7152 green + 0.0722 blue), on the reached floor cells, and over all triangles by area",
    ),
    ("light.rooms", "middle brightness of the floor of each room"),
    (
        "light.seen",
        "how bright the floor looks: its light times the average brightness of its texture. This is what the player sees; light.floors leaves the texture out",
    ),
    (
        "named_rooms",
        "one row for each room of the plan, by its name: middle floor light without floors that glow by themselves, the same times the texture, the floor the player can reach in it, the seconds of walking from the start until he is in it with every door open, and the enemies and pick-ups inside",
    ),
    (
        "textures.units_per_repeat",
        "length of one repeat of the texture on each triangle, by area: the root of area / texture area",
    ),
    (
        "textures.most_used",
        "the twelve textures with the largest share of the area",
    ),
];

pub fn measure_stock(game_dir: &Path) -> Result<Value, String> {
    let maps = stock_maps(game_dir)?;
    let shades = stock_shades(game_dir, |_| true)?;
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<(&str, Result<Value, String>)>> = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().div_ceil(4));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(stock) = maps.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let stats = read_map(&stock.path).map(|map| measure(&map.shaded(&shades)));
                    if let Ok(mut done) = done.lock() {
                        done.push((&stock.name, stats));
                    }
                }
            });
        }
    });
    let done = done.into_inner().map_err(|e| e.to_string())?;
    let mut unread = Vec::new();
    let mut done: Vec<Value> = done
        .into_iter()
        .filter_map(|(name, stats)| {
            stats
                .map_err(|reason| unread.push(json!({"name": name, "reason": reason})))
                .ok()
        })
        .collect();
    done.sort_by_key(|m| m["name"].as_str().unwrap_or_default().to_owned());
    let mut values: BTreeMap<String, Spread> = BTreeMap::new();
    let whole: Vec<&Value> = done
        .iter()
        .filter(|m| campaign(m["name"].as_str().unwrap_or_default()))
        .collect();
    for map in &whole {
        gather(map, "", &mut values);
    }
    let summary: serde_json::Map<String, Value> =
        values.into_iter().map(|(k, v)| (k, v.json())).collect();
    let words = |rows: &[(&str, &str)]| -> serde_json::Map<String, Value> {
        rows.iter()
            .map(|&(k, v)| (k.to_owned(), json!(v)))
            .collect()
    };
    Ok(json!({
        "format": 1,
        "definitions": words(&DEFINITIONS),
        "player": {
            "width": RADIUS * 2.0,
            "height": STAND,
            "height_crouched": CROUCH,
            "eye": EYE,
            "step": STEP,
            "jump_height": JUMP,
            "jump_length": LEAP,
            "jump_length_sprinting": 1200.0,
            "use_reach": USE,
            "walk_speed": WALK_SPEED,
            "sprint_speed": 1615.0,
            "steepest_floor": num(FLOOR),
            "health": 200.0,
        },
        "summary_of": whole.iter().map(|m| m["name"].clone()).collect::<Value>(),
        "summary": summary,
        "maps": done,
        "unread": unread,
    }))
}

fn campaign(name: &str) -> bool {
    matches!(
        name.as_bytes(),
        [b'm', b'a', b'p', b'_', b'e', b'1'..=b'5', b'm', b'1'..=b'3']
    )
}

fn gather(value: &Value, path: &str, out: &mut BTreeMap<String, Spread>) {
    match value {
        Value::Number(n) => {
            let n = n.as_f64().unwrap_or(f64::NAN) as f32;
            out.entry(path.to_owned()).or_default().add(n, 1.0);
        }
        Value::Object(fields) => {
            for (name, field) in fields {
                if !matches!(name.as_str(), "kinds" | "guns") {
                    let path = if path.is_empty() {
                        name.clone()
                    } else {
                        format!("{path}.{name}")
                    };
                    gather(field, &path, out);
                }
            }
        }
        _ => {}
    }
}

const TABLE: [(&str, &str, usize); 17] = [
    ("triangles", "/counts/triangles", 0),
    ("things", "/counts/things", 0),
    ("route s", "/walk/route_seconds", 0),
    ("door w", "/doors/width/median", 0),
    ("door h", "/doors/height/median", 0),
    ("corr w", "/corridors/width/median", 0),
    ("room", "/rooms/short_side/median", 0),
    ("room l", "/rooms/long_side/median", 0),
    ("rise", "/stairs/rise/median", 0),
    ("run", "/stairs/run/median", 0),
    ("enemies", "/enemies/count", 0),
    ("a room", "/enemies/per_room/median", 0),
    ("health", "/supplies/health_per_100_enemy_health", 1),
    ("ammo", "/supplies/ammunition_per_enemy_health", 1),
    ("light", "/light/floors/median", 2),
    ("texture", "/textures/units_per_repeat/median", 0),
    ("secrets", "/counts/secrets", 0),
];

pub fn table(stock: &Value) -> String {
    let mut out = format!("{:<14}", "map");
    for (title, ..) in TABLE {
        out += &format!("{title:>10}");
    }
    out.push('\n');
    let mut row = |name: &str, value: &dyn Fn(&str) -> Option<f64>| {
        out += &format!("{name:<14}");
        for (_, path, places) in TABLE {
            out += &match value(path) {
                Some(v) => format!("{v:>10.places$}"),
                None => format!("{:>10}", "-"),
            };
        }
        out.push('\n');
    };
    for map in stock["maps"].as_array().into_iter().flatten() {
        let name = map["name"].as_str().unwrap_or_default();
        row(name, &|path| map.pointer(path)?.as_f64());
    }
    for part in ["p10", "median", "p90"] {
        row(&format!("({part})"), &|path| {
            let key = path.trim_start_matches('/').replace('/', ".");
            stock["summary"][key][part].as_f64()
        });
    }
    out
}
