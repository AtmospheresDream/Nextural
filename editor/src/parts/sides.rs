use super::values::{Line, choice, line_of, skin};
use crate::desk::Desk;
use crate::keys;
use crate::paint::{Area, area};
use crate::plan::{Place, class};
use crate::tools::sides::{self, Look};
use crate::ui::{Number, Sheet, Ui, WHOLE};
use crate::view::wire::tint;

#[derive(Default)]
pub struct Sides {
    made: (u64, u64),
    words: String,
    list: Vec<Line>,
    look: Option<Look>,
}

const GLOWS: [(&str, Option<bool>); 3] = [
    ("like its texture", None),
    ("yes", Some(true)),
    ("no", Some(false)),
];
const SHIFT: Number = Number {
    step: 8.0,
    least: -8192.0,
    most: 8192.0,
    ..WHOLE
};
const SIZE: Number = Number {
    step: 32.0,
    least: 1.0,
    most: 16384.0,
    ..WHOLE
};
const MOST: usize = 24;

impl Sides {
    fn read(&mut self, desk: &Desk) {
        let made = (desk.doc.version(), desk.doc.picks());
        if self.made == made && self.look.is_some() {
            return;
        }
        self.made = made;
        self.words = sides::title(desk);
        self.look = Some(sides::read(desk));
        let line = |(place, side): &(Place, String)| {
            Some(Line {
                tint: tint(class(place, desk.doc.row(place)?)),
                words: sides::said(desk, place, side),
                more: desk.title(place),
                place: *place,
            })
        };
        let all = desk.doc.chosen_sides().iter().take(MOST);
        self.list = all.filter_map(line).collect();
    }

    pub fn show(&mut self, ui: &mut Ui, room: Area, used: &[String], desk: &mut Desk) -> f32 {
        self.read(desk);
        let Some(look) = self.look.clone() else {
            return 0.0;
        };
        let ink = ui.look().ink;
        let mut sheet = Sheet::new(ui, "values", room);
        if sheet.ui.look().is_classic() {
            sheet.says("Selected", &[(&self.words, ink)], "", "", false);
        }
        let new = !sheet.ui.look().is_classic();
        if new {
            sheet.section("Texture", false);
        }
        let mixed = || "mixed".to_owned();
        let now = look.texture.clone().unwrap_or_else(mixed);
        let usual = look.usual.clone().unwrap_or_else(mixed);
        let pick = skin(
            &mut sheet,
            "Texture",
            Some(&now),
            &usual,
            look.own,
            used,
            desk,
        );
        if let Some(pick) = pick {
            if let Some(name) = &pick {
                desk.column.texture.clone_from(name);
            }
            sides::put_texture(desk, pick.as_deref());
        }
        let or = |v: Option<f64>| v.unwrap_or(f64::NAN);
        let shift = look.shift.map(or);
        let own = shift != [0.0; 2];
        if new {
            sheet.heads(&["right", "up"]);
        }
        if let Some((i, to)) = sheet.numbers("Shift", &shift, &SHIFT, own) {
            sides::set_shift(desk, i, to);
        }
        if new {
            sheet.heads(&["across", "up"]);
            sheet.about = "How large the picture is on the side, in units: across and up.";
        }
        if let Some((i, to)) = sheet.numbers("Size", &look.size.map(or), &SIZE, false) {
            sides::set_size(desk, i, to);
        }
        if let Some(to) = sheet.angle("Turn", or(look.turn), look.turn != Some(0.0)) {
            sides::set_turn(desk, to);
        }
        let names = GLOWS.map(|g| g.0);
        let glows = look
            .glows
            .and_then(|on| GLOWS.iter().position(|g| g.1 == on));
        let own = glows != Some(0);
        let pick = choice(&mut sheet, "Glows", &names, glows, !own, own, "mixed");
        if let Some((_, on)) = pick.and_then(|i| GLOWS.get(i)) {
            sides::set_glows(desk, *on);
        }
        if matches!(
            desk.doc.kept()["lighting"].as_str(),
            Some("normal" | "high")
        ) && !look.sky
        {
            let levels = emissions(look.emission);
            let labels: Vec<_> = levels
                .iter()
                .map(|n| match n {
                    None => "Texture".to_owned(),
                    Some(0) => "None".to_owned(),
                    Some(n) => format!("{n}%"),
                })
                .collect();
            let names: Vec<_> = labels.iter().map(String::as_str).collect();
            let picked = look
                .emission
                .and_then(|v| levels.iter().position(|&n| n == v));
            sheet.about = "Light this side casts on nearby surfaces. Texture uses the usual strength for this picture.";
            if let Some(i) = choice(
                &mut sheet,
                "Gives light",
                &names,
                picked,
                picked == Some(0),
                picked != Some(0),
                "mixed",
            ) {
                sides::set_emission(desk, levels[i]);
            }
            finish(&mut sheet, desk, &look);
        }
        if look.sky {
            let line = sheet.ui.look().dim;
            sheet.says("Open sky", &[("hides the texture", line)], "", "", false);
        }
        let mut y = sheet.ends();
        let count = desk.doc.chosen_sides().len();
        if count > 1 {
            let mut sheet = Sheet::new(ui, "values", area(room.x, y, room.w, room.h));
            let title = match count - self.list.len() {
                0 => "Sides".to_owned(),
                more => format!("Sides, and {more} more"),
            };
            sheet.section(&title, false);
            let shut = sheet.is_shut();
            y = sheet.ends();
            if shut {
                return y - room.y;
            }
            if let Some((i, _)) = line_of(ui, room, &mut y, "Sides", &self.list) {
                let one = desk.doc.chosen_sides()[i].clone();
                sides::choose(desk, one.0, &one.1, keys::ctrl(ui.mods));
                ui.again();
            }
        }
        y - room.y
    }
}

fn emissions(value: Option<Option<u16>>) -> Vec<Option<u16>> {
    let mut levels = vec![
        None,
        Some(0),
        Some(25),
        Some(50),
        Some(100),
        Some(200),
        Some(400),
    ];
    if let Some(Some(n)) = value
        && !levels.contains(&Some(n))
    {
        levels.push(Some(n));
        levels.sort_unstable();
    }
    levels
}

#[test]
fn a_custom_emission_is_selectable() {
    assert!(emissions(Some(Some(131))).contains(&Some(131)));
}

fn finish(sheet: &mut Sheet, desk: &mut Desk, look: &Look) {
    const PROPERTIES: [(&str, &str, &str); 2] = [
        (
            "reflection",
            "Reflection",
            "How much of the room this side reflects. Choose 0% for a dry surface.",
        ),
        (
            "roughness",
            "Roughness",
            "Higher values blur the reflection. Choose a low value for smooth glass or still water.",
        ),
    ];
    for ((key, label, tip), value) in PROPERTIES.into_iter().zip(look.finish) {
        let mut options = vec![None];
        options.extend([0, 5, 10, 15, 20, 30, 40, 50, 60, 70, 80, 90, 100].map(Some));
        if let Some(Some(n)) = value
            && !options.contains(&Some(n))
        {
            options.push(Some(n));
            options.sort_unstable();
        }
        let words: Vec<_> = options
            .iter()
            .map(|v| v.map_or_else(|| "like its texture".into(), |n| format!("{n}%")))
            .collect();
        let names: Vec<_> = words.iter().map(String::as_str).collect();
        let chosen = value.and_then(|v| options.iter().position(|o| *o == v));
        sheet.about = tip;
        if let Some(pick) = choice(
            sheet,
            label,
            &names,
            chosen,
            chosen == Some(0),
            chosen != Some(0),
            "mixed",
        ) {
            sides::set_finish(desk, key, options[pick].map(|v| v as u8));
        }
    }
}
