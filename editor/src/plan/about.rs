const ROWS: &[(&str, &str)] = &[
    (
        "Name",
        "The name you see in the lists. A script finds the thing by it.",
    ),
    (
        "Kind",
        "What stands here. Another kind of the same family can take its place.",
    ),
    (
        "Runs",
        "How the platform goes: to and fro, once, or round and round.",
    ),
    (
        "Id",
        "The short name of the mod. The game and the list of mods know it by this.",
    ),
    (
        "Version",
        "Make it higher for each new ZIP, so that all know which one is newer.",
    ),
    ("Author", "Who made it. The game shows it beside the title."),
    (
        "About",
        "A sentence or two for the players, about what waits for them.",
    ),
    (
        "Film of",
        "The map that the short film for the mod page is made in.",
    ),
    ("Difficulty", "On which difficulties it is in the game."),
    ("Starts", "What it does until something calls it."),
    (
        "Size",
        "How long it is from side to side, from front to back, and up.",
    ),
    (
        "Place",
        "Where its lowest corner or its middle is in the map: across, deep and up.",
    ),
    (
        "Middle",
        "Where its middle is in the map. Its box is turned, so it has no lowest corner.",
    ),
    (
        "Angle",
        "Which way it looks, in degrees. Drag the small dial or type a number.",
    ),
    ("From", "Where it begins: across, deep and up."),
    ("To", "Where it ends: across, deep and up."),
    ("Up", "How high it stands above the floor of the map."),
    ("Width", "How wide it is, in units."),
    ("Height", "How high it is, in units."),
    ("Above floor", "How far its lower edge is above the floor."),
    (
        "Position",
        "Where in the wall the middle of the opening is.",
    ),
    ("Thickness", "How thick it is from one face to the other."),
    ("Radius", "How far it reaches from its middle to its side."),
    (
        "At the top",
        "How wide it is at the top. Zero makes a point.",
    ),
    ("Sides", "How many sides it has. More sides look rounder."),
    ("Step", "How high one step of the stairs is."),
    ("Ramp", "A ramp where the floor climbs, without steps."),
    (
        "Arch",
        "How high the round top of the opening is. Zero leaves it flat.",
    ),
    ("Opens", "How the door opens, and what it needs for that."),
    ("Moves", "Which way the door goes when it opens."),
    (
        "Leaves",
        "How many leaves the door has. Two go with one that swings or slides aside.",
    ),
    ("Hinge", "On which side the door hangs."),
    (
        "Pane",
        "Whether there is glass in the window. A shot breaks it.",
    ),
    ("Takes", "How long the way takes, in seconds."),
    ("Waits", "How long it waits before it goes on, in seconds."),
    (
        "Goes",
        "How far it goes from where it stands: across, deep and up.",
    ),
    ("Turns", "By how many degrees it turns on its way."),
    (
        "Rides on",
        "The lift or moving block that carries it along.",
    ),
    (
        "Walls",
        "The texture on the walls. Click to choose another one.",
    ),
    (
        "Floor",
        "The texture on the floor. Click to choose another one.",
    ),
    (
        "Ceiling",
        "The texture on the ceiling. Click to choose another one.",
    ),
    ("Texture", "The texture on it. Click to choose another one."),
    ("Open sky", "Takes the ceiling away, so one sees the sky."),
    (
        "Walls up to",
        "Above this height the walls show the sky too.",
    ),
    (
        "Frame",
        "A rim around the opening, as on the doors of the game.",
    ),
    ("Rim width", "How wide the rim is around the opening."),
    ("Rim depth", "How far the rim stands out of the wall."),
    (
        "Rim skin",
        "The texture on the rim. Click to choose another one.",
    ),
    (
        "Colour",
        "The colour of the light. Click to choose another one.",
    ),
    (
        "Brightness",
        "How bright it is. 100 percent is the usual light.",
    ),
    ("Reaches", "How far the light falls, in units."),
    ("Lamp", "Whether a lamp is seen where the light is."),
    ("Glow", "Whether a glow is seen around the light."),
    ("Glows", "Whether this side is bright in the dark too."),
    ("Gives", "What comes out of it."),
    ("How many", "How many it holds or counts."),
    ("Needs", "How much of it the player must have."),
    ("Repeats", "Whether it happens each time, or only once."),
    ("Shows", "How much one sees of it. Zero hides it."),
    ("Speed", "How fast it moves when it goes."),
    ("Sound", "The sound it plays. Click to hear and choose one."),
    (
        "Music",
        "The music that plays from here on. Click to hear and choose one.",
    ),
    (
        "Shift",
        "Moves the picture on the side: to the right and up.",
    ),
    ("Turn", "Turns the picture on the side, in degrees."),
    ("Selected", "What is chosen in the map."),
    ("Title", "The title that players see."),
    (
        "Sky",
        "The sky behind the map. Click to choose another one.",
    ),
    ("Next map", "The map that comes after the exit of this one."),
    (
        "Optimise",
        "Group nearby surfaces and split long rooms so the game can hide more of the map.",
    ),
    (
        "Load in parts",
        "On large maps, send visible surfaces to the graphics card as you move.",
    ),
    ("Lighting", "Which way the light of the map is made."),
    (
        "Reflections",
        "At 0%, dry surfaces reflect nothing and water and glass stay as they are.",
    ),
    (
        "Base light",
        "The light that is everywhere, also where no lamp shines.",
    ),
    ("Its colour", "The colour of the light that is everywhere."),
    ("Daylight", "Light that falls through the open sky."),
    ("Sky light", "The soft light that comes from the whole sky."),
    ("Sun", "The colour of the sun. Black means no sun."),
    ("Sun from", "From which side the sun shines, in degrees."),
    (
        "Sun height",
        "How high the sun stands. 90 is straight above.",
    ),
    ("Soft edges", "How soft the edges of the shadows are."),
    ("Fog", "The colour of the fog in the distance."),
    (
        "Goes to",
        "Where it takes the player. The arrow picks a place in a view.",
    ),
    (
        "Sets off",
        "What happens then. The arrow picks a thing in a view.",
    ),
    ("Waits for", "What must happen before it does something."),
    (
        "Locked",
        "What the player must do first. The arrow picks a thing in a view.",
    ),
    ("Message", "What the player reads when it happens."),
    ("when", "Whether one is enough, or all of them are needed."),
    ("with", "The others that belong to the same connection."),
];

const TIE: &str = "A connection. Click the name to go there, or the arrow to pick another one.";

pub fn of(label: &str) -> &'static str {
    let label = label.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ');
    let row = ROWS.iter().find(|r| r.0 == label);
    row.map_or(TIE, |r| r.1)
}

pub fn thing(list: &str) -> &'static str {
    match list {
        "rooms" => "A room, cut out of the rock. Each of its walls can be chosen alone.",
        "pits" => "A hole in the floor of a room.",
        "tunnels" => "A way cut through the rock, from one place to another.",
        "corridors" => "A way from one room to another. Where the floors differ it climbs.",
        "doors" => "A door in the wall between two rooms.",
        "windows" => "An opening in a wall. One sees through it, but cannot walk through.",
        "stairs" => "Steps to walk up.",
        "ramps" => "A slope to walk up.",
        "pillars" => "A pillar from the floor up.",
        "walls" => "A wall that stands in a room.",
        "blocks" | "hulls" => "A solid block. One can stand on it and hide behind it.",
        "props" => "A thing made of several blocks.",
        "trims" => "A strip along the walls.",
        "lights" => "A light. Pull its ring in a view to let it reach farther.",
        "start" => "Here the player stands when the map begins.",
        "exit" => "A button on the wall. The player presses it with E and has finished the map.",
        "movers" => "A part that moves, or that breaks.",
        "triggers" => "Something happens when the player walks in here.",
        _ => "Click a row to read what it is for.",
    }
}

pub fn is_known(label: &str) -> bool {
    ROWS.iter().any(|r| r.0 == label)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{Place, fields, kinds};
    use serde_json::json;
    use std::collections::HashSet;

    #[test]
    fn a_row_has_one_whole_sentence() {
        let mut seen = HashSet::new();
        for (label, says) in ROWS {
            assert!(seen.insert(label), "{label} twice");
            assert!(
                says.ends_with('.') && (21..82).contains(&says.len()),
                "{label}"
            );
        }
    }

    #[test]
    fn every_row_of_properties_has_a_sentence() {
        let mut missing = HashSet::new();
        for list in [
            "rooms",
            "pits",
            "tunnels",
            "corridors",
            "doors",
            "windows",
            "stairs",
            "ramps",
            "pillars",
            "walls",
            "blocks",
            "hulls",
            "props",
            "trims",
            "lights",
            "start",
            "exit",
            "movers",
            "triggers",
            "actors",
        ] {
            let place = Place::row(list, 0);
            let kinds = kinds::KINDS.iter().map(|k| k.kind).chain([""]);
            for kind in kinds {
                let more = json!({ "kind": kind, "sky": "canyon", "path": [], "lift": 1, "link": 1, "angle": 0 });
                for row in [json!({ "kind": kind }), more] {
                    for field in fields::of(&place, &row) {
                        if field.says.is_empty() && !is_known(field.label) {
                            missing.insert(field.label.to_owned());
                        }
                    }
                }
            }
        }
        for text in [
            include_str!("../parts/values.rs"),
            include_str!("../parts/map_sheet.rs"),
            include_str!("../parts/sides.rs"),
            include_str!("../parts/campaign.rs"),
            include_str!("../parts/share.rs"),
        ] {
            for call in text.split("sheet.").skip(1) {
                let Some((name, rest)) = call.split_once('(') else {
                    continue;
                };
                let Some(label) = rest.trim_start().strip_prefix('"') else {
                    continue;
                };
                let label = label.split('"').next().unwrap_or_default();
                let heads = ["section", "button"].contains(&name);
                if !heads && label.starts_with(char::is_uppercase) && !is_known(label) {
                    missing.insert(label.into());
                }
            }
        }
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn a_numbered_row_says_what_the_first_one_says() {
        assert_eq!(of("Goes 2"), of("Goes"));
        assert_eq!(of("Death of"), TIE);
    }
}
