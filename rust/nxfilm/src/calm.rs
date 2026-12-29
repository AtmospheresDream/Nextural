use crate::crew;
use crate::eye::{ACROSS, CELLS, DOWN, QUIET, SECOND, TOGETHER, WHOLE};
use crate::eye::{CLOSE_LIGHT, CLOSE_RED, Shown, every_turn, spots};
use crate::picture::{HEIGHT, Picture, WIDTH};

const LEVELS: [usize; 4] = [5, 4, 3, 2];
const STEP: f32 = 0.2;
const MOST: f32 = 2.0;
const NEAR: usize = 12;
const AROUND: usize = 45;
const ROOM: f32 = 0.05;
const LEFT: f32 = 0.12;
const DARKEST: f32 = 0.45;
const DUSK: f32 = 0.14;
const QUICK: usize = 5;
const SLOW: usize = 20;
const GLOW: f32 = 0.7;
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

    pub fn then(&mut self, next: Self) {
        self.red = self.red.min(next.red);
        if self.light.is_empty() {
            self.light = next.light;
            return;
        }
        for (gain, more) in self.light.iter_mut().zip(next.light) {
            *gain *= more;
        }
    }
}

fn part_of(mut values: Vec<u16>, part: usize) -> u16 {
    values.sort_unstable();
    values.get(values.len() * part / 100).copied().unwrap_or(0)
}

fn usual(lights: &[&[u16]]) -> Vec<Vec<u16>> {
    let one = |cell: usize| {
        let all: Vec<u16> = lights
            .iter()
            .map(|light| light.get(cell).copied().unwrap_or(0))
            .collect();
        let near = |n: usize, far: usize, step: usize| {
            let near = all.iter().take(n + far + 1).skip(n.saturating_sub(far));
            near.step_by(step).copied().collect()
        };
        let most = |n| part_of(near(n, NEAR, 1), 35).max(part_of(near(n, AROUND, 3), 40));
        Ok((0..all.len()).map(most).collect())
    };
    crew::each(CELLS, one).unwrap_or_default()
}

fn signal(light: f32) -> f32 {
    if light <= 0.003_130_8 {
        light * 12.92
    } else {
        1.055 * light.powf(1.0 / 2.4) - 0.055
    }
}

fn linear(signal: f32) -> f32 {
    if signal <= 0.04045 {
        signal / 12.92
    } else {
        ((signal + 0.055) / 1.055).powf(2.4)
    }
}

fn loud(seen: &[(usize, i8)], most: usize) -> impl Iterator<Item = usize> {
    let all = seen.iter().enumerate();
    all.filter_map(move |(first, (from, _))| {
        let later = seen.iter().skip(first);
        let count = later.take_while(|(at, _)| *at < from + SECOND).count();
        (count > most).then_some(*from)
    })
}

fn eased(core: &[f32], far: usize) -> Vec<f32> {
    let one = |n: usize| {
        let near = core
            .iter()
            .enumerate()
            .take(n + far)
            .skip(n.saturating_sub(far));
        let part = |(at, much): (usize, &f32)| much * (1.0 - at.abs_diff(n) as f32 / far as f32);
        near.map(part).fold(0.0, f32::max)
    };
    (0..core.len()).map(one).collect()
}

fn soft(gains: &[f32]) -> Vec<f32> {
    let one = |cell: usize| {
        let (x, y) = (cell % ACROSS, cell / ACROSS);
        let (mut sum, mut count) = (0.0, 0.0);
        for down in y.saturating_sub(1)..(y + 2).min(DOWN) {
            for across in x.saturating_sub(1)..(x + 2).min(ACROSS) {
                sum += gains.get(down * ACROSS + across).copied().unwrap_or(1.0);
                count += 1.0;
            }
        }
        sum / count
    };
    (0..gains.len()).map(one).collect()
}

fn shade(light: f32, deep: f32) -> f32 {
    let over = (light * deep / DARKEST).powi(4);
    (1.0 + over).sqrt().sqrt().recip()
}

fn gains(light: &[u16], usual: impl Iterator<Item = u16>, burst: f32, dusk: f32) -> Vec<f32> {
    let deep = (burst - 1.0).max(0.0);
    let one = |(light, usual): (&u16, u16)| {
        let (light, usual) = (f32::from(*light) / 65535.0, f32::from(usual) / 65535.0);
        let most = usual + ROOM * (1.0 - deep / 2.0);
        if light <= most {
            return 1.0;
        }
        let now = most + LEFT * (1.0 - deep) * (light - most);
        1.0 - burst.min(1.0) * (1.0 - signal(now) / signal(light))
    };
    let all: Vec<f32> = light.iter().zip(usual).map(one).collect();
    let all = soft(&all);
    let whole = |(light, gain): (&u16, f32)| {
        let light = signal(f32::from(*light) / 65535.0) * gain;
        gain * shade(light, (dusk - 1.0).max(0.0)) * (1.0 - DUSK * dusk.min(1.0))
    };
    light.iter().zip(all).map(whole).collect()
}

fn calmed(lights: &[&[u16]], usual: &[Vec<u16>], most: usize) -> Option<Vec<Vec<f32>>> {
    let long = lights.len();
    let mut core = vec![0.0f32; long];
    loop {
        let (burst, dusk) = (eased(&core, QUICK), eased(&core, SLOW));
        let one = |n: usize| {
            let (Some(light), Some(burst), Some(dusk)) = (lights.get(n), burst.get(n), dusk.get(n))
            else {
                return Ok((Vec::new(), Vec::new()));
            };
            if *dusk <= 0.0 {
                return Ok((Vec::new(), light.to_vec()));
            }
            let usual = usual.iter().map(|cell| cell.get(n).copied().unwrap_or(0));
            let gains = gains(light, usual, *burst, *dusk);
            let less = |(light, gain): (&u16, &f32)| {
                (linear(signal(f32::from(*light) / 65535.0) * gain) * 65535.0) as u16
            };
            let now = light.iter().zip(&gains).map(less).collect();
            Ok((gains, now))
        };
        let (gains, now): (Vec<_>, Vec<_>) = crew::each(long, one).ok()?.into_iter().unzip();
        let now: Vec<&[u16]> = now.iter().map(Vec::as_slice).collect();
        let fields = every_turn(&now, &CLOSE_LIGHT);
        let mut wild = vec![false; long];
        for from in fields.iter().flat_map(|seen| loud(seen, most)) {
            for n in from..from + SECOND + TOGETHER {
                if let Some(wild) = wild.get_mut((n + long - TOGETHER % long) % long) {
                    *wild = true;
                }
            }
        }
        if !wild.contains(&true) {
            return Some(gains);
        }
        let mut more = false;
        for (core, _) in core.iter_mut().zip(wild).filter(|(_, wild)| *wild) {
            more |= *core < MOST;
            *core = (*core + STEP).min(MOST);
        }
        if !more {
            return None;
        }
    }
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
        for from in fields.iter().flat_map(|seen| loud(seen, most)) {
            let ramp = RAMP as usize;
            for n in 0..SECOND + TOGETHER + 2 * ramp {
                let away = ramp
                    .saturating_sub(n)
                    .max((n + 1).saturating_sub(SECOND + TOGETHER + ramp));
                let at = (from + 2 * long).saturating_sub(TOGETHER + ramp) + n;
                if let Some(near) = near.get_mut(at % long).filter(|near| **near > away as f32) {
                    *near = away as f32;
                    again = true;
                }
            }
        }
        if !again {
            let quiet = fields.iter().all(|seen| loud(seen, most).next().is_none());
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
    let usual = usual(&shown.light);
    let levels = LEVELS.iter().enumerate().skip(tries.saturating_sub(1));
    levels.into_iter().find_map(|(n, most)| {
        let gains = calmed(&shown.light, &usual, *most)?;
        let caps = paled(&shown.red, *most)?;
        let changes = gains.into_iter().zip(caps);
        let changes = changes.map(|(light, red)| Change { light, red });
        Some((changes.collect(), n + 1))
    })
}

fn between(at: usize, size: f32, cells: usize) -> (usize, usize, f32) {
    let place = (at as f32 + 0.5) / size - 0.5;
    let place = place.clamp(0.0, (cells - 1) as f32);
    let first = place as usize;
    (first, (first + 1).min(cells - 1), place - first as f32)
}

fn cast(tints: Vec<f32>, gains: &[f32]) -> Vec<f32> {
    let around = (0..4).fold(tints, |tints, _| soft(&tints));
    let much = |(tint, gain): (&f32, &f32)| tint * (1.0 - gain) * GLOW;
    around.iter().zip(gains).map(much).collect()
}

fn plane(dots: &mut [u8], wide: usize, zero: f32, gain: &[f32], cast: &[f32]) {
    let size = wide as f32 / ACROSS as f32;
    let across: Vec<_> = (0..wide).map(|x| between(x, size, ACROSS)).collect();
    for (y, row) in dots.chunks_exact_mut(wide).enumerate() {
        let (above, below, down) = between(y, size, DOWN);
        let line = |all: &[f32], none: f32| -> Vec<f32> {
            let at = |x: usize, y: usize| all.get(y * ACROSS + x).copied().unwrap_or(none);
            let one = |x| at(x, above) + (at(x, below) - at(x, above)) * down;
            (0..ACROSS).map(one).collect()
        };
        let (gains, casts) = (line(gain, 1.0), line(cast, 0.0));
        if gains.iter().all(|g| *g >= 1.0) {
            continue;
        }
        for (dot, (left, right, part)) in row.iter_mut().zip(&across) {
            let at = |line: &[f32]| match (line.get(*left), line.get(*right)) {
                (Some(a), Some(b)) => a + (b - a) * part,
                _ => 0.0,
            };
            let far = (f32::from(*dot) - zero) * at(&gains) + at(&casts);
            *dot = (zero + far).round() as u8;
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
    let light_cells = !change.light.is_empty();
    if light_cells {
        plane(light, WIDTH, 16.0, &change.light, &[]);
    }
    let (us, vs) = tint.split_at_mut(tint.len() / 2);
    let (mut u, mut v) = (Vec::new(), Vec::new());
    if light_cells {
        (u, v) = spots(picture, WHOLE).map(|spot| spot.tint).unzip();
        (u, v) = (cast(u, &change.light), cast(v, &change.light));
    }
    let paler = (change.red < 1.0).then(|| less_red(picture, change));
    if paler.is_some() {
        v.iter_mut().for_each(|v| *v = v.min(0.0));
    }
    let gains = paler.as_ref().unwrap_or(&change.light);
    plane(us, WIDTH / 2, 128.0, gains, &u);
    plane(vs, WIDTH / 2, 128.0, gains, &v);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eye::FLASHES_MAX;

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
    fn a_burst_of_light_goes_back_to_the_usual_and_the_rest_gets_a_little_darker_slowly() {
        let left = |cell: usize| cell % ACROSS < ACROSS / 2;
        let lit = |n: usize| (250..340).contains(&n) && n % 6 < 2;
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
        let mut before = 1.0;
        for (n, change) in all.iter().enumerate() {
            assert!(change.none() || (200..390).contains(&n), "{n}");
            let gain = |cell: usize| change.light.get(cell).copied().unwrap_or(1.0);
            let far = gain(ACROSS - 1);
            assert!(
                far >= 1.0 - DUSK - 1e-6 && f32::abs(far - before) < 0.02,
                "{n}"
            );
            assert!(!lit(n) || !(260..330).contains(&n) || gain(0) < 0.8, "{n}");
            assert!(lit(n) || (gain(0) - far).abs() < 1e-6, "{n}");
            before = far;
        }
    }

    #[test]
    fn a_dark_thing_that_moves_before_snow_leaves_no_patches_on_it() {
        let dark = |n: usize, cell: usize| {
            let swing = (n % 8).abs_diff(4) * 10;
            (200..260).contains(&n) && (swing..swing + 14).contains(&(cell % ACROSS))
        };
        let light = film(|n, cell| if dark(n, cell) { 3000 } else { 36000 });
        let grey = film(|_, _| 21845);
        let shown = Shown {
            light: slices(&light),
            red: slices(&grey),
        };
        assert!(shown.flashes() > FLASHES_MAX);
        let all = changed(&shown);
        assert_eq!(all.len(), 600);
        for (n, change) in all.iter().enumerate() {
            let snow = change.light.iter().enumerate();
            let snow = snow
                .filter(|(cell, _)| !dark(n, *cell))
                .map(|(_, gain)| *gain);
            let (low, high) = snow.fold((1.0f32, 0.0f32), |(low, high), gain| {
                (low.min(gain), high.max(gain))
            });
            assert!(
                change.light.is_empty() || high - low < 0.02,
                "{n} {low} {high}"
            );
        }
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
