use crate::check::{Problem, ZONES_MAX, check_all, check_with_senders, first_few};
use crate::map::{Map, Zone};
use std::collections::{BTreeSet, HashSet};

const CALL: &str = "trigger(";
const HELPER: &str = "local QUARRY = ";

fn numbers(text: &str) -> impl Iterator<Item = i64> {
    let words = text.split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '_' | '.' | '-'));
    words
        .filter_map(|w| w.parse::<i32>().ok())
        .filter(|n| *n != 0)
        .map(i64::from)
}

fn long_string(text: &str) -> Option<(&str, &str)> {
    let start = text.strip_prefix('[')?;
    let rest = start.trim_start_matches('=');
    let body = rest.strip_prefix('[')?;
    let close = format!("]{}]", &start[..start.len() - rest.len()]);
    Some(body.split_once(&close).unwrap_or((body, "")))
}

fn opens_gate(mut before: &str, mut after: &str) -> bool {
    for token in ["(", "thing", ".", "map", "(", "control", ".", "world"] {
        let Some(rest) = before.trim_end().strip_suffix(token) else {
            return false;
        };
        before = rest;
    }
    if before.ends_with(|c: char| c == '_' || c.is_ascii_alphanumeric()) {
        return false;
    }
    for token in [")", ".", "entity", ","] {
        let Some(rest) = after.trim_start().strip_prefix(token) else {
            return false;
        };
        after = rest;
    }
    ["\"open\"", "'open'", "\"keep_open\"", "'keep_open'"]
        .iter()
        .any(|action| {
            after
                .trim_start()
                .strip_prefix(action)
                .is_some_and(|end| end.trim_start().starts_with(')'))
        })
}

fn code<'a>(mut script: &'a str, names: &mut HashSet<&'a str>) -> String {
    let mut out = String::with_capacity(script.len());
    let mut quoted = Vec::new();
    while let Some(c) = script.chars().next() {
        if let Some(note) = script.strip_prefix("--") {
            script = long_string(note).map_or_else(
                || note.split_once(['\r', '\n']).map_or("", |p| p.1),
                |p| p.1,
            );
            out.push(' ');
            continue;
        }
        let rest = &script[c.len_utf8()..];
        let (word, after) = if matches!(c, '"' | '\'' | '`') {
            let mut escape = false;
            let end = rest.find(|ch| {
                let closes = !escape && ch == c;
                escape = !escape && ch == '\\';
                closes
            });
            let Some(end) = end else { break };
            (&rest[..end], &rest[end + 1..])
        } else if let Some(long) = long_string(script) {
            long
        } else {
            if c == '(' {
                out.truncate(out.trim_end().len());
            }
            out.push(c);
            script = rest;
            continue;
        };
        if opens_gate(&out, after) {
            names.insert(word);
        }
        quoted.push(word);
        out.push('"');
        if !word.starts_with('+') && word.parse::<i32>().is_ok() {
            out.push_str(word);
        }
        out.push('"');
        script = after;
    }
    if out.contains(":open(") || out.contains(":start(") {
        names.extend(quoted);
    }
    out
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
    sent(script, &mut HashSet::new())
}

fn sent<'a>(script: &'a str, names: &mut HashSet<&'a str>) -> BTreeSet<i64> {
    let mut out = BTreeSet::new();
    if script.starts_with(HELPER) {
        return out;
    }
    let script = code(script, names);
    let mut unclear = false;
    let parts = script.split(CALL);
    for (before, rest) in parts.clone().zip(parts.skip(1)) {
        if before.ends_with(|c: char| c == '_' || c.is_ascii_alphanumeric()) {
            continue;
        }
        let arg = argument(rest).trim();
        if let Some(literal) = arg.strip_prefix('"').and_then(|a| a.strip_suffix('"'))
            && !literal.contains('"')
        {
            out.extend(numbers(literal));
            continue;
        }
        let argument = Some(arg).filter(|a| !a.contains('['));
        let own: Vec<i64> = argument.into_iter().flat_map(numbers).collect();
        unclear |= own.is_empty();
        out.extend(own);
    }
    if unclear {
        out.extend(numbers(&script));
    }
    out
}

pub fn told_in(scripts: &[(&str, &str)], map: &str) -> BTreeSet<i64> {
    let names = format!("scripts/names/{map}.luau");
    let own = scripts
        .iter()
        .filter(|s| !s.0.starts_with("scripts/names/") && !s.1.starts_with(HELPER));
    let mut words = HashSet::new();
    let mut out: BTreeSet<i64> = own.flat_map(|s| sent(s.1, &mut words)).collect();
    let rows = scripts.iter().filter(|s| s.0 == names);
    for line in rows.flat_map(|s| s.1.lines()).take(2 * ZONES_MAX) {
        let Some((name, row)) = line.trim().split_once("] = {") else {
            continue;
        };
        if let Some(name) = name.strip_prefix("[\"").and_then(|s| s.strip_suffix('"'))
            && words.contains(name)
            && let Some((_, tag)) = row.split_once("tag = ")
        {
            out.extend(numbers(tag).next());
        }
    }
    out
}

pub fn check_told(map: &Map, told: &BTreeSet<i64>) -> Vec<Problem> {
    first_few(check_told_all(map, told))
}

pub(crate) fn check_told_all(map: &Map, told: &BTreeSet<i64>) -> Vec<Problem> {
    if told.is_empty() || map.zones.len() > ZONES_MAX {
        return check_all(map);
    }
    let start = map.zones.iter().find(|z| z.is("actor", "start"));
    let heard: BTreeSet<i64> = map.zones.iter().map(|z| z.tag).collect();
    let told: Vec<i64> = told.intersection(&heard).copied().collect();
    let Some(at) = start.map(|z| z.at).filter(|_| !told.is_empty()) else {
        return check_all(map);
    };
    let mut playing = map.clone();
    playing.zones.extend(told.into_iter().map(|sends| Zone {
        spec: "actor".into(),
        kind: "toastcounter".into(),
        at,
        sends,
        skill: 255,
        ..Zone::default()
    }));
    check_with_senders(map, &playing)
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
    fn a_call_in_a_comment_or_string_cannot_unlock_a_gate() {
        let script = r#"-- world.trigger("41")
            --[=[ world.trigger("42") ]=]
            print('world.trigger("43")')
            world.trigger("44")"#;
        assert_eq!(told(script), set(&[44]));
        let named = r#"["Gate"] = { kind = "xPathDest", tag = 12 },"#;
        let all = [
            ("scripts/names/a.luau", named),
            ("scripts/a.luau", "-- map.thing(\"Gate\"):open()"),
        ];
        assert!(told_in(&all, "a").is_empty());
    }

    #[test]
    fn a_trigger_keeps_the_sign_of_its_tag() {
        assert_eq!(told("world.trigger(\"-7\")"), set(&[-7]));
        assert_eq!(told("world.trigger(\"-2147483648\")"), set(&[-2147483648]));
        assert!(told("world.trigger(\"2147483648\")").is_empty());
    }

    #[test]
    fn an_invalid_tag_does_not_send_the_wait_time() {
        for tag in ["0", "-0", "2147483648", "+7", "7.5", "no tag"] {
            let script = format!("wait(30) world.trigger(\"{tag}\")");
            assert_eq!(told(&script), set(&[]), "{tag}");
        }
    }

    #[test]
    fn a_different_function_ending_in_trigger_does_not_send_a_tag() {
        let script = "local function reset_trigger(n) end reset_trigger(7)";
        assert_eq!(told(script), set(&[]));
    }

    #[test]
    fn a_space_before_the_bracket_still_calls_the_trigger() {
        assert_eq!(told("world.trigger ( '7' )"), set(&[7]));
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
        for action in ["open", "keep_open"] {
            let script = format!(
                r#"world.control(map.thing("Gate").entity, "{action}")
world.control(map.thing("Brute").entity, "close")"#
            );
            let rules = [all[1], ("scripts/hall.luau", script.as_str())];
            assert_eq!(told_in(&rules, "hall"), set(&[12]));
        }
    }

    #[test]
    fn a_script_needs_no_spare_zone_to_unlock_an_exit() {
        let text = include_str!("../../../examples/two_rooms/plan.json");
        let mut plan: serde_json::Value = serde_json::from_str(text).unwrap();
        plan["exit"]["tag"] = 7.into();
        let files = crate::map_files(&crate::Plan::from_json(&plan).unwrap()).unwrap();
        let mut map = crate::read_files(&files).unwrap();
        map.zones.resize(ZONES_MAX, Zone::default());
        let found = check_told(&map, &set(&[7]));
        assert!(found.is_empty(), "{found:?}");
        map.zones.push(Zone::default());
        assert!(
            check_told(&map, &set(&[7]))
                .iter()
                .any(|p| p.code == "limit")
        );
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
