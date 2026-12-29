use super::work::Work;
use super::{Part, Parts, home};
use crate::commands::Do;
use crate::desk::{Desk, Tool};
use crate::doc::Doc;
use crate::doc::starts::ALL;
use crate::frame::{Frame, docked};
use crate::keys;
use crate::look::Theme;
use crate::paint::{Area, area};
use crate::tools::draft;
use crate::ui::{Style, Ui};
use crate::view;
use glow::HasContext;
use serde_json::json;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const MAP: usize = 3;
const WHOLE: ([f64; 3], [f64; 3]) = ([-1856.0, 0.0, -1728.0], [1920.0, 512.0, 768.0]);
const SLOW: Duration = Duration::from_millis(300);
const TRIES: u8 = 4;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Page {
    #[default]
    Look,
    Begin,
}

#[derive(Default)]
pub struct Shared {
    pub asks: bool,
    pub old: bool,
    pub page: Page,
    pub taken: bool,
    pub alone: bool,
    pub no_game: String,
    pub fault: String,
    pub high: f32,
    pub steady: bool,
}

const BEGIN: [(&str, &str, &str); 2] = [
    ("first.show", "Show me how to make a map", home::STEPS),
    (
        "first.alone",
        "Let me look around myself",
        "Ready plans, your last maps and everything else. The steps stay under Help.",
    ),
];

#[derive(Default)]
struct Glance {
    desk: Desk,
    parts: Parts,
    frame: Frame,
    placed: bool,
    sizes: [[f32; 2]; 4],
    tries: u8,
    slow: u8,
}

impl Glance {
    fn new(game: Option<PathBuf>) -> Glance {
        let desk = Desk {
            doc: Doc::shown(ALL[MAP].title, ALL[MAP].plan),
            game,
            tool: Tool::Room,
            ..Desk::default()
        };
        Glance {
            desk,
            ..Glance::default()
        }
    }

    fn show(&mut self, ui: &mut Ui, room: Area, steady: bool) {
        if self.slow > 1 && !steady {
            self.plain(ui, room);
            return;
        }
        let start = Instant::now();
        let Glance {
            desk,
            parts,
            frame,
            placed,
            sizes,
            ..
        } = self;
        ui.within(room, |ui| {
            desk.live.take(&desk.doc);
            if !*placed && desk.live.is_fresh(&desk.doc) {
                *placed = true;
                Work::starts(desk);
                let new = json!({
                    "name": "room 4",
                    "min": [-1856, 0, -512],
                    "max": [-896, 384, 320],
                });
                draft::begin(desk, "rooms", new);
                desk.draft.rests = true;
                desk.say("");
            }
            Work::stands(ui, desk);
            desk.facts.opened = true;
            frame.arrange(ui, None, desk, parts);
            if *placed && *sizes != desk.flat.sizes {
                *sizes = desk.flat.sizes;
                view::fit(desk, WHOLE, false);
                ui.again();
            }
            parts.work.after(ui, desk);
        });
        if self.desk.is_busy() {
            ui.wake_in(Duration::from_millis(30));
        }
        if self.tries < TRIES {
            unsafe { ui.gl.finish() };
            self.tries += 1;
            self.slow += u8::from(start.elapsed() > SLOW);
        }
    }

    fn plain(&self, ui: &mut Ui, room: Area) {
        let seen = super::survey::look(self.desk.doc.kept());
        super::fresh::picture(ui, room, &seen);
    }
}

#[derive(Default)]
pub struct First {
    glance: Option<Box<Glance>>,
    usual: Option<Theme>,
}

fn next(theme: Theme, by: usize) -> Theme {
    let at = Theme::ALL.iter().position(|t| *t == theme).unwrap_or(0);
    Theme::ALL[(at + by) % Theme::ALL.len()]
}

impl First {
    pub fn keys(&mut self, ui: &mut Ui, desk: &mut Desk) {
        if desk.first.page == Page::Begin {
            self.begin_keys(ui, desk);
            return;
        }
        let usual = *self.usual.get_or_insert(desk.theme);
        let back = |mods| {
            if keys::shift(mods) {
                Theme::ALL.len() - 1
            } else {
                1
            }
        };
        let tab = ui.key(keys::TAB).map(back);
        let moves = [(keys::DOWN, 1), (keys::UP, Theme::ALL.len() - 1)];
        let moves = moves.into_iter().filter(|(k, _)| ui.key(*k).is_some());
        for by in moves.map(|m| m.1).chain(tab).collect::<Vec<_>>() {
            desk.theme = next(desk.theme, by);
            ui.again();
        }
        for (i, theme) in Theme::ALL.into_iter().enumerate() {
            if ui.key(u32::from(b'1') + i as u32).is_some() {
                desk.theme = theme;
                ui.again();
            }
        }
        let leaves = ui.key(keys::ESC).is_some();
        if leaves {
            desk.theme = usual;
        }
        if leaves || takes(ui) {
            self.take(ui, desk);
        }
    }

    fn begin_keys(&mut self, ui: &mut Ui, desk: &mut Desk) {
        for key in [keys::DOWN, keys::UP] {
            if ui.key(key).is_some() {
                desk.first.alone = !desk.first.alone;
                ui.again();
            }
        }
        for (i, alone) in [false, true].into_iter().enumerate() {
            if ui.key(u32::from(b'1') + i as u32).is_some() {
                desk.first.alone = alone;
                ui.again();
            }
        }
        if ui.key(keys::BACK).is_some() {
            desk.first.page = Page::Look;
            ui.again();
        } else if ui.key(keys::ESC).is_some() {
            desk.first.alone = true;
            self.ends(ui, desk);
        } else if takes(ui) {
            self.ends(ui, desk);
        }
    }

    fn take(&mut self, ui: &mut Ui, desk: &mut Desk) {
        desk.first.taken = true;
        let new = !desk.first.old && !desk.doc.is_open() && !desk.tour.done;
        if new {
            desk.first.page = Page::Begin;
        } else {
            self.closes(ui, desk);
        }
        ui.again();
    }

    fn ends(&mut self, ui: &mut Ui, desk: &mut Desk) {
        if !desk.first.alone && !desk.doc.is_open() {
            desk.order(Do::FirstMap);
        }
        self.closes(ui, desk);
    }

    fn closes(&mut self, ui: &mut Ui, desk: &mut Desk) {
        desk.first.asks = false;
        desk.first.page = Page::Look;
        *self = First::default();
        ui.again();
    }

    fn looks(&mut self, ui: &mut Ui, mut room: Area, desk: &mut Desk) -> bool {
        let look = ui.look();
        let (head, words) = if desk.first.old {
            (
                "Quarry has a new window",
                "The window you know is marked. Click another name to see the new one at the right.",
            )
        } else {
            (
                "What should Quarry look like?",
                "Click a name to see it at the right.",
            )
        };
        heads(ui, &mut room, head, words);
        let mut taken = false;
        let high = 20.0;
        let mut list = room.top(high * (Theme::ALL.len().max(4) + 1) as f32 + 2.0);
        ui.paint.frame(list, look.line2);
        list = list.shrink(1.0);
        ui.paint.fill(list, look.field);
        for theme in Theme::ALL {
            let row = list.top(high);
            let touch = ui.touch(&format!("first.{}", theme.word()), row);
            let on = theme == desk.theme;
            let mut ink = look.ink;
            if let Some(skin) = look.skin.filter(|_| on) {
                ui.slab(row, &skin.leaf[0]);
                ink = skin.leaf[0].ink;
            } else if on {
                ui.paint.fill(row, look.on);
            }
            ui.say([row.x + 6.0, row.y + 2.0], theme.told(), ink);
            if touch.press.is_some() && !on {
                desk.theme = theme;
                ui.again();
            }
            taken |= touch.twice;
        }
        room.top(10.0);
        let about = ui.wrap(desk.theme.says(), room.w - 16.0);
        let box_ = room.top(30.0 + about.len().max(3) as f32 * 16.0);
        ui.paint.frame(box_, look.line2);
        let at = [box_.x + 8.0, box_.y + 6.0];
        ui.bold(at, desk.theme.name(), look.ink);
        for (i, words) in about.iter().enumerate() {
            ui.say([at[0], at[1] + 18.0 + i as f32 * 16.0], words, look.ink);
        }
        let mut foot = room.bottom(24.0);
        room.bottom(8.0);
        let words = "You can change it at any time: View, Look. Your maps stay as they are.";
        let all = ui.wrap(words, room.w);
        let mut low = room.bottom(all.len() as f32 * 16.0);
        for words in &all {
            let line = low.top(16.0);
            ui.say([line.x, line.y], words, look.dim);
        }
        taken | ui.button("first.take", foot.right(120.0), "Use this one", true)
    }

    fn begins(&mut self, ui: &mut Ui, mut room: Area, desk: &mut Desk) -> bool {
        let look = ui.look();
        heads(ui, &mut room, "How do you want to begin?", "");
        let mut taken = false;
        for (i, (name, words, about)) in BEGIN.into_iter().enumerate() {
            let line = room.top(28.0);
            if ui.button(name, area(line.x, line.y, line.w, 26.0), words, true) {
                desk.first.alone = i == 1;
                taken = true;
            }
            if desk.first.alone == (i == 1) {
                let ring = area(line.x + 2.0, line.y + 2.0, line.w - 4.0, 22.0);
                ui.paint.frame(ring, look.on_line);
            }
            for words in ui.wrap(about, room.w - 4.0) {
                let line = room.top(16.0);
                ui.say([line.x + 2.0, line.y + 2.0], &words, look.dim);
            }
            room.top(16.0);
        }
        if desk.game.is_none() {
            room.top(6.0);
            home::lost(ui, &mut room, "first.game", desk);
        }
        let mut foot = room.bottom(24.0);
        if ui.button("first.back", foot.left(80.0), "Back", true) {
            desk.first.page = Page::Look;
        }
        taken
    }
}

fn takes(ui: &mut Ui) -> bool {
    [keys::ENTER, keys::PAD_ENTER, keys::SPACE]
        .iter()
        .any(|k| ui.key(*k).is_some())
}

fn heads(ui: &mut Ui, room: &mut Area, head: &str, words: &str) {
    let look = ui.look();
    let line = room.top(24.0);
    ui.write_in(Style::Head, [line.x, line.y], head, look.ink);
    for words in ui.wrap(words, room.w) {
        let line = room.top(16.0);
        ui.say([line.x, line.y], &words, look.ink);
    }
    room.top(14.0);
}

impl Part for First {
    fn show(&mut self, ui: &mut Ui, room: Area, _: usize, desk: &mut Desk) {
        let look = ui.look();
        if desk.first.page == Page::Begin && desk.doc.is_open() {
            self.closes(ui, desk);
        }
        let mut rest = room;
        let head = if let Some(skin) = look.skin {
            let head = rest.top(docked::TITLE);
            let ink = ui.title(head);
            for side in [rest.left(3.0), rest.right(3.0), rest.bottom(3.0)] {
                ui.paint.fill(side, skin.rim);
            }
            ui.paint.edge(room, skin.frame);
            (head, ink)
        } else {
            let head = rest.top(22.0);
            ui.paint.fill(head, look.title);
            (head, look.ink)
        };
        let (head, ink) = head;
        let whole = rest;
        let y = head.y + ((head.h - 16.0) / 2.0).floor();
        ui.paint.icon("quarry", 7.0, y, 255);
        ui.bold([29.0, y], "Quarry", ink);
        let less = room.w < 1100.0;
        let left = rest.left(if less { 284.0 } else { 330.0 });
        let left = area(left.x + 16.0, left.y + 16.0, left.w - 30.0, left.h - 30.0);
        rest.top(14.0);
        rest.bottom(14.0);
        rest.right(14.0);
        docked::around(ui, whole, rest.shrink(1.0), look.ground);
        let white = look.skin.map_or(look.white, |s| s.cut[1]);
        let edge = crate::look::Edge::Sunk(look.line2, white);
        ui.paint.edge(rest, edge);
        let rest = rest.shrink(1.0);
        let taken = match desk.first.page {
            Page::Look => self.looks(ui, left, desk),
            Page::Begin => self.begins(ui, left, desk),
        };
        let game = desk.game.clone();
        let glance = self
            .glance
            .get_or_insert_with(|| Box::new(Glance::new(game.clone())));
        if glance.desk.game != game {
            glance.desk.game = game;
            glance.desk.skins = Default::default();
        }
        glance.desk.theme = desk.theme;
        glance.desk.dark = desk.dark;
        glance.show(ui, rest, desk.first.steady);
        if taken {
            match desk.first.page {
                Page::Look => self.take(ui, desk),
                Page::Begin => self.ends(ui, desk),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_goes_round() {
        assert_eq!(next(Theme::Sandstone, 1), Theme::Olivine);
        assert_eq!(next(Theme::Classic, 1), Theme::Sandstone);
    }
}
