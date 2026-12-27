use crate::eye::{ACROSS, CELLS, DOWN, QUIET, SECOND, TOGETHER, WHOLE};
use crate::eye::{CLOSE_LIGHT, CLOSE_RED, Field, Shown, every_turn, spots};
use crate::picture::{HEIGHT, Picture, WIDTH};
use std::collections::BTreeMap;

const LEVELS: [(usize, f32); 4] = [(5, 0.9), (4, 0.7), (3, 0.4), (2, 0.0)];
const ROUNDS: usize = 400;
const PALE: f32 = 0.65;
const RAMP: f32 = 15.0;

pub struct Change {
    light: Vec<f32>,
    red: f32,
}

impl Change {
    pub fn none(&self) -> bool {
        self.light.is_empty() && self.red >= 1.0
    }
}

struct Peak {
    dots: Vec<(usize, usize, u16)>,
    price: f32,
}

fn without_peaks(cell: &[u16], long: usize) -> Vec<u16> {
    let long = long.min(cell.len()).max(1);
    let low: Vec<u16> = cell
        .windows(long)
        .map(|near| near.iter().min().copied().unwrap_or(0))
        .collect();
    let most = |n: usize| {
        let near = low.iter().take(n + 1).skip((n + 1).saturating_sub(long));
        near.max().copied().unwrap_or(0)
    };
    (0..cell.len()).map(most).collect()
}

fn signal(light: f32) -> f32 {
    if light <= 0.003_130_8 {
        light * 12.92
    } else {
        1.055 * light.powf(1.0 / 2.4) - 0.055
    }
}

fn seen(light: u16) -> f32 {
    signal(f32::from(light) / 65535.0)
}

fn beside(cell: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (cell % ACROSS, cell / ACROSS);
    let all = [
        (x > 0).then(|| cell - 1),
        (x + 1 < ACROSS).then_some(cell + 1),
        (y > 0).then(|| cell - ACROSS),
        (y + 1 < DOWN).then_some(cell + ACROSS),
    ];
    all.into_iter().flatten()
}

fn peak(lights: &[Vec<u16>], field: &[usize], (up, down): (usize, usize), left: u16) -> Peak {
    let long = down - up + 2 * TOGETHER;
    let start = (up + 2 * lights.len()).saturating_sub(2 * long);
    let picture = |n: usize| (start + n) % lights.len();
    let core = 2 * long + 1 - TOGETHER..=2 * long + down - up;
    let mut known = vec![false; CELLS];
    let mut next = field.to_vec();
    let mut peak = Peak {
        dots: Vec::new(),
        price: 0.0,
    };
    while let Some(cell) = next.pop() {
        match known.get_mut(cell) {
            Some(known) if !*known => *known = true,
            _ => continue,
        }
        let light = |n: usize| lights.get(picture(n)).and_then(|l| l.get(cell));
        let all: Vec<u16> = (0..4 * long + down - up)
            .map(|n| light(n).copied().unwrap_or(0))
            .collect();
        let most: Vec<u16> = without_peaks(&all, long)
            .iter()
            .map(|low| low.saturating_add(left))
            .collect();
        let over = |n: &usize| all.get(*n) > most.get(*n);
        let (Some(first), Some(last)) = (core.clone().find(over), core.clone().rev().find(over))
        else {
            continue;
        };
        let before = (0..first).rev().take_while(over);
        let after = (last + 1..all.len()).take_while(over);
        for n in before.chain((first..=last).filter(over)).chain(after) {
            let (was, now) = (all.get(n).copied(), most.get(n).copied());
            let (was, now) = (was.unwrap_or(0), now.unwrap_or(0));
            peak.price += seen(was) - seen(now);
            peak.dots.push((picture(n), cell, now));
        }
        next.extend(beside(cell));
    }
    peak
}

struct Loud<'a> {
    from: usize,
    seen: &'a [(usize, i8)],
    cells: &'a [usize],
}

fn loud(field: &Field, most: usize) -> impl Iterator<Item = Loud<'_>> {
    let all = field.seen.iter().enumerate();
    all.filter_map(move |(first, (from, _))| {
        let later = field.seen.iter().skip(first);
        let count = later.take_while(|(at, _)| *at < from + SECOND).count();
        let around = first.saturating_sub(1)..(first + count + 1).min(field.seen.len());
        (count > most).then(|| Loud {
            from: *from,
            seen: field.seen.get(around).unwrap_or_default(),
            cells: &field.cells,
        })
    })
}

fn calmed(lights: &[&[u16]], most: usize, left: u16) -> Option<Vec<Vec<u16>>> {
    let mut calm: Vec<Vec<u16>> = lights.iter().map(|l| l.to_vec()).collect();
    for _ in 0..ROUNDS {
        let now: Vec<&[u16]> = calm.iter().map(Vec::as_slice).collect();
        let fields = every_turn(&now, &CLOSE_LIGHT);
        let all: Vec<Loud> = fields.iter().flat_map(|f| loud(f, most)).collect();
        let again = all.iter().any(|one| one.from >= lights.len());
        let mut worst: BTreeMap<usize, &Loud> = BTreeMap::new();
        for one in all.iter().filter(|one| !again || one.from >= lights.len()) {
            let place = worst.entry(one.from / (2 * SECOND)).or_insert(one);
            if one.seen.len() > place.seen.len() {
                *place = one;
            }
        }
        if worst.is_empty() {
            return Some(calm);
        }
        let mut dimmed = false;
        for one in worst.into_values() {
            let peaks = one.seen.windows(2).filter_map(|pair| match pair {
                [(up, 1), (down, -1)] => Some(peak(&calm, one.cells, (*up, *down), left)),
                _ => None,
            });
            let good = peaks.filter(|peak| !peak.dots.is_empty());
            let Some(peak) = good.min_by(|a, b| a.price.total_cmp(&b.price)) else {
                continue;
            };
            for (picture, cell, now) in peak.dots {
                if let Some(light) = calm.get_mut(picture).and_then(|l| l.get_mut(cell)) {
                    *light = now.min(*light);
                    dimmed = true;
                }
            }
        }
        if !dimmed {
            return None;
        }
    }
    None
}

fn paled(red: &[&[u16]], most: usize) -> Option<Vec<f32>> {
    let long = red.len();
    let mut caps = vec![1.0f32; long];
    let mut near = vec![RAMP; long];
    loop {
        let less = |(shares, cap): (&&[u16], &f32)| {
            let most = (cap * 65535.0) as u16;
            shares.iter().map(|share| (*share).min(most)).collect()
        };
        let now: Vec<Vec<u16>> = red.iter().zip(&caps).map(less).collect();
        let now: Vec<&[u16]> = now.iter().map(Vec::as_slice).collect();
        let fields = every_turn(&now, &CLOSE_RED);
        let mut again = false;
        for one in fields.iter().flat_map(|field| loud(field, most)) {
            let ramp = RAMP as usize;
            for n in 0..SECOND + TOGETHER + 2 * ramp {
                let away = ramp
                    .saturating_sub(n)
                    .max((n + 1).saturating_sub(SECOND + TOGETHER + ramp));
                let at = (one.from + 2 * long).saturating_sub(TOGETHER + ramp) + n;
                if let Some(near) = near.get_mut(at % long).filter(|near| **near > away as f32) {
                    *near = away as f32;
                    again = true;
                }
            }
        }
        if !again {
            let quiet = fields
                .iter()
                .all(|field| loud(field, most).next().is_none());
            return quiet.then_some(caps);
        }
        for (cap, near) in caps.iter_mut().zip(&near) {
            *cap = PALE + (1.0 - PALE) * near / RAMP;
        }
    }
}

pub fn changes(shown: &Shown, tries: usize) -> Option<(Vec<Change>, usize)> {
    if tries == 0 && shown.flashes() <= QUIET {
        let none = |_: &&[u16]| Change {
            light: Vec::new(),
            red: 1.0,
        };
        return Some((shown.light.iter().map(none).collect(), 0));
    }
    let levels = LEVELS.iter().enumerate().skip(tries.saturating_sub(1));
    levels.into_iter().find_map(|(n, (most, left))| {
        let calm = calmed(
            &shown.light,
            *most,
            (f32::from(CLOSE_LIGHT.step) * left) as u16,
        )?;
        let caps = paled(&shown.red, *most)?;
        let gain = |(was, now): (&u16, &u16)| {
            if now < was {
                seen(*now) / seen(*was)
            } else {
                1.0
            }
        };
        let changes = shown.light.iter().zip(&calm).zip(caps);
        let changes = changes.map(|((was, now), red)| Change {
            light: if *was == now.as_slice() {
                Vec::new()
            } else {
                was.iter().zip(now).map(gain).collect()
            },
            red,
        });
        Some((changes.collect(), n + 1))
    })
}

fn between(at: usize, size: f32, cells: usize) -> (usize, usize, f32) {
    let place = (at as f32 + 0.5) / size - 0.5;
    let place = place.clamp(0.0, (cells - 1) as f32);
    let first = place as usize;
    (first, (first + 1).min(cells - 1), place - first as f32)
}

fn plane(dots: &mut [u8], wide: usize, zero: f32, gain: &[f32]) {
    let size = wide as f32 / ACROSS as f32;
    let across: Vec<_> = (0..wide).map(|x| between(x, size, ACROSS)).collect();
    for (y, row) in dots.chunks_exact_mut(wide).enumerate() {
        let (above, below, down) = between(y, size, DOWN);
        let line = |n: usize| gain.get(n * ACROSS..(n + 1) * ACROSS).unwrap_or_default();
        let pairs = line(above).iter().zip(line(below));
        let line: Vec<f32> = pairs.map(|(a, b)| a + (b - a) * down).collect();
        if line.iter().all(|g| *g >= 1.0) {
            continue;
        }
        for (dot, (left, right, part)) in row.iter_mut().zip(&across) {
            let at = |n: usize| line.get(n).copied().unwrap_or(1.0);
            let gain = at(*left) + (at(*right) - at(*left)) * part;
            *dot = (zero + (f32::from(*dot) - zero) * gain).round() as u8;
        }
    }
}

fn less_red(picture: &Picture, change: &Change) -> Vec<f32> {
    let gains = change.light.iter().copied().chain(std::iter::repeat(1.0));
    let both = spots(picture, WHOLE).zip(gains).map(|(mut spot, gain)| {
        spot.light *= gain;
        let (u, v) = (spot.tint.0 * gain, spot.tint.1 * gain);
        let mut red = |part: f32| {
            spot.tint = (u * part, v * part);
            spot.colour().1
        };
        if red(1.0) <= change.red {
            return gain;
        }
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..10 {
            let middle = (low + high) / 2.0;
            if red(middle) <= change.red {
                low = middle;
            } else {
                high = middle;
            }
        }
        gain * low
    });
    both.collect()
}

pub fn dim(raw: &mut [u8], picture: &Picture, change: &Change) {
    if change.none() {
        return;
    }
    let (light, tint) = raw.split_at_mut((WIDTH * HEIGHT).min(raw.len()));
    let paler = (change.red < 1.0).then(|| less_red(picture, change));
    if !change.light.is_empty() {
        plane(light, WIDTH, 16.0, &change.light);
    }
    for tint in tint.as_chunks_mut::<{ WIDTH * HEIGHT / 4 }>().0 {
        plane(
            tint,
            WIDTH / 2,
            128.0,
            paler.as_ref().unwrap_or(&change.light),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_peaks_go_and_what_stays_is_kept() {
        let mut cell = vec![100; 60];
        cell.iter_mut().skip(10).take(4).for_each(|l| *l = 900);
        cell.iter_mut().skip(30).take(20).for_each(|l| *l = 700);
        cell.iter_mut().skip(55).for_each(|l| *l = 1000);
        let calm = without_peaks(&cell, 10);
        assert!(calm.iter().take(30).all(|l| *l == 100));
        assert!(calm.iter().skip(30).take(20).all(|l| *l == 700));
        assert!(calm.iter().zip(&cell).all(|(now, was)| now <= was));
        assert!(calm.iter().skip(50).all(|l| *l == 100));
    }

    fn film(cell: impl Fn(usize, usize) -> u16) -> Vec<Vec<u16>> {
        let one = |n| (0..CELLS).map(|at| cell(n, at)).collect();
        (0..600).map(one).collect()
    }

    fn slices(film: &[Vec<u16>]) -> Vec<&[u16]> {
        film.iter().map(Vec::as_slice).collect()
    }

    fn changed(shown: &Shown) -> Vec<Change> {
        changes(shown, 0).map_or(Vec::new(), |(all, _)| all)
    }

    #[test]
    fn only_the_place_that_flashes_gets_darker_and_only_some_of_its_peaks() {
        let left = |cell: usize| cell % ACROSS < ACROSS / 2;
        let lit = |n: usize| (150..240).contains(&n) && n % 6 < 2;
        let light = film(|n, cell| match (left(cell), lit(n)) {
            (true, true) => 40000,
            (true, false) => 4000,
            _ => 30000,
        });
        let grey = film(|_, _| 21845);
        let shown = Shown {
            light: slices(&light),
            red: slices(&grey),
        };
        assert_eq!(shown.flashes(), 5.0);
        let all = changed(&shown);
        assert_eq!(all.len(), 600);
        let mut peaks = Vec::new();
        for (n, change) in all.iter().enumerate() {
            for (cell, gain) in change.light.iter().enumerate() {
                assert!(*gain == 1.0 || left(cell) && lit(n));
                assert!(*gain > seen(4000) / seen(40000));
            }
            if lit(n) {
                peaks.push(change.none());
            }
        }
        let whole = peaks.iter().filter(|whole| **whole).count();
        assert!((6..=20).contains(&whole), "{whole} of {}", peaks.len());
        let calm = calmed(&shown.light, 5, 5000).unwrap_or_default();
        assert_eq!(calm.len(), 600);
        let light = slices(&calm);
        assert!(Shown { light, ..shown }.close() <= QUIET);
    }

    #[test]
    fn red_that_flashes_gets_paler_only_around_that_time() {
        let red = film(|n, _| match (300..400).contains(&n) && n % 4 < 2 {
            true => 63000,
            false => 21845,
        });
        let light = film(|_, _| 9000);
        let shown = Shown {
            light: slices(&light),
            red: slices(&red),
        };
        assert!(shown.flashes() > 7.0);
        let all = changed(&shown);
        assert_eq!(all.len(), 600);
        for (n, change) in all.iter().enumerate() {
            assert!(change.light.is_empty());
            assert!(change.none() || (250..450).contains(&n));
            assert!(change.red <= PALE || !(300..400).contains(&n));
        }
    }
}
