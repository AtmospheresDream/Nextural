use super::size::{self, Limits};
use super::{kinds, links};
use nxmap::Place;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub const LISTS: [&str; 18] = [
    "rooms",
    "pits",
    "tunnels",
    "corridors",
    "doors",
    "windows",
    "stairs",
    "ramps",
    "walls",
    "blocks",
    "pillars",
    "hulls",
    "props",
    "trims",
    "lights",
    "actors",
    "movers",
    "triggers",
];
const WAYS: [&str; 3] = ["corridors", "doors", "windows"];

pub fn is_way(place: &Place) -> bool {
    WAYS.contains(&place.list)
}

pub fn list(name: &str) -> Option<&'static str> {
    LISTS.into_iter().find(|l| *l == name)
}

pub fn places(plan: &Value) -> Vec<Place> {
    let ends = ["start", "exit"].map(Place::whole);
    let mut out: Vec<Place> = ends
        .into_iter()
        .filter(|p| row(plan, p).is_some())
        .collect();
    for list in LISTS {
        let count = plan.get(list).and_then(Value::as_array).map_or(0, Vec::len);
        out.extend((0..count).map(|i| Place::row(list, i)));
    }
    out
}

pub fn row<'a>(plan: &'a Value, place: &Place) -> Option<&'a Value> {
    if place.part.is_none() && *place != Place::PLAN {
        let row = plan.get(place.list)?;
        return match place.index {
            Some(at) => row.get(at),
            None => Some(row),
        };
    }
    plan.pointer(&place.pointer())
}

pub fn row_mut<'a>(plan: &'a mut Value, place: &Place) -> Option<&'a mut Value> {
    plan.pointer_mut(&place.pointer())
}

pub fn number(value: f64) -> Value {
    let value = (value * 1000.0).round() / 1000.0;
    if value.fract() == 0.0 && value.abs() < 1e15 {
        Value::from(value as i64)
    } else {
        Value::from(value)
    }
}

pub fn numbers<const N: usize>(value: Option<&Value>) -> Option<[f64; N]> {
    let list = value?.as_array()?;
    let mut out = [0.0; N];
    if list.len() != N {
        return None;
    }
    for (to, from) in out.iter_mut().zip(list) {
        *to = from.as_f64()?;
    }
    Some(out)
}

pub fn word<'a>(row: &'a Value, key: &str) -> &'a str {
    row.get(key).and_then(Value::as_str).unwrap_or_default()
}

pub fn note<'a>(row: &'a Value, key: &str) -> Option<&'a Value> {
    row.get("editor")?.get(key)
}

pub fn set_note(row: &mut Value, key: &str, value: Option<Value>) {
    let Some(fields) = row.as_object_mut() else {
        return;
    };
    let notes = fields
        .entry("editor")
        .or_insert_with(|| Value::Object(Map::new()));
    if let Some(notes) = notes.as_object_mut() {
        match value {
            Some(value) => notes.insert(key.into(), value),
            None => notes.remove(key),
        };
        if notes.is_empty() {
            fields.remove("editor");
        }
    }
}

pub fn drop_stray_name(place: &Place, row: &mut Value) -> Option<Value> {
    if matches!(place.list, "rooms" | "movers") {
        return None;
    }
    row.as_object_mut()?.remove("name")
}

pub fn group(plan: &Value, place: &Place) -> Option<u64> {
    note(row(plan, place)?, "group")?.as_u64()
}

pub fn mates(plan: &Value, place: Place) -> Vec<Place> {
    let Some(mine) = group(plan, &place) else {
        return vec![place];
    };
    let mut all = places(plan);
    all.retain(|p| group(plan, p) == Some(mine));
    all
}

fn free_groups(plan: &Value) -> impl Iterator<Item = u64> + use<> {
    let used: BTreeSet<_> = places(plan)
        .into_iter()
        .filter_map(|p| group(plan, &p))
        .collect();
    let first = used.last().and_then(|n| n.checked_add(1)).unwrap_or(1);
    (first..=u64::MAX)
        .chain(1..first)
        .filter(move |n| !used.contains(n))
}

pub fn set_group(plan: &mut Value, all: &[Place], on: bool) {
    let mark = on
        .then(|| free_groups(plan).next())
        .flatten()
        .map(Value::from);
    for place in all {
        if let Some(row) = row_mut(plan, place) {
            set_note(row, "group", mark.clone());
        }
    }
}

pub fn add(plan: &mut Value, list: &'static str, row: Value) -> Option<Place> {
    let rows = plan
        .as_object_mut()?
        .entry(list)
        .or_insert_with(|| json!([]))
        .as_array_mut()?;
    rows.push(row);
    Some(Place::row(list, rows.len() - 1))
}

pub fn next(plan: &Value, list: &'static str) -> Place {
    let rows = plan.get(list).and_then(Value::as_array);
    Place::row(list, rows.map_or(0, Vec::len))
}

pub fn room<'a>(plan: &'a Value, name: &str) -> Option<&'a Value> {
    let mut rooms = plan.get("rooms")?.as_array()?.iter();
    rooms.find(|r| word(r, "name") == name)
}

fn ground(room: &Value) -> Option<[[f64; 2]; 2]> {
    let two = |p: [f64; 3]| [p[0], p[2]];
    if let Some(corners) = room.get("corners").and_then(Value::as_array) {
        let mut out = [[f64::MAX; 2], [f64::MIN; 2]];
        for corner in corners {
            let [x, z] = numbers::<2>(Some(corner))?;
            out[0] = [out[0][0].min(x), out[0][1].min(z)];
            out[1] = [out[1][0].max(x), out[1][1].max(z)];
        }
        return Some(out);
    }
    Some([
        two(numbers(room.get("min"))?),
        two(numbers(room.get("max"))?),
    ])
}

pub fn opening(plan: &Value, place: &Place) -> Option<(usize, f64)> {
    let way = row(plan, place)?;
    let side_of = |key: &str| ground(room(plan, word(way, key))?);
    let (a, b) = (side_of("from")?, side_of("to")?);
    let usual = if place.list == "corridors" {
        320.0
    } else {
        256.0
    };
    let wide = way.get("width").and_then(Value::as_f64).unwrap_or(usual);
    let (mut found, mut sure) = (None, false);
    for axis in [0, 1] {
        let side = 1 - axis;
        let (low, high) = (a[0][side].max(b[0][side]), a[1][side].min(b[1][side]));
        if high - low < wide {
            continue;
        }
        let across = way.get("across").and_then(Value::as_f64);
        let here = (
            side * 2,
            across.unwrap_or_else(|| f64::midpoint(low, high).round()),
        );
        if b[0][axis] > a[1][axis] || a[0][axis] > b[1][axis] {
            return Some(here);
        }
        let fits = across.is_some_and(|v| v - wide / 2.0 >= low && v + wide / 2.0 <= high);
        if found.is_none() || (fits && !sure) {
            found = Some(here);
        }
        sure |= fits;
    }
    found
}

fn put_by(value: &mut Value, by: f64) {
    if by != 0.0
        && let Some(old) = value.as_f64()
    {
        *value = number(old + by);
    }
}

fn point_by(value: &mut Value, by: &[f64]) {
    if let Some(point) = value.as_array_mut().filter(|p| p.len() == by.len()) {
        for (v, by) in point.iter_mut().zip(by) {
            put_by(v, *by);
        }
    }
}

pub fn shift(row: &mut Value, by: [f64; 3]) {
    let Some(fields) = row.as_object_mut() else {
        return;
    };
    for key in ["at", "from", "to", "min", "max", "pivot"] {
        if let Some(value) = fields.get_mut(key) {
            point_by(value, &by);
        }
    }
    for (key, by) in [("points", &by[..]), ("corners", &[by[0], by[2]])] {
        let list = fields.get_mut(key).and_then(Value::as_array_mut);
        for point in list.into_iter().flatten() {
            point_by(point, by);
        }
    }
    if fields.contains_key("corners") {
        for key in ["bottom", "top"] {
            if let Some(value) = fields.get_mut(key) {
                put_by(value, by[1]);
            }
        }
    }
    let parts = fields.get_mut("parts").and_then(Value::as_object_mut);
    for (_, list) in parts.into_iter().flatten() {
        for part in list.as_array_mut().into_iter().flatten() {
            shift(part, by);
        }
    }
}

pub fn shift_all(plan: &mut Value, all: &[Place], by: [f64; 3], lock: bool) {
    shift_rows(plan, all, by, lock, true);
}

pub fn shift_rows(plan: &mut Value, all: &[Place], by: [f64; 3], lock: bool, attached: bool) {
    if attached && all.iter().any(|p| p.list == "rooms") {
        let rooms = floors(plan);
        let tunnels = plan.get_mut("tunnels").and_then(Value::as_array_mut);
        for (i, tunnel) in tunnels.into_iter().flatten().enumerate() {
            if all.contains(&Place::row("tunnels", i)) {
                continue;
            }
            let ends = tunnel_ends(tunnel, &rooms, all);
            if let Some(points) = tunnel.get_mut("points").and_then(Value::as_array_mut) {
                let last = points.len().saturating_sub(1);
                for (j, point) in points.iter_mut().enumerate() {
                    if j == 0 && ends[0] || j == last && ends[1] || ends == [true; 2] {
                        point_by(point, &by);
                    }
                }
            }
        }
    }
    let before = lock.then(|| super::faces::Few::new(plan, all));
    let moved: Vec<String> = all
        .iter()
        .filter(|p| p.list == "rooms")
        .filter_map(|p| Some(word(row(plan, p)?, "name").to_owned()))
        .collect();
    let mut across = vec![];
    for place in places(plan).into_iter().filter(|p| WAYS.contains(&p.list)) {
        let Some(way) = row(plan, &place) else {
            continue;
        };
        let both = ["from", "to"].map(|k| moved.iter().any(|m| m == word(way, k))) == [true; 2];
        let set = way.get("across").is_some();
        if (both && set || !both && all.contains(&place))
            && let Some((axis, middle)) = opening(plan, &place)
            && by[axis] != 0.0
        {
            across.push((place, number(middle + by[axis])));
        }
    }
    for place in all {
        if let Some(row) = row_mut(plan, place) {
            shift(row, by);
        }
    }
    for (place, value) in across {
        if let Some(way) = row_mut(plan, &place) {
            way["across"] = value;
        }
    }
    if let Some(before) = before {
        super::faces::hold(&before, plan, all, by);
    }
}

fn takes_up(list: &str, row: &Value) -> Option<Limits> {
    let point = |key: &str| numbers(row.get(key));
    let one = |key: &str| point(key).map(|p| (p, p));
    let part = || {
        let (list, all) = row.get("parts")?.as_object()?.iter().next()?;
        takes_up(list, all.get(0)?)
    };
    size::limits(list, row)
        .or_else(|| Some((point("min")?, point("max")?)))
        .or_else(|| one("at"))
        .or_else(|| one("from"))
        .or_else(part)
}

fn shared(a: &Limits, b: &Limits) -> f64 {
    let along = |i: usize| (a.1[i].min(b.1[i]) - a.0[i].max(b.0[i]) + 2.0).max(0.0);
    (0..3).map(along).product()
}

#[derive(Clone)]
struct Floor {
    place: Place,
    limits: Limits,
    corners: Option<Vec<size::Flat>>,
}

fn floors(plan: &Value) -> Vec<Floor> {
    let rooms = plan.get("rooms").and_then(Value::as_array);
    rooms
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(i, room)| {
            Some(Floor {
                place: Place::row("rooms", i),
                limits: size::limits("rooms", room)?,
                corners: size::corners(room),
            })
        })
        .collect()
}

impl Floor {
    fn contains(&self, at: [f64; 3]) -> bool {
        let (min, max) = self.limits;
        if !(0..3).all(|i| at[i] >= min[i] && at[i] <= max[i]) {
            return false;
        }
        let Some(points) = &self.corners else {
            return true;
        };
        let [x, _, z] = at;
        let mut inside = false;
        for (&[a, b], &[c, d]) in points.iter().zip(points.iter().cycle().skip(1)) {
            let side = (x - a) * (d - b) - (z - b) * (c - a);
            if side == 0. && (x - a) * (x - c) <= 0. && (z - b) * (z - d) <= 0. {
                return true;
            }
            if (b > z) != (d > z) && (side < 0.) == (d > b) {
                inside = !inside;
            }
        }
        inside
    }
}

fn tunnel_ends(row: &Value, rooms: &[Floor], all: &[Place]) -> [bool; 2] {
    let Some(points) = row.get("points").and_then(Value::as_array) else {
        return [false; 2];
    };
    [points.first(), points.last()].map(|end| {
        let Some(at) = numbers::<3>(end) else {
            return false;
        };
        rooms
            .iter()
            .find(|room| room.contains(at))
            .is_some_and(|room| all.contains(&room.place))
    })
}

pub fn with_inside(plan: &Value, all: &[Place], but: &[Place]) -> Vec<Place> {
    let mut out = all.to_vec();
    if !all.iter().any(|p| p.list == "rooms") {
        return out;
    }
    let own = |p: &Place| takes_up(p.list, row(plan, p)?);
    let holder = |holders: &[Floor], own: &Limits| {
        let held = holders.iter().filter_map(|h| {
            let (min, max) = h.limits;
            let at = [0, 1, 2].map(|i| f64::midpoint(min[i].max(own.0[i]), max[i].min(own.1[i])));
            h.contains(at)
                .then(|| (h.place, shared(&h.limits, own), h.limits))
        });
        let best = held.filter(|h| h.1 > 0.0).max_by(|a, b| {
            let whole = |h: &Limits| shared(h, h);
            a.1.total_cmp(&b.1)
                .then(whole(&b.2).total_cmp(&whole(&a.2)))
        });
        best.map(|h| h.0)
    };
    let places = places(plan);
    let rooms = floors(plan);
    let mut holders = rooms.clone();
    for pit in places.iter().filter(|p| p.list == "pits") {
        if let Some(own) = own(pit)
            && let Some(room) = holder(&rooms, &own)
        {
            holders.push(Floor {
                place: room,
                limits: own,
                corners: row(plan, pit).and_then(size::corners),
            });
        }
    }
    for place in places {
        if matches!(place.list, "rooms" | "tunnels" | "trims")
            || is_way(&place)
            || all.contains(&place)
            || but.contains(&place)
        {
            continue;
        }
        let room = own(&place).and_then(|own| holder(&holders, &own));
        if room.is_some_and(|room| all.contains(&room)) {
            out.push(place);
        }
    }
    out
}

pub fn with_needing(plan: &Value, all: &[Place]) -> Vec<Place> {
    let gone: Vec<&str> = all
        .iter()
        .filter(|p| p.list == "rooms")
        .filter_map(|p| Some(word(row(plan, p)?, "name")))
        .collect();
    let mut out = all.to_vec();
    for place in places(plan) {
        let Some(row) = row(plan, &place) else {
            continue;
        };
        let keys: &[&str] = match place.list {
            list if WAYS.contains(&list) => &["from", "to"],
            "trims" => &["room"],
            _ => continue,
        };
        if keys.iter().any(|k| gone.contains(&word(row, k))) && !out.contains(&place) {
            out.push(place);
        }
    }
    out
}

pub fn remove(plan: &mut Value, all: &[Place]) -> usize {
    remove_with(plan, all, &BTreeSet::new()).0
}

pub fn remove_with(plan: &mut Value, all: &[Place], told: &BTreeSet<i64>) -> (usize, Rows) {
    let count = take_out(plan, all);
    (count, links::tidy(plan, told))
}

pub fn take_out(plan: &mut Value, all: &[Place]) -> usize {
    let mut all = with_needing(plan, all);
    all.sort_by(|a, b| b.cmp(a));
    all.dedup();
    let mut count = 0;
    for place in &all {
        let list = match (place.part, place.index) {
            (Some((list, _)), Some(at)) => plan
                .get_mut(place.list)
                .and_then(|l| l.get_mut(at)?.get_mut("parts")?.get_mut(list)),
            (None, None) => {
                let gone = plan.as_object_mut().and_then(|p| p.remove(place.list));
                count += usize::from(gone.is_some());
                continue;
            }
            _ => plan.get_mut(place.list),
        };
        let at = place.part.map(|p| p.1).or(place.index).unwrap_or(0);
        if let Some(list) = list.and_then(Value::as_array_mut).filter(|l| at < l.len()) {
            list.remove(at);
            count += 1;
        }
    }
    count
}

pub type Rows = Vec<(&'static str, Value)>;

pub fn copies(plan: &Value, all: &[Place]) -> Rows {
    let mut inside = with_inside(plan, all, &[]);
    if all.iter().any(|p| p.list == "rooms") {
        inside.retain(|p| !row(plan, p).is_some_and(kinds::is_helper));
        let rooms = floors(plan);
        let chosen = |name: &str| {
            rooms.iter().any(|r| {
                all.contains(&r.place)
                    && row(plan, &r.place).is_some_and(|v| word(v, "name") == name)
            })
        };
        for place in places(plan) {
            let Some(row) = row(plan, &place) else {
                continue;
            };
            let belongs = match place.list {
                "trims" => chosen(word(row, "room")),
                "tunnels" => tunnel_ends(row, &rooms, all) == [true; 2],
                list if WAYS.contains(&list) => {
                    chosen(word(row, "from")) && chosen(word(row, "to"))
                }
                _ => false,
            };
            if belongs && !all.contains(&place) {
                inside.push(place);
            }
        }
    }
    selected(plan, &inside)
}

pub fn selected(plan: &Value, all: &[Place]) -> Rows {
    let between = links::between(plan, all);
    let all = all
        .iter()
        .chain(between.iter().filter(|p| !all.contains(p)));
    let rows = all.filter(|p| p.part.is_none() && p.index.is_some());
    rows.filter_map(|p| Some((list(p.list)?, row(plan, p)?.clone())))
        .collect()
}

pub fn free_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.into();
    }
    let base = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let base = if base.trim().is_empty() { name } else { base };
    let gap = if base.ends_with([' ', '_', '-']) {
        ""
    } else {
        " "
    };
    (2..)
        .map(|n| format!("{base}{gap}{n}"))
        .find(|n| !taken(n))
        .unwrap_or_default()
}

pub enum Paste<'a> {
    Cut,
    Copy(&'a BTreeSet<i64>),
}

pub fn put(plan: &mut Value, rows: Rows, by: [f64; 3], lock: bool, how: Paste<'_>) -> Vec<Place> {
    let mut names: BTreeMap<(&str, String), String> = BTreeMap::new();
    for (list, row) in &rows {
        let old = word(row, "name");
        if matches!(*list, "rooms" | "movers") && !old.is_empty() {
            let taken = |name: &str| {
                let mut there = plan.get(*list).and_then(Value::as_array).into_iter();
                there.any(|l| l.iter().any(|r| word(r, "name") == name))
                    || names.iter().any(|(k, v)| k.0 == *list && v == name)
            };
            let new = free_name(old, taken);
            names.insert((*list, old.to_owned()), new);
        }
    }
    let mut groups: HashMap<u64, Option<u64>> = HashMap::new();
    let mut free = free_groups(plan);
    let mut out = vec![];
    for (list, mut row) in rows {
        let keys: &[(&str, &str)] = match list {
            "rooms" => &[("name", "rooms")],
            "movers" => &[("name", "movers"), ("link", "movers")],
            "actors" => &[("link", "movers")],
            "trims" => &[("room", "rooms")],
            list if WAYS.contains(&list) => &[("from", "rooms"), ("to", "rooms")],
            _ => &[],
        };
        for (key, of) in keys {
            if let Some(new) = names.get(&(*of, word(&row, key).to_owned())) {
                row[*key] = json!(new);
            }
        }
        if let Some(old) = note(&row, "group").and_then(Value::as_u64) {
            let new = *groups.entry(old).or_insert_with(|| free.next());
            set_note(&mut row, "group", new.map(Value::from));
        }
        if note(&row, "name").is_some() {
            set_note(&mut row, "name", None);
        }
        out.extend(add(plan, list, row));
    }
    if let Paste::Copy(told) = how {
        links::own_numbers(plan, &out, told);
    }
    out.retain(|p| !row(plan, p).is_some_and(kinds::is_helper));
    shift_rows(plan, &out, by, lock, false);
    out
}

pub fn rename_room(plan: &mut Value, place: &Place, new: &str) {
    let Some(old) = row(plan, place).map(|r| word(r, "name").to_owned()) else {
        return;
    };
    for at in places(plan) {
        let keys: &[&str] = match at.list {
            "trims" => &["room"],
            list if WAYS.contains(&list) => &["from", "to"],
            _ => continue,
        };
        let Some(row) = row_mut(plan, &at) else {
            continue;
        };
        for key in keys {
            if word(row, key) == old {
                row[*key] = json!(new);
            }
        }
    }
    if let Some(row) = row_mut(plan, place) {
        row["name"] = json!(new);
    }
}

pub fn free_tag(plan: &Value, told: &BTreeSet<i64>) -> i64 {
    let of = |place: Place| {
        let row = row(plan, &place)?;
        let own = ["tag", "sends"].map(|k| row.get(k).and_then(Value::as_i64).unwrap_or(0));
        Some(own[0].max(own[1]))
    };
    let highest = places(plan).into_iter().filter_map(of).max().unwrap_or(0);
    links::free_after(plan, told, highest)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_largest_tag_leaves_room_below_it() {
        let plan = json!({"actors": [{"sends": i64::MAX}, {"tag": 1}]});
        assert_eq!(free_tag(&plan, &BTreeSet::new()), 2);
        assert_eq!(free_tag(&plan, &BTreeSet::from([2])), 3);
        assert_eq!(free_tag(&json!({}), &BTreeSet::from([1])), 2);
        for tag in [
            1899,
            1900,
            16999,
            nxmap::UNHEARD - 1,
            i64::from(i32::MAX),
            -1,
        ] {
            let plan = json!({"actors": [{"tag": tag, "sends": tag}]});
            assert_eq!(free_tag(&plan, &BTreeSet::from([1])), 2);
        }
    }

    fn plan() -> Value {
        json!({
            "start": {"at": [0, 0, 0], "angle": 90},
            "rooms": [
                {"name": "hall", "min": [-512, 0, 0], "max": [512, 512, 1024]},
                {"name": "yard", "min": [-512, 0, -1152], "max": [512, 512, -128], "editor": {"group": 4}},
                {"name": "tower", "corners": [[2000, 0], [3000, 0], [2500, 900]], "bottom": 0, "top": 900.5}
            ],
            "doors": [{"from": "hall", "to": "yard"}],
            "trims": [{"room": "yard", "at": 100}],
            "pillars": [{"at": [0, 0, 0], "height": 200, "radius": 64, "top": 32}],
            "movers": [{"name": "lift", "kind": "vator", "pivot": [1, 2, 3], "parts": {"blocks": [{"min": [0, 0, 0], "max": [1, 1, 1]}]}, "path": [{"by": [0, 100, 0]}]}],
            "actors": [{"kind": "food_soda", "at": [0, 0, 0], "link": "lift", "editor": {"group": 4, "name": "my soda"}}]
        })
    }

    #[test]
    fn paste_reserves_each_group_even_when_the_last_number_is_taken() {
        let mut plan = json!({"actors": [
            {"editor":{"group":u64::MAX}},
            {"editor":{"group":u64::MAX - 1}},
            {"editor":{"group":u64::MAX}},
            {"editor":{"group":1}}
        ]});
        let all = [0, 1, 2].map(|i| Place::row("actors", i));
        let rows = copies(&plan, &all);
        let new = put(
            &mut plan,
            rows,
            [0.; 3],
            false,
            Paste::Copy(&BTreeSet::new()),
        );
        let ids = || new.iter().map(|p| group(&plan, p)).collect::<Vec<_>>();
        assert_eq!(ids(), [Some(2), Some(3), Some(2)]);
        set_group(&mut plan, &new, true);
        assert!(new.iter().all(|p| group(&plan, p) == Some(4)));
    }

    #[test]
    fn a_missing_corner_owns_neither_tunnel_nor_contents() {
        let mut plan = json!({
            "rooms":[
                {"name":"corner","corners":[[0,0],[1024,0],[0,1024]],"bottom":0,"top":512},
                {"name":"shed","min":[640,0,640],"max":[1024,512,1024]},
                {"name":"yard","min":[1664,0,640],"max":[2240,512,1024]}
            ],
            "actors":[{"at":[576,0,576]},{"at":[512,0,512]},{"at":[100,600,100]}],
            "tunnels":[{"points":[[960,0,832],[1728,0,832]]}]
        });
        let [corner, shed, yard] = [0, 1, 2].map(|i| Place::row("rooms", i));
        let has = |all: &[Place]| copies(&plan, all).iter().any(|p| p.0 == "tunnels");
        assert!(has(&[shed, yard]));
        assert!(!has(&[corner, yard]));
        assert_eq!(
            with_inside(&plan, &[corner], &[]),
            [corner, Place::row("actors", 1)]
        );
        let end = |plan: &Value| plan["tunnels"][0]["points"][0].clone();
        shift_all(&mut plan, &[corner], [0., 0., 64.], false);
        assert_eq!(end(&plan), json!([960, 0, 832]));
        shift_all(&mut plan, &[shed], [0., 0., 64.], false);
        assert_eq!(end(&plan), json!([960, 0, 896]));
    }

    #[test]
    fn a_room_copy_has_its_own_contents() {
        let mut plan = plan();
        let hall = Place::row("rooms", 0);
        let copy = copies(&plan, &[hall]);
        put(
            &mut plan,
            copy,
            [4096.0, 0.0, 0.0],
            true,
            Paste::Copy(&BTreeSet::new()),
        );
        assert_eq!(plan["actors"][1]["at"], json!([4096, 0, 0]));
        assert_eq!(plan["actors"][1]["link"], "lift 2");
        assert_eq!(plan["pillars"][1]["at"], json!([4096, 0, 0]));
        assert_eq!(plan["start"]["at"], json!([0, 0, 0]));
        assert_eq!(plan["doors"].as_array().unwrap().len(), 1);
        let copy = copies(&plan, &[hall, Place::row("rooms", 1)]);
        put(
            &mut plan,
            copy,
            [0.0, 0.0, 4096.0],
            false,
            Paste::Copy(&BTreeSet::new()),
        );
        assert_eq!(plan["doors"][1]["from"], "hall 3");
        assert_eq!(plan["trims"][1]["room"], "yard 2");
    }

    #[test]
    fn a_tunnel_stays_attached_at_each_end() {
        let mut plan = plan();
        plan["tunnels"] = json!([{"points": [[0,0,0],[0,0,-64],[0,0,-128]]}]);
        let hall = Place::row("rooms", 0);
        let all = with_inside(&plan, &[hall], &[]);
        shift_all(&mut plan, &all, [16.0, 0.0, 0.0], false);
        assert_eq!(
            plan["tunnels"][0]["points"],
            json!([[16, 0, 0], [0, 0, -64], [0, 0, -128]])
        );
        let all = with_inside(&plan, &[hall, Place::row("rooms", 1)], &[]);
        shift_all(&mut plan, &all, [0.0, 32.0, 0.0], false);
        assert_eq!(
            plan["tunnels"][0]["points"],
            json!([[16, 32, 0], [0, 32, -64], [0, 32, -128]])
        );
    }

    #[test]
    fn a_room_takes_along_what_is_in_it() {
        let plan = json!({
            "start": {"at": [0, 0, 0]},
            "exit": {"at": [900, 0, 0]},
            "rooms": [
                {"name": "a", "min": [-512, 0, -512], "max": [512, 384, 512]},
                {"name": "b", "min": [640, 0, -512], "max": [1664, 384, 512]}
            ],
            "doors": [{"from": "a", "to": "b"}],
            "pits": [{"min": [-400, -200, -400], "max": [-300, 0, -300]}],
            "blocks": [
                {"min": [-32, -8, 100], "max": [32, 8, 160]},
                {"min": [500, 0, 0], "max": [900, 64, 64]}
            ],
            "lights": [{"at": [0, 383, 0]}, {"at": [1000, 200, 0]}, {"at": [0, 900, 0]}],
            "actors": [{"kind": "food_soda", "at": [-350, -200, -350]}],
            "movers": [{"kind": "vator", "parts": {"blocks": [
                {"min": [0, 0, 0], "max": [64, 8, 64], "turn": 30}
            ]}}]
        });
        let a = Place::row("rooms", 0);
        let found = |all: &[Place], but: &[Place]| {
            let found = with_inside(&plan, all, but);
            found.iter().map(Place::to_string).collect::<Vec<_>>()
        };
        let own = [
            "rooms[0]",
            "start",
            "pits[0]",
            "blocks[0]",
            "lights[0]",
            "actors[0]",
            "movers[0]",
        ];
        assert_eq!(found(&[a], &[]), own);
        let start = Place::whole("start");
        assert!(!found(&[a], &[start]).contains(&"start".to_owned()));
        assert_eq!(found(&[start], &[]), ["start"]);
    }

    #[test]
    fn a_thing_moves_with_all_its_points_and_nothing_else() {
        let mut plan = plan();
        let all = ["rooms[2]", "pillars[0]", "movers[0]"].map(|p| p.parse().unwrap());
        shift_all(&mut plan, &all, [8.0, 16.0, 0.5], false);
        assert_eq!(
            plan["rooms"][2]["corners"],
            json!([[2008, 0.5], [3008, 0.5], [2508, 900.5]])
        );
        assert_eq!(
            (&plan["rooms"][2]["bottom"], &plan["rooms"][2]["top"]),
            (&json!(16), &json!(916.5))
        );
        assert_eq!(
            plan["pillars"][0],
            json!({"at": [8, 16, 0.5], "height": 200, "radius": 64, "top": 32})
        );
        assert_eq!(
            plan["movers"][0]["parts"]["blocks"][0]["max"],
            json!([9, 17, 1.5])
        );
        assert_eq!(plan["movers"][0]["pivot"], json!([9, 18, 3.5]));
        assert_eq!(plan["movers"][0]["path"][0]["by"], json!([0, 100, 0]));
    }

    #[test]
    fn a_door_slides_along_its_wall_and_goes_with_both_rooms() {
        let mut plan = plan();
        let door = Place::row("doors", 0);
        assert_eq!(opening(&plan, &door), Some((0, 0.0)));
        shift_all(&mut plan, &[door], [64.0, 0.0, 300.0], true);
        assert_eq!(plan["doors"][0]["across"], json!(64));
        let rooms = [Place::row("rooms", 0), Place::row("rooms", 1)];
        shift_all(&mut plan, &rooms, [128.0, 0.0, 0.0], false);
        assert_eq!(plan["doors"][0]["across"], json!(192));
        shift_all(&mut plan, &rooms[..1], [64.0, 0.0, 0.0], false);
        assert_eq!(
            plan["doors"][0]["across"],
            json!(192),
            "one room alone does not take the door along"
        );
    }

    #[test]
    fn a_room_takes_its_doors_and_trims_along_when_it_goes() {
        let mut plan = plan();
        assert_eq!(
            remove(&mut plan, &[Place::row("rooms", 1), Place::whole("start")]),
            4
        );
        assert_eq!(plan["rooms"].as_array().unwrap().len(), 2);
        assert_eq!((&plan["doors"], &plan["trims"]), (&json!([]), &json!([])));
        assert!(plan.get("start").is_none());
        assert_eq!(
            remove(&mut plan, &["movers[0].parts.blocks[0]".parse().unwrap()]),
            1
        );
        assert_eq!(remove(&mut plan, &[Place::row("rooms", 9)]), 0);
    }

    #[test]
    fn a_copy_gets_names_of_its_own() {
        let mut plan = plan();
        let all: Vec<Place> = places(&plan)
            .into_iter()
            .filter(|p| p.list != "pillars")
            .collect();
        let rows = copies(&plan, &all);
        let new = put(
            &mut plan,
            rows,
            [0.0, 0.0, 4096.0],
            true,
            Paste::Copy(&BTreeSet::new()),
        );
        assert_eq!(new.len(), 8, "the start is there only once");
        assert_eq!(plan["rooms"][3]["name"], "hall 2");
        assert_eq!(
            (&plan["doors"][1]["from"], &plan["doors"][1]["to"]),
            (&json!("hall 2"), &json!("yard 2"))
        );
        assert_eq!(plan["trims"][1]["room"], "yard 2");
        assert_eq!(
            (&plan["movers"][1]["name"], &plan["actors"][1]["link"]),
            (&json!("lift 2"), &json!("lift 2"))
        );
        assert_eq!(plan["actors"][1]["editor"], json!({"group": 5}));
        assert_eq!(plan["rooms"][4]["editor"], json!({"group": 5}));
        assert_eq!(plan["rooms"][4]["min"], json!([-512, 0, 2944]));
        assert_eq!(mates(&plan, Place::row("actors", 1)).len(), 2);
        assert_eq!(
            free_name("hall 2", |n| n == "hall 2" || n == "hall 3"),
            "hall 4"
        );
        assert_eq!(free_name("7", |n| n == "7"), "7 2");
    }

    #[test]
    fn a_new_name_reaches_the_doors() {
        let mut plan = plan();
        rename_room(&mut plan, &Place::row("rooms", 1), "garden");
        assert_eq!(
            (&plan["rooms"][1]["name"], &plan["doors"][0]["to"]),
            (&json!("garden"), &json!("garden"))
        );
        assert_eq!(plan["trims"][0]["room"], "garden");
    }

    #[test]
    fn groups_live_in_the_notes_of_the_rows() {
        let mut plan = plan();
        let two = [Place::row("rooms", 0), Place::row("pillars", 0)];
        set_group(&mut plan, &two, true);
        assert_eq!(plan["pillars"][0]["editor"], json!({"group": 5}));
        assert_eq!(mates(&plan, two[1]), two);
        set_group(&mut plan, &two, false);
        assert!(plan["pillars"][0].get("editor").is_none());
    }
}
