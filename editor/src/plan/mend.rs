use super::fields;
use super::kinds::{EVERY_LEVEL, LEVELS};
use super::links;
use super::rows::{self, word};
use nxmap::{Geometry, Place, Problem, UNHEARD, Weight};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mend {
    Repair(&'static str),
    Put(&'static str, &'static str),
    Connect,
}

impl Mend {
    pub fn button(self) -> &'static str {
        match self {
            Mend::Repair(_) => "Repair",
            Mend::Put(..) => "Put one",
            Mend::Connect => "Connect",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Mend::Repair(words) => words,
            Mend::Put(..) => "Takes it into the hand: click where it belongs",
            Mend::Connect => "Click what sets it off",
        }
    }
}

const WAITS: &str = "waits";
const QUIET: &str = "It stops sending a signal nobody hears";
const LOOSE: &str = "It stops opening doors it is not connected to";
const GATE: &str = "It becomes a gate, which opens by a signal";
const NUMBER: &str = "It gets a free number for its signal";
const RIDE: &str = "It stops riding on a piece that is not there";
const LEAVES: &str = "It gets one leaf";
const TWICE: &str = "The second player start goes away";
const NAME: &str = "The name stays, in the place where it belongs";
const DOWN: &str = "It goes down to the floor";
const PANEL: &str = "It gets the door of the game that shows this key";

fn between<'a>(words: &'a str, from: &str, to: &str) -> &'a str {
    let rest = words.split_once(from).map_or("", |w| w.1);
    rest.split_once(to).map_or(rest, |w| w.0)
}

fn key(words: &str) -> Option<&'static str> {
    [
        ("red", "item_redkey"),
        ("green", "item_greenkey"),
        ("blue", "item_bluekey"),
    ]
    .into_iter()
    .find(|(tint, _)| words.contains(&format!("the {tint} key")))
    .map(|k| k.1)
}

pub fn of(plan: &Value, problem: &Problem) -> Option<Mend> {
    let place = problem.place.unwrap_or(Place::PLAN);
    let row = rows::row(plan, &place);
    let kind = row.map_or("", |r| word(r, "kind"));
    let linked = || {
        let link = row.map_or("", |r| word(r, "link"));
        let movers = plan.get("movers").and_then(Value::as_array);
        let mut movers = movers.into_iter().flatten();
        !link.is_empty() && !movers.any(|m| word(m, "name") == link)
    };
    match problem.code {
        "no-start" => Some(Mend::Put("start", "start")),
        "no-exit" => Some(Mend::Put("exit", "exit")),
        "key-missing" => key(&problem.message).map(|k| Mend::Put("actors", k)),
        "exit-locked" | "enemy-uncalled" | "enemy-unreached" | WAITS => Some(Mend::Connect),
        "tag-unheard" if row.is_some() => Some(Mend::Repair(QUIET)),
        "trigger-loose" if row.is_some() => Some(Mend::Repair(LOOSE)),
        "does-nothing" if kind == "keepdoor" => Some(Mend::Repair(GATE)),
        "two-starts" if place.list == "actors" => Some(Mend::Repair(TWICE)),
        "link" | "plan" if problem.key == "link" || problem.code == "link" => {
            linked().then_some(Mend::Repair(RIDE))
        }
        "plan" if problem.key == "tag" && kind == "destpathvator_trig" => {
            Some(Mend::Repair(NUMBER))
        }
        "plan" if problem.key == "leaves" => Some(Mend::Repair(LEAVES)),
        "plan" if problem.key == "name" && !matches!(place.list, "rooms" | "movers") => {
            row?.get("name").map(|_| Mend::Repair(NAME))
        }
        "thing-hangs" if row.is_some() => Some(Mend::Repair(DOWN)),
        "key-plain" if row.is_some() => Some(Mend::Repair(PANEL)),
        "plan" if problem.key == "start" && place == Place::PLAN && plan.get("start").is_none() => {
            Some(Mend::Put("start", "start"))
        }
        "plan" if problem.key == "exit" && place == Place::PLAN && plan.get("exit").is_none() => {
            Some(Mend::Put("exit", "exit"))
        }
        _ => None,
    }
}

pub fn repair(plan: &mut Value, problem: &Problem, told: &BTreeSet<i64>) {
    let Some(Mend::Repair(what)) = of(plan, problem) else {
        return;
    };
    let place = problem.place.unwrap_or(Place::PLAN);
    if what == TWICE {
        rows::remove_with(plan, &[place], told);
        return;
    }
    let fresh = links::free(plan, told);
    let Some(row) = rows::row_mut(plan, &place) else {
        return;
    };
    match what {
        NAME => {
            let name = rows::drop_stray_name(&place, row).filter(Value::is_string);
            if rows::note(row, "name").is_none() {
                rows::set_note(row, "name", name);
            }
            return;
        }
        DOWN => {
            let high = between(&problem.message, "hangs ", " above").parse();
            rows::shift(row, [0.0, -high.unwrap_or(0.0), 0.0]);
            return;
        }
        PANEL => {
            row["panel"] = json!(fields::key_panel(word(row, "kind")));
            return;
        }
        _ => {}
    }
    let Some(row) = row.as_object_mut() else {
        return;
    };
    match what {
        QUIET => {
            row.remove("sends");
        }
        LOOSE => {
            row.insert("sends".into(), json!(UNHEARD));
        }
        GATE => {
            row.insert("kind".into(), json!("destpathvator_trig"));
        }
        NUMBER => {
            row.insert("tag".into(), json!(fresh));
        }
        RIDE => {
            row.remove("link");
        }
        _ => {
            row.remove("leaves");
        }
    }
}

pub fn plain_keys(plan: &Value, geometry: &Geometry) -> Vec<Problem> {
    let doors = plan["doors"].as_array();
    let doors = doors.into_iter().flatten().enumerate();
    let plain = doors.filter(|(_, row)| fields::hides_its_key(row));
    plain
        .map(|(i, row)| {
            let tint = word(row, "kind").trim_start_matches("keydoor_");
            let place = Some(Place::row("doors", i));
            let leaf = geometry.movers.iter().find(|m| m.zone.place == place);
            Problem {
                weight: Weight::Warning,
                code: "key-plain",
                message: format!("nothing on it says that it needs the {tint} key"),
                at: leaf.map(|m| m.zone.at),
                place,
                key: String::new(),
            }
        })
        .collect()
}

pub fn alone(plan: &Value, told: &BTreeSet<i64>, found: &[Problem]) -> Vec<Problem> {
    let known = |place: &Place| {
        let mut own = found.iter().filter_map(|p| p.place);
        own.any(|p| Place { part: None, ..p } == *place)
    };
    let mut all = links::alone(plan, told);
    all.retain(|place| !known(place));
    let one = |place: Place| {
        let row = rows::row(plan, &place);
        let words = match row.map_or("", |r| word(r, "kind")) {
            _ if row.is_some_and(links::waiting) => "This enemy waits but nobody calls it.",
            "zone" => "No teleport leads here.",
            _ if place.list == "doors" => "Nothing opens it, so it stays shut.",
            _ if place.list == "movers" => "Nothing starts it.",
            _ => "Nothing sets it off.",
        };
        let at = row.and_then(|r| rows::numbers::<3>(r.get("at")));
        Problem {
            weight: Weight::Warning,
            code: WAITS,
            message: words.into(),
            at: at.map(|at| at.map(|v| v as f32)),
            place: Some(place),
            key: String::new(),
        }
    };
    all.into_iter().map(one).collect()
}

pub fn silent(plan: &Value, told: &BTreeSet<i64>) -> Vec<(Place, String)> {
    let mut all: BTreeMap<Place, i64> = BTreeMap::new();
    for (from, link) in links::every(plan) {
        let skill = rows::row(plan, &from).map(super::kinds::skill);
        *all.entry(link.at).or_default() |= skill.unwrap_or(EVERY_LEVEL);
    }
    let words = |(place, on): (Place, i64)| {
        let row = rows::row(plan, &place)?;
        let waits = links::waiting(row)
            || place.list == "exit"
            || word(row, "kind") == "destpathvator_trig";
        let by_script = row.get("tag").and_then(Value::as_i64);
        let selected = EVERY_LEVEL & super::kinds::skill(row);
        if links::waiting(row) && selected == 0 {
            return Some((place,"Choose a difficulty for this enemy. A sleeping enemy cannot appear on Not That Maxed.".into()));
        }
        let gone = selected & !on;
        if !waits || gone == 0 || by_script.is_some_and(|t| told.contains(&t)) {
            return None;
        }
        let names = LEVELS.iter().filter(|l| gone & l.1 != 0).map(|l| l.0);
        let names: Vec<&str> = names.collect();
        let does = if links::waiting(row) {
            "calls"
        } else if place.list == "exit" {
            "unlocks"
        } else {
            "opens"
        };
        let words = format!(
            "Nothing {does} it on {}: what should do it is not there on that difficulty.",
            names.join(", ")
        );
        Some((place, words))
    };
    all.into_iter().filter_map(words).collect()
}

pub fn words(problem: &Problem) -> String {
    let all = problem.message.as_str();
    let plain = match problem.code {
        WAITS => all,
        "enemy-uncalled" => "This enemy waits but nobody calls it.",
        "enemy-skill" => {
            "Choose a difficulty for this enemy. A sleeping enemy cannot appear on Not That Maxed."
        }
        "enemy-unreached" => {
            let on = between(all, " on ", ". Check");
            let missing = on
                .split(", ")
                .map(|name| {
                    LEVELS
                        .iter()
                        .find(|(title, _)| title.eq_ignore_ascii_case(name))
                        .map_or(name, |l| l.0)
                })
                .collect::<Vec<_>>();
            let skills = if missing.len() == LEVELS.len() {
                String::new()
            } else {
                format!(" on {}", missing.join(", "))
            };
            return format!(
                "The player cannot reach anything that calls this enemy{skills}. Check the locks, or connect something else."
            );
        }
        "enemy-overlap" => {
            "This enemy may appear inside the player. Move it away from what calls it."
        }
        "enemy-wall" => {
            "There is no room to appear here. Move the enemy clear of the wall or ceiling."
        }
        "enemy-close" => {
            "The player may see this enemy appear right before him. Put it behind something."
        }
        "jump-space" => {
            "Leave 64 units clear on either side and put the centre 96 above the floor."
        }
        "jump-overlap" => "Two jump nodes overlap. Leave at least 128 units between their centres.",
        "jump-nowhere" => {
            "No clear jump to here. Check the ceiling and look for a take-off 400 to 2000 units away."
        }
        "tag-unheard" => "Sets something off, but nothing listens to it.",
        "trigger-loose" => "Opens every door near it, because it is not connected to anything.",
        "exit-locked" => "Is locked, and nothing unlocks it.",
        "no-start" => "There is no player start.",
        "two-starts" => "There is more than one player start. The game uses the first.",
        "start-blocked" => "The player starts outside of the rooms or inside a wall.",
        "start-low" => "There is not enough room above the player start.",
        "no-exit" => "There is no exit, so the map never ends.",
        "exit-unreachable" if all.contains("sprint") => "The player gets there only with a sprint.",
        "exit-unreachable" => "The player cannot get here from the start.",
        "thing-outside" => "Has no floor below it: it is outside of the rooms or inside a wall.",
        "thing-unreachable" => "The player cannot walk here.",
        "unknown-kind" => "The game does not know this kind. Look at the spelling.",
        "hole" => "The map has a hole here, one can look out of it.",
        "no-floor" => "The player can fall out of the map here.",
        "key-missing" => match key(all) {
            Some("item_redkey") => "Needs the red key, and the map has none.",
            Some("item_greenkey") => "Needs the green key, and the map has none.",
            _ => "Needs the blue key, and the map has none.",
        },
        "key-locked" if all.contains("lies behind the door it opens") => {
            "This key lies behind the door it opens."
        }
        "key-locked" => "This key lies behind something that stays closed.",
        "key-unreached" if all.contains("generator") => {
            "The player finds no way to the generator that feeds this force field."
        }
        "key-unreached" => "The player finds no way to this key.",
        "key-plain" => {
            return format!(
                "Looks like a door without a key. The player cannot see that it needs the {} key.",
                between(all, "needs the ", " key")
            );
        }
        "thing-hangs" => {
            return format!(
                "Hangs {} above the floor. A jump is {} high.",
                between(all, "hangs ", " above"),
                between(all, "jump is ", " high")
            );
        }
        "lift-deaf" => "This lift hears only a switch, and something else calls it.",
        "lift-gone" => "Leaves without the player: what starts it is out of reach from it.",
        "exit-behind-lock" if all.contains("never opens") => {
            "Never opens, so the map cannot be finished."
        }
        "exit-behind-lock" if all.contains("waits for tag") => {
            "Nothing the player can reach opens it, so the map cannot be finished."
        }
        "exit-behind-lock" if all.contains("generator") => {
            "Nothing switches this force field off, so the map cannot be finished."
        }
        "exit-behind-lock" => "The map cannot be finished: nothing in reach unlocks the exit.",
        "does-nothing" if all.contains("keepdoor") => {
            "Never opens: a door of this kind does not listen to a signal."
        }
        "does-nothing" => "Does nothing in the game.",
        "lift-call" if all.contains("only a tag starts it") => "Nothing starts it.",
        "lift-call" if all.contains("nothing sends") => "Nothing starts it.",
        "lift-call" => "Cannot be called: what starts it is out of reach.",
        "door-low" => {
            return format!(
                "The way through is only {} high. The player needs {}.",
                between(all, " is ", " high"),
                between(all, "crouched and ", " standing")
            );
        }
        "door-narrow" => {
            return format!(
                "The way through is only {} wide. The player needs {}.",
                between(all, " is ", " wide"),
                between(all, "needs ", ".")
            );
        }
        "ammo-short" => {
            return format!(
                "Too little ammunition on {}: the enemies up to here have {} health, and what lies about does {} damage.",
                between(all, "health on ", ","),
                between(all, "enemies have ", " health"),
                between(all, "by then does ", " damage")
            );
        }
        _ => return cleaned(problem),
    };
    plain.into()
}

pub fn sentence(plan: &Value, problem: &Problem) -> String {
    let place = problem.place.filter(|p| *p != Place::PLAN);
    let words = words(problem);
    match place {
        Some(place) => format!("{}: {words}", super::title(plan, &place)),
        None => words,
    }
}

fn cleaned(problem: &Problem) -> String {
    let words = problem.message.as_str();
    let place = problem.place.filter(|p| *p != Place::PLAN);
    let head = place.map(|p| format!("{p}: ")).unwrap_or_default();
    let words = words.strip_prefix(&head).unwrap_or(words);
    let has = |part: &str| words.contains(part);
    let plain = if has("a level needs at least one room") {
        "Draw a room first."
    } else if has("is inside a solid part") {
        "Stands inside something solid. Put it beside it or on top."
    } else if has("is in a wall, or outside every room") {
        "Is in a wall or outside of the rooms. Put it in the air of a room."
    } else if has("hangs on the ceiling above the light") {
        "Has no ceiling above it to hang on."
    } else if has("is too steep to walk") {
        "A piece of it is too steep to walk."
    } else if has("is too sharp") {
        "A bend of it is too sharp."
    } else if has("hangs on the wall behind it") {
        "Has no wall behind it. Put it in front of a wall and turn it away from that wall."
    } else if has("need a wall between them") {
        "The two rooms do not face each other here. They need a wall between them."
    } else if has("needs the same floor height") {
        "The floors of the two rooms are not equally high. Join them with a corridor."
    } else if has("so it needs a `tag`") {
        "Waits for a signal, and nothing can send it one."
    } else if has("it has no size") || has("the shape is flat") {
        "Is flat or too thin to be seen."
    } else if has("`link` names") {
        "Rides on a moving piece that is not there."
    } else if has("two `leaves` go with") {
        "Two leaves go with a door that swings or moves to the side."
    } else if has("the strip does not fit") {
        "Does not fit between floor and ceiling."
    } else if has("`start` is missing") {
        "There is no player start."
    } else if has("`exit` is missing") {
        "There is no exit."
    } else {
        ""
    };
    if !plain.is_empty() {
        return plain.into();
    }
    let words = rounded(words);
    let mut letters = words.chars();
    let first = letters.next().map(|c| c.to_uppercase().to_string());
    first.unwrap_or_default() + &letters.collect::<String>()
}

fn rounded(words: &str) -> String {
    let mut out = String::new();
    for (i, part) in words.split('`').enumerate() {
        if i % 2 == 1 {
            out.push_str(part);
            continue;
        }
        for token in part.split_inclusive([' ', ',', ']', ')']) {
            let number = token.trim_matches([' ', ',', '[', ']', '(', ')']);
            if number.contains('.')
                && let Ok(value) = number.parse::<f64>()
            {
                let short = format!("{value:.2}");
                let short = short.trim_end_matches('0').trim_end_matches('.');
                out.push_str(&token.replace(number, if short == "-0" { "0" } else { short }));
            } else {
                out.push_str(token);
            }
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn plan() -> Value {
        json!({
            "start": {"at": [0, 0, 0]},
            "exit": {"at": [0, 0, -400], "angle": 180},
            "rooms": [{"name": "a", "min": [-512, 0, -512], "max": [512, 384, 512]},
                {"name": "b", "min": [640, 0, -512], "max": [1664, 384, 512]}],
            "doors": [{"from": "a", "to": "b", "kind": "keepdoor", "tag": 4}],
            "actors": [{"kind": "switch_8", "at": [0, 0, 400], "sends": 9},
                {"kind": "food_soda", "at": [100, 0, 0], "link": "gone", "name": "Drink"}]
        })
    }

    #[test]
    fn checker_numbers_are_short_and_names_stay_as_written() {
        assert_eq!(
            rounded("at [1024.0, 384.126, -128.0] in `Bay 2.001`"),
            "at [1024, 384.13, -128] in Bay 2.001"
        );
    }

    #[test]
    fn a_repair_takes_the_problem_away() {
        let mut plan = plan();
        let none = BTreeSet::new();
        let find = |plan: &Value| nxmap::inspect(plan, &[]);
        let mut mended = 0;
        for _ in 0..9 {
            let all = find(&plan);
            let next = all
                .iter()
                .find(|p| matches!(of(&plan, p), Some(Mend::Repair(_))));
            let Some(problem) = next else {
                break;
            };
            repair(&mut plan, problem, &none);
            let known = |p: &Problem| (p.code, p.place, p.key.clone());
            let same = |p: &Problem| known(p) == known(problem);
            assert!(!find(&plan).iter().any(same), "{problem:?}");
            mended += 1;
        }
        assert!(mended >= 4, "{mended}: {:?}", find(&plan));
        assert_eq!(
            rows::note(&plan["actors"][1], "name"),
            Some(&json!("Drink"))
        );
        assert!(plan["actors"][1].get("name").is_none());
        assert_eq!(plan["doors"][0]["kind"], "destpathvator_trig");
        assert!(plan["actors"][1].get("link").is_none());
        assert!(plan["actors"][0].get("sends").is_none());
    }

    #[test]
    fn a_missing_room_names_all_that_hangs_outside() {
        let mut plan = plan();
        plan["lights"] = json!([{"at": [0, 200, 0]}, {"at": [1000, 200, 0]}]);
        plan["exit"] = json!({"at": [1600, 0, 0], "angle": 270});
        plan["actors"] = json!([{"kind": "food_soda", "at": [1100, 0, 0]}]);
        plan["rooms"].as_array_mut().unwrap().pop();
        plan["doors"] = json!([]);
        let found = nxmap::inspect(&plan, &[]);
        let places: Vec<_> = found.iter().filter_map(|p| p.place).collect();
        for place in [
            Place::row("lights", 1),
            Place::whole("exit"),
            Place::row("actors", 0),
        ] {
            assert!(places.contains(&place), "{place}: {found:?}");
        }
        assert_eq!(places.len(), 3, "{found:?}");
        assert!(found.iter().all(|p| !words(p).contains('[')), "{found:?}");
    }

    #[test]
    fn a_gate_whose_enemies_are_missing_is_told() {
        let mut plan = plan();
        let none = BTreeSet::new();
        plan["doors"][0]["kind"] = json!("destpathvator_trig");
        plan["actors"] = json!([
            {"kind": "beast_brute", "at": [0, 0, 0], "sends": 4, "skill": 252},
            {"kind": "beast_brute", "at": [0, 0, 100], "sends": 4, "skill": 253}
        ]);
        let all = silent(&plan, &none);
        assert_eq!(all.len(), 1);
        assert!(
            all[0].1.starts_with("Nothing opens it on Pushover: "),
            "{all:?}"
        );
        assert!(silent(&plan, &BTreeSet::from([4])).is_empty());
        plan["actors"][1]["skill"] = json!(255);
        assert!(silent(&plan, &none).is_empty());
    }

    #[test]
    fn a_map_without_an_end_offers_one() {
        let mut plan = plan();
        plan.as_object_mut().unwrap().remove("exit");
        let all = nxmap::inspect(&plan, &[]);
        let put = all.iter().filter_map(|p| of(&plan, p));
        assert!(put.into_iter().any(|m| m == Mend::Put("exit", "exit")));
        assert!(all.iter().all(|p| !words(p).contains('`')), "{all:?}");
    }
}
