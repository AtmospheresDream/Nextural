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
