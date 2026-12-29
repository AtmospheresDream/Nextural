use crate::map::Vec3;
use crate::route::{By, Hop, Routes};
use crate::walk::{CELL, KNEE, STEP};

const PULL: f32 = 0.6;
const JUMP_UP: f32 = 13.5;
const SPACE: f32 = 32.0;
const SIDE: f32 = 16.0;
const WIDEST: usize = 14;
const LOWEST: f32 = 6.0;
const WIDE: f32 = 40.0;
const BODY: f32 = 28.0;
const ROUNDS: usize = 60;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    pub top: f32,
    pub turn: f32,
    pub brake: f32,
    pub edge: f32,
    pub leap: f32,
    pub sprint: f32,
}

impl Pace {
    pub const QUICK: Self = Self {
        top: 26.9,
        turn: 1.9,
        brake: 1.7,
        edge: 1.15,
        leap: 60.0,
        sprint: 150.0,
    };
    pub const EASY: Self = Self {
        top: 24.0,
        turn: 1.3,
        brake: 1.1,
        edge: 2.0,
        leap: 300.0,
        sprint: 900.0,
    };
    pub const CALM: Self = Self {
        edge: 3.5,
        leap: 1400.0,
        sprint: 3000.0,
        ..Self::EASY
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Run,
    Leap,
    Low,
    Fall,
    Pin,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dot {
    pub at: Vec3,
    pub speed: f32,
    pub act: Act,
    pub waits: u32,
    pub hop: usize,
}

fn flat(a: Vec3, b: Vec3) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

pub fn airtime(up: f32, rise: f32) -> f32 {
    let left = (up * up - 2.0 * PULL * rise).max(0.0);
    ((up + left.sqrt()) / PULL).max(1.0)
}

fn run_for(speed: f32) -> f32 {
    let steps = (1.0 - (speed / 27.6).min(0.985)).ln() / 0.92f32.ln();
    26.9 * steps - speed / 0.08
}

fn gained(from: f32, far: f32) -> f32 {
    let (mut speed, mut gone) = (from, 0.0);
    while gone < far && speed < 26.0 {
        speed = (speed + 2.34) * 0.92;
        gone += speed;
    }
    speed
}

struct Slot {
    at: Vec3,
    side: [f32; 2],
    low: f32,
    high: f32,
    off: f32,
    hop: usize,
}

impl Slot {
    fn place(&self) -> Vec3 {
        let [x, y, z] = self.at;
        [x + self.side[0] * self.off, y, z + self.side[1] * self.off]
    }
}

impl Routes<'_> {
    fn landing_after(&self, from: Vec3, hops: &[Hop], first: usize) -> (usize, Vec3) {
        let mut best = (first, hops[first].at);
        let air = |to: Vec3| airtime(0.0, to[1] - from[1]);
        let clear = |to: Vec3| {
            let knee = |p: Vec3| [p[0], from[1] + KNEE, p[2]];
            let field = &self.walk.field;
            field.ray(knee(from), knee(to)).is_none()
                && field.ray(knee(to), knee(from)).is_none()
                && field.ray(knee(to), [to[0], to[1] + 24.0, to[2]]).is_none()
        };
        let mut walked = hops[first].at;
        'on: for next in first + 1..hops.len() {
            let to = hops[next].at;
            if hops[next].by != By::Foot || (to[1] - hops[first].at[1]).abs() > STEP {
                break;
            }
            let parts = (flat(walked, to) / SPACE).ceil().max(1.0) as usize;
            for n in 1..=parts {
                let part = n as f32 / parts as f32;
                let at = [0, 1, 2].map(|i| walked[i] + (to[i] - walked[i]) * part);
                if flat(from, at) > 21.0 * air(at) || !clear(at) {
                    break 'on;
                }
                best = (if n == parts { next } else { next - 1 }, at);
            }
            walked = to;
        }
        best
    }

    fn level(&self, at: Vec3, from: f32) -> f32 {
        let slot = |v: f32, axis: usize| ((v - self.walk.field.min[axis]) / CELL).floor() as i32;
        self.walk
            .in_column(slot(at[0], 0), slot(at[2], 2))
            .map(|i| self.walk.nodes[i].y)
            .filter(|y| (y - from).abs() <= STEP)
            .min_by(|a, b| (a - from).abs().total_cmp(&(b - from).abs()))
            .unwrap_or(from)
    }

    fn widths(&mut self, at: Vec3, side: [f32; 2]) -> (f32, f32) {
        let open = |routes: &mut Self, sign: f32| {
            let mut far = 0.0;
            for n in 1..=WIDEST {
                let off = n as f32 * SIDE * sign;
                let to = [at[0] + side[0] * off, at[1], at[2] + side[1] * off];
                let Some(node) = routes.standing(to) else {
                    break;
                };
                let floor = routes.at(node);
                let knee = |p: Vec3| [p[0], at[1].max(floor[1]) + KNEE, p[2]];
                let blocked = flat(floor, to) > 24.0
                    || (floor[1] - at[1]).abs() > 24.0
                    || !routes.open_floor(node)
                    || routes.left_out(node)
                    || routes.walk.field.ray(knee(at), knee(to)).is_some()
                    || routes.solids.ray(knee(at), knee(to)).is_some();
                if blocked {
                    break;
                }
                far = off;
            }
            far
        };
        (open(self, -1.0), open(self, 1.0))
    }

    fn smooth(&mut self, line: &[(Vec3, usize)]) -> Vec<(Vec3, usize)> {
        let mut spots: Vec<(Vec3, usize)> = line.first().copied().into_iter().collect();
        for pair in line.windows(2) {
            let (a, b) = (pair[0].0, pair[1].0);
            let parts = (flat(a, b) / SPACE).round().max(1.0) as usize;
            for n in 1..=parts {
                let part = n as f32 / parts as f32;
                let mut at = [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * part);
                if n < parts {
                    at[1] = self.level(at, spots.last().map_or(a[1], |s| s.0[1]));
                }
                spots.push((at, pair[1].1));
            }
        }
        let last = spots.len() - 1;
        let mut slots: Vec<Slot> = Vec::with_capacity(spots.len());
        for (i, &(at, hop)) in spots.iter().enumerate() {
            let (a, b) = (spots[i.saturating_sub(2)].0, spots[(i + 2).min(last)].0);
            let long = flat(a, b).max(1.0);
            let side = [-(b[2] - a[2]) / long, (b[0] - a[0]) / long];
            let (low, high) = if i == 0 || i == last {
                (0.0, 0.0)
            } else {
                self.widths(at, side)
            };
            slots.push(Slot {
                at,
                side,
                low,
                high,
                off: 0.0,
                hop,
            });
        }
        for stride in [8usize, 4, 2, 1, 3, 1] {
            for _ in 0..ROUNDS {
                for i in 1..last.max(1) {
                    if slots[i].low == slots[i].high {
                        continue;
                    }
                    let (a, b) = (i.saturating_sub(stride), (i + stride).min(last));
                    let (p, q, me) = (slots[a].place(), slots[b].place(), slots[i].place());
                    let part = (i - a) as f32 / (b - a) as f32;
                    let to = [p[0] + (q[0] - p[0]) * part, p[2] + (q[2] - p[2]) * part];
                    let slot = &mut slots[i];
                    let move_by = (to[0] - me[0]) * slot.side[0] + (to[1] - me[2]) * slot.side[1];
                    slot.off = (slot.off + move_by * 0.7).clamp(slot.low, slot.high);
                }
            }
        }
        let mut out: Vec<(Vec3, usize)> = slots.iter().map(|s| (s.place(), s.hop)).collect();
        for (at, _) in &mut out {
            at[1] = self.level(*at, at[1]);
        }
        out
    }

    pub fn track(&mut self, legs: &[&[Hop]], pace: &Pace, after: f32) -> Vec<Dot> {
        let mut out: Vec<Dot> = Vec::new();
        let mut before = 0;
        for hops in legs {
            self.leg(&mut out, hops, pace, before);
            before += hops.len();
        }
        self.speeds(&mut out, pace, after);
        out
    }

    fn leg(&mut self, out: &mut Vec<Dot>, hops: &[Hop], pace: &Pace, before: usize) {
        let Some(first) = hops.first() else {
            return;
        };
        let mut line = vec![(first.at, before)];
        let mut i = 1;
        while i < hops.len() {
            let (from, to) = (line.last().map_or(first.at, |l| l.0), hops[i]);
            let leaps = matches!(to.by, By::Leap | By::Sprint);
            let falls =
                to.by == By::Foot && from[1] - to.at[1] > STEP && flat(from, to.at) < CELL * 1.5;
            if !leaps && !falls {
                line.push((to.at, before + i));
                i += 1;
                continue;
            }
            let (hop, land) = if leaps {
                let after = hops.get(i + 1).filter(|h| h.by == By::Foot);
                let aim = self.aim(from, to.at, after.map(|h| h.at));
                (i, aim.unwrap_or(to.at))
            } else {
                let (hop, land) = self.landing_after(from, hops, i);
                if hop == i && land == to.at {
                    (i, self.drop_to(from, to.at).unwrap_or(to.at))
                } else {
                    (hop, land)
                }
            };
            let air = airtime(if leaps { JUMP_UP } else { 0.0 }, land[1] - from[1]);
            let gap = flat(from, land);
            let need = (gap / air * if leaps { 0.92 } else { 1.0 })
                .max(9.0)
                .min(pace.top);
            if leaps && gap > 150.0 {
                self.approach(out, &mut line, land, need, pace);
            }
            self.flush(out, &mut line, pace);
            if let Some(dot) = out.last_mut() {
                dot.act = if leaps { Act::Leap } else { Act::Fall };
                dot.speed = need;
            }
            out.push(Dot {
                at: land,
                speed: pace.top,
                act: Act::Run,
                waits: 0,
                hop: before + hop,
            });
            line.push((land, before + hop));
            i = hop + 1;
        }
        self.flush(out, &mut line, pace);
    }

    fn approach(
        &mut self,
        out: &mut Vec<Dot>,
        line: &mut Vec<(Vec3, usize)>,
        land: Vec3,
        need: f32,
        pace: &Pace,
    ) {
        let Some(edge) = line.pop() else {
            return;
        };
        let from = edge.0;
        let aligned = |p: Vec3| {
            let long = flat(p, from) * flat(from, land);
            let along =
                (from[0] - p[0]) * (land[0] - from[0]) + (from[2] - p[2]) * (land[2] - from[2]);
            along > 0.9 * long
        };
        let flown = out
            .last()
            .filter(|d| line.len() == 1 && matches!(d.act, Act::Leap | Act::Fall));
        let slow = flown.map_or(8.0, |d| d.speed);
        let start = self.run_up(from, land, run_for(need).clamp(40.0, 420.0));
        let back = flat(start, from);
        let ready = line.last().map_or(from, |l| l.0);
        if back > 40.0 && !(aligned(ready) && gained(slow, flat(ready, from)) >= need) {
            while let [.., (a, _), (b, _)] = line.as_slice()
                && flat(*b, from) < back + CELL
                && self.free(*a, start)
            {
                line.pop();
            }
            let last = line.last().map_or(from, |l| l.0);
            if flat(last, start) > 8.0 && !(aligned(last) && flat(last, from) > back) {
                line.push((start, edge.1));
                self.flush(out, line, pace);
                if let Some(dot) = out.last_mut() {
                    dot.act = Act::Pin;
                }
                line.push((start, edge.1));
            }
        }
        line.push(edge);
    }

    pub(crate) fn aim(&self, from: Vec3, land: Vec3, after: Option<Vec3>) -> Option<Vec3> {
        let long = flat(from, land).max(1.0);
        let way = [(land[0] - from[0]) / long, (land[2] - from[2]) / long];
        let ahead =
            after.is_none_or(|a| (a[0] - land[0]) * way[0] + (a[2] - land[2]) * way[1] > 0.0);
        let mut best = None;
        for n in 0..=if ahead { 8 } else { 3 } {
            let more = n as f32 * SIDE;
            let at = [land[0] + way[0] * more, land[1], land[2] + way[1] * more];
            let floor = self.standing(at).map(|i| self.at(i));
            let firm = |f: Vec3| (f[1] - land[1]).abs() < 24.0 && flat(f, at) < 24.0;
            let speed = flat(from, at) / airtime(JUMP_UP, at[1] - from[1]);
            let on = [at[0] + way[0] * SPACE, at[1], at[2] + way[1] * SPACE];
            let deep = n == 0
                || self.standing(on).is_some_and(|i| {
                    let f = self.at(i);
                    (f[1] - land[1]).abs() < 24.0 && flat(f, on) < 24.0
                });
            if n > 0 && (!floor.is_some_and(firm) || !deep || speed > 24.0) {
                break;
            }
            if self.arc(from, at) {
                best = Some(at);
                if n >= 5 {
                    break;
                }
            }
        }
        best
    }

    pub(crate) fn arc(&self, from: Vec3, to: Vec3) -> bool {
        let air = airtime(JUMP_UP, to[1] - from[1]);
        let long = flat(from, to).max(1.0);
        let side = [-(to[2] - from[2]) / long, (to[0] - from[0]) / long];
        let at = |step: f32| {
            let part = (step / air).min(1.0);
            let high = from[1] + JUMP_UP * step - PULL / 2.0 * step * step;
            [
                from[0] + (to[0] - from[0]) * part,
                if step > air / 2.0 {
                    high.max(to[1])
                } else {
                    high
                },
                from[2] + (to[2] - from[2]) * part,
            ]
        };
        let parts = (air / 3.0).ceil() as usize;
        (0..parts).all(|n| {
            let (a, b) = (at(n as f32 * 3.0), at((n as f32 * 3.0 + 3.0).min(air)));
            [-WIDE, -WIDE / 2.0, 0.0, WIDE / 2.0, WIDE]
                .iter()
                .all(|off| {
                    [12.0, 80.0, 150.0].iter().all(|high| {
                        let put =
                            |p: Vec3| [p[0] + side[0] * off, p[1] + high, p[2] + side[1] * off];
                        [&self.walk.field, &self.solids].iter().all(|f| {
                            f.ray(put(a), put(b)).is_none() && f.ray(put(b), put(a)).is_none()
                        })
                    })
                })
        })
    }

    pub(crate) fn drop_to(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        let long = flat(from, to).max(1.0);
        let way = [(to[0] - from[0]) / long, (to[2] - from[2]) / long];
        let field = &self.walk.field;
        let knee = from[1] + KNEE;
        let fits = |x: f32, z: f32| {
            let falls = |x: f32, z: f32| field.ray([x, knee, z], [x, to[1] + KNEE, z]).is_none();
            let sides = [
                (BODY, 0.0),
                (-BODY, 0.0),
                (0.0, BODY),
                (0.0, -BODY),
                (0.0, 0.0),
            ];
            let clear = |a: Vec3, b: Vec3| field.ray(a, b).is_none() && field.ray(b, a).is_none();
            sides.iter().all(|(a, b)| falls(x + a, z + b))
                && clear([from[0], knee, from[2]], [x, knee, z])
                && self.standing([x, to[1], z]).is_some_and(|i| {
                    let floor = self.at(i);
                    (floor[1] - to[1]).abs() < 24.0 && flat(floor, [x, 0.0, z]) < 24.0
                })
        };
        for along in [0.0, 16.0, 32.0, 48.0, 64.0, -16.0] {
            for off in [0.0, 16.0, -16.0, 32.0, -32.0] {
                let x = to[0] + way[0] * along - way[1] * off;
                let z = to[2] + way[1] * along + way[0] * off;
                if fits(x, z) {
                    return Some([x, to[1], z]);
                }
            }
        }
        None
    }

    pub(crate) fn free(&self, a: Vec3, b: Vec3) -> bool {
        let parts = (flat(a, b) / SIDE).ceil().max(1.0) as usize;
        let mut last = a[1];
        (0..=parts).all(|n| {
            let part = n as f32 / parts as f32;
            let at = [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * part);
            let node = self.standing([at[0], last, at[2]]);
            node.map(|i| self.at(i)).is_some_and(|floor| {
                let fits = flat(floor, at) < 24.0 && (floor[1] - last).abs() < 40.0;
                last = floor[1];
                fits
            })
        }) && (last - b[1]).abs() < 40.0
    }

    fn flush(&mut self, out: &mut Vec<Dot>, line: &mut Vec<(Vec3, usize)>, pace: &Pace) {
        let done = if line.len() > 1 {
            self.smooth(line)
        } else {
            line.clone()
        };
        let known = out.last().map(|d| d.at);
        for (n, (at, hop)) in done.into_iter().enumerate() {
            if n == 0 && known.is_some_and(|k| flat(k, at) < 2.0) {
                continue;
            }
            let low = out.last().is_some_and(|d| self.low(d.at, at));
            out.push(Dot {
                at,
                speed: pace.top,
                act: if low { Act::Low } else { Act::Run },
                waits: 0,
                hop,
            });
        }
        line.clear();
    }

    fn speeds(&self, dots: &mut [Dot], pace: &Pace, after: f32) {
        let count = dots.len();
        for i in 1..count.saturating_sub(1) {
            let (a, b) = (i.saturating_sub(3), (i + 3).min(count - 1));
            let jumps = |d: &Dot| matches!(d.act, Act::Leap | Act::Fall);
            let a = (a..i)
                .rev()
                .find(|&n| jumps(&dots[n]))
                .map_or(a, |n| n + 1)
                .min(i - 1);
            let b = (i..b)
                .find(|&n| jumps(&dots[n]))
                .map_or(b, |n| n.max(i + 1));
            let (p, q, r) = (dots[a].at, dots[i].at, dots[b].at);
            let (u, v) = ([q[0] - p[0], q[2] - p[2]], [r[0] - q[0], r[2] - q[2]]);
            let long = u[0].hypot(u[1]).min(v[0].hypot(v[1])).max(8.0);
            let angle = (u[0] * v[1] - u[1] * v[0])
                .atan2(u[0] * v[0] + u[1] * v[1])
                .abs();
            let most = (pace.turn * long / angle.max(0.001)).sqrt();
            let dot = &mut dots[i];
            let most = if dot.act == Act::Low { 7.2 } else { most };
            dot.speed = dot.speed.min(most.max(LOWEST));
        }
        if let Some(last) = dots.last_mut() {
            last.speed = after;
        }
        Self::brake(dots, pace);
    }

    pub fn brake(dots: &mut [Dot], pace: &Pace) {
        for i in (1..dots.len()).rev() {
            if matches!(dots[i - 1].act, Act::Leap | Act::Fall) {
                continue;
            }
            let long = flat(dots[i - 1].at, dots[i].at);
            let most = (dots[i].speed * dots[i].speed + 2.0 * pace.brake * long).sqrt();
            dots[i - 1].speed = dots[i - 1].speed.min(most);
        }
    }

    pub fn steps_of(&self, dots: &[Dot], before: f32) -> f32 {
        let mut speed = before.max(3.0);
        let mut steps = 0.0;
        for pair in dots.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let long = flat(a.at, b.at);
            if matches!(a.act, Act::Leap | Act::Fall) {
                let up = if a.act == Act::Leap { JUMP_UP } else { 0.0 };
                steps += airtime(up, b.at[1] - a.at[1]);
                speed = b.speed.min(a.speed);
                continue;
            }
            let push = (2.34 - 0.08 * speed).max(0.0);
            speed = (speed * speed + 2.0 * push * long)
                .sqrt()
                .min(a.speed.max(3.0));
            steps += long / speed;
        }
        steps
    }
}
