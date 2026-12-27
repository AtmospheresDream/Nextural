use super::manifest;
use crate::plan::{rows, size};
use serde_json::{Value, json};

pub struct Start {
    pub title: &'static str,
    pub about: &'static str,
    pub sky: &'static str,
    pub plan: &'static str,
}

pub fn fresh(text: &str, template: bool) -> Result<String, String> {
    let text = text.trim_start_matches('\u{feff}');
    let mut plan: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if !plan.is_object() {
        return Err("A map needs a plan.".into());
    }
    plan["lighting"] = json!("game");
    if template
        && let Some([room]) = plan["rooms"].as_array().map(Vec::as_slice)
        && let Some(bounds) = size::limits("rooms", room)
        && let Some([lamp]) = plan["lights"].as_array_mut().map(Vec::as_mut_slice)
    {
        let (high, radius) = size::room_light(bounds);
        lamp["at"][1] = rows::number(high);
        lamp["radius"] = rows::number(radius);
        lamp["power"] = rows::number(size::ROOM_POWER);
    }
    nxmap::rewrite(text, &plan)
}

const fn start(title: &'static str, about: &'static str, plan: &'static str) -> Start {
    Start {
        title,
        about,
        sky: "",
        plan,
    }
}

pub const ALL: [Start; 8] = [
    start(
        "Empty",
        "An empty map. A short guide helps with the first room.",
        include_str!("../../starts/empty.json"),
    ),
    start(
        "One room",
        "A lamp, a start and an exit. The rest is yours.",
        include_str!("../../starts/room.json"),
    ),
    start(
        "Two rooms",
        "A door, three enemies, stairs to the way out.",
        include_str!("../../../examples/two_rooms/plan.json"),
    ),
    start(
        "Key and door",
        "The way out needs the red key from the store.",
        include_str!("../../starts/key.json"),
    ),
    Start {
        title: "Under the sky",
        about: "A yard between rocks, with sun and a house.",
        sky: "canyon plane",
        plan: include_str!("../../starts/yard.json"),
    },
    start(
        "Corridor fight",
        "One long way with two niches and a guard room.",
        include_str!("../../../docs/design/corridor.json"),
    ),
    start(
        "Arena",
        "Four pillars, a terrace, and gates that open.",
        include_str!("../../../docs/design/arena.json"),
    ),
    start(
        "Locked in",
        "Nobody leaves before the last enemy is dead.",
        include_str!("../../../docs/design/lockin.json"),
    ),
];

pub fn title_ok(title: &str) -> String {
    let plain = |c: &char| matches!(c, ' '..='~') && !matches!(c, '"' | '\\');
    let title = nxmap::letters::plain(title.trim());
    let title: String = title.chars().filter(plain).take(48).collect();
    title.trim().into()
}

pub fn section(text: &str, id: &str, title: &str, sky: &str) -> String {
    let name = format!("map {id}");
    let text = manifest::set(text, &name, "title", title);
    manifest::set(&text, &name, "sky", sky)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn every_start_can_be_built_and_finished() {
        for start in &ALL {
            let text = fresh(start.plan, true).unwrap();
            let plan: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(plan["lighting"], "game");
            if plan["rooms"] == json!([]) {
                continue;
            }
            let found = crate::live::faults(&plan, &[].into(), &[]);
            let words: Vec<&str> = found.iter().map(|p| p.message.as_str()).collect();
            assert!(words.is_empty(), "{}: {words:?}", start.title);
        }
    }

    #[test]
    fn copying_a_map_keeps_its_lamps() {
        let text = ALL[1].plan;
        let mut old: Value = serde_json::from_str(text).unwrap();
        let copy: Value = serde_json::from_str(&fresh(text, false).unwrap()).unwrap();
        old["lighting"] = json!("game");
        assert_eq!(copy, old);
    }
}
