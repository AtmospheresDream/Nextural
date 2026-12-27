use super::basic::slug;
use super::{Field, Number, Side, Ui};
use crate::look::Tint;
use crate::paint::{Area, area};

pub const LABEL: f32 = 78.0;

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

    fn key(&self, label: &str) -> String {
        format!("{}.{}", self.name, slug(label))
    }

    pub fn row(&mut self, label: &str, rows: usize, changed: bool) -> Area {
        let look = self.ui.look();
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

    pub fn section(&mut self, words: &str, add: bool) -> bool {
        let look = self.ui.look();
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
        let style = Field {
            bare: true,
            live: true,
            tall: true,
            game: true,
            ..Field::default()
        };
        self.ui.field(&self.key(label), line, words, &style)
    }

    pub fn below(&mut self, rows: usize, words: &str, tint: Tint) {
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
        let turned = self
            .ui
            .dial(&format!("{key}.dial"), [line.x + 65.5, line.y + 9.5], value);
        let cell = area(line.x, line.y, 54.0, line.h);
        let typed = self.ui.number(&key, cell, value, &kind, &style);
        turned.or(typed)
    }

    pub fn check(&mut self, label: &str, on: bool, changed: bool) -> bool {
        let line = self.row(label, 1, changed);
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
        let line = self.row(label, 1, changed);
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
        let line = self.row(label, rows.len().max(1), changed);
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
