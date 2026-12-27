use super::dress::Wall;
use super::layout::over;
use super::space::{Area, Floor, Hide, Nook, Rng, Role};
use serde_json::json;

const CEILING: i32 = 1600;
const DEEPEST: i32 = 1100;
const CRUST: i32 = 64;
const PATH: i32 = 256;
const LONGEST: i32 = 7000;

pub struct Plot {
    pub area: Area,
    pub role: Role,
    pub sky: bool,
}

pub struct Yard {
    pub room: usize,
    pub area: Area,
    pub joined: bool,
}

#[derive(Default)]
pub struct Sky {
    pub yards: Vec<Yard>,
    pub walks: Vec<Area>,
}

fn free(part: &Area, high: i32, solid: &[Area]) -> bool {
    !solid
        .iter()
        .any(|s| s.max[1] > high - CRUST && over(part, s))
}

fn widen(yard: &Area, high: i32, solid: &[Area], rng: &mut Rng) -> Area {
    let mut out = Area {
        min: [yard.min[0], high, yard.min[2]],
        max: [yard.max[0], high + CEILING, yard.max[2]],
    };
    let mut sides = [(0, true), (0, false), (2, true), (2, false)];
    rng.shuffle(&mut sides);
    for (axis, up) in sides {
        for by in [512, 448, 384, 320, 256, 192, 128, 64] {
            let mut strip = out;
            if up {
                (strip.min[axis], strip.max[axis]) = (out.max[axis], out.max[axis] + by);
            } else {
                (strip.min[axis], strip.max[axis]) = (out.min[axis] - by, out.min[axis]);
            }
            if free(&strip, high, solid) {
                out.min[axis] = out.min[axis].min(strip.min[axis]);
                out.max[axis] = out.max[axis].max(strip.max[axis]);
                break;
            }
        }
    }
    out
}

fn span(a: [i32; 2], b: [i32; 2]) -> [i32; 2] {
    [a[0].max(b[0]), a[1].min(b[1])]
}

fn bridge(a: &Area, b: &Area, solid: &[Area]) -> Option<Vec<Area>> {
    let high = a.min[1];
    let side = |r: &Area, axis: usize| [r.min[axis], r.max[axis]];
    let lane = |axis: usize, along: [i32; 2], middle: i32| {
        let mut out = Area {
            min: [0, high, 0],
            max: [0, high + 960, 0],
        };
        (out.min[axis], out.max[axis]) = (along[0], along[1]);
        (out.min[2 - axis], out.max[2 - axis]) = (middle - PATH / 2, middle + PATH / 2);
        out
    };
    let mut best: Option<(i32, Vec<Area>)> = None;
    let mut offer = |parts: Vec<Area>| {
        let long: i32 = parts
            .iter()
            .map(|p| (p.max[0] - p.min[0]).max(p.max[2] - p.min[2]))
            .sum();
        let good = long <= LONGEST && parts.iter().all(|p| free(p, high, solid));
        if good && best.as_ref().is_none_or(|b| long < b.0) {
            best = Some((long, parts));
        }
    };
    for axis in [0, 2] {
        let gap = if a.max[axis] <= b.min[axis] {
            [a.max[axis], b.min[axis]]
        } else {
            [b.max[axis], a.min[axis]]
        };
        let shared = span(side(a, 2 - axis), side(b, 2 - axis));
        if gap[0] < gap[1] && shared[1] - shared[0] >= PATH {
            let mut middle = shared[0] + PATH / 2;
            while middle + PATH / 2 <= shared[1] {
                offer(vec![lane(axis, gap, middle)]);
                middle += 64;
            }
        }
        let tries = |r: &Area, axis: usize| {
            let [low, high] = side(r, axis);
            let mut out = Vec::new();
            let mut at = low + PATH / 2;
            while at + PATH / 2 <= high {
                out.push(at);
                at += 192;
            }
            out
        };
        for across in tries(a, 2 - axis) {
            for turn in tries(b, axis) {
                let first = if turn > a.max[axis] {
                    [a.max[axis], turn + PATH / 2]
                } else if turn < a.min[axis] {
                    [turn - PATH / 2, a.min[axis]]
                } else {
                    continue;
                };
                let second = if across + PATH / 2 < b.min[2 - axis] {
                    [across + PATH / 2, b.min[2 - axis]]
                } else if across - PATH / 2 > b.max[2 - axis] {
                    [b.max[2 - axis], across - PATH / 2]
                } else {
                    continue;
                };
                offer(vec![
                    lane(axis, first, across),
                    lane(2 - axis, second, turn),
                ]);
            }
        }
    }
    best.map(|b| b.1)
}

pub fn plan(plots: &[Plot], halls: &[Area], rng: &mut Rng) -> Sky {
    let mut out = Sky::default();
    let climbed = |p: &Plot| matches!(p.role, Role::Fight | Role::Quiet | Role::Key);
    let low = |p: &Plot| p.area.min[1];
    let shared = plots.iter().filter(|p| p.sky && climbed(p)).map(low).max();
    let shared = shared.map(|top| top + 64 * rng.range(9, 12));
    let mut heights: Vec<Option<(i32, bool)>> = Vec::new();
    for plot in plots {
        let own = low(plot) + 64 * rng.range(10, 13);
        heights.push(match shared {
            _ if !plot.sky => None,
            Some(high) if climbed(plot) && high - low(plot) <= DEEPEST => Some((high, true)),
            _ => Some((own, false)),
        });
    }
    let mut order: Vec<usize> = (0..plots.len()).collect();
    order.sort_by_key(|&i| !heights.get(i).copied().flatten().is_some_and(|h| h.1));
    let mut isolated: Vec<Area> = Vec::new();
    for i in order {
        let (Some(plot), Some(Some((high, joined)))) = (plots.get(i), heights.get(i).copied())
        else {
            continue;
        };
        let mut solid = halls.to_vec();
        for (k, other) in plots.iter().enumerate().filter(|(k, _)| *k != i) {
            let mut area = other.area;
            match heights.get(k).copied().flatten() {
                Some((h, true)) if joined && h == high => continue,
                Some(_) => area.max[1] = i32::MAX,
                None => {}
            }
            solid.push(area);
        }
        solid.extend(&isolated);
        if !joined {
            solid.extend(out.yards.iter().map(|y| y.area));
        }
        let area = widen(&plot.area, high, &solid, rng);
        if !joined {
            isolated.push(area);
        }
        out.yards.push(Yard {
            room: i,
            area,
            joined,
        });
    }
    let mut solid = halls.to_vec();
    solid.extend(isolated);
    for (k, other) in plots.iter().enumerate() {
        if !heights.get(k).copied().flatten().is_some_and(|h| h.1) {
            solid.push(other.area);
        }
    }
    let joined: Vec<Area> = out
        .yards
        .iter()
        .filter(|y| y.joined)
        .map(|y| y.area)
        .collect();
    let mut group: Vec<usize> = (0..joined.len()).collect();
    let mut pairs = Vec::new();
    for (i, a) in joined.iter().enumerate() {
        for (k, b) in joined.iter().enumerate().skip(i + 1) {
            let apart = |axis: usize| (b.min[axis] - a.max[axis]).max(a.min[axis] - b.max[axis]);
            pairs.push((apart(0).max(0) + apart(2).max(0), i, k));
        }
    }
    pairs.sort_unstable();
    for (apart, i, k) in pairs {
        let (Some(&from), Some(&to)) = (group.get(i), group.get(k)) else {
            continue;
        };
        if from == to {
            continue;
        }
        let way = match (joined.get(i), joined.get(k)) {
            (Some(a), Some(b)) if apart > 0 => bridge(a, b, &solid),
            _ => Some(Vec::new()),
        };
        if let Some(way) = way {
            out.walks.extend(way);
            for g in &mut group {
                if *g == from {
                    *g = to;
                }
            }
        }
    }
    out
}

fn lean(wall: &Wall, along: i32, high: i32) -> (Area, Vec<[i32; 3]>) {
    let run = 56 + (high - wall.floor) / 2;
    let mut points = Vec::new();
    for (half, out, up) in [(176, run, wall.floor), (128, 56, high)] {
        for side in [-half, half] {
            points.push(wall.at(along + side, -4, up));
            points.push(wall.at(along + side, out, up));
        }
    }
    let room = wall.area(
        [along - 208, along + 208],
        [0, run + 128],
        [wall.floor, high],
    );
    (room, points)
}

fn ledges(wall: &Wall, along: i32, sign: i32, high: i32) -> Option<(Area, Vec<Area>)> {
    let steps = (high - wall.floor + 175) / 176;
    let each = (high - wall.floor) / steps.max(1);
    let parts: Vec<Area> = (1..steps)
        .map(|i| {
            let middle = along + sign * (i - 1) * 224;
            let up = wall.floor + i * each;
            wall.area([middle - 88, middle + 88], [0, 152], [up - 40, up])
        })
        .collect();
    let far = along + sign * (steps - 1) * 224;
    let ends = [along.min(far) - 160, along.max(far) + 160];
    let fits = wall.from <= ends[0] && ends[1] <= wall.to;
    fits.then(|| (wall.area(ends, [0, 288], [wall.floor, high]), parts))
}

fn scale(level: &mut Floor, index: usize, high: i32, rng: &mut Rng) -> bool {
    let Some(room) = level.rooms.get(index) else {
        return false;
    };
    let mut places = Vec::new();
    for wall in Wall::all(room) {
        let mut along = wall.from + 224;
        while along + 224 <= wall.to {
            places.push((wall, along));
            along += 64;
        }
    }
    rng.shuffle(&mut places);
    let leans = rng.chance(60);
    for kind in [leans, !leans] {
        for &(wall, along) in &places {
            let sign = if rng.chance(50) { 1 } else { -1 };
            let (space, points, blocks) = if kind {
                let (space, points) = lean(&wall, along, high);
                (space, points, Vec::new())
            } else {
                let Some((space, blocks)) = ledges(&wall, along, sign, high) else {
                    continue;
                };
                (space, Vec::new(), blocks)
            };
            let Some(room) = level.rooms.get_mut(index) else {
                return false;
            };
            if !room.free(&space) {
                continue;
            }
            room.take(space);
            level.climbs.push(space);
            if kind {
                level.add("hulls", json!({"points": points}));
            }
            for block in blocks {
                level.add("blocks", json!({"min": block.min, "max": block.max}));
            }
            return true;
        }
    }
    false
}

pub fn climbs(level: &mut Floor, rng: &mut Rng) {
    let mut yards: Vec<(usize, i32)> = level
        .roofs
        .iter()
        .filter(|r| r.reached)
        .filter_map(|r| Some((r.room?, r.area.min[1])))
        .collect();
    rng.shuffle(&mut yards);
    let wanted = 1 + yards.len() / 2;
    let mut made = 0;
    for (room, high) in yards {
        if made < wanted && scale(level, room, high, rng) {
            made += 1;
        }
    }
    if made == 0 {
        for roof in &mut level.roofs {
            roof.reached = false;
        }
        return;
    }
    let mut found: Vec<(i64, [i32; 3])> = Vec::new();
    for roof in level.roofs.iter().filter(|r| r.reached) {
        let Some(yard) = roof.room.and_then(|i| level.rooms.get(i)) else {
            continue;
        };
        for side in 0..4 {
            let wall = Wall::of(&roof.area, side);
            let inner = Wall::of(&yard.area, side);
            let deep = (inner.base - wall.base).abs();
            if deep < 192 {
                continue;
            }
            for along in [wall.from + 128, wall.middle(), wall.to - 128] {
                let at = wall.at(along, deep / 2, roof.area.min[1]);
                let far = level.climbs.iter().map(|c| {
                    let by = |a: usize| i64::from(at[a] - i32::midpoint(c.min[a], c.max[a]));
                    by(0) * by(0) + by(2) * by(2)
                });
                found.push((far.min().unwrap_or(0), at));
            }
        }
    }
    found.sort_unstable();
    let mut left = 1 + i32::from(level.roofs.iter().any(|r| r.room.is_none()));
    while let Some((far, at)) = found.pop() {
        let apart = level.nooks.iter().all(|n| {
            let by = |a: usize| i64::from(n.at[a] - at[a]);
            by(0) * by(0) + by(2) * by(2) > 1_000_000
        });
        if left > 0 && far > 400 * 400 && apart {
            level.nooks.push(Nook {
                at,
                hide: Hide::Roof,
                room: None,
                front: at,
            });
            left -= 1;
        }
    }
}
