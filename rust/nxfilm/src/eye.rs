use crate::RATE;
use crate::pack::{CHANGING, DULL, HITS, OPEN};
use crate::picture::{HEIGHT, Picture, Plane, WIDTH};
use std::sync::OnceLock;

pub const ACROSS: usize = 64;
pub const DOWN: usize = 36;
pub const CELLS: usize = ACROSS * DOWN;
const FIELD: (usize, usize) = (16, 9);
pub const SECOND: usize = RATE as usize;
pub const TOGETHER: usize = 4;
pub const WHOLE: [usize; 4] = [0, 0, WIDTH, HEIGHT];
const SHORT: [usize; 4] = [152, 92, 684, 448];
const GREY: f32 = 0.009;
pub const FLASHES_MAX: f32 = 3.0;
pub const QUIET: f32 = 2.5;
const BEST: std::ops::RangeInclusive<usize> = 4..=15;
const SHORTEST: usize = 6;
const GOOD: std::ops::RangeInclusive<usize> = 8..=12;
const TINTED: f32 = 6.0;
const AROUND: usize = 5 * SECOND;
const BLAZE: f32 = 0.3;
const STILL: f32 = 0.33;
const FIGHT: f32 = 0.3;
const PLAIN: f32 = 0.4;
const GLARE: f32 = 1.3;

pub struct Rule {
    pub step: u16,
    counts: fn(less: u16, more: u16) -> bool,
}

const LIGHT: Rule = Rule {
    step: 6554,
    counts: |less, _| less < 52429,
};
pub const CLOSE_LIGHT: Rule = Rule {
    step: 5600,
    counts: |less, _| less < 54000,
};
pub const CLOSE_RED: Rule = Rule {
    step: 14000,
    counts: |_, more| more >= 50000,
};
const RED: Rule = Rule {
    step: 15728,
    counts: |_, more| more >= 52429,
};

pub struct Look {
    pub light: Vec<u16>,
    red: Vec<u16>,
    short: Vec<u16>,
    short_red: Vec<u16>,
    cast: (f32, f32),
    tone: f32,
    detail: f32,
}

fn curve() -> &'static [f32; 256] {
    static CURVE: OnceLock<[f32; 256]> = OnceLock::new();
    CURVE.get_or_init(|| {
        let mut out = [0.0; 256];
        for (value, to) in out.iter_mut().enumerate() {
            let v = value as f32 / 255.0;
            *to = if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            };
        }
        out
    })
}

fn mean(plane: &Plane, x: usize, y: usize, wide: usize, tall: usize) -> f32 {
    let sum: u32 = plane
        .rows(x, y)
        .take(tall)
        .flat_map(|row| row.iter().take(wide))
        .map(|v| u32::from(*v))
        .sum();
    sum as f32 / (wide * tall) as f32
}

pub struct Spot {
    pub light: f32,
    pub tint: (f32, f32),
}

impl Spot {
    pub fn colour(&self) -> (f32, f32) {
        let curve = curve();
        let linear = |v: f32| {
            curve
                .get(v.clamp(0.0, 255.0).round() as usize)
                .copied()
                .unwrap_or(0.0)
        };
        let (y, (u, v)) = (self.light * 1.1644, self.tint);
        let r = linear(y + 1.7927 * v);
        let g = linear(y - 0.2132 * u - 0.5329 * v);
        let b = linear(y + 2.1124 * u);
        let light = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        (light, (r + GREY) / (r + g + b + 3.0 * GREY))
    }
}

struct Grid {
    light: Vec<u16>,
    red: Vec<u16>,
    cast: (f32, f32),
    tone: f32,
}

fn apart(values: &[f32]) -> f32 {
    let long = values.len().max(1) as f32;
    let mean = values.iter().sum::<f32>() / long;
    let squares = values.iter().map(|v| (v - mean).powi(2)).sum::<f32>();
    (squares / long).sqrt()
}

pub fn spots(picture: &Picture, [left, top, wide, tall]: [usize; 4]) -> impl Iterator<Item = Spot> {
    let [us, vs] = &picture.tint;
    (0..CELLS).map(move |cell| {
        let x = |n: usize| left + n * wide / ACROSS;
        let y = |n: usize| top + n * tall / DOWN;
        let (x, next) = (x(cell % ACROSS), x(cell % ACROSS + 1));
        let (y, below) = (y(cell / ACROSS), y(cell / ACROSS + 1));
        let (w, h) = (next - x, below - y);
        let (half_w, half_h) = (w.div_ceil(2), h.div_ceil(2));
        Spot {
            light: mean(&picture.light, x, y, w, h) - 16.0,
            tint: (
                mean(us, x / 2, y / 2, half_w, half_h) - 128.0,
                mean(vs, x / 2, y / 2, half_w, half_h) - 128.0,
            ),
        }
    })
}

fn grid(picture: &Picture, area: [usize; 4]) -> Grid {
    let (mut across, mut along) = (Vec::with_capacity(CELLS), Vec::with_capacity(CELLS));
    let mut light = Vec::with_capacity(CELLS);
    let mut red = Vec::with_capacity(CELLS);
    for spot in spots(picture, area) {
        across.push(spot.tint.0);
        along.push(spot.tint.1);
        let (much, share) = spot.colour();
        light.push((much * 65535.0) as u16);
        red.push((share * 65535.0) as u16);
    }
    let tone = (apart(&across).powi(2) + apart(&along).powi(2)).sqrt();
    let cast = (middle(across), middle(along));
    Grid {
        light,
        red,
        cast,
        tone,
    }
}

fn detail(light: &Plane) -> f32 {
    let (mut sum, mut count) = (0u32, 0u32);
    for row in light.rows(0, 0).take(HEIGHT).step_by(6) {
        for four in row.windows(4).step_by(3) {
            if let [a, _, _, b] = four {
                sum += u32::from(a.abs_diff(*b));
                count += 1;
            }
        }
    }
    sum as f32 / count.max(1) as f32
}

impl Look {
    pub fn new(picture: &Picture) -> Self {
        let whole = grid(picture, WHOLE);
        let short = grid(picture, SHORT);
        Self {
            light: whole.light,
            red: whole.red,
            short: short.light,
            short_red: short.red,
            cast: whole.cast,
            tone: whole.tone,
            detail: detail(&picture.light),
        }
    }

    fn seen(&self) -> impl Iterator<Item = f32> {
        self.light.iter().map(|l| (f32::from(*l) / 65535.0).sqrt())
    }
}

fn turns(looks: &[&[u16]], rule: &Rule) -> Vec<Vec<i8>> {
    let start = looks.first().copied().unwrap_or_default();
    let mut state: Vec<(u16, u16, i8)> = start.iter().map(|l| (*l, *l, 0)).collect();
    let one = |look: &&[u16]| {
        let cells = look.iter().zip(&mut state);
        cells
            .map(|(now, (low, high, way))| {
                *low = (*low).min(*now);
                *high = (*high).max(*now);
                let turn = if *way != 1 && now - *low >= rule.step && (rule.counts)(*low, *now) {
                    1
                } else if *way != -1 && *high - now >= rule.step && (rule.counts)(*now, *high) {
                    -1
                } else {
                    return 0;
                };
                (*way, *low, *high) = (turn, *now, *now);
                turn
            })
            .collect()
    };
    looks.iter().map(one).collect()
}

#[derive(Clone, Copy)]
struct Ways {
    up: [u64; DOWN],
    down: [u64; DOWN],
}

impl Ways {
    const NONE: Self = Self {
        up: [0; DOWN],
        down: [0; DOWN],
    };

    fn new(change: &[i8]) -> Self {
        let mut ways = Self::NONE;
        let rows = ways.up.iter_mut().zip(&mut ways.down);
        for ((up, down), row) in rows.zip(change.chunks(ACROSS)) {
            for (x, turn) in row.iter().enumerate() {
                *up |= u64::from(*turn == 1) << x;
                *down |= u64::from(*turn == -1) << x;
            }
        }
        ways
    }

    fn then(mut self, next: &Self) -> Self {
        let rows = self.up.iter_mut().zip(&mut self.down);
        for ((up, down), (more, less)) in rows.zip(next.up.iter().zip(&next.down)) {
            (*up, *down) = (*up & !less | more, *down & !more | less);
        }
        self
    }

    fn count(&self, left: usize, top: usize, wide: usize, tall: usize) -> (u32, u32) {
        let mask = u64::MAX >> (ACROSS - wide) << left;
        let sum = |rows: &[u64; DOWN]| {
            let rows = rows.iter().skip(top).take(tall);
            rows.map(|row| (row & mask).count_ones()).sum()
        };
        (sum(&self.up), sum(&self.down))
    }
}

fn together(changes: &[Vec<i8>]) -> Vec<[Ways; TOGETHER]> {
    let mut before = [Ways::NONE; TOGETHER];
    let one = |change: &Vec<i8>| {
        let now = Ways::new(change);
        let mut all = [now; TOGETHER];
        for (longer, older) in all.iter_mut().skip(1).zip(&before) {
            *longer = older.then(&now);
        }
        before = all;
        all
    };
    changes.iter().map(one).collect()
}

type Field = Vec<(usize, i8)>;

const ENOUGH: u32 = (FIELD.0 * FIELD.1).div_ceil(4) as u32;

fn field(ways: &[(usize, [Ways; TOGETHER])], left: usize, top: usize) -> Field {
    let mut seen = Vec::new();
    let (mut way, mut after) = (0i8, 0usize);
    for (n, ways) in ways {
        let Some(ways) = ways.get((n - after).min(TOGETHER - 1)) else {
            continue;
        };
        let (up, down) = ways.count(left, top, FIELD.0, FIELD.1);
        let turn = match (up >= ENOUGH && way != 1, down >= ENOUGH && way != -1) {
            (true, true) if up < down => -1,
            (true, _) => 1,
            (false, true) => -1,
            _ => continue,
        };
        seen.push((*n, turn));
        way = turn;
        after = n + 1;
    }
    seen
}

fn worst(seen: &[(usize, i8)]) -> usize {
    let within = |(n, (from, _)): (usize, &(usize, i8))| {
        let later = seen.iter().skip(n);
        later.take_while(|(at, _)| *at < from + SECOND).count()
    };
    seen.iter().enumerate().map(within).max().unwrap_or(0)
}

fn every_field(changes: &[Vec<i8>]) -> Vec<Field> {
    let (wide, tall) = FIELD;
    let busy = |ways: &[Ways; TOGETHER]| {
        let all = ways.last().map(|w| w.count(0, 0, ACROSS, DOWN));
        all.is_some_and(|(up, down)| up.max(down) >= ENOUGH)
    };
    let ways = together(changes).into_iter().enumerate();
    let ways: Vec<_> = ways.filter(|(_, ways)| busy(ways)).collect();
    let mut all = Vec::new();
    for top in (0..=DOWN - tall).step_by(2) {
        for left in (0..=ACROSS - wide).step_by(2) {
            all.push(field(&ways, left, top));
        }
    }
    all
}

fn fields(changes: &[Vec<i8>]) -> usize {
    let all = every_field(changes);
    all.iter().map(|seen| worst(seen)).max().unwrap_or(0)
}

pub fn whole(looks: &[Look]) -> Vec<&[u16]> {
    looks.iter().map(|l| &l.light[..]).collect()
}

pub fn every_turn(once: &[&[u16]], rule: &Rule) -> Vec<Field> {
    every_field(&turns(&round(once), rule))
}

fn round<'a>(once: &[&'a [u16]]) -> Vec<&'a [u16]> {
    let mut round = once.to_vec();
    round.extend(once);
    round.extend(once.iter().take(SECOND));
    round
}

fn counted(once: &[&[u16]], rule: &Rule) -> f32 {
    fields(&turns(&round(once), rule)) as f32 / 2.0
}

fn wild(lights: &[&[u16]], rule: &Rule, most: f32) -> Vec<bool> {
    let changes = turns(lights, rule);
    (0..(lights.len() / SECOND).saturating_sub(1))
        .map(|second| {
            let from = second * SECOND;
            let part = changes.get(from..from + 2 * SECOND).unwrap_or_default();
            fields(part) as f32 / 2.0 > most
        })
        .collect()
}

pub struct Shown<'a> {
    pub light: Vec<&'a [u16]>,
    pub red: Vec<&'a [u16]>,
}

impl<'a> Shown<'a> {
    pub fn whole(looks: &'a [Look]) -> Self {
        Self {
            light: whole(looks),
            red: looks.iter().map(|l| &l.red[..]).collect(),
        }
    }

    fn short(looks: &'a [Look]) -> Self {
        Self {
            light: looks.iter().map(|l| &l.short[..]).collect(),
            red: looks.iter().map(|l| &l.short_red[..]).collect(),
        }
    }

    pub fn flashes(&self) -> f32 {
        self.part(0, self.light.len())
    }

    pub fn close(&self) -> f32 {
        let light = counted(&self.light, &CLOSE_LIGHT);
        light
            .max(counted(&self.red, &CLOSE_RED))
            .max(self.flashes())
    }

    fn part(&self, from: usize, to: usize) -> f32 {
        let some = |all: &[&[u16]], rule| {
            all.get(from..to)
                .map_or(f32::INFINITY, |part| counted(part, rule))
        };
        some(&self.light, &LIGHT).max(some(&self.red, &RED))
    }

    fn flashing(&self, most: f32) -> Vec<bool> {
        let red = wild(&self.red, &RED, most);
        let light = wild(&self.light, &LIGHT, most);
        light.iter().zip(red).map(|(a, b)| *a || b).collect()
    }
}

struct Second {
    good: f32,
    still: f32,
    open: bool,
    dull: bool,
    dead: bool,
    hit: bool,
}

fn middle(mut values: Vec<f32>) -> f32 {
    values.sort_by(f32::total_cmp);
    values.get(values.len() / 2).copied().unwrap_or(0.0)
}

fn scale(values: &[f32]) -> f32 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f32::total_cmp);
    sorted
        .get(sorted.len() * 9 / 10)
        .copied()
        .unwrap_or(1.0)
        .max(1e-3)
}

fn measure(look: &Look) -> (f32, f32) {
    let mean = look.seen().sum::<f32>() / CELLS as f32;
    let spread = look.seen().map(|l| (l - mean).powi(2)).sum::<f32>() / CELLS as f32;
    (mean, spread.sqrt())
}

struct Scale {
    bright: f32,
    detail: f32,
    tone: f32,
}

impl Scale {
    fn new(looks: &[Look]) -> Self {
        let some = || looks.iter().step_by(6);
        Self {
            bright: scale(&some().map(|l| measure(l).0).collect::<Vec<_>>()),
            detail: scale(&some().map(|l| l.detail).collect::<Vec<_>>()),
            tone: scale(&some().map(|l| l.tone).collect::<Vec<_>>()),
        }
    }

    fn tinted(looks: &[Look], n: usize) -> bool {
        let Some(cast) = looks.get(n).map(|l| l.cast) else {
            return true;
        };
        let near = |far: usize| looks.iter().skip(n.saturating_sub(far)).take(2 * far);
        let usual = (
            middle(near(AROUND).map(|l| l.cast.0).collect()),
            middle(near(AROUND).map(|l| l.cast.1).collect()),
        );
        let over = |was: (f32, f32)| {
            let (u, v) = (cast.0 - was.0, cast.1 - was.1);
            u.max(v) > TINTED && u > -v / 2.0 && v > -u / 2.0
        };
        let light = |l: &Look| measure(l).0;
        let glare = middle(near(SECOND).map(light).collect()) * GLARE;
        over(usual)
            || near(SECOND).any(|l| over(l.cast))
            || looks.get(n).is_none_or(|l| light(l) > glare)
    }

    fn still(&self, looks: &[Look], n: usize) -> f32 {
        if Self::tinted(looks, n) {
            return 0.0;
        }
        let part = |value: f32, most: f32| (value / most).min(1.0);
        looks.get(n).map_or(0.0, |look| {
            part(look.detail, self.detail).powi(2)
                * part(measure(look).0, self.bright * 0.7)
                * (PLAIN + (1.0 - PLAIN) * part(look.tone, self.tone * 0.75))
        })
    }
}

fn seconds(looks: &[Look], marks: &[u8]) -> Vec<Second> {
    struct Facts {
        bright: f32,
        spread: f32,
        moved: f32,
        dead: bool,
        still: f32,
    }
    let stills = Scale::new(looks);
    let mut facts = Vec::new();
    let mut before = None;
    for (n, second) in looks.chunks(SECOND).enumerate() {
        let all: Vec<(f32, f32)> = second.iter().map(measure).collect();
        let long = all.len().max(1) as f32;
        let (mut moved, mut rests) = (0.0, 0);
        for pair in second.windows(2) {
            if let [a, b] = pair {
                let change = a.seen().zip(b.seen()).map(|(a, b)| (a - b).abs());
                let change = change.sum::<f32>() / CELLS as f32;
                moved += change.min(0.05);
                rests += usize::from(change < 1e-4);
            }
        }
        let mut blaze = 0.0f32;
        for (mean, _) in &all {
            blaze = blaze.max((mean - before.unwrap_or(*mean)).abs());
            before = Some(*mean);
        }
        let dark = all.iter().filter(|(mean, _)| *mean < 0.03).count();
        facts.push(Facts {
            bright: all.iter().map(|a| a.0).sum::<f32>() / long,
            spread: all.iter().map(|a| a.1).sum::<f32>() / long,
            moved: moved / long,
            dead: blaze > BLAZE || rests.max(dark * 2) > SECOND / 2,
            still: stills.still(looks, n * SECOND),
        });
    }
    let list = |value: fn(&Facts) -> f32| scale(&facts.iter().map(value).collect::<Vec<_>>());
    let (bright, spread) = (list(|f| f.bright), list(|f| f.spread));
    let moved = list(|f| f.moved);
    let part = |value: f32, most: f32| (value / most).min(1.0);
    let marks = marks.iter().copied().chain(std::iter::repeat(0));
    facts
        .iter()
        .zip(marks)
        .map(|(f, mark)| Second {
            good: part(f.bright, bright)
                + part(f.spread, spread)
                + 1.3 * part(f.moved, moved)
                + 0.8 * f32::from((mark & HITS).min(2)),
            still: if mark & CHANGING != 0 { 0.0 } else { f.still },
            open: mark & OPEN != 0,
            dull: mark & DULL != 0,
            dead: f.dead,
            hit: mark & HITS != 0,
        })
        .collect()
}

pub type Part = (u32, u32);

fn free(avoid: &[Part], from: usize, to: usize) -> bool {
    avoid
        .iter()
        .all(|(a, b)| *b as usize <= from || *a as usize >= to)
}

pub fn best(looks: &[Look], marks: &[u8], avoid: &[Part]) -> Option<(u32, u32, f32)> {
    let seconds = seconds(looks, marks);
    let shown = Shown::short(looks);
    let flashing = shown.flashing(QUIET);
    let marked = seconds.iter().any(|s| s.open);
    let mut found = Vec::new();
    for long in BEST {
        for (from, part) in seconds.windows(long).enumerate() {
            let flashes = flashing.iter().skip(from).take(long - 1).any(|f| *f);
            if flashes || part.iter().any(|s| s.dead) || !free(avoid, from, from + long) {
                continue;
            }
            let (Some(first), Some(last)) = (part.first(), part.last()) else {
                continue;
            };
            let dull = part.iter().filter(|s| s.dull).count();
            if first.still < STILL || first.dull || dull * 2 > long {
                continue;
            }
            let end = seconds.get(from + long).unwrap_or(last);
            let good = part.iter().map(|s| s.good).sum::<f32>() / long as f32;
            let good = good + first.still + end.still.min(first.still);
            let fight = part.iter().filter(|s| s.hit).count().min(4);
            let good = good + FIGHT * fight as f32;
            let shut = [first, end].iter().filter(|s| marked && !s.open).count();
            let off = long.abs_diff(long.clamp(*GOOD.start(), *GOOD.end()));
            let price = 5.0 * f32::from(long < SHORTEST)
                + 2.0 * f32::from(last.dull)
                + 0.2 * off as f32
                + 1.5 * (shut + dull) as f32;
            found.push((from, long, good - price));
        }
    }
    found.sort_by(|a, b| b.2.total_cmp(&a.2));
    found.into_iter().take(60).find_map(|(from, long, score)| {
        let flashes = shown.part(from * SECOND, (from + long) * SECOND);
        (flashes <= QUIET).then_some((from as u32, (from + long) as u32, score))
    })
}

pub fn still(looks: &[Look], marks: &[u8]) -> u32 {
    let scale = Scale::new(looks);
    let marked = |n: usize, sign: u8| marks.get(n / SECOND).is_some_and(|m| m & sign != 0);
    let mut best = (0, -1.0);
    for n in (0..looks.len())
        .step_by(3)
        .filter(|n| !marked(*n, CHANGING))
    {
        let good = scale.still(looks, n) - f32::from(u8::from(marked(n, DULL)));
        if good > best.1 {
            best = (n, good);
        }
    }
    best.0 as u32
}

pub fn longest(
    looks: &[Look],
    avoid: &[Part],
    shortest: usize,
    most: usize,
    quiet: bool,
) -> Option<Part> {
    let count = looks.len() / SECOND;
    let shown = Shown::whole(looks);
    let flashing = if quiet {
        shown.flashing(FLASHES_MAX)
    } else {
        Vec::new()
    };
    let good = |from: usize, long: usize| {
        !flashing.iter().skip(from).take(long - 1).any(|f| *f)
            && free(avoid, from, from + long)
            && (!quiet || shown.part(from * SECOND, (from + long) * SECOND) <= FLASHES_MAX)
    };
    (shortest..=most.min(count)).rev().find_map(|long| {
        let from = (0..=count - long).rev().find(|from| good(*from, long))?;
        Some((from as u32, (from + long) as u32))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flashes(once: &[&[u16]]) -> f32 {
        counted(once, &LIGHT)
    }

    fn flat(light: u16) -> Look {
        Look {
            light: vec![light; CELLS],
            red: vec![21845; CELLS],
            short: vec![light; CELLS],
            short_red: vec![21845; CELLS],
            cast: (0.0, 0.0),
            tone: 1.0,
            detail: 1.0,
        }
    }

    #[test]
    fn a_blinking_film_is_counted_and_left_out() {
        let mut looks: Vec<Look> = (0..1200)
            .map(|n| {
                flat(if n / 4 % 2 == 0 && n > 900 {
                    50000
                } else {
                    9000 + n * 7
                })
            })
            .collect();
        let count = |looks: Option<&[Look]>| flashes(&whole(looks.unwrap_or_default()));
        assert!(count(looks.get(930..)) > 3.0);
        assert_eq!(count(looks.get(..600)), 0.0);
        assert_eq!(longest(&looks, &[], 5, 90, true), Some((0, 30)));
        assert_eq!(longest(&looks, &[(4, 11)], 5, 90, true), Some((11, 30)));
        assert_eq!(longest(&looks, &[(4, 11)], 5, 90, false), Some((11, 40)));
        assert_eq!(longest(&looks, &[], 5, 20, false), Some((20, 40)));
        let found = best(&looks, &[0; 40], &[]);
        assert!(found.is_some_and(|(from, to, _)| to <= 30 && to - from >= 8));
        looks.insert(400, flat(60000));
        let found = best(&looks, &[0; 40], &[]);
        assert!(found.is_some_and(|(from, _, _)| from >= 14));
        let light = |n| match n {
            0..5 => 0,
            5..300 => 9000 + n * 7,
            _ => 11100,
        };
        let short: Vec<Look> = (0..330).map(|n| flat(light(n))).collect();
        let found = best(&short, &[0; 11], &[]);
        assert!(found.is_some_and(|(from, to, _)| from >= 1 && to <= 10 && to - from >= 6));
        assert_eq!(
            best(short.get(..120).unwrap_or_default(), &[0; 4], &[]),
            None
        );
        looks.truncate(90);
        assert_eq!(longest(&looks, &[], 5, 90, true), None);
    }

    #[test]
    fn six_flashes_in_a_second_are_counted_at_every_place() {
        for at in 0..5 {
            let white = |n| if n % 5 == at { 65535 } else { 2000 };
            let looks: Vec<Look> = (0..180).map(|n| flat(white(n))).collect();
            assert_eq!(flashes(&whole(&looks)), 6.0);
        }
    }

    #[test]
    fn flashes_that_only_fill_the_short_film_keep_a_part_out() {
        let blink = |n: u16| {
            if (n / 4).is_multiple_of(2) {
                50000
            } else {
                9000
            }
        };
        let mut looks: Vec<Look> = (0..600).map(|n| flat(9000 + n * 7)).collect();
        for (n, look) in looks.iter_mut().enumerate().skip(300) {
            look.short = vec![blink(n as u16); CELLS];
        }
        assert_eq!(flashes(&whole(&looks)), 0.0);
        assert!(best(&looks, &[0; 20], &[]).is_some_and(|(_, to, _)| to <= 10));
    }

    #[test]
    fn red_that_comes_and_goes_with_the_same_light_is_a_flash() {
        let blinking =
            |n: usize, one: u16, two: u16| if (n / 2).is_multiple_of(2) { one } else { two };
        let film = |one: u16, two: u16| {
            let mut looks: Vec<Look> = (0..600).map(|n| flat(9000 + n * 7)).collect();
            for (n, look) in looks.iter_mut().enumerate().skip(300) {
                look.red = vec![blinking(n, one, two); CELLS];
                look.short_red.clone_from(&look.red);
            }
            looks
        };
        let wild = film(63000, 3000);
        assert!(flashes(&whole(&wild)) < 1.0);
        assert_eq!(Shown::whole(&wild).flashes(), 7.5);
        assert_eq!(longest(&wild, &[], 5, 90, true), Some((0, 10)));
        assert!(best(&wild, &[0; 20], &[]).is_some_and(|(_, to, _)| to <= 10));
        for (one, two) in [(63000, 50000), (50000, 3000)] {
            assert!(Shown::whole(&film(one, two)).flashes() < 1.0);
        }
    }

    #[test]
    fn a_picture_coloured_by_a_hit_is_no_still() {
        let mut looks: Vec<Look> = (0..600).map(|n| flat(9000 + n * 7)).collect();
        for look in looks.iter_mut().take(90) {
            look.cast = (0.0, 12.0);
        }
        assert!(best(&looks, &[0; 20], &[]).is_some_and(|(from, _, _)| from >= 3));
        assert!(still(&looks, &[0; 20]) >= 90);
        let marks: Vec<u8> = (0..20).map(|n| if n < 12 { CHANGING } else { 0 }).collect();
        assert!(still(&looks, &marks) >= 360);
    }

    #[test]
    fn a_part_begins_and_ends_where_the_room_is_open() {
        let looks: Vec<Look> = (0..600).map(|n| flat(9000 + n * 7)).collect();
        let marks = |open: &[usize], hits: usize| -> Vec<u8> {
            let one = |n| OPEN * u8::from(open.contains(&n)) + 2 * u8::from(n == hits);
            (0..20).map(one).collect()
        };
        let part = |marks: &[u8]| best(&looks, marks, &[]).map(|(from, to, _)| (from, to));
        assert_eq!(part(&marks(&[3, 5, 12], 7)), Some((3, 12)));
        assert_eq!(part(&marks(&[2, 5, 11, 18], 14)), Some((11, 18)));
        let mut fight = marks(&[2, 10, 18], 14);
        assert_eq!(part(&fight), Some((10, 18)));
        for n in [5, 7] {
            if let Some(mark) = fight.get_mut(n) {
                *mark |= 1;
            }
        }
        assert_eq!(part(&fight), Some((2, 10)));
        let dull = |n: usize| {
            let marks = marks(&[3, 5, 12], 7);
            let more = |(at, mark)| mark | (DULL * u8::from(at == n));
            marks.into_iter().enumerate().map(more).collect::<Vec<u8>>()
        };
        assert_eq!(part(&dull(4)), Some((5, 12)));
        let short = marks(&[0], 2);
        let end: Vec<u8> = (0..7).map(|n| DULL * u8::from(n == 6)).collect();
        let end: Vec<u8> = short.iter().zip(end).map(|(a, b)| a | b).collect();
        let part = best(looks.get(..210).unwrap_or_default(), &end, &[]);
        assert!(part.is_some_and(|(from, to, _)| from == 0 && to >= 6));
    }

    #[test]
    fn a_bare_wall_is_neither_the_still_nor_the_first_picture() {
        let mut looks: Vec<Look> = (0..600).map(|n| flat(9000 + n * 7)).collect();
        for look in looks.iter_mut().take(400) {
            look.tone = 0.1;
            look.detail = 0.8;
        }
        assert!(still(&looks, &[0; 20]) >= 400);
        assert!(best(&looks, &[0; 20], &[]).is_some_and(|(from, _, _)| from >= 14));
    }

    #[test]
    fn a_blue_place_after_a_brown_one_is_no_hit_and_a_bright_flash_is_no_still() {
        let brown = |n: usize| Look {
            cast: (-6.0, 6.0),
            ..flat(20000 + n as u16)
        };
        let mut looks: Vec<Look> = (0..600).map(brown).collect();
        for look in looks.iter_mut().skip(300).take(30) {
            look.cast = (1.0, -5.0);
        }
        assert!(!Scale::tinted(&looks, 310));
        for look in looks.iter_mut().skip(300).take(30) {
            look.cast = (1.0, 9.0);
        }
        assert!(Scale::tinted(&looks, 310));
        for look in looks.iter_mut().skip(400).take(5) {
            *look = Look {
                cast: (-6.0, 6.0),
                ..flat(40000)
            };
        }
        assert!(Scale::tinted(&looks, 402));
        assert!(!Scale::tinted(&looks, 440));
    }

    #[test]
    fn seconds_that_the_loader_calls_dull_are_neither_the_best_part_nor_the_still() {
        let looks: Vec<Look> = (0..600).map(|n| flat(9000 + n * 7)).collect();
        let dull = |from: usize| {
            (0..20)
                .map(|n| DULL * u8::from(n >= from))
                .collect::<Vec<u8>>()
        };
        assert!(best(&looks, &[0; 20], &[]).is_some_and(|(_, to, _)| to > 9));
        assert!(best(&looks, &dull(9), &[]).is_some_and(|(_, to, _)| to <= 9));
        assert_eq!(best(&looks, &dull(0), &[]), None);
        let first: Vec<u8> = (0..20).map(|n| DULL * u8::from(n < 12)).collect();
        assert!(still(&looks, &[0; 20]) < 360);
        assert!(still(&looks, &first) >= 360);
    }
}
