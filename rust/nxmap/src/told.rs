use crate::check::{Problem, ZONES_MAX, check};
use crate::map::{Map, Zone};
use std::collections::{BTreeSet, HashSet};

const CALL: &str = "trigger(";
const HELPER: &str = "local QUARRY = ";

fn numbers(text: &str) -> impl Iterator<Item = i64> {
    let words = text.split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '_' | '.'));
    words.filter_map(|w| w.parse().ok()).filter(|n| *n > 0)
}

fn argument(rest: &str) -> &str {
    let mut deep = 1;
    let end = rest.find(|c| {
        deep += i32::from(c == '(') - i32::from(c == ')');
        deep == 0
    });
    &rest[..end.unwrap_or(rest.len())]
}

pub fn told(script: &str) -> BTreeSet<i64> {
    let mut out = BTreeSet::new();
    if script.starts_with(HELPER) {
        return out;
    }
    let mut unclear = false;
    for rest in script.split(CALL).skip(1) {
        let argument = Some(argument(rest)).filter(|a| !a.contains('['));
        let own: Vec<i64> = argument.into_iter().flat_map(numbers).collect();
        unclear |= own.is_empty();
        out.extend(own);
    }
    if unclear {
        out.extend(numbers(script));
    }
    out
}

pub fn told_in(scripts: &[(&str, &str)], map: &str) -> BTreeSet<i64> {
    let names = format!("scripts/names/{map}.luau");
    let own = scripts
        .iter()
        .filter(|s| !s.0.starts_with("scripts/names/") && !s.1.starts_with(HELPER));
    let mut out: BTreeSet<i64> = own.clone().flat_map(|s| told(s.1)).collect();
    let opens = |text: &str| [":open(", ":start("].iter().any(|call| text.contains(call));
    let opening: Vec<&str> = own.map(|s| s.1).filter(|s| opens(s)).collect();
    let words: HashSet<&str> = opening.iter().flat_map(|s| s.split('"')).collect();
    let sets = |name: &str| match name.trim_matches('"') {
        plain if plain.contains('"') => opening.iter().any(|s| s.contains(name)),
        plain => words.contains(plain),
    };
    let rows = scripts.iter().filter(|s| s.0 == names);
    for line in rows.flat_map(|s| s.1.lines()).take(2 * ZONES_MAX) {
        let Some((name, row)) = line.trim().split_once("] = {") else {
            continue;
        };
        if sets(name.trim_start_matches('['))
            && let Some((_, tag)) = row.split_once("tag = ")
        {
            out.extend(numbers(tag).next());
        }
    }
    out
}

pub fn check_told(map: &Map, told: &BTreeSet<i64>) -> Vec<Problem> {
    let start = map.zones.iter().find(|z| z.is("actor", "start"));
    let heard: BTreeSet<i64> = map.zones.iter().map(|z| z.tag).collect();
    let told: Vec<i64> = told.intersection(&heard).copied().collect();
    let Some(at) = start.map(|z| z.at).filter(|_| !told.is_empty()) else {
        return check(map);
    };
    let mut map = map.clone();
    let room = ZONES_MAX.saturating_sub(map.zones.len());
    map.zones
        .extend(told.into_iter().take(room).map(|sends| Zone {
            spec: "actor".into(),
            kind: "toastcounter".into(),
            at,
            sends,
            skill: 255,
            ..Zone::default()
        }));
    check(&map)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn set(all: &[i64]) -> BTreeSet<i64> {
        all.iter().copied().collect()
    }

    #[test]
    fn a_script_says_which_numbers_it_sets_off() {
        let two = "world.trigger(5)\n zt.trigger( \"71\" ) for i = 1, 9 do end";
        assert_eq!(told(two), set(&[5, 71]));
        let pick = "world.trigger(if gate == LAST then \"43\" else \"41\") wait(300)";
        assert_eq!(told(pick), set(&[41, 43]));
        assert_eq!(told("world.trigger(tostring(7))"), set(&[7]));
        assert_eq!(told("local n = 7 -- no call"), set(&[]));
    }

    #[test]
    fn a_number_behind_a_name_is_looked_for_in_the_whole_script() {
        assert_eq!(told("local GATE = 42\nworld.trigger(GATE)"), set(&[42]));
        let rows = "local FIELD = { { \"35\", \"36\" } }\nworld.trigger(FIELD[1][2])";
        assert!(told(rows).is_superset(&set(&[35, 36])));
        let twice = "local A = 9 world.trigger(5) world.trigger(5) world.trigger(\"5\")";
        assert_eq!(told(twice), set(&[5]));
    }

    #[test]
    fn a_thing_that_a_script_opens_by_its_name_counts_on_its_map() {
        let helper = "local QUARRY = 1\nworld.trigger(tostring(self.tag)) local x = 160";
        let names = "return {\n    [\"Gate\"] = { kind = \"xPathDest\", at = vector.create(0, 1, 2), tag = 12 },\n    [\"Brute\"] = { kind = \"beast_brute\", tag = 13 },\n}";
        let main = "map.thing(\"Gate\"):open()";
        let all = [
            ("scripts/map.luau", helper),
            ("scripts/names/hall.luau", names),
            ("scripts/hall.luau", main),
        ];
        assert_eq!(told_in(&all, "hall"), set(&[12]));
        assert_eq!(told_in(&all, "yard"), set(&[]));
        assert_eq!(told_in(&all[..2], "hall"), set(&[]));
    }

    #[test]
    fn a_door_that_waits_for_a_script_does_not_lock_the_exit() {
        let text = include_str!("../../../examples/two_rooms/plan.json");
        let mut plan: serde_json::Value = serde_json::from_str(text).unwrap();
        plan["doors"][0]["kind"] = "destpathvator_trig".into();
        plan["doors"][0]["tag"] = 7.into();
        let files = crate::map_files(&crate::Plan::from_json(&plan).unwrap()).unwrap();
        let map = crate::read_files(&files).unwrap();
        let locks = |all: &[i64]| {
            let found = check_told(&map, &set(all));
            found.iter().any(|p| p.code == "exit-behind-lock")
        };
        assert!(locks(&[]) && locks(&[6]) && !locks(&[7]));
    }
}
