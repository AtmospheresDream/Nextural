use super::places;
use super::{CHAPTERS as ALL, FIRST, ORDER, WALK, over};
use crate::commands::Do;
use crate::desk::Desk;
use crate::keys::{ENTER, PAD_ENTER};
use crate::paint::{Area, area};
use crate::ui::{List, Ui};

pub const CHAPTERS: &str = "tour.chapters";
pub const FINDS: &str = "tour.where";

const ROW: f32 = 22.0;
const FOOT: f32 = 34.0;

fn rows(ui: &mut Ui, name: &str, room: Area, chosen: &mut usize, all: &[(&str, bool)]) -> bool {
    let look = ui.look();
    let list = List {
        high: ROW,
        count: all.len(),
        chosen: Some(*chosen),
        lined: false,
    };
    ui.paint.fill(room, look.field);
    ui.paint.frame(room, look.line2);
    let entered = ui.pressed_in(name, &[ENTER, PAD_ENTER]);
    let pick = ui.list(name, room.shrink(1.0), &list, |ui, i, row, _| {
        let (words, done) = all[i];
        if done {
            ui.tick([row.x + 6.0, row.y + 4.0], look.ink);
        }
        ui.say([row.x + 28.0, row.y + 3.0], words, look.ink);
    });
    let Some(pick) = pick else {
        return entered;
    };
    *chosen = pick.row;
    pick.x.is_some()
}

pub fn chapters(ui: &mut Ui, desk: &mut Desk) {
    if !ui.is_open(CHAPTERS) {
        return;
    }
    let all = ORDER.map(|i| (ALL[i].title, desk.tour.has(i)));
    let ends = desk.tour.at == Some(over()) && desk.tour.is_open(desk);
    let more = (1..WALK).filter(|i| desk.tour.has(*i)).count();
    let says = match (ends, more) {
        (true, 0) => "That was your first map. What do you want to do next?",
        (true, 3) if desk.tour.has(super::RULES) => {
            "That was the whole tour. You can see any part of it again."
        }
        (true, _) => "What do you want to do next?",
        _ if desk.facts.map && !desk.tour.is_open(desk) => {
            "The tour has a map of its own. Only the ZIP lesson uses yours."
        }
        _ => "Where do you want to begin?",
    };
    let free = ORDER.iter().position(|i| !desk.tour.has(*i)).unwrap_or(0);
    let mut chosen = desk.tour.row.unwrap_or(free);
    let (mut goes, mut shut, mut find) = (false, false, false);
    let high = ROW * all.len() as f32 + 2.0;
    let size = [400.0, 26.0 + 20.0 + 26.0 + high + FOOT];
    ui.dialog(CHAPTERS, "The tour", size, |ui, room| {
        let look = ui.look();
        ui.say([room.x, room.y], says, look.ink);
        let list = area(room.x, room.y + 26.0, room.w, high);
        goes = rows(ui, "tour.go", list, &mut chosen, &all);
        let y = room.y + room.h - 24.0;
        let words = "Where do I find ...?";
        let wide = ui.whole(words) + 24.0;
        let some = desk.facts.map;
        find = ui.button("tour.find", area(room.x, y, wide, 24.0), words, some);
        let last = area(room.x + room.w - 80.0, y, 80.0, 24.0);
        shut = ui.button("tour.close", last, "Close", true);
    });
    desk.tour.row = Some(chosen);
    if goes || shut || find {
        ui.close(CHAPTERS);
        desk.tour.row = None;
        ui.again();
    }
    if goes {
        let chapter = ORDER[chosen];
        if chapter == FIRST && desk.tour.is_whole(desk) {
            desk.tour.forgets();
        }
        desk.tour.asks = Some(chapter);
        desk.order(Do::FirstMap);
    } else if find {
        desk.order(Do::TourWhere);
    }
}

pub fn finds(ui: &mut Ui, chosen: &mut usize) -> Option<&'static str> {
    if !ui.is_open(FINDS) {
        return None;
    }
    let all = places::FINDS.map(|f| (f.0, false));
    let (mut goes, mut shut) = (false, false);
    let high = ROW * all.len() as f32 + 2.0;
    let size = [360.0, 26.0 + 20.0 + 26.0 + high + FOOT];
    let title = "Where do I find ...?";
    ui.dialog(FINDS, title, size, |ui, room| {
        let look = ui.look();
        let says = "Click a line, and Quarry shows you the place.";
        ui.say([room.x, room.y], says, look.ink);
        let high = high.min(room.h - 26.0 - FOOT);
        let list = area(room.x, room.y + 26.0, room.w, high);
        goes = rows(ui, "tour.lines", list, chosen, &all);
        let last = area(room.x + room.w - 80.0, room.y + room.h - 24.0, 80.0, 24.0);
        shut = ui.button("tour.close", last, "Close", true);
    });
    if goes || shut {
        ui.close(FINDS);
        ui.again();
    }
    goes.then(|| places::FINDS[*chosen].1)
}
