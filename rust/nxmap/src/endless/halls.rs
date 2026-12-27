use super::dress::{Dresser, HEAD, Wall, bays, grown, rows};
use super::fights::spaces;
use super::space::{Area, Floor, Leap, Link, Rng, Role, Room, Way};
use super::theme::{Lamp, Outside, Piece, Theme, Walk};
use serde_json::json;

const NEAR: i32 = 48;
const SKY: i32 = 96;
const GUARDED: i32 = 640;
const GLASS: f64 = 0.35;

struct Leg {
    name: String,
    hall: Area,
    side: usize,
    from: i32,
    to: i32,
    width: i32,
    top: i32,
    busy: Vec<Area>,
}

impl Leg {
    fn wall(&self, side: usize) -> Wall {
        Wall::of(&self.hall, self.side + side)
    }

    fn long(&self) -> i32 {
        self.to - self.from
    }

    fn middle(&self) -> i32 {
        i32::midpoint(self.from, self.to)
    }
}

fn legs(n: usize, link: &Link) -> Vec<Leg> {
    let last = link.halls.len().saturating_sub(1);
    let boxes = link.halls.iter().zip(link.path.windows(2)).enumerate();
    boxes
        .filter_map(|(i, (hall, pair))| {
            let [a, b] = pair else { return None };
            let axis = if a[0] == b[0] { 2 } else { 0 };
            let width = hall.max[2 - axis] - hall.min[2 - axis];
            let mut ends = [hall.min[axis], hall.max[axis]];
            let up = usize::from(b[axis] > a[axis]);
            let turns = [i > 0, i < last];
            if turns[0] {
                ends[1 - up] += if up == 1 { width } else { -width };
            }
            if turns[1] {
                ends[up] += if up == 1 { -width } else { width };
            }
            Some(Leg {
                name: format!("h{n}_{i}"),
                hall: *hall,
                side: if axis == 2 { 0 } else { 2 },
                from: ends[0],
                to: ends[1],
                width,
                top: hall.max[1],
                busy: Vec::new(),
            })
        })
        .collect()
}

pub fn walk(level: &mut Floor, theme: &'static Theme, rng: &mut Rng) {
    let mut dresser = Dresser { level, theme, rng };
    let mut looks = theme.walks.to_vec();
    dresser.rng.shuffle(&mut looks);
    let mut ends = theme.ends.to_vec();
    dresser.rng.shuffle(&mut ends);
    let links = dresser.level.links.clone();
    let number = dresser.level.number;
    let wanted = match number {
        0 | 1 => 0,
        2..=5 => dresser.rng.below(2) as usize,
        _ => 1 + dresser.rng.below(2) as usize,
    };
    let mut turn = 0;
    for (n, link) in links.iter().enumerate() {
        if link.way != Way::Hidden && !link.halls.is_empty() {
            let accent = [&theme.counter, &theme.ahead, &theme.lamp][turn % 3];
            let mut legs = legs(n, link);
            if turn > 0 && dresser.level.leaps.len() < wanted {
                dresser.leap(link, &mut legs);
            }
            dresser.passage(legs, turn, accent, &mut looks, &mut ends);
            turn += 1;
        }
    }
}

fn next<T: Copy>(list: &mut [T]) -> Option<T> {
    let first = list.first().copied();
    list.rotate_left(1.min(list.len()));
    first
}

impl Dresser<'_> {
    fn passage(
        &mut self,
        mut legs: Vec<Leg>,
        turn: usize,
        accent: &'static Lamp,
        looks: &mut Vec<Walk>,
        ends: &mut [Piece],
    ) {
        let theme = self.theme;
        let (wall, floor) = match turn % 3 {
            0 => (theme.wall_alt, theme.floor_alt),
            1 => (theme.wall, theme.floor),
            _ => (theme.wall_alt, theme.floor),
        };
        for part in rows(&mut self.level.plan, "rooms") {
            let name = part.get("name").and_then(|n| n.as_str());
            if legs.iter().any(|l| Some(l.name.as_str()) == name) {
                part.insert("wall".to_owned(), json!(wall));
                part.insert("floor".to_owned(), json!(floor));
            }
        }
        for i in 1..legs.len() {
            for (this, that) in [(i - 1, i), (i, i - 1)] {
                let (Some(leg), Some(other)) = (legs.get(this), legs.get(that)) else {
                    continue;
                };
                let across = Wall::of(&other.hall, other.side);
                let far = if across.axis == 0 { 2 } else { 0 };
                let middle = i32::midpoint(leg.hall.min[far], leg.hall.max[far]);
                let end = i32::midpoint(other.hall.min[far], other.hall.max[far]);
                let side = other.side + usize::from(end > middle);
                let along = leg.wall(0).base + leg.width / 2;
                self.focus(&other.hall, side, along, leg.width, accent, ends);
            }
        }
        let mut order: Vec<usize> = (0..legs.len()).collect();
        order.sort_by_key(|&i| legs.get(i).map(|l| -l.long()));
        for i in order {
            let Some(leg) = legs.get_mut(i) else {
                continue;
            };
            if leg.long() >= 256 {
                self.overlook(leg);
                let found = (0..looks.len()).find(|&k| {
                    looks
                        .get(k)
                        .is_some_and(|w| self.look(*w, leg, accent, ends))
                });
                if let Some(found) = found {
                    let used = looks.remove(found);
                    if used != Walk::Broken {
                        looks.push(used);
                    }
                }
            }
        }
        let holes: Vec<Area> = legs.iter().flat_map(|l| l.busy.iter().copied()).collect();
        let boxes: Vec<Area> = legs.iter().map(|l| l.hall).collect();
        let mut lit: Vec<[i32; 2]> = Vec::new();
        for leg in &legs {
            self.ribs(leg, &boxes, &holes);
            if !theme.outdoors {
                self.level.add("trims", json!({"room": leg.name, "at": 0, "height": 24, "depth": 8, "texture": theme.trim}));
            }
            let wall = leg.wall(0);
            for along in bays(wall.from + 96, wall.to - 96, 400) {
                let at = wall.at(along, leg.width / 2, leg.top - 48);
                let near = |p: &[i32; 2]| (p[0] - at[0]).abs() + (p[1] - at[2]).abs() < 288;
                let hung = Area::around([at[0], at[1] - 8, at[2]], 96, 120);
                if lit.iter().any(near) || holes.iter().any(|h| h.meets(&hung)) {
                    continue;
                }
                lit.push([at[0], at[2]]);
                self.lamp(at, &theme.lamp, 860, 2.7, 64);
            }
        }
    }

    fn ribs(&mut self, leg: &Leg, boxes: &[Area], holes: &[Area]) {
        let theme = self.theme;
        let (wall, width) = (leg.wall(0), leg.width);
        for along in bays(wall.from + 64, wall.to - 64, 384) {
            let rib = |out: [i32; 2], up: [i32; 2]| wall.area([along - 20, along + 20], out, up);
            let whole = rib([-4, width + 4], [wall.floor, wall.top + 4]);
            let others = boxes.iter().filter(|b| **b != leg.hall);
            if others.map(|b| grown(b, 48)).any(|b| b.meets(&whole))
                || holes.iter().any(|h| h.meets(&whole))
            {
                continue;
            }
            for part in [
                rib([0, 20], [wall.floor, wall.top]),
                rib([width - 20, width], [wall.floor, wall.top]),
                rib([20, width - 20], [wall.top - 36, wall.top]),
            ] {
                self.block(&part, theme.trim);
            }
        }
    }

    fn leap(&mut self, link: &Link, legs: &mut [Leg]) {
        let fights = |i: usize| {
            let role = self.level.rooms.get(i).map(|r| r.role);
            matches!(role, Some(Role::Fight | Role::Key))
        };
        let Some(room) = [link.to, link.from].into_iter().find(|&i| fights(i)) else {
            return;
        };
        let skin = self.theme.wall_alt;
        let Some(leg) = legs.iter_mut().find(|l| l.long() >= 576) else {
            return;
        };
        let first = self.rng.below(2) as usize;
        for along in [leg.from + 176, leg.to - 176, leg.middle()] {
            for side in [first, 1 - first] {
                let wall = leg.wall(side);
                let along = along.div_euclid(32) * 32;
                let around = wall.area(
                    [along - 160, along + 160],
                    [-304, -1],
                    [wall.floor - 32, wall.floor + 288],
                );
                let ahead = if along < leg.middle() { 200 } else { -200 };
                let ends = [along + ahead - 32, along + ahead + 32];
                let zone = wall.area(ends, [0, leg.width], [wall.floor, wall.floor + 256]);
                if !self.calm(&zone) || !self.open_to(&around) {
                    continue;
                }
                let up = [wall.floor, wall.floor + 256];
                let cell = wall.area([along - 128, along + 128], [-256, -64], up);
                let name = self.cut(&cell, skin, None);
                let tag = self.level.tag();
                self.level.add(
                    "doors",
                    json!({"from": leg.name, "to": name, "kind": "destpathvator_trig", "tag": tag, "across": along,
                        "width": 192, "height": 224, "seconds": 0.6, "panel": "bigdoor8", "wall": skin}),
                );
                self.level.add(
                    "triggers",
                    json!({"kind": "trig", "min": zone.min, "max": zone.max, "sends": tag}),
                );
                self.level.add(
                    "triggers",
                    json!({"kind": "alertmonst", "min": cell.min, "max": cell.max, "tag": tag}),
                );
                self.level.leaps.push(Leap {
                    room,
                    tag,
                    at: wall.at(along, -160, wall.floor),
                    angle: wall.angle(),
                });
                leg.busy.push(wall.area(
                    [along - 144, along + 144],
                    [-8, 48],
                    [wall.floor, leg.top],
                ));
                return;
            }
        }
    }

    fn calm(&self, zone: &Area) -> bool {
        let shut = |i: usize| {
            let role = self.level.rooms.get(i).map(|r| r.role);
            matches!(role, Some(Role::Arena | Role::Boss))
        };
        let near = |at: &[i32; 3]| {
            (0..3).all(|a| zone.min[a] - GUARDED < at[a] && at[a] < zone.max[a] + GUARDED)
        };
        let gates = self
            .level
            .links
            .iter()
            .filter(|l| shut(l.from) || shut(l.to));
        !gates.flat_map(|l| &l.mouths).any(near)
    }

    fn open_to(&self, wanted: &Area) -> bool {
        !spaces(self.level).iter().any(|s| s.meets(wanted))
    }

    fn cut(&mut self, area: &Area, wall: &str, sky: Option<i32>) -> String {
        let count = self.level.plan.get("rooms").and_then(|r| r.as_array());
        let name = format!("bay{}", count.map_or(0, Vec::len));
        let mut part = json!({"name": name, "min": area.min, "max": area.max, "wall": wall, "floor": self.theme.floor_alt});
        if let Some(sky) = sky {
            part["sky"] = json!(sky);
        }
        self.level.add("rooms", part);
        name
    }

    fn recess(&mut self, wall: &Wall, along: [i32; 2], deep: i32, tall: i32) -> Option<Area> {
        let up = [wall.floor, wall.floor + tall];
        let around = wall.area(
            [along[0] - NEAR, along[1] + NEAR],
            [-deep - NEAR, -1],
            [up[0] - NEAR, up[1] + NEAR],
        );
        if !self.open_to(&around) {
            return None;
        }
        let area = wall.area(along, [-deep, 0], up);
        let skin = self.theme.inset;
        self.cut(
            &area,
            if skin == "tile215" {
                self.theme.wall
            } else {
                skin
            },
            None,
        );
        self.surround(wall, along, up);
        Some(area)
    }

    fn surround(&mut self, wall: &Wall, along: [i32; 2], up: [i32; 2]) {
        let skin = self.theme.trim;
        let gap = wall.top - up[1];
        let high = up[1] + if gap > HEAD { 16 } else { gap };
        for a in [[along[0] - 16, along[0]], [along[1], along[1] + 16]] {
            self.block(&wall.area(a, [0, 14], [up[0], high]), skin);
        }
        self.block(&wall.area(along, [0, 14], [up[1], high]), skin);
        if up[0] > wall.floor {
            let ends = [along[0] - 16, along[1] + 16];
            self.block(&wall.area(ends, [0, 14], [up[0] - 16, up[0]]), skin);
        }
    }

    fn within(&mut self, area: &Area, side: usize, along: i32, top: i32, piece: Piece) -> bool {
        self.level.rooms.push(Room {
            name: String::new(),
            area: *area,
            role: Role::Quiet,
            step: 0,
            open_sky: false,
            yard: false,
            kind: "",
            corners: Vec::new(),
            keep: Vec::new(),
            solid: Vec::new(),
            stands: Vec::new(),
        });
        let mut wall = Wall::of(area, side);
        if top < wall.top {
            (wall.top, wall.open) = (top, true);
        }
        let made = self.piece(self.level.rooms.len() - 1, &wall, along, piece);
        self.level.rooms.pop();
        made
    }

    fn filled(&mut self, area: &Area, side: usize, accent: &Lamp, ends: &mut [Piece]) {
        let wall = Wall::of(area, side);
        for _ in 0..ends.len() {
            let Some(piece) = next(ends) else {
                return;
            };
            if self.within(area, side, wall.middle(), area.max[1], piece) {
                break;
            }
        }
        let deep = area.max[2 - wall.axis] - area.min[2 - wall.axis];
        for by in [-1, 1] {
            let at = wall.at(
                wall.middle() + by * (wall.long() / 2 - 24),
                deep - 24,
                wall.top - 48,
            );
            self.light(at, accent.color, 620, 1.5);
        }
    }

    fn focus(
        &mut self,
        hall: &Area,
        side: usize,
        along: i32,
        width: i32,
        accent: &Lamp,
        ends: &mut [Piece],
    ) {
        let mut wall = Wall::of(hall, side);
        wall.top = hall.max[1];
        let half = (width / 2 - 16).min(144);
        let tall = (wall.top - wall.floor - 48).min(352);
        if let Some(area) = self.recess(&wall, [along - half, along + half], 176, tall) {
            self.filled(&area, side, accent, ends);
        }
    }

    fn look(&mut self, walk: Walk, leg: &mut Leg, accent: &Lamp, ends: &mut [Piece]) -> bool {
        let along_walls = matches!(
            walk,
            Walk::Line | Walk::Pipes | Walk::Vault | Walk::Cave | Walk::Broken
        );
        if along_walls && !leg.busy.is_empty() {
            return false;
        }
        match walk {
            Walk::Niches => self.niches(leg, accent, ends),
            Walk::Terrace => self.terrace(leg, accent),
            Walk::Vista => self.vista(leg, accent),
            Walk::Skylight => self.skylight(leg),
            Walk::Open => self.gorge(leg),
            Walk::Cave => self.cave(leg, true),
            Walk::Pipes => self.pipes(leg, accent),
            Walk::Gutter => self.gutter(leg, accent),
            Walk::Canal => self.canal(leg),
            Walk::Grate => self.grate(leg),
            Walk::Line => self.line(leg, accent),
            Walk::Vault => self.vault(leg, accent),
            Walk::Broken => self.broken(leg),
        }
    }

    fn niches(&mut self, leg: &mut Leg, accent: &Lamp, ends: &mut [Piece]) -> bool {
        if leg.long() < 336 {
            return false;
        }
        let start = self.rng.below(2) as usize;
        let mut made = 0;
        for (k, along) in bays(leg.from, leg.to, 384).into_iter().enumerate() {
            for side in [(start + k) % 2, (start + k + 1) % 2] {
                let wall = leg.wall(side);
                let tall = (leg.top - wall.floor - 80).min(304);
                if let Some(area) = self.recess(&wall, [along - 136, along + 136], 176, tall) {
                    self.filled(&area, leg.side + side, accent, ends);
                    leg.busy.push(grown(&area, 24));
                    made += 1;
                    break;
                }
            }
        }
        made > 0
    }

    fn beside(
        &mut self,
        leg: &Leg,
        long: i32,
        deeps: &[i32],
        up: [i32; 2],
    ) -> Option<(usize, Area)> {
        let along = [leg.middle() - long / 2, leg.middle() + long / 2];
        let first = self.rng.below(2) as usize;
        for deep in deeps {
            for side in [first, 1 - first] {
                let wall = leg.wall(side);
                let around = wall.area(
                    [along[0] - NEAR, along[1] + NEAR],
                    [-deep - NEAR, -1],
                    [wall.floor + up[0] - NEAR, wall.floor + up[1] + NEAR],
                );
                if self.open_to(&around) {
                    let up = [wall.floor + up[0], wall.floor + up[1]];
                    return Some((side, wall.area(along, [-deep, 0], up)));
                }
            }
        }
        None
    }

    fn terrace(&mut self, leg: &mut Leg, accent: &Lamp) -> bool {
        let long = (leg.long() - 32).min(1024) / 64 * 64;
        let high = leg.top - leg.hall.min[1] + SKY;
        if long < 448 {
            return false;
        }
        let Some((side, area)) = self.beside(leg, long, &[512, 416, 320], [0, high]) else {
            return false;
        };
        let theme = self.theme;
        let brim = 208 + 32 * self.rng.range(0, 2);
        self.cut(&area, theme.wall, Some(brim));
        let wall = leg.wall(side);
        let ends = [leg.middle() - long / 2, leg.middle() + long / 2];
        for along in bays(ends[0] - 112, ends[1] + 112, 224) {
            if along - 24 > ends[0] && along + 24 < ends[1] {
                self.pillar(
                    wall.at(along, -28, wall.floor),
                    [24; 2],
                    leg.top - wall.floor,
                    8,
                    theme.trim,
                );
                self.pillar(wall.at(along, -28, wall.floor), [32; 2], 28, 8, theme.trim);
            }
        }
        self.block(
            &wall.area(ends, [-56, 0], [leg.top - 28, leg.top]),
            theme.trim,
        );
        leg.busy.push(grown(&area, 24));
        let mut kinds = theme.corners.to_vec();
        kinds.extend(theme.ends);
        self.rng.shuffle(&mut kinds);
        for along in bays(ends[0], ends[1], 320) {
            for _ in 0..3 {
                let Some(piece) = next(&mut kinds) else {
                    break;
                };
                if self.within(&area, leg.side + side, along, wall.floor + brim, piece) {
                    break;
                }
            }
        }
        let deep = area.max[2 - wall.axis] - area.min[2 - wall.axis];
        for along in bays(ends[0], ends[1], 512) {
            self.light(
                wall.at(along, -deep / 2, wall.floor + 340),
                theme.sun,
                900,
                1.6,
            );
        }
        self.light(
            wall.at(leg.middle(), -deep + 48, wall.floor + 120),
            accent.color,
            600,
            1.4,
        );
        if theme.rain {
            let mut min = area.min;
            min[1] += 8;
            self.level.add(
                "triggers",
                json!({"kind": "rain", "min": min, "max": area.max}),
            );
        }
        true
    }

    fn pane(&mut self, wall: &Wall, along: [i32; 2], deep: i32, up: [i32; 2]) {
        let theme = self.theme;
        self.cut(&wall.area(along, [-deep, 0], up), theme.trim, None);
        let glass = wall.area(along, [-deep / 2 - 4, -deep / 2 + 4], up);
        self.level.add("movers", json!({"kind": "hardglass", "min": glass.min, "max": glass.max, "texture": "glass", "set": {"alpha": GLASS}}));
        self.surround(wall, along, up);
        let mut at = along[0] + 192;
        while at + 96 < along[1] {
            self.block(
                &wall.area([at - 8, at + 8], [-deep / 2 - 14, -deep / 2 + 14], up),
                theme.trim,
            );
            at += 192;
        }
    }

    fn vista(&mut self, leg: &mut Leg, accent: &Lamp) -> bool {
        let long = (leg.long() - 64).min(576) / 64 * 64;
        if long < 256 {
            return false;
        }
        let theme = self.theme;
        let (low, high) = (-320, leg.top - leg.hall.min[1] + 64);
        let first = self.rng.below(2) as usize;
        let mut found = None;
        'all: for deep in [1280, 1024, 768, 576] {
            for wider in [384, 192, 64] {
                for side in [first, 1 - first] {
                    let wall = leg.wall(side);
                    let along = [leg.middle() - long / 2, leg.middle() + long / 2];
                    let beyond = |by: i32| {
                        wall.area(
                            [along[0] - wider - by, along[1] + wider + by],
                            [-64 - deep - by, -64 + by.min(63)],
                            [wall.floor + low - by, wall.floor + high + by],
                        )
                    };
                    if self.open_to(&beyond(NEAR)) {
                        found = Some((wall, along, deep, beyond(0), side));
                        break 'all;
                    }
                }
            }
        }
        let Some((wall, along, deep, area, side)) = found else {
            return false;
        };
        self.pane(&wall, along, 64, [wall.floor + 72, wall.floor + 296]);
        let name = self.cut(&area, theme.wall_alt, Some(-low + 32));
        for part in
            rows(&mut self.level.plan, "rooms").filter(|r| r.get("name") == Some(&json!(name)))
        {
            part.insert("floor".to_owned(), json!(theme.floor));
        }
        leg.busy.push(wall.area(
            [along[0] - 32, along[1] + 32],
            [-8, 40],
            [wall.floor, leg.top],
        ));
        let edge = Wall::of(&area, leg.side + side);
        let mut at = edge.from + 96;
        while at < edge.to - 96 {
            let wide = 64 * self.rng.range(2, 5);
            let back = deep * self.rng.range(20, 62) / 100;
            let tall = (-low + 64 * self.rng.range(1, 6)).min(high - low - 24);
            let thick = 64 * self.rng.range(2, 3);
            let spot = edge.at(at + wide / 2, back, area.min[1]);
            let size = if edge.axis == 0 {
                [wide, tall, thick]
            } else {
                [thick, tall, wide]
            };
            if at + wide < edge.to {
                match theme.outside {
                    Outside::Rocks => self.rock(spot, size, theme.wall),
                    Outside::Towers => self.tower(spot, size, &edge),
                    Outside::Works if self.rng.chance(50) => self.stack(spot, 72, tall - 40),
                    Outside::Works => self.tower(spot, size, &edge),
                    Outside::Ruins => self.ruin(spot, 72, tall * 3 / 4),
                }
            }
            at += wide + 64 * self.rng.range(1, 3);
        }
        for at in bays(edge.from, edge.to, 640) {
            self.light(
                edge.at(at, deep / 2, wall.floor + high - 60),
                theme.sun,
                1300,
                1.8,
            );
            self.light(
                edge.at(at, deep * 3 / 4, area.min[1] + 120),
                accent.color,
                900,
                1.6,
            );
        }
        self.light(
            wall.at(leg.middle(), 60, wall.floor + 200),
            theme.sun,
            420,
            0.9,
        );
        if theme.rain {
            self.level.add(
                "triggers",
                json!({"kind": "rain", "min": area.min, "max": area.max}),
            );
        }
        true
    }

    fn overlook(&mut self, leg: &mut Leg) -> bool {
        let mut found: Vec<(i32, usize, i32, usize)> = Vec::new();
        for side in [0, 1] {
            let wall = leg.wall(side);
            for (i, room) in self.level.rooms.iter().enumerate() {
                let fits = matches!(
                    room.role,
                    Role::Fight | Role::Arena | Role::Boss | Role::Key
                ) && room.floor() <= wall.floor + 32
                    && room.floor() >= wall.floor - 384
                    && room.area.max[1] >= wall.floor + 288;
                for other in Wall::all(room).into_iter().filter(|_| fits) {
                    let gap = (wall.base - other.base) * wall.inward;
                    if other.axis != wall.axis
                        || other.inward == wall.inward
                        || !(64..=512).contains(&gap)
                    {
                        continue;
                    }
                    let from = leg.from.max(other.from + 32) + 112;
                    let to = leg.to.min(other.to - 32) - 112;
                    if from <= to {
                        found.push((gap, i, i32::midpoint(from, to), side));
                    }
                }
            }
        }
        found.sort_unstable();
        for (gap, room, along, side) in found {
            let wall = leg.wall(side);
            let up = [wall.floor + 80, wall.floor + 256];
            let around = wall.area(
                [along - 144, along + 144],
                [-gap + 1, -1],
                [up[0] - 40, up[1] + 40],
            );
            let front = wall.area(
                [along - 112, along + 112],
                [-gap - 160, -gap],
                [wall.floor - 384, up[1]],
            );
            let kept = self
                .level
                .rooms
                .get(room)
                .is_none_or(|r| r.keep.iter().any(|k| k.meets(&front)));
            if kept || !self.open_to(&around) {
                continue;
            }
            self.pane(&wall, [along - 96, along + 96], gap, up);
            self.level
                .windows
                .push(wall.area([along - 96, along + 96], [-gap, 0], up));
            leg.busy
                .push(wall.area([along - 136, along + 136], [-8, 40], [wall.floor, leg.top]));
            if let Some(room) = self.level.rooms.get_mut(room) {
                room.keep.push(front);
            }
            return true;
        }
        false
    }

    fn hole(&mut self, leg: &Leg, along: [i32; 2], out: [i32; 2], sky: i32) -> Option<Area> {
        let wall = leg.wall(0);
        let hole = wall.area(along, out, [leg.top, leg.top + SKY]);
        let mut around = grown(&hole, NEAR);
        around.min[1] += 1;
        around.max[1] += 24;
        if !self.open_to(&around) {
            return None;
        }
        self.cut(&hole, self.theme.trim, Some(sky));
        Some(hole)
    }

    fn skylight(&mut self, leg: &mut Leg) -> bool {
        let theme = self.theme;
        let (wall, middle) = (leg.wall(0), leg.width / 2);
        let mut made = false;
        for along in bays(leg.from, leg.to, 448) {
            let long = 64 * self.rng.range(1, 2);
            let (a, out) = ([along - long, along + long], [middle - 80, middle + 80]);
            let Some(hole) = self.hole(leg, a, out, 40) else {
                continue;
            };
            let lip = [leg.top - 20, leg.top];
            for part in [
                wall.area([a[0] - 20, a[0]], [out[0] - 20, out[1] + 20], lip),
                wall.area([a[1], a[1] + 20], [out[0] - 20, out[1] + 20], lip),
                wall.area(a, [out[0] - 20, out[0]], lip),
                wall.area(a, [out[1], out[1] + 20], lip),
            ] {
                self.block(&part, theme.trim);
            }
            for by in [-32, 32] {
                self.block(
                    &wall.area(
                        a,
                        [middle + by - 5, middle + by + 5],
                        [leg.top - 14, leg.top],
                    ),
                    theme.pipe,
                );
            }
            self.light(wall.at(along, middle, leg.top - 40), theme.sun, 760, 2.6);
            leg.busy.push(grown(&hole, 40));
            made = true;
        }
        for hole in &mut leg.busy {
            hole.min[1] = hole.min[1].min(leg.top - 40);
        }
        made
    }

    fn gorge(&mut self, leg: &mut Leg) -> bool {
        let long = leg.long() / 64 * 64;
        if long < 256 {
            return false;
        }
        let ends = [leg.middle() - long / 2, leg.middle() + long / 2];
        let Some(mut hole) = self.hole(leg, ends, [0, leg.width], 0) else {
            return false;
        };
        let theme = self.theme;
        let wall = leg.wall(0);
        for along in bays(ends[0], ends[1], 420) {
            self.light(
                wall.at(along, leg.width / 2, leg.top + 16),
                theme.sun,
                860,
                2.0,
            );
        }
        if theme.rain {
            let mut min = hole.min;
            min[1] = wall.floor + 8;
            self.level.add(
                "triggers",
                json!({"kind": "rain", "min": min, "max": hole.max}),
            );
        }
        hole.min[1] = wall.floor;
        leg.busy.push(hole);
        if theme.outside == Outside::Rocks {
            self.cave(leg, false);
        } else {
            self.heap(leg);
        }
        true
    }

    fn cave(&mut self, leg: &mut Leg, roofed: bool) -> bool {
        let theme = self.theme;
        let high = leg.top - leg.hall.min[1];
        for side in [0, 1] {
            let wall = leg.wall(side);
            let mut along = leg.from + self.rng.range(40, 140);
            while along < leg.to - 40 {
                let wide = self.rng.range(130, 230);
                let tall = self.rng.range(90, high - 40);
                let out = (leg.width - 224) / 2;
                self.rock_at(&wall, along, wide, tall, out);
                along += wide * self.rng.range(70, 130) / 100;
            }
        }
        if roofed {
            let wall = leg.wall(0);
            for along in bays(leg.from, leg.to, 200) {
                let out = self.rng.range(60, leg.width - 60);
                let (half, down) = (self.rng.range(24, 44), self.rng.range(50, 110));
                let mut points = Vec::new();
                for (up, by) in [(4, half), (-down / 2, half / 2), (-down, 6)] {
                    for (x, z) in [(-1, -1), (1, -1), (1, 1), (-1, 1)] {
                        let lean = self.rng.range(-6, 6);
                        points.push(wall.at(along + x * by + lean, out + z * by, leg.top + up));
                    }
                }
                self.level.add(
                    "hulls",
                    json!({"points": points, "texture": theme.wall_alt}),
                );
            }
        }
        let mut whole = leg.hall;
        whole.max[1] -= 60;
        leg.busy.push(whole);
        true
    }

    fn rock_at(&mut self, wall: &Wall, along: i32, wide: i32, tall: i32, out: i32) {
        let mut points = Vec::new();
        for (up, narrow) in [(-8, 100), (tall * 55 / 100, 84), (tall, 52)] {
            for (x, z) in [(-100, 0), (-62, 86), (0, 100), (62, 80), (100, 0)] {
                let reach = narrow * self.rng.range(80, 104) / 100;
                let far = (z * out * reach / 10_000).max(0);
                points.push(wall.at(
                    along + x * wide / 2 * reach / 10_000,
                    far - 6,
                    wall.floor + up,
                ));
            }
        }
        let skin = self.theme.wall_alt;
        self.level
            .add("hulls", json!({"points": points, "texture": skin}));
    }

    fn heap(&mut self, leg: &mut Leg) {
        let side = self.rng.below(2) as usize;
        let wall = leg.wall(side);
        let mut along = leg.from + 100;
        while along < leg.to - 100 {
            let (wide, tall) = (self.rng.range(140, 240), self.rng.range(50, 190));
            let skin = self.theme.crate_skins[self.rng.below(2) as usize % 2];
            if self.rng.chance(35) {
                let size = self.rng.range(64, 88);
                let turn = self.rng.range(-20, 20);
                self.prop(
                    "crate",
                    wall.at(along, size * 3 / 4, wall.floor),
                    turn,
                    [size; 3],
                    skin,
                    "",
                );
            } else {
                self.rock_at(&wall, along, wide, tall, (leg.width - 200) / 2);
            }
            along += wide + self.rng.range(0, 80);
        }
    }

    fn pipes(&mut self, leg: &mut Leg, accent: &Lamp) -> bool {
        let theme = self.theme;
        let long = leg.long() - 32;
        if long < 256 {
            return false;
        }
        let count = (long / 256).max(1);
        let size = long / count;
        let main = self.rng.below(2) as usize;
        for (side, thick, out) in [(main, 56, 30), (main, 36, 80), (1 - main, 36, 20)] {
            let wall = leg.wall(side);
            for i in 0..count {
                let along = leg.middle() + (2 * i - count + 1) * size / 2;
                let angle = if wall.axis == 0 { 0 } else { 90 };
                self.prop(
                    "pipe",
                    wall.at(along, out, leg.top - thick - 8),
                    angle,
                    [size, thick, thick],
                    theme.pipe,
                    theme.trim,
                );
            }
        }
        let wall = leg.wall(main);
        for along in bays(leg.from, leg.to, 384) {
            self.riser(&wall, along, 26, 20, wall.floor);
            for up in [64, 208] {
                self.pillar(
                    wall.at(along, 26, wall.floor + up),
                    [26; 2],
                    16,
                    8,
                    theme.trim,
                );
            }
            self.light(
                wall.at(along + 96, 56, wall.floor + 180),
                accent.color,
                460,
                1.3,
            );
        }
        let steam = leg.wall(1 - main);
        let at = steam.at(leg.middle(), 44, steam.floor);
        self.block(
            &steam.area(
                [leg.middle() - 32, leg.middle() + 32],
                [8, 72],
                [steam.floor, steam.floor + 4],
            ),
            "tile33",
        );
        self.actor("smokegen", at, 0, Some(8));
        leg.busy.push(wall.area(
            [leg.from, leg.to],
            [0, leg.width],
            [leg.top - 80, leg.top - 60],
        ));
        true
    }

    fn below(&self, pit: &Area) -> bool {
        let mut around = grown(pit, 32);
        around.max[1] -= 1;
        around.min[1] -= 48;
        self.open_to(&around)
    }

    fn gutter(&mut self, leg: &mut Leg, accent: &Lamp) -> bool {
        if leg.long() < 256 {
            return false;
        }
        let ends = [leg.from + 16, leg.to - 16];
        for side in [0, 1] {
            let wall = leg.wall(side);
            let pit = wall.area(ends, [24, 64], [wall.floor - 20, wall.floor]);
            if !self.below(&pit) {
                return side > 0;
            }
            self.level.add(
                "pits",
                json!({"min": pit.min, "max": pit.max, "wall": self.theme.trim}),
            );
            let mut glow = grown(&pit, 1);
            (glow.min[1], glow.max[1]) = (pit.min[1] - 2, pit.min[1] + 2);
            self.level.add("surfaces", json!({"min": glow.min, "max": glow.max, "side": "floor", "texture": accent.strip, "spec": "unlit"}));
            for along in bays(ends[0], ends[1], 288) {
                self.light(wall.at(along, 44, wall.floor + 36), accent.color, 420, 1.1);
            }
        }
        true
    }

    fn canal(&mut self, leg: &mut Leg) -> bool {
        let theme = self.theme;
        let long = (leg.long() - 96).min(640) / 64 * 64;
        if long < 256 {
            return false;
        }
        let wall = leg.wall(0);
        let ends = [leg.middle() - long / 2, leg.middle() + long / 2];
        let pit = wall.area(ends, [0, leg.width], [wall.floor - 80, wall.floor]);
        if !self.below(&pit) {
            return false;
        }
        let water = theme.pools || theme.outdoors;
        let bed = if water { theme.floor } else { "slime" };
        self.level.add(
            "pits",
            json!({"min": pit.min, "max": pit.max, "floor": bed, "wall": theme.trim}),
        );
        let (middle, half) = (leg.width / 2, 72);
        let deck = wall.area(
            [ends[0] - 12, ends[1] + 12],
            [middle - half, middle + half],
            [wall.floor - 20, wall.floor],
        );
        self.level.add("blocks", json!({"min": deck.min, "max": deck.max, "texture": theme.trim, "floor": theme.floor_alt}));
        for along in bays(ends[0], ends[1], 256) {
            for by in [-half + 14, half - 14] {
                self.pillar(
                    wall.at(along, middle + by, wall.floor - 80),
                    [14; 2],
                    60,
                    6,
                    theme.trim,
                );
            }
        }
        if water {
            let mut max = pit.max;
            max[1] -= 16;
            self.level.add(
                "triggers",
                json!({"kind": "topwater", "min": pit.min, "max": max}),
            );
        }
        for (n, along) in bays(ends[0], ends[1], 288).into_iter().enumerate() {
            let out = if n % 2 == 0 { 40 } else { leg.width - 40 };
            let color = if water {
                theme.lamp.color
            } else {
                [0.35, 1.0, 0.4]
            };
            self.light(wall.at(along, out, wall.floor - 4), color, 520, 1.2);
        }
        true
    }

    fn grate(&mut self, leg: &mut Leg) -> bool {
        let theme = self.theme;
        let long = (leg.long() - 32) / 64 * 64;
        if long < 256 {
            return false;
        }
        let wall = leg.wall(0);
        let ends = [leg.middle() - long / 2, leg.middle() + long / 2];
        let middle = leg.width / 2;
        let pit = wall.area(
            ends,
            [middle - 76, middle + 76],
            [wall.floor - 72, wall.floor],
        );
        if !self.below(&pit) {
            return false;
        }
        let hot = theme.lamp.color[0] > theme.lamp.color[2];
        let (skin, color) = if hot {
            ("lava", [1.0, 0.4, 0.1])
        } else {
            ("slime", [0.35, 1.0, 0.4])
        };
        self.level.add(
            "pits",
            json!({"min": pit.min, "max": pit.max, "wall": theme.trim}),
        );
        let mut glow = grown(&pit, 1);
        (glow.min[1], glow.max[1]) = (pit.min[1] - 2, pit.min[1] + 2);
        self.level.add("surfaces", json!({"min": glow.min, "max": glow.max, "side": "floor", "texture": skin, "spec": "unlit"}));
        for by in [-57, -19, 19, 57] {
            self.block(
                &wall.area(
                    ends,
                    [middle + by - 6, middle + by + 6],
                    [wall.floor - 14, wall.floor],
                ),
                theme.pipe,
            );
        }
        for along in bays(ends[0], ends[1], 128) {
            self.block(
                &wall.area(
                    [along - 6, along + 6],
                    [middle - 76, middle + 76],
                    [wall.floor - 16, wall.floor - 2],
                ),
                theme.pipe,
            );
        }
        for along in bays(ends[0], ends[1], 256) {
            self.light(
                wall.at(along + 34, middle, wall.floor - 60),
                color,
                620,
                1.7,
            );
            self.light(wall.at(along, middle, wall.floor + 60), color, 520, 1.3);
        }
        true
    }

    fn line(&mut self, leg: &mut Leg, accent: &Lamp) -> bool {
        if leg.long() < 256 {
            return false;
        }
        for side in [0, 1] {
            let wall = leg.wall(side);
            let ends = [leg.from / 64 * 64, leg.to / 64 * 64];
            let band =
                |up: [i32; 2]| wall.area(ends, [-2, 2], [wall.floor + up[0], wall.floor + up[1]]);
            let belt = band([128, 192]);
            self.level.add("surfaces", json!({"min": belt.min, "max": belt.max, "side": "wall", "texture": accent.strip, "scale": 64, "spec": "unlit"}));
            for up in [[104, 128], [192, 216]] {
                let part = wall.area(ends, [0, 6], [wall.floor + up[0], wall.floor + up[1]]);
                self.block(&part, self.theme.trim);
            }
            for along in bays(leg.from, leg.to, 288) {
                self.light(wall.at(along, 40, wall.floor + 160), accent.color, 440, 1.2);
            }
        }
        true
    }

    fn vault(&mut self, leg: &mut Leg, accent: &Lamp) -> bool {
        if leg.long() < 256 {
            return false;
        }
        let theme = self.theme;
        let (wall, width) = (leg.wall(0), leg.width);
        let torch = theme.ends.contains(&Piece::Torch);
        for (n, along) in bays(leg.from, leg.to, 224).into_iter().enumerate() {
            let part = |out: [i32; 2], down: i32| {
                wall.area([along - 24, along + 24], out, [leg.top - down, leg.top])
            };
            let whole = leg.top - wall.floor;
            for (out, down) in [
                ([0, 28], whole),
                ([28, 64], 104),
                ([64, 104], 64),
                ([104, width - 104], 36),
                ([width - 104, width - 64], 64),
                ([width - 64, width - 28], 104),
                ([width - 28, width], whole),
            ] {
                self.block(&part(out, down), theme.trim);
            }
            let side = leg.wall(n % 2);
            if along + 112 < leg.to {
                if torch {
                    self.brazier(side.at(along + 112, 44, wall.floor), 0);
                } else {
                    let glow = side.area(
                        [along + 96, along + 128],
                        [0, 10],
                        [wall.floor + 96, wall.floor + 224],
                    );
                    self.glow(&glow, accent.strip);
                }
                self.light(
                    side.at(along + 112, 60, wall.floor + 200),
                    accent.color,
                    520,
                    1.6,
                );
            }
        }
        leg.busy
            .push(wall.area([leg.from, leg.to], [0, width], [leg.top - 60, leg.top - 50]));
        for along in bays(leg.from, leg.to, 448) {
            self.light(
                wall.at(along + 112, width / 2, leg.top - 60),
                theme.lamp.color,
                560,
                1.2,
            );
        }
        true
    }

    fn broken(&mut self, leg: &mut Leg) -> bool {
        if leg.long() < 288 {
            return false;
        }
        let theme = self.theme;
        let side = self.rng.below(2) as usize;
        let (wall, middle) = (leg.wall(side), leg.middle());
        let reach = leg.width - 176;
        for by in [-120, -40, 50, 130] {
            let (wide, tall) = (self.rng.range(110, 170), self.rng.range(50, 150));
            let out = reach * self.rng.range(60, 100) / 100;
            self.rock_at(&wall, middle + by, wide, tall, out);
        }
        let hole = wall.area(
            [middle - 128, middle + 128],
            [0, 0],
            [wall.floor + 40, wall.floor + 296],
        );
        self.patch(
            &hole,
            "wall",
            if theme.outdoors {
                theme.wall_alt
            } else {
                "tile05"
            },
        );
        let mut points = Vec::new();
        for along in [middle - 26, middle + 26] {
            for (out, up) in [
                (reach, 0),
                (reach - 44, 0),
                (4, leg.top - wall.floor - 90),
                (4, leg.top - wall.floor - 40),
            ] {
                points.push(wall.at(along + 70, out, wall.floor + up));
            }
        }
        self.level
            .add("hulls", json!({"points": points, "texture": theme.trim}));
        self.actor(
            "sparker",
            wall.at(middle - 60, 60, leg.top - 60),
            0,
            Some(leg.top - wall.floor - 60),
        );
        self.light(
            wall.at(middle - 60, 90, leg.top - 80),
            [0.7, 0.85, 1.0],
            520,
            1.4,
        );
        self.light(
            wall.at(middle, reach, wall.floor + 150),
            theme.lamp.color,
            520,
            1.4,
        );
        let zone = wall.area(
            [middle - 60, middle + 60],
            [0, leg.width],
            [wall.floor, wall.floor + 256],
        );
        if self.calm(&zone) {
            let tag = self.level.tag();
            self.level.add(
                "triggers",
                json!({"kind": "trig", "min": zone.min, "max": zone.max, "sends": tag}),
            );
            let at = wall.at(middle, leg.width / 2, wall.floor + 200);
            self.level
                .add("actors", json!({"kind": "trigquake", "at": at, "tag": tag}));
        }
        leg.busy.push(wall.area(
            [middle - 200, middle + 200],
            [0, leg.width],
            [wall.floor, leg.top - 1],
        ));
        true
    }
}
