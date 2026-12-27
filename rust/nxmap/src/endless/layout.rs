use super::fights::PATIENCE;
use super::outside::{self, Plot};
use super::rooms;
use super::space::{Area, Floor, Link, Rng, Role, Roof, Room, Spot, Way};
use super::theme::Theme;
use serde_json::json;

pub const GRID: i32 = 64;
const WALL: i32 = 128;
const APART: i32 = 96;
const FAR: i32 = 14_000;
const TRIES: u32 = 48;
const PLANS: u32 = 90;
const KEYS: [(&str, &str); 3] = [
    ("keydoor_red", "item_redkey"),
    ("keydoor_green", "item_greenkey"),
    ("keydoor_blue", "item_bluekey"),
];

type Flat = [i32; 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dir {
    pub axis: usize,
    pub sign: i32,
}

const DIRS: [Dir; 4] = [
    Dir { axis: 0, sign: 1 },
    Dir { axis: 0, sign: -1 },
    Dir { axis: 1, sign: 1 },
    Dir { axis: 1, sign: -1 },
];

impl Dir {
    pub fn back(self) -> Self {
        Self {
            axis: self.axis,
            sign: -self.sign,
        }
    }

    pub fn step(self, from: Flat, by: i32) -> Flat {
        let mut to = from;
        to[self.axis] += self.sign * by;
        to
    }

    pub fn angle(self) -> i32 {
        match (self.axis, self.sign) {
            (0, 1) => 270,
            (0, _) => 90,
            (_, 1) => 180,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    Plain,
    Eight(i32),
    Missing(i32, i32, Flat),
    Round,
}

fn flat_box(a: Flat, b: Flat, low: i32, high: i32) -> Area {
    Area {
        min: [a[0].min(b[0]), low, a[1].min(b[1])],
        max: [a[0].max(b[0]), high, a[1].max(b[1])],
    }
}

fn wider(area: &Area, by: i32) -> Area {
    Area {
        min: [area.min[0] - by, area.min[1], area.min[2] - by],
        max: [area.max[0] + by, area.max[1], area.max[2] + by],
    }
}

pub fn over(a: &Area, b: &Area) -> bool {
    [0, 2]
        .iter()
        .all(|&i| a.min[i] < b.max[i] && b.min[i] < a.max[i])
}

fn snap(value: i32) -> i32 {
    value.div_euclid(GRID) * GRID
}

#[derive(Clone, Debug)]
struct Cell {
    area: Area,
    cut: Cut,
    role: Role,
    sky: bool,
}

impl Cell {
    fn low(&self, axis: usize) -> i32 {
        self.area.min[axis * 2]
    }

    fn high(&self, axis: usize) -> i32 {
        self.area.max[axis * 2]
    }

    fn face(&self, dir: Dir) -> i32 {
        if dir.sign > 0 {
            self.high(dir.axis)
        } else {
            self.low(dir.axis)
        }
    }

    fn openings(&self, dir: Dir, width: i32) -> Option<(i32, i32)> {
        let side = 1 - dir.axis;
        let (mut low, mut high) = (self.low(side), self.high(side));
        let edge = width / 2 + GRID;
        match self.cut {
            Cut::Plain => {}
            Cut::Eight(c) => {
                low += c;
                high -= c;
            }
            Cut::Missing(sx, sz, size) => {
                let signs = [sx, sz];
                if signs[dir.axis] == dir.sign {
                    if signs[side] > 0 {
                        high -= size[side];
                    } else {
                        low += size[side];
                    }
                }
            }
            Cut::Round => {
                let middle = snap(i32::midpoint(low, high));
                return Some((middle, middle));
            }
        }
        let (low, high) = (low + edge, high - edge);
        (low <= high).then_some((low, high))
    }

    fn opening(&self, dir: Dir, width: i32, rng: &mut Rng) -> Option<i32> {
        let (low, high) = self.openings(dir, width)?;
        if rng.chance(45) {
            return Some(snap(i32::midpoint(low, high)));
        }
        Some((snap(rng.range(low, high))).clamp(low, high))
    }

    fn corners(&self) -> Vec<Flat> {
        let ([ax, _, az], [bx, _, bz]) = (self.area.min, self.area.max);
        match self.cut {
            Cut::Plain => vec![[ax, az], [bx, az], [bx, bz], [ax, bz]],
            Cut::Eight(c) => vec![
                [ax + c, az],
                [bx - c, az],
                [bx, az + c],
                [bx, bz - c],
                [bx - c, bz],
                [ax + c, bz],
                [ax, bz - c],
                [ax, az + c],
            ],
            Cut::Missing(sx, sz, [cx, cz]) => {
                let (x, z) = (
                    if sx > 0 { bx - cx } else { ax + cx },
                    if sz > 0 { bz - cz } else { az + cz },
                );
                match (sx > 0, sz > 0) {
                    (true, true) => vec![[ax, az], [bx, az], [bx, z], [x, z], [x, bz], [ax, bz]],
                    (true, false) => vec![[ax, az], [x, az], [x, z], [bx, z], [bx, bz], [ax, bz]],
                    (false, true) => vec![[ax, az], [bx, az], [bx, bz], [x, bz], [x, z], [ax, z]],
                    (false, false) => vec![[x, az], [bx, az], [bx, bz], [ax, bz], [ax, z], [x, z]],
                }
            }
            Cut::Round => {
                let (mx, mz) = (i32::midpoint(ax, bx), i32::midpoint(az, bz));
                let r = (bx - ax) / 2;
                let (s, m) = (r * 268 / 1000, r * 732 / 1000);
                [
                    [-s, -r],
                    [s, -r],
                    [m, -m],
                    [r, -s],
                    [r, s],
                    [m, m],
                    [s, r],
                    [-s, r],
                    [-m, m],
                    [-r, s],
                    [-r, -s],
                    [-m, -m],
                ]
                .iter()
                .map(|p| [mx + p[0], mz + p[1]])
                .collect()
            }
        }
    }
}

#[derive(Clone, Debug)]
struct Route {
    points: Vec<Flat>,
    dirs: [Dir; 2],
    boxes: Vec<(Flat, Flat)>,
    width: i32,
    gap: i32,
    rise: i32,
}

impl Route {
    fn new(points: Vec<Flat>, dirs: [Dir; 2], width: i32, rise: i32) -> Option<Self> {
        let gap = if rise == 0 {
            WALL
        } else {
            (rise.abs() * 2).max(320) / GRID * GRID
        };
        let legs = points.len().checked_sub(1).filter(|&n| n > 0)?;
        let long = |i: usize| -> Option<i32> {
            let (a, b) = (points.get(i)?, points.get(i + 1)?);
            Some((a[0] - b[0]).abs() + (a[1] - b[1]).abs())
        };
        let mut boxes = Vec::new();
        if !(legs == 1 && long(0)? <= gap) {
            for i in 0..legs {
                let (mut a, mut b) = (*points.get(i)?, *points.get(i + 1)?);
                let along = usize::from(a[0] == b[0]);
                let sign = (b[along] - a[along]).signum();
                if sign == 0 {
                    return None;
                }
                let start = if i == 0 { WALL } else { -width / 2 };
                let end = if i + 1 == legs { gap } else { -width / 2 };
                if long(i)? - start - end < if legs == 1 { 192 } else { width } {
                    return None;
                }
                a[along] += sign * start;
                b[along] -= sign * end;
                a[1 - along] -= width / 2;
                b[1 - along] += width / 2;
                boxes.push((a, b));
            }
        }
        Some(Self {
            points,
            dirs,
            boxes,
            width,
            gap,
            rise,
        })
    }

    fn cover(&self) -> Vec<Area> {
        let mut out: Vec<Area> = self
            .boxes
            .iter()
            .map(|b| flat_box(b.0, b.1, 0, 1))
            .collect();
        let free = self.gap - if out.is_empty() { 2 * WALL } else { WALL };
        if free > 0
            && let Some(last) = self.points.last()
        {
            let back = self.dirs[1].back();
            let near = back.step(*last, WALL);
            let mut area = flat_box(near, back.step(near, free), 0, 1);
            let side = (1 - back.axis) * 2;
            area.min[side] -= self.width / 2;
            area.max[side] += self.width / 2;
            out.push(area);
        }
        out
    }

    fn long(&self) -> i32 {
        let legs = self.points.windows(2);
        legs.map(|w| match w {
            [a, b] => (a[0] - b[0]).abs() + (a[1] - b[1]).abs(),
            _ => 0,
        })
        .sum()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gate {
    Free,
    Key(u8),
    Field,
    Shut,
    Clear,
    Hidden,
}

#[derive(Clone, Debug)]
struct Join {
    from: usize,
    to: usize,
    route: Route,
    gate: Gate,
}

#[derive(Default)]
struct Draft {
    cells: Vec<Cell>,
    joins: Vec<Join>,
    taken: Vec<Area>,
    sinks: bool,
}

struct Wish {
    role: Role,
    size: Spot,
    cut: Cut,
    sky: bool,
}

fn wish(role: Role, number: u32, rng: &mut Rng) -> Wish {
    let mut sides = |a: (i32, i32), b: (i32, i32), c: (i32, i32)| {
        let (w, l) = (rng.range(a.0, a.1) * 128, rng.range(b.0, b.1) * 128);
        let (w, l) = if rng.chance(50) { (w, l) } else { (l, w) };
        [w, rng.range(c.0, c.1) * GRID, l]
    };
    let size = match role {
        Role::Start => sides((4, 5), (5, 7), (6, 7)),
        Role::Quiet => sides((5, 7), (7, 9), (7, 9)),
        Role::Fight => sides((8, 12), (11, 16), (10, 14)),
        Role::Key => sides((7, 9), (8, 11), (9, 12)),
        Role::Arena => sides((13, 16), (14, 19), (14, 18)),
        Role::Boss => sides((20, 25), (21, 28), (22, 26)),
        Role::Secret => sides((3, 4), (3, 5), (4, 5)),
        Role::Exit => sides((4, 5), (5, 7), (6, 7)),
    };
    let mut wish = Wish {
        role,
        size,
        cut: Cut::Plain,
        sky: false,
    };
    let small = size[0].min(size[2]);
    match role {
        Role::Fight | Role::Arena | Role::Boss => {
            wish.sky = rng.chance(if role == Role::Fight { 42 } else { 40 }) && number > 0;
            match rng.below(10) {
                0..=2 => wish.cut = Cut::Eight(snap(small / 4)),
                3..=5 if role != Role::Boss => {
                    let sign = |up: bool| if up { 1 } else { -1 };
                    let (sx, sz) = (sign(rng.chance(50)), sign(rng.chance(50)));
                    let part = [snap(size[0] * 2 / 5), snap(size[2] * 2 / 5)];
                    wish.cut = Cut::Missing(sx, sz, part);
                }
                6 | 7 if role == Role::Fight => {
                    let side = 1536 + 128 * rng.range(0, 2);
                    wish.size = [side, 1152 + 64 * rng.range(0, 6), side];
                    wish.cut = Cut::Round;
                }
                _ => {}
            }
        }
        Role::Key | Role::Quiet if rng.chance(35) => wish.cut = Cut::Eight(128),
        _ => {}
    }
    wish
}

impl Draft {
    fn fits(&self, parts: &[Area]) -> bool {
        parts.iter().all(|part| {
            let near = wider(part, APART);
            let far = [0, 2]
                .iter()
                .any(|&a| part.min[a] < -FAR || part.max[a] > FAR);
            !far && !self.taken.iter().any(|t| over(&near, t))
        })
    }

    fn put(&mut self, cell: Cell) {
        self.taken.push(cell.area);
        self.cells.push(cell);
    }

    fn grow(&mut self, from: usize, wish: &Wish, gate: Gate, rng: &mut Rng) -> bool {
        for _ in 0..TRIES {
            if let Some((cell, route)) = self.reach(from, wish, gate, rng) {
                let mut parts = route.cover();
                parts.push(cell.area);
                if self.fits(&parts) {
                    parts.pop();
                    self.taken.append(&mut parts);
                    let to = self.cells.len();
                    self.put(cell);
                    self.joins.push(Join {
                        from,
                        to,
                        route,
                        gate,
                    });
                    return true;
                }
            }
        }
        false
    }

    fn reach(&self, from: usize, wish: &Wish, gate: Gate, rng: &mut Rng) -> Option<(Cell, Route)> {
        let a = self.cells.get(from)?;
        let d1 = *rng.pick(&DIRS)?;
        let mut width = *rng.pick(&[320, 384])?;
        let mut rise: i32 = 0;
        let mut d2 = d1;
        let level = gate == Gate::Shut;
        let style = match gate {
            Gate::Hidden => 0,
            _ if a.role == Role::Start => 63 + rng.below(37),
            _ if gate == Gate::Free => rng.below(100),
            _ => 43 + rng.below(57),
        };
        if gate == Gate::Hidden {
            width = 192;
        } else if style < 25 {
            width = 256;
        }
        let side = a.opening(d1, width, rng)?;
        let mut at = [0; 2];
        at[d1.axis] = a.face(d1);
        at[1 - d1.axis] = side;
        let mut points = vec![at];
        let turned = Dir {
            axis: 1 - d1.axis,
            sign: if rng.chance(50) { 1 } else { -1 },
        };
        let mut climb = |rng: &mut Rng, percent: u32| {
            if !level && rng.chance(percent) {
                rise = *rng
                    .pick(&[-256, -192, -160, -128, -96, 96, 128, 160, 192, 256])
                    .unwrap_or(&96);
                if self.sinks {
                    rise = -rise.abs();
                }
            }
            if rise == 0 {
                WALL
            } else {
                (rise.abs() * 2).max(320) / GRID * GRID
            }
        };
        match style {
            0..=24 => at = d1.step(at, WALL),
            25..=42 => {
                let gap = climb(rng, 100);
                at = d1.step(at, gap);
            }
            43..=62 => {
                let gap = climb(rng, 55);
                at = d1.step(at, WALL + gap + rng.range(6, 14) * GRID);
            }
            63..=80 => {
                let gap = climb(rng, 45);
                at = d1.step(at, WALL + width / 2 + rng.range(5, 9) * GRID);
                points.push(at);
                at = turned.step(at, width + rng.range(4, 12) * GRID);
                points.push(at);
                at = d1.step(at, gap + width / 2 + rng.range(5, 8) * GRID);
            }
            _ => {
                let gap = climb(rng, 50);
                d2 = turned;
                at = d1.step(at, WALL + width / 2 + rng.range(5, 11) * GRID);
                points.push(at);
                at = d2.step(at, gap + width / 2 + rng.range(5, 11) * GRID);
            }
        }
        points.push(at);
        let route = Route::new(points, [d1, d2], width, rise)?;
        let floor = a.area.min[1] + rise;
        if floor.abs() > if self.sinks { 1600 } else { 600 } {
            return None;
        }
        let mut cell = Cell {
            area: Area {
                min: [0, floor, 0],
                max: [wish.size[0], floor + wish.size[1], wish.size[2]],
            },
            cut: wish.cut,
            role: wish.role,
            sky: wish.sky,
        };
        let inside = cell.opening(d2.back(), width, rng)?;
        let mut shift = [0; 2];
        shift[d2.axis] = at[d2.axis] - cell.face(d2.back());
        shift[1 - d2.axis] = at[1 - d2.axis] - inside;
        for (axis, by) in [(0, shift[0]), (2, shift[1])] {
            cell.area.min[axis] += by;
            cell.area.max[axis] += by;
        }
        Some((cell, route))
    }

    fn close(&mut self, pairs: &[(usize, usize)], rng: &mut Rng) -> bool {
        let mut best: Option<(i32, usize, usize, Route)> = None;
        for &(from, to) in pairs {
            let (Some(a), Some(b)) = (self.cells.get(from), self.cells.get(to)) else {
                continue;
            };
            let rise = b.area.min[1] - a.area.min[1];
            for _ in 0..40 {
                let width = 320;
                let (Some(&d1), Some(&d2)) = (rng.pick(&DIRS), rng.pick(&DIRS)) else {
                    continue;
                };
                let ends = (a.opening(d1, width, rng), b.opening(d2.back(), width, rng));
                let (Some(s1), Some(s2)) = ends else {
                    continue;
                };
                let (mut p, mut q) = ([0; 2], [0; 2]);
                p[d1.axis] = a.face(d1);
                p[1 - d1.axis] = s1;
                q[d2.axis] = b.face(d2.back());
                q[1 - d2.axis] = s2;
                let ahead = (q[d1.axis] - p[d1.axis]) * d1.sign;
                let points = if d1 == d2 {
                    if ahead < WALL {
                        continue;
                    }
                    if s1 == s2 {
                        vec![p, q]
                    } else {
                        let gap = if rise == 0 {
                            WALL
                        } else {
                            (rise.abs() * 2).max(320) / GRID * GRID
                        };
                        let middle = snap((ahead - gap + WALL) / 2);
                        vec![p, d1.step(p, middle), d1.back().step(q, ahead - middle), q]
                    }
                } else if d1.axis != d2.axis {
                    let reach = (q[d2.axis] - p[d2.axis]) * d2.sign;
                    if ahead <= 0 || reach <= 0 {
                        continue;
                    }
                    vec![p, d1.step(p, ahead), q]
                } else {
                    continue;
                };
                let long: i32 = points
                    .windows(2)
                    .map(|w| match w {
                        [a, b] => (a[0] - b[0]).abs() + (a[1] - b[1]).abs(),
                        _ => 0,
                    })
                    .sum();
                if long > 4200 || best.as_ref().is_some_and(|b| b.0 <= long) {
                    continue;
                }
                let Some(route) = Route::new(points, [d1, d2], width, rise) else {
                    continue;
                };
                if self.fits(&route.cover()) {
                    best = Some((long, from, to, route));
                }
            }
        }
        let Some((_, from, to, route)) = best else {
            return false;
        };
        self.taken.extend(route.cover());
        self.joins.push(Join {
            from,
            to,
            route,
            gate: Gate::Free,
        });
        true
    }

    fn walked(&self, last: usize) -> i32 {
        let mut out = 0;
        let mut at: Option<Flat> = None;
        for join in self
            .joins
            .iter()
            .filter(|j| j.to <= last && j.to == j.from + 1)
        {
            if let (Some(a), Some(b)) = (at, join.route.points.first()) {
                let (x, z) = ((a[0] - b[0]).abs(), (a[1] - b[1]).abs());
                out += x.max(z) + x.min(z) / 2;
            }
            out += join.route.long();
            at = join.route.points.last().copied();
        }
        out
    }

    fn joined(&self, a: usize, b: usize) -> bool {
        self.joins
            .iter()
            .any(|j| (j.from, j.to) == (a, b) || (j.from, j.to) == (b, a))
    }
}

fn pairs(draft: &Draft, among: &[usize]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (i, &a) in among.iter().enumerate() {
        for &b in among.iter().skip(i + 1) {
            if !draft.joined(a, b) {
                out.push((a, b));
            }
        }
    }
    out
}

fn first(role: Role, number: u32, rng: &mut Rng) -> Cell {
    let wish = wish(role, number, rng);
    Cell {
        area: Area {
            min: [0; 3],
            max: wish.size,
        },
        cut: Cut::Plain,
        role,
        sky: false,
    }
}

fn hub_floor(number: u32, rng: &mut Rng) -> Option<Draft> {
    let mut draft = Draft::default();
    draft.put(first(Role::Start, number, rng));
    let arena = number > 1 && rng.chance(50);
    let lock = if rng.chance(50) {
        Gate::Key(rng.below(3) as u8)
    } else {
        Gate::Field
    };
    let next = |rng: &mut Rng| {
        if rng.chance(45) {
            Role::Quiet
        } else {
            Role::Fight
        }
    };
    let mut hall = wish(Role::Arena, number, rng);
    hall.role = Role::Fight;
    hall.cut = if rng.chance(50) {
        Cut::Eight(snap(hall.size[0].min(hall.size[2]) / 4))
    } else {
        Cut::Plain
    };
    let way = next(rng);
    let steps = [
        (0, wish(Role::Fight, number, rng), Gate::Free),
        (1, hall, Gate::Free),
        (2, wish(way, number, rng), Gate::Free),
        (3, wish(Role::Key, number, rng), Gate::Free),
        (2, wish(next(rng), number, rng), lock),
    ];
    for (from, wish, gate) in &steps {
        if !draft.grow(*from, wish, *gate, rng) {
            return None;
        }
    }
    let mut last = 5;
    for (role, gate) in [
        if arena {
            (Role::Arena, Gate::Shut)
        } else {
            (Role::Fight, Gate::Free)
        },
        (Role::Exit, if arena { Gate::Clear } else { Gate::Free }),
    ] {
        if !draft.grow(last, &wish(role, number, rng), gate, rng) {
            return None;
        }
        last = draft.cells.len() - 1;
    }
    let long: i32 = draft.joins.iter().map(|j| j.route.long()).sum();
    if !(10_500..=20_000).contains(&long) {
        return None;
    }
    let mut before = vec![1, 2, 3, 4];
    if rng.chance(60) {
        let extra = wish(next(rng), number, rng);
        if draft.grow(*rng.pick(&[2, 3, 4])?, &extra, Gate::Free, rng) {
            before.push(draft.cells.len() - 1);
        }
    }
    for chance in [100, 60] {
        if rng.chance(chance) {
            let ways = pairs(&draft, &before);
            draft.close(&ways, rng);
        }
    }
    hide(&mut draft, 1 + rng.below(2), number, rng);
    Some(draft)
}

fn plain_floor(number: u32, sinks: bool, rng: &mut Rng) -> Option<Draft> {
    let mut draft = Draft {
        sinks,
        ..Draft::default()
    };
    draft.put(first(Role::Start, number, rng));
    let arena = number > 1 && rng.chance(60);
    let lock = if rng.chance(60) {
        Gate::Key(rng.below(3) as u8)
    } else {
        Gate::Field
    };
    let early = arena && rng.chance(40);
    let second = if rng.chance(60) {
        Role::Quiet
    } else {
        Role::Fight
    };
    let steps = if early {
        [
            (Role::Fight, Gate::Free),
            (Role::Arena, Gate::Shut),
            (Role::Quiet, Gate::Clear),
            (Role::Fight, Gate::Free),
            (Role::Fight, lock),
            (Role::Exit, Gate::Free),
        ]
    } else {
        [
            (Role::Fight, Gate::Free),
            (second, Gate::Free),
            (Role::Fight, Gate::Free),
            (if arena { Role::Quiet } else { Role::Fight }, lock),
            if arena {
                (Role::Arena, Gate::Shut)
            } else {
                (Role::Fight, Gate::Free)
            },
            (Role::Exit, if arena { Gate::Clear } else { Gate::Free }),
        ]
    };
    let mut last = 0;
    for (role, gate) in steps {
        let wish = wish(role, number, rng);
        if !draft.grow(last, &wish, gate, rng) {
            return None;
        }
        last = draft.cells.len() - 1;
    }
    if !(14_800..=25_000).contains(&draft.walked(last)) {
        return None;
    }
    let key = draft.cells.len();
    let free = if early { [3, 4] } else { [2, 3] };
    let turn = usize::from(rng.chance(60));
    let guarded = wish(Role::Key, number, rng);
    if !draft.grow(free[turn], &guarded, Gate::Free, rng)
        && !draft.grow(free[1 - turn], &guarded, Gate::Free, rng)
    {
        return None;
    }
    let mut before = vec![free[0], free[1], key];
    if !early {
        before.push(1);
    }
    if rng.chance(70) {
        let role = if rng.chance(50) {
            Role::Quiet
        } else {
            Role::Fight
        };
        let extra = wish(role, number, rng);
        let from = *rng.pick(&free)?;
        let from = if rng.chance(33) { key } else { from };
        if draft.grow(from, &extra, Gate::Free, rng) {
            before.push(draft.cells.len() - 1);
        }
    }
    let ways = pairs(&draft, &before);
    if !draft.close(&ways, rng) {
        return None;
    }
    if rng.chance(50) {
        let ways = pairs(&draft, &before);
        draft.close(&ways, rng);
    }
    hide(&mut draft, 1 + rng.below(2), number, rng);
    Some(draft)
}

fn boss_floor(number: u32, rng: &mut Rng) -> Option<Draft> {
    let mut draft = Draft::default();
    draft.put(first(Role::Start, number, rng));
    for (role, gate) in [
        (Role::Fight, Gate::Free),
        (Role::Quiet, Gate::Free),
        (Role::Boss, Gate::Shut),
        (Role::Quiet, Gate::Clear),
        (Role::Exit, Gate::Free),
    ] {
        let wish = wish(role, number, rng);
        if !draft.grow(draft.cells.len() - 1, &wish, gate, rng) {
            return None;
        }
    }
    hide(&mut draft, 1, number, rng);
    Some(draft)
}

fn hide(draft: &mut Draft, count: u32, number: u32, rng: &mut Rng) {
    for _ in 0..count {
        let small = wish(Role::Secret, number, rng);
        let mut order: Vec<usize> = (1..draft.cells.len())
            .filter(|&i| {
                draft.cells.get(i).is_some_and(|c| {
                    matches!(c.role, Role::Fight | Role::Quiet | Role::Key) && c.cut != Cut::Round
                })
            })
            .collect();
        rng.shuffle(&mut order);
        for from in order {
            if draft.grow(from, &small, Gate::Hidden, rng) {
                break;
            }
        }
    }
}

pub fn gates(level: &Floor) -> Vec<(i64, i64)> {
    let held = |i: usize| {
        let role = level.rooms.get(i).map(|r| r.role);
        matches!(role, Some(Role::Arena | Role::Boss))
    };
    let doors = level.links.iter().filter(|l| held(l.from));
    doors
        .filter_map(|l| match l.way {
            Way::Switch(tag) => Some((i64::from(tag) - 1, i64::from(tag))),
            _ => None,
        })
        .collect()
}

pub fn release(level: &mut Floor, gates: &[(i64, i64)]) {
    for &(entered, done) in gates {
        let actors = level.plan.get("actors").and_then(|a| a.as_array());
        if !actors.into_iter().flatten().any(|a| a["sends"] == done) {
            let at = level.start.0;
            level.add("actors", json!({"kind": "timed_trig", "at": at, "tag": entered, "sends": done, "set": {"value": 60}}));
        }
    }
}

pub fn lay(level: &mut Floor, theme: &'static Theme, rng: &mut Rng) -> Result<(), String> {
    let number = level.number;
    let boss = number > 0 && number.is_multiple_of(5);
    let form = rng.below(100);
    let mut draft = (0..PLANS)
        .find_map(|_| {
            if boss {
                boss_floor(number, rng)
            } else if form < 40 {
                hub_floor(number, rng)
            } else {
                plain_floor(number, form < 60, rng)
            }
        })
        .ok_or("layout: no arrangement of the rooms fits")?;
    if theme.outdoors {
        for cell in &mut draft.cells {
            cell.sky |= match cell.role {
                Role::Secret => false,
                Role::Quiet => rng.chance(50),
                _ => true,
            };
        }
    }
    if let Some(last) = draft.cells.iter().position(|c| c.role == Role::Boss) {
        for cell in draft.cells.iter_mut().skip(last + 1) {
            cell.sky = false;
        }
    }
    write(level, &draft, rng)
}

fn plots(draft: &Draft) -> (Vec<Plot>, Vec<Area>) {
    let plots = draft.cells.iter().map(|c| Plot {
        area: c.area,
        role: c.role,
        sky: c.sky,
    });
    let mut halls = Vec::new();
    for join in &draft.joins {
        let of = |i: usize| draft.cells.get(i).map_or(0, |c| c.area.min[1]);
        let floors = [of(join.from), of(join.to)];
        for mut part in join.route.cover() {
            part.min[1] = floors[0].min(floors[1]);
            part.max[1] = floors[0].max(floors[1]) + 480;
            halls.push(part);
        }
    }
    (plots.collect(), halls)
}

fn steps(draft: &Draft) -> Vec<u32> {
    let mut out = vec![u32::MAX; draft.cells.len()];
    if let Some(start) = out.first_mut() {
        *start = 0;
    }
    for _ in 0..draft.cells.len() {
        for join in &draft.joins {
            let of = |i: usize| out.get(i).copied().unwrap_or(u32::MAX);
            let (a, b) = (of(join.from), of(join.to));
            for (at, value) in [
                (join.from, b.saturating_add(1)),
                (join.to, a.saturating_add(1)),
            ] {
                if let Some(old) = out.get_mut(at) {
                    *old = (*old).min(value);
                }
            }
        }
    }
    out
}

fn write(level: &mut Floor, draft: &Draft, rng: &mut Rng) -> Result<(), String> {
    let steps = steps(draft);
    let (plots, halls) = plots(draft);
    let sky = outside::plan(&plots, &halls, rng);
    for (i, cell) in draft.cells.iter().enumerate() {
        let name = format!("r{i}");
        let yard = sky.yards.iter().find(|y| y.room == i);
        let mut cell = cell.clone();
        if let Some(yard) = yard {
            cell.area.max[1] = yard.area.min[1];
        }
        let corners = cell.corners();
        let mut room = json!({"name": name});
        if cell.cut == Cut::Plain {
            room["min"] = json!(cell.area.min);
            room["max"] = json!(cell.area.max);
        } else {
            room["corners"] = json!(corners);
            room["bottom"] = json!(cell.area.min[1]);
            room["top"] = json!(cell.area.max[1]);
        }
        if cell.sky && yard.is_none() {
            room["sky"] = json!(((cell.area.max[1] - cell.area.min[1]) * 5 / 8).max(448));
        }
        level.add("rooms", room);
        level.rooms.push(Room {
            name,
            area: cell.area,
            role: cell.role,
            step: steps.get(i).copied().unwrap_or(0),
            open_sky: cell.sky,
            yard: yard.is_some(),
            kind: "",
            solid: if cell.cut == Cut::Plain {
                Vec::new()
            } else {
                outside(&cell.area, &corners)
            },
            corners,
            keep: Vec::new(),
            stands: Vec::new(),
        });
    }
    for (n, yard) in sky.yards.iter().enumerate() {
        let (min, max) = (yard.area.min, yard.area.max);
        level.add(
            "rooms",
            json!({"name": format!("roof{n}"), "min": min, "max": max, "sky": 0}),
        );
        level.roofs.push(Roof {
            room: Some(yard.room),
            area: yard.area,
            reached: yard.joined,
        });
    }
    for (n, walk) in sky.walks.iter().enumerate() {
        level.add(
            "rooms",
            json!({"name": format!("walk{n}"), "min": walk.min, "max": walk.max, "sky": 96}),
        );
        level.roofs.push(Roof {
            room: None,
            area: *walk,
            reached: true,
        });
    }
    let shut = level.tag();
    let done = level.tag();
    let field = level.tag();
    let free = level.tag();
    for (n, join) in draft.joins.iter().enumerate() {
        connect(level, n, join, [shut, done, field], rng)?;
    }
    ends(level, draft)?;
    windows(level, draft);
    goals(level, draft, [shut, free, field], rng)?;
    outside::climbs(level, rng);
    for i in 0..level.rooms.len() {
        rooms::furnish(level, i, rng);
    }
    Ok(())
}

pub fn inside(corners: &[Flat], x: i32, z: i32) -> bool {
    let mut crossed = false;
    for (i, a) in corners.iter().enumerate() {
        let Some(b) = corners.get((i + 1) % corners.len().max(1)) else {
            continue;
        };
        if (a[1] > z) != (b[1] > z) {
            let run = i64::from(b[1] - a[1]);
            let hit = i64::from(b[0] - a[0]) * i64::from(z - a[1]);
            let side = i64::from(x - a[0]) * run;
            if (side < hit) == (run > 0) {
                crossed = !crossed;
            }
        }
    }
    crossed
}

fn outside(area: &Area, corners: &[Flat]) -> Vec<Area> {
    let mut out: Vec<Area> = Vec::new();
    let mut x = area.min[0];
    while x < area.max[0] {
        let mut z = area.min[2];
        let mut run: Option<i32> = None;
        while z <= area.max[2] {
            let open = z >= area.max[2]
                || [[1, 1], [63, 1], [1, 63], [63, 63]]
                    .iter()
                    .all(|c| inside(corners, x + c[0], z + c[1]));
            match (open, run) {
                (false, None) => run = Some(z),
                (true, Some(from)) => {
                    let part = Area {
                        min: [x, area.min[1], from],
                        max: [x + GRID, area.max[1], z],
                    };
                    let same = out.iter_mut().find(|o| {
                        o.max[0] == x && o.min[2] == part.min[2] && o.max[2] == part.max[2]
                    });
                    match same {
                        Some(wider) => wider.max[0] = x + GRID,
                        None => out.push(part),
                    }
                    run = None;
                }
                _ => {}
            }
            z += GRID;
        }
        x += GRID;
    }
    out
}

fn spot(p: Flat, y: i32) -> Spot {
    [p[0], y, p[1]]
}

fn mouth(p: Flat, inward: Dir, width: i32, floor: i32, deep: i32) -> Area {
    let mut area = flat_box(p, inward.step(p, deep), floor, floor + 256);
    let side = (1 - inward.axis) * 2;
    area.min[side] -= width / 2 + 32;
    area.max[side] += width / 2 + 32;
    area
}

fn connect(
    level: &mut Floor,
    n: usize,
    join: &Join,
    [shut, done, field]: [i64; 3],
    rng: &mut Rng,
) -> Result<(), String> {
    let route = &join.route;
    let missing = || "layout: a way without its rooms".to_owned();
    let (a, b) = (
        level.rooms.get(join.from).ok_or_else(missing)?,
        level.rooms.get(join.to).ok_or_else(missing)?,
    );
    let (names, floors) = ([a.name.clone(), b.name.clone()], [a.floor(), b.floor()]);
    let roof = (a.area.max[1] - a.floor()).min(b.area.max[1] - b.floor());
    let (Some(&p), Some(&q)) = (route.points.first(), route.points.last()) else {
        return Err(missing());
    };
    let height = if route.width >= 384 { 448 } else { 384 };
    let halls: Vec<Area> = route
        .boxes
        .iter()
        .map(|b| flat_box(b.0, b.1, floors[0], floors[0] + height))
        .collect();
    let hall = |i: usize| format!("h{n}_{i}");
    for (i, area) in halls.iter().enumerate() {
        level.add(
            "rooms",
            json!({"name": hall(i), "min": area.min, "max": area.max}),
        );
    }
    let across = [p[1 - route.dirs[0].axis], q[1 - route.dirs[1].axis]];
    let gates: Vec<(String, String, i32, bool)> = if halls.is_empty() {
        vec![(names[0].clone(), names[1].clone(), across[0], true)]
    } else {
        vec![
            (names[0].clone(), hall(0), across[0], true),
            (hall(halls.len() - 1), names[1].clone(), across[1], false),
        ]
    };
    let last = gates.len() - 1;
    let doors = rng.below(3);
    let mut wide = 256;
    for (i, (from, to, across, near)) in gates.into_iter().enumerate() {
        let climbs = i == last && route.rise != 0;
        let mut door =
            json!({"from": from, "to": to, "across": across, "width": 256, "height": 256});
        let kind = match join.gate {
            Gate::Key(color) if near => {
                door["kind"] = json!(KEYS.get(usize::from(color)).map_or("keydoor_red", |k| k.0));
                "doors"
            }
            Gate::Field if near => {
                door["kind"] = json!("energydoor");
                door["tag"] = json!(field);
                door["panel"] = json!("energy");
                "doors"
            }
            Gate::Clear if near => {
                door["kind"] = json!("destpathvator_trig");
                door["tag"] = json!(done);
                door["seconds"] = json!(0.8);
                "doors"
            }
            Gate::Shut if i == last => {
                door["kind"] = json!("energydoor");
                door["tag"] = json!(shut);
                door["set"] = json!({"exarg": 1});
                door["panel"] = json!("energy");
                "doors"
            }
            Gate::Hidden => {
                door["width"] = json!(192);
                door["height"] = json!(192);
                wide = 192;
                "corridors"
            }
            _ if climbs => {
                wide = route.width.min(384);
                door["width"] = json!(wide);
                door["height"] = json!(320.min(roof));
                if rng.chance(45) {
                    door["slope"] = json!(true);
                }
                "corridors"
            }
            _ if doors == u32::from(near) || route.boxes.is_empty() && doors == 2 => "doors",
            _ => {
                wide = wide.max(route.width - 64);
                door["width"] = json!(route.width - 64);
                door["height"] = json!(320.min(roof));
                door["frame"] = json!({"width": 32, "depth": 16});
                "corridors"
            }
        };
        level.add(kind, door);
    }
    if join.gate == Gate::Hidden {
        let along = route.dirs[0].axis * 2;
        let mut panel = flat_box(p, route.dirs[0].step(p, 4), floors[0], floors[0] + 192);
        panel.min[2 - along] -= 96;
        panel.max[2 - along] += 96;
        let texture = format!("@{}", names[0]);
        panel.min[1] += 4;
        let (min, max) = (panel.min.map(|v| v - 1), panel.max.map(|v| v + 1));
        level.add(
            "blocks",
            json!({"min": panel.min, "max": panel.max, "texture": texture}),
        );
        level.add("surfaces", json!({"min": min, "max": max, "spec": "nocol"}));
        if let Some(room) = level.rooms.get(join.to) {
            let (min, max) = (room.area.min, room.area.max);
            level.add(
                "triggers",
                json!({"kind": "secret", "min": min, "max": max}),
            );
        }
    }
    let way = match join.gate {
        Gate::Key(color) => Way::Key(color),
        Gate::Field => Way::Switch(field as i32),
        Gate::Clear => Way::Switch(done as i32),
        Gate::Hidden => Way::Hidden,
        Gate::Shut => Way::Open,
        Gate::Free => {
            if doors < 2 || route.boxes.is_empty() {
                Way::Door
            } else {
                Way::Open
            }
        }
    };
    for (i, at, inward) in [
        (join.from, p, route.dirs[0].back()),
        (join.to, q, route.dirs[1]),
    ] {
        let floor = floors[usize::from(i == join.to)];
        if let Some(room) = level.rooms.get_mut(i) {
            let deep = (room.area.max[inward.axis * 2] - room.area.min[inward.axis * 2]) / 2;
            room.keep
                .push(mouth(at, inward, wide, floor, deep.min(256)));
        }
    }
    let mut path: Vec<Spot> = route.points.iter().map(|&p| spot(p, floors[0])).collect();
    if let Some(end) = path.last_mut() {
        end[1] = floors[1];
    }
    if route.rise != 0 && !route.boxes.is_empty() {
        let foot = route.dirs[1].back().step(q, route.gap);
        path.insert(path.len() - 1, spot(foot, floors[0]));
    }
    level.links.push(Link {
        from: join.from,
        to: join.to,
        way,
        mouths: [spot(p, floors[0]), spot(q, floors[1])],
        width: wide,
        height: if join.gate == Gate::Hidden { 192 } else { 256 },
        path,
        halls,
    });
    Ok(())
}

pub fn walls(room: &Room, back: i32) -> Vec<(Spot, Dir)> {
    let corners = &room.corners;
    let mut out = Vec::new();
    for (i, a) in corners.iter().enumerate() {
        let Some(b) = corners.get((i + 1) % corners.len().max(1)) else {
            continue;
        };
        for axis in [0, 1] {
            let long = (a[1 - axis] - b[1 - axis]).abs();
            if a[axis] != b[axis] || long < 256 {
                continue;
            }
            let middle = [i32::midpoint(a[0], b[0]), i32::midpoint(a[1], b[1])];
            for sign in [1, -1] {
                let dir = Dir { axis, sign };
                let probe = dir.step(middle, 32);
                if inside(corners, probe[0], probe[1]) {
                    out.push((spot(dir.step(middle, back), room.floor()), dir));
                }
            }
        }
    }
    out
}

fn ends(level: &mut Floor, draft: &Draft) -> Result<(), String> {
    let of = |role: Role| draft.cells.iter().position(|c| c.role == role);
    let start = of(Role::Start).ok_or("layout: no start")?;
    let exit = of(Role::Exit).ok_or("layout: no exit")?;
    for (i, back, deep) in [(start, 128, 256), (exit, 64, 320)] {
        let mouth = level
            .ways_of(i)
            .next()
            .map(|l| {
                if l.from == i {
                    l.mouths[0]
                } else {
                    l.mouths[1]
                }
            })
            .ok_or("layout: a room without a way")?;
        let room = level.rooms.get_mut(i).ok_or("layout: a room is missing")?;
        let away = |s: &(Spot, Dir)| (s.0[0] - mouth[0]).abs() + (s.0[2] - mouth[2]).abs();
        let (at, dir) = walls(room, back)
            .into_iter()
            .filter(|(at, dir)| {
                let flat = [at[0], at[2]];
                !room.keep.iter().any(|k| {
                    k.meets(&flat_box(
                        dir.step(flat, -back),
                        dir.step(flat, 1),
                        at[1],
                        at[1] + 200,
                    )) || k.meets(&Area::around(*at, 192, 192))
                })
            })
            .max_by_key(away)
            .ok_or("layout: no wall for the start or the exit")?;
        let flat = dir.back().step([at[0], at[2]], back);
        room.keep.push(self::mouth(flat, dir, 256, at[1], deep));
        let angle = if i == start {
            let (x, z) = (mouth[0] - at[0], mouth[2] - at[2]);
            let exact = f64::from(-x).atan2(f64::from(-z)).to_degrees();
            (exact / 15.0).round() as i32 * 15
        } else {
            dir.angle()
        };
        if i == start {
            level.start = (at, angle);
        } else {
            level.exit = (at, angle);
        }
    }
    let (at, angle) = level.start;
    level
        .plan
        .insert("start".into(), json!({"at": at, "angle": angle}));
    let (at, angle) = level.exit;
    level.plan.insert(
        "exit".into(),
        json!({"at": at, "angle": angle, "label": "next floor"}),
    );
    Ok(())
}

fn windows(level: &mut Floor, draft: &Draft) {
    let mut found: Vec<(u32, u32, usize, usize, Dir, i32)> = Vec::new();
    for (i, a) in draft.cells.iter().enumerate() {
        for (k, b) in draft.cells.iter().enumerate() {
            let shown = matches!(b.role, Role::Fight | Role::Arena | Role::Key | Role::Boss);
            let quiet = matches!(a.role, Role::Exit | Role::Secret | Role::Arena);
            if i == k || !shown || quiet {
                continue;
            }
            for dir in DIRS {
                let gap = (b.face(dir.back()) - a.face(dir)) * dir.sign;
                let ways = (a.openings(dir, 192), b.openings(dir.back(), 192));
                let (Some(near), Some(far)) = ways else {
                    continue;
                };
                let (low, high) = (near.0.max(far.0), near.1.min(far.1));
                if !(WALL..=768).contains(&gap) || low > high {
                    continue;
                }
                let steps = |n: usize| level.rooms.get(n).map_or(0, |r| r.step);
                let worth =
                    if steps(k) > steps(i) { 2 } else { 0 } + u32::from(!draft.joined(i, k));
                let mut across = snap(low + 63);
                while across <= high {
                    let off = (across - i32::midpoint(low, high)).unsigned_abs();
                    found.push((worth, off / 64, i, k, dir, across));
                    across += 64;
                }
            }
        }
    }
    found.sort_by_key(|f| (std::cmp::Reverse(f.0), f.1));
    let mut seen: Vec<(usize, usize)> = Vec::new();
    let mut made = 0;
    for (_, _, i, k, dir, across) in found {
        if seen.contains(&(i.min(k), i.max(k))) {
            continue;
        }
        let (Some(a), Some(b)) = (level.rooms.get(i), level.rooms.get(k)) else {
            continue;
        };
        let sill = a.floor().max(b.floor()) + 80;
        let high = a.area.max[1].min(b.area.max[1]);
        let (from, to) = match (draft.cells.get(i), draft.cells.get(k)) {
            (Some(a), Some(b)) => (a.face(dir), b.face(dir.back())),
            _ => continue,
        };
        if made == 2 || sill + 224 > high || sill - a.floor() > 200 {
            continue;
        }
        let mut p = [0; 2];
        p[dir.axis] = from;
        p[1 - dir.axis] = across;
        let mut q = p;
        q[dir.axis] = to;
        let mut strip = flat_box(p, q, sill, sill + 160);
        let side = (1 - dir.axis) * 2;
        strip.min[side] -= 96;
        strip.max[side] += 96;
        let mut inner = wider(&strip, 32);
        inner.min[dir.axis * 2] += 40;
        inner.max[dir.axis * 2] -= 40;
        let blocked = draft.taken.iter().any(|t| over(&inner, t));
        let views = [
            (i, mouth(p, dir.back(), 192, a.floor(), 160)),
            (k, mouth(q, dir, 192, b.floor(), 160)),
        ];
        let used = views.iter().any(|(n, area)| {
            level
                .rooms
                .get(*n)
                .is_none_or(|r| r.keep.iter().any(|o| o.meets(area)))
        });
        if blocked || used || level.windows.iter().any(|w| over(&inner, w)) {
            continue;
        }
        let names = [a.name.clone(), b.name.clone()];
        level.add("windows", json!({"from": names[0], "to": names[1], "across": across, "width": 192, "height": 160, "sill": 80, "glass": "none", "frame": {"width": 24, "depth": 16}}));
        let mut pane = strip;
        let middle = i32::midpoint(strip.min[dir.axis * 2], strip.max[dir.axis * 2]);
        pane.min[dir.axis * 2] = middle - 4;
        pane.max[dir.axis * 2] = middle + 4;
        level.add("movers", json!({"kind": "hardglass", "min": pane.min, "max": pane.max, "texture": "glass", "set": {"alpha": 0.4}}));
        for (n, area) in views {
            if let Some(room) = level.rooms.get_mut(n) {
                room.keep.push(area);
            }
        }
        level.windows.push(strip);
        seen.push((i.min(k), i.max(k)));
        made += 1;
    }
}

fn goals(
    level: &mut Floor,
    draft: &Draft,
    [shut, free, field]: [i64; 3],
    rng: &mut Rng,
) -> Result<(), String> {
    let missing = || "layout: a goal without its room".to_owned();
    for join in &draft.joins {
        match join.gate {
            Gate::Key(color) => {
                let i = draft
                    .cells
                    .iter()
                    .position(|c| c.role == Role::Key)
                    .ok_or_else(missing)?;
                let room = level.rooms.get_mut(i).ok_or_else(missing)?;
                let at = [
                    snap(i32::midpoint(room.area.min[0], room.area.max[0])),
                    room.floor(),
                    snap(i32::midpoint(room.area.min[2], room.area.max[2])),
                ];
                let foot = Area::around(at, 192, 32);
                if !room.free(&foot) {
                    return Err("layout: no place for the key".into());
                }
                room.keep.push(Area::around(at, 384, 256));
                let item = KEYS.get(usize::from(color)).map_or("item_redkey", |k| k.1);
                level.add("blocks", json!({"min": foot.min, "max": foot.max}));
                level.add(
                    "actors",
                    json!({"kind": item, "at": [at[0], at[1] + 32, at[2]]}),
                );
            }
            Gate::Field => {
                let i = draft
                    .cells
                    .iter()
                    .position(|c| c.role == Role::Key)
                    .ok_or_else(missing)?;
                let room = level.rooms.get_mut(i).ok_or_else(missing)?;
                let mut places = walls(room, 64);
                rng.shuffle(&mut places);
                let (at, dir) = places
                    .into_iter()
                    .find(|(at, _)| room.free(&Area::around(*at, 128, 200)))
                    .ok_or("layout: no wall for the switch")?;
                let flat = dir.back().step([at[0], at[2]], 64);
                room.keep.push(mouth(flat, dir, 192, at[1], 256));
                level.add(
                    "actors",
                    json!({"kind": "switch_3", "at": at, "angle": dir.angle(), "sends": field}),
                );
            }
            Gate::Shut => {
                let room = level.rooms.get(join.to).ok_or_else(missing)?;
                let dir = join.route.dirs[1];
                let (mut min, mut max) = (room.area.min, room.area.max);
                if dir.sign > 0 {
                    min[dir.axis * 2] += 160;
                } else {
                    max[dir.axis * 2] -= 160;
                }
                max[1] = min[1] + 512;
                let limit = PATIENCE[usize::from(room.role == Role::Boss)];
                level.add(
                    "triggers",
                    json!({"kind": "trig", "min": min, "max": max, "sends": shut}),
                );
                level.add(
                    "actors",
                    json!({"kind": "timed_trig", "at": level.start.0, "tag": shut, "sends": free, "set": {"value": limit}}),
                );
                level.add(
                    "actors",
                    json!({"kind": "timed_trig", "at": level.start.0, "tag": free, "sends": shut, "set": {"value": 1}}),
                );
            }
            Gate::Clear => {
                let room = level.rooms.get(join.to).ok_or_else(missing)?;
                let (min, mut max) = (room.area.min, room.area.max);
                max[1] = min[1] + 256;
                level.add(
                    "triggers",
                    json!({"kind": "trig", "min": min, "max": max, "tag": shut, "sends": free}),
                );
            }
            _ => {}
        }
    }
    Ok(())
}
