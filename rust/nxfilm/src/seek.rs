use crate::coder::Writer;
use crate::picture::{
    ACROSS, FLAT, Guess, Levels, Models, Picture, Plane, RAW, Scene, TILES, Tile, Way, order, part,
    spot,
};
use crate::waves;

const REACH: i32 = 128;
const SEARCHES: usize = 250;
const LOST: u32 = 256 * 7;

type Dots = [[u8; 16]; 16];

struct Seeker {
    source: Picture,
    small: [Plane; 2],
    ways: Vec<Way>,
    left: usize,
    price: f32,
}

fn distance(a: &Dots, b: &Dots) -> u32 {
    let (a, b) = (a.as_flattened(), b.as_flattened());
    a.iter()
        .zip(b)
        .map(|(a, b)| u32::from(a.abs_diff(*b)))
        .sum()
}

fn whole(plane: &Plane, tile: &Dots, x: i32, y: i32) -> Option<u32> {
    let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
    if x + 16 > plane.wide() || y + 16 > plane.tall() {
        return None;
    }
    let mut sum = 0;
    for (a, b) in tile.iter().zip(plane.rows(x, y)) {
        let b = b.first_chunk::<16>()?;
        sum += a
            .iter()
            .zip(b)
            .map(|(a, b)| u32::from(a.abs_diff(*b)))
            .sum::<u32>();
    }
    Some(sum)
}

fn wide(value: i32) -> f32 {
    (32 - value.unsigned_abs().leading_zeros()) as f32 * 1.7 + 1.0
}

fn shrink(from: &Plane, to: &mut Plane) {
    let (wide, tall) = (to.wide(), to.tall());
    let mut all = Vec::with_capacity(wide * tall);
    let mut sums = vec![0u16; wide];
    for y in 0..tall {
        sums.fill(0);
        for row in from.rows(0, y * 4).take(4) {
            for (sum, four) in sums.iter_mut().zip(row.as_chunks::<4>().0) {
                *sum += four.iter().map(|v| u16::from(*v)).sum::<u16>();
            }
        }
        all.extend(sums.iter().map(|sum| (sum / 16) as u8));
    }
    to.fill(&all, wide);
}

impl Seeker {
    fn new(quality: u8) -> Self {
        let source = Picture::default();
        let small = || Plane::new(source.light.wide() / 4, source.light.tall() / 4);
        Self {
            small: [small(), small()],
            source,
            ways: vec![Way::default(); TILES],
            left: 0,
            price: f32::from(quality) * 0.6 + 1.0,
        }
    }

    fn cost(&self, sum: u32, way: Way, guess: Way) -> f32 {
        let bits = if way == guess {
            0.0
        } else {
            2.0 + wide(way.x - guess.x) + wide(way.y - guess.y)
        };
        sum as f32 + self.price * bits
    }

    fn far(&self, at: usize) -> Option<Way> {
        let (x, y) = spot(at);
        let [before, now] = &self.small;
        let (x, y) = (
            (x / 4).saturating_sub(2).min(now.wide() - 8),
            (y / 4).saturating_sub(2).min(now.tall() - 8),
        );
        let tile = now.block::<8>(x, y);
        let mut best = (u32::MAX, 0, 0);
        let (x, y) = (x as i32, y as i32);
        for down in -REACH / 8..=REACH / 8 {
            let Ok(row) = usize::try_from(y + down) else {
                continue;
            };
            if row + 8 > before.tall() {
                break;
            }
            for across in -REACH / 4..=REACH / 4 {
                let Ok(column) = usize::try_from(x + across) else {
                    continue;
                };
                if column + 8 > before.wide() {
                    break;
                }
                let other = before.block::<8>(column, row);
                let sum = tile
                    .as_flattened()
                    .iter()
                    .zip(other.as_flattened())
                    .map(|(a, b)| u32::from(a.abs_diff(*b)))
                    .sum::<u32>()
                    + (across.unsigned_abs() + down.unsigned_abs());
                if sum < best.0 {
                    best = (sum, across, down);
                }
            }
        }
        (best.0 < u32::MAX).then_some(Way {
            x: best.1 * 16,
            y: best.2 * 16,
        })
    }

    fn walk(
        &self,
        light: &Plane,
        tile: &Dots,
        at: usize,
        guess: Way,
        starts: &[Way],
    ) -> (Way, u32) {
        let (x, y) = spot(at);
        let (x, y) = (x as i32, y as i32);
        let mut best = (f32::MAX, Way::default(), u32::MAX);
        let mut seen = [(i32::MAX, i32::MAX); 8];
        let look = |way: Way, best: &mut (f32, Way, u32)| {
            if way.x.abs() > REACH * 4 || way.y.abs() > REACH * 4 {
                return false;
            }
            let Some(sum) = whole(light, tile, x + way.x / 4, y + way.y / 4) else {
                return false;
            };
            let cost = self.cost(sum, way, guess);
            let better = cost < best.0;
            if better {
                *best = (cost, way, sum);
            }
            better
        };
        for (start, seen_here) in starts.iter().zip(0..seen.len()) {
            let near = |v: i32| (v + 2) >> 2 << 2;
            let way = Way {
                x: near(start.x),
                y: near(start.y),
            };
            if seen.contains(&(way.x, way.y)) {
                continue;
            }
            if let Some(place) = seen.get_mut(seen_here) {
                *place = (way.x, way.y);
            }
            look(way, &mut best);
        }
        if best.2 == u32::MAX {
            look(Way::default(), &mut best);
        }
        for step in [16, 8, 4] {
            for _ in 0..8 {
                let from = best.1;
                let mut better = false;
                for (dx, dy) in [(-step, 0), (step, 0), (0, -step), (0, step)] {
                    better |= look(
                        Way {
                            x: from.x + dx,
                            y: from.y + dy,
                        },
                        &mut best,
                    );
                }
                if !better {
                    break;
                }
            }
        }
        (best.1, best.2)
    }

    fn refine(
        &self,
        light: &Plane,
        tile: &Dots,
        at: usize,
        guess: Way,
        from: (Way, u32),
    ) -> (Way, f32, u32) {
        let (x, y) = spot(at);
        let (x, y) = (x as i32 * 8, y as i32 * 8);
        let mut best = (from.0, self.cost(from.1, from.0, guess), from.1);
        let look = |way: Way, best: &mut (Way, f32, u32), less: f32| {
            if let Some(there) = light.moved::<16>(x + way.x * 2, y + way.y * 2) {
                let sum = distance(tile, &there);
                let cost = self.cost(sum, way, guess) - less;
                if cost < best.1 {
                    *best = (way, cost, sum);
                }
            }
        };
        for step in [2, 1] {
            let from = best.0;
            for (dx, dy) in [
                (-1, 0),
                (1, 0),
                (0, -1),
                (0, 1),
                (-1, -1),
                (1, -1),
                (-1, 1),
                (1, 1),
            ] {
                look(
                    Way {
                        x: from.x + dx * step,
                        y: from.y + dy * step,
                    },
                    &mut best,
                    0.0,
                );
            }
        }
        look(guess, &mut best, self.price * 3.0);
        best
    }

    fn choose(&mut self, scene: &Scene, at: usize, guess: Way) -> (Option<Way>, Guess) {
        let (x, y) = spot(at);
        let tile = self.source.light.block::<16>(x, y);
        let told = |at: Option<usize>| at.and_then(|at| self.ways.get(at)).copied();
        let around = [
            Some(guess),
            Some(Way::default()),
            told(Some(at)),
            told(at.checked_sub(1)),
            told(at.checked_sub(ACROSS)),
            told(Some(at + 1)),
            told(Some(at + ACROSS)),
        ];
        let around = around.map(Option::unwrap_or_default);
        let light = &scene.before.light;
        let mut found = self.walk(light, &tile, at, guess, &around);
        if found.1 > LOST && self.left > 0 {
            self.left -= 1;
            if let Some(far) = self.far(at) {
                let other = self.walk(light, &tile, at, guess, &[far]);
                if other.1 < found.1 {
                    found = other;
                }
            }
        }
        let (way, _, sum) = self.refine(light, &tile, at, guess, found);
        let mean = tile
            .as_flattened()
            .iter()
            .map(|v| u32::from(*v))
            .sum::<u32>()
            / 256;
        let alone = tile
            .as_flattened()
            .iter()
            .map(|v| u32::from(*v).abs_diff(mean))
            .sum::<u32>();
        if let Some(place) = self.ways.get_mut(at) {
            *place = way;
        }
        if alone + 700 >= sum
            && let Some(guess) = scene.guess(at, Some(way))
        {
            return (Some(way), guess);
        }
        (None, FLAT)
    }
}

fn weigh(
    source: &[[u8; 8]; 8],
    guess: &[[u8; 8]; 8],
    steps: &[f32; 64],
    alone: bool,
) -> Option<Levels> {
    let mut change = [[0.0; 8]; 8];
    let mut much = 0;
    for ((to, a), b) in change.iter_mut().zip(source).zip(guess) {
        for ((to, a), b) in to.iter_mut().zip(a).zip(b) {
            let one = i16::from(*a) - i16::from(*b);
            *to = f32::from(one);
            much += u32::from(one.unsigned_abs());
        }
    }
    let [first, second, ..] = steps;
    if !alone && (much as f32) < first.min(*second) * 2.5 {
        return None;
    }
    let change = waves::apart(&change);
    let mut levels = [0i16; 64];
    let (mut bits, mut won) = (5.0f32, 0.0f32);
    let mut best = (0.0f32, 0usize);
    let mut gap = 0;
    let round = if alone { 0.36 } else { 0.33 };
    let all = levels.iter_mut().zip(order()).zip(steps).enumerate();
    for (i, ((level, at), step)) in all {
        let much = change
            .as_flattened()
            .get(usize::from(at))
            .copied()
            .unwrap_or(0.0);
        let size = (much.abs() / step + round) as i16;
        if size == 0 {
            gap += 1;
            continue;
        }
        let size = size.min(2047);
        let rest = much.abs() - f32::from(size) * step;
        won += (much * much - rest * rest) / (step * step);
        bits += 3.0 + (gap as f32 * 0.6).min(6.0) + 1.6 * f32::from(size.min(12));
        gap = 0;
        *level = if much < 0.0 { -size } else { size };
        let gain = won - 0.13 * bits;
        if gain > best.0 {
            best = (gain, i + 1);
        }
    }
    if alone {
        best.1 = best.1.max(1);
    }
    for level in levels.iter_mut().skip(best.1) {
        *level = 0;
    }
    levels.iter().any(|l| *l != 0).then_some(levels)
}

pub fn group(raw: &[u8], quality: u8) -> Vec<u8> {
    let mut coder = Writer::default();
    let mut models = Models::default();
    let mut scene = Scene::new(quality);
    let mut seeker = Seeker::new(quality);
    for (n, raw) in raw.as_chunks::<RAW>().0.iter().enumerate() {
        let first = n == 0;
        seeker.source.read(raw);
        seeker.left = SEARCHES;
        seeker.small.swap(0, 1);
        let [_, now] = &mut seeker.small;
        shrink(&seeker.source.light, now);
        models.begin();
        for at in 0..TILES {
            let column = at % ACROSS;
            let (way, guess) = if first {
                (None, FLAT)
            } else {
                seeker.choose(&scene, at, models.guess(column))
            };
            let mut tile = Tile {
                way,
                ..Tile::default()
            };
            let (x, y) = spot(at);
            let source = seeker.source.light.block::<16>(x, y);
            let steps = scene.steps.list(way.is_none());
            for (i, levels) in tile.levels.iter_mut().enumerate() {
                let (right, down) = (i % 2 * 8, i / 2 * 8);
                let [u, v] = &seeker.source.tint;
                let [gu, gv] = &guess.tint;
                *levels = match i {
                    0..4 => weigh(
                        &part(&source, right, down),
                        &part(&guess.light, right, down),
                        steps,
                        way.is_none(),
                    ),
                    4 => weigh(&u.block(x / 2, y / 2), gu, steps, way.is_none()),
                    _ => weigh(&v.block(x / 2, y / 2), gv, steps, way.is_none()),
                };
            }
            models.tile(&mut coder, column, first, &mut tile);
            scene.build(at, &tile, &guess);
        }
        scene.smooth();
        scene.next();
    }
    coder.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::Player;
    use crate::{HEIGHT, WIDTH};

    #[test]
    fn a_second_comes_back_at_three_qualities() {
        let raw: Vec<u8> = (0..30usize)
            .flat_map(|n| {
                (0..RAW).map(move |i| {
                    let (x, y) = (i % WIDTH + n * 3, i / WIDTH + n);
                    (70 + (x / 9 * 31 + y / 7 * 17) % 60 + (x ^ y) % 5) as u8
                })
            })
            .collect();
        let mut before = (usize::MAX, 0);
        for quality in [2, 10, 31] {
            let data = group(&raw, quality);
            let size = data.len();
            let mut player = Player::new(data, quality);
            let (mut shown, mut far) = (Vec::new(), 0u64);
            for one in raw.as_chunks::<RAW>().0 {
                let picture = player.next();
                assert!(picture.is_some());
                if let Some(picture) = picture {
                    picture.write(&mut shown);
                }
                let light = one.iter().zip(&shown).take(WIDTH * HEIGHT);
                far += light
                    .map(|(a, b)| u64::from(a.abs_diff(*b)).pow(2))
                    .sum::<u64>();
            }
            assert!(player.whole());
            let mean = far / (30 * WIDTH * HEIGHT) as u64;
            assert!(
                size < before.0 && mean >= before.1,
                "{quality}: {size} {mean}"
            );
            assert!(
                mean < 4 + u64::from(quality).pow(2) / 6,
                "{quality}: {mean}"
            );
            before = (size, mean);
        }
    }
}
