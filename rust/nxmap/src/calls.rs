use crate::check::{Report, label, pickup};
use crate::field::{Field, placed_box, turned};
use crate::map::{Map, Signal, Vec3, Zone};
use crate::vector::{add, sub};
use crate::walk::{EYE, RADIUS, STAND, Walk};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

fn counter(z: &Zone) -> bool {
    matches!(z.kind.as_str(), "toastcounter" | "trigcounter")
}

fn relay(z: &Zone) -> bool {
    counter(z) || z.kind == "timed_trig"
}

fn distance(map: &Map, walk: &Walk, z: &Zone) -> f32 {
    if relay(z) {
        return 0.0;
    }
    if matches!(z.kind.as_str(), "xgen" | "wgen") {
        return crate::progress::generator_cost(walk, z.at);
    }
    if z.spec == "zone" || z.kind.starts_with("switch_") || z.kind == "numpad" {
        return walk.cost_to(z);
    }
    if z.is("mover", "glass")
        && let Some(mover) = map.mover(&z.name)
    {
        let (lo, hi) = placed_box(&mover.mesh, z.at, z.turn);
        return walk.shooting_distance([0, 1, 2].map(|i| f32::midpoint(lo[i], hi[i])));
    }
    if z.spec == "mover"
        && let Some(near) = walk.near_mover(map, z)
    {
        return near
            .into_iter()
            .map(|i| walk.nodes[i].cost)
            .fold(f32::INFINITY, f32::min);
    }
    let here = walk
        .under(z.at, 64.0)
        .map_or(f32::INFINITY, |i| walk.nodes[i].cost);
    if here.is_finite() || pickup(&z.kind) {
        return here;
    }
    walk.shooting_distance(add(z.at, [0.0, 80.0, 0.0]))
}

#[derive(Default)]
pub(crate) struct Calls {
    pub sent: BTreeMap<Signal, f32>,
    pub fired: Vec<usize>,
}

impl Calls {
    pub fn trace(map: &Map, walk: &Walk, bit: i64, shut: &BTreeSet<usize>) -> Self {
        let mut out = Self::default();
        let mut inputs: BTreeMap<i64, usize> = BTreeMap::new();
        let mut foes: BTreeMap<i64, usize> = BTreeMap::new();
        let mut waiting: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
        let mut queue = BinaryHeap::new();
        let mut costs = vec![f32::INFINITY; map.zones.len()];
        let mut need = vec![0; map.zones.len()];
        let mut active = vec![false; map.zones.len()];
        let senders = map
            .zones
            .iter()
            .enumerate()
            .filter(|(_, z)| z.sends != 0 && z.present(bit));
        for (_, z) in senders.clone() {
            *inputs.entry(z.sends).or_default() += 1;
            if z.opponent() {
                *foes.entry(z.sends).or_default() += 1;
            }
        }
        for (i, z) in senders {
            if shut.contains(&i) || (z.kind.starts_with("beast_") && !z.opponent()) {
                continue;
            }
            let cost = distance(map, walk, z);
            if !cost.is_finite() {
                continue;
            }
            costs[i] = cost;
            let listens = z.waiting_enemy()
                || relay(z)
                || z.spec == "zone"
                || z.kind.starts_with("switch_")
                || z.kind == "numpad";
            if listens && z.tag != 0 {
                waiting.entry(z.tag).or_default().push(i);
                need[i] = if counter(z) {
                    let all = if z.kind == "toastcounter" {
                        &foes
                    } else {
                        &inputs
                    };
                    z.needed(all.get(&z.tag).copied().unwrap_or_default())
                } else {
                    1
                };
            } else if !z.waiting_enemy() && (!relay(z) || z.name.is_empty()) {
                queue.push(Reverse((cost.to_bits(), i)));
            }
        }
        while let Some(Reverse((bits, i))) = queue.pop() {
            if active[i] {
                continue;
            }
            active[i] = true;
            let source = &map.zones[i];
            let sent = source.signal();
            let again = source.repeats()
                && walk
                    .outside(source)
                    .into_iter()
                    .any(|n| walk.nodes[n].cost.is_finite());
            let cost = f32::from_bits(bits);
            out.fired.push(i);
            out.sent.entry(sent).or_insert(cost);
            if let Some(all) = waiting.get(&sent.tag) {
                for &j in all {
                    let receiver = &map.zones[j];
                    if i != j && need[j] > 0 && receiver.accepts(sent) {
                        need[j] = if again && receiver.kind == "trigcounter" {
                            0
                        } else {
                            need[j] - 1
                        };
                        if need[j] == 0 {
                            queue.push(Reverse((cost.max(costs[j]).to_bits(), j)));
                        }
                    }
                }
            }
        }
        out
    }

    pub fn received(&self, z: &Zone) -> f32 {
        z.inputs()
            .filter_map(|s| self.sent.get(&s).copied())
            .fold(f32::INFINITY, f32::min)
    }

    pub fn cost(&self, z: &Zone) -> f32 {
        if !z.waiting_enemy() || z.tag == 1900 {
            return 0.0;
        }
        self.received(z)
    }
}

fn spot(z: &Zone, enemy: Vec3) -> Vec3 {
    if z.spec == "zone" {
        return [0, 1, 2].map(|i| enemy[i].max(z.min[i]).min(z.max[i]));
    }
    if z.kind.starts_with("switch_") {
        return add(z.at, turned(z.turn, [0.0, 0.0, -96.0]));
    }
    z.at
}

fn wall(walk: &Walk, field: &Field, at: Vec3) -> bool {
    let mid = add(at, [0.0, 72.0, 0.0]);
    walk.under(at, RADIUS).is_none()
        || field.free(at, [0.0, 1.0, 0.0], STAND - 4.0) < STAND - 4.0
        || [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]].iter().any(|&way| {
            field.free(mid, way, RADIUS) < RADIUS
                || field.free(mid, way.map(|v| -v), RADIUS) < RADIUS
        })
}

pub fn check(map: &Map, walk: &Walk, fired: &[i64], report: &mut Report) {
    if !map.zones.iter().any(Zone::waiting_enemy) {
        return;
    }
    let mut calls: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
    for (i, z) in map.zones.iter().enumerate().filter(|(_, z)| z.sends != 0) {
        calls.entry(z.sends).or_default().push(i);
    }
    let field = Field::sealed(map);
    for (i, z) in map
        .zones
        .iter()
        .enumerate()
        .filter(|(_, z)| z.waiting_enemy() && z.tag != 1900)
    {
        let name = label(z);
        let senders = calls
            .get(&z.tag)
            .into_iter()
            .flatten()
            .copied()
            .filter(|&j| i != j && z.accepts(map.zones[j].signal()));
        let present = z.skill & 191;
        let reached = senders.clone().fold(0, |mask, j| mask | fired[j]);
        if present == 0 {
            report.warning(
                "enemy-skill",
                format!(
                    "{name} has no playable difficulty. Choose a difficulty or change how it starts"
                ),
                z,
            );
        }
        if let Some(first) = senders.clone().next() {
            let missing = present & !reached;
            if missing != 0 {
                let caller = label(&map.zones[first]);
                let names = crate::measure::DIFFICULTIES
                    .into_iter()
                    .filter(|&(_, bit)| bit & missing != 0)
                    .map(|(name, _)| name.replace('_', " "))
                    .collect::<Vec<_>>()
                    .join(", ");
                report.warning(
                    "enemy-unreached",
                    format!("the player cannot reach anything that calls {name} on {names}. Check the locks on the way to {caller}"),
                    z,
                );
            }
        } else {
            report.warning(
                "enemy-uncalled",
                format!("{name} waits but nobody calls it"),
                z,
            );
        }
        if !z.hidden_enemy() {
            continue;
        }
        if wall(walk, &field, z.at) {
            report.warning(
                "enemy-wall",
                format!("{name} has no room to appear. Move it clear of the wall or ceiling"),
                z,
            );
        }
        let mut seen = BTreeSet::new();
        let mut rest = vec![(z, present)];
        let mut closest = None;
        while let Some((receiver, mask)) = rest.pop() {
            let tag = receiver.tag;
            if !seen.insert((tag, mask)) {
                continue;
            }
            for &j in calls.get(&tag).into_iter().flatten() {
                let by = &map.zones[j];
                if fired[j] & mask == 0 || j == i || !receiver.accepts(by.signal()) {
                    continue;
                }
                if relay(by) {
                    rest.push((by, mask & fired[j]));
                    continue;
                }
                let at = spot(by, z.at);
                let d = sub(z.at, at);
                let far = d[0].hypot(d[2]);
                if far > 200.0 || d[1].abs() >= STAND {
                    continue;
                }
                let eye = if by.spec == "mover" || by.kind.starts_with("switch_") {
                    at
                } else {
                    let floor = walk.under(at, RADIUS).map_or(at[1], |n| walk.nodes[n].y);
                    [at[0], floor + EYE, at[2]]
                };
                let body = add(z.at, [0.0, 80.0, 0.0]);
                let sight = if by.spec == "mover" {
                    &walk.field
                } else {
                    &field
                };
                if closest.is_none_or(|(n, _)| far < n) && sight.ray(eye, body).is_none() {
                    closest = Some((far, by));
                }
            }
        }
        if let Some((far, by)) = closest {
            let who = label(by);
            if far < RADIUS * 2.0
                && (by.spec == "zone" || pickup(&by.kind) || by.kind.starts_with("switch_"))
            {
                report.warning(
                    "enemy-overlap",
                    format!("{name} may appear inside the player at {who}"),
                    z,
                );
            } else {
                report.warning(
                    "enemy-close",
                    format!("{name} may appear in full view only {far:.0} units from {who}"),
                    z,
                );
            }
        }
    }
}
