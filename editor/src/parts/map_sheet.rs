use super::stock::{self, Ask, Names};
use super::values::{self, skin};
use crate::desk::Desk;
use crate::doc::manifest::MapRow;
use crate::paint::Area;
use crate::plan::{fields, rows, size};
use crate::ui::{Number, Sheet, Ui};
use serde_json::{Value, json};

const DAY: &str =
    r#"{"light": [0.5, 0.55, 0.65], "sun": [1, 0.9, 0.7], "angle": 45, "height": 50}"#;
const DIM: [f64; 3] = [0.12; 3];

pub fn change(desk: &mut Desk, file: &str, words: &str, goes_on: bool, f: impl FnOnce(&mut Value)) {
    if desk.doc.map() == Some(file) {
        if goes_on {
            desk.doc.change_on(words, f);
        } else {
            desk.doc.change(words, f);
        }
        return;
    }
    let done = desk.doc.plan_in(file).and_then(|plan| {
        let mut plan = Value::clone(&plan);
        f(&mut plan);
        desk.doc.write(words, goes_on, file, &plan.to_string())
    });
    if let Err(why) = done {
        desk.say(&why);
    }
}

fn colour(sheet: &mut Sheet, label: &str, now: [f64; 3], own: bool) -> Option<[f64; 3]> {
    let most = now.iter().copied().fold(1.0, f64::max);
    let small = now.map(|v| (v / most * 255.0).round() as u8);
    let new = sheet.colour(label, small, own)?;
    Some(new.map(|v| f64::from(v) / 255.0))
}

fn percent() -> Number<'static> {
    Number {
        unit: "%",
        step: 1.0,
        least: 0.0,
        most: 100.0,
        places: 1,
    }
}

fn lighting(sheet: &mut Sheet, plan: &Value, file: &str, desk: &mut Desk, room: Area) {
    let kinds = [
        "off",
        "old",
        "normal",
        "high",
        "zlightmap",
        "game",
        "quarry",
    ];
    let now = plan["lighting"].as_str().unwrap_or("quarry");
    let chosen = kinds.iter().position(|k| *k == now);
    let names = [
        "Off",
        "Old style",
        "Normal",
        "High",
        "Zortch",
        "Game",
        "Quarry",
    ];
    let label = if sheet.ui.look().is_classic() {
        "Lighting"
    } else {
        "Quality"
    };
    sheet.about = match now {
        "off" => "Even light at full brightness.",
        "old" => "Hard shadows. Light does not bounce.",
        "normal" => "Soft shadows and coloured bounce light.",
        "high" => "Finer shadows. Takes longer to finish.",
        "zlightmap" => "The original Zortch light.",
        "game" => "Older light with a steady falloff.",
        _ => "The earlier Quarry light with soft shadows.",
    };
    if let Some(i) = sheet.choice(label, &names, chosen, false, now != "normal")
        && Some(i) != chosen
    {
        change(desk, file, "Change lighting", false, |plan| {
            plan["lighting"] = json!(kinds[i]);
        });
    }
    if matches!(now, "normal" | "high") {
        let usual = f64::from(nxmap::Plan::DEFAULT_REFLECTIONS);
        let strength = plan["reflections"].as_f64().unwrap_or(usual);
        let kind = Number {
            places: 0,
            ..percent()
        };
        if let Some((_, value)) =
            sheet.numbers("Reflections", &[strength], &kind, strength != usual)
        {
            change(desk, file, "Change reflections", false, |plan| {
                plan["reflections"] = json!(value.round() as u8);
            });
        }
    }
    let words = match now {
        "off" => "Even light at full brightness.",
        "old" => "Hard shadows and no reflected light.",
        "normal" => "Soft shadows and coloured light from nearby surfaces.",
        "high" => "Finer light and shadows. Takes longer to finish.",
        "zlightmap" => {
            "As in the maps of the game, after zlightmap by Mutantleg. Lamps fade evenly."
        }
        "game" => {
            "An older form of the Zortch light. Lamps fade evenly, and walls give no light back."
        }
        _ => "As in maps made with older versions of Quarry. Walls give some light back.",
    };
    if !sheet.ui.look().is_classic() {
        return;
    }
    let dim = sheet.ui.look().dim;
    for line in sheet.ui.wrap(words, room.w - 16.0) {
        sheet.ui.say([room.x + 8.0, sheet.y + 1.0], &line, dim);
        sheet.y += 18.0;
    }
}

fn ambient(sheet: &mut Sheet, plan: &Value, file: &str, desk: &mut Desk) {
    let now = size::point(plan, "ambient").unwrap_or(DIM);
    let own = plan.get("ambient").is_some();
    let strong = now.iter().copied().fold(0.0, f64::max);
    let tint = if strong > 0.0 {
        now.map(|v| v / strong)
    } else {
        [1.0; 3]
    };
    let mut new = None;
    let shown = [strong * 100.0];
    let label = sheet.next_label();
    sheet.ui.name("values.base-light.label", label);
    if let Some((_, value)) = sheet.numbers("Base light", &shown, &percent(), own) {
        new = Some((false, tint.map(|v| v * value / 100.0)));
    }
    if let Some(tint) = colour(sheet, "Its colour", tint, own) {
        new = Some((true, tint.map(|v| v * strong)));
    }
    if let Some((goes_on, light)) = new {
        change(desk, file, "Change the base light", goes_on, |plan| {
            plan["ambient"] = json!(light.map(rows::number));
        });
    }
}

fn daylight(sheet: &mut Sheet, plan: &Value, file: &str, desk: &mut Desk) {
    let day = plan.get("sky").filter(|s| s.is_object());
    if sheet.check("Daylight", day.is_some(), day.is_some()) {
        let on = day.is_none();
        change(desk, file, "Turn daylight on or off", false, |plan| {
            let new = on.then(|| serde_json::from_str(DAY).unwrap_or_default());
            fields::put(plan, "sky", new);
        });
        return;
    }
    let Some(day) = day else {
        return;
    };
    let mut new: Option<(bool, &str, Value)> = None;
    for (label, key, default) in [
        ("Sky light", "light", [0.35, 0.4, 0.5]),
        ("Sun", "sun", [0.0; 3]),
    ] {
        if key == "light" && size::fades_evenly(plan) {
            continue;
        }
        let now = size::point(day, key).unwrap_or(default);
        if let Some(tint) = colour(sheet, label, now, true) {
            new = Some((true, key, json!(tint.map(rows::number))));
        }
    }
    let angle = size::value(day, "angle", 0.0);
    if let Some(value) = sheet.angle("Sun from", angle, angle != 0.0) {
        new = Some((true, "angle", rows::number(value)));
    }
    for (label, key, usual, least, most) in [
        ("Sun height", "height", 50.0, 1.0, 90.0),
        ("Soft edges", "soft", 2.0, 0.0, 45.0),
    ] {
        if key == "soft" && size::fades_evenly(plan) {
            continue;
        }
        let now = size::value(day, key, usual);
        let kind = Number {
            least,
            most,
            ..Number::default()
        };
        if let Some((_, value)) = sheet.numbers(label, &[now], &kind, now != usual) {
            new = Some((false, key, rows::number(value)));
        }
    }
    if let Some((goes_on, key, value)) = new {
        change(desk, file, "Change the daylight", goes_on, |plan| {
            plan["sky"][key] = value;
        });
    }
}

pub fn names(sheet: &mut Sheet, name: &str, row: &MapRow, desk: &mut Desk) {
    let section = format!("map {}", row.id);
    let mut new: Option<(&str, &str, String)> = None;
    let line = sheet.row("Title", 1, false);
    let style = crate::ui::Field {
        hint: &row.id,
        bare: true,
        live: true,
        ..Default::default()
    };
    if let Some(words) = sheet
        .ui
        .field(&format!("{name}.title"), line, &row.title, &style)
    {
        new = Some(("Change the title", "title", words));
    }
    let ask = Ask {
        sheet: name,
        label: "Music",
        names: Names::Music,
        now: &row.music,
        usual: "default",
        changed: !row.music.is_empty(),
    };
    if let Some(words) = stock::row(sheet, &ask, desk) {
        new = Some(("Change the music", "bgm", words));
    }
    let (sky, plane) = match row.sky.split_once(' ') {
        Some((sky, rest)) => (sky, rest.trim()),
        None => (row.sky.as_str(), ""),
    };
    let ask = Ask {
        label: "Sky",
        names: Names::Skies,
        now: sky,
        usual: "default",
        changed: !sky.is_empty(),
        ..ask
    };
    if let Some(words) = stock::row(sheet, &ask, desk) {
        let words = if words.is_empty() || plane.is_empty() {
            words
        } else {
            format!("{words} {plane}")
        };
        new = Some(("Change the sky", "sky", words));
    }
    if let Some((words, key, value)) = new
        && let Err(why) = desk.doc.set(words, &section, key, value.trim())
    {
        desk.say(&why);
    }
}

pub fn show(ui: &mut Ui, name: &str, room: Area, desk: &mut Desk, file: &str) -> f32 {
    let row = desk.doc.map_row().cloned();
    let plan = match desk.doc.map() {
        Some(map) if map == file => desk.doc.plan().clone(),
        _ => match desk.doc.plan_in(file) {
            Ok(plan) => plan,
            Err(why) => {
                let dim = ui.look().dim;
                ui.say([room.x + 8.0, room.y + 6.0], &why, dim);
                return 26.0;
            }
        },
    };
    let mut sheet = Sheet::new(ui, name, room);
    let classic = sheet.ui.look().is_classic();
    if !classic {
        sheet.section("General", false);
    }
    if let Some(row) = &row {
        names(&mut sheet, name, row, desk);
    }
    if !classic {
        let on = plan["compact"].as_bool().unwrap_or_default();
        if sheet.check("Optimise", on, on) {
            change(desk, file, "Change how the map is drawn", false, |plan| {
                plan["compact"] = Value::Bool(!on);
            });
        }
        let stream = plan["stream"].as_bool().unwrap_or_default();
        if sheet.check("Load in parts", stream, stream) {
            change(desk, file, "Change how surfaces load", false, |plan| {
                plan["stream"] = Value::Bool(!stream);
            });
        }
        sheet.section("Light", false);
    }
    lighting(&mut sheet, &plan, file, desk, room);
    ambient(&mut sheet, &plan, file, desk);
    daylight(&mut sheet, &plan, file, desk);
    sheet.section("Default textures", false);
    let used = values::used(&plan);
    let every = rows::word(&plan, "texture");
    for (label, key, usual) in [
        ("Walls", "wall", "tile514"),
        ("Floor", "floor", "tile157"),
        ("Ceiling", "ceiling", "tile124"),
    ] {
        let now = plan.get(key).and_then(Value::as_str);
        let own = now.is_some_and(|n| n != usual);
        let usual = if every.is_empty() { usual } else { every };
        if let Some(new) = skin(&mut sheet, label, now, usual, own, &used, desk) {
            change(desk, file, "Change a default texture", false, |plan| {
                fields::put(plan, key, new.map(|n| json!(n)));
            });
        }
    }
    sheet.ends() - room.y
}
