use super::basic::slug;
use super::{Field, Number, Side, Style, Ui};
use crate::look::{Look, Theme, Tint};
use crate::paint::{Area, area};

const LABEL: f32 = 78.0;
const EDGE: f32 = 16.0;
const CELL: f32 = 8.0;
const THIN: f32 = 72.0;

pub struct Sheet<'a> {
    pub ui: &'a mut Ui,
    name: &'a str,
    area: Area,
    pub y: f32,
}

impl<'a> Sheet<'a> {
    pub fn new(ui: &'a mut Ui, name: &'a str, area: Area) -> Sheet<'a> {
        Sheet {
            ui,
            name,
            area,
            y: area.y,
        }
    }

    pub fn label(&self, look: &Look) -> f32 {
        let wide = self.area.w >= 290.0;
        match look.theme {
            Theme::Classic => LABEL,
            Theme::Above if wide => 104.0,
            Theme::Above => 88.0,
            Theme::Inside if self.area.w >= 247.0 => LABEL,
            Theme::Inside => THIN,
        }
    }

    pub fn next_label(&self) -> Area {
        let look = self.ui.look();
        if look.is_classic() {
            return area(self.area.x, self.y, LABEL - 1.0, 19.0);
        }
        area(
            self.area.x,
            self.y,
            EDGE + self.label(&look) - 4.0,
            look.sizes.row,
        )
    }

    fn plain_row(&mut self, label: &str, rows: usize, under: bool) -> Area {
        let look = self.ui.look();
        let room = look.sizes.row - 18.0;
        let high = rows as f32 * 19.0 + room - 1.0;
        let y = self.y;
        self.y += high;
        let left = self.area.x + EDGE;
        let at = left + self.label(&look);
        let end = self.area.x + self.area.w - EDGE;
        let line = y + (room / 2.0).min(4.0);
        let words = area(left, line + 1.0, at - left - 4.0, 16.0);
        self.ui.say_in(words, label, look.dim);
        if under {
            let low = line + rows as f32 * 19.0 + 1.0;
            self.ui.paint.across(at, low, end - at, look.line2);
        }
        area(at - 4.0, line, end - at + 4.0, rows as f32 * 19.0)
    }

    fn key(&self, label: &str) -> String {
        format!("{}.{}", self.name, slug(label))
    }

    pub fn row(&mut self, label: &str, rows: usize, changed: bool) -> Area {
        let look = self.ui.look();
        if !look.is_classic() {
            return self.plain_row(label, rows, true);
        }
        let high = rows as f32 * 19.0 + if rows > 1 { 1.0 } else { 0.0 };
        let mut line = area(self.area.x, self.y, self.area.w, high);
        self.y += high + 1.0;
        self.ui
            .paint
            .across(line.x, line.y + high, line.w, look.line);
        let left = line.left(LABEL);
        self.ui.say_in(
            area(left.x + 8.0, left.y + 1.0, LABEL - 12.0, 16.0),
            label,
            look.ink,
        );
        self.ui
            .paint
            .fill(line, if changed { look.changed } else { look.field });
        self.ui.paint.down(line.x, line.y, line.h + 1.0, look.line);
        line.left(self.ui.paint.hair());
        line
    }

    pub fn bare(&mut self, label: &str, rows: usize, changed: bool) -> Area {
        if self.ui.look().is_classic() {
            self.row(label, rows, changed)
        } else {
            self.plain_row(label, rows, false)
        }
    }

    pub fn section(&mut self, words: &str, add: bool) -> bool {
        let look = self.ui.look();
        if !look.is_classic() {
            let left = self.area.x + EDGE;
            let wide = self.area.w - 2.0 * EDGE;
            self.y += 10.0;
            self.ui.paint.across(left, self.y, wide, look.line);
            self.ui
                .put(Style::Bold, [left, self.y + 8.0], words, look.ink);
            let key = self.key(words) + ".add";
            let box_ = area(left + wide - 20.0, self.y + 8.0, 20.0, 20.0);
            self.y += 32.0;
            return add && self.ui.icon_button(&key, box_, "plus", false, true);
        }
        let line = area(self.area.x, self.y, self.area.w, 19.0);
        self.y += 20.0;
        self.ui.paint.fill(line, look.ground2);
        self.ui.say([line.x + 8.0, line.y + 1.0], words, look.ink);
        self.ui
            .paint
            .across(line.x, line.y + 19.0, line.w, look.line);
        let key = self.key(words) + ".add";
        let box_ = area(line.x + line.w - 22.0, line.y, 20.0, 19.0);
        add && self.ui.icon_button(&key, box_, "plus", false, true)
    }

    pub fn axes(&mut self) {
        let look = self.ui.look();
        if !look.is_classic() {
            let from = self.area.x + EDGE + self.label(&look);
            let step = (self.area.x + self.area.w - EDGE - from + CELL) / 3.0;
            for (i, words) in ["across", "deep", "up"].iter().enumerate() {
                let at = [from + i as f32 * step, self.y + 2.0];
                self.ui.put(Style::Text, at, words, look.dim);
            }
            self.y += 18.0;
            return;
        }
        let mut line = area(self.area.x, self.y, self.area.w, 14.0);
        self.y += 14.0;
        line.left(LABEL);
        self.ui.paint.fill(line, look.field);
        self.ui.paint.down(line.x, line.y, line.h, look.line);
        for (i, words) in ["across", "deep", "up"].iter().enumerate() {
            let x = line.x + 5.0 + (i as f32 * line.w / 3.0).round();
            let face = crate::paint::Face::Plain;
            self.ui
                .paint
                .words(face, 11.0, [x, line.y], words, look.axes[i]);
        }
    }

    pub fn words(&mut self, label: &str, words: &str, hint: &str, changed: bool) -> Option<String> {
        let line = self.row(label, 1, changed);
        let style = Field {
            hint,
            bare: true,
            changed,
            game: true,
            ..Field::default()
        };
        self.ui.field(&self.key(label), line, words, &style)
    }

    pub fn long_words(&mut self, label: &str, words: &str, rows: usize) -> Option<String> {
        let line = self.row(label, rows, false);
        let plain = !self.ui.look().is_classic();
        let style = Field {
            hint: if plain { "nothing yet" } else { "" },
            bare: true,
            live: true,
            tall: true,
            game: true,
            ..Field::default()
        };
        self.ui.field(&self.key(label), line, words, &style)
    }

    pub fn below(&mut self, rows: usize, words: &str, tint: Tint) {
        let look = self.ui.look();
        if !look.is_classic() {
            let left = self.area.x + EDGE;
            for line in self.ui.wrap(words, self.area.w - 2.0 * EDGE) {
                self.ui.put(Style::Text, [left, self.y], &line, tint);
                self.y += look.sizes.line;
            }
            return;
        }
        let y = self.y - rows as f32 * 19.0;
        let all = self.ui.wrap(words, LABEL - 12.0);
        for (i, line) in all.iter().enumerate() {
            let at = area(self.area.x + 8.0, y + i as f32 * 16.0, LABEL - 12.0, 16.0);
            self.ui.say_in(at, line, tint);
        }
    }

    pub fn numbers(
        &mut self,
        label: &str,
        values: &[f64],
        kind: &Number,
        changed: bool,
    ) -> Option<(usize, f64)> {
        let look = self.ui.look();
        if !look.is_classic() {
            let line = self.plain_row(label, 1, false);
            let step = (line.w + CELL - 4.0) / values.len().max(1) as f32;
            let mut out = None;
            for (i, value) in values.iter().enumerate() {
                let from = line.x + (i as f32 * step).round();
                let cell = area(from, line.y, step.round() - CELL + 4.0, line.h);
                self.ui
                    .paint
                    .across(from + 4.0, line.y + 20.0, cell.w - 4.0, look.line2);
                let style = Field {
                    bare: true,
                    ..Field::default()
                };
                let key = format!("{}.{i}", self.key(label));
                if let Some(next) = self.ui.number(&key, cell, *value, kind, &style) {
                    out = Some((i, next));
                }
            }
            return out;
        }
        let line = self.row(label, 1, changed);
        let mut out = None;
        let step = (line.w + 1.0) / values.len().max(1) as f32;
        for (i, value) in values.iter().enumerate() {
            let from = (i as f32 * step).round();
            let cell = area(
                line.x + from,
                line.y,
                ((i + 1) as f32 * step).round() - from - 1.0,
                line.h,
            );
            if i > 0 {
                self.ui.paint.down(cell.x - 1.0, line.y, line.h, look.line);
            }
            let style = Field {
                bare: true,
                changed,
                ..Field::default()
            };
            let key = format!("{}.{i}", self.key(label));
            if let Some(next) = self.ui.number(&key, cell, *value, kind, &style) {
                out = Some((i, next));
            }
        }
        out
    }

    pub fn choice(
        &mut self,
        label: &str,
        items: &[&str],
        chosen: Option<usize>,
        usual: bool,
        changed: bool,
    ) -> Option<usize> {
        let line = self.row(label, 1, changed);
        let style = Field {
            bare: true,
            dim: usual,
            changed,
            ..Field::default()
        };
        self.ui
            .drop_list(&self.key(label), line, items, chosen, &style)
    }

    pub fn angle(&mut self, label: &str, value: f64, changed: bool) -> Option<f64> {
        let line = self.row(label, 1, changed);
        let key = self.key(label);
        let style = Field {
            bare: true,
            changed,
            ..Field::default()
        };
        let kind = Number {
            step: 15.0,
            least: -360.0,
            most: 360.0,
            ..Number::default()
        };
        let (dial, wide) = if self.ui.look().is_classic() {
            (65.5, 54.0)
        } else {
            (line.w - 10.5, line.w - 24.0)
        };
        let turned = self
            .ui
            .dial(&format!("{key}.dial"), [line.x + dial, line.y + 9.5], value);
        let cell = area(line.x, line.y, wide, line.h);
        let typed = self.ui.number(&key, cell, value, &kind, &style);
        turned.or(typed)
    }

    pub fn check(&mut self, label: &str, on: bool, changed: bool) -> bool {
        let line = self.bare(label, 1, changed);
        self.ui
            .check(&self.key(label), [line.x + 4.0, line.y + 3.0], "", on, None)
    }

    pub fn radios(
        &mut self,
        label: &str,
        items: &[&str],
        chosen: usize,
        changed: bool,
    ) -> Option<usize> {
        let key = self.key(label);
        self.radios_as(label, &key, items, chosen, changed)
    }

    pub fn radios_as(
        &mut self,
        label: &str,
        key: &str,
        items: &[&str],
        chosen: usize,
        changed: bool,
    ) -> Option<usize> {
        if !self.ui.look().is_classic() {
            let line = self.plain_row(label, 1, true);
            let style = Field {
                bare: true,
                ..Field::default()
            };
            return self.ui.drop_list(key, line, items, Some(chosen), &style);
        }
        let line = self.row(label, items.len(), changed);
        let mut out = None;
        for (i, words) in items.iter().enumerate() {
            let at = [line.x + 4.0, line.y + 3.0 + i as f32 * 19.0];
            if self.ui.radio(&format!("{key}.{i}"), at, words, i == chosen) {
                out = Some(i);
            }
        }
        out
    }

    pub fn colour(&mut self, label: &str, tint: [u8; 3], changed: bool) -> Option<[u8; 3]> {
        let line = self.bare(label, 1, changed);
        self.ui.swatch(
            &self.key(label),
            area(line.x + 4.0, line.y + 2.0, 46.0, 15.0),
            tint,
        )
    }

    pub fn says(
        &mut self,
        label: &str,
        rows: &[(&str, Tint)],
        icon: &str,
        hint: &str,
        changed: bool,
    ) -> bool {
        let line = self.bare(label, rows.len().max(1), changed);
        for (i, (words, tint)) in rows.iter().enumerate() {
            let at = area(
                line.x + 4.0,
                line.y + 1.0 + i as f32 * 19.0,
                line.w - 26.0,
                16.0,
            );
            self.ui.say_in(at, words, *tint);
        }
        if icon.is_empty() {
            return false;
        }
        let key = format!("{}.{icon}", self.key(label));
        let box_ = area(line.x + line.w - 22.0, line.y, 20.0, 19.0);
        let hit = self.ui.icon_button(&key, box_, icon, false, true);
        if !hint.is_empty() {
            self.ui.hint(&key, box_, hint, "", Side::Below);
        }
        hit
    }
}
