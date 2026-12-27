use crate::coder::{Coder, EVEN, Odds, number};
use crate::waves;

pub const WIDTH: usize = 960;
pub const HEIGHT: usize = 540;
pub const RAW: usize = WIDTH * HEIGHT * 3 / 2;
pub const ACROSS: usize = WIDTH / 16;
const DOWN: usize = HEIGHT.div_ceil(16);
const TALL: usize = DOWN * 16;
const FAR: i32 = 255;

const ZIGZAG: [u8; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

pub struct Plane {
    wide: usize,
    tall: usize,
    dots: Vec<u8>,
}

impl Plane {
    pub fn new(wide: usize, tall: usize) -> Self {
        Self {
            wide,
            tall,
            dots: vec![128; wide * tall],
        }
    }

    pub fn wide(&self) -> usize {
        self.wide
    }

    pub fn tall(&self) -> usize {
        self.tall
    }

    pub fn row(&self, y: usize) -> &[u8] {
        self.dots
            .get(y * self.wide..(y + 1) * self.wide)
            .unwrap_or_default()
    }

    pub fn rows(&self, x: usize, y: usize) -> impl Iterator<Item = &[u8]> {
        self.dots
            .get(y * self.wide + x..)
            .unwrap_or_default()
            .chunks(self.wide)
    }

    fn rows_mut(&mut self, x: usize, y: usize) -> impl Iterator<Item = &mut [u8]> {
        self.dots
            .get_mut(y * self.wide + x..)
            .unwrap_or_default()
            .chunks_mut(self.wide)
    }

    pub fn block<const N: usize>(&self, x: usize, y: usize) -> [[u8; N]; N] {
        let mut out = [[0; N]; N];
        for (to, from) in out.iter_mut().zip(self.rows(x, y)) {
            if let Some(from) = from.first_chunk() {
                *to = *from;
            }
        }
        out
    }

    fn put<const N: usize>(&mut self, x: usize, y: usize, block: &[[u8; N]; N]) {
        for (to, from) in self.rows_mut(x, y).zip(block) {
            if let Some(to) = to.first_chunk_mut() {
                *to = *from;
            }
        }
    }

    pub fn fill(&mut self, raw: &[u8], wide: usize) {
        let whole = self.wide;
        let mut rows = self.dots.chunks_exact_mut(whole);
        let mut last = Vec::new();
        for (from, to) in raw.chunks_exact(wide).zip(rows.by_ref()) {
            if let Some((left, right)) = to.split_at_mut_checked(wide) {
                left.copy_from_slice(from);
                right.fill(from.last().copied().unwrap_or(0));
            }
            last.clear();
            last.extend_from_slice(to);
        }
        for to in rows {
            if to.len() == last.len() {
                to.copy_from_slice(&last);
            }
        }
    }

    pub fn moved<const N: usize>(&self, x: i32, y: i32) -> Option<[[u8; N]; N]> {
        let (fx, fy) = ((x & 7) as u16, (y & 7) as u16);
        let (x, y) = (usize::try_from(x >> 3).ok()?, usize::try_from(y >> 3).ok()?);
        if x + N > self.wide || y + N > self.tall {
            return None;
        }
        if fx == 0 && fy == 0 {
            return Some(self.block(x, y));
        }
        if x + N >= self.wide || y + N >= self.tall {
            return None;
        }
        let (a, b) = ((8 - fx) * (8 - fy), fx * (8 - fy));
        let (c, d) = ((8 - fx) * fy, fx * fy);
        let mut out = [[0; N]; N];
        let below = self.rows(x, y + 1);
        for ((to, top), low) in out.iter_mut().zip(self.rows(x, y)).zip(below) {
            let (Some(top0), Some(top1)) = (top.first_chunk::<N>(), next_chunk::<N>(top)) else {
                return None;
            };
            let (Some(low0), Some(low1)) = (low.first_chunk::<N>(), next_chunk::<N>(low)) else {
                return None;
            };
            for ((((to, p), q), r), s) in to.iter_mut().zip(top0).zip(top1).zip(low0).zip(low1) {
                let sum =
                    a * u16::from(*p) + b * u16::from(*q) + c * u16::from(*r) + d * u16::from(*s);
                *to = ((sum + 32) >> 6) as u8;
            }
        }
        Some(out)
    }
}

fn next_chunk<const N: usize>(row: &[u8]) -> Option<&[u8; N]> {
    row.get(1..)?.first_chunk()
}

pub struct Picture {
    pub light: Plane,
    pub tint: [Plane; 2],
}

impl Default for Picture {
    fn default() -> Self {
        let small = || Plane::new(WIDTH / 2, TALL / 2);
        Self {
            light: Plane::new(WIDTH, TALL),
            tint: [small(), small()],
        }
    }
}

impl Picture {
    pub fn read(&mut self, raw: &[u8]) {
        let Some((light, tint)) = raw.split_at_checked(WIDTH * HEIGHT) else {
            return;
        };
        self.light.fill(light, WIDTH);
        for (plane, raw) in self
            .tint
            .iter_mut()
            .zip(tint.chunks(tint.len().div_ceil(2)))
        {
            plane.fill(raw, WIDTH / 2);
        }
    }

    pub fn write(&self, raw: &mut Vec<u8>) {
        raw.clear();
        let small = WIDTH * HEIGHT / 4;
        raw.extend(self.light.dots.iter().take(WIDTH * HEIGHT));
        for plane in &self.tint {
            raw.extend(plane.dots.iter().take(small));
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Way {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Default)]
struct Told {
    way: Option<Way>,
    coded: u8,
}

pub type Levels = [i16; 64];

#[derive(Default, Clone, Copy)]
pub struct Tile {
    pub way: Option<Way>,
    pub levels: [Option<Levels>; 6],
}

#[derive(Clone)]
struct Texture {
    coded: [Odds; 3],
    here: [[Odds; 3]; 64],
    end: [Odds; 64],
    size: [[Odds; 8]; 4],
}

impl Texture {
    fn new() -> Self {
        Self {
            coded: [EVEN; 3],
            here: [[EVEN; 3]; 64],
            end: [EVEN; 64],
            size: [[EVEN; 8]; 4],
        }
    }

    fn levels<C: Coder>(&mut self, coder: &mut C, levels: &mut Levels) {
        let last = levels.iter().rposition(|l| *l != 0).unwrap_or(0);
        let mut near = 1u32;
        let odds = self.here.iter_mut().zip(self.end.iter_mut());
        for (i, (level, (here, end))) in levels.iter_mut().zip(odds).enumerate() {
            let Some(here) = here.get_mut(near.min(2) as usize) else {
                return;
            };
            if !coder.bit(here, *level != 0) {
                *level = 0;
                near /= 2;
                continue;
            }
            let Some(size) = self.size.get_mut(near.min(3) as usize) else {
                return;
            };
            let much = 1 + number(coder, size, u32::from(level.unsigned_abs()).max(1) - 1);
            let much = much.min(2047) as i16;
            *level = if coder.even(*level < 0) { -much } else { much };
            near = near.midpoint(2 * much.min(4) as u32);
            if i < 63 && coder.bit(end, i == last) {
                return;
            }
        }
    }
}

pub struct Models {
    still: [Odds; 3],
    alone: [Odds; 3],
    way: [[Odds; 12]; 2],
    textures: [Texture; 4],
    row: Vec<Told>,
    base: [i16; 3],
}

impl Default for Models {
    fn default() -> Self {
        Self {
            still: [EVEN; 3],
            alone: [EVEN; 3],
            way: [[EVEN; 12]; 2],
            textures: [(); 4].map(|()| Texture::new()),
            row: vec![Told::default(); ACROSS + 2],
            base: [0; 3],
        }
    }
}

struct Around {
    left: Told,
    top: Told,
    guess: Way,
}

fn middle(a: i32, b: i32, c: i32) -> i32 {
    a.max(b).min(a.min(b).max(c))
}

impl Models {
    pub fn begin(&mut self) {
        self.row.fill(Told::default());
    }

    fn around(&self, at: usize) -> Around {
        let told = |i: usize| self.row.get(i).copied().unwrap_or_default();
        let (left, top, right) = (told(at), told(at + 1), told(at + 2));
        let [a, b, c] = [left, top, right].map(|t| t.way.unwrap_or_default());
        Around {
            left,
            top,
            guess: Way {
                x: middle(a.x, b.x, c.x),
                y: middle(a.y, b.y, c.y),
            },
        }
    }

    pub fn guess(&self, at: usize) -> Way {
        self.around(at).guess
    }

    pub fn tile<C: Coder>(&mut self, coder: &mut C, at: usize, first: bool, tile: &mut Tile) {
        let around = self.around(at);
        if at == 0 {
            self.base = [0; 3];
        }
        let mut told = Told::default();
        if first {
            tile.way = None;
        } else {
            let still = |t: Told| usize::from(t.way.is_some() && t.coded == 0);
            let alone = |t: Told| usize::from(t.way.is_none());
            let nothing = tile.way == Some(around.guess) && tile.levels.iter().all(Option::is_none);
            if let Some(odds) = self.still.get_mut(still(around.left) + still(around.top))
                && coder.bit(odds, nothing)
            {
                told.way = Some(around.guess);
                *tile = Tile {
                    way: told.way,
                    ..Tile::default()
                };
                return self.tell(at, told);
            }
            let odds = self.alone.get_mut(alone(around.left) + alone(around.top));
            if odds.is_some_and(|odds| coder.bit(odds, tile.way.is_none())) {
                tile.way = None;
            } else {
                let way = tile.way.unwrap_or_default();
                let [across, down] = &mut self.way;
                tile.way = Some(Way {
                    x: signed(coder, across, way.x - around.guess.x, around.guess.x),
                    y: signed(coder, down, way.y - around.guess.y, around.guess.y),
                });
            }
        }
        told.way = tile.way;
        let alone = tile.way.is_none();
        if !alone {
            self.base = [0; 3];
        }
        for (i, levels) in tile.levels.iter_mut().enumerate() {
            let tint = i.saturating_sub(3);
            let near = |side: Told, bits: [u8; 6]| {
                let bit = bits.get(i).copied().unwrap_or(0);
                usize::from(side.coded >> bit & 1)
            };
            let count = match i {
                1 => usize::from(told.coded & 1) + near(around.top, [0, 3, 0, 0, 0, 0]),
                2 => near(around.left, [0, 0, 3, 0, 0, 0]) + usize::from(told.coded & 1),
                3 => usize::from(told.coded >> 1 & 1) + usize::from(told.coded >> 2 & 1),
                _ => near(around.left, [1, 0, 0, 0, 4, 5]) + near(around.top, [2, 0, 0, 0, 4, 5]),
            };
            let kind = usize::from(alone) * 2 + usize::from(tint > 0);
            let Some(texture) = self.textures.get_mut(kind) else {
                continue;
            };
            let Some(odds) = texture.coded.get_mut(count) else {
                continue;
            };
            let base = self.base.get_mut(tint).filter(|_| alone);
            let from = base.as_ref().map_or(0, |b| **b);
            let mut list = levels.unwrap_or([0; 64]);
            if let Some(first) = list.first_mut() {
                *first = first.wrapping_sub(from);
            }
            if coder.bit(odds, list.iter().any(|l| *l != 0)) {
                texture.levels(coder, &mut list);
                told.coded |= 1 << i;
            } else {
                list = [0; 64];
            }
            if let Some(first) = list.first_mut() {
                *first = first.wrapping_add(from).clamp(-2047, 2047);
                if let Some(base) = base {
                    *base = *first;
                }
            }
            *levels = list.iter().any(|l| *l != 0).then_some(list);
        }
        self.tell(at, told);
    }

    fn tell(&mut self, at: usize, told: Told) {
        if let Some(place) = self.row.get_mut(at + 1) {
            *place = told;
        }
    }
}

fn signed<C: Coder>(coder: &mut C, odds: &mut [Odds; 12], value: i32, guess: i32) -> i32 {
    let much = number(coder, odds, value.unsigned_abs()) as i32;
    let less = much != 0 && coder.even(value < 0);
    (guess + if less { -much } else { much }).clamp(-FAR * 4, FAR * 4)
}

pub struct Steps {
    alone: Levels32,
    moved: Levels32,
    soft: i16,
}

type Levels32 = [f32; 64];

impl Steps {
    pub fn new(quality: u8) -> Self {
        let q = f32::from(quality.clamp(1, 31));
        let list = |slope: f32, first: f32| {
            let mut out = [first; 64];
            for (step, at) in out.iter_mut().zip(ZIGZAG).skip(1) {
                *step = q * (1.0 + slope * f32::from(at / 8 + at % 8));
            }
            out
        };
        Self {
            alone: list(0.16, 3.0 + q * 0.4),
            moved: list(0.07, q),
            soft: i16::from(quality.clamp(1, 31)) / 5 + 1,
        }
    }

    pub fn list(&self, alone: bool) -> &Levels32 {
        if alone { &self.alone } else { &self.moved }
    }
}

pub fn order() -> [u8; 64] {
    ZIGZAG
}

pub struct Scene {
    pub before: Picture,
    pub now: Picture,
    told: Vec<Told>,
    pub steps: Steps,
}

pub struct Guess {
    pub light: [[u8; 16]; 16],
    pub tint: [[[u8; 8]; 8]; 2],
}

pub const FLAT: Guess = Guess {
    light: [[128; 16]; 16],
    tint: [[[128; 8]; 8]; 2],
};

pub const TILES: usize = ACROSS * DOWN;

pub fn spot(tile: usize) -> (usize, usize) {
    (tile % ACROSS * 16, tile / ACROSS * 16)
}

impl Scene {
    pub fn new(quality: u8) -> Self {
        Self {
            before: Picture::default(),
            now: Picture::default(),
            told: vec![Told::default(); TILES],
            steps: Steps::new(quality),
        }
    }

    pub fn next(&mut self) {
        std::mem::swap(&mut self.before, &mut self.now);
    }

    pub fn guess(&self, at: usize, way: Option<Way>) -> Option<Guess> {
        let Some(way) = way else {
            return Some(FLAT);
        };
        let (x, y) = spot(at);
        let (x, y) = (x as i32, y as i32);
        let [u, v] = &self.before.tint;
        Some(Guess {
            light: self
                .before
                .light
                .moved(x * 8 + way.x * 2, y * 8 + way.y * 2)?,
            tint: [
                u.moved(x * 4 + way.x, y * 4 + way.y)?,
                v.moved(x * 4 + way.x, y * 4 + way.y)?,
            ],
        })
    }

    pub fn build(&mut self, at: usize, tile: &Tile, guess: &Guess) {
        let (x, y) = spot(at);
        let steps = self.steps.list(tile.way.is_none());
        let mut coded = 0;
        for (i, levels) in tile.levels.iter().enumerate() {
            let (right, down) = (i % 2 * 8, i / 2 * 8);
            let mut dots = match i {
                0..4 => part(&guess.light, right, down),
                4 => guess.tint[0],
                _ => guess.tint[1],
            };
            if let Some(levels) = levels {
                coded |= 1 << i;
                add(&mut dots, levels, steps);
            }
            match i {
                0..4 => self.now.light.put(x + right, y + down, &dots),
                4 => self.now.tint[0].put(x / 2, y / 2, &dots),
                _ => self.now.tint[1].put(x / 2, y / 2, &dots),
            }
        }
        if let Some(told) = self.told.get_mut(at) {
            *told = Told {
                way: tile.way,
                coded,
            };
        }
    }

    pub fn smooth(&mut self) {
        let most = self.steps.soft;
        let told = |at: usize| self.told.get(at).copied().unwrap_or_default();
        let rough = |a: Told, b: Told, bits: u8| {
            a.way != b.way || a.way.is_none() || a.coded & bits != 0 || b.coded & bits != 0
        };
        for at in 0..TILES {
            let (x, y) = spot(at);
            let here = told(at);
            let light = &mut self.now.light;
            if x > 0 {
                let left = told(at - 1);
                if rough(left, here, 15) {
                    light.soften_across(x, y, 16, most);
                }
                for (plane, bit) in self.now.tint.iter_mut().zip([16, 32]) {
                    if rough(left, here, bit) {
                        plane.soften_across(x / 2, y / 2, 8, most);
                    }
                }
            }
            if here.way.is_none() || here.coded & 15 != 0 {
                light.soften_across(x + 8, y, 16, most);
            }
            if y > 0 {
                let top = told(at - ACROSS);
                if rough(top, here, 15) {
                    light.soften_down(x, y, 16, most);
                }
                for (plane, bit) in self.now.tint.iter_mut().zip([16, 32]) {
                    if rough(top, here, bit) {
                        plane.soften_down(x / 2, y / 2, 8, most);
                    }
                }
            }
            if here.way.is_none() || here.coded & 15 != 0 {
                light.soften_down(x, y + 8, 16, most);
            }
        }
    }
}

pub fn part(from: &[[u8; 16]; 16], right: usize, down: usize) -> [[u8; 8]; 8] {
    let mut out = [[0; 8]; 8];
    for (to, from) in out.iter_mut().zip(from.iter().skip(down)) {
        if let Some(from) = from.get(right..).and_then(|f| f.first_chunk()) {
            *to = *from;
        }
    }
    out
}

fn add(dots: &mut [[u8; 8]; 8], levels: &Levels, steps: &Levels32) {
    let mut waves = [[0.0; 8]; 8];
    for ((level, step), at) in levels.iter().zip(steps).zip(ZIGZAG) {
        if *level != 0
            && let Some(to) = waves.as_flattened_mut().get_mut(usize::from(at))
        {
            *to = f32::from(*level) * step;
        }
    }
    let change = waves::together(&waves);
    for (dots, change) in dots.iter_mut().zip(&change) {
        for (dot, change) in dots.iter_mut().zip(change) {
            *dot = (f32::from(*dot) + change + 0.5) as u8;
        }
    }
}

fn soften(a: u8, b: u8, c: u8, d: u8, most: i16) -> [u8; 4] {
    let [a, b, c, d] = [a, b, c, d].map(i16::from);
    let step = (a - 4 * b + 4 * c - d) / 8;
    let much = step.abs();
    let much = (much - (2 * (much - most)).max(0)).max(0);
    let one = if step < 0 { -much } else { much };
    let two = ((a - d) / 4).clamp(-much / 2, much / 2);
    [a - two, b + one, c - one, d + two].map(|v| v.clamp(0, 255) as u8)
}

impl Plane {
    fn soften_across(&mut self, x: usize, y: usize, long: usize, most: i16) {
        for row in self.rows_mut(x - 2, y).take(long) {
            if let Some(dots) = row.first_chunk_mut::<4>() {
                let [a, b, c, d] = *dots;
                *dots = soften(a, b, c, d, most);
            }
        }
    }

    fn soften_down(&mut self, x: usize, y: usize, long: usize, most: i16) {
        let mut rows = self.rows_mut(x, y - 2);
        if let (Some(a), Some(b), Some(c), Some(d)) =
            (rows.next(), rows.next(), rows.next(), rows.next())
        {
            let rows = a.iter_mut().zip(b).zip(c).zip(d).take(long);
            for (((a, b), c), d) in rows {
                [*a, *b, *c, *d] = soften(*a, *b, *c, *d, most);
            }
        }
    }
}
