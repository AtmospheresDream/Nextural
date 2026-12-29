use super::Frame;
use super::both::{self, HEAD, Rail};
use crate::commands::Do;
use crate::desk::{Desk, Kind, Page, Pane};
use crate::paint::{Area, area};
use crate::parts::{Part, Parts, options};
use crate::ui::{Style, Ui};
use crate::window::Window;

const STRIP: f32 = 48.0;
const BAND: f32 = 30.0;
const TOP: f32 = HEAD + STRIP;
const WORDS: [(Kind, &str); 4] = [
    (Kind::Top, "sight.top"),
    (Kind::Front, "sight.front"),
    (Kind::Side, "sight.side"),
    (Kind::Space, "sight.3d"),
];

pub fn show(
    frame: &mut Frame,
    ui: &mut Ui,
    window: Option<&mut Window>,
    desk: &mut Desk,
    parts: &mut Parts,
) {
    let look = ui.look();
    let [w, h] = ui.size;
    let tools = if both::is_small(ui) { 148.0 } else { 176.0 };
    let side = match w {
        ..860.0 => 0.0,
        ..1200.0 => 276.0,
        ..1400.0 => 304.0,
        _ => 344.0,
    };
    let right = w - side;
    frame.head(ui, window, desk, false);
    if !desk.facts.opened && !desk.sample {
        parts
            .campaign
            .welcome(ui, area(0.0, HEAD, w, h - HEAD), desk);
        return;
    }
    let block = if side == 0.0 {
        area(w - 108.0, HEAD + 6.0, 92.0, 36.0)
    } else {
        let wide = if both::is_small(ui) { 92.0 } else { 104.0 };
        area(right + 16.0, HEAD + 6.0, wide, 36.0)
    };
    frame.play(ui, desk, block, Some(block.x + block.w + 14.0));
    frame.panes(ui, desk, tools);
    let column = area(right, TOP, side, h - TOP);
    if desk.page != Page::Map {
        let mut room = area(tools, TOP, right - tools, h - TOP);
        frame.docked(ui, &mut room, desk, parts);
        frame.campaign(ui, room, column, desk, parts);
        frame.message(ui, area(tools, HEAD, right - tools, STRIP - 8.0), desk);
        ui.paint.across(tools, TOP, right - tools, look.line);
        ui.paint.down(tools, TOP, h - TOP, look.line);
        return;
    }
    let (high, gap) = if both::is_low(ui) {
        (32.0, 8.0)
    } else {
        (38.0, 12.0)
    };
    let rail = Rail {
        y: HEAD + STRIP / 2.0 - high / 2.0,
        wide: tools,
        high,
        gap,
        sign: 16.0,
        name: 52.0,
    };
    frame.rail(ui, desk, &rail);
    let left = tools + 16.0;
    let end = if side == 0.0 { block.x } else { right } - 8.0;
    let room = end - left - options::least(ui, desk) - 32.0;
    let [long, short, _] = both::sentence(desk);
    let fits = |ui: &mut Ui, words: &str| ui.long(Style::Head, words) <= room;
    let words = if fits(ui, long) {
        long
    } else if fits(ui, short) {
        short
    } else {
        ""
    };
    let mut x = left;
    if !words.is_empty() {
        ui.put(Style::Head, [x, HEAD + STRIP / 2.0 - 14.0], words, look.ink);
        x += ui.long(Style::Head, words).ceil() + 32.0;
    }
    options::line(ui, area(x, HEAD + 14.0, end - x, 20.0), desk);

    let main = desk.sight.main;
    let small = if main == Kind::Space {
        desk.sight.flat
    } else {
        Kind::Space
    };
    Frame::lit(desk, &[main, small]);
    let mut room = area(tools, TOP, right - tools, h - TOP);
    frame.docked(ui, &mut room, desk, parts);
    if desk.pane == Some(Pane::Script) {
        let [view, script] = frame.parted(ui, room, 2, false, desk);
        room = view;
        frame.script(ui, script, desk, parts);
    }
    let foot = room.bottom(BAND);
    frame.message(ui, room, desk);
    frame.sees(ui, main, room, desk, parts);
    band(ui, foot, desk);
    if side > 0.0 {
        corner(frame, ui, column, small, desk, parts);
    }
    ui.paint.across(tools, TOP, right - tools, look.line);
    ui.paint.down(tools, TOP, h - TOP, look.line);
    frame.shown(ui, desk);
}

fn corner(
    frame: &mut Frame,
    ui: &mut Ui,
    column: Area,
    kind: Kind,
    desk: &mut Desk,
    parts: &mut Parts,
) {
    let look = ui.look();
    let mut rest = column;
    let picture = rest.top((column.w * 0.674).round());
    frame.sees(ui, kind, picture, desk, parts);
    let line = rest.top(42.0);
    let y = line.y + 6.0;
    ui.put(Style::Bold, [line.x + 16.0, y], kind.name(), look.ink);
    let words = "Make it large";
    let end = line.x + line.w - 16.0;
    let at = [end - ui.whole(words), y];
    if ui.link("sight.swap", at, words, true) {
        desk.order(Do::One);
    }
    if !both::is_small(ui) {
        ui.put_end(Style::Text, [at[0] - 8.0, y], desk.key(Do::One), look.dim);
    }
    parts.column.show(ui, rest, 0, desk);
    ui.paint
        .down(line.x, line.y, column.h - picture.h, look.line);
}

fn band(ui: &mut Ui, room: Area, desk: &mut Desk) {
    let look = ui.look();
    let y = room.y + 5.0;
    let mut x = room.x + 16.0;
    for (kind, name) in WORDS {
        let on = kind == desk.sight.main;
        let wide = ui.bold_wide(kind.name());
        if ui.word(name, [x, y], kind.name(), on, true) && !on {
            both::shows(desk, kind);
            ui.again();
        }
        if on {
            ui.paint
                .fill(area(x, room.y + room.h - 5.0, wide, 5.0), look.ink);
        }
        x += wide + 20.0;
    }
    if both::is_tiny(ui) {
        return;
    }
    let mut r = room.x + room.w - 16.0;
    let wide = ui.whole("Show");
    r -= wide;
    if ui.link("sight.show", [r, y], "Show", true) {
        ui.open_panel("sight.shown", area(r, y, wide, 20.0));
    }
    r = Frame::tick(ui, desk, r - 22.0, y, Do::Snap, "Snap");
    let size = desk.grid.size.to_string();
    r = Frame::grid(ui, desk, r - 22.0, y, &size);
    r = Frame::tick(ui, desk, r - 8.0, y, Do::Grid, "Grid");
    Frame::facts(ui, desk, x, r - 28.0, y);
}
