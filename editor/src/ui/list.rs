use super::{Ui, id};
use crate::keys;
use crate::paint::{Area, area};
use crate::window::Button;

pub const BAR: f32 = 12.0;

#[derive(Clone, Copy)]
pub struct List {
    pub high: f32,
    pub count: usize,
    pub chosen: Option<usize>,
    pub lined: bool,
}

pub struct Leaves {
    pub high: f32,
    pub count: usize,
    pub chosen: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    pub row: usize,
    pub twice: bool,
    pub x: Option<f32>,
}

#[derive(Clone, Default)]
pub struct Twig {
    pub depth: usize,
    pub words: String,
    pub icon: &'static str,
    pub open: Option<bool>,
    pub dim: bool,
}

impl Ui {
    pub fn bar(&mut self, name: &str, bar: Area, whole: f32, mut off: f32) -> f32 {
        let look = self.look();
        if self.skin().is_some() {
            return self.shaped_bar(name, bar, whole, off);
        }
        self.paint.fill(bar, look.ground2);
        let most = (whole - bar.h).max(1.0);
        let run = bar.h - 4.0;
        let long = (run * bar.h / whole).max(18.0).min(run);
        let at = bar.y + 2.0 + (run - long) * (off / most).clamp(0.0, 1.0);
        let thumb = area(bar.x + 1.0, at.round(), bar.w - 2.0, long.round());
        let touch = self.touch(&format!("{name}.bar"), bar);
        if touch.press == Some(Button::Left) && !thumb.has(self.mouse) {
            off += bar.h * if self.mouse[1] < thumb.y { -0.9 } else { 0.9 };
        } else if touch.held == Some(Button::Left) {
            off += touch.by[1] * most / (run - long).max(1.0);
        }
        let hot = touch.over || touch.held.is_some();
        self.paint
            .fill(thumb, if hot { look.grey2 } else { look.line2 });
        off
    }

    fn shaped_bar(&mut self, name: &str, bar: Area, whole: f32, mut off: f32) -> f32 {
        let Some(skin) = self.skin() else {
            return off;
        };
        self.slab(bar, &skin.bar);
        let mut run = bar;
        if skin.bar_ends && bar.h > 60.0 {
            let ends = [
                (run.top(bar.w), "up", -48.0),
                (run.bottom(bar.w), "down", 48.0),
            ];
            for (box_, word, by) in ends {
                let touch = self.touch(&format!("{name}.{word}"), box_);
                let slab = &skin.thumb[usize::from(touch.over)];
                self.slab(box_.shrink(1.0), slab);
                let [x, y] = box_.middle().map(f32::round);
                let tip = if by < 0.0 { -2.0 } else { 2.0 };
                self.paint.shape(
                    &[[x - 4.0, y - tip], [x + 4.0, y - tip], [x, y + tip]],
                    slab.ink,
                );
                if touch.press == Some(Button::Left) {
                    off += by;
                }
            }
        }
        let most = (whole - bar.h).max(1.0);
        let long = (run.h * bar.h / whole).max(18.0).min(run.h);
        let at = run.y + (run.h - long) * (off / most).clamp(0.0, 1.0);
        let thumb = area(run.x + 1.0, at.round(), run.w - 2.0, long.round());
        let touch = self.touch(&format!("{name}.bar"), run);
        if touch.press == Some(Button::Left) && !thumb.has(self.mouse) {
            off += bar.h * if self.mouse[1] < thumb.y { -0.9 } else { 0.9 };
        } else if touch.held == Some(Button::Left) {
            off += touch.by[1] * most / (run.h - long).max(1.0);
        }
        let hot = touch.over || touch.held.is_some();
        let slab = &skin.thumb[usize::from(hot)];
        self.slab(thumb, slab);
        if skin.bar_lines && thumb.h > 26.0 {
            let [x, y] = thumb.middle().map(f32::round);
            for i in 0..4 {
                let y = y - 4.0 + 2.0 * i as f32;
                self.paint.across(x - 3.0, y, 6.0, slab.ink);
            }
        }
        off
    }

    pub fn scroll(
        &mut self,
        name: &str,
        area_: Area,
        whole: f32,
        show: impl FnOnce(&mut Ui, Area, f32),
    ) {
        let me = id(name);
        let most = (whole - area_.h).max(0.0);
        let mut room = area_;
        let mut off = self.scrolls.get(&me).copied().unwrap_or(0.0);
        if self.rolls.0.is_none_or(|inner| !inner.has(self.mouse)) {
            off -= self.wheel(area_) * 48.0;
        }
        if most > 0.0 {
            let wide = self.bar_wide();
            off = self.bar(name, room.right(wide), whole, off);
        }
        off = off.clamp(0.0, most);
        self.scrolls.insert(me, off);
        self.paint.clip(room);
        let outer = self.wanted.take();
        show(
            self,
            room,
            (off * self.paint.scale()).round() / self.paint.scale(),
        );
        self.mute = false;
        self.paint.unclip();
        if let Some(spot) = self.wanted.take().filter(|s| s.h < room.h) {
            let low = (spot.y + spot.h + 4.0 - room.y - room.h).max(0.0);
            let by = low + (spot.y - 4.0 - room.y).min(0.0);
            if by != 0.0 {
                self.scrolls.insert(me, (off + by).clamp(0.0, most));
                self.again();
            }
        }
        self.wanted = outer;
    }

    pub fn reveal(&mut self, name: &str, from: f32, high: f32, page: f32) {
        let off = self.scrolls.entry(id(name)).or_insert(0.0);
        *off = off.max(from + high - page).min(from);
    }

    fn moved_row(
        &mut self,
        name: &str,
        count: usize,
        chosen: Option<usize>,
        across: usize,
        page: usize,
    ) -> Option<usize> {
        if !self.ring(name) || !self.live() || count == 0 {
            return None;
        }
        let here = chosen.unwrap_or(0);
        let mut to = None;
        for (code, next) in [
            (keys::UP, here.saturating_sub(across)),
            (keys::DOWN, here + across),
            (keys::PAGE_UP, here.saturating_sub(page.max(1) * across)),
            (keys::PAGE_DOWN, here + page.max(1) * across),
            (keys::HOME, 0),
            (keys::END, count - 1),
        ] {
            if self.take_key(code).is_some() {
                to = Some(next.min(count - 1));
            }
        }
        if across > 1 {
            for (code, next) in [
                (keys::LEFT, here.saturating_sub(1)),
                (keys::RIGHT, here + 1),
            ] {
                if self.take_key(code).is_some() {
                    to = Some(next.min(count - 1));
                }
            }
        }
        to
    }

    pub fn list(
        &mut self,
        name: &str,
        area_: Area,
        list: &List,
        mut row: impl FnMut(&mut Ui, usize, Area, bool),
    ) -> Option<Pick> {
        let look = self.look();
        let page = (area_.h / list.high) as usize;
        let by_key = self.moved_row(name, list.count, list.chosen, 1, page);
        if let Some(to) = by_key {
            self.reveal(name, to as f32 * list.high, list.high, area_.h);
        }
        let mut out = by_key.map(|row| Pick {
            row,
            twice: false,
            x: None,
        });
        let whole = list.high * list.count as f32;
        self.scroll(name, area_, whole, |ui, room, off| {
            let first = (off / list.high) as usize;
            for i in first..list.count.min(first + page + 2) {
                let line = area(
                    room.x,
                    room.y + i as f32 * list.high - off,
                    room.w,
                    list.high,
                );
                let touch = ui.touch(&format!("{name}.{i}"), line);
                if touch.press == Some(Button::Left) {
                    ui.focus = id(name);
                    out = Some(Pick {
                        row: i,
                        twice: touch.twice,
                        x: Some(ui.mouse[0] - room.x),
                    });
                }
                let on = list.chosen == Some(i);
                if ui.skin().is_some() {
                    ui.row_mark(line, on, touch.over);
                } else if on {
                    ui.paint.fill(line, look.on);
                }
                row(ui, i, line, on);
                if list.lined {
                    ui.paint
                        .across(line.x, line.y + line.h - 1.0, line.w, look.line);
                }
            }
        });
        out
    }

    pub fn leaves(
        &mut self,
        name: &str,
        area_: Area,
        list: &Leaves,
        mut row: impl FnMut(&mut Ui, usize, Area),
    ) -> Option<Pick> {
        let page = (area_.h / list.high) as usize;
        let by_key = self.moved_row(name, list.count, list.chosen, 1, page);
        if let Some(to) = by_key {
            self.reveal(name, to as f32 * list.high, list.high, area_.h);
        }
        let mut out = by_key.map(|row| Pick {
            row,
            twice: false,
            x: None,
        });
        let whole = list.high * list.count as f32;
        self.scroll(name, area_, whole, |ui, room, off| {
            let first = (off / list.high) as usize;
            for i in first..list.count.min(first + page + 2) {
                let y = room.y + i as f32 * list.high - off;
                let line = area(room.x, y, room.w, list.high);
                row(ui, i, line);
                let touch = ui.touch(&format!("{name}.{i}"), line);
                if touch.press.is_some() {
                    ui.focus = id(name);
                }
                if touch.press == Some(Button::Left) {
                    out = Some(Pick {
                        row: i,
                        twice: touch.twice,
                        x: Some(ui.mouse[0] - room.x),
                    });
                }
            }
        });
        out
    }

    pub fn folds(&mut self, name: &str, open: Option<bool>) -> bool {
        let code = match open {
            Some(true) => keys::LEFT,
            Some(false) => keys::RIGHT,
            None => return false,
        };
        self.has_focus(name) && self.live() && self.take_key(code).is_some()
    }

    pub fn rails(&mut self, row: Area, left: f32, step: f32, deep: usize, rails: u32) {
        let tint = self.look().line2;
        let middle = row.y + (row.h / 2.0).floor();
        let dots = |ui: &mut Ui, x: f32, from: f32, to: f32| {
            let mut y = from + (from + x).rem_euclid(2.0);
            while y < to {
                ui.paint.fill(area(x, y, 1.0, 1.0), tint);
                y += 2.0;
            }
        };
        for up in 1..deep {
            if rails >> up & 1 == 1 {
                let x = (row.x + left + up as f32 * step + 3.0).round();
                dots(self, x, row.y.round(), row.y + row.h);
            }
        }
        if deep == 0 {
            return;
        }
        let x = (row.x + left + deep as f32 * step + 3.0).round();
        let more = rails >> deep & 1 == 1;
        let low = if more { row.y + row.h } else { middle };
        dots(self, x, row.y.round(), low);
        let mut across = x + (x + middle).rem_euclid(2.0);
        while across < x + 9.0 {
            self.paint.fill(area(across, middle, 1.0, 1.0), tint);
            across += 2.0;
        }
    }

    pub fn follow(&mut self, name: &str, row: Option<usize>, high: f32, page: f32) {
        if let Some(row) = row {
            self.reveal(name, row as f32 * high, high, page);
            self.again();
        }
    }

    pub fn tiles(
        &mut self,
        name: &str,
        area_: Area,
        size: [f32; 2],
        count: usize,
        chosen: Option<usize>,
        mut tile: impl FnMut(&mut Ui, usize, Area, bool),
    ) -> Option<Pick> {
        let look = self.look();
        let across = (((area_.w - self.bar_wide()) / size[0]) as usize).max(1);
        let page = (area_.h / size[1]) as usize;
        let by_key = self.moved_row(name, count, chosen, across, page);
        if let Some(to) = by_key {
            self.reveal(name, (to / across) as f32 * size[1], size[1], area_.h);
        }
        let mut out = by_key.map(|row| Pick {
            row,
            twice: false,
            x: None,
        });
        let whole = count.div_ceil(across) as f32 * size[1] + 4.0;
        self.scroll(name, area_, whole, |ui, room, off| {
            let first = (off / size[1]) as usize * across;
            for i in first..count.min(first + (page + 2) * across) {
                let x = room.x + (i % across) as f32 * size[0];
                let y = room.y + 1.0 + (i / across) as f32 * size[1] - off;
                let box_ = area(x, y, size[0], size[1]);
                let touch = ui.touch(&format!("{name}.{i}"), box_);
                if touch.press == Some(Button::Left) {
                    ui.focus = id(name);
                    out = Some(Pick {
                        row: i,
                        twice: touch.twice,
                        x: Some(ui.mouse[0] - room.x),
                    });
                }
                let on = chosen == Some(i);
                if ui.skin().is_some() {
                    ui.row_mark(box_, on, touch.over);
                } else if on {
                    ui.paint.fill(box_, look.on);
                }
                tile(ui, i, box_.shrink(1.0), on);
            }
        });
        out
    }

    pub fn tree(
        &mut self,
        name: &str,
        area_: Area,
        twigs: &[Twig],
        chosen: Option<usize>,
    ) -> (Option<Pick>, Option<usize>) {
        let look = self.look();
        let mut turned = None;
        if self.has_focus(name)
            && self.live()
            && let Some((i, twig)) = chosen.and_then(|i| twigs.get(i).map(|t| (i, t)))
        {
            for (code, open) in [(keys::LEFT, true), (keys::RIGHT, false)] {
                if twig.open == Some(open) && self.take_key(code).is_some() {
                    turned = Some(i);
                }
            }
        }
        let list = List {
            high: 18.0,
            count: twigs.len(),
            chosen,
            lined: false,
        };
        let pick = self.list(name, area_, &list, |ui, i, row, _| {
            let twig = &twigs[i];
            let mut x = row.x + 4.0 + twig.depth as f32 * 14.0;
            if let Some(open) = twig.open {
                let mark = area(x - 2.0, row.y, 14.0, row.h);
                if ui.over(mark) {
                    ui.paint
                        .frame(area(x - 1.0, row.y + 3.0, 12.0, 12.0), look.on_line);
                }
                let (a, b) = (x + 1.5, row.y + 5.5);
                let ring = if open {
                    [[a, b + 2.0], [a + 7.0, b + 2.0], [a + 3.5, b + 6.0]]
                } else {
                    [[a + 1.5, b], [a + 5.5, b + 3.5], [a + 1.5, b + 7.0]]
                };
                ui.paint.shape(&ring, look.edge);
            }
            x += 14.0;
            if !twig.icon.is_empty() {
                ui.paint.icon(twig.icon, x, row.y + 1.0, 255);
                x += 20.0;
            }
            let tint = if twig.dim { look.dim } else { look.ink };
            ui.say_in(
                area(x, row.y + 1.0, row.x + row.w - x - 4.0, 16.0),
                &twig.words,
                tint,
            );
        });
        if let Some(Pick {
            row, x: Some(x), ..
        }) = pick
            && twigs[row].open.is_some()
            && (0.0..16.0).contains(&(x - 2.0 - twigs[row].depth as f32 * 14.0))
        {
            return (None, Some(row));
        }
        (pick, turned)
    }

    pub fn heads(&mut self, area_: Area, heads: &[(&str, f32)]) {
        let look = self.look();
        if let Some(skin) = self.skin() {
            for (i, (words, at)) in heads.iter().enumerate() {
                let end = heads.get(i + 1).map_or(area_.w, |h| h.1);
                let box_ = area(area_.x + at, area_.y, end - at, area_.h);
                self.slab(box_, &skin.heading);
                self.say([box_.x + 7.0, area_.y + 2.0], words, skin.heading.ink);
            }
            return;
        }
        self.paint.fill(area_, look.ground);
        for (i, (words, at)) in heads.iter().enumerate() {
            if i > 0 {
                self.paint
                    .down(area_.x + at, area_.y + 2.0, area_.h - 5.0, look.line);
            }
            self.say([area_.x + at + 7.0, area_.y + 2.0], words, look.dim);
        }
        self.paint
            .across(area_.x, area_.y + area_.h - 1.0, area_.w, look.line2);
    }
}
