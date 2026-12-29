use super::fresh::{self, Fresh};
use super::last::Known;
use crate::commands::{self, Do};
use crate::desk::Desk;
use crate::doc::starts::ALL;
use crate::keys;
use crate::paint::{Area, area};
use crate::ui::{HEAD, Style, Ui};
use crate::window::Shape;
use std::path::Path;

const TAKES: [u32; 3] = [keys::SPACE, keys::ENTER, keys::PAD_ENTER];
const LINE: f32 = 16.0;
const GAP: f32 = 12.0;
const EDGE: f32 = 9.0;
const TOP: f32 = 50.0;
pub const LOST: &str = "Zortch was not found on this computer.";
pub const STEPS: &str = "Ten small steps, and at the end you play it.";
pub const WITHOUT: &str =
    "You can build maps without it, but the walls have no pictures and Play cannot start.";
const NEWS: [&str; 5] = [
    "Click a wall twice and you have that wall alone: give it its own texture, or push it with its arrow.",
    "A new window: the Toolbox at the left, the Map Explorer and Properties at the right.",
    "Help has a new tour. It shows you where everything is, and Where do I find ...? shows any place again.",
    "Five new looks are in View, Look. The window you know is there too, it is called Classic.",
    "The box under Properties says what the chosen line is for.",
];

fn link(ui: &mut Ui, name: &str, [x, y]: [f32; 2], words: &str, most: f32) -> bool {
    let look = ui.look();
    let words = ui.fit(words, most);
    let wide = ui.whole(&words);
    let room = area(x, y, wide, LINE);
    let touch = ui.touch(name, room);
    let here = ui.ring(name);
    if touch.over {
        ui.cursor = Shape::Hand;
    }
    if touch.over || here {
        ui.paint.across(x, y + LINE - 2.0, wide, look.word);
    }
    ui.say([x, y], &words, look.word);
    let goes = touch.click || here && ui.pressed_in(name, &TAKES);
    if goes {
        ui.again();
    }
    goes
}

fn told(ui: &mut Ui, room: &mut Area, words: &str, tint: crate::look::Tint) {
    for line in ui.wrap(words, room.w).iter().filter(|l| !l.is_empty()) {
        let at = room.top(LINE);
        ui.say([at.x, at.y], line, tint);
    }
}

pub fn found(game: &Path) -> String {
    if game.components().any(|c| c.as_os_str() == "steamapps") {
        "Found in Steam.".into()
    } else {
        game.to_string_lossy().into_owned()
    }
}

pub fn lost(ui: &mut Ui, room: &mut Area, name: &str, desk: &mut Desk) {
    let look = ui.look();
    if let Some(words) = crate::testbed::lacks(desk.game.as_deref()) {
        told(ui, room, words, look.fault);
        room.top(4.0);
    }
    if desk.game.is_none() {
        let why = desk.first.no_game.clone();
        told(ui, room, LOST, look.ink);
        told(ui, room, WITHOUT, look.dim);
        told(ui, room, &why, look.fault);
    }
    room.top(6.0);
    let line = room.top(24.0);
    let button = area(line.x, line.y, 142.0, 23.0);
    if ui.button(name, button, "Folder of Zortch...", true) {
        desk.order(Do::Game);
    }
}

fn go_on(ui: &mut Ui, known: &Known, desk: &mut Desk) {
    let path = match &known.plan {
        Some(plan) if known.count > 0 => plan,
        _ => &known.path,
    };
    desk.wanted.push(path.clone());
    ui.again();
}

struct Pile {
    x: f32,
    y: f32,
    w: f32,
}

impl Pile {
    fn boxed(&mut self, ui: &mut Ui, words: &str, high: f32, on: bool) -> Area {
        let whole = area(self.x, self.y, self.w, high + HEAD + 2.0 * EDGE);
        self.y += whole.h + GAP;
        ui.boxed(whole, words, on)
    }
}

fn begin(ui: &mut Ui, pile: &mut Pile, desk: &mut Desk) {
    let look = ui.look();
    let more = desk.tour.goes_on();
    let fault = desk.first.fault.clone();
    let says = match (&more, fault.as_str()) {
        (Some(words), _) => format!("{words}."),
        (None, "") => STEPS.into(),
        (None, why) => why.to_owned(),
    };
    let first = match &more {
        Some(_) => "Go on with your first map...",
        None => commands::of(Do::FirstMap).name,
    };
    let rows = [
        (
            Do::FirstMap,
            "welcome.first",
            "t.start-page",
            first,
            says.as_str(),
        ),
        (
            Do::New,
            "welcome.new",
            "new",
            "New mod...",
            "Name, folder and the first plan.",
        ),
        (
            Do::Open,
            "welcome.open",
            "t.folder",
            "Open...",
            "The mod.txt of a mod, or a single map.",
        ),
    ];
    let again = if more.is_some() { 20.0 } else { 0.0 };
    let mut room = pile.boxed(ui, "Begin", 3.0 * 40.0 - 6.0 + again, true);
    for (id, name, icon, words, says) in rows {
        let line = room.top(40.0);
        ui.paint.icon(icon, line.x, line.y, 255);
        let x = line.x + 23.0;
        if link(ui, name, [x, line.y], words, line.w - 23.0) {
            desk.order(id);
        }
        let key = desk.key(id).to_owned();
        let end = line.x + line.w - ui.whole(&key);
        ui.say([end, line.y], &key, look.dim);
        ui.say_in(area(x, line.y + 16.0, line.w - 23.0, 16.0), says, look.dim);
        if id == Do::FirstMap && more.is_some() {
            let line = room.top(again);
            let words = "Begin a new one";
            if link(ui, "welcome.again", [x, line.y - 6.0], words, line.w) {
                desk.tour.forgets();
                desk.order(Do::FirstMap);
            }
        }
    }
}

fn news(ui: &mut Ui, pile: &mut Pile) {
    let look = ui.look();
    let wide = pile.w - 2.0 * EDGE - 12.0;
    let all: Vec<Vec<String>> = NEWS.iter().map(|n| ui.wrap(n, wide)).collect();
    let lines: usize = all.iter().map(Vec::len).sum();
    let high = lines as f32 * LINE + (all.len() - 1) as f32 * 6.0;
    let words = concat!("New in Quarry ", env!("CARGO_PKG_VERSION"));
    let mut room = pile.boxed(ui, words, high, false);
    for lines in all {
        ui.paint
            .fill(area(room.x + 1.0, room.y + 6.0, 4.0, 4.0), look.on_line);
        for line in lines {
            let at = room.top(LINE);
            ui.say([at.x + 12.0, at.y], &line, look.ink);
        }
        room.top(6.0);
    }
}

fn zortch(ui: &mut Ui, pile: &mut Pile, desk: &mut Desk) {
    let wide = pile.w - 2.0 * EDGE;
    let mut lines = 0;
    let lacks = crate::testbed::lacks(desk.game.as_deref());
    let game = desk.game.as_deref().map(found);
    let mut all: Vec<&str> = lacks.into_iter().collect();
    match &game {
        Some(game) => all.push(game),
        None => all.extend([LOST, WITHOUT, desk.first.no_game.as_str()]),
    }
    for words in all.iter().filter(|w| !w.is_empty()) {
        lines += ui.wrap(words, wide).len();
    }
    let high = lines as f32 * LINE + 30.0 + if lacks.is_some() { 4.0 } else { 0.0 };
    let mut room = pile.boxed(ui, "Zortch", high, false);
    if let Some(game) = &game {
        let dim = ui.look().dim;
        told(ui, &mut room, game, dim);
    }
    lost(ui, &mut room, "welcome.game", desk);
}

fn recent(ui: &mut Ui, pile: &mut Pile, desk: &mut Desk) {
    let look = ui.look();
    let known = std::mem::take(&mut desk.last.known);
    let shown = known.len().min(6);
    if known.is_empty() {
        desk.last.known = known;
        return;
    }
    let high = 54.0;
    let mut room = pile.boxed(ui, "Recent mods", shown as f32 * high, true);
    for (i, one) in known.iter().take(shown).enumerate() {
        let row = room.top(high);
        if i > 0 {
            ui.paint.across(row.x, row.y - 2.0, row.w, look.line);
        }
        let picture = area(row.x, row.y + 1.0, 72.0, 48.0);
        match &one.seen {
            Some(seen) => fresh::picture(ui, picture, seen),
            None => ui.paint.fill(picture, look.ground),
        }
        let x = row.x + 82.0;
        let far = ui.whole(&one.when);
        let end = row.x + row.w;
        ui.say([end - far, row.y + 8.0], &one.when, look.dim);
        let name = format!("welcome.recent.{i}");
        if link(
            ui,
            &name,
            [x, row.y + 8.0],
            &one.title,
            end - far - x - 12.0,
        ) {
            go_on(ui, one, desk);
        }
        let about = match (one.map.as_str(), one.count) {
            ("", 0 | 1) => String::new(),
            ("", n) => format!("{n} maps, "),
            (map, 0 | 1) => format!("{map}, "),
            (map, n) => format!("{map}, {n} maps, "),
        };
        let words = format!("{about}{}", one.path.to_string_lossy());
        ui.say_in(area(x, row.y + 25.0, end - x, 16.0), &words, look.dim);
    }
    desk.last.known = known;
}

fn plans(fresh: &mut Fresh, ui: &mut Ui, pile: &mut Pile, desk: &mut Desk) {
    let look = ui.look();
    let across = ((pile.w - 2.0 * EDGE) / 140.0).floor().clamp(2.0, 4.0);
    let wide = ((pile.w - 2.0 * EDGE + 10.0) / across).floor();
    let high = ((wide - 10.0) * 0.62).round();
    let rows = (ALL.len() as f32 / across).ceil();
    let step = high + 28.0;
    let words = "Begin a new mod with one of these maps";
    let room = pile.boxed(ui, words, rows * step - 6.0, false);
    for (i, start) in ALL.iter().enumerate() {
        let x = room.x + (i % across as usize) as f32 * wide;
        let y = room.y + (i / across as usize) as f32 * step;
        let name = format!("welcome.starts.{i}");
        let tile = area(x, y, wide - 10.0, high);
        let whole = area(x, y, wide - 10.0, high + 20.0);
        let touch = ui.touch(&name, whole);
        let here = ui.ring(&name);
        if let Some(seen) = fresh.seen.get(i) {
            fresh::picture(ui, tile, seen);
        }
        let hot = touch.over || here;
        let line = if hot { look.on_line } else { look.line2 };
        ui.paint.frame(tile, line);
        if hot {
            ui.paint.frame(tile.shrink(1.0), line);
            ui.cursor = Shape::Hand;
        }
        let tint = if hot { look.word } else { look.ink };
        ui.say_in(area(x, y + high + 3.0, tile.w, 16.0), start.title, tint);
        ui.hint(&name, whole, start.about, "", crate::ui::Side::Below);
        if touch.click || here && ui.pressed_in(&name, &TAKES) {
            fresh.begins_with(ui, desk, i);
            ui.again();
        }
    }
}

pub fn show(fresh: &mut Fresh, ui: &mut Ui, room: Area, desk: &mut Desk) {
    let look = ui.look();
    let Some(skin) = look.skin else {
        return;
    };
    ui.paint.fill(room, look.field);
    let mut rest = room;
    let head = rest.top(TOP);
    ui.slab(head, &skin.band);
    ui.paint.fill(
        area(head.x, head.y + head.h - 2.0, head.w, 2.0),
        look.on_line,
    );
    let sign = area(head.x + GAP, head.y + 8.0, 32.0, 32.0);
    ui.paint.icon_in("quarry", sign, 255);
    let x = sign.x + 42.0;
    ui.write_in(Style::Head, [x, head.y + 7.0], "Quarry", look.ink);
    let words = concat!(
        "Version ",
        env!("CARGO_PKG_VERSION"),
        ". The map editor of Nextural, for the game Zortch."
    );
    ui.say([x, head.y + 26.0], words, look.dim);
    let used = desk.first.high;
    let mut high = 0.0;
    ui.scroll("welcome.page", rest, used, |ui, room, off| {
        let less = room.w < 900.0;
        let wide = if less { 268.0 } else { 324.0 };
        let y = room.y + GAP - off;
        let mut left = Pile {
            x: room.x + GAP,
            y,
            w: wide,
        };
        begin(ui, &mut left, desk);
        if desk.game.is_none() {
            zortch(ui, &mut left, desk);
        }
        news(ui, &mut left);
        if desk.game.is_some() {
            zortch(ui, &mut left, desk);
        }
        let mut right = Pile {
            x: left.x + wide + GAP,
            y,
            w: (room.w - wide - 3.0 * GAP).min(1010.0),
        };
        recent(ui, &mut right, desk);
        plans(fresh, ui, &mut right, desk);
        high = left.y.max(right.y) + off - room.y;
    });
    if high != used {
        desk.first.high = high;
        ui.again();
    }
}
