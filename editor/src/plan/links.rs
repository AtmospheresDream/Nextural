use super::near;
use super::rows::{self, note, set_note, word};
use super::size::Limits;
use super::{fields, kinds};
use nxmap::Place;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const TAKEN: [i64; 4] = [1_900, 1_901, 17_000, nxmap::UNHEARD];
const RELAY: &str = "relay";
const COUNT: &str = "all";
const CUSTOM: &str = "Something in the row For the game (tag or dtag) holds this connection. Take it out there first.";
pub const SIGN: &str = "sign";
const BREAKS: [&str; 5] = ["glass", "deco", "decorock", "explowall", "maskdeco"];
const CRATES: [&str; 9] = [
    "crate",
    "hardcrate",
    "emptycrate",
    "trashcrate",
    "explocrate",
    "explobarrel",
    "firebarrel",
    "oil",
    "trashbag",
];
const PICKS: [&str; 7] = [
    "gun_", "ammo_", "food_", "armor", "item_", "powerup_", "candy",
];
const OPENERS: [&str; 5] = [
    "closedoor",
    "fastdoor",
    "keepdoor",
    "usedoor",
    "usedoorstay",
];
const HEARS: [&str; 9] = [
    "trigsound",
    "setbgm",
    "trigexplo",
    "trigquake",
    "timed_trig",
    "toastcounter",
    "trigcounter",
    "hollowgen",
    "exitmap",
];
const BOXES: [&str; 5] = ["trig", "trig_multi", "antilight", "makething", "alertmonst"];

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum When {
    Dies,
    Used,
    Taken,
    Enters,
    EachTime,
    Breaks,
    Opens,
    TimeUp,
    AllDone,
    Goes,
}

impl When {
    pub fn title(self) -> &'static str {
        match self {
            When::Dies => "When it dies",
            When::Used => "When it is used",
            When::Taken => "When it is taken",
            When::Enters => "When the player enters",
            When::EachTime => "Each time one enters",
            When::Breaks => "When it breaks",
            When::Opens => "When it opens",
            When::TimeUp => "When the time is up",
            When::AllDone => "When all are done",
            When::Goes => "Where it goes",
        }
    }
}

pub fn when(place: &Place, row: &Value) -> Option<When> {
    let kind = word(row, "kind");
    let starts = |all: &[&str]| all.iter().any(|w| kind.starts_with(w));
    match place.list {
        "actors" => match kind {
            "timed_trig" => Some(When::TimeUp),
            "toastcounter" | "trigcounter" => Some(When::AllDone),
            "xgen" | "wgen" => Some(When::Breaks),
            _ if starts(&["beast_"]) => Some(When::Dies),
            _ if starts(&["switch_", "numpad"]) => Some(When::Used),
            _ if starts(&PICKS) => Some(When::Taken),
            _ if CRATES.contains(&kind) => Some(When::Breaks),
            _ => None,
        },
        "triggers" => match kind {
            "trig" => Some(When::Enters),
            "trig_multi" => Some(When::EachTime),
            "telezone" => Some(When::Goes),
            _ => None,
        },
        "windows" if word(row, "glass") != "none" => Some(When::Breaks),
        "doors" if kind.is_empty() => Some(When::Opens),
        "doors" | "movers" if OPENERS.contains(&kind) || kind.starts_with("keydoor_") => {
            Some(When::Opens)
        }
        "movers" => match kind {
            "teleport" => Some(When::Goes),
            _ if BREAKS.contains(&kind) => Some(When::Breaks),
            _ => None,
        },
        _ => None,
    }
}

pub fn hears(place: &Place, row: &Value) -> Result<(), &'static str> {
    let kind = word(row, "kind");
    let always = "It runs all the time. Choose Once, by signal, under Runs first.";
    match place.list {
        "doors" => match kind {
            "" | "destpathvator_trig" | "energydoor" => Ok(()),
            _ if OPENERS.contains(&kind) => Ok(()),
            _ if kind.starts_with("keydoor_") => Err("This door opens with a key."),
            _ => Err("A door that swings opens by hand. Give it another kind first."),
        },
        "movers" => match kind {
            "destpathvator_trig" | "vator" | "energydoor" | "vator_backforth" => Ok(()),
            _ if row.get("path").is_some() => Err(always),
            _ => Err("This piece does nothing when it is set off."),
        },
        "actors" => {
            if HEARS.contains(&kind) || kind.starts_with("switch_") || kind.starts_with("beast_") {
                Ok(())
            } else {
                Err("This does nothing when it is set off.")
            }
        }
        "triggers" => match kind {
            "zone" => Err("Only a teleport leads to an arrival box."),
            _ if BOXES.contains(&kind) => Ok(()),
            _ => Err("This box does nothing when it is set off."),
        },
        "exit" if word(row, "kind") == "zone" => Err("An exit box cannot be locked. Use a button."),
        "exit" => Ok(()),
        "rooms" => Err("A room does nothing when it is set off. Click a door or a thing."),
        _ => Err("This does nothing when it is set off."),
    }
}

pub fn verb(place: &Place, row: &Value) -> &'static str {
    let kind = word(row, "kind");
    match place.list {
        "doors" if kind == "energydoor" => "Switches",
        "doors" => "Opens",
        "exit" if kind == "tag" => "Ends",
        "exit" => "Unlocks",
        "movers" => match kind {
            "vator" => "Calls",
            "energydoor" => "Switches",
            _ => "Moves",
        },
        "triggers" => match kind {
            "zone" => "Goes to",
            "antilight" => "Lights",
            "makething" => "Gives",
            _ => "Wakes",
        },
        _ => match kind {
            _ if kind.starts_with("beast_") && word(row, "wait") == "asleep" => "Wakes",
            _ if kind.starts_with("beast_") => "Reveals",
            "trigsound" | "setbgm" => "Plays",
            "timed_trig" => "Starts",
            "toastcounter" | "trigcounter" => "Counts for",
            _ if kind.starts_with("switch_") => "Unlocks",
            _ => "Sets off",
        },
    }
}

fn number(row: &Value, key: &str) -> Option<i64> {
    row.get(key).and_then(Value::as_i64).filter(|n| *n != 0)
}

fn custom(place: Place, row: &Value, out: bool) -> Option<&Value> {
    match place.list {
        "actors" | "movers" | "triggers" | "doors" => {
            row.get("set")?.get(if out { "dtag" } else { "tag" })
        }
        _ => None,
    }
}

fn endpoint(place: Place, row: &Value, out: bool) -> Option<i64> {
    let n = match place.list {
        "actors" | "movers" | "triggers" | "doors" => {
            if let Some(v) = custom(place, row, out) {
                let value = v.as_f64().or_else(|| v.as_str()?.trim().parse().ok())?;
                value.is_finite().then_some(value as i64)?
            } else {
                number(row, if out { "sends" } else { "tag" })?
            }
        }
        "windows" if out && word(row, "glass") != "none" => number(row, "sends")?,
        "exit" if !out && word(row, "kind") != "zone" => number(row, "tag")?,
        _ => return None,
    };
    (n != 0 && !(out && TAKEN.contains(&n))).then_some(n)
}

fn mark(row: &Value) -> &str {
    note(row, "link").and_then(Value::as_str).unwrap_or("")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Link {
    pub at: Place,
    pub all: Option<Place>,
}

struct Ends {
    senders: BTreeMap<i64, Vec<Place>>,
    hearers: BTreeMap<i64, Vec<Place>>,
}

impl Ends {
    fn read(plan: &Value) -> Ends {
        let mut out = Ends {
            senders: BTreeMap::new(),
            hearers: BTreeMap::new(),
        };
        for place in rows::places(plan) {
            let Some(row) = rows::row(plan, &place) else {
                continue;
            };
            if let Some(n) = endpoint(place, row, true) {
                out.senders.entry(n).or_default().push(place);
            }
            if let Some(n) = endpoint(place, row, false) {
                out.hearers.entry(n).or_default().push(place);
            }
        }
        out
    }

    fn follow(&self, plan: &Value, place: &Place, out: bool, counts: bool) -> Vec<Link> {
        let all = if out { &self.hearers } else { &self.senders };
        let mut found = vec![];
        let mut seen = BTreeSet::new();
        let mut rest = vec![(*place, None)];
        while let Some((from, by)) = rest.pop() {
            let Some(row) = rows::row(plan, &from) else {
                continue;
            };
            let n = endpoint(from, row, out);
            let next = n.and_then(|n| all.get(&n)).map_or(&[][..], Vec::as_slice);
            for at in next.iter().filter(|p| **p != from) {
                let mark = rows::row(plan, at).map_or("", |r| mark(r));
                let through = mark == RELAY || mark == COUNT && !counts;
                if !through {
                    let link = Link { at: *at, all: by };
                    if *at != *place && !found.contains(&link) {
                        found.push(link);
                    }
                } else if seen.insert(*at) {
                    rest.push((*at, if mark == COUNT { Some(*at) } else { by }));
                }
            }
        }
        found.sort_unstable();
        found
    }
}

fn shown(plan: &Value, mut links: Vec<Link>) -> Vec<Link> {
    links.retain(|l| rows::row(plan, &l.at).is_none_or(|r| mark(r) != SIGN));
    links
}

pub fn out(plan: &Value, place: &Place) -> Vec<Link> {
    shown(plan, Ends::read(plan).follow(plan, place, true, false))
}

pub fn into(plan: &Value, place: &Place) -> Vec<Link> {
    Ends::read(plan).follow(plan, place, false, false)
}

pub fn every(plan: &Value) -> Vec<(Place, Link)> {
    let ends = Ends::read(plan);
    let mut out = vec![];
    for place in ends.senders.values().flatten() {
        if rows::row(plan, place).is_some_and(|r| mark(r).is_empty()) {
            let links = shown(plan, ends.follow(plan, place, true, false));
            out.extend(links.into_iter().map(|l| (*place, l)));
        }
    }
    out
}

pub fn tagged(plan: &Value, n: i64) -> (BTreeSet<Place>, BTreeSet<Place>) {
    let ends = Ends::read(plan);
    let visible = |all: &BTreeMap<i64, Vec<Place>>, out| {
        let mut places = BTreeSet::new();
        for &p in all.get(&n).into_iter().flatten() {
            if rows::row(plan, &p).is_some_and(kinds::is_helper) {
                let through = ends.follow(plan, &p, out, false);
                places.extend(shown(plan, through).into_iter().map(|link| link.at));
            } else {
                places.insert(p);
            }
        }
        places
    };
    (visible(&ends.senders, false), visible(&ends.hearers, true))
}

pub fn waiting(row: &Value) -> bool {
    word(row, "kind").starts_with("beast_") && matches!(word(row, "wait"), "hidden" | "asleep")
}

pub fn waits(row: &Value) -> bool {
    waiting(row)
        || matches!(
            word(row, "kind"),
            "destpathvator_trig"
                | "trigsound"
                | "setbgm"
                | "trigexplo"
                | "trigquake"
                | "timed_trig"
                | "toastcounter"
                | "trigcounter"
                | "antilight"
                | "makething"
                | "alertmonst"
                | "zone"
                | "tag"
        )
}

pub fn is_told(row: &Value, told: &BTreeSet<i64>) -> bool {
    number(row, "tag").is_some_and(|n| told.contains(&n))
}

pub fn is_for_show(plan: &Value, door: &Place) -> bool {
    let Some(row) = rows::row(plan, door).filter(|_| door.list == "doors") else {
        return false;
    };
    let all = near::rooms(plan);
    let lists = plan.as_object().into_iter().flat_map(|p| p.values());
    let ways: Vec<&Value> = lists.filter_map(Value::as_array).flatten().collect();
    let holds = |(min, max): Limits, place: &Place| {
        let row = rows::row(plan, place)?;
        let at = rows::numbers::<3>(row.get("at")).or_else(|| {
            let ends = ["min", "max"].map(|k| rows::numbers::<3>(row.get(k)));
            let [Some(a), Some(b)] = ends else {
                return None;
            };
            Some([0, 1, 2].map(|i| f64::midpoint(a[i], b[i])))
        })?;
        Some((0..3).all(|i| at[i] >= min[i] && at[i] <= max[i]))
    };
    let is_niche = |name: &str| {
        let room = all.iter().find(|r| r.name == name)?;
        let to_it = |r: &&&Value| ["from", "to"].iter().any(|k| word(r, k) == name);
        let ends = ways.iter().filter(to_it).count() == 1;
        let single = near::joined(&all, room.limits).len() == 1;
        let mut things = rows::places(plan);
        things.retain(|p| !matches!(p.list, "rooms" | "lights"));
        let empty = !things.iter().any(|p| holds(room.limits, p) == Some(true));
        Some(ends && single && empty)
    };
    let ends = ["from", "to"].map(|k| word(row, k));
    let mut named = ends.into_iter().filter(|n| !n.is_empty());
    named.any(|name| is_niche(name) == Some(true))
}

pub fn alone(plan: &Value, told: &BTreeSet<i64>) -> Vec<Place> {
    let ends = Ends::read(plan);
    let mut all = rows::places(plan);
    all.retain(|place| {
        rows::row(plan, place).is_some_and(|row| {
            let by_game = number(row, "tag").is_some_and(|n| TAKEN.contains(&n));
            let own = mark(row).is_empty() && waits(row);
            let own = own && !by_game && !is_told(row, told) && !is_for_show(plan, place);
            own && ends.follow(plan, place, false, false).is_empty()
        })
    });
    all.sort_by_key(|p| p.list != "doors");
    all
}

pub fn free(plan: &Value, told: &BTreeSet<i64>) -> i64 {
    free_after(plan, told, 0)
}

pub(super) fn free_after(plan: &Value, told: &BTreeSet<i64>, highest: i64) -> i64 {
    let ends = Ends::read(plan);
    let used = |n: &i64| {
        TAKEN.contains(n)
            || told.contains(n)
            || ends.senders.contains_key(n)
            || ends.hearers.contains_key(n)
    };
    highest
        .checked_add(1)
        .filter(|tag| (1..=i64::from(i32::MAX)).contains(tag) && !used(tag))
        .unwrap_or_else(|| (1..).find(|n| !used(n)).unwrap_or(1))
}

type Edges = BTreeSet<(Place, Place)>;

struct Net<'a> {
    edges: Edges,
    lost: BTreeSet<Place>,
    told: &'a BTreeSet<i64>,
}

struct Class {
    members: Vec<Place>,
    links: BTreeSet<Place>,
    number: i64,
}

const OUTSIDE: &str = "outside";

fn classes(ends: &BTreeSet<Place>, edges: &Edges, out: bool) -> Vec<Class> {
    let mut all: BTreeMap<BTreeSet<Place>, Vec<Place>> = BTreeMap::new();
    for place in ends {
        let links: BTreeSet<Place> = edges
            .iter()
            .filter(|(a, b)| place == if out { a } else { b })
            .map(|(a, b)| if out { *b } else { *a })
            .collect();
        if !links.is_empty() {
            all.entry(links).or_default().push(*place);
        }
    }
    all.into_iter()
        .map(|(links, members)| Class {
            members,
            links,
            number: 0,
        })
        .collect()
}

fn direct(plan: &Value, from: &Place, to: &Place) -> bool {
    let kind = |p: &Place| rows::row(plan, p).map_or("", |r| word(r, "kind"));
    matches!(kind(to), "vator" | "toastcounter" | "trigcounter")
        || is_goal(kind(to))
        || rows::row(plan, from).and_then(|r| when(from, r)) == Some(When::Goes)
}

fn is_goal(kind: &str) -> bool {
    kind == "zone"
}

impl<'a> Net<'a> {
    fn read(plan: &Value, told: &'a BTreeSet<i64>) -> Net<'a> {
        let ends = Ends::read(plan);
        let mut edges = Edges::new();
        for place in ends.senders.values().flatten() {
            if rows::row(plan, place).is_some_and(|r| mark(r) != RELAY) {
                let links = ends.follow(plan, place, true, true);
                edges.extend(links.iter().map(|l| (*place, l.at)));
            }
        }
        for n in told {
            let Ok(index) = usize::try_from(*n) else {
                continue;
            };
            let from = Place::row(OUTSIDE, index);
            let mut rest: Vec<i64> = vec![*n];
            let mut seen = BTreeSet::new();
            while let Some(n) = rest.pop().filter(|n| seen.insert(*n)) {
                for at in ends.hearers.get(&n).into_iter().flatten() {
                    let Some(row) = rows::row(plan, at) else {
                        continue;
                    };
                    if mark(row) == RELAY {
                        rest.extend(endpoint(*at, row, true));
                    } else {
                        edges.insert((from, *at));
                    }
                }
            }
        }
        Net {
            edges,
            lost: BTreeSet::new(),
            told,
        }
    }

    fn part(&self, plan: &Value, from: &[Place], old: &Edges) -> BTreeSet<Place> {
        let mut all: BTreeSet<Place> = from.iter().copied().collect();
        let ends = Ends::read(plan);
        loop {
            let before = all.len();
            for (a, b) in self.edges.iter().chain(old) {
                if all.contains(a) || all.contains(b) {
                    all.extend([*a, *b]);
                }
            }
            for list in [&ends.senders, &ends.hearers] {
                for mates in list.values() {
                    if mates.iter().any(|p| all.contains(p)) {
                        let real =
                            |p: &&Place| rows::row(plan, p).is_some_and(|r| mark(r) != RELAY);
                        all.extend(mates.iter().filter(real));
                    }
                }
            }
            if all.len() == before {
                return all;
            }
        }
    }

    fn write(mut self, plan: &mut Value, from: &[Place], old: &Edges) -> Result<(), String> {
        let part = self.part(plan, from, old);
        let relays = Self::relays_of(plan, &part);
        self.edges
            .retain(|(a, b)| !self.lost.contains(a) && !self.lost.contains(b));
        let edges: Edges = self
            .edges
            .iter()
            .filter(|(a, _)| part.contains(a))
            .copied()
            .collect();
        let mut senders = classes(&part, &edges, true);
        let mut hearers = classes(&part, &edges, false);
        let meets = |a: &Class, b: &Class| a.links.contains(&b.members[0]);
        let pairs: Vec<(usize, usize)> = (0..senders.len())
            .flat_map(|i| (0..hearers.len()).map(move |j| (i, j)))
            .filter(|(i, j)| meets(&senders[*i], &hearers[*j]))
            .collect();
        let count = |f: &dyn Fn(&(usize, usize)) -> bool| pairs.iter().filter(|p| f(p)).count();
        let joined: Vec<(usize, usize)> = pairs
            .iter()
            .filter(|(i, j)| count(&|p| p.0 == *i) == 1 || count(&|p| p.1 == *j) == 1)
            .copied()
            .collect();
        for (i, j) in pairs.iter().filter(|p| !joined.contains(p)) {
            for a in &senders[*i].members {
                if let Some(b) = hearers[*j].members.iter().find(|b| direct(plan, a, b)) {
                    let words = [a, b].map(|p| super::title(plan, p));
                    return Err(format!(
                        "{} and {} are already connected with others in a way that does not leave room for this.",
                        words[0], words[1]
                    ));
                }
            }
        }
        for (i, _) in pairs.iter().filter(|p| !joined.contains(p)) {
            let goes = |a: &Place| rows::row(plan, a).and_then(|r| when(a, r)) == Some(When::Goes);
            if senders[*i].members.iter().any(goes) {
                return Err("A teleport leads to one arrival box and to nothing else.".into());
            }
        }
        self.numbers(plan, &part, &mut senders, &mut hearers, &joined);
        for (classes, out, key) in [(&senders, true, "sends"), (&hearers, false, "tag")] {
            for class in classes {
                for &place in &class.members {
                    if place.list == OUTSIDE && place.index != Some(class.number as usize) {
                        return Err(
                            "A script sends this signal, so it cannot be changed here.".into()
                        );
                    }
                    if let Some(row) = rows::row_mut(plan, &place) {
                        if endpoint(place, row, out) == Some(class.number) {
                            continue;
                        }
                        if custom(place, row, out).is_some() {
                            return Err(CUSTOM.into());
                        }
                        row[key] = json!(class.number);
                    }
                }
            }
        }
        self.quiet(plan, &part, &edges, old)?;
        let wanted: Vec<(i64, i64)> = pairs
            .iter()
            .filter(|p| !joined.contains(p))
            .map(|(i, j)| (senders[*i].number, hearers[*j].number))
            .collect();
        self.relays(plan, relays, wanted);
        Ok(())
    }

    fn numbers(
        &self,
        plan: &Value,
        part: &BTreeSet<Place>,
        senders: &mut [Class],
        hearers: &mut [Class],
        joined: &[(usize, usize)],
    ) {
        let ends = Ends::read(plan);
        let alone = |places: &Vec<Place>| {
            let mut own = places.iter().filter(|p| {
                !part.contains(p) && rows::row(plan, p).is_some_and(|r| mark(r) != RELAY)
            });
            own.next().is_some()
        };
        let mut used: BTreeSet<i64> = TAKEN.into();
        for (classes, out) in [(&*senders, true), (&*hearers, false)] {
            let assigned: BTreeSet<_> = classes.iter().flat_map(|c| &c.members).collect();
            for &place in part.iter().filter(|p| !assigned.contains(*p)) {
                if let Some(row) = rows::row(plan, &place)
                    && (custom(place, row, out).is_some() || !out && waiting(row))
                {
                    used.extend(endpoint(place, row, out));
                }
            }
        }
        for list in [&ends.senders, &ends.hearers] {
            used.extend(list.iter().filter(|(_, p)| alone(p)).map(|(n, _)| *n));
        }
        let mut groups: Vec<(Option<usize>, Option<usize>)> =
            joined.iter().map(|(i, j)| (Some(*i), Some(*j))).collect();
        let left: Vec<usize> = (0..senders.len())
            .filter(|i| !joined.iter().any(|p| p.0 == *i))
            .collect();
        groups.extend(left.into_iter().map(|i| (Some(i), None)));
        let left: Vec<usize> = (0..hearers.len())
            .filter(|j| !joined.iter().any(|p| p.1 == *j))
            .collect();
        groups.extend(left.into_iter().map(|j| (None, Some(j))));
        let mut wishes: Vec<(bool, usize, i64, usize)> = vec![];
        for (at, (i, j)) in groups.iter().enumerate() {
            let mut count: BTreeMap<i64, (bool, usize)> = BTreeMap::new();
            for (group, out) in [
                (i.map(|i| &senders[i]), true),
                (j.map(|j| &hearers[j]), false),
            ] {
                for &place in group.into_iter().flat_map(|c| &c.members) {
                    if place.list == OUTSIDE {
                        let n = place.index.unwrap_or(0) as i64;
                        count.entry(n).or_default().0 = true;
                    } else if let Some(row) = rows::row(plan, &place)
                        && let Some(n) = endpoint(place, row, out)
                    {
                        let wish = count.entry(n).or_default();
                        wish.0 |= custom(place, row, out).is_some();
                        wish.1 += 1;
                    }
                }
            }
            wishes.extend(count.into_iter().map(|(n, (fixed, k))| (fixed, k, n, at)));
        }
        wishes.sort_by_key(|(fixed, k, n, at)| (!fixed, std::cmp::Reverse(*k), *n, *at));
        let mut given: BTreeMap<usize, i64> = BTreeMap::new();
        for (_, _, n, at) in wishes {
            if !given.contains_key(&at) && !TAKEN.contains(&n) && used.insert(n) {
                given.insert(at, n);
            }
        }
        used.extend(self.told);
        for (at, (i, j)) in groups.iter().enumerate() {
            let n = given.get(&at).copied().unwrap_or_else(|| {
                let n = (1..).find(|n| !used.contains(n)).unwrap_or(1);
                used.insert(n);
                n
            });
            if let Some(i) = i {
                senders[*i].number = n;
            }
            if let Some(j) = j {
                hearers[*j].number = n;
            }
        }
    }

    fn quiet(
        &self,
        plan: &mut Value,
        part: &BTreeSet<Place>,
        edges: &Edges,
        old: &Edges,
    ) -> Result<(), String> {
        for place in part {
            let sends = edges.iter().any(|e| e.0 == *place);
            let heard = edges.iter().any(|e| e.1 == *place);
            let fresh = free(plan, self.told);
            let Some(row) = rows::row_mut(plan, place) else {
                continue;
            };
            let kind = word(row, "kind").to_owned();
            let keeps = matches!(kind.as_str(), "destpathvator_trig" | "energydoor" | "tag");
            let custom_send = custom(*place, row, true).is_some();
            let custom_tag = custom(*place, row, false).is_some();
            if !sends && custom_send && old.iter().any(|e| e.0 == *place)
                || !heard && custom_tag && old.iter().any(|e| e.1 == *place)
            {
                return Err(CUSTOM.into());
            }
            let orphan = waiting(row) && !old.iter().any(|e| e.1 == *place);
            let Some(fields) = row.as_object_mut() else {
                continue;
            };
            if !sends && !custom_send {
                fields.remove("sends");
            }
            if !heard && !custom_tag && !orphan && fields.contains_key("tag") {
                if keeps {
                    fields.insert("tag".into(), json!(fresh));
                } else {
                    fields.remove("tag");
                    if kind.starts_with("beast_") {
                        fields.remove("wait");
                    }
                }
            }
        }
        Ok(())
    }

    fn relays_of(plan: &Value, part: &BTreeSet<Place>) -> Vec<Place> {
        let own = |out| -> BTreeSet<i64> {
            part.iter()
                .filter_map(|p| endpoint(*p, rows::row(plan, p)?, out))
                .collect()
        };
        let (sent_by, heard_by) = (own(true), own(false));
        rows::places(plan)
            .into_iter()
            .filter(|p| {
                rows::row(plan, p).is_some_and(|r| {
                    mark(r) == RELAY
                        && (endpoint(*p, r, false).is_some_and(|n| sent_by.contains(&n))
                            || endpoint(*p, r, true).is_some_and(|n| heard_by.contains(&n)))
                })
            })
            .collect()
    }

    fn relays(&self, plan: &mut Value, mine: Vec<Place>, mut wanted: Vec<(i64, i64)>) {
        let mut spare: Vec<Place> = mine
            .into_iter()
            .filter(|place| {
                let pair = rows::row(plan, place)
                    .map(|r| (endpoint(*place, r, false), endpoint(*place, r, true)));
                let known = wanted
                    .iter()
                    .position(|w| Some((Some(w.0), Some(w.1))) == pair);
                known.map(|at| wanted.remove(at)).is_none()
            })
            .collect();
        for (tag, sends) in wanted {
            let mut row = json!({"kind": "timed_trig", "at": middle(plan), "tag": tag,
                "sends": sends, "set": {"value": 1}});
            set_note(&mut row, "link", Some(json!(RELAY)));
            let old = spare.pop();
            if let Some(old) = old.and_then(|p| rows::row_mut(plan, &p)) {
                *old = row;
            } else {
                rows::add(plan, "actors", row);
            }
        }
        spare.extend(self.lost.iter().copied());
        rows::take_out(plan, &spare);
    }
}

fn middle(plan: &Value) -> Value {
    let at = plan.pointer("/start/at").cloned();
    at.unwrap_or_else(|| json!([0, 0, 0]))
}

pub fn can(plan: &Value, from: &Place, to: &Place) -> Result<(), String> {
    fit(plan, from, to).map_err(|why| match why {
        "" => format!("{} cannot set anything off.", super::title(plan, from)),
        why => why.to_owned(),
    })
}

pub fn fit(plan: &Value, from: &Place, to: &Place) -> Result<(), &'static str> {
    let (Some(a), Some(b)) = (rows::row(plan, from), rows::row(plan, to)) else {
        return Err("It is gone.");
    };
    if from == to {
        return Err("Click another thing.");
    }
    let Some(way) = when(from, a) else {
        return Err("");
    };
    if a.pointer("/set/dtag").is_some() {
        return Err("Take dtag out of the row For the game first.");
    }
    let kind = word(b, "kind");
    match (way, kind) {
        (When::Goes, "zone") => return Ok(()),
        (When::Goes, _) => return Err("A teleport leads to an arrival box."),
        (When::Used, "vator") => return Ok(()),
        (_, "vator") => {
            return Err(
                "This lift hears only a switch. For other things choose Once, by signal, under Runs.",
            );
        }
        _ => {}
    }
    if to.list == "doors"
        && endpoint(*to, b, true).is_some()
        && (kind.is_empty() || OPENERS.contains(&kind))
    {
        return Err("This door calls something when it opens. Disconnect that first.");
    }
    if kind.starts_with("beast_") {
        fields::can_wait(b)?;
        if way == When::Used
            && fields::number(a.pointer("/set/exarg")) == Some(3.0)
            && b["wait"] != "asleep"
        {
            return Err("This switch can only close things.");
        }
    }
    if kind == "toastcounter" && way != When::Dies {
        return Err("The thing All dead counts only enemies.");
    }
    hears(to, b)
}

pub fn gate(plan: &mut Value, to: &Place) {
    if to.list == "doors"
        && let Some(row) = rows::row_mut(plan, to)
    {
        let kind = word(row, "kind").to_owned();
        if kind.is_empty() || OPENERS.contains(&kind.as_str()) {
            row["kind"] = json!("destpathvator_trig");
            if let Some(tag) = endpoint(*to, row, false) {
                row["tag"] = json!(tag);
            }
        }
    }
}

fn is_enemy(plan: &Value, place: &Place) -> bool {
    rows::row(plan, place).and_then(|r| when(place, r)) == Some(When::Dies)
}

fn count_for(plan: &mut Value, enemies: bool) -> Option<Place> {
    let kind = if enemies {
        "toastcounter"
    } else {
        "trigcounter"
    };
    let mut row = json!({"kind": kind, "at": middle(plan)});
    set_note(&mut row, "link", Some(json!(COUNT)));
    rows::add(plan, "actors", row)
}

pub fn connect(
    plan: &mut Value,
    from: &[Place],
    to: Place,
    told: &BTreeSet<i64>,
) -> Result<(), String> {
    connect_as(plan, from, to, told, false)
}

pub fn connect_as(
    plan: &mut Value,
    from: &[Place],
    to: Place,
    told: &BTreeSet<i64>,
    alternative: bool,
) -> Result<(), String> {
    for one in from {
        can(plan, one, &to)?;
    }
    let mut next = plan.clone();
    gate(&mut next, &to);
    if let Some(row) = rows::row_mut(&mut next, &to)
        && word(row, "kind").starts_with("beast_")
        && !waiting(row)
    {
        row["wait"] = json!("hidden");
    }
    let mut net = Net::read(&next, told);
    let old = net.edges.clone();
    let mut touched = from.to_vec();
    touched.push(to);
    let foes: Vec<Place> = from
        .iter()
        .filter(|p| is_enemy(&next, p))
        .copied()
        .collect();
    let to_count = rows::row(&next, &to).is_some_and(|r| word(r, "kind").ends_with("counter"));
    let now = into(&next, &to);
    for one in from.iter().filter(|p| !foes.contains(p)) {
        if rows::row(&next, one).and_then(|r| when(one, r)) == Some(When::Goes) {
            net.edges.retain(|(a, _)| a != one);
        }
        net.edges.insert((*one, to));
    }
    let foes: Vec<Place> = foes
        .into_iter()
        .filter(|f| !now.iter().any(|l| l.at == *f))
        .collect();
    let known = now
        .iter()
        .find(|l| l.all.is_some() && is_enemy(&next, &l.at))
        .and_then(|l| l.all);
    let single: Vec<Place> = now
        .iter()
        .filter(|l| l.all.is_none() && is_enemy(&next, &l.at))
        .map(|l| l.at)
        .collect();
    let alone = foes.len() + single.len() == 1 && known.is_none();
    if alternative || to_count || alone || foes.is_empty() {
        net.edges.extend(foes.iter().map(|f| (*f, to)));
    } else {
        let count = known.or_else(|| count_for(&mut next, true));
        if let Some(count) = count {
            for foe in foes.iter().chain(&single) {
                net.edges.remove(&(*foe, to));
                net.edges.insert((*foe, count));
            }
            net.edges.insert((count, to));
            touched.push(count);
        }
    }
    net.write(&mut next, &touched, &old)?;
    *plan = next;
    Ok(())
}

pub fn cut(plan: &mut Value, from: Place, link: Link, told: &BTreeSet<i64>) -> Result<(), String> {
    let mut next = plan.clone();
    let mut net = Net::read(&next, told);
    let old = net.edges.clone();
    let mut touched = vec![from, link.at];
    match link.all {
        None => {
            net.edges.remove(&(from, link.at));
        }
        Some(count) => {
            touched.push(count);
            net.edges.remove(&(from, count));
            let left: Vec<Place> = net
                .edges
                .iter()
                .filter(|e| e.1 == count)
                .map(|e| e.0)
                .collect();
            if left.len() < 2 {
                let goals: Vec<Place> = net
                    .edges
                    .iter()
                    .filter(|e| e.0 == count)
                    .map(|e| e.1)
                    .collect();
                net.edges.retain(|e| e.0 != count && e.1 != count);
                for one in &left {
                    net.edges.extend(goals.iter().map(|g| (*one, *g)));
                }
                net.lost.insert(count);
            }
        }
    }
    net.write(&mut next, &touched, &old)?;
    *plan = next;
    Ok(())
}

pub fn count_all(
    plan: &mut Value,
    to: Place,
    from: &[Place],
    all: bool,
    told: &BTreeSet<i64>,
) -> Result<(), String> {
    let mut next = plan.clone();
    let mut net = Net::read(&next, told);
    let old = net.edges.clone();
    let mut touched = from.to_vec();
    touched.push(to);
    let counts: Vec<Place> = into(&next, &to)
        .into_iter()
        .filter(|l| from.contains(&l.at))
        .filter_map(|l| l.all)
        .collect();
    for count in counts {
        net.edges.remove(&(count, to));
        touched.push(count);
        if !net.edges.iter().any(|e| e.0 == count) {
            net.edges.retain(|e| e.1 != count);
            net.lost.insert(count);
        }
    }
    net.edges.retain(|e| !(from.contains(&e.0) && e.1 == to));
    if all {
        let foes = from.iter().all(|p| is_enemy(&next, p));
        if let Some(count) = count_for(&mut next, foes) {
            net.edges.extend(from.iter().map(|f| (*f, count)));
            net.edges.insert((count, to));
            touched.push(count);
        }
    } else {
        net.edges.extend(from.iter().map(|f| (*f, to)));
    }
    net.write(&mut next, &touched, &old)?;
    *plan = next;
    Ok(())
}

pub fn dropped_calls(plan: &mut Value, mut tags: BTreeSet<i64>, told: &BTreeSet<i64>) {
    if tags.is_empty() {
        return;
    }
    let ends = Ends::read(plan);
    let mut gone = BTreeSet::new();
    while let Some(tag) = tags.pop_first() {
        if TAKEN.contains(&tag)
            || ends
                .hearers
                .get(&tag)
                .is_some_and(|all| all.iter().any(|p| !gone.contains(p)))
        {
            continue;
        }
        for place in ends.senders.get(&tag).into_iter().flatten() {
            if let Some(row) = rows::row_mut(plan, place) {
                if kinds::is_helper(row)
                    && let Some(next) = endpoint(*place, row, false)
                    && gone.insert(*place)
                {
                    tags.insert(next);
                }
                super::fields::put(row, "sends", None);
            }
        }
    }
    tidy(plan, told);
}

pub(super) fn tidy(plan: &mut Value, told: &BTreeSet<i64>) -> rows::Rows {
    let mut removed = vec![];
    loop {
        let ends = Ends::read(plan);
        let gone: Vec<Place> = rows::places(plan)
            .into_iter()
            .filter(|p| {
                rows::row(plan, p).is_some_and(|r| {
                    kinds::is_helper(r)
                        && !(endpoint(*p, r, false)
                            .is_some_and(|n| told.contains(&n) || ends.senders.contains_key(&n))
                            && (mark(r) == SIGN
                                || endpoint(*p, r, true)
                                    .is_some_and(|n| ends.hearers.contains_key(&n))))
                })
            })
            .collect();
        if gone.is_empty() {
            return removed;
        }
        removed.extend(
            gone.iter()
                .filter_map(|p| Some((p.list, rows::row(plan, p)?.clone()))),
        );
        rows::take_out(plan, &gone);
    }
}

pub fn between(plan: &Value, all: &[Place]) -> Vec<Place> {
    let ends = Ends::read(plan);
    let within = |list: &BTreeMap<i64, Vec<Place>>, n: Option<i64>, more: &[Place]| {
        let places = n.and_then(|n| list.get(&n));
        places.is_some_and(|p| p.iter().any(|p| all.contains(p) || more.contains(p)))
    };
    let helpers: Vec<Place> = rows::places(plan)
        .into_iter()
        .filter(|p| rows::row(plan, p).is_some_and(kinds::is_helper))
        .collect();
    let mut out = helpers.clone();
    loop {
        let kept: Vec<Place> = out
            .iter()
            .filter(|p| {
                rows::row(plan, p).is_some_and(|r| {
                    within(&ends.senders, endpoint(**p, r, false), &out)
                        && within(&ends.hearers, endpoint(**p, r, true), &out)
                })
            })
            .copied()
            .collect();
        if kept.len() == out.len() {
            return out;
        }
        out = kept;
    }
}

pub fn own_numbers(plan: &mut Value, new: &[Place], told: &BTreeSet<i64>) {
    let mut sent_by: BTreeSet<i64> = BTreeSet::new();
    let mut heard_by: BTreeSet<i64> = BTreeSet::new();
    for &place in new {
        if let Some(row) = rows::row(plan, &place) {
            sent_by.extend(endpoint(place, row, true));
            heard_by.extend(endpoint(place, row, false));
        }
    }
    for n in sent_by.intersection(&heard_by) {
        let fresh = free(plan, told);
        for place in new {
            let Some(row) = rows::row_mut(plan, place) else {
                continue;
            };
            for (out, key, custom) in [(true, "sends", "dtag"), (false, "tag", "tag")] {
                if endpoint(*place, row, out) == Some(*n) {
                    if row["set"].get(custom).is_some() && place.list != "windows" {
                        row["set"][custom] = json!(fresh);
                    } else {
                        row[key] = json!(fresh);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn plan() -> Value {
        let foe = |x: i64| json!({"kind": "beast_sawbot", "at": [x, 0, 0]});
        let switch = |x: i64| json!({"kind": "switch_8", "at": [x, 0, 9]});
        json!({
            "start": {"at": [0, 0, 0]},
            "exit": {"at": [0, 0, 5]},
            "rooms": [],
            "doors": [{"from": "a", "to": "b"}, {"from": "b", "to": "c", "kind": "energydoor"},
                {"from": "c", "to": "d", "kind": "swingdoor"}],
            "actors": [foe(1), foe(2), foe(3), switch(1), switch(2), switch(3),
                {"kind": "trigsound", "at": [0, 0, 0], "set": {"wname": "door5"}}],
            "movers": [{"kind": "vator", "min": [0, 0, 0], "max": [9, 9, 9], "path": []}],
            "triggers": [{"kind": "trig", "min": [0, 0, 0], "max": [9, 9, 9]},
                {"kind": "telezone", "min": [0, 0, 0], "max": [9, 9, 9]},
                {"kind": "zone", "min": [0, 0, 0], "max": [9, 9, 9]},
                {"kind": "zone", "min": [0, 0, 0], "max": [9, 9, 9]}]
        })
    }

    fn none() -> BTreeSet<i64> {
        BTreeSet::new()
    }

    fn actor(i: usize) -> Place {
        Place::row("actors", i)
    }

    fn door(i: usize) -> Place {
        Place::row("doors", i)
    }

    fn box_(i: usize) -> Place {
        Place::row("triggers", i)
    }

    fn at(links: Vec<Link>) -> Vec<Place> {
        links.into_iter().map(|l| l.at).collect()
    }

    #[test]
    fn a_custom_destination_must_be_cleared_first() {
        let mut plan = plan();
        plan["doors"][0]["set"] = json!({"dtag":12});
        assert!(connect(&mut plan, &[door(0)], actor(0), &none()).is_err());
    }

    #[test]
    fn connecting_a_neighbour_preserves_the_custom_door_in_the_built_map() {
        let mut plan: Value =
            serde_json::from_str(include_str!("../../../examples/two_rooms/plan.json")).unwrap();
        plan["lightmap"] = json!(128);
        plan["doors"][0]["set"] = json!({"dtag":27});
        plan["actors"][4]["tag"] = json!(27);
        plan["actors"][4]["wait"] = json!("hidden");
        let original = plan["doors"][0].clone();
        connect(&mut plan, &[actor(4)], actor(3), &none()).unwrap();
        let files = nxmap::map_files(&nxmap::Plan::from_json(&plan).unwrap()).unwrap();
        let map = nxmap::read_files(&files).unwrap();
        assert_eq!(plan["doors"][0], original);
        assert_eq!(
            map.zones
                .iter()
                .find(|z| z.kind == "closedoor")
                .unwrap()
                .sends,
            27
        );
        assert!(nxmap::check(&map).is_empty());
        let link = out(&plan, &door(0))[0];
        let before = plan.clone();
        assert!(cut(&mut plan, door(0), link, &none()).is_err());
        assert_eq!(plan, before);
    }

    #[test]
    fn a_custom_listener_gets_the_signal_the_caller_sends() {
        let mut plan = plan();
        plan["actors"][0]["set"] = json!({"tag":"27"});
        connect(&mut plan, &[actor(1)], actor(0), &none()).unwrap();
        assert_eq!(plan["actors"][1]["sends"], 27);
        assert!(plan["actors"][0].get("tag").is_none());
        assert_eq!(at(into(&plan, &actor(0))), [actor(1)]);
        let link = out(&plan, &actor(1))[0];
        let before = plan.clone();
        assert!(cut(&mut plan, actor(1), link, &none()).is_err());
        assert_eq!(plan, before);
    }

    #[test]
    fn a_door_with_a_custom_tag_still_builds_when_it_becomes_a_gate() {
        let mut plan: Value =
            serde_json::from_str(include_str!("../../../examples/two_rooms/plan.json")).unwrap();
        plan["doors"][0]["set"] = json!({"tag":27});
        connect(&mut plan, &[actor(4)], door(0), &none()).unwrap();
        assert_eq!(nxmap::geometry(&plan).movers[0].zone.tag, 27);
        assert_eq!(plan["actors"][4]["sends"], 27);
    }

    #[test]
    fn numeric_text_has_the_same_meaning_as_a_number() {
        let mut plan = plan();
        plan["actors"][0]["set"] = json!({"exarg":"50"});
        assert!(!kinds::hostile(&plan["actors"][0]));
        assert!(!kinds::hostile(&json!({"set":{"value":"-9"}})));
        assert!(!kinds::hostile(&json!({"set":{"exarg":"10"}})));
        assert!(can(&plan, &actor(3), &actor(0)).is_err());
        plan["actors"][3]["set"] = json!({"exarg":"3"});
        assert!(can(&plan, &actor(3), &actor(1)).is_err());
    }

    #[test]
    fn starts_keeps_custom_fields_intact() {
        let mut plan = plan();
        let row = &mut plan["actors"][0];
        let starts = super::super::fields::of(&actor(0), row)
            .into_iter()
            .find(|f| f.key == "wait")
            .unwrap();
        for set in [
            json!({"skill":255}),
            json!({"value":"42"}),
            json!({"exarg":"50"}),
        ] {
            row["set"] = set;
            let old = row.clone();
            starts.write(row, Some(json!("asleep")));
            assert_eq!(*row, old);
        }
    }

    #[test]
    fn a_sleeping_enemy_needs_a_playable_difficulty() {
        let mut plan = plan();
        plan["actors"][0]["wait"] = json!("asleep");
        plan["actors"][0]["skill"] = json!(192);
        connect(&mut plan, &[actor(3)], actor(0), &none()).unwrap();
        assert!(
            super::super::mend::silent(&plan, &none())
                .iter()
                .any(|(p, _)| *p == actor(0))
        );
    }

    #[test]
    fn a_repair_gives_a_circular_wait_another_way_to_start() {
        let mut plan = json!({
            "rooms":[{"name":"yard","min":[-1024,0,-1024],"max":[1024,1024,1024]}],
            "start":{"at":[0,0,800]},
            "exit":{"at":[0,0,-960],"angle":180},
            "actors":[{"kind":"beast_brute","at":[512,0,0]},
                      {"kind":"beast_hollow","at":[0,0,0]},
                      {"kind":"beast_sawbot","at":[-512,0,0]}]
        });
        let stuck = |plan: &Value| {
            nxmap::inspect(plan, &[])
                .iter()
                .filter(|p| p.code == "enemy-unreached")
                .count()
        };
        connect(&mut plan, &[actor(0)], actor(1), &none()).unwrap();
        connect(&mut plan, &[actor(1)], actor(0), &none()).unwrap();
        assert_eq!(stuck(&plan), 2);
        connect_as(&mut plan, &[actor(2)], actor(0), &none(), true).unwrap();
        assert_eq!(stuck(&plan), 0);
        let calls = into(&plan, &actor(0));
        assert_eq!(calls.len(), 2);
        assert!(calls.iter().all(|link| link.all.is_none()));
    }

    #[test]
    fn a_switch_opens_a_door_and_the_door_becomes_a_gate() {
        let mut plan = plan();
        connect(&mut plan, &[actor(3)], door(0), &none()).unwrap();
        assert_eq!(plan["doors"][0]["kind"], "destpathvator_trig");
        assert_eq!(plan["doors"][0]["tag"], plan["actors"][3]["sends"]);
        assert_eq!(at(out(&plan, &actor(3))), [door(0)]);
        assert_eq!(at(into(&plan, &door(0))), [actor(3)]);
        let link = into(&plan, &door(0))[0];
        cut(
            &mut plan,
            actor(3),
            Link {
                at: door(0),
                ..link
            },
            &none(),
        )
        .unwrap();
        assert!(plan["actors"][3].get("sends").is_none());
        assert!(plan["doors"][0]["tag"].is_i64());
        assert!(into(&plan, &door(0)).is_empty());
    }

    #[test]
    fn several_enemies_open_a_door_when_all_are_dead() {
        let mut plan = plan();
        connect(&mut plan, &[actor(0)], door(0), &none()).unwrap();
        assert_eq!(plan["actors"].as_array().unwrap().len(), 7);
        connect(&mut plan, &[actor(1)], door(0), &none()).unwrap();
        connect(&mut plan, &[actor(2)], door(0), &none()).unwrap();
        let links = into(&plan, &door(0));
        assert_eq!(at(links.clone()), [actor(0), actor(1), actor(2)]);
        assert!(links.iter().all(|l| l.all == Some(actor(7))));
        assert_eq!(plan["actors"][7]["kind"], "toastcounter");
        let foes = [actor(0), actor(1), actor(2)];
        count_all(&mut plan, door(0), &foes, false, &none()).unwrap();
        assert_eq!(plan["actors"].as_array().unwrap().len(), 7);
        assert!(into(&plan, &door(0)).iter().all(|l| l.all.is_none()));
        count_all(&mut plan, door(0), &foes, true, &none()).unwrap();
        for i in [0, 1] {
            let link = out(&plan, &actor(i))[0];
            cut(&mut plan, actor(i), link, &none()).unwrap();
        }
        assert_eq!(plan["actors"].as_array().unwrap().len(), 7);
        assert_eq!(
            into(&plan, &door(0)),
            [Link {
                at: actor(2),
                all: None
            }]
        );
    }

    #[test]
    fn finding_a_call_shows_the_door_the_pane_and_both_enemies() {
        let plan = json!({
            "doors": [{"sends": 27}],
            "windows": [{"sends": 27}],
            "actors": [
                {"kind": "beast_brute", "wait": "hidden", "tag": 27},
                {"kind": "beast_hollow", "wait": "asleep", "tag": 27}
            ]
        });
        let (senders, listeners) = tagged(&plan, 27);
        assert_eq!(senders, [door(0), Place::row("windows", 0)].into());
        assert_eq!(listeners, [actor(0), actor(1)].into());
    }

    #[test]
    fn copying_a_custom_caller_keeps_the_new_pair_together() {
        let mut plan = json!({"actors":[
            {"kind":"switch_8","sends":5,"set":{"dtag":"27"}},
            {"kind":"beast_brute","wait":"hidden","tag":27}
        ]});
        let copy = rows::copies(&plan, &[actor(0), actor(1)]);
        rows::put(
            &mut plan,
            copy,
            [0.0; 3],
            false,
            rows::Paste::Copy(&BTreeSet::from([1])),
        );
        assert_eq!(tagged(&plan, 27), ([actor(0)].into(), [actor(1)].into()));
        assert_eq!(tagged(&plan, 2), ([actor(2)].into(), [actor(3)].into()));
    }

    #[test]
    fn a_death_link_leaves_a_missing_caller_and_script_numbers_alone() {
        let mut plan = plan();
        let scripts = nxmap::told(r#"world.trigger("1")"#);
        connect(&mut plan, &[actor(3)], actor(0), &scripts).unwrap();
        let tag = plan["actors"][0]["tag"].clone();
        assert_ne!(tag, 1);
        rows::remove(&mut plan, &[actor(3)]);
        connect(&mut plan, &[actor(0)], door(0), &scripts).unwrap();
        let foe = &plan["actors"][0];
        assert_eq!(foe["wait"], "hidden");
        assert_eq!(foe["tag"], tag);
        assert_ne!(foe["sends"], tag);
        assert_ne!(foe["sends"], 1);
        assert!(alone(&plan, &scripts).contains(&actor(0)));
    }

    #[test]
    fn a_call_goes_with_a_copy_and_can_be_cut_on_its_own() {
        let mut plan = plan();
        plan["actors"][1]["wait"] = json!("asleep");
        connect(&mut plan, &[door(0)], actor(0), &none()).unwrap();
        connect(&mut plan, &[door(0)], actor(1), &none()).unwrap();
        assert_eq!(plan["actors"][0]["wait"], "hidden");
        assert_eq!(plan["actors"][1]["wait"], "asleep");
        let copy = rows::copies(&plan, &[door(0), actor(0)]);
        rows::put(&mut plan, copy, [0.0; 3], false, rows::Paste::Copy(&none()));
        assert_eq!(at(out(&plan, &door(3))), vec![actor(7)]);
        assert_eq!(at(out(&plan, &door(0))), vec![actor(0), actor(1)]);
        let first = out(&plan, &door(0))[0];
        cut(&mut plan, door(0), first, &none()).unwrap();
        assert!(plan["actors"][0].get("wait").is_none());
        assert_eq!(plan["actors"][1]["wait"], "asleep");
        rows::remove(&mut plan, &[door(0)]);
        assert!(alone(&plan, &none()).contains(&actor(1)));
    }

    #[test]
    fn changing_starts_removes_only_the_unused_call() {
        let mut plan = plan();
        connect(&mut plan, &[actor(0), actor(1)], actor(2), &none()).unwrap();
        connect(&mut plan, &[actor(2)], door(1), &none()).unwrap();
        let tag = plan["actors"][2]["tag"].as_i64().unwrap();
        let row = &mut plan["actors"][2];
        let starts = super::super::fields::of(&actor(2), row)
            .into_iter()
            .find(|f| f.key == "wait")
            .unwrap();
        starts.write(row, None);
        dropped_calls(&mut plan, BTreeSet::from([tag]), &none());
        assert!(out(&plan, &actor(0)).is_empty());
        assert!(plan["actors"][0].get("sends").is_none());
        assert_eq!(at(out(&plan, &actor(2))), vec![door(1)]);
        assert!(
            !plan["actors"]
                .as_array()
                .unwrap()
                .iter()
                .any(kinds::is_helper)
        );
    }

    #[test]
    fn what_cannot_work_is_refused_with_a_reason() {
        let plan = plan();
        let lift = Place::row("movers", 0);
        let no = |from, to| can(&plan, &from, &to).unwrap_err();
        assert!(can(&plan, &actor(3), &lift).is_ok());
        assert!(no(actor(0), lift).contains("only a switch"));
        assert!(can(&plan, &actor(0), &actor(1)).is_ok());
        assert!(can(&plan, &door(0), &actor(1)).is_ok());
        assert!(no(actor(3), box_(2)).contains("Only a teleport"));
        assert!(no(box_(1), door(0)).contains("arrival box"));
        assert!(no(actor(3), door(2)).contains("swings"));
        assert!(no(actor(3), actor(3)).contains("another"));
    }

    #[test]
    fn a_teleport_has_one_goal() {
        let mut plan = plan();
        connect(&mut plan, &[box_(1)], box_(2), &none()).unwrap();
        connect(&mut plan, &[box_(1)], box_(3), &none()).unwrap();
        assert_eq!(at(out(&plan, &box_(1))), [box_(3)]);
        assert!(plan["triggers"][2].get("tag").is_none());
    }

    #[test]
    fn a_number_that_a_script_sets_off_stays() {
        let mut plan = plan();
        plan["doors"][0]["kind"] = json!("destpathvator_trig");
        plan["doors"][0]["tag"] = json!(5);
        plan["doors"][1]["tag"] = json!(5);
        let told = BTreeSet::from([5]);
        connect(&mut plan, &[actor(3)], door(0), &told).unwrap();
        assert_eq!(at(out(&plan, &actor(3))), [door(0)]);
        let net = Net::read(&plan, &told);
        let script = Place::row(OUTSIDE, 5);
        assert!(net.edges.contains(&(script, door(0))));
        assert!(net.edges.contains(&(script, door(1))));
    }

    #[test]
    fn a_copy_gets_connections_of_its_own() {
        let mut plan = plan();
        connect(&mut plan, &[actor(0), actor(1)], door(1), &none()).unwrap();
        let all = [actor(0), actor(1), door(1)];
        let copy = rows::copies(&plan, &all);
        let reserved = free(&plan, &none());
        let new = rows::put(
            &mut plan,
            copy,
            [0.0; 3],
            false,
            rows::Paste::Copy(&BTreeSet::from([reserved])),
        );
        assert_ne!(plan["doors"][3]["tag"], json!(reserved));
        assert_eq!(new.len(), 3);
        let of = |place: &Place| at(into(&plan, place));
        assert_eq!(of(&door(1)), all[..2]);
        assert_eq!(of(&door(3)).len(), 2);
        assert!(of(&door(3)).iter().all(|p| new.contains(p)));
    }

    #[test]
    fn a_room_copy_leaves_another_rooms_counter_alone() {
        let mut plan: Value =
            serde_json::from_str(include_str!("../../../examples/two_rooms/plan.json")).unwrap();
        connect(&mut plan, &[actor(3), actor(4)], actor(5), &none()).unwrap();
        let copied = |i| {
            rows::copies(&plan, &[Place::row("rooms", i)])
                .iter()
                .filter(|(_, r)| r["kind"] == "toastcounter")
                .count()
        };
        assert_eq!(copied(0), 0);
        assert_eq!(copied(1), 1);
    }

    #[test]
    fn helpers_go_with_the_last_thing_that_needs_them() {
        let mut plan = plan();
        connect(&mut plan, &[actor(0), actor(1)], door(0), &none()).unwrap();
        rows::remove(&mut plan, &[door(0)]);
        let left = plan["actors"].as_array().unwrap();
        assert!(!left.iter().any(kinds::is_helper), "{left:?}");
    }

    #[test]
    fn many_connections_stay_exactly_as_they_were_made() {
        let mut plan = plan();
        let from = [actor(3), actor(4), actor(5), box_(0)];
        let to = [door(0), door(1), actor(6), Place::whole("exit")];
        let mut want: BTreeSet<(Place, Place)> = BTreeSet::new();
        let mut dice = 7_u32;
        for _ in 0..400 {
            dice = dice.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let pair = (
                from[(dice >> 8) as usize % 4],
                to[(dice >> 16) as usize % 4],
            );
            if want.remove(&pair) {
                let link = Link {
                    at: pair.1,
                    all: None,
                };
                cut(&mut plan, pair.0, link, &none()).unwrap();
            } else {
                connect(&mut plan, &[pair.0], pair.1, &none()).unwrap();
                want.insert(pair);
            }
            let have: BTreeSet<_> = every(&plan).into_iter().map(|(a, l)| (a, l.at)).collect();
            assert_eq!(have, want);
            let count = plan["actors"].as_array().unwrap().len();
            assert!(count <= 7 + 16, "{count} actors");
        }
    }

    #[test]
    fn a_tag_follows_the_attributes_written_over_a_relay() {
        let plan = json!({
            "triggers":[{"sends":10,"set":{"dtag":"27"}}],
            "actors":[{"tag":11,"sends":12,"editor":{"link":"relay"},"set":{"tag":27,"dtag":30}}],
            "movers":[{"tag":13,"set":{"tag":"30"}}],
            "doors":[{"tag":14,"set":{"tag":30}}]
        });
        let from = [Place::row("triggers", 0)].into();
        let to = [Place::row("movers", 0), Place::row("doors", 0)].into();
        assert_eq!(tagged(&plan, 27), (from, to));
        assert_eq!(tagged(&plan, 30), tagged(&plan, 27));
        for n in 10..=14 {
            assert_eq!(tagged(&plan, n), Default::default());
        }
    }

    #[test]
    fn a_tag_can_have_several_senders_a_relay_and_an_unpaired_receiver() {
        let plan = json!({
            "actors":[{"sends":17},{"sends":17},{"tag":17,"sends":18,"editor":{"link":"relay"}}],
            "doors":[{"tag":18},{"tag":170}]
        });
        let actors = [Place::row("actors", 0), Place::row("actors", 1)].into();
        let door = [Place::row("doors", 0)].into();
        assert_eq!(tagged(&plan, 17), (actors, door));
        assert_eq!(tagged(&plan, 18), tagged(&plan, 17));
        assert_eq!(
            tagged(&plan, 170),
            (BTreeSet::new(), [Place::row("doors", 1)].into())
        );
        assert_eq!(tagged(&plan, 0), Default::default());
    }
}
