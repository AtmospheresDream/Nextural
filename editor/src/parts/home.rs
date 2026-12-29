use super::fresh::Fresh;
use super::last::Known;
use super::survey::Seen;
use crate::commands::{self, Do};
use crate::desk::Desk;
use crate::doc::starts::ALL;
use crate::keys;
use crate::look::{Theme, Tint};
use crate::paint::{Area, Face, area};
use crate::ui::{Row, Style, Ui};
use crate::view::plan;
use crate::window::Shape;
use std::path::Path;

const TAKES: [u32; 3] = [keys::SPACE, keys::ENTER, keys::PAD_ENTER];
const LINE: f32 = 20.0;
pub const LOST: &str = "Zortch was not found on this computer.";
pub const STEPS: &str = "Eight steps, and at the end you play it.";
pub const WITHOUT: &str =
    "You can build maps without it, but the walls have no pictures and Play cannot start.";

pub fn right(ui: &mut Ui, [x, y]: [f32; 2], words: &str, tint: Tint) {
    let wide = ui.whole(words);
    ui.write_in(Style::Text, [x - wide, y], words, tint);
}

pub fn head(ui: &mut Ui, [x, y]: [f32; 2], words: &str) {
    let ink = ui.look().ink;
    ui.write_in(Style::Head, [x, y - 2.0], words, ink);
}

pub fn taken(ui: &mut Ui, name: &str, room: Area) -> (bool, bool) {
    let touch = ui.touch(name, room);
    if touch.over {
        ui.cursor = Shape::Hand;
    }
    let here = ui.ring(name);
    if here {
        let ink = ui.look().ink;
        ui.paint.ring(room.shrink(-4.0), 2.0, ink);
    }
    let goes = touch.click || here && ui.pressed_in(name, &TAKES);
    if goes {
        ui.again();
    }
    (goes, touch.over || here)
}

pub fn link(ui: &mut Ui, name: &str, [x, y]: [f32; 2], words: &str) -> bool {
    let look = ui.look();
    let wide = ui.whole(words);
    let (goes, hot) = taken(ui, name, area(x, y - 2.0, wide, LINE + 2.0));
    ui.write_in(Style::Text, [x, y], words, look.ink);
    let line = if hot { look.ink } else { look.line2 };
    ui.paint.across(x, y + LINE - 1.0, wide, line);
    goes
}

pub fn block(ui: &mut Ui, name: &str, room: Area, size: f32, words: &str) -> bool {
    let look = ui.look();
    let (goes, hot) = taken(ui, name, room);
    let ground = if look.theme != Theme::Classic {
        look.play
    } else if hot {
        look.changed
    } else {
        look.field
    };
    ui.paint.fill(room, ground);
    if look.theme == Theme::Classic {
        let line = if hot { look.on_line } else { look.line2 };
        ui.paint.frame(room, line);
    }
    let y = room.y + ((room.h - size * 1.2) / 2.0).round();
    let face = if size > look.sizes.head {
        Face::Name(look.theme)
    } else {
        Face::Bold
    };
    let x = room.x + if room.h > 50.0 { 24.0 } else { 20.0 };
    ui.paint.words(face, size, [x, y], words, look.on_play);
    goes
}

fn fitted(room: Area, seen: &Seen) -> Area {
    let long = [0, 2].map(|i| (seen.max[i] - seen.min[i]).max(1.0) as f32);
    let zoom = ((room.w - 4.0) / long[0]).min((room.h - 4.0) / long[1]);
    let [w, h] = long.map(|v| (v * zoom).round() + 4.0);
    area(room.x, room.y, w, h)
}

fn empty(seen: &Seen) -> bool {
    seen.fill.is_empty()
}

pub fn small(ui: &mut Ui, room: Area, seen: Option<&Seen>) {
    match seen {
        Some(seen) if !empty(seen) => {
            plan::picture(ui, fitted(room, seen), seen);
        }
        _ => dashes(ui, room),
    }
}

fn dashes(ui: &mut Ui, room: Area) {
    let tint = ui.look().line2;
    let room = room.shrink(1.0);
    let mut at = 0.0;
    while at < room.w {
        let long = 3.0f32.min(room.w - at);
        ui.paint.across(room.x + at, room.y, long, tint);
        ui.paint
            .across(room.x + at, room.y + room.h - 1.0, long, tint);
        at += 6.0;
    }
    at = 0.0;
    while at < room.h {
        let long = 3.0f32.min(room.h - at);
        ui.paint.down(room.x, room.y + at, long, tint);
        ui.paint
            .down(room.x + room.w - 1.0, room.y + at, long, tint);
        at += 6.0;
    }
}

pub fn found(game: &Path) -> String {
    if game.components().any(|c| c.as_os_str() == "steamapps") {
        "Found in Steam".into()
    } else {
        game.to_string_lossy().into_owned()
    }
}

fn count(known: &Known) -> String {
    match known.count {
        0 => String::new(),
        1 => "1 map".into(),
        n => format!("{n} maps"),
    }
}

pub fn lost(ui: &mut Ui, room: &mut Area, name: &str, desk: &mut Desk) {
    if let Some(words) = crate::testbed::lacks(desk.game.as_deref()) {
        let tint = ui.look().fault;
        for line in ui.wrap(words, room.w) {
            let at = room.top(LINE);
            ui.write_in(Style::Text, [at.x, at.y], &line, tint);
        }
        room.top(8.0);
    }
    if desk.game.is_some() {
        return;
    }
    let look = ui.look();
    let words = [(LOST, look.ink), (WITHOUT, look.dim)];
    let why = desk.first.no_game.clone();
    for (words, tint) in words.into_iter().chain([(why.as_str(), look.fault)]) {
        for line in ui.wrap(words, room.w).iter().filter(|l| !l.is_empty()) {
            let at = room.top(LINE);
            ui.write_in(Style::Text, [at.x, at.y], line, tint);
        }
    }
    room.top(4.0);
    let at = room.top(LINE + 4.0);
    if link(ui, name, [at.x, at.y], "Choose its folder...") {
        desk.order(Do::Game);
    }
}

fn foot(ui: &mut Ui, room: Area, left: f32, wide: f32, desk: &mut Desk) {
    let look = ui.look();
    let y = room.y + room.h - 34.0;
    ui.write_in(Style::Text, [left, y], "Look", look.ink);
    let x = left + ui.whole("Look") + 12.0;
    let words = desk.theme.name();
    if link(ui, "welcome.look", [x, y], words) {
        let rows = Theme::ALL.iter().enumerate().map(|(i, theme)| Row {
            mark: *theme == desk.theme,
            ..Row::new(theme.name(), i)
        });
        let anchor = area(x, y - 2.0, ui.whole(words) + 16.0, LINE + 4.0);
        ui.open_popup("welcome.look", anchor, rows.collect(), 0);
    }
    let arrow = x + ui.whole(words) + 8.0;
    ui.arrow_down(arrow, y + 9.0, look.ink);
    if let Some(theme) = ui.picked("welcome.look").and_then(|i| Theme::ALL.get(i)) {
        desk.theme = *theme;
        ui.again();
    }
    let version = concat!("Quarry ", env!("CARGO_PKG_VERSION"));
    let said = area(arrow + 28.0, y, wide - (arrow - left) - 40.0, LINE);
    let end = ui.whole(version);
    if look.theme == Theme::Above {
        right(ui, [left + wide, y], version, look.dim);
    }
    let words = ui.fit(&desk.status.said, (said.w - end).max(0.0));
    ui.write_in(Style::Text, [said.x, y], &words, look.ink);
}

fn order(ui: &mut Ui, room: &mut Area, step: f32, says: bool, desk: &mut Desk) {
    let look = ui.look();
    let game = desk.game.as_deref().map(found);
    let mut rows = vec![
        (Do::New, "welcome.new", "Name, folder and the first plan"),
        (Do::Open, "welcome.open", "The mod.txt of a mod, or one map"),
    ];
    if desk.tour.done && !desk.last.known.is_empty() {
        rows.insert(0, (Do::FirstMap, "welcome.first", "Step by step"));
    }
    if let Some(game) = &game {
        rows.push((Do::Game, "welcome.game", game));
    }
    for (id, name, words) in rows {
        let line = room.top(step);
        let command = commands::of(id);
        if link(ui, name, [line.x, line.y], command.name) {
            desk.order(id);
        }
        let key = desk.key(id).to_owned();
        let end = ui.whole(&key) + 12.0;
        if says {
            let wide = line.w - 180.0 - end;
            let words = ui.fit(words, wide);
            ui.write_in(Style::Text, [line.x + 180.0, line.y], &words, look.dim);
        }
        right(ui, [line.x + line.w, line.y], &key, look.dim);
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

fn first(ui: &mut Ui, room: Area, size: f32, desk: &mut Desk) {
    let look = ui.look();
    let more = desk.tour.goes_on().is_some();
    let words = if more {
        "Go on with your first map"
    } else {
        "Make your first map"
    };
    let most = room.w - 48.0;
    let size = size * (most / ui.paint.wide(Face::Name(look.theme), size, words)).min(1.0);
    let mut goes = block(ui, "welcome.first", room, size, words);
    let left = ui.paint.wide(Face::Name(look.theme), size, words);
    if room.w - left > 130.0 {
        let tint = [look.on_play[0], look.on_play[1], look.on_play[2], 190];
        let y = room.y + ((room.h - LINE) / 2.0).round();
        right(ui, [room.x + room.w - 24.0, y], "Enter", tint);
    }
    goes |= [keys::ENTER, keys::PAD_ENTER]
        .iter()
        .any(|k| ui.key(*k).is_some());
    if goes {
        desk.order(Do::FirstMap);
    }
}

fn shows(desk: &Desk, known: &[Known]) -> bool {
    !desk.tour.done || known.is_empty()
}

fn under(ui: &mut Ui, left: &mut Area, desk: &mut Desk) {
    let look = ui.look();
    left.top(10.0);
    let more = desk.tour.goes_on();
    let step = more.as_deref().and_then(|w| w.split_once(", "));
    let says = match step {
        Some((_, step)) => format!("You are at {step}."),
        None if more.is_some() => "All eight steps are done.".into(),
        None => STEPS.into(),
    };
    let line = left.top(LINE);
    ui.write_in(Style::Text, [line.x, line.y], &says, look.dim);
    if more.is_some() {
        let x = line.x + ui.whole(&says) + 20.0;
        if link(ui, "welcome.again", [x, line.y], "Begin a new one") {
            desk.tour.forgets();
            desk.order(Do::FirstMap);
        }
    }
    let why = desk.first.fault.clone();
    for words in ui.wrap(&why, left.w).iter().filter(|w| !w.is_empty()) {
        let line = left.top(LINE);
        ui.write_in(Style::Text, [line.x, line.y], words, look.fault);
    }
}

pub fn show(fresh: &mut Fresh, ui: &mut Ui, room: Area, desk: &mut Desk) {
    let look = ui.look();
    ui.paint.fill(room, look.ground);
    if look.theme == Theme::Inside {
        inside(fresh, ui, room, desk);
    } else {
        above(fresh, ui, room, desk);
    }
}

fn above(fresh: &mut Fresh, ui: &mut Ui, room: Area, desk: &mut Desk) {
    let less = room.w < 1200.0;
    let (l, w, gap) = if less {
        (32.0, 400.0, 48.0)
    } else {
        (52.0, 560.0, 100.0)
    };
    let w = f32::min(w, room.w * 0.45);
    foot(ui, room, room.x + l, room.w - 2.0 * l, desk);
    let mut rest = room;
    rest.top(if room.h < 700.0 { 20.0 } else { 44.0 });
    rest.bottom(44.0);
    rest.left(l);
    rest.right(l);
    let left = rest.left(w);
    rest.left(gap);
    above_left(ui, left, less, desk);
    above_right(fresh, ui, rest, less, desk);
}

fn above_left(ui: &mut Ui, mut left: Area, less: bool, desk: &mut Desk) {
    let look = ui.look();
    let known = std::mem::take(&mut desk.last.known);
    if shows(desk, &known) {
        let size = if less { 36.0 } else { 44.0 };
        first(ui, left.top(88.0), size, desk);
        under(ui, &mut left, desk);
        left.top(if left.h < 420.0 { 16.0 } else { 42.0 });
    }
    lost(ui, &mut left, "welcome.game", desk);
    if desk.game.is_none() {
        left.top(20.0);
    }
    if !known.is_empty() {
        let line = left.top(38.0);
        head(ui, [line.x, line.y], "Go on with");
        let high = 98.0;
        let whole = known.len() as f32 * high + 1.0;
        let page = left.top(whole.min(left.h));
        ui.scroll("welcome.recent", page, whole, |ui, room, off| {
            for (i, one) in known.iter().enumerate() {
                let y = room.y + i as f32 * high - off;
                let row = area(room.x, y, room.w, high);
                if y + high < room.y || y > room.y + room.h {
                    continue;
                }
                if ui.over(row) {
                    ui.paint.fill(row, look.changed);
                }
                ui.paint.across(row.x, row.y, row.w, look.line);
                let inner = row.shrink(4.0);
                if taken(ui, &format!("welcome.recent.{i}"), inner).0 {
                    go_on(ui, one, desk);
                }
                let picture = area(row.x, row.y + 4.0, 74.0, 90.0);
                if let Some(seen) = &one.seen {
                    small(ui, picture, Some(seen));
                }
                let x = row.x + if less { 96.0 } else { 140.0 };
                let end = row.x + row.w;
                let far = ui.whole(&one.when);
                right(ui, [end, y + 26.0], &one.when, look.dim);
                right(ui, [end, y + 50.0], &count(one), look.dim);
                let title = ui.fit(&one.title, end - x - far - 16.0);
                ui.write_in(Style::Bold, [x, y + 26.0], &title, look.ink);
                let map = ui.fit(&one.map, end - x - 80.0);
                ui.write_in(Style::Text, [x, y + 50.0], &map, look.dim);
            }
            let end = room.y + whole - 1.0 - off;
            ui.paint.across(room.x, end, room.w, look.line);
        });
    }
    desk.last.known = known;
}

fn above_right(fresh: &mut Fresh, ui: &mut Ui, mut rest: Area, less: bool, desk: &mut Desk) {
    let look = ui.look();
    let line = rest.top(42.0);
    head(ui, [line.x, line.y], "Begin a new one from a plan");
    let across = if less { 3 } else { 4 };
    let wide = (rest.w / across as f32).floor();
    let rows = ALL.len().div_ceil(across) as f32;
    let (high, side) = if less { (152.0, 100.0) } else { (186.0, 122.0) };
    let least = 26.0 + 3.0 * 34.0;
    let high = f32::min(high, ((rest.h - least) / rows).max(112.0));
    let side = f32::min(side, high - 34.0).min(wide - 12.0);
    let whole = rows * high + 10.0 + 16.0 + 4.0 * 34.0;
    let mut pick = None;
    ui.scroll(
        "welcome.plans",
        rest,
        whole.min(rest.h.max(whole - 34.0)),
        |ui, room, off| {
            for (i, start) in ALL.iter().enumerate() {
                let x = room.x + (i % across) as f32 * wide;
                let y = room.y + (i / across) as f32 * high - off;
                let name = format!("welcome.starts.{i}");
                let tile = area(x, y, side.max(ui.whole(start.title)), side + 26.0);
                if ui.over(tile) {
                    ui.paint.fill(tile.shrink(-6.0), look.changed);
                }
                if taken(ui, &name, tile).0 {
                    pick = Some(i);
                }
                ui.hint(&name, tile, start.about, "", crate::ui::Side::Below);
                small(ui, area(x, y, side, side), fresh.seen.get(i));
                let words = ui.fit(start.title, wide - 4.0);
                ui.write_in(Style::Text, [x, y + side + 6.0], &words, look.ink);
            }
            let y = room.y + rows * high + 10.0 - off;
            ui.paint.across(room.x, y, room.w, look.line);
            let mut foot = area(room.x, y + 16.0, room.w, 4.0 * 34.0);
            order(ui, &mut foot, 34.0, !less, desk);
        },
    );
    if let Some(i) = pick {
        fresh.begins_with(ui, desk, i);
    }
}

fn inside(fresh: &mut Fresh, ui: &mut Ui, room: Area, desk: &mut Desk) {
    let low = room.h < 760.0;
    let less = room.w < 1200.0;
    let (l, w) = if less { (32.0, 300.0) } else { (52.0, 440.0) };
    let mut rest = room;
    let mut side = rest.left(l + w + l);
    foot(ui, side, room.x + l, w, desk);
    side.top(if room.h < 640.0 { 16.0 } else { 44.0 });
    side.bottom(44.0);
    let known = std::mem::take(&mut desk.last.known);
    let mut over = None;
    let mut used = 0.0;
    let high = desk.first.high;
    ui.scroll("welcome.left", side, high, |ui, room, off| {
        let mut left = area(room.x + l, room.y - off, w, f32::MAX);
        over = inside_left(fresh, ui, (room, &mut left), (low, less), &known, desk);
        used = left.y - (room.y - off);
    });
    if used != high {
        desk.first.high = used;
        ui.again();
    }
    let shown = known.get(desk.first.mark);
    match (over, shown) {
        (None, Some(one)) => left_behind(ui, rest, one, desk),
        (over, _) => {
            let i = over.unwrap_or(2);
            let words = format!("{}. {}", ALL[i].title, ALL[i].about);
            large(ui, rest, fresh.seen.get(i), &words);
        }
    }
    desk.last.known = known;
}

fn inside_left(
    fresh: &mut Fresh,
    ui: &mut Ui,
    (whole, left): (Area, &mut Area),
    (low, less): (bool, bool),
    known: &[Known],
    desk: &mut Desk,
) -> Option<usize> {
    let look = ui.look();
    let (w, from) = (left.w, left.y);
    if shows(desk, known) {
        let size = if less { 20.0 } else { 28.0 };
        first(ui, left.top(64.0), size, desk);
        under(ui, left, desk);
        left.top(if low { 18.0 } else { 42.0 });
    }
    if desk.game.is_none() {
        lost(ui, left, "welcome.game", desk);
        left.top(if low { 8.0 } else { 20.0 });
    }
    let (row, step) = if low { (52.0, 25.0) } else { (62.0, 28.0) };
    let rows = if desk.game.is_some() { 3.0 } else { 2.0 };
    let under = 36.0 + (4.0 + rows) * step + if low { 24.0 } else { 48.0 };
    let free = whole.h - (left.y - from) - under - 36.0;
    let room_for = ((free / row) as usize).clamp(3, 10);
    let mut marked = desk.first.mark.min(known.len().saturating_sub(1));
    if !known.is_empty() {
        let line = left.top(if low { 32.0 } else { 36.0 });
        head(ui, [line.x, line.y], "Open again");
        for (i, one) in known.iter().enumerate().take(room_for) {
            let mut box_ = left.top(row);
            box_.h -= 4.0;
            let line = area(whole.x, box_.y, whole.w, box_.h);
            if ui.over(line) || ui.has_focus(&format!("welcome.recent.{i}")) {
                marked = i;
            }
            if marked == i {
                ui.paint.fill(line, look.changed);
                ui.paint.fill(area(line.x, line.y, 5.0, line.h), look.ink);
            }
            if taken(ui, &format!("welcome.recent.{i}"), line).0 {
                go_on(ui, one, desk);
            }
            let y = box_.y + if low { 4.0 } else { 9.0 };
            let title = ui.fit(&one.title, box_.w);
            ui.write_in(Style::Bold, [box_.x, y], &title, look.ink);
            let words = match (one.map.as_str(), count(one)) {
                ("", many) if many.is_empty() => one.when.clone(),
                ("", many) => many,
                (map, many) => format!("{map}, {many}"),
            };
            let words = ui.fit(&words, box_.w);
            ui.write_in(Style::Text, [box_.x, y + 20.5], &words, look.dim);
        }
        left.top(if low { 10.0 } else { 24.0 });
    }
    if desk.first.mark != marked {
        desk.first.mark = marked;
        ui.again();
    }
    let line = left.top(if low { 30.0 } else { 36.0 });
    head(ui, [line.x, line.y], "Begin a new one");
    let plans = left.top(4.0 * step);
    let mut over = None;
    for (i, start) in ALL.iter().enumerate() {
        let x = plans.x + (i % 2) as f32 * (w / 2.0);
        let y = plans.y + (i / 2) as f32 * step;
        let name = format!("welcome.starts.{i}");
        if link(ui, &name, [x, y], start.title) {
            fresh.begins_with(ui, desk, i);
        }
        let box_ = area(x, y, w / 2.0, step);
        if ui.over(box_) || ui.has_focus(&name) {
            over = Some(i);
        }
    }
    left.top(if low { 8.0 } else { 10.0 });
    ui.paint.across(left.x, left.y, left.w, look.line);
    left.top(if low { 6.0 } else { 14.0 });
    order(ui, left, step, false, desk);
    over
}

fn left_behind(ui: &mut Ui, room: Area, one: &Known, desk: &mut Desk) {
    let name = if one.map.is_empty() {
        &one.title
    } else {
        &one.map
    };
    match desk.last.picture(&one.stem) {
        None => ui.paint.fill(room, ui.look().plan.rock),
        Some(None) => large(
            ui,
            room,
            one.seen.as_deref(),
            &format!("{name}, from above"),
        ),
        Some(Some(image)) => {
            let [w, h] = image.size.map(|v| v as f32);
            let part = (room.w / w).max(room.h / h);
            let [x, y] = [room.w / part / w, room.h / part / h];
            let from = [(1.0 - x) / 2.0, (1.0 - y) / 2.0];
            let to = [from[0] + x, from[1] + y];
            ui.paint
                .image(image, room, [from[0], from[1], to[0], to[1]]);
            caption(ui, room, &format!("{name}, as you left it"));
        }
    }
}

fn large(ui: &mut Ui, room: Area, seen: Option<&Seen>, words: &str) {
    let rock = ui.look().plan.rock;
    ui.paint.fill(room, rock);
    if let Some(seen) = seen.filter(|s| !empty(s)) {
        let inner = room.shrink(56.0);
        let size = fitted(inner, seen);
        let x = inner.x + ((inner.w - size.w) / 2.0).round();
        let y = inner.y + ((inner.h - size.h) / 2.0).round();
        plan::picture(ui, area(x, y, size.w, size.h), seen);
    }
    caption(ui, room, words);
}

fn caption(ui: &mut Ui, room: Area, words: &str) {
    let look = ui.look();
    let words = ui.fit(words, room.w - 28.0);
    let wide = ui.whole(&words) + 28.0;
    ui.paint.fill(area(room.x, room.y, wide, 28.0), look.ground);
    ui.write_in(Style::Text, [room.x + 12.0, room.y + 4.0], &words, look.ink);
}
