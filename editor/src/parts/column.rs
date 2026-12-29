use super::Part;
use super::browser::{self, Browser};
use super::find::Find;
use super::hand::Hand;
use super::pieces::Pieces;
use super::shelf::Shelf;
use super::things::Things;
use super::values::Values;
use crate::commands::Do;
use crate::desk::{Desk, Pane, Tool};
use crate::files::Files;
use crate::look::{Theme, Tint, view};
use crate::paint::{Area, area};
use crate::plan::{Class, Place};
use crate::tools::draft::noun;
use crate::ui::Ui;
use serde_json::Value;

pub const WIDE: f32 = 212.0;

#[derive(Default)]
pub struct Shared {
    pub tab: usize,
    pub texture: String,
    pub used: f32,
    pub options: f32,
    pub more: [bool; 3],
    pub shares: bool,
    pub whole: bool,
    pub open: Option<usize>,
    pub kind: usize,
    pub group: usize,
    pub find: String,
    pub fresh: Option<(Place, Value)>,
    pub stock: super::stock::Stock,
    pub links: crate::view::links::Links,
}

#[derive(Default)]
pub struct Column {
    hand: Hand,
    values: Values,
    shelf: Shelf,
    pieces: Pieces,
    browser: Browser,
    find: Find,
    things: Things,
    last: (Tool, Vec<Place>, Vec<(Place, String)>),
}

impl Column {
    fn comes(&mut self, desk: &mut Desk) {
        let (tool, places, sides) = &self.last;
        let taken = desk.tool != *tool && desk.tool != Tool::Select && !browser::waits(desk);
        let (now, walls) = (desk.doc.chosen(), desk.doc.chosen_sides());
        let some = !now.is_empty() || !walls.is_empty();
        let chosen = some && (now != places || walls != sides);
        if taken || chosen {
            desk.column.tab = 0;
        }
        if desk.tool != *tool || now != places || walls != sides {
            self.last = (desk.tool, now.to_vec(), walls.to_vec());
        }
    }

    fn parts(&mut self) -> [&mut dyn Part; 6] {
        [
            &mut self.hand,
            &mut self.values,
            &mut self.shelf,
            &mut self.pieces,
            &mut self.browser,
            &mut self.find,
        ]
    }

    fn plain(&mut self, ui: &mut Ui, area_: Area, desk: &mut Desk) {
        let mut rest = area_;
        let above = ui.look().theme == Theme::Above;
        let lists = has_list(desk) && !is_left(ui);
        let picks = lists && matches!(desk.tool, Tool::Thing | Tool::Texture);
        desk.column.shares = picks;
        if !above && !lists {
            let high = self.things.high(desk).min((rest.h * 0.5).round());
            let part = rest.top(high);
            self.things.show(ui, part, 0, desk);
        }
        let used = desk.column.used;
        let some = !desk.doc.chosen().is_empty()
            || !desk.doc.chosen_sides().is_empty()
            || desk.column.fresh.is_some()
            || desk.sample;
        let room = if lists {
            let part = match rest.h {
                ..300.0 => 0.0,
                _ if picks && !some => 0.0,
                _ if picks => rest.h * 0.55,
                _ => (rest.h - self.pieces.high() - 8.0).max(rest.h * 0.55),
            };
            rest.top(used.min(part.round()))
        } else {
            rest
        };
        let page = usize::from(!some || desk.column.tab == 1);
        if room.h > 0.0 {
            let name = ["values", "values.map"][page];
            ui.scroll(name, room, used, |ui, room, off| {
                let whole = area(room.x, room.y - off, area_.w, used.max(room.h));
                self.values.show(ui, whole, page, desk);
            });
        }
        if desk.column.used != used {
            ui.again();
        }
        if lists {
            self.lists(ui, rest, desk);
        }
        self.find.show(ui, area_, 0, desk);
    }

    fn lists(&mut self, ui: &mut Ui, area_: Area, desk: &mut Desk) {
        ui.paint.clip(area_);
        match desk.tool {
            Tool::Thing => self.shelf.show(ui, area_, 0, desk),
            Tool::Texture => self.browser.show(ui, area_, 0, desk),
            _ => {
                let line = ui.look().line;
                let mut room = area_;
                room.top(8.0);
                ui.paint
                    .across(area_.x + 16.0, area_.y + 2.0, area_.w - 32.0, line);
                self.pieces.show(ui, room, 0, desk);
            }
        }
        ui.paint.unclip();
    }
}

pub const LISTS: usize = 1;

pub fn is_left(ui: &Ui) -> bool {
    ui.look().theme == Theme::Inside && ui.size[1] >= 900.0
}

pub fn has_list(desk: &Desk) -> bool {
    match desk.tool {
        Tool::Thing | Tool::Texture => true,
        Tool::Select => desk.pane == Some(Pane::Script),
        _ => false,
    }
}

pub const GROUPS: [(&str, Class, Tint); 7] = [
    ("Rooms", Class::Room, view::ROOM),
    ("Blocks", Class::Block, view::SOLID),
    ("Doors, switches", Class::Door, view::DOOR),
    ("Enemies", Class::Enemy, view::ENEMY),
    ("Pick-ups", Class::Item, view::ITEM),
    ("Triggers", Class::Trigger, view::TRIGGER),
    ("Lights", Class::Light, view::LIGHT),
];

pub fn shown_name(words: &str) -> String {
    let first = words.split([' ', ',']).next().unwrap_or("");
    format!("shown.{}", first.to_lowercase())
}

pub fn shown(ui: &mut Ui, area_: Area, desk: &mut Desk) {
    let classic = ui.look().is_classic();
    let shown = &mut desk.shown;
    let left = [
        &mut shown.rooms,
        &mut shown.blocks,
        &mut shown.doors,
        &mut shown.enemies,
        &mut shown.items,
        &mut shown.triggers,
        &mut shown.lights,
    ];
    let right: [(usize, &str, Option<Tint>, &mut bool); 5] = [
        (0, "Names", None, &mut shown.names),
        (1, "Sizes", None, &mut shown.sizes),
        (2, "Connections", Some(view::LINK), &mut shown.links),
        (4, "Lighting", None, &mut shown.lighting),
        (5, "Textures", None, &mut shown.textures),
    ];
    let [near, far, high] = if classic {
        [9.0, 122.0, 18.0]
    } else {
        [4.0, 168.0, 26.0]
    };
    let left = left.into_iter().enumerate().map(|(i, on)| {
        let (words, _, tint) = GROUPS[i];
        (near, i, words, Some(tint), on)
    });
    let right = right.into_iter().map(|(i, w, t, on)| (far, i, w, t, on));
    for (x, i, words, tint, on) in left.chain(right) {
        let at = [area_.x + x, area_.y + 7.0 + i as f32 * high];
        if ui.check(&shown_name(words), at, words, *on, tint) {
            *on = !*on;
        }
    }
    if classic {
        let tint = ui.look().line;
        ui.paint.across(area_.x, area_.y + 138.0, area_.w, tint);
    }
}

impl Part for Column {
    fn tick(&mut self, ui: &mut Ui, desk: &mut Desk, files: &mut Files) {
        crate::view::links::tick(desk);
        self.comes(desk);
        for part in self.parts() {
            part.tick(ui, desk, files);
        }
    }

    fn show(&mut self, ui: &mut Ui, area_: Area, slot: usize, desk: &mut Desk) {
        if slot == LISTS {
            self.lists(ui, area_, desk);
            return;
        }
        if !ui.look().is_classic() {
            self.plain(ui, area_, desk);
            return;
        }
        let mut rest = area_;
        if !matches!(desk.tool, Tool::Thing | Tool::Texture) {
            let part = rest.top(92.0);
            self.hand.show(ui, part, 0, desk);
        }
        let part = rest.top(140.0);
        shown(ui, part, desk);
        let first = match &desk.column.fresh {
            Some((place, row)) => format!("New {}", noun(place.list, row)),
            None => "Selected".into(),
        };
        if let Some(tab) = ui.tabs(
            "column",
            rest.top(23.0),
            &[&first, "Map"],
            desk.column.tab,
            false,
        ) {
            desk.column.tab = tab;
        }
        let page = desk.column.tab;
        let used = desk.column.used;
        let picks = desk.tool == Tool::Texture && browser::waits(desk);
        let script = page == 0 && desk.tool == Tool::Select && desk.pane == Some(Pane::Script);
        let pieces = script.then(|| {
            let half = (rest.h * 0.5).round();
            let high = if desk.sample {
                half
            } else {
                self.pieces.high().min(half)
            };
            rest.bottom(high)
        });
        let shelf = page == 0 && matches!(desk.tool, Tool::Thing | Tool::Texture) || picks;
        let room = if shelf && desk.tool == Tool::Thing && !desk.sample {
            rest.top((rest.h * 0.5).round().min(190.0))
        } else if shelf {
            rest.top(used.min((rest.h * 0.6).round()))
        } else {
            rest
        };
        ui.scroll(
            ["values", "values.map"][page.min(1)],
            room,
            used,
            |ui, room, off| {
                let whole = area(room.x, room.y - off, room.w, used.max(room.h));
                self.values.show(ui, whole, page, desk);
            },
        );
        if desk.column.used != used {
            ui.again();
        }
        if page == 0 || picks {
            ui.paint.clip(rest);
            match desk.tool {
                Tool::Thing => self.shelf.show(ui, rest, 0, desk),
                Tool::Texture => self.browser.show(ui, rest, 0, desk),
                _ => {}
            }
            ui.paint.unclip();
        }
        if let Some(room) = pieces {
            ui.paint.clip(room);
            self.pieces.show(ui, room, 0, desk);
            ui.paint.unclip();
        }
        self.find.show(ui, area_, 0, desk);
    }

    fn over(&mut self, ui: &mut Ui, desk: &mut Desk) {
        for part in self.parts() {
            part.over(ui, desk);
        }
    }

    fn order(&mut self, id: Do, ui: &mut Ui, desk: &mut Desk, files: &mut Files) -> bool {
        let mut parts = self.parts().into_iter();
        parts.any(|part| part.order(id, ui, desk, files))
    }
}
