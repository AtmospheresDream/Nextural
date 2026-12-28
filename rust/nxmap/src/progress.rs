use crate::calls::Calls;
use crate::check::{Report, Spot, Weight, label, pickup};
use crate::field::placed_box;
use crate::map::{Map, Vec3, Zone};
use crate::measure::{AMMUNITION, BOX, DIFFICULTIES, enemy_health};
use crate::walk::{CELL, EYE, JUMP, LEAP, RADIUS, Rule, SPRINT, STEP, USE, Walk, reach};
use std::collections::{BTreeMap, BTreeSet};

pub const KEYS: [(&str, &str, &str); 3] = [
    ("keydoor_red", "item_redkey", "red"),
    ("keydoor_green", "item_greenkey", "green"),
    ("keydoor_blue", "item_bluekey", "blue"),
];
const GROUND: usize = 64;
const ARENA: f32 = 1_024.0;
const FIGHT: f32 = 400.0;
const SCARCE: f32 = 0.7;
const RANGE: f32 = 1_024.0;

pub enum Need {
    Key(usize),
    Tag(i64),
    Power,
    Never,
}

pub fn need(zone: &Zone) -> Option<Need> {
    if zone.spec != "mover" {
        return None;
    }
    let kind = zone.kind.as_str();
    if let Some(color) = KEYS.iter().position(|k| k.0 == kind) {
        return Some(Need::Key(color));
    }
    let waits = match kind {
        "energydoor" if zone.number("exarg") == 1.0 => false,
        "energydoor" if zone.tag == 0 => return Some(Need::Power),
        "energydoor" => true,
        "destpathvator_trig" => true,
        "keepdoor" if zone.tag != 0 => return Some(Need::Never),
        "vator" => false,
        _ => zone.tag != 0 && kind.contains("vator"),
    };
    waits.then_some(Need::Tag(zone.tag))
}

#[derive(Default)]
struct State {
    keys: [bool; 3],
    calls: Calls,
    mask: i64,
    shut: BTreeSet<usize>,
    power_cut: bool,
    pressed: BTreeSet<String>,
    done: bool,
}

fn difficulties(map: &Map) -> Vec<i64> {
    let mut masks = vec![191];
    for z in map.zones.iter().filter(|z| z.thing()) {
        for i in 0..masks.len() {
            let here = masks[i] & z.skill;
            if here != 0 && here != masks[i] {
                masks[i] &= !here;
                masks.push(here);
            }
        }
    }
    masks
}

pub fn linked_switch(zone: &Zone, field: &str) -> bool {
    !field.is_empty() && zone.kind.starts_with("switch_") && zone.link == field
}

pub fn has_switch(map: &Map, zone: &Zone) -> bool {
    zone.kind == "energydoor" && map.zones.iter().any(|z| linked_switch(z, &zone.name))
}

fn beside_mover(map: &Map, walk: &Walk, zone: &Zone) -> bool {
    walk.near_mover(map, zone)
        .is_some_and(|near| near.into_iter().any(|i| walk.nodes[i].cost.is_finite()))
}

pub(crate) fn generator_cost(walk: &Walk, at: Vec3) -> f32 {
    let near = walk.near(at.map(|v| v - RANGE), at.map(|v| v + RANGE));
    near.into_iter()
        .map(|i| walk.nodes[i].cost)
        .fold(f32::INFINITY, f32::min)
}

impl State {
    fn explore(
        map: &Map,
        walk: &mut Walk,
        start: usize,
        leap: f32,
        given: &BTreeSet<usize>,
    ) -> Self {
        Self::each(map, walk, start, leap, given, |_, _| {})
    }

    fn each(
        map: &Map,
        walk: &mut Walk,
        start: usize,
        leap: f32,
        given: &BTreeSet<usize>,
        mut visit: impl FnMut(&Walk, &State),
    ) -> Self {
        let mut best: Option<Self> = None;
        let mut restore = false;
        for mask in difficulties(map) {
            let state = Self::on(map, walk, start, leap, given, mask);
            visit(walk, &state);
            let score = |s: &State| (s.done, std::cmp::Reverse(s.shut.len()), s.calls.fired.len());
            restore = best.as_ref().is_some_and(|b| score(b) > score(&state));
            if !restore {
                best = Some(state);
            }
        }
        let best = best.unwrap_or_default();
        if restore {
            walk.explore(map, start, &best.rule(map, leap));
        }
        best
    }

    fn on(
        map: &Map,
        walk: &mut Walk,
        start: usize,
        leap: f32,
        given: &BTreeSet<usize>,
        mask: i64,
    ) -> Self {
        let mut state = Self {
            mask,
            ..Self::default()
        };
        let mut before = None;
        loop {
            state.shut = {
                let closed = |zone: &Zone| match need(zone) {
                    None => false,
                    Some(Need::Key(color)) => !state.keys[color],
                    Some(Need::Tag(_)) => {
                        !(state.calls.received(zone).is_finite()
                            || zone.kind == "energydoor" && state.pressed.contains(&zone.name))
                    }
                    Some(Need::Never) => true,
                    Some(Need::Power) => !state.power_cut && !state.pressed.contains(&zone.name),
                };
                let zones = map.zones.iter().enumerate();
                zones
                    .filter(|(i, z)| !given.contains(i) && closed(z))
                    .map(|(i, _)| i)
                    .collect()
            };
            let rule = state.rule(map, leap);
            if before.as_ref() == Some(&rule) {
                break;
            }
            walk.explore(map, start, &rule);
            before = Some(rule);
            state.gather(map, walk);
        }
        state.done = finished(map, walk, &state);
        state
    }

    fn rule(&self, map: &Map, leap: f32) -> Rule {
        let zones = map.zones.iter().enumerate();
        let called = zones.filter(|(_, z)| z.kind == "vator" && self.calls.received(z).is_finite());
        let frames: BTreeSet<_> = self.shut.iter().map(|&i| &map.zones[i].name).collect();
        let mut shut = self.shut.clone();
        for (i, zone) in map.zones.iter().enumerate() {
            if zone.is("mover", "maskmover") && !zone.link.is_empty() && frames.contains(&zone.link)
            {
                shut.insert(i);
            }
        }
        Rule {
            leap,
            shut,
            called: Some(called.map(|(i, _)| i).collect()),
        }
    }

    fn gather(&mut self, map: &Map, walk: &Walk) {
        for zone in map
            .zones
            .iter()
            .filter(|z| z.thing() && z.present(self.mask))
        {
            if let Some(color) = KEYS.iter().position(|k| k.1 == zone.kind) {
                self.keys[color] |= walk.reaches(zone.at);
            }
            self.power_cut |= zone.kind == "xgen" && generator_cost(walk, zone.at).is_finite();
        }
        let mut calls = Calls::trace(map, walk, self.mask, &self.shut);
        for (s, cost) in std::mem::take(&mut self.calls.sent) {
            calls.sent.entry(s).or_insert(cost);
        }
        self.calls = calls;
        for zone in map
            .zones
            .iter()
            .filter(|z| !z.link.is_empty() && z.present(self.mask))
        {
            if zone.kind.starts_with("switch_")
                && (zone.tag == 0 || self.calls.received(zone).is_finite())
                && walk.cost_to(zone).is_finite()
            {
                self.pressed.insert(zone.link.clone());
            }
        }
    }
}

fn finished(map: &Map, walk: &Walk, state: &State) -> bool {
    map.exits().filter(|z| z.present(state.mask)).any(|exit| {
        let told = exit.tag == 0 || state.calls.received(exit).is_finite();
        match exit.kind.as_str() {
            "exitmap" => exit.tag != 0 && told,
            "exitzone" => walk.cost_to(exit).is_finite(),
            _ => told && walk.cost_to(exit).is_finite(),
        }
    })
}

pub fn first_fight(map: &Map, walk: &mut Walk, start: usize) -> f32 {
    let mut first = f32::INFINITY;
    State::each(map, walk, start, LEAP, &BTreeSet::new(), |walk, state| {
        for z in map
            .zones
            .iter()
            .filter(|z| z.opponent() && z.present(state.mask))
        {
            if let Some(i) = walk.under(z.at, 64.0) {
                first = first.min(walk.nodes[i].cost.max(state.calls.cost(z)));
            }
        }
    });
    first
}

pub fn finishes(map: &Map) -> bool {
    let mut walk = Walk::placed(map);
    walk.start.is_some_and(|start| {
        difficulties(map)
            .into_iter()
            .any(|mask| State::on(map, &mut walk, start, LEAP, &BTreeSet::new(), mask).done)
    })
}

pub fn progress(map: &Map, walk: &mut Walk, start: usize, report: &mut Report) {
    let gates: BTreeSet<usize> = {
        let zones = map.zones.iter().enumerate();
        zones
            .filter(|(_, z)| need(z).is_some())
            .map(|(i, _)| i)
            .collect()
    };
    let mut reachable = [0; 3];
    let mut power = false;
    let open = State::each(map, walk, start, LEAP, &gates, |_, state| {
        for (mask, found) in reachable.iter_mut().zip(state.keys) {
            if found {
                *mask |= state.mask;
            }
        }
        power |= state.power_cut;
    });
    let ridden = walk.ridden.clone();
    jumps(map, walk, start, &gates, &open, report);
    let unsure: BTreeSet<usize> = {
        let doors = gates.iter().copied();
        let placed = |item: &str| {
            let skills = map
                .zones
                .iter()
                .filter(|z| z.thing() && z.kind == item)
                .fold(0, |mask, z| mask | z.skill);
            DIFFICULTIES.iter().all(|(_, bit)| skills & bit != 0)
        };
        let lost = |i: usize| match need(&map.zones[i]) {
            Some(Need::Key(color)) => reachable[color] == 0 && placed(KEYS[color].1),
            Some(Need::Power) => !power && placed("xgen"),
            _ => false,
        };
        doors.filter(|&i| lost(i)).collect()
    };
    let fed = |&&i: &&usize| matches!(need(&map.zones[i]), Some(Need::Power));
    if let Some(&field) = unsure.iter().find(fed) {
        report.warning(
            "key-unreached",
            format!(
                "the check finds no way to the generator (xgen) that feeds {}",
                label(&map.zones[field])
            ),
            &map.zones[field],
        );
    }
    let mut fired = vec![0; map.zones.len()];
    let mut record = |_: &Walk, state: &State| {
        for &i in &state.calls.fired {
            fired[i] |= state.mask;
        }
    };
    if !unsure.is_empty() && map.zones.iter().any(Zone::waiting_enemy) {
        State::each(map, walk, start, LEAP, &BTreeSet::new(), &mut record);
    }
    let mut worst: Option<Shortage<'_>> = None;
    let mut locked = reachable;
    let state = State::each(map, walk, start, LEAP, &unsure, |walk, state| {
        if unsure.is_empty() {
            record(walk, state);
        }
        for (mask, found) in locked.iter_mut().zip(state.keys) {
            if found {
                *mask &= !state.mask;
            }
        }
        if let Some(short) = shortage(map, walk, state)
            && worst.is_none_or(|w| short.0 < w.0)
        {
            worst = Some(short);
        }
    });
    crate::calls::check(map, walk, &fired, report);
    if let Some((_, damage, health, name, zone)) = worst {
        report.warning(
            "ammo-short",
            format!(
                "up to {} the enemies have {health:.0} health on {name}, and what the player finds by then does {damage:.0} damage if every shot hits; the game's own levels give about 1.5 times the health",
                label(zone)
            ),
            zone,
        );
    }
    lifts(map, walk, &state, &ridden, report);
    let stuck = open.done && !state.done;
    let weight = if stuck {
        Weight::Error
    } else {
        Weight::Warning
    };
    if stuck {
        exits(map, walk, start, &state, &unsure, report);
        walk.explore(map, start, &state.rule(map, LEAP));
    }
    trips(map, walk, start, &state, report);
    for (color, (door, item, name)) in KEYS.iter().enumerate() {
        let doors: BTreeSet<usize> = {
            let zones = map.zones.iter().enumerate();
            let same = zones.filter(|(_, z)| z.spec == "mover" && z.kind == *door);
            same.map(|(i, _)| i).collect()
        };
        let Some(&first) = doors.first() else {
            continue;
        };
        let door = label(&map.zones[first]);
        let mut keys = map.zones.iter().filter(|z| z.thing() && z.kind == *item);
        let Some(key) = keys.next() else {
            report.add(
                weight,
                "key-missing",
                format!("{door} needs the {name} key, and the level has none"),
                &map.zones[first],
            );
            continue;
        };
        if reachable[color] == 0 {
            report.warning(
                "key-unreached",
                format!("the check finds no way to the {name} key for {door}"),
                key,
            );
        }
        if locked[color] == 0 {
            continue;
        }
        let key = std::iter::once(key)
            .chain(keys)
            .find(|z| z.present(locked[color]))
            .unwrap_or(key);
        let mut own = false;
        State::each(map, walk, start, LEAP, &doors, |_, state| {
            own |= state.mask & locked[color] != 0 && state.keys[color];
        });
        report.add(
            weight,
            "key-locked",
            if own {
                format!("the {name} key lies behind the door it opens, {door}")
            } else {
                format!("the {name} key for {door} lies behind something that stays closed")
            },
            key,
        );
    }
}

fn exits(
    map: &Map,
    walk: &mut Walk,
    start: usize,
    state: &State,
    unsure: &BTreeSet<usize>,
    report: &mut Report,
) {
    let mut found = Vec::new();
    for (i, zone) in state.shut.iter().map(|&i| (i, &map.zones[i])) {
        let mut bars = map
            .zones_of("mover")
            .filter(|z| z.kind == "maskmover" && !z.link.is_empty() && z.link == zone.name);
        if beside_mover(map, walk, zone) || bars.any(|z| beside_mover(map, walk, z)) {
            let why = match need(zone) {
                Some(Need::Key(color)) => format!("needs the {} key", KEYS[color].2),
                Some(Need::Never) => "never opens, because it has a tag".to_owned(),
                Some(Need::Power) => "has no tag, and the player reaches neither a generator (xgen) nor a switch linked to it".to_owned(),
                Some(Need::Tag(tag)) if has_switch(map, zone) => {
                    format!("needs tag {tag} or a linked switch the player can reach")
                }
                _ => format!("waits for tag {}", zone.tag),
            };
            found.push((zone, format!("{} {why}", label(zone)), i));
        }
    }
    let alone = found
        .iter()
        .position(|f| State::explore(map, walk, start, LEAP, &BTreeSet::from([f.2])).done);
    if let Some(one) = alone {
        found = vec![found.swap_remove(one)];
    }
    let names: Vec<&str> = found.iter().take(3).map(|f| f.1.as_str()).collect();
    let (weight, why) =
        if !unsure.is_empty() && !State::explore(map, walk, start, LEAP, &state.shut).done {
            (Weight::Warning, "the check finds no route to the exit")
        } else {
            (Weight::Error, "the player cannot finish")
        };
    report.add(
        weight,
        "exit-behind-lock",
        if names.is_empty() {
            format!("{why}: nothing the player can reach unlocks the exit")
        } else {
            format!("{why}: {}", names.join("; "))
        },
        found.first().map_or(Spot::from(None), |f| f.0.into()),
    );
}

struct Lift {
    low: (Vec3, Vec3),
    rise: f32,
}

fn lift(map: &Map, zone: &Zone) -> Option<Lift> {
    if zone.spec != "mover" || !zone.kind.contains("vator") {
        return None;
    }
    let low = placed_box(&map.mover(&zone.name)?.mesh, zone.at, zone.turn);
    let wide = (low.1[0] - low.0[0]).min(low.1[2] - low.0[2]);
    let frames = &map.mover_path(&zone.name)?.frames;
    let first = frames.first()?.at[1];
    let rise = frames.iter().map(|f| f.at[1] - first).fold(0.0, f32::max);
    (wide >= 4.0 * RADIUS && rise > STEP).then_some(Lift { low, rise })
}

fn lifts(map: &Map, walk: &Walk, state: &State, ridden: &BTreeSet<usize>, report: &mut Report) {
    for (i, zone) in map.zones.iter().enumerate() {
        if lift(map, zone).is_none() {
            continue;
        }
        let callers: Vec<&Zone> = map
            .zones
            .iter()
            .filter(|z| zone.tag != 0 && z.sends == zone.tag)
            .collect();
        if zone.kind == "vator"
            && !callers.is_empty()
            && !callers.iter().any(|z| zone.accepts(z.signal()))
        {
            report.warning(
                "lift-deaf",
                format!(
                    "{} hears only a switch, and tag {} comes from {}",
                    label(zone),
                    zone.tag,
                    label(callers[0])
                ),
                zone,
            );
        }
        if walk.ridden.contains(&i) || !ridden.contains(&i) {
            continue;
        }
        let why = match need(zone) {
            Some(Need::Tag(0)) => "it has no tag, and only a tag starts it".to_owned(),
            Some(Need::Tag(tag)) if !state.calls.received(zone).is_finite() => {
                if callers.is_empty() {
                    format!("nothing sends its tag {tag}")
                } else {
                    format!("the player cannot reach what sends its tag {tag}")
                }
            }
            _ => "the player cannot reach the place where it waits, and no switch he can reach calls it"
                .to_owned(),
        };
        report.warning(
            "lift-call",
            format!("{} cannot be called: {why}", label(zone)),
            zone,
        );
    }
}

fn trips(map: &Map, walk: &mut Walk, start: usize, state: &State, report: &mut Report) {
    let floors = |walk: &Walk, (min, max): (Vec3, Vec3)| {
        let low = [min[0] + CELL, max[1] - 8.0, min[2] + CELL];
        let high = [max[0] - CELL, max[1] + 8.0, max[2] - CELL];
        walk.near(low, high)
    };
    let raised = |(min, max): (Vec3, Vec3), by: f32| {
        let up = |v: Vec3| [v[0], v[1] + by, v[2]];
        (up(min), up(max))
    };
    let mut lost = Vec::new();
    for (i, zone) in map.zones.iter().enumerate() {
        if zone.kind != "destpathvator_trig" || state.shut.contains(&i) {
            continue;
        }
        let Some(Lift { low, rise }) = lift(map, zone).filter(|l| l.rise > JUMP) else {
            continue;
        };
        let mut senders = state.calls.fired.iter().map(|&i| &map.zones[i]);
        let aboard = senders.any(|z| {
            if !zone.accepts(z.signal()) {
                return false;
            }
            let near = |side: f32| {
                (0..3).all(|a| z.at[a] >= low.0[a] - side && z.at[a] <= low.1[a] + side)
            };
            match z.spec.as_str() {
                "zone" => {
                    let over = |a: usize| z.min[a] < low.1[a] && z.max[a] > low.0[a];
                    over(0) && over(2) && z.max[1] > low.1[1] && z.min[1] < low.1[1] + EYE
                }
                _ => !z.kind.starts_with("switch_") || near(USE + EYE),
            }
        });
        if !aboard {
            lost.push((i, raised(low, rise)));
        }
    }
    for (i, (min, max)) in lost {
        let rule = Rule {
            shut: state.shut.iter().copied().chain([i]).collect(),
            called: Some(BTreeSet::new()),
            ..Rule::default()
        };
        walk.explore(map, start, &rule);
        let beside = walk.near(
            [min[0] - 96.0, max[1] - STEP, min[2] - 96.0],
            [max[0] + 96.0, max[1] + STEP, max[2] + 96.0],
        );
        let above = floors(walk, (min, max));
        let ledge = beside.iter().filter(|i| !above.contains(i));
        let costs: Vec<f32> = ledge.map(|&i| walk.nodes[i].cost).collect();
        if !costs.is_empty() && costs.iter().all(|c| c.is_infinite()) {
            let zone = &map.zones[i];
            report.warning(
                "lift-gone",
                format!(
                    "{} moves once, and what sends its tag {} is out of reach from it: it leaves without the player",
                    label(zone),
                    zone.tag
                ),
                zone,
            );
        }
    }
}

fn jumps(
    map: &Map,
    walk: &mut Walk,
    start: usize,
    gates: &BTreeSet<usize>,
    open: &State,
    report: &mut Report,
) {
    let mut found: Vec<(f32, Vec3, BTreeSet<usize>, f32)> = Vec::new();
    let reached: Vec<usize> = walk.reached().collect();
    for i in reached {
        for (land, gap) in walk.beyond(i) {
            let rise = walk.nodes[land].y - walk.nodes[i].y;
            if walk.nodes[land].cost.is_finite() || gap <= reach(LEAP, rise) - CELL {
                continue;
            }
            let at = walk.at(i);
            if let Some(known) = found.iter_mut().find(|f| f.2.contains(&land)) {
                if gap - reach(LEAP, rise) < known.0 - reach(LEAP, known.3) {
                    (known.0, known.1, known.3) = (gap, at, rise);
                }
                continue;
            }
            let ground = walk.patch(land, 1 << 14);
            if ground.len() >= GROUND {
                found.push((gap, at, ground, rise));
            }
        }
    }
    for (gap, at, ground, rise) in &found {
        let there = map
            .zones
            .iter()
            .filter(|z| {
                let kind = z.kind.as_str();
                if pickup(kind) {
                    return !walk.reaches(z.at);
                }
                let mut told = ["switch_", "exit", "secret"].iter();
                told.any(|k| kind.starts_with(k)) && walk.cost_to(z).is_infinite()
            })
            .find(|z| {
                walk.under(z.at, 96.0)
                    .is_some_and(|node| ground.contains(&node))
            });
        let to = match there {
            Some(zone) => format!(" to {}", label(zone)),
            None if open.done => continue,
            None => String::new(),
        };
        let up = if *rise > 1.0 {
            format!(" and {rise:.0} up")
        } else {
            String::new()
        };
        let (walked, run) = (reach(LEAP, *rise), reach(SPRINT, *rise));
        let how = if *gap <= run {
            format!(
                "only a sprint makes the jump of {gap:.0}{up} from here{to}; a walk covers about {walked:.0}"
            )
        } else {
            format!(
                "the jump of {gap:.0}{up} from here{to} is too far; a sprint covers about {run:.0}, a walk {walked:.0}"
            )
        };
        report.warning("jump-far", how, Some(*at));
    }
    let sprints = found.iter().any(|f| f.0 <= reach(SPRINT, f.3));
    if !open.done && sprints && State::explore(map, walk, start, SPRINT, gates).done {
        report.sprint = true;
    }
}

type Shortage<'a> = (f32, f32, f32, &'static str, &'a Zone);

fn shortage<'a>(map: &'a Map, walk: &Walk, state: &State) -> Option<Shortage<'a>> {
    let placed: Vec<(f32, &Zone)> = map
        .zones
        .iter()
        .filter(|z| z.thing() && (z.opponent() || pickup(&z.kind)))
        .filter_map(|z| {
            let node = walk.under(z.at, 64.0)?;
            Some((walk.nodes[node].cost, z)).filter(|p| p.0.is_finite())
        })
        .collect();
    let mut worst: Option<Shortage<'_>> = None;
    let (name, bit) = DIFFICULTIES
        .into_iter()
        .find(|&(_, bit)| bit & state.mask != 0)?;
    let calls = &state.calls;
    let here = |z: &Zone| z.skill & bit != 0;
    let mut foes: Vec<(f32, f32, &Zone)> = placed
        .iter()
        .filter(|(_, z)| here(z))
        .filter_map(|&(cost, z)| Some((cost.max(calls.cost(z)), enemy_health(&z.kind)?, z)))
        .filter(|(cost, _, _)| cost.is_finite())
        .collect();
    foes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut health = 0.0;
    for &(cost, much, zone) in &foes {
        health += much;
        if health < FIGHT {
            continue;
        }
        let near = placed.iter().filter(|(c, z)| here(z) && *c <= cost + ARENA);
        let damage = firepower(near.map(|(_, z)| z.kind.as_str()));
        let short = damage / health;
        if short < SCARCE && worst.is_none_or(|w| short < w.0) {
            worst = Some((short, damage, health, name, zone));
        }
    }
    worst
}

fn firepower<'a>(kinds: impl Iterator<Item = &'a str>) -> f32 {
    let mut owned: BTreeSet<&str> = BTreeSet::from(["mines"]);
    let mut rounds: BTreeMap<&str, f32> = BTreeMap::new();
    for kind in kinds {
        if let Some(&(_, name, n, each)) = AMMUNITION.iter().find(|r| r.0 == kind) {
            *rounds.entry(name).or_default() += n * each;
            if kind.starts_with("gun_") {
                owned.insert(name);
            }
        }
        if kind == "ammo_box" {
            for (name, n, each) in BOX {
                *rounds.entry(name).or_default() += n * each;
            }
        }
    }
    let usable = rounds.iter().filter(|(name, _)| owned.contains(*name));
    usable.fold(0.0, |sum, (_, damage)| sum + damage)
}
