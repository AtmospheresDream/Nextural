use super::{Style, Touch, Ui, slug};
use crate::look::{Theme, Tint};
use crate::paint::{Area, area};
use crate::window::Button;

const LINE: f32 = 20.0;
const MORE: f32 = 14.0;

impl Ui {
    pub fn put(&mut self, style: Style, at: [f32; 2], words: &str, tint: Tint) {
        let size = self.style(style).1;
        let drop = match (style, self.look().theme) {
            (Style::Head, Theme::Inside) => 19.0,
            (Style::Head, _) => 18.0,
            (_, Theme::Inside) => 16.0,
            _ => 14.0,
        };
        let y = at[1] + drop - size.max(12.0);
        self.write_in(style, [at[0], y], words, tint);
    }

    pub fn put_end(&mut self, style: Style, end: [f32; 2], words: &str, tint: Tint) -> f32 {
        let x = end[0] - self.long(style, words).ceil();
        self.put(style, [x, end[1]], words, tint);
        x
    }

    pub fn bold_wide(&mut self, words: &str) -> f32 {
        self.long(Style::Bold, words).ceil()
    }

    fn hot(&mut self, name: &str, area_: Area, live: bool) -> (Touch, bool) {
        if !live {
            self.name(name, area_);
            return (Touch::default(), false);
        }
        let touch = self.touch(name, area_);
        let pushed = self.pushed(name);
        if touch.over || touch.held.is_some() {
            let look = self.look();
            let down = touch.held.is_some() && touch.over;
            self.paint
                .fill(area_, if down { look.on } else { look.changed });
        }
        (touch, pushed)
    }

    pub fn marks(&mut self, line: Area) {
        let look = self.look();
        if look.is_classic() {
            self.paint.frame(line, look.on_line);
        } else {
            self.paint
                .across(line.x + 4.0, line.y + line.h + 1.0, line.w - 4.0, look.ink);
        }
    }

    pub fn press(&mut self, name: &str, spot: Area, live: bool) -> bool {
        let (touch, pushed) = self.hot(name, spot, live);
        self.halo(name, spot);
        touch.click || pushed
    }

    pub fn word(&mut self, name: &str, at: [f32; 2], words: &str, on: bool, live: bool) -> bool {
        let look = self.look();
        let wide = self.bold_wide(words);
        let spot = area(at[0] - 6.0, at[1] - 2.0, wide + 12.0, LINE + 4.0);
        let hit = self.press(name, spot, live);
        let style = if on { Style::Bold } else { Style::Text };
        self.put(style, at, words, if live { look.ink } else { look.off });
        hit
    }

    pub fn link(&mut self, name: &str, at: [f32; 2], words: &str, live: bool) -> bool {
        let look = self.look();
        let wide = self.whole(words);
        let spot = area(at[0], at[1] - 1.0, wide, LINE + 1.0);
        let (touch, pushed) = self.hot(name, spot, live);
        self.put(
            Style::Text,
            at,
            words,
            if live { look.ink } else { look.off },
        );
        let under = if touch.over { look.ink } else { look.line2 };
        self.paint.across(at[0], at[1] + LINE - 1.0, wide, under);
        self.halo(name, spot);
        touch.click || pushed
    }

    pub fn act(&mut self, name: &str, box_: Area, words: &str, live: bool) -> bool {
        if self.look().is_classic() {
            return self.button(name, box_, words, live);
        }
        let y = box_.y + ((box_.h - LINE) / 2.0).round();
        self.link(name, [box_.x, y], words, live)
    }

    pub fn acts_in(
        &mut self,
        list: &str,
        area_: Area,
        all: &[(&'static str, &str, bool)],
    ) -> Option<Option<&'static str>> {
        let gap = 16.0;
        let sum: f32 = all.iter().map(|a| self.whole(a.1) + gap).sum();
        if self.look().is_classic() || sum - gap > area_.w {
            return None;
        }
        let mut x = area_.x;
        let mut out = None;
        for (word, words, live) in all {
            let y = area_.y + ((area_.h - LINE) / 2.0).round();
            if self.link(&format!("{list}.{word}"), [x, y], words, *live) {
                out = Some(*word);
            }
            x += self.whole(words) + gap;
        }
        Some(out)
    }

    pub fn word_list(&mut self, name: &str, at: [f32; 2], words: &str) -> Option<Area> {
        let look = self.look();
        let wide = self.whole(words) + MORE;
        let spot = area(at[0], at[1] - 1.0, wide, LINE + 1.0);
        let (touch, pushed) = self.hot(name, spot, true);
        self.put(Style::Text, at, words, look.ink);
        self.arrow_down(at[0] + wide - 8.0, at[1] + 8.0, look.ink);
        self.paint
            .across(at[0], at[1] + LINE - 1.0, wide, look.line2);
        self.halo(name, spot);
        (touch.press == Some(Button::Left) || pushed).then_some(spot)
    }

    pub fn word_list_wide(&mut self, words: &str) -> f32 {
        self.whole(words) + MORE
    }

    pub fn plain_tabs(
        &mut self,
        name: &str,
        area_: Area,
        words: &[&str],
        on: usize,
    ) -> Option<usize> {
        let look = self.look();
        let mut x = area_.x + 16.0;
        if let [word] = words {
            let y = area_.y + ((area_.h - 26.0) / 2.0).round();
            self.put(Style::Head, [x, y], word, look.ink);
            return None;
        }
        let y = area_.y + ((area_.h - LINE) / 2.0).round();
        let mut out = None;
        for (i, word) in words.iter().enumerate() {
            let wide = self.bold_wide(word);
            if self.word(
                &format!("{name}.{}", slug(word)),
                [x, y],
                word,
                i == on,
                true,
            ) && i != on
            {
                out = Some(i);
            }
            if i == on {
                self.paint.fill(area(x, y + LINE, wide, 3.0), look.ink);
            }
            x += wide + LINE;
        }
        out
    }

    pub fn tick_word(&mut self, name: &str, at: [f32; 2], words: &str, on: bool) -> bool {
        self.check(name, [at[0], at[1] + 3.0], words, on, None)
    }

    pub(super) fn plain_check(&mut self, name: &str, at: [f32; 2], words: &str, on: bool) -> bool {
        let wide = 14.0
            + if words.is_empty() {
                0.0
            } else {
                8.0 + self.whole(words)
            };
        let all = area(at[0], at[1] - 3.0, wide, LINE);
        let touch = self.touch(name, all);
        let pushed = self.pushed(name);
        self.tick_box(at, on, touch.over);
        let look = self.look();
        self.put(Style::Text, [at[0] + 22.0, at[1] - 3.0], words, look.ink);
        self.halo(name, all);
        touch.click || pushed
    }

    pub(super) fn plain_radio(&mut self, name: &str, at: [f32; 2], words: &str, on: bool) -> bool {
        let wide = self.bold_wide(words);
        let all = area(at[0], at[1] - 3.0, 23.0 + wide, LINE);
        let (touch, pushed) = self.hot(name, all, true);
        let ring = area(at[0], at[1], 14.0, 14.0);
        self.paint
            .icon_in(if on { "radio.on" } else { "radio" }, ring, 255);
        let style = if on { Style::Bold } else { Style::Text };
        let ink = self.look().ink;
        self.put(style, [at[0] + 23.0, at[1] - 3.0], words, ink);
        self.halo(name, all);
        !on && (touch.click || pushed)
    }

    pub fn tick_box(&mut self, at: [f32; 2], on: bool, over: bool) {
        let look = self.look();
        let box_ = area(at[0], at[1], 14.0, 14.0);
        if on {
            self.paint.fill(box_, look.ink);
            let p = |x: f32, y: f32| [at[0] + x, at[1] + y];
            self.paint.line(p(3.0, 7.2), p(6.0, 10.2), 1.8, look.ground);
            self.paint
                .line(p(5.8, 10.4), p(11.0, 4.0), 1.8, look.ground);
        } else {
            self.paint
                .frame(box_, if over { look.ink } else { look.line2 });
        }
    }

    pub fn arrow_right(&mut self, at: [f32; 2], tint: Tint) {
        let [x, y] = at;
        self.paint
            .shape(&[[x, y], [x + 5.0, y + 4.0], [x, y + 8.0]], tint);
    }

    pub fn arrow_up(&mut self, x: f32, y: f32, tint: Tint) {
        self.paint
            .shape(&[[x, y + 5.0], [x + 8.0, y + 5.0], [x + 4.0, y]], tint);
    }

    pub fn fold(&mut self, name: &str, row: Area, words: &str, open: bool) -> bool {
        let look = self.look();
        let y = row.y + ((row.h - LINE) / 2.0).floor();
        let hit = self.press(name, row.wider(6.0), true);
        if open {
            self.arrow_down(row.x, y + 8.0, look.ink);
        } else {
            self.arrow_right([row.x + 1.0, y + 6.0], look.ink);
        }
        self.put(Style::Text, [row.x + 16.0, y], words, look.ink);
        hit
    }

    pub fn deed(&mut self, name: &str, row: Area, words: &str, key: &str, live: bool) -> bool {
        let look = self.look();
        let y = row.y + ((row.h - LINE) / 2.0).floor();
        let hit = self.press(name, row.wider(6.0), live);
        self.put(
            Style::Text,
            [row.x, y],
            words,
            if live { look.ink } else { look.off },
        );
        self.put_end(Style::Text, [row.x + row.w, y], key, look.dim);
        hit
    }
}
