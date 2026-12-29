use super::work::Work;
use super::{Part, Parts, home};
use crate::commands::Do;
use crate::desk::{Desk, Tool};
use crate::doc::Doc;
use crate::doc::starts::ALL;
use crate::frame::Frame;
use crate::keys;
use crate::look::{Theme, Tint, rgb};
use crate::paint::{Area, Face, area};
use crate::tools::draft;
use crate::ui::{Style, Ui};
use crate::view::{self, plan};
use crate::window::Shape;
use glow::HasContext;
use serde_json::json;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const WIDE: f32 = 448.0;
const SMALL: f32 = 372.0;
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
    pub mark: usize,
    pub high: f32,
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

    fn show(&mut self, ui: &mut Ui, room: Area) {
        if self.slow > 1 {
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
        let look = ui.look();
        ui.paint.fill(room, look.plan.rock);
        let seen = super::survey::look(self.desk.doc.kept());
        if look.plan.filled {
            plan::picture(ui, room.shrink(64.0), &seen);
        } else {
            super::fresh::picture(ui, room, &seen);
        }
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

struct Places {
    left: f32,
    wide: f32,
    sign: [f32; 2],
    asks: [f32; 2],
    rows: f32,
    step: f32,
    block: f32,
}

impl Places {
    fn of(room: Area) -> Places {
        let less = room.w < 1200.0;
        let left = if less { 32.0 } else { 52.0 };
        let wide = if less { SMALL } else { WIDE };
        let low = room.h < 640.0;
        let small = less || room.h < 900.0;
        let block = room.h - if small { 102.0 } else { 160.0 };
        let (sign, asks, rows, most) = if low {
            ([left, 20.0], [left + 44.0, 21.0], 74.0, 168.0)
        } else if small {
            ([left, 36.0], [left, 84.0], 156.0, 168.0)
        } else {
            ([left, 56.0], [left, 112.0], 212.0, 190.0)
        };
        Places {
            left,
            wide,
            sign,
            asks,
            rows,
            step: f32::min(most, ((block - rows) / 3.0).floor()),
            block,
        }
    }
}

fn sentence(theme: Theme) -> f32 {
    if theme == Theme::Inside { 15.0 } else { 16.0 }
}

impl First {
    pub fn keys(&mut self, ui: &mut Ui, desk: &mut Desk) {
        if desk.first.page == Page::Begin {
            self.begin_keys(ui, desk);
            return;
        }
        let usual = *self.usual.get_or_insert(desk.theme);
        let back = |mods| if keys::shift(mods) { 2 } else { 1 };
        let tab = ui.key(keys::TAB).map(back);
        let moves = [(keys::DOWN, 1), (keys::UP, 2)];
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

    fn looks(&mut self, ui: &mut Ui, at: &Places, desk: &mut Desk) -> bool {
        let look = ui.look();
        let question = if desk.first.old {
            "Quarry has two new looks. Yours is marked."
        } else {
            "What should Quarry look like?"
        };
        asks(ui, at, question);
        let mut taken = false;
        for (i, theme) in Theme::ALL.into_iter().enumerate() {
            let y = at.rows + i as f32 * at.step;
            let row = area(0.0, y - 6.0, at.wide, at.step.min(122.0));
            let touch = ui.touch(&format!("first.{}", theme.word()), row);
            let on = theme == desk.theme;
            mark(ui, row, on, at);
            let tint = if on || touch.over { look.ink } else { dim(ui) };
            ui.write_in(Style::Name(theme), [at.left, y - 2.0], theme.name(), tint);
            says(
                ui,
                at,
                y + at.step.min(168.0).min(66.0 + 44.0) - 44.0,
                theme.says(),
                tint,
            );
            if touch.over {
                ui.cursor = Shape::Hand;
            }
            if touch.click && !on {
                desk.theme = theme;
                ui.again();
            }
            taken |= touch.twice;
        }
        let words = match (desk.first.old, desk.theme) {
            (true, Theme::Classic) => "Go on with Classic".to_owned(),
            (_, theme) => format!("Take {}", theme.name()),
        };
        taken |= block(ui, at, &words);
        let y = at.block + 60.0;
        for (i, words) in ["Nothing in your maps changes.", "Later: View, Look."]
            .into_iter()
            .enumerate()
        {
            let y = y + i as f32 * 20.0;
            let tint = dim(ui);
            ui.write_in(Style::Text, [at.left, y], words, tint);
        }
        taken
    }

    fn begins(&mut self, ui: &mut Ui, at: &Places, desk: &mut Desk) -> bool {
        let look = ui.look();
        asks(ui, at, "How do you want to begin?");
        let wide = at.wide - at.left - 24.0;
        let mut y = at.rows;
        let mut taken = false;
        for (i, (name, words, about)) in BEGIN.into_iter().enumerate() {
            let on = desk.first.alone == (i == 1);
            let (style, line) = if at.step < 130.0 {
                (Style::Head, 26.0)
            } else {
                (Style::Big, (look.sizes.big * 1.2).round())
            };
            let lines = ui.wrap_in(style, words, wide);
            let under = y + lines.len() as f32 * line + 6.0;
            let about = wrapped(ui, about, wide);
            let row = area(
                0.0,
                y - 8.0,
                at.wide,
                under - y + about.len() as f32 * 22.0 + 16.0,
            );
            let touch = ui.touch(name, row);
            mark(ui, row, on, at);
            let tint = if on || touch.over { look.ink } else { dim(ui) };
            for (k, words) in lines.iter().enumerate() {
                let y = y + k as f32 * line;
                ui.write_in(style, [at.left, y], words, tint);
            }
            for (k, words) in about.iter().enumerate() {
                let spot = [at.left, under + k as f32 * 22.0];
                ui.paint
                    .words(Face::Plain, sentence(look.theme), spot, words, tint);
            }
            if touch.over {
                ui.cursor = Shape::Hand;
            }
            if touch.click {
                desk.first.alone = i == 1;
                taken = true;
            }
            y += row.h + if at.step < 150.0 { 14.0 } else { 34.0 };
        }
        let mut rest = area(at.left, y, wide, at.block - y - 12.0);
        if desk.game.is_none() {
            home::lost(ui, &mut rest, "first.game", desk);
        }
        let words = if desk.first.alone {
            "Look around"
        } else {
            "Show me"
        };
        taken |= block(ui, at, words);
        if home::link(
            ui,
            "first.back",
            [at.left, at.block + 64.0],
            "Back to the looks",
        ) {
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

fn asks(ui: &mut Ui, at: &Places, words: &str) {
    let look = ui.look();
    let [x, y] = at.sign;
    ui.paint.fill(area(x, y, 30.0, 30.0), look.ink);
    ui.paint
        .fill(area(x + 9.0, y + 8.0, 21.0, 14.0), look.ground);
    let size = 20.0;
    let [x, mut y] = at.asks;
    let room = at.wide - x - 12.0;
    let mut row = String::new();
    for word in words.split(' ') {
        let more = format!("{row} {word}");
        if !row.is_empty() && ui.paint.wide(Face::Plain, size, &more) > room {
            ui.paint.words(Face::Plain, size, [x, y], &row, look.ink);
            y += 26.0;
            row = word.into();
        } else {
            row = more.trim_start().into();
        }
    }
    ui.paint.words(Face::Plain, size, [x, y], &row, look.ink);
}

fn wrapped(ui: &mut Ui, words: &str, room: f32) -> Vec<String> {
    let look = ui.look();
    let part = look.sizes.text / sentence(look.theme);
    ui.wrap(words, room * part)
}

fn says(ui: &mut Ui, at: &Places, y: f32, words: &str, tint: crate::look::Tint) {
    let size = sentence(ui.look().theme);
    let room = at.wide - at.left - 100.0;
    let two = wrapped(ui, &words.replace(". ", ".\n"), room);
    let all = if two.len() == 2 {
        two
    } else {
        wrapped(ui, words, room)
    };
    for (i, words) in all.iter().enumerate() {
        let spot = [at.left, y + i as f32 * 22.0];
        ui.paint.words(Face::Plain, size, spot, words, tint);
    }
}

fn mark(ui: &mut Ui, row: Area, on: bool, at: &Places) {
    if on {
        let ink = ui.look().ink;
        let wide = if at.left < 40.0 { 14.0 } else { 20.0 };
        ui.paint.fill(area(0.0, row.y, wide, row.h), ink);
    }
}

fn dim(ui: &Ui) -> Tint {
    let look = ui.look();
    if look.is_classic() && !look.dark {
        rgb(0x6a_6a_6a)
    } else {
        look.dim
    }
}

fn block(ui: &mut Ui, at: &Places, words: &str) -> bool {
    let size = ui.look().sizes.head.max(16.0);
    let wide = ui.paint.wide(Face::Bold, size, words).ceil() + 48.0;
    let room = area(at.left, at.block, wide, 48.0);
    let taken = home::block(ui, "first.take", room, size, words);
    let dim = dim(ui);
    ui.write_in(
        Style::Text,
        [at.left + wide + 16.0, at.block + 14.0],
        "Enter",
        dim,
    );
    taken
}

impl Part for First {
    fn show(&mut self, ui: &mut Ui, room: Area, _: usize, desk: &mut Desk) {
        let look = ui.look();
        let at = Places::of(room);
        if desk.first.page == Page::Begin && desk.doc.is_open() {
            self.closes(ui, desk);
        }
        let mut rest = room;
        let left = rest.left(at.wide);
        ui.paint.fill(left, look.ground);
        let taken = match desk.first.page {
            Page::Look => self.looks(ui, &at, desk),
            Page::Begin => self.begins(ui, &at, desk),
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
        glance.show(ui, rest);
        ui.paint.down(rest.x, 0.0, rest.h, look.line);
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
    fn nothing_of_the_page_lies_on_something_else() {
        for size in [
            [860.0, 540.0],
            [1024.0, 768.0],
            [1280.0, 720.0],
            [1600.0, 960.0],
            [1920.0, 1080.0],
        ] {
            let at = Places::of(area(0.0, 0.0, size[0], size[1]));
            assert!(at.step >= 110.0, "{size:?} {}", at.step);
            assert!(at.rows + 3.0 * at.step <= at.block);
            assert!(at.block + 98.0 <= size[1]);
            assert!(at.asks[1] + 46.0 <= at.rows - 6.0 || at.step < 130.0);
        }
    }

    #[test]
    fn the_mark_goes_round() {
        assert_eq!(next(Theme::Above, 1), Theme::Inside);
        assert_eq!(next(Theme::Classic, 1), Theme::Above);
        assert_eq!(next(Theme::Above, 2), Theme::Classic);
    }
}
