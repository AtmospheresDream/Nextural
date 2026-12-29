use super::values::{choice, skin};
use crate::desk::Desk;
use crate::paint::Area;
use crate::plan::faces::{self, Few};
use crate::plan::rows;
use crate::tools::texture;
use crate::ui::{Sheet, Ui};
use std::collections::BTreeSet;

#[derive(Default)]
pub struct Sides {
    made: (u64, u64),
    words: String,
    texture: String,
    usual: String,
    own: bool,
    glows: Option<usize>,
}

const GLOWS: [(&str, Option<bool>); 3] = [
    ("like its texture", None),
    ("yes", Some(true)),
    ("no", Some(false)),
];

fn one(all: BTreeSet<String>) -> String {
    if all.len() > 1 {
        "mixed".into()
    } else {
        all.into_iter().next().unwrap_or_default()
    }
}

impl Sides {
    fn read(&mut self, desk: &Desk) {
        let made = (desk.doc.version(), desk.doc.picks());
        if self.made == made && !self.words.is_empty() {
            return;
        }
        self.made = made;
        let plan = desk.doc.plan();
        let sides = desk.doc.chosen_sides();
        let places: Vec<_> = sides.iter().map(|s| s.0).collect();
        let few = Few::new(plan, &places);
        let (mut now, mut usual) = (BTreeSet::new(), BTreeSet::new());
        let mut glows = BTreeSet::new();
        self.own = false;
        for (place, side) in sides {
            let part = few.sheets(place, side).first().map(|s| s.normal);
            let part = faces::part(part.unwrap_or([1.0, 0.0, 0.0]));
            let normal = faces::inherits(plan, place, part).unwrap_or_default();
            let own = faces::entry(plan, place, side).map(|e| rows::word(e, "texture"));
            let own = own.filter(|w| !w.is_empty());
            self.own |= own.is_some();
            now.insert(own.map_or_else(|| normal.clone(), str::to_owned));
            usual.insert(normal);
            glows.insert(faces::glows(plan, place, side));
        }
        self.words = match sides {
            [(place, side)] => format!("{}, {side}", desk.title(place)),
            _ => format!("{} sides", sides.len()),
        };
        (self.texture, self.usual) = (one(now), one(usual));
        self.glows = glows
            .first()
            .filter(|_| glows.len() == 1)
            .and_then(|g| GLOWS.iter().position(|e| e.1 == *g));
    }

    pub fn show(&mut self, ui: &mut Ui, room: Area, used: &[String], desk: &mut Desk) -> f32 {
        self.read(desk);
        let ink = ui.look().ink;
        let mut sheet = Sheet::new(ui, "values", room);
        if sheet.ui.look().is_classic() {
            sheet.says("Selected", &[(&self.words, ink)], "", "", false);
        }
        let (now, usual) = (self.texture.as_str(), self.usual.as_str());
        let pick = skin(
            &mut sheet,
            "Texture",
            Some(now),
            usual,
            self.own,
            used,
            desk,
        );
        let sides = desk.doc.chosen_sides().to_vec();
        match pick {
            Some(Some(name)) => {
                desk.column.texture = name;
                texture::put_on_chosen(desk);
            }
            Some(None) => desk.doc.change("Take the texture off", |plan| {
                for (place, side) in &sides {
                    if let Some(mut entry) = faces::entry(plan, place, side).cloned() {
                        if let Some(fields) = entry.as_object_mut() {
                            fields.remove("texture");
                        }
                        faces::put_entry(plan, place, side, entry);
                    }
                }
            }),
            None => {}
        }
        let names = GLOWS.map(|g| g.0);
        let own = self.glows != Some(0);
        let pick = choice(&mut sheet, "Glows", &names, self.glows, !own, own, "mixed");
        if let Some((_, on)) = pick.and_then(|i| GLOWS.get(i)) {
            desk.doc.change("Change the glow of a side", |plan| {
                for (place, side) in &sides {
                    faces::set_glows(plan, place, side, *on);
                }
            });
        }
        sheet.ends() - room.y
    }
}
