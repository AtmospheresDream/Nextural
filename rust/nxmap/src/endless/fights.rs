use super::prizes;
use super::space::{Area, Floor, Rng, Role, Room, Spot, Way};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Style {
    Close,
    Leap,
    Far,
    Herd,
    Air,
    Large,
}

struct Beast {
    kind: &'static str,
    health: i64,
    hit: i64,
    from: u32,
    style: Style,
}

const fn beast(kind: &'static str, health: i64, hit: i64, from: u32, style: Style) -> Beast {
    Beast {
        kind,
        health,
        hit,
        from,
        style,
    }
}

const BEASTS: [Beast; 42] = [
    beast("beast_hollow", 60, 27, 1, Style::Herd),
    beast("beast_brute", 170, 31, 1, Style::Close),
    beast("beast_fembrute", 150, 31, 1, Style::Far),
    beast("beast_sawbot", 110, 39, 2, Style::Herd),
    beast("beast_jumpbrute", 250, 31, 2, Style::Leap),
    beast("beast_minibrute", 380, 18, 3, Style::Close),
    beast("beast_femmach", 150, 31, 3, Style::Far),
    beast("beast_insect", 150, 51, 3, Style::Herd),
    beast("beast_greenbrute", 190, 130, 4, Style::Close),
    beast("beast_gunbot", 120, 17, 2, Style::Far),
    beast("beast_spiderclimb", 220, 130, 4, Style::Herd),
    beast("beast_shotbrute", 250, 45, 4, Style::Far),
    beast("beast_flamebrute", 230, 31, 5, Style::Close),
    beast("beast_orbbot", 360, 31, 5, Style::Air),
    beast("beast_jumpbrutemach", 250, 40, 6, Style::Leap),
    beast("beast_dino", 490, 37, 6, Style::Leap),
    beast("beast_femshot", 260, 45, 6, Style::Far),
    beast("beast_skull", 190, 83, 7, Style::Air),
    beast("beast_minibloop", 490, 31, 7, Style::Close),
    beast("beast_femflame", 150, 9, 7, Style::Close),
    beast("beast_jumpbruteshot", 260, 45, 8, Style::Leap),
    beast("beast_lizard", 380, 31, 8, Style::Close),
    beast("beast_rocketbot", 250, 130, 9, Style::Far),
    beast("beast_femrocket", 230, 130, 9, Style::Far),
    beast("beast_bloop", 1100, 39, 9, Style::Large),
    beast("beast_biginsect", 900, 51, 10, Style::Large),
    beast("beast_jumpbruteflame", 260, 9, 10, Style::Leap),
    beast("beast_jumpbrutelaunch", 230, 110, 11, Style::Leap),
    beast("beast_launchbrute", 250, 110, 11, Style::Far),
    beast("beast_invader", 280, 31, 11, Style::Air),
    beast("beast_lizardred", 380, 110, 12, Style::Close),
    beast("beast_rocketslug_small", 700, 35, 12, Style::Large),
    beast("beast_jumpbruteinvis", 250, 40, 13, Style::Leap),
    beast("beast_plasmbot", 120, 40, 13, Style::Far),
    beast("beast_launchbot", 300, 130, 14, Style::Far),
    beast("beast_femhoming", 150, 70, 14, Style::Far),
    beast("beast_dinoshade", 490, 50, 15, Style::Leap),
    beast("beast_undead", 300, 90, 16, Style::Close),
    beast("beast_floater", 2300, 68, 17, Style::Air),
    beast("beast_rocketslug", 1900, 67, 18, Style::Large),
    beast("beast_brainsucker", 2900, 57, 21, Style::Large),
    beast("beast_waspbrute", 5950, 31, 26, Style::Large),
];

const BOSSES: [(&str, i64); 4] = [
    ("beast_frogboss", 3300),
    ("beast_brainsuckerboss", 5170),
    ("beast_waspbrute", 5950),
    ("beast_hunter", 13000),
];

const MASKS: [(i64, u32); 6] = [
    (255, 43),
    (254, 13),
    (252, 8),
    (248, 12),
    (240, 12),
    (224, 12),
];
const ON_FLOOR: usize = 96;
const IN_ROOM: usize = 14;
const SIDE_EACH: i64 = 420;
const MOUTH: i32 = 640;
const DEEPEST: u32 = 5000;
pub const PATIENCE: [i32; 2] = [2 * 60 * 60, 5 * 60 * 60];
const HELP: i32 = 30 * 60;
const WASTED: i64 = 100;
const FRESH: i64 = 107;

impl Beast {
    fn strength(&self) -> i64 {
        self.health * (60 + self.hit) / 60
    }

    fn side(&self) -> i32 {
        match self.style {
            Style::Large => 320,
            Style::Air => 256,
            _ => 128,
        }
    }

    fn height(&self) -> i32 {
        match self.style {
            Style::Large | Style::Air => 384,
            _ => 208,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Idea {
    Guards,
    Gallery,
    Swarm,
    Leapers,
    Giant,
    Flight,
}

struct Closet {
    inside: Spot,
    angle: i32,
}

pub struct Need {
    pub room: usize,
    pub health: [i64; 3],
    pub work: [i64; 3],
    pub hard: bool,
}

struct Masks([i64; 6]);

impl Masks {
    fn next(&mut self) -> i64 {
        let mut best = 0;
        for (i, mask) in MASKS.iter().enumerate() {
            self.0[i] += i64::from(mask.1);
            if self.0[i] > self.0[best] {
                best = i;
            }
        }
        self.0[best] -= 100;
        MASKS[best].0
    }
}

fn apart(a: Spot, b: Spot) -> i64 {
    let (x, z) = (i64::from(a[0] - b[0]), i64::from(a[2] - b[2]));
    x * x + z * z
}

fn square(n: i32) -> i64 {
    i64::from(n) * i64::from(n)
}

fn facing(from: Spot, to: Spot) -> i32 {
    let (x, z) = (to[0] - from[0], to[2] - from[2]);
    if x.abs() > z.abs() {
        if x < 0 { 90 } else { -90 }
    } else if z < 0 {
        0
    } else {
        180
    }
}

fn turned(angle: i32) -> i32 {
    match angle {
        0 => 90,
        90 => 180,
        180 => -90,
        _ => 0,
    }
}

pub fn mouths(level: &Floor, room: usize) -> Vec<Spot> {
    level
        .ways_of(room)
        .map(|l| l.mouths[usize::from(l.to == room)])
        .collect()
}

pub fn entry(level: &Floor, room: usize) -> Option<(usize, Spot)> {
    level
        .ways_of(room)
        .map(|l| {
            if l.to == room {
                (l.from, l.mouths[1])
            } else {
                (l.to, l.mouths[0])
            }
        })
        .min_by_key(|&(other, _)| (level.rooms.get(other).map_or(u32::MAX, |r| r.step), other))
}

fn budget(floor: u32) -> i64 {
    420 + 150 * i64::from(floor.min(DEEPEST))
}

fn weight(role: Role) -> i64 {
    match role {
        Role::Fight => 100,
        Role::Key => 120,
        Role::Arena => 220,
        Role::Boss => 60,
        _ => 0,
    }
}

fn capacity(room: &Room) -> usize {
    let side = |a: usize| i64::from(room.area.max[a]) - i64::from(room.area.min[a]);
    let each = side(0).max(0) * side(2).max(0) / (SIDE_EACH * SIDE_EACH);
    (each as usize).clamp(2, IN_ROOM)
}

struct Scene {
    masks: Masks,
    placed: usize,
    limit: usize,
    sight: Sight,
}

struct Cast {
    actors: Vec<Value>,
    health: [i64; 3],
    work: [i64; 3],
}

impl Cast {
    fn count(&mut self, health: i64, mask: i64) {
        let at = match mask {
            252..=255 => 0,
            248 => 1,
            _ => 2,
        };
        self.health[at] += health;
        self.work[at] += health + WASTED;
    }
}

fn suited(
    floor: u32,
    room: &Room,
    styles: &[Style],
    want: i64,
    met: &[&'static str],
    rng: &mut Rng,
) -> Option<&'static Beast> {
    let side = (0..3)
        .step_by(2)
        .map(|a| room.area.max[a] - room.area.min[a])
        .min()
        .unwrap_or(0);
    let head = room.area.max[1] - room.area.min[1];
    let mut able: Vec<&Beast> = BEASTS
        .iter()
        .filter(|b| b.from <= floor && styles.contains(&b.style))
        .filter(|b| match b.style {
            Style::Large => side >= 1024 && head >= 448,
            Style::Air => side >= 768 && (head >= 576 || room.open_sky),
            _ => true,
        })
        .collect();
    let times = |b: &Beast| met.iter().filter(|m| **m == b.kind).count() as i64;
    able.sort_by_key(|b| {
        (
            (b.strength() - want).abs() + times(b) * want.max(200) / 2,
            b.from,
        )
    });
    let newest = able.iter().map(|b| b.from).max()?;
    if newest == floor
        && let Some(b) = able
            .iter()
            .find(|b| b.from == newest && times(b) == 0 && b.strength() <= want * 3)
    {
        return Some(b);
    }
    able.truncate(4);
    rng.pick(&able).copied()
}

struct Sight {
    open: Vec<[i32; 4]>,
    marks: Vec<[i32; 2]>,
}

impl Sight {
    fn of_start(level: &Floor) -> Self {
        let flat = |a: &Area| [a.min[0], a.min[2], a.max[0], a.max[2]];
        let mut out = Self {
            open: level.rooms.iter().map(|r| flat(&r.area)).collect(),
            marks: Vec::new(),
        };
        out.open.extend(level.windows.iter().map(flat));
        for link in &level.links {
            out.open.extend(link.halls.iter().map(flat));
            let half = link.width / 2;
            for leg in link.path.windows(2) {
                if let [a, b] = leg {
                    let along = usize::from(a[0] == b[0]) * 2;
                    let mut part = [
                        a[0].min(b[0]),
                        a[2].min(b[2]),
                        a[0].max(b[0]),
                        a[2].max(b[2]),
                    ];
                    let side = 1 - along / 2;
                    part[side] -= half;
                    part[side + 2] += half;
                    out.open.push(part);
                }
            }
        }
        let Some(home) = level.rooms.iter().position(|r| r.role == Role::Start) else {
            return out;
        };
        for link in level.ways_of(home) {
            let (at, next) = if link.from == home {
                (link.mouths[0], link.path.get(1))
            } else {
                (link.mouths[1], link.path.iter().rev().nth(1))
            };
            let across = usize::from(next.is_none_or(|n| n[0] != at[0]));
            for part in -4..=4 {
                let mut mark = [at[0], at[2]];
                mark[across] += (link.width / 2 - 8) * part / 4;
                out.marks.push(mark);
            }
        }
        if let Some(room) = level.rooms.get(home) {
            for window in &level.windows {
                let (w, r) = (flat(window), flat(&room.area));
                if (0..2).all(|a| w[a] <= r[a + 2] + 8 && r[a] <= w[a + 2] + 8) {
                    for part in 0..=4 {
                        out.marks.push([0, 1].map(|a| {
                            let long = (w[2] - w[0] > w[3] - w[1]) == (a == 0);
                            if long {
                                w[a] + (w[a + 2] - w[a]) * part / 4
                            } else {
                                i32::midpoint(w[a], w[a + 2])
                            }
                        }));
                    }
                }
            }
        }
        out
    }

    fn reaches(&self, from: Spot) -> bool {
        self.marks.iter().any(|to| {
            let by = [to[0] - from[0], to[1] - from[2]];
            let steps = by[0].abs().max(by[1].abs()) / 32 + 1;
            (0..=steps).all(|i| {
                let (x, z) = (from[0] + by[0] * i / steps, from[2] + by[1] * i / steps);
                self.open
                    .iter()
                    .any(|o| o[0] <= x && x <= o[2] && o[1] <= z && z <= o[3])
            })
        })
    }
}

fn choose_spot(
    room: &Room,
    beast: &Beast,
    avoid: &[Spot],
    others: &[Spot],
    sight: &Sight,
    high: bool,
    rng: &mut Rng,
) -> Option<Spot> {
    let spots = room.spots(beast.side(), beast.height());
    let floor = room.floor();
    let raised: Vec<Spot> = spots.iter().copied().filter(|s| s[1] > floor).collect();
    let pool = if high && !raised.is_empty() {
        raised
    } else {
        spots
    };
    let clear = |s: &Spot| {
        avoid
            .iter()
            .map(|m| apart(*s, *m))
            .min()
            .unwrap_or(i64::MAX)
    };
    let lonely = |s: &Spot| {
        others
            .iter()
            .map(|m| apart(*s, *m))
            .min()
            .unwrap_or(i64::MAX)
    };
    let gap = square(beast.side() + 96);
    let mut good: Vec<Spot> = pool
        .iter()
        .copied()
        .filter(|s| clear(s) >= square(MOUTH) && lonely(s) >= gap)
        .collect();
    if good.is_empty() {
        good = pool
            .into_iter()
            .filter(|s| clear(s) >= square(MOUTH / 2) && lonely(s) >= gap / 2)
            .filter(|s| !sight.reaches(*s))
            .collect();
        good.sort_by_key(|s| -clear(s));
        good.truncate(8);
    }
    while !good.is_empty() {
        let at = good.swap_remove(rng.below(good.len() as u32) as usize);
        if !sight.reaches(at) {
            return Some(at);
        }
    }
    None
}

fn ideas(floor: u32, room: &Room, rng: &mut Rng, last: Option<Idea>) -> Idea {
    let head = room.area.max[1] - room.area.min[1];
    let side = (0..3)
        .step_by(2)
        .map(|a| room.area.max[a] - room.area.min[a])
        .min()
        .unwrap_or(0);
    let mut bag = vec![Idea::Guards, Idea::Guards, Idea::Gallery, Idea::Swarm];
    if floor >= 2 {
        bag.extend([Idea::Gallery, Idea::Gallery, Idea::Leapers]);
    }
    if !room.stands.is_empty() && floor >= 2 {
        bag.extend([Idea::Gallery; 3]);
    }
    if floor >= 9 && side >= 1024 {
        bag.extend([Idea::Giant, Idea::Giant]);
    }
    if floor >= 5 && side >= 768 && (head >= 576 || room.open_sky) {
        bag.push(Idea::Flight);
    }
    bag.retain(|i| Some(*i) != last);
    rng.pick(&bag).copied().unwrap_or(Idea::Guards)
}

fn parts(idea: Idea, floor: u32) -> Vec<(&'static [Style], i64, i64)> {
    let more = i64::from(floor.min(40)) / 8;
    match idea {
        Idea::Guards => vec![(&[Style::Close], 100, 3 + more)],
        Idea::Gallery => vec![
            (&[Style::Far], 60, 2 + more),
            (&[Style::Close], 40, 2 + more / 2),
        ],
        Idea::Swarm => vec![(&[Style::Herd], 100, 6 + more)],
        Idea::Leapers => vec![
            (&[Style::Leap], 65, 2 + more),
            (&[Style::Far, Style::Close], 35, 2),
        ],
        Idea::Giant => vec![
            (&[Style::Large], 65, 1 + more / 3),
            (&[Style::Herd, Style::Close], 35, 3 + more / 2),
        ],
        Idea::Flight => vec![
            (&[Style::Air], 60, 2 + more / 2),
            (&[Style::Close, Style::Far], 40, 2 + more / 2),
        ],
    }
}

fn company(
    level: &Floor,
    room: &Room,
    idea: Idea,
    total: i64,
    limit: usize,
    met: &mut Vec<&'static str>,
    rng: &mut Rng,
) -> Vec<&'static Beast> {
    let mut out: Vec<&'static Beast> = Vec::new();
    let parts = parts(idea, level.number);
    let wanted: i64 = parts.iter().map(|p| p.2).sum();
    for (styles, share, count) in parts {
        let share = total * share / 100;
        let count = (count * limit as i64 / wanted.max(limit as i64)).max(1);
        let Some(beast) = suited(level.number, room, styles, share / count, met, rng) else {
            continue;
        };
        met.push(beast.kind);
        let fits = (share + beast.strength() / 2) / beast.strength().max(1);
        let room_left = limit.saturating_sub(out.len()) as i64;
        for _ in 0..fits.clamp(1, room_left.clamp(1, (count * 2).max(2))) {
            out.push(beast);
        }
    }
    out.truncate(limit);
    out.sort_by_key(|b| b.strength());
    out
}

#[allow(clippy::too_many_arguments)]
fn cast(
    level: &mut Floor,
    index: usize,
    beasts: &[&'static Beast],
    sends: Option<i64>,
    cells: &[Closet],
    scene: &mut Scene,
    cast: &mut Cast,
    rng: &mut Rng,
) {
    let avoid = mouths(level, index);
    let door = entry(level, index).map(|e| e.1);
    let Some(room) = level.rooms.get_mut(index) else {
        return;
    };
    let mut others: Vec<Spot> = Vec::new();
    for (i, beast) in beasts.iter().enumerate() {
        let cell = cells.get(i);
        let (at, angle) = match cell {
            Some(cell) => (cell.inside, cell.angle),
            None => {
                let Some(at) = choose_spot(
                    room,
                    beast,
                    &avoid,
                    &others,
                    &scene.sight,
                    beast.style == Style::Far,
                    rng,
                ) else {
                    continue;
                };
                let to_door = door.map_or(180, |d| facing(at, d));
                let angle = match beast.style {
                    Style::Far => to_door,
                    _ => match rng.below(4) {
                        0 => to_door,
                        1 => turned(turned(to_door)),
                        2 => turned(to_door),
                        _ => turned(turned(turned(to_door))),
                    },
                };
                (at, angle)
            }
        };
        let mask = if i == 0 { 255 } else { scene.masks.next() };
        let mut actor = json!({"kind": beast.kind, "at": at, "angle": angle});
        if let Some(fields) = actor.as_object_mut() {
            if mask != 255 {
                fields.insert("skill".into(), json!(mask));
            }
            if let Some(tag) = sends {
                fields.insert("sends".into(), json!(tag));
            }
        }
        cast.actors.push(actor);
        cast.count(beast.health, mask);
        if cell.is_none() {
            others.push(at);
            room.take(Area::around(at, beast.side(), beast.height()));
        }
        scene.placed += 1;
    }
}

fn numbers(value: &Value) -> Option<Spot> {
    let list = value.as_array()?;
    let one = |i: usize| list.get(i)?.as_i64().and_then(|n| i32::try_from(n).ok());
    Some([one(0)?, one(1)?, one(2)?])
}

pub struct Wall {
    pub axis: usize,
    pub at: i32,
    pub high: bool,
    pub from: i32,
    pub to: i32,
}

pub fn walls(level: &Floor, index: usize) -> Vec<Wall> {
    let mut out = Vec::new();
    let (Some(room), Some(Value::Array(rooms))) = (level.rooms.get(index), level.plan.get("rooms"))
    else {
        return out;
    };
    let Some(part) = rooms
        .iter()
        .find(|r| r.get("name").and_then(Value::as_str) == Some(room.name.as_str()))
    else {
        return out;
    };
    let mut corners: Vec<[i32; 2]> = Vec::new();
    if let (Some(min), Some(max)) = (
        part.get("min").and_then(numbers),
        part.get("max").and_then(numbers),
    ) {
        corners.extend([
            [min[0], min[2]],
            [max[0], min[2]],
            [max[0], max[2]],
            [min[0], max[2]],
        ]);
    } else if let Some(Value::Array(list)) = part.get("corners") {
        for corner in list {
            let one = |i: usize| {
                corner
                    .as_array()?
                    .get(i)?
                    .as_i64()
                    .and_then(|n| i32::try_from(n).ok())
            };
            let (Some(x), Some(z)) = (one(0), one(1)) else {
                return out;
            };
            corners.push([x, z]);
        }
    }
    for (i, a) in corners.iter().enumerate() {
        let Some(b) = corners.get((i + 1) % corners.len()) else {
            continue;
        };
        for axis in [0, 1] {
            let world = axis * 2;
            let high = a[axis] == room.area.max[world];
            if a[axis] == b[axis] && (high || a[axis] == room.area.min[world]) {
                out.push(Wall {
                    axis: world,
                    at: a[axis],
                    high,
                    from: a[1 - axis].min(b[1 - axis]),
                    to: a[1 - axis].max(b[1 - axis]),
                });
            }
        }
    }
    out
}

pub fn spaces(level: &Floor) -> Vec<Area> {
    let mut out: Vec<Area> = level.rooms.iter().map(|r| r.area).collect();
    out.extend(
        level
            .windows
            .iter()
            .chain(level.links.iter().flat_map(|l| &l.halls)),
    );
    for key in ["rooms", "pits"] {
        let Some(Value::Array(list)) = level.plan.get(key) else {
            continue;
        };
        for part in list {
            if let (Some(min), Some(max)) = (
                part.get("min").and_then(numbers),
                part.get("max").and_then(numbers),
            ) {
                out.push(Area { min, max });
            } else if let Some(Value::Array(corners)) = part.get("corners") {
                let side = |a: usize| {
                    corners
                        .iter()
                        .filter_map(move |c| c.as_array()?.get(a)?.as_i64())
                        .map(|n| n as i32)
                };
                let height = |k: &str| part.get(k).and_then(Value::as_i64).map(|n| n as i32);
                if let (Some(x0), Some(x1), Some(z0), Some(z1)) =
                    (side(0).min(), side(0).max(), side(1).min(), side(1).max())
                {
                    out.push(Area {
                        min: [x0, height("bottom").unwrap_or(-30000), z0],
                        max: [x1, height("top").unwrap_or(30000), z1],
                    });
                }
            }
        }
    }
    if let Some(Value::Array(list)) = level.plan.get("tunnels") {
        for part in list {
            let Some(Value::Array(points)) = part.get("points") else {
                continue;
            };
            let points: Vec<Spot> = points.iter().filter_map(numbers).collect();
            for pair in points.windows(2) {
                out.push(Area {
                    min: [0, 1, 2].map(|a| pair[0][a].min(pair[1][a]) - 256),
                    max: [0, 1, 2].map(|a| pair[0][a].max(pair[1][a]) + 512),
                });
            }
        }
    }
    for link in &level.links {
        let half = link.width / 2 + 32;
        let [a, b] = link.mouths;
        let pairs = match (link.halls.first(), link.halls.last()) {
            (Some(first), Some(last)) => vec![(a, nearest(first, a)), (nearest(last, b), b)],
            _ => vec![(a, b)],
        };
        for (a, b) in pairs {
            let along = usize::from((a[2] - b[2]).abs() > (a[0] - b[0]).abs()) * 2;
            let mut way = Area {
                min: [0, 1, 2].map(|i| a[i].min(b[i])),
                max: [0, 1, 2].map(|i| a[i].max(b[i])),
            };
            way.min[2 - along] -= half;
            way.max[2 - along] += half;
            way.min[1] -= 32;
            way.max[1] += link.height + 96;
            out.push(way);
        }
    }
    out
}

fn nearest(area: &Area, to: Spot) -> Spot {
    [0, 1, 2].map(|i| to[i].clamp(area.min[i], area.max[i]))
}

fn skin_of(level: &Floor, room: &str) -> String {
    let rooms = level.plan.get("rooms").and_then(Value::as_array);
    rooms
        .into_iter()
        .flatten()
        .find(|r| r.get("name").and_then(Value::as_str) == Some(room))
        .and_then(|r| r.get("wall"))
        .or_else(|| level.plan.get("wall"))
        .and_then(Value::as_str)
        .unwrap_or("tile514")
        .to_owned()
}

pub struct Cell {
    room: usize,
    area: Area,
    across: i32,
    inside: Spot,
    angle: i32,
}

pub fn reserve(level: &mut Floor, rng: &mut Rng) -> Vec<Cell> {
    let mut out = Vec::new();
    let mut taken = spaces(level);
    for index in 0..level.rooms.len() {
        let count = match level.rooms[index].role {
            Role::Arena => 6,
            Role::Key | Role::Boss => 4,
            Role::Fight if level.number >= 2 && rng.chance(45) => 4,
            _ => continue,
        };
        cells(level, index, count, &mut taken, &mut out, rng);
    }
    out
}

fn cells(
    level: &mut Floor,
    index: usize,
    count: usize,
    taken: &mut Vec<Area>,
    out: &mut Vec<Cell>,
    rng: &mut Rng,
) {
    let door = entry(level, index).map(|e| e.1);
    let Some(area) = level.rooms.get(index).map(|r| r.area) else {
        return;
    };
    if area.max[1] - area.min[1] < 288 {
        return;
    }
    let mut places = Vec::new();
    for Wall {
        axis,
        at: wall,
        high,
        from,
        to,
    } in walls(level, index)
    {
        let along = 2 - axis;
        let mut across = (from + 160 + 63).div_euclid(64) * 64;
        while across + 160 <= to {
            let out_by = |d: i32| if high { wall + d } else { wall - d };
            let slab = |near: i32, far: i32, half: i32, tall: i32| {
                let (a, b) = (out_by(near), out_by(far));
                let mut min = [0, area.min[1], 0];
                let mut max = [0, area.min[1] + tall, 0];
                (min[axis], max[axis]) = (a.min(b), a.max(b));
                (min[along], max[along]) = (across - half, across + half);
                Area { min, max }
            };
            let mut inside = [0, area.min[1], 0];
            inside[axis] = out_by(160);
            inside[along] = across;
            let angle = match (axis, high) {
                (0, true) => 90,
                (0, false) => -90,
                (_, true) => 0,
                (_, false) => 180,
            };
            places.push((
                slab(64, 256, 128, 256),
                slab(0, -192, 112, 256),
                slab(0, 288, 160, 288),
                inside,
                angle,
                across,
            ));
            across += 64;
        }
    }
    rng.shuffle(&mut places);
    if let Some(door) = door {
        places.sort_by_key(|p| i32::from(apart(p.3, door) > square(1100)));
    }
    let mut found = 0;
    for (cell, front, around, inside, angle, across) in places {
        if found >= count {
            break;
        }
        let blocked = taken.iter().any(|t| *t != area && t.meets(&around))
            || !level.rooms.get(index).is_some_and(|r| r.free(&front));
        if blocked {
            continue;
        }
        if let Some(room) = level.rooms.get_mut(index) {
            room.keep.push(front);
        }
        taken.push(around);
        out.push(Cell {
            room: index,
            area: cell,
            across,
            inside,
            angle,
        });
        found += 1;
    }
}

fn open_cells(
    level: &mut Floor,
    index: usize,
    cells: &[Cell],
    count: usize,
    tag: i64,
) -> Vec<Closet> {
    let mut out = Vec::new();
    let Some(name) = level.rooms.get(index).map(|r| r.name.clone()) else {
        return out;
    };
    let skin = skin_of(level, &name);
    for (i, cell) in cells
        .iter()
        .filter(|c| c.room == index)
        .take(count)
        .enumerate()
    {
        let own = format!("{name} cell {i}");
        level.add(
            "rooms",
            json!({"name": own, "min": cell.area.min, "max": cell.area.max, "wall": skin}),
        );
        level.add(
            "doors",
            json!({"from": name, "to": own, "kind": "destpathvator_trig", "tag": tag, "across": cell.across,
                "width": 192, "height": 224, "seconds": 0.6, "panel": "bigdoor8", "texture": "tile315", "wall": skin}),
        );
        out.push(Closet {
            inside: cell.inside,
            angle: cell.angle,
        });
    }
    out
}

fn deep_half(level: &Floor, index: usize) -> Option<Area> {
    let area = level.rooms.get(index)?.area;
    let (_, door) = entry(level, index)?;
    let middle = [0, 1, 2].map(|a| (area.min[a] + area.max[a]) / 2);
    let off = |a: usize| {
        i64::from((door[a] - middle[a]).abs()) * i64::from(area.max[2 - a] - area.min[2 - a])
    };
    let axis = if off(0) > off(2) { 0 } else { 2 };
    let mut half = area;
    half.max[1] = area.max[1].min(area.min[1] + 512);
    if door[axis] < middle[axis] {
        half.min[axis] = middle[axis];
    } else {
        half.max[axis] = middle[axis];
    }
    Some(half)
}

fn thing_in(level: &Floor, index: usize, wanted: impl Fn(&str, &Value) -> bool) -> Option<usize> {
    let area = level.rooms.get(index)?.area;
    let Some(Value::Array(actors)) = level.plan.get("actors") else {
        return None;
    };
    actors.iter().position(|a| {
        let inside = a
            .get("at")
            .and_then(numbers)
            .is_some_and(|p| (0..3).all(|i| area.min[i] <= p[i] && p[i] <= area.max[i]));
        inside
            && a.get("kind")
                .and_then(Value::as_str)
                .is_some_and(|k| wanted(k, a))
    })
}

fn key_of(level: &Floor, index: usize) -> Option<usize> {
    thing_in(level, index, |k, a| {
        k.starts_with("item_") && k.ends_with("key") && a.get("sends").is_none()
    })
}

fn lever_of(level: &Floor, index: usize) -> Option<i64> {
    let at = thing_in(level, index, |k, a| {
        k.starts_with("switch_") && a.get("sends").is_some()
    })?;
    level
        .plan
        .get("actors")?
        .as_array()?
        .get(at)?
        .get("sends")?
        .as_i64()
}

fn bait(level: &mut Floor, index: usize, tag: i64, rng: &mut Rng) -> bool {
    let doors = mouths(level, index);
    let floor = level.number;
    let Some(room) = level.rooms.get_mut(index) else {
        return false;
    };
    let middle = center(&room.area);
    let mut spots = room.spots(192, 160);
    spots.retain(|s| doors.iter().all(|d| apart(*s, *d) > square(512)));
    spots.sort_by_key(|s| (apart(*s, middle), *s));
    let Some(&at) = spots.first() else {
        return false;
    };
    room.take(Area::around(at, 192, 160));
    let foot = Area::around(at, 128, 24);
    let kind = match rng.below(3) {
        0 if floor >= 6 => "armor_high",
        0 | 1 => "armor_med",
        _ => "item_healthkit",
    };
    level.add("blocks", json!({"min": foot.min, "max": foot.max}));
    level.add(
        "actors",
        json!({"kind": kind, "at": [at[0], at[1] + 24, at[2]], "sends": tag}),
    );
    true
}

fn wake(level: &mut Floor, index: usize, tag: i64, rng: &mut Rng) -> bool {
    let role = level.rooms.get(index).map(|r| r.role);
    if role == Some(Role::Fight) && rng.chance(35) && bait(level, index, tag, rng) {
        return true;
    }
    if role == Some(Role::Boss)
        && let Some(out) = switch_out(level, index)
        && let Some((entered, _)) = super::layout::gates(level)
            .into_iter()
            .find(|g| g.1 == i64::from(out))
    {
        logic(
            level,
            index,
            "timed_trig",
            2,
            json!({"tag": entered, "sends": tag, "set": {"value": HELP}}),
        );
        return true;
    }
    if let Some(key) = key_of(level, index)
        && let Some(Value::Array(actors)) = level.plan.get_mut("actors")
        && let Some(fields) = actors.get_mut(key).and_then(Value::as_object_mut)
    {
        fields.insert("sends".into(), json!(tag));
        return true;
    }
    if level.rooms.get(index).is_some_and(|r| r.role == Role::Key)
        && let Some(pulled) = lever_of(level, index)
    {
        logic(
            level,
            index,
            "timed_trig",
            2,
            json!({"tag": pulled, "sends": tag, "set": {"value": 30}}),
        );
        return true;
    }
    let Some(half) = deep_half(level, index) else {
        return false;
    };
    level.add(
        "triggers",
        json!({"kind": "trig", "min": half.min, "max": half.max, "sends": tag}),
    );
    true
}

fn switch_out(level: &Floor, index: usize) -> Option<i32> {
    level
        .links
        .iter()
        .filter(|l| l.from == index)
        .find_map(|l| match l.way {
            Way::Switch(tag) => Some(tag),
            _ => None,
        })
}

fn center(area: &Area) -> Spot {
    [
        (area.min[0] + area.max[0]) / 2,
        area.min[1],
        (area.min[2] + area.max[2]) / 2,
    ]
}

fn logic(level: &mut Floor, index: usize, kind: &str, step: i32, extra: Value) {
    let Some(mut at) = level.rooms.get(index).map(|r| center(&r.area)) else {
        return;
    };
    at[0] += step * 32;
    let mut actor = json!({"kind": kind, "at": at, "lift": 160});
    if let (Some(fields), Value::Object(extra)) = (actor.as_object_mut(), extra) {
        fields.extend(extra);
    }
    level.add("actors", actor);
}

fn boss(level: &mut Floor, index: usize, sends: Option<i64>) -> Option<(Value, i64, Spot)> {
    let round = (level.number / 5).saturating_sub(1) as usize;
    let (kind, health) = BOSSES[round % BOSSES.len()];
    let avoid = mouths(level, index);
    let room = level.rooms.get_mut(index)?;
    let middle = center(&room.area);
    let mut at = None;
    for side in [512, 384, 256] {
        let mut spots = room.spots(side, 384);
        spots.retain(|s| s[1] == room.area.min[1]);
        spots.sort_by_key(|s| {
            let clear = avoid
                .iter()
                .map(|m| apart(*s, *m))
                .min()
                .unwrap_or(0)
                .min(square(1400));
            (-clear, apart(*s, middle))
        });
        if let Some(found) = spots.first() {
            at = Some((*found, side));
            break;
        }
    }
    let (at, side) = at?;
    room.take(Area::around(at, side, 384));
    let door = avoid.first().copied().unwrap_or(middle);
    let mut actor = json!({"kind": kind, "at": at, "angle": facing(at, door)});
    if let (Some(fields), Some(tag)) = (actor.as_object_mut(), sends) {
        fields.insert("sends".into(), json!(tag));
    }
    Some((actor, health, at))
}

pub fn fill(level: &mut Floor, cells: &[Cell], rng: &mut Rng) -> Result<(), String> {
    let floor = level.number.max(1);
    let mut order: Vec<usize> = (0..level.rooms.len()).collect();
    order.sort_by_key(|&i| (level.rooms[i].step, i));
    let fighting = order
        .iter()
        .filter(|&&i| weight(level.rooms[i].role) > 0)
        .count();
    let mut scene = Scene {
        masks: Masks([0; 6]),
        placed: 0,
        limit: (ON_FLOOR / fighting.max(1)).max(2),
        sight: Sight::of_start(level),
    };
    prizes::first_gun(level, rng)?;
    let mut needs = Vec::new();
    let mut last = None;
    let mut met = Vec::new();
    let mut feud = false;
    for index in order {
        let role = level.rooms[index].role;
        let share = weight(role);
        if share == 0 {
            continue;
        }
        let fresh = entry(level, index)
            .and_then(|e| level.rooms.get(e.0))
            .is_some_and(|r| r.role == Role::Start);
        let total = budget(floor) * share / if fresh { FRESH } else { 64 };
        let limit = capacity(&level.rooms[index])
            .min(scene.limit * if role == Role::Arena { 2 } else { 1 });
        let locked = matches!(role, Role::Arena | Role::Boss)
            .then(|| switch_out(level, index))
            .flatten();
        let mut group = Cast {
            actors: Vec::new(),
            health: [0; 3],
            work: [0; 3],
        };
        let count_tag = locked.map(|_| level.tag());
        if role == Role::Boss
            && let Some((actor, health, _)) = boss(level, index, count_tag)
        {
            group.actors.push(actor);
            group.count(health, 255);
            scene.placed += 1;
        }
        let idea = if !fresh {
            ideas(floor, &level.rooms[index], rng, last)
        } else if rng.chance(60) {
            Idea::Guards
        } else {
            Idea::Swarm
        };
        last = Some(idea);
        let mut beasts = company(
            level,
            &level.rooms[index],
            idea,
            total,
            limit,
            &mut met,
            rng,
        );
        let ambush = cells.iter().any(|c| c.room == index);
        let mut hidden = Vec::new();
        let mut wave = None;
        if ambush && beasts.iter().all(|b| b.side() <= 128) {
            let behind = if role == Role::Arena {
                beasts.len() / 2
            } else {
                (beasts.len() * 2 / 3).max(1)
            };
            let tag = level.tag();
            let cells = open_cells(level, index, cells, behind.min(6), tag);
            if !cells.is_empty() {
                let split = beasts.len().saturating_sub(cells.len());
                let rest = beasts.split_off(split);
                hidden = rest.into_iter().zip(cells).collect();
                wave = Some(tag);
            }
        }
        if let Some(tag) = wave {
            let first = (role == Role::Arena && !beasts.is_empty()).then(|| level.tag());
            match first {
                Some(first) => {
                    cast(
                        level,
                        index,
                        &beasts,
                        Some(first),
                        &[],
                        &mut scene,
                        &mut group,
                        rng,
                    );
                    if group.actors.is_empty() {
                        wake(level, index, tag, rng);
                    } else {
                        logic(
                            level,
                            index,
                            "toastcounter",
                            1,
                            json!({"tag": first, "sends": tag}),
                        );
                    }
                }
                None => {
                    cast(
                        level,
                        index,
                        &beasts,
                        count_tag,
                        &[],
                        &mut scene,
                        &mut group,
                        rng,
                    );
                    wake(level, index, tag, rng);
                }
            }
            let (kinds, cells): (Vec<&'static Beast>, Vec<Closet>) = hidden.into_iter().unzip();
            let counted = count_tag.filter(|_| role != Role::Boss);
            cast(
                level, index, &kinds, counted, &cells, &mut scene, &mut group, rng,
            );
        } else {
            cast(
                level,
                index,
                &beasts,
                count_tag,
                &[],
                &mut scene,
                &mut group,
                rng,
            );
        }
        for leap in level.leaps.clone().iter().filter(|l| l.room == index) {
            let want = budget(floor) / 3;
            let Some(beast) = BEASTS
                .iter()
                .filter(|b| b.from <= floor && b.hit < 60 && !met.contains(&b.kind))
                .filter(|b| matches!(b.style, Style::Close | Style::Leap))
                .min_by_key(|b| (b.strength() - want).abs())
            else {
                continue;
            };
            met.push(beast.kind);
            let closet = [Closet {
                inside: leap.at,
                angle: leap.angle,
            }];
            cast(
                level,
                index,
                &[beast],
                None,
                &closet,
                &mut scene,
                &mut group,
                rng,
            );
        }
        if let (Some(tag), Some(out)) = (count_tag, locked) {
            if group.actors.is_empty() {
                return Err(format!(
                    "no enemy fits into the locked room {}",
                    level.rooms[index].name
                ));
            }
            logic(
                level,
                index,
                "toastcounter",
                0,
                json!({"tag": tag, "sends": out}),
            );
            let entered = super::layout::gates(level)
                .into_iter()
                .find(|g| g.1 == i64::from(out));
            if let Some((entered, _)) = entered {
                logic(
                    level,
                    index,
                    "timed_trig",
                    3,
                    json!({"tag": entered, "sends": out, "set": {"value": PATIENCE[usize::from(role == Role::Boss)]}}),
                );
            }
        }
        if role == Role::Fight && !fresh && !feud && group.actors.len() >= 4 && rng.chance(15) {
            feud = true;
            for actor in &mut group.actors {
                actor["set"] = json!({"exarg": 20});
            }
        }
        for actor in group.actors {
            level.add("actors", actor);
        }
        needs.push(Need {
            room: index,
            health: group.health,
            work: group.work,
            hard: matches!(role, Role::Arena | Role::Boss),
        });
    }
    prizes::stock(level, &needs, rng)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{dress, events, halls, layout, space::*, theme};
    use super::*;
    use crate::map::read_files;
    use crate::plan::Plan;
    use crate::route::{By, Routes};
    use crate::shape::Shape;
    use std::fmt::Write as _;

    fn level(seed: u32, number: u32, attempt: u32) -> Result<Floor, String> {
        let mut rng = Rng::new(seed, number, attempt);
        let mut level = Floor::new(number);
        let theme = theme::of(seed, number);
        layout::lay(&mut level, theme, &mut rng)?;
        halls::walk(&mut level, theme, &mut rng);
        let cells = reserve(&mut level, &mut rng);
        events::nooks(&mut level, &mut rng);
        dress::furnish(&mut level, theme, &mut rng);
        let gates = layout::gates(&level);
        fill(&mut level, &cells, &mut rng)?;
        layout::release(&mut level, &gates);
        events::stage(&mut level, theme, theme::mood(seed, number).0, &mut rng);
        dress::light(&mut level, theme, &mut rng);
        Ok(level)
    }

    fn actors(level: &Floor) -> Vec<(String, i64)> {
        let Some(Value::Array(list)) = level.plan.get("actors") else {
            return Vec::new();
        };
        list.iter()
            .map(|a| {
                (
                    a["kind"].as_str().unwrap().to_owned(),
                    a.get("skill").map_or(255, |s| s.as_i64().unwrap()),
                )
            })
            .collect()
    }

    #[test]
    fn every_floor_can_be_won() {
        for seed in 0..60 {
            for number in [1, 2, 3, 5, 10, 25, 60, 4_000_000_000] {
                let Ok(level) = level(seed, number, 0) else {
                    continue;
                };
                let (mut health, mut damage) = (0, 0.0);
                for (kind, mask) in actors(&level) {
                    if mask & 4 == 0 {
                        continue;
                    }
                    health += BEASTS
                        .iter()
                        .find(|b| b.kind == kind)
                        .map_or(0, |b| b.health);
                    health += BOSSES
                        .iter()
                        .find(|b| b.0 == kind && b.0 != "beast_waspbrute")
                        .map_or(0, |b| b.1);
                    damage += if kind == "ammo_box" { 5000.0 } else { 0.0 };
                    damage += crate::measure::AMMUNITION
                        .iter()
                        .find(|a| a.0 == kind)
                        .map_or(0.0, |a| a.2 * a.3);
                }
                assert!(health > 0, "{seed} {number}: no enemies");
                assert!(
                    damage > health as f32 * 1.1,
                    "{seed} {number}: {damage} for {health}"
                );
            }
        }
    }

    #[test]
    fn nothing_stands_in_acid_or_in_a_block() {
        for seed in 0..20 {
            for number in [1, 4, 7, 10, 23] {
                let Ok(level) = level(seed, number, 0) else {
                    continue;
                };
                let boxes = |key: &str, kinds: &[&str]| -> Vec<Area> {
                    let list = level
                        .plan
                        .get(key)
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    list.iter()
                        .filter(|b| {
                            kinds.is_empty()
                                || b["kind"].as_str().is_some_and(|k| kinds.contains(&k))
                        })
                        .filter_map(|b| {
                            Some(Area {
                                min: numbers(b.get("min")?)?,
                                max: numbers(b.get("max")?)?,
                            })
                        })
                        .collect()
                };
                let acid = boxes("triggers", &["nuke", "lava"]);
                let blocks = boxes("blocks", &[]);
                for actor in level.plan["actors"].as_array().unwrap() {
                    let kind = actor["kind"].as_str().unwrap();
                    if !["beast_", "gun_", "ammo_", "food_", "armor_"]
                        .iter()
                        .any(|p| kind.starts_with(p))
                    {
                        continue;
                    }
                    let at = numbers(&actor["at"]).unwrap();
                    let body = Area::around([at[0], at[1] + 1, at[2]], 64, 64);
                    let below = |a: &Area| {
                        (0..3)
                            .step_by(2)
                            .all(|i| a.min[i] < at[i] && at[i] < a.max[i])
                            && a.max[1] <= at[1]
                            && at[1] - a.max[1] < 200
                    };
                    let in_acid = acid.iter().any(|a| {
                        a.meets(&body)
                            || below(a) && !blocks.iter().any(|b| below(b) && b.max[1] == at[1])
                    });
                    assert!(!in_acid, "{seed} {number}: {kind} over acid at {at:?}");
                    assert!(
                        !blocks.iter().any(|b| b.meets(&body)),
                        "{seed} {number}: {kind} in a block at {at:?}"
                    );
                }
            }
        }
    }

    fn built(seed: u32, number: u32) -> Option<(Floor, Shape)> {
        (0..12).find_map(|a| {
            let level = level(seed, number, a).ok()?;
            let mut plan = level.plan.clone();
            super::super::hidden(&mut plan);
            let shape = Shape::new(&Plan::from_json(&Value::Object(plan)).ok()?).ok()?;
            Some((level, shape))
        })
    }

    fn watched(level: &Floor, shape: &Shape, places: &[Spot]) -> Vec<(String, Spot, Spot, bool)> {
        let eye = |at: Spot, high: i32| [at[0], at[1] + high, at[2]].map(f64::from);
        let mut out = Vec::new();
        for actor in level.plan["actors"].as_array().unwrap() {
            let kind = actor["kind"].as_str().unwrap();
            let Some(beast) = BEASTS.iter().find(|b| b.kind == kind) else {
                continue;
            };
            let at = numbers(&actor["at"]).unwrap();
            let from = eye(at, beast.height() * 3 / 4);
            let mut found: Option<(Spot, bool)> = None;
            for &place in places {
                let to = eye(place, 80);
                let way = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
                let long = (way[0].powi(2) + way[1].powi(2) + way[2].powi(2)).sqrt();
                if shape.reach(from, way) < 0.999 {
                    continue;
                }
                let hits = |glass: bool| {
                    shape
                        .bodies
                        .iter()
                        .filter(|b| (b.skin == "glass") == glass)
                        .any(|b| {
                            (0..(long / 4.0) as usize).any(|i| {
                                let t = i as f64 * 4.0 / long;
                                let p = [0, 1, 2].map(|a| from[a] + way[a] * t);
                                b.parts.iter().any(|part| part.holds(p, 0.0))
                            })
                        })
                };
                if !hits(false) {
                    let glass = hits(true);
                    if found.is_none_or(|f| f.1 && !glass) {
                        found = Some((place, glass));
                    }
                }
            }
            if let Some((place, glass)) = found {
                out.push((kind.to_owned(), at, place, glass));
            }
        }
        out
    }

    fn start_places(level: &Floor) -> Vec<Spot> {
        let room = level.rooms.iter().find(|r| r.role == Role::Start).unwrap();
        let (min, max) = (room.area.min, room.area.max);
        let mut out = vec![level.start.0];
        for i in 0..7 {
            for k in 0..7 {
                let along = |low: i32, high: i32, n: i32| low + 32 + (high - low - 64) * n / 6;
                out.push([along(min[0], max[0], i), min[1], along(min[2], max[2], k)]);
            }
        }
        out
    }

    #[test]
    fn nobody_sees_into_the_start_room() {
        for seed in 0..12 {
            for number in [1, 3, 5, 8] {
                let (level, shape) = built(seed * 7919 + 13, number).unwrap();
                let seen = watched(&level, &shape, &start_places(&level));
                assert!(seen.is_empty(), "seed {seed} floor {number}: {seen:?}");
            }
        }
    }

    #[test]
    #[ignore]
    fn sight() {
        let of = |name: &str, other: u32| std::env::var(name).map_or(other, |s| s.parse().unwrap());
        let (from, seeds) = (of("FROM", 0), of("SEEDS", 100));
        for number in [1, 2, 3, 5, 8, 13] {
            let mut count = [0; 7];
            for seed in from..from + seeds {
                let seed = seed * 7919 + 13;
                let Some((level, shape)) = built(seed, number) else {
                    continue;
                };
                count[0] += 1;
                let all = watched(&level, &shape, &start_places(&level));
                let here = watched(&level, &shape, &[level.start.0]);
                let first = level
                    .rooms
                    .iter()
                    .position(|r| r.role == Role::Start)
                    .unwrap();
                let link = level.ways_of(first).next().unwrap();
                let ends = [
                    format!("{:?}", level.rooms[first].name),
                    format!("{:?}", link.halls.len()),
                ];
                for (i, found) in [
                    (1, here.iter().any(|w| !w.3)),
                    (2, here.iter().any(|w| w.3) && here.iter().all(|w| w.3)),
                    (3, all.iter().any(|w| !w.3)),
                    (4, all.iter().any(|w| w.3) && all.iter().all(|w| w.3)),
                    (5, here.iter().any(|w| !w.3) && link.halls.is_empty()),
                    (6, here.iter().any(|w| !w.3) && link.path.len() == 2),
                ] {
                    count[i] += usize::from(found);
                }
                if std::env::var("SHOW").is_ok() && !all.is_empty() {
                    println!("  {seed} {number} {ends:?} {:?} start {here:?}", link.way);
                    println!("     {all:?}");
                }
            }
            println!(
                "sight {number}: floors {} start seen {} through glass only {} room seen {} glass only {} direct {} straight {}",
                count[0], count[1], count[2], count[3], count[4], count[5], count[6]
            );
        }
    }

    #[test]
    #[ignore]
    fn files() {
        let of = |name: &str, other: u32| std::env::var(name).map_or(other, |s| s.parse().unwrap());
        let (from, seeds) = (of("FROM", 0), of("SEEDS", 100));
        for number in [1, 2, 3, 5, 8, 10, 14, 25, 99] {
            let mut tries = [0; 4];
            for seed in from..from + seeds {
                let seed = seed * 7919 + 13;
                let at = (0..12).position(|a| {
                    super::super::floor_attempt(seed, number, a)
                        .map_err(|e| println!("{seed} {number} {a}: {e}"))
                        .is_ok()
                });
                tries[at.map_or(3, |a| a.min(2))] += 1;
            }
            println!(
                "files {number}: first {} second {} later {} never {}",
                tries[0], tries[1], tries[2], tries[3]
            );
        }
    }

    #[test]
    #[ignore]
    fn table() {
        let seeds: u32 = std::env::var("SEEDS").map_or(1000, |s| s.parse().unwrap());
        println!(
            "floor refused rooms foes warrior visitor health/w ammo/hp least heal/100 armour guns pickups closets kinds"
        );
        for number in (1..=16).chain([20, 24, 25, 30, 49, 50, 99, 100, 999, 1000]) {
            let mut sum = [0.0f64; 11];
            let (mut bad, mut good, mut least) = (0, 0.0f64, f64::MAX);
            let mut kinds = std::collections::BTreeMap::new();
            for seed in 0..seeds {
                let level = match level(seed * 7919 + 13, number, 0) {
                    Ok(level) => level,
                    Err(e) => {
                        if bad < 2 {
                            println!("  {seed}: {e}");
                        }
                        bad += 1;
                        continue;
                    }
                };
                good += 1.0;
                let was = sum;
                sum[0] += level.rooms.len() as f64;
                for (kind, mask) in actors(&level) {
                    let on = |bit: i64| f64::from(u8::from(mask & bit != 0));
                    if kind.starts_with("beast_") {
                        *kinds.entry(kind.clone()).or_insert(0) += 1;
                        sum[1] += 1.0;
                        sum[2] += on(4);
                        sum[3] += on(1);
                        let health = BEASTS
                            .iter()
                            .map(|b| (b.kind, b.health))
                            .chain(BOSSES)
                            .find(|b| b.0 == kind)
                            .unwrap()
                            .1;
                        sum[4] += health as f64 * on(4);
                        continue;
                    }
                    sum[5] += on(4) * if kind == "ammo_box" { 5000.0 } else { 0.0 };
                    sum[5] += on(4)
                        * crate::measure::AMMUNITION
                            .iter()
                            .find(|a| a.0 == kind)
                            .map_or(0.0, |a| f64::from(a.2 * a.3));
                    match crate::measure::given(&kind) {
                        Some(("armour", n)) => sum[7] += f64::from(n),
                        Some((_, n)) => sum[6] += f64::from(n) * on(4),
                        None => {}
                    }
                    sum[8] += f64::from(u8::from(kind.starts_with("gun_")));
                    sum[9] += f64::from(u8::from(
                        ["gun_", "ammo_", "food_", "armor_", "item_", "powerup_"]
                            .iter()
                            .any(|p| kind.starts_with(p)),
                    ));
                }
                least = least.min((sum[5] - was[5]) / (sum[4] - was[4]).max(1.0));
                sum[10] += level.plan["rooms"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|r| r["name"].as_str().is_some_and(|n| n.contains("cell")))
                    .count() as f64;
            }
            let of = |i: usize| sum[i] / good.max(1.0);
            println!(
                "{number:5} {bad:5} {:5.1} {:5.1} {:5.1} {:5.1} {:7.0} {:5.2} {least:5.2} {:5.1} {:5.0} {:4.1} {:5.1} {:4.1} {}",
                of(0),
                of(1),
                of(2),
                of(3),
                of(4),
                sum[5] / sum[4].max(1.0),
                sum[6] * 100.0 / sum[4].max(1.0),
                of(7),
                of(8),
                of(9),
                of(10),
                kinds.len()
            );
        }
    }

    #[test]
    #[ignore]
    fn route() {
        let of = |name: &str| std::env::var(name).unwrap();
        let (seed, number): (u32, u32) =
            (of("SEED").parse().unwrap(), of("FLOOR").parse().unwrap());
        let (attempt, files) = (0..12)
            .find_map(|a| Some((a, super::super::floor_attempt(seed, number, a).ok()?)))
            .unwrap();
        let level = level(seed, number, attempt).unwrap();
        std::fs::write(
            format!("{}.json", of("OUT")),
            serde_json::to_string_pretty(&level.plan).unwrap(),
        )
        .unwrap();
        let mut out = String::new();
        for link in &level.links {
            writeln!(
                out,
                "# {}-{} {:?} {:?}",
                link.from, link.to, link.way, link.mouths
            )
            .unwrap();
        }
        for (i, room) in level.rooms.iter().enumerate() {
            writeln!(
                out,
                "# {i} {} {:?} step {} {:?}",
                room.name, room.role, room.step, room.area
            )
            .unwrap();
        }
        let plain = std::env::var("PLAIN").is_ok();
        let things: Vec<(String, Spot, i64)> = level.plan["actors"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| {
                (
                    a["kind"].as_str().unwrap().to_owned(),
                    numbers(&a["at"]).unwrap(),
                    a.get("angle").and_then(Value::as_i64).unwrap_or(0),
                )
            })
            .collect();
        let press = |out: &mut String, at: Spot, angle: i64| {
            let wall = (angle as f64).to_radians();
            let by = |v: f64, far: f64| (v * far) as i32;
            let stand = [
                at[0] - by(wall.sin(), 48.0),
                at[1],
                at[2] - by(wall.cos(), 48.0),
            ];
            let aim = [
                at[0] + by(wall.sin(), 64.0),
                at[1] + 128,
                at[2] + by(wall.cos(), 64.0),
            ];
            writeln!(out, "go {} {} {}", stand[0], stand[1], stand[2]).unwrap();
            writeln!(out, "use {} {} {}", aim[0], aim[1], aim[2]).unwrap();
        };
        let mut here = level
            .rooms
            .iter()
            .position(|r| r.role == Role::Start)
            .unwrap();
        let mut seen = vec![here];
        let go =
            |out: &mut String, at: Spot| writeln!(out, "go {} {} {}", at[0], at[1], at[2]).unwrap();
        let home = &level.rooms[here].area;
        for (kind, at, _) in things.iter().filter(|_| !plain) {
            let lies = (0..3).all(|i| home.min[i] <= at[i] && at[i] <= home.max[i]);
            if lies
                && ["gun_", "ammo_", "armor_"]
                    .iter()
                    .any(|k| kind.starts_with(k))
            {
                go(&mut out, *at);
            }
        }
        loop {
            let done = |tag: i32, seen: &[usize]| {
                seen.iter().any(|&i| {
                    matches!(level.rooms[i].role, Role::Arena | Role::Boss)
                        && switch_out(&level, i) == Some(tag)
                        || lever_of(&level, i) == Some(i64::from(tag))
                })
            };
            let open = |l: &Link, seen: &[usize]| match l.way {
                Way::Key(_) => seen.iter().any(|&i| level.rooms[i].role == Role::Key),
                Way::Switch(tag) => done(tag, seen),
                _ => true,
            };
            let mut trail: Vec<Vec<(usize, Vec<Spot>)>> = Vec::new();
            let mut found = None;
            let shut = matches!(level.rooms[here].role, Role::Arena | Role::Boss)
                .then(|| switch_out(&level, here))
                .flatten();
            let passes = [
                &[Role::Arena, Role::Boss, Role::Exit][..],
                &[Role::Exit],
                &[],
            ];
            for (pass, last) in passes.into_iter().enumerate() {
                if found.is_some() {
                    break;
                }
                trail = vec![Vec::new()];
                let mut reached = vec![here];
                let mut at = 0;
                while at < reached.len() && found.is_none() {
                    for link in level.links.iter().filter(|l| open(l, &seen)) {
                        let mut line = if link.path.is_empty() {
                            link.mouths.to_vec()
                        } else {
                            link.path.clone()
                        };
                        let to = if link.from == reached[at] {
                            link.to
                        } else if link.to == reached[at] {
                            line.reverse();
                            link.from
                        } else {
                            continue;
                        };
                        let role = level.rooms[to].role;
                        let wait = !seen.contains(&to) && !plain && last.contains(&role);
                        let through = reached[at] != here
                            || shut.is_none_or(|tag| link.way == Way::Switch(tag));
                        if reached.contains(&to) || wait || !through {
                            continue;
                        }
                        let mut path = trail[at].clone();
                        path.push((to, line));
                        reached.push(to);
                        trail.push(path);
                        let early =
                            plain && (pass == 0 && role != Role::Exit || role == Role::Secret);
                        if !seen.contains(&to) && !early {
                            found = Some(trail.len() - 1);
                            break;
                        }
                    }
                    at += 1;
                }
            }
            let Some(found) = found else {
                break;
            };
            for (to, line) in &trail[found] {
                line.iter().for_each(|&at| go(&mut out, at));
                here = *to;
            }
            seen.push(here);
            writeln!(out, "# in {here}").unwrap();
            let room = level.rooms[here].area;
            writeln!(out, "clear 2200 1").unwrap();
            let mut left: Vec<Spot> = things
                .iter()
                .filter(|(k, at, _)| {
                    !plain
                        && ["gun_", "ammo_", "food_", "armor_", "item_"]
                            .iter()
                            .any(|p| k.starts_with(p))
                        && at[1] <= room.min[1] + 32
                        && (0..3).all(|i| room.min[i] <= at[i] && at[i] <= room.max[i])
                })
                .map(|t| t.1)
                .collect();
            let mut now = center(&room);
            while let Some(i) = (0..left.len()).min_by_key(|&i| apart(left[i], now)) {
                now = left.swap_remove(i);
                go(&mut out, now);
            }
            for (kind, at, angle) in &things {
                let lies = (0..3).all(|i| room.min[i] <= at[i] && at[i] <= room.max[i]);
                if lies && kind.starts_with("switch_") {
                    press(&mut out, *at, *angle);
                }
                if plain && lies && kind.ends_with("key") {
                    go(&mut out, *at);
                }
            }
            writeln!(out, "clear 3000 1").unwrap();
        }
        let (exit, angle) = level.exit;
        for _ in 0..4 {
            press(&mut out, exit, i64::from(angle));
        }
        let map = read_files(&files).unwrap();
        let mut routes = Routes::new(&map);
        let every = (0..routes.barriers.len()).collect();
        let mut last = level.start.0.map(|v| v as f32);
        let mut walked = String::new();
        for line in out.lines() {
            let to: Vec<f32> = line
                .strip_prefix("go ")
                .into_iter()
                .flat_map(|l| l.split(' ').map(|n| n.parse().unwrap()))
                .collect();
            let hops = (to.len() == 3)
                .then(|| {
                    let goal = [to[0], to[1], to[2]];
                    let (from, end) = (routes.standing(last)?, routes.standing(goal)?);
                    last = goal;
                    routes.path(from, &[end], &every, &[])
                })
                .flatten();
            for hop in hops.iter().flatten().skip(1) {
                let word = if matches!(hop.by, By::Leap | By::Sprint) {
                    "leap"
                } else {
                    "go"
                };
                let [x, y, z] = hop.at;
                writeln!(walked, "{word} {x:.0} {y:.0} {z:.0}").unwrap();
            }
            if hops.is_none() {
                writeln!(walked, "{line}").unwrap();
            }
        }
        std::fs::write(format!("{}.route", of("OUT")), walked).unwrap();
    }
}
