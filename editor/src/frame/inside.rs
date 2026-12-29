use super::Frame;
use super::both::{self, HEAD, Rail};
use crate::commands::{self, Do};
use crate::desk::{Desk, Kind, Page, Pane};
use crate::paint::{Area, area};
use crate::parts::{Part, Parts, column, options};
use crate::ui::{Row, Style, Ui};
use crate::window::Window;

const FOOT: f32 = 28.0;
const FLAT: [Kind; 3] = [Kind::Top, Kind::Front, Kind::Side];

pub fn show(
    frame: &mut Frame,
    ui: &mut Ui,
    window: Option<&mut Window>,
    desk: &mut Desk,
    parts: &mut Parts,
) {
    let look = ui.look();
    let [w, h] = ui.size;
    let tools = if both::is_small(ui) { 168.0 } else { 208.0 };
    let side = match w {
        ..860.0 => 0.0,
        ..1200.0 => 240.0,
        ..1400.0 => 248.0,
        _ => 264.0,
    };
    let right = w - side;
    frame.head(ui, window, desk, true);
    if !desk.facts.opened && !desk.sample {
        parts
            .campaign
            .welcome(ui, area(0.0, HEAD, w, h - HEAD), desk);
        return;
    }
    let column = area(right, HEAD, side, h - HEAD);
    if desk.page != Page::Map {
        let mut room = area(0.0, HEAD, right, h - HEAD - FOOT);
        frame.docked(ui, &mut room, desk, parts);
        frame.campaign(ui, room, column, desk, parts);
        frame.foot(ui, desk, area(0.0, h - FOOT, right, FOOT));
        frame.message(ui, room, desk);
        return;
    }
    let (high, gap) = if both::is_low(ui) {
        (28.0, 6.0)
    } else {
        (32.0, 10.0)
    };
    let rail = Rail {
        y: HEAD + 6.0,
        wide: tools,
        high,
        gap,
        sign: 14.0,
        name: 48.0,
    };
    let y = frame.rail(ui, desk, &rail) + 10.0;
    ui.paint.across(0.0, y, tools, look.line);
    left(ui, area(0.0, y, tools, h - y), desk, parts);

    let mut room = area(tools, HEAD, right - tools, h - HEAD - FOOT);
    frame.docked(ui, &mut room, desk, parts);
    let small = both::is_small(ui);
    let flat = desk.sight.flat;
    if desk.pane == Some(Pane::Script) {
        let [script, view] = frame.parted(ui, room, 0, !small, desk);
        frame.script(ui, script, desk, parts);
        Frame::lit(desk, &[Kind::Space]);
        frame.message(ui, view, desk);
        space(frame, ui, view, desk, parts);
    } else if both::has_plan(desk) {
        let which = usize::from(small);
        let [plan, view] = frame.parted(ui, room, which, !small, desk);
        Frame::lit(desk, &[flat, Kind::Space]);
        frame.message(ui, plan, desk);
        label(ui, plan, flat, desk);
        frame.sees(ui, desk.sight.flat, plan, desk, parts);
        space(frame, ui, view, desk, parts);
    } else {
        Frame::lit(desk, &[Kind::Space]);
        frame.message(ui, room, desk);
        space(frame, ui, room, desk, parts);
    }
    frame.foot(ui, desk, area(tools, h - FOOT, right - tools, FOOT));
    if side > 0.0 {
        parts.column.show(ui, column, 0, desk);
    }
    frame.shown(ui, desk);
}

fn left(ui: &mut Ui, mut room: Area, desk: &mut Desk, parts: &mut Parts) {
    let look = ui.look();
    let lists = column::has_list(desk) && column::is_left(ui);
    let least = if lists { 132.0 } else { 0.0 };
    let used = desk.column.options;
    let part = room.top(used.min((room.h - least).max(60.0)));
    ui.scroll("options", part, used, |ui, part, off| {
        let mut y = part.y - off + 14.0;
        let [_, words, more] = both::sentence(desk);
        for line in ui.wrap_in(Style::Head, words, part.w - 28.0) {
            ui.put(Style::Head, [16.0, y - 1.0], &line, look.ink);
            y += 24.0;
        }
        y += 4.0;
        if ui.size[1] >= 800.0 && !more.is_empty() {
            for line in ui.wrap(more, part.w - 28.0) {
                ui.put(Style::Text, [16.0, y], &line, look.dim);
                y += 20.0;
            }
        }
        y += 8.0;
        let spot = area(16.0, y, part.w - 32.0, part.h);
        y = options::column(ui, spot, desk) + 8.0;
        let now = y - part.y + off;
        if desk.column.options != now {
            desk.column.options = now;
            ui.again();
        }
    });
    if lists {
        ui.paint.clip(room);
        parts.column.show(ui, room, column::LISTS, desk);
        ui.paint.unclip();
    }
}

fn space(frame: &mut Frame, ui: &mut Ui, room: Area, desk: &mut Desk, parts: &mut Parts) {
    label(ui, room, Kind::Space, desk);
    if !both::has_plan(desk) && desk.pane != Some(Pane::Script) {
        let look = ui.look();
        let small = both::is_small(ui);
        let (words, key) = if small {
            ("Open plan", "")
        } else {
            ("Open the plan", desk.key(Do::One))
        };
        let key = key.to_owned();
        let long = ui.whole(words);
        let wide = long + ui.whole(&key) + if small { 24.0 } else { 34.0 };
        let box_ = area(room.x + room.w - wide, room.y, wide, FOOT);
        let layer = ui.paint.layer(1);
        ui.paint.fill(box_, look.ground);
        if ui.press("sight.swap", box_, true) {
            desk.order(Do::One);
        }
        let at = [box_.x + 12.0, box_.y + 4.0];
        ui.put(Style::Text, at, words, look.ink);
        ui.put(Style::Text, [at[0] + long + 10.0, at[1]], &key, look.dim);
        ui.paint.layer(layer);
    }
    frame.sees(ui, Kind::Space, room, desk, parts);
}

fn label(ui: &mut Ui, room: Area, kind: Kind, desk: &mut Desk) {
    let slot = desk.views.iter().position(|v| *v == kind).unwrap_or(0);
    let name = format!("view.{}.name", slot + 1);
    let layer = ui.paint.layer(1);
    let more = if kind == Kind::Space {
        [Do::One, Do::Grid3, Do::Arrows]
    } else {
        [Do::One, Do::Grid, Do::Snap]
    };
    let shown: &Desk = desk;
    ui.view_name(&name, [room.x, room.y], kind.name(), || {
        let mut rows = vec![];
        if kind != Kind::Space {
            rows.extend(FLAT.iter().enumerate().map(|(i, k)| Row {
                mark: *k == kind,
                ..Row::new(k.name(), i)
            }));
            rows.push(Row::bar());
        }
        rows.extend(commands::some(&more, shown).into_iter().map(|mut row| {
            row.tag += 100;
            row
        }));
        rows
    });
    if kind != Kind::Space {
        let box_ = area(room.x + room.w - FOOT, room.y, FOOT, FOOT);
        let ground = ui.look().ground;
        ui.paint.fill(box_, ground);
        if ui.icon_button("sight.swap", box_, "x", false, true) {
            desk.order(Do::One);
        }
    }
    ui.paint.layer(layer);
    if let Some(i) = ui.picked(&name) {
        match FLAT.get(i) {
            Some(kind) => desk.sight.flat = *kind,
            None => desk.orders.extend(commands::at(i - 100)),
        }
        ui.again();
    }
}
