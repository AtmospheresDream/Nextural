use super::{Frame, GAP, HEADS, halves};
use crate::commands::{self, Do, MENUS};
use crate::desk::{Desk, GRIDS, Kind, Page, Pane, TOOLS};
use crate::look::Theme;
use crate::paint::{Area, area};
use crate::parts::{Part, Parts, campaign, options, play};
use crate::ui::{Row, Side, Style, Ui};
use crate::window::{Button, Shape, Window};

pub const HEAD: f32 = 40.0;
const LINE: f32 = 20.0;
const BAR: f32 = 5.0;
const LABEL: f32 = 28.0;
const BACK: &str = "Alt+F4 brings you back.";
const PANES: [(Pane, Do, &str); 3] = [
    (Pane::Script, Do::Script, "Script"),
    (Pane::Problems, Do::Problems, "Problems"),
    (Pane::Log, Do::Log, "Log"),
];

pub struct Rail {
    pub y: f32,
    pub wide: f32,
    pub high: f32,
    pub gap: f32,
    pub sign: f32,
    pub name: f32,
}

pub fn is_small(ui: &Ui) -> bool {
    ui.size[0] < 1200.0
}

pub fn is_tiny(ui: &Ui) -> bool {
    ui.size[0] < 600.0
}

pub fn is_low(ui: &Ui) -> bool {
    ui.size[1] < 700.0
}

pub fn shows(desk: &mut Desk, kind: Kind) {
    let sight = &mut desk.sight;
    if sight.main != Kind::Space {
        sight.flat = sight.main;
    }
    sight.main = kind;
}

pub fn has_plan(desk: &Desk) -> bool {
    use crate::desk::Tool;
    let draws = matches!(
        desk.tool,
        Tool::Room | Tool::Block | Tool::Lift | Tool::Cut | Tool::Connect
    );
    let wanted = desk.tour.wants == Some(Kind::Top);
    desk.sight.open.unwrap_or(draws || wanted)
}

pub fn swap(desk: &mut Desk) {
    if desk.theme == Theme::Inside {
        desk.sight.open = Some(!has_plan(desk));
    } else if desk.sight.main == Kind::Space {
        desk.sight.main = desk.sight.flat;
    } else {
        shows(desk, Kind::Space);
    }
}

fn count(desk: &Desk) -> String {
    match desk.facts.errors + desk.facts.warnings {
        0 => "No problems".into(),
        1 => "1 problem".into(),
        n => format!("{n} problems"),
    }
}

impl Frame {
    fn command(ui: &mut Ui, desk: &mut Desk, x: f32, id: Do, live: bool) -> f32 {
        let command = commands::of(id);
        let live = live && command.can(desk);
        if ui.word(command.word, [x, 10.0], command.name, false, live) {
            desk.order(id);
        }
        let spot = area(x - 6.0, 0.0, ui.whole(command.name) + 12.0, HEAD);
        desk.hint(ui, command.word, spot, id, Side::Below);
        spot.x
    }

    pub(super) fn head(
        &mut self,
        ui: &mut Ui,
        window: Option<&mut Window>,
        desk: &mut Desk,
        plays: bool,
    ) {
        let small = is_small(ui);
        ui.paint.icon("sign", 16.0, 10.0, 255);
        let (pad, gap) = if small { (6.0, 13.0) } else { (10.0, 20.0) };
        let wide = MENUS.iter().map(|m| ui.whole(m) + gap).sum();
        let bar = area(52.0 - pad, 0.0, wide, HEAD);
        ui.menu("menu", bar, &MENUS, |i| commands::rows(HEADS[i], desk));
        let mut holes = vec![[bar.x, bar.y, bar.w, bar.h]];
        let words = Frame::words(desk);
        if (desk.facts.opened || desk.sample) && !is_tiny(ui) {
            let x = if small {
                52.0 + wide + 10.0
            } else {
                (52.0 + wide + 20.0).max(372.0)
            };
            let right = self.head_right(ui, desk, x, plays);
            holes.push([right, 0.0, ui.size[0] - right, HEAD]);
        }
        if let Some(window) = window {
            self.grips(ui, window, &words, HEAD, 46.0, holes);
        }
    }

    fn head_right(&mut self, ui: &mut Ui, desk: &mut Desk, x: f32, plays: bool) -> f32 {
        let look = ui.look();
        let small = is_small(ui);
        let mut r = ui.size[0] - 154.0;
        if plays {
            r -= 82.0;
            let block = area(r, 6.0, 82.0, 28.0);
            let lacks = self.play(ui, desk, block, None);
            if let Some(words) = lacks.filter(|_| !small) {
                r -= ui.whole(words) + 12.0;
                ui.put(Style::Text, [r, 10.0], words, look.dim);
            }
            r -= LINE;
        }
        let map = desk.facts.map && desk.page == Page::Map;
        let facts = &desk.facts;
        let title = if map {
            &facts.map_title
        } else {
            &facts.campaign_title
        };
        let title = format!("{title}{}", if facts.unsaved { "*" } else { "" });
        let least = x + ui.bold_wide(&title).min(120.0) + LINE;
        let quiet = desk.tour.on() && desk.pane != Some(Pane::Problems);
        let words = if quiet { String::new() } else { count(desk) };
        let n = facts.errors + facts.warnings;
        let bad = n > 0 && !quiet;
        r -= ui.whole(&words);
        let sign = if bad { LINE } else { 0.0 };
        let spot = area(r - sign - 6.0, 8.0, ui.whole(&words) + sign + 12.0, 24.0);
        if !quiet {
            if ui.press("view.problems", spot, true) {
                desk.order(Do::Problems);
            }
            desk.hint(ui, "view.problems", spot, Do::Problems, Side::Below);
        }
        let tint = match n {
            0 if !desk.live.is_checked(&desk.doc) => look.off,
            0 => look.dim,
            _ => look.ink,
        };
        ui.put(Style::Text, [r, 10.0], &words, tint);
        if bad {
            let icon = if desk.facts.errors > 0 { "err" } else { "warn" };
            ui.paint.icon(icon, r - sign - 1.0, 12.0, 255);
        }
        r -= if quiet { 0.0 } else { sign + 24.0 };
        for id in [Do::Save, Do::Redo, Do::Undo] {
            let next = r - ui.whole(commands::of(id).name);
            let undo = LINE + ui.whole("Undo");
            if next < least || id == Do::Redo && next - undo < least {
                break;
            }
            Frame::command(ui, desk, next, id, id != Do::Save || desk.facts.unsaved);
            r = next - LINE;
        }
        let room = r - x;
        let title = ui.fit_in(Style::Bold, &title, room);
        ui.put(Style::Bold, [x, 10.0], &title, look.ink);
        let next = x + ui.bold_wide(&title) + 12.0;
        if map && !small {
            let words = ui.fit(&desk.facts.campaign_title, r - next);
            ui.put(Style::Text, [next, 10.0], &words, look.dim);
        }
        r + 8.0
    }

    pub(super) fn play(
        &mut self,
        ui: &mut Ui,
        desk: &mut Desk,
        block: Area,
        beside: Option<f32>,
    ) -> Option<&'static str> {
        let look = ui.look();
        let runs = commands::of(Do::StopPlay).can(desk);
        let id = if runs { Do::StopPlay } else { Do::PlayStart };
        let live = commands::of(id).can(desk);
        let lacks = play::misses(desk).filter(|_| live && !runs);
        let mut go = block;
        let more = match beside {
            Some(_) => None,
            None => Some(go.right(LINE)),
        };
        let touch = if live {
            ui.touch("map.play", go)
        } else {
            ui.name("map.play", go);
            Default::default()
        };
        let pushed = live && ui.pushed("map.play");
        let solid = live && lacks.is_none();
        if solid {
            let ground = if touch.over { look.dim } else { look.play };
            ui.paint.fill(block, ground);
        } else {
            if touch.over {
                ui.paint.fill(go, look.changed);
            }
            ui.paint.frame(block, look.line2);
        }
        let tint = if solid { look.on_play } else { look.off };
        let words = if runs { "Stop" } else { "Play" };
        let big = beside.is_some();
        let (sign, at, style) = if big {
            (
                area(block.x + 10.0, block.y + 10.0, 16.0, 16.0),
                [block.x + 34.0, block.y + 5.0],
                Style::Head,
            )
        } else {
            (
                area(block.x + 10.0, block.y + 8.0, 12.0, 12.0),
                [block.x + 28.0, block.y + 4.0],
                Style::Bold,
            )
        };
        if runs {
            ui.paint.fill(sign.shrink(1.0), tint);
        } else {
            let icon = if solid { "go" } else { "go.off" };
            ui.paint.icon_in(icon, sign, 255);
        }
        ui.put(style, at, words, tint);
        ui.halo("map.play", go.shrink(-2.0));
        desk.hint(ui, "map.play", go, id, Side::Below);
        if touch.click || pushed {
            desk.order(id);
        }
        let mut open = None;
        if let Some(more) = more {
            let touch = ui.touch("play.more", more);
            if touch.over {
                let ground = if solid { look.dim } else { look.changed };
                ui.paint.fill(more, ground);
            }
            ui.arrow_down(block.x + 67.0, block.y + 12.0, tint);
            ui.halo("play.more", more.shrink(-2.0));
            if touch.press == Some(Button::Left) || ui.pushed("play.more") {
                open = Some(block);
            }
        }
        if let Some(x) = beside.filter(|x| !runs && *x + 40.0 < ui.size[0]) {
            let y = block.y + 8.0;
            if let Some(words) = lacks {
                let words = ui.fit(words, ui.size[0] - 8.0 - x);
                ui.put(Style::Text, [x, y], &words, look.ink);
            } else {
                open = ui.word_list("play.more", [x, y], "from the start");
            }
        }
        if let Some(spot) = open {
            let rows = Frame::plays([Do::PlayStart, Do::Play], desk);
            ui.open_popup("commands", spot, rows, 0);
        }
        lacks
    }

    pub(super) fn rail(&mut self, ui: &mut Ui, desk: &mut Desk, rail: &Rail) -> f32 {
        let look = ui.look();
        let small = is_small(ui);
        let mut y = rail.y;
        for (i, group) in TOOLS.iter().enumerate() {
            if i > 0 {
                y += rail.gap;
            }
            for (tool, id, icon) in *group {
                let command = commands::of(*id);
                let row = area(0.0, y, rail.wide, rail.high);
                let on = *tool == desk.tool;
                if ui.press(command.word, row, true) {
                    desk.order(*id);
                }
                if on {
                    ui.paint.fill(area(0.0, y, BAR, rail.high), look.ink);
                }
                let sign = y + ((rail.high - 26.0) / 2.0).floor();
                ui.paint.icon(icon, rail.sign, sign, 255);
                let line = y + ((rail.high - LINE) / 2.0).floor();
                let style = if on { Style::Bold } else { Style::Text };
                ui.put(style, [rail.name, line], command.name, look.ink);
                let key = desk.key(*id).replace("Plus", "+");
                if (on || ui.over(row)) && !small {
                    ui.put_end(Style::Text, [rail.wide - 14.0, line], &key, look.dim);
                } else {
                    desk.hint(ui, command.word, row, *id, Side::Right);
                }
                y += rail.high;
            }
        }
        y
    }

    pub(super) fn panes(&mut self, ui: &mut Ui, desk: &mut Desk, wide: f32) {
        let look = ui.look();
        let small = is_small(ui);
        let high = if is_low(ui) { 24.0 } else { 30.0 };
        let mut y = ui.size[1] - 4.0 * high - 8.0;
        let page = desk.page == Page::Campaign;
        let first = [(Do::Campaign, "Campaign", "status.campaign", page)];
        let map = desk.page == Page::Map;
        let rest = PANES.map(|(pane, id, words)| {
            let name = ["status.script", "status.problems", "status.log"][pane as usize];
            let on = desk.pane == Some(pane) && (map || pane != Pane::Script);
            (id, words, name, on)
        });
        for (id, words, name, on) in first.into_iter().chain(rest) {
            let row = area(0.0, y, wide, high);
            let live = commands::of(id).can(desk);
            if ui.press(name, row, live) {
                desk.order(id);
            }
            if on {
                ui.paint.fill(area(0.0, y, BAR, high), look.ink);
            }
            let line = y + ((high - LINE) / 2.0).floor();
            let style = if on { Style::Bold } else { Style::Text };
            ui.put(style, [16.0, line], words, look.ink);
            if small {
                desk.hint(ui, name, row, id, Side::Right);
            } else {
                ui.put_end(Style::Text, [wide - 14.0, line], desk.key(id), look.dim);
            }
            y += high;
        }
    }

    pub(super) fn foot(&mut self, ui: &mut Ui, desk: &mut Desk, room: Area) {
        let look = ui.look();
        let mut x = room.x + 14.0;
        let y = room.y + 4.0;
        for (pane, id, words) in PANES {
            let on = desk.pane == Some(pane) && (desk.page == Page::Map || pane != Pane::Script);
            let wide = ui.bold_wide(words);
            let name = format!("status.{}", words.to_lowercase());
            let spot = area(x - 6.0, room.y + 1.0, wide + 26.0, room.h - 2.0);
            if ui.press(&name, spot, commands::of(id).can(desk)) {
                desk.order(id);
            }
            desk.hint(ui, &name, spot, id, Side::Above);
            if on {
                ui.arrow_down(x, room.y + 12.0, look.ink);
            } else {
                ui.arrow_up(x, room.y + 12.0, look.ink);
            }
            let style = if on { Style::Bold } else { Style::Text };
            ui.put(style, [x + 14.0, y], words, look.ink);
            x += wide + 36.0;
        }
        if desk.page != Page::Map || is_tiny(ui) {
            return;
        }
        let mut r = room.x + room.w - 14.0;
        if !is_small(ui) {
            r = Frame::tick(ui, desk, r, y, Do::Lock, "Textures move along") - 18.0;
        }
        r = Frame::tick(ui, desk, r, y, Do::Snap, "Snap") - LINE;
        let words = format!("Grid {}", desk.grid.size);
        r = Frame::grid(ui, desk, r, y, &words) - 26.0;
        Frame::facts(ui, desk, x, r, y);
    }

    pub(super) fn tick(ui: &mut Ui, desk: &mut Desk, r: f32, y: f32, id: Do, words: &str) -> f32 {
        let command = commands::of(id);
        let wide = ui.whole(words) + 20.0;
        let at = [r - wide, y];
        if ui.tick_word(command.word, at, words, command.on(desk)) {
            desk.order(id);
        }
        desk.hint(
            ui,
            command.word,
            area(at[0], y, wide, LINE),
            id,
            Side::Above,
        );
        at[0]
    }

    pub(super) fn grid(ui: &mut Ui, desk: &mut Desk, r: f32, y: f32, words: &str) -> f32 {
        let wide = ui.word_list_wide(words);
        let at = [r - wide, y];
        if let Some(spot) = ui.word_list("grid.size", at, words) {
            let row = |(i, size): (usize, &u32)| Row {
                mark: *size == desk.grid.size,
                ..Row::new(&size.to_string(), i)
            };
            let mut rows: Vec<Row> = GRIDS.iter().enumerate().map(row).collect();
            rows.push(Row::bar());
            rows.push(Row {
                mark: desk.grid.on,
                key: desk.key(Do::Grid).into(),
                ..Row::new("Show the grid", GRIDS.len())
            });
            ui.open_popup("grid.size", spot, rows, 0);
        }
        let keys = format!("{} {}", desk.key(Do::Finer), desk.key(Do::Coarser));
        let spot = area(at[0], y, wide, LINE);
        ui.hint("grid.size", spot, "Grid size", &keys, Side::Above);
        match ui.picked("grid.size") {
            Some(i) if i == GRIDS.len() => desk.order(Do::Grid),
            Some(i) => desk.grid.size = GRIDS[i],
            None => {}
        }
        at[0]
    }

    pub(super) fn facts(ui: &mut Ui, desk: &mut Desk, least: f32, right: f32, y: f32) {
        let look = ui.look();
        let mut r = right;
        let place = desk.status.place.clone();
        let wide = ui.whole(&place).max(72.0);
        if !is_small(ui) && r - wide > least {
            r -= wide;
            ui.put(Style::Text, [r, y], &place, look.dim);
            let zoom = desk.status.zoom.clone();
            if !zoom.is_empty() {
                let spot = area(r, y, wide, LINE);
                ui.hint("status.place", spot, &zoom, "", Side::Above);
            }
            r -= 26.0;
        }
        let hidden = match desk.facts.hidden {
            0 => None,
            n => Some((format!("{n} hidden,"), "show all", Do::ShowAll)),
        };
        let locked = if desk.doc.only_things() {
            Some(("Things only,".into(), "pick all", Do::OnlyThings))
        } else if desk.doc.locked() {
            Some(("Some are locked,".into(), "unlock", Do::Unlock))
        } else {
            None
        };
        for (words, link, id) in [hidden, locked].into_iter().flatten() {
            let wide = ui.whole(&words) + 8.0 + ui.whole(link);
            if r - wide < least {
                break;
            }
            r -= wide;
            ui.put(Style::Text, [r, y], &words, look.dim);
            let at = [r + wide - ui.whole(link), y];
            let name = format!("facts.{}", commands::of(id).word);
            if ui.link(&name, at, link, commands::of(id).can(desk)) {
                desk.order(id);
            }
            r -= 26.0;
        }
    }

    pub(super) fn message(&mut self, ui: &mut Ui, room: Area, desk: &mut Desk) {
        let look = ui.look();
        let part = desk.light.part();
        let said = &desk.status.said;
        let twice = look.theme == Theme::Above && said.replace(", ", ". ") == sentence(desk)[0];
        let quiet = said.is_empty() || twice;
        let (words, link) = match part {
            Some(part) => (format!("Light of the game, {:.0} %", part * 100.0), "Stop"),
            None if quiet => return,
            None => (desk.status.said.clone(), ""),
        };
        let after = if link.is_empty() {
            0.0
        } else {
            ui.whole(link) + 12.0
        };
        let bad = desk.status.bad && link.is_empty();
        let sign = if bad { 24.0 } else { 0.0 };
        let words = ui.fit(&words, room.w - 24.0 - after - sign);
        let wide = ui.whole(&words) + sign;
        let low = room.y + room.h - LABEL;
        let box_ = area(room.x, low, wide + after + 24.0, LABEL);
        let layer = ui.paint.layer(1);
        ui.paint.fill(box_, look.ground);
        if bad {
            ui.paint.icon("err", box_.x + 12.0, low + 6.0, 255);
        }
        let tint = if bad { look.fault } else { look.ink };
        ui.put(Style::Text, [box_.x + 12.0 + sign, low + 4.0], &words, tint);
        let at = [box_.x + 24.0 + wide, low + 4.0];
        if part.is_some() && ui.link("light.stop", at, link, true) {
            desk.light.stops();
        }
        ui.touch("status.said", box_);
        ui.paint.layer(layer);
    }

    pub(super) fn sees(
        &mut self,
        ui: &mut Ui,
        kind: Kind,
        room: Area,
        desk: &mut Desk,
        parts: &mut Parts,
    ) {
        let slot = desk.views.iter().position(|v| *v == kind).unwrap_or(0);
        let part: &mut dyn Part = if kind == Kind::Space {
            &mut parts.space
        } else {
            &mut parts.flat
        };
        ui.paint.clip(room);
        part.show(ui, room, slot, desk);
        ui.paint.unclip();
    }

    pub(super) fn lit(desk: &mut Desk, kinds: &[Kind]) {
        if !kinds.contains(&desk.views[desk.active])
            && let Some(slot) = desk.views.iter().position(|v| *v == kinds[0])
        {
            desk.active = slot;
        }
    }

    pub(super) fn parted(
        &mut self,
        ui: &mut Ui,
        whole: Area,
        which: usize,
        beside: bool,
        desk: &mut Desk,
    ) -> [Area; 2] {
        let part = desk.sight.parts[which];
        let [a, gap, b] = halves(whole, part, beside);
        let name = if beside { "split.across" } else { "split.down" };
        let touch = ui.touch(name, gap);
        if touch.over || touch.held.is_some() {
            ui.cursor = if beside { Shape::Across } else { Shape::Down };
        }
        if touch.held == Some(Button::Left) {
            let (at, from, long) = if beside {
                (ui.mouse[0], whole.x, whole.w)
            } else {
                (ui.mouse[1], whole.y, whole.h)
            };
            desk.sight.parts[which] = ((at - from) / long.max(1.0)).clamp(0.2, 0.8);
        }
        if touch.twice {
            desk.sight.parts[which] = crate::desk::Sight::default().parts[which];
        }
        let ground = ui.look().ground;
        ui.paint
            .fill(area(gap.x, gap.y, gap.w.max(GAP), gap.h), ground);
        [a, b]
    }

    pub(super) fn docked(
        &mut self,
        ui: &mut Ui,
        rest: &mut Area,
        desk: &mut Desk,
        parts: &mut Parts,
    ) {
        if !matches!(desk.pane, Some(Pane::Problems | Pane::Log)) {
            return;
        }
        let high = (desk.dock + 52.0).min(rest.h * 0.6).max(100.0).round();
        let dock = rest.bottom(high);
        self.dock(ui, dock, desk, parts);
    }

    pub(super) fn campaign(
        &mut self,
        ui: &mut Ui,
        room: Area,
        side: Area,
        desk: &mut Desk,
        parts: &mut Parts,
    ) {
        let line = ui.look().line;
        let by = (room.w / 660.0).clamp(1.0, crate::ui::LARGER);
        ui.zoomed(by, |ui| {
            parts
                .campaign
                .show(ui, room.times(1.0 / by), campaign::PAGE, desk);
        });
        ui.paint.down(side.x, side.y, side.h, line);
        ui.paint.clip(side);
        parts.campaign.show(ui, side, campaign::SIDE, desk);
        ui.paint.unclip();
    }

    pub(super) fn shown(&mut self, ui: &mut Ui, desk: &mut Desk) {
        ui.bare_panel("sight.shown", [330.0, 210.0], |ui, room| {
            crate::parts::column::shown(ui, room, desk);
        });
    }
}

pub fn sentence(desk: &Desk) -> [&'static str; 3] {
    if desk.tour.on() {
        return [""; 3];
    }
    if desk.play.state != play::State::Rest {
        return [BACK, BACK, "The game has a window of its own."];
    }
    options::says(desk)
}
