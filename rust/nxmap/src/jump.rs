use crate::check::{Report, ZONES_MAX, label};
use crate::field::{Field, length};
use crate::map::{Map, Vec3, Zone};
use crate::vector::{add, scaled, sub};
use crate::walk::{CELL, LEAP, NONE, STEP, WAYS, Walk};
use crate::{Plan, Routes};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const HEIGHT: f32 = 96.0;
const LIMIT: usize = 64;
const RANGE: f32 = 2000.0;

#[derive(Default)]
struct Landings(BTreeMap<(i32, i32), Vec<Vec3>>);

impl Landings {
    fn cell(p: Vec3) -> (i32, i32) {
        ((p[0] / RANGE).floor() as i32, (p[2] / RANGE).floor() as i32)
    }

    fn add(&mut self, p: Vec3) {
        self.0.entry(Self::cell(p)).or_default().push(p);
    }

    fn around(&self, p: Vec3) -> impl Iterator<Item = Vec3> {
        let (x, z) = Self::cell(p);
        (x - 1..=x + 1)
            .flat_map(move |i| (z - 1..=z + 1).filter_map(move |j| self.0.get(&(i, j))))
            .flatten()
            .copied()
    }

    fn near(&self, p: Vec3) -> bool {
        self.around(p)
            .any(|q| (q[1] - p[1]).abs() < STEP && flat(q, p) < 512.0)
    }

    fn count(&self, p: Vec3) -> usize {
        self.around(p)
            .filter(|q| (q[1] - p[1]).abs() <= RANGE && flat(*q, p) <= RANGE)
            .take(LIMIT)
            .count()
    }
}

fn node(z: &Zone) -> bool {
    z.thing() && matches!(z.kind.as_str(), "jumpnode" | "jumpnode_autolink")
}

fn overlap(a: Vec3, b: Vec3) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() < 128.0)
}

fn flat(a: Vec3, b: Vec3) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

fn raised(p: Vec3, height: f32) -> Vec3 {
    add(p, [0.0, height, 0.0])
}

fn clear(field: &Field, a: Vec3, b: Vec3) -> bool {
    let d = sub(b, a);
    let width = 16.0 / flat(a, b).max(1.0);
    let side = [-d[2] * width, 0.0, d[0] * width];
    [
        [0.0; 3],
        side,
        scaled(side, -1.0),
        [0.0, 16.0, 0.0],
        [0.0, -16.0, 0.0],
    ]
    .into_iter()
    .all(|off| {
        let (from, to) = (add(a, off), add(b, off));
        field.ray(from, to).is_none() && field.ray(to, from).is_none()
    })
}

fn flies(field: &Field, from: Vec3, to: Vec3, value: f32) -> bool {
    let distance = flat(from, to);
    let rise = to[1] - from[1];
    if distance > RANGE
        || !(400.0..=RANGE).contains(&(distance + value))
        || rise.abs() > RANGE
        || !clear(field, raised(from, 128.0), raised(to, 128.0))
    {
        return false;
    }
    let mut control = add(from, scaled(sub(to, from), 0.55));
    control[1] = if rise > 700.0 {
        to[1] + 250.0
    } else {
        control[1] + 700.0
    };
    let point = |t: f32| {
        let u = 1.0 - t;
        let p = add(scaled(from, u * u), scaled(to, t * t));
        raised(add(p, scaled(control, 2.0 * t * u)), 3.0)
    };
    (0..4).all(|i| clear(field, point(i as f32 / 4.0), point((i + 1) as f32 / 4.0)))
}

fn fits(walk: &Walk, field: &Field, at: Vec3) -> bool {
    let Some(i) = walk.under(at, 32.0) else {
        return false;
    };
    let high = at[1] - walk.nodes[i].y;
    (48.0..=192.0).contains(&high)
        && WAYS[4..].iter().all(|&(x, z)| {
            let p = add(at, [x as f32 * CELL, 0.0, z as f32 * CELL]);
            walk.under(p, CELL * 0.75)
                .is_some_and(|j| (walk.nodes[j].y - walk.nodes[i].y).abs() <= CELL)
        })
        && walk.nodes[i].roof >= at[1] + 64.0
        && WAYS[..4]
            .iter()
            .all(|&(x, z)| field.free(at, [x as f32, 0.0, z as f32], 64.0) >= 64.0)
}

fn takeoff(walk: &Walk, field: &Field, z: &Zone) -> bool {
    let Some(i) = walk.under(z.at, CELL) else {
        return false;
    };
    let n = &walk.nodes[i];
    WAYS.iter().any(|&(x, y)| {
        [14, 23, 35, 43, 57].into_iter().any(|step| {
            walk.in_column(n.x as i32 + x * step, n.z as i32 + y * step)
                .any(|a| {
                    let from = raised(walk.at(a), HEIGHT);
                    walk.nodes[a].roof >= from[1] + HEIGHT
                        && flies(field, from, z.at, z.number("value") as f32)
                })
        })
    })
}

pub fn check(map: &Map, walk: &Walk, report: &mut Report) {
    let nodes: Vec<_> = map.zones.iter().filter(|z| node(z)).collect();
    if nodes.is_empty() {
        return;
    }
    let field = Field::sealed(map);
    for (i, z) in nodes.iter().enumerate() {
        let here = z.at.map(|v| v.round() as i32);
        if let Some(other) = nodes[..i].iter().find(|o| overlap(o.at, z.at)) {
            report.warning(
                "jump-overlap",
                format!(
                    "{} at {here:?} overlaps {}. Leave 128 units between their centres",
                    label(z),
                    label(other)
                ),
                *z,
            );
        } else if !fits(walk, &field, z.at) {
            report.warning(
                "jump-space",
                format!("{} at {here:?} has no clear landing. Put its centre 96 units above a floor with 64 clear on each side",label(z)),
                *z,
            );
        } else if !takeoff(walk, &field, z)
            && !nodes
                .iter()
                .filter(|a| flat(a.at, z.at) <= RANGE && (a.at[1] - z.at[1]).abs() <= RANGE)
                .take(LIMIT)
                .any(|a| {
                    flies(&field, a.at, z.at, z.number("value") as f32) && fits(walk, &field, a.at)
                })
        {
            report.warning(
                "jump-nowhere",
                format!("{} at {here:?} has no clear approach. Check the ceiling and look for a take-off 400 to 2000 units away",label(z)),
                *z,
            );
        }
    }
}

fn inset(routes: &Routes, at: Vec3, dir: Vec3, by: f32) -> Option<Vec3> {
    let want = add(at, scaled(dir, by));
    let i = routes.standing(want)?;
    let foot = routes.at(i);
    let n = &routes.walk.nodes[i];
    (n.cost.is_finite()
        && n.triangle != NONE
        && length(sub(foot, want)) < 32.0
        && n.roof - foot[1] >= 192.0)
        .then_some(foot.map(f32::round))
}

fn pair(routes: &Routes, field: &Field, a: usize, b: usize, gap: bool) -> Option<[Vec3; 2]> {
    let (from, to) = (routes.at(a), routes.at(b));
    let dir = scaled(sub(to, from), 1.0 / flat(to, from).max(1.0));
    let dir = [dir[0], 0.0, dir[2]];
    if gap {
        let start = inset(routes, from, dir, -64.0)?;
        let end = inset(routes, to, dir, 64.0)?;
        if !routes.arc(start, end) {
            return None;
        }
    }
    for (back, ahead) in [(224.0, 224.0), (96.0, 352.0), (352.0, 96.0), (96.0, 96.0)] {
        let (Some(left), Some(right)) = (
            inset(routes, from, dir, -back),
            inset(routes, to, dir, ahead),
        ) else {
            continue;
        };
        let [left, right] = [left, right].map(|p| raised(p, HEIGHT));
        if fits(&routes.walk, field, left)
            && fits(&routes.walk, field, right)
            && flies(field, left, right, 0.0)
            && flies(field, right, left, 0.0)
        {
            return Some([left, right]);
        }
    }
    None
}

pub fn jump_nodes(value: &Value) -> Result<Vec<Value>, String> {
    let plan = Plan::from_json(value)?;
    let map = crate::geometry::unlit(&plan, crate::shape::Shape::draft(&plan).0)?;
    let routes = Routes::new(&map);
    let walk = &routes.walk;
    let field = Field::sealed(&map);
    let mut known = Landings::default();
    for z in map.zones.iter().filter(|z| node(z)) {
        known.add(z.at);
    }
    let cap = ZONES_MAX.saturating_sub(map.zones.len());
    let occupied: Vec<_> = map
        .zones
        .iter()
        .filter(|z| z.opponent())
        .map(|z| z.at)
        .collect();
    let mut added = vec![];
    for i in walk.reached() {
        if added.len() >= cap {
            break;
        }
        let n = &walk.nodes[i];
        if n.triangle == NONE || n.roof - n.y < 480.0 {
            continue;
        }
        let mut edge = false;
        let mut leads = vec![];
        for &(x, z) in &WAYS[..4] {
            let mut beside = walk.in_column(n.x as i32 + x, n.z as i32 + z);
            if beside
                .clone()
                .any(|j| (walk.nodes[j].y - n.y).abs() <= STEP)
            {
                continue;
            }
            edge = true;
            if let Some(j) = beside.find(|&j| {
                let other = &walk.nodes[j];
                other.cost.is_finite() && (STEP..=768.0).contains(&(other.y - n.y))
            }) {
                leads.push((j, false));
            }
        }
        if !edge {
            continue;
        }
        leads.extend(
            walk.leaps(i, LEAP)
                .filter(|&j| walk.nodes[j].cost.is_finite() && flat(walk.at(i), walk.at(j)) > STEP)
                .map(|j| (j, true)),
        );
        for (j, gap) in leads {
            if known.near(raised(walk.at(i), HEIGHT)) && known.near(raised(walk.at(j), HEIGHT)) {
                continue;
            }
            if let Some(ends) = pair(&routes, &field, i, j, gap) {
                let new: Vec<_> = ends.into_iter().filter(|p| !known.near(*p)).collect();
                if overlap(ends[0], ends[1])
                    || new.iter().any(|p| {
                        known.around(*p).any(|q| overlap(*p, q))
                            || occupied
                                .iter()
                                .any(|q| flat(*q, *p) < 128.0 && (q[1] - p[1]).abs() < 192.0)
                    })
                {
                    continue;
                }
                if new.len() + added.len() > cap
                    || new.iter().any(|p| known.count(*p) + new.len() > LIMIT)
                {
                    continue;
                }
                for p in new {
                    known.add(p);
                    added.push(json!({"kind":"jumpnode","at":raised(p,-HEIGHT),"lift":96}));
                }
            }
        }
    }
    Ok(added)
}
