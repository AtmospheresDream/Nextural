use super::{Id, Touch, Ui, id};
use crate::keys;
use crate::look::{Edge, Tint, rgb, view};
use crate::paint::{Area, area};
use crate::window::{Button, Shape};

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Side {
    #[default]
    Below,
    Above,
    Right,
}

impl Ui {
    pub fn pushed(&mut self, name: &str) -> bool {
        let here = self.ring(name);
        here && self.live()
            && [keys::SPACE, keys::ENTER, keys::PAD_ENTER]
                .iter()
                .any(|k| self.take_key(*k).is_some())
    }

    pub(super) fn found(&mut self, name: &str, area: Area) {
        if self.by_key && self.shown != id(name) && self.skin().is_some() {
            self.shown = id(name);
            self.wanted = Some(area);
        }
    }

    pub fn halo(&mut self, name: &str, area: Area) {
        if self.by_key && self.has_focus(name) {
            self.found(name, area);
            let tint = self.look().on_line;
            self.paint.ring(area.shrink(-2.0), 2.0, tint);
        }
    }

    pub fn button(&mut self, name: &str, area_: Area, words: &str, live: bool) -> bool {
        let look = self.look();
        let touch = if live {
            self.touch(name, area_)
        } else {
            Touch::default()
        };
        let pushed = live && self.pushed(name);
        let down = touch.held.is_some() && touch.over;
        if let Some(skin) = self.skin() {
            let at = match (down, touch.over || self.has_focus(name) && self.by_key) {
                (true, _) => 2,
                (_, true) => 1,
                _ => 0,
            };
            self.slab(area_, &skin.push[at]);
            let words = self.fit(words, area_.w - 6.0);
            let wide = self.wide(&words);
            let left = ((area_.w - wide) / 2.0).round();
            let x = area_.x + if skin.push_left { left.min(8.0) } else { left };
            let y = area_.y + ((area_.h - 16.0) / 2.0).round();
            let ink = if live { skin.push[at].ink } else { look.off };
            self.say([x, y], &words, ink);
            self.halo(name, area_);
            return touch.click || pushed;
        }
        let ground = if down {
            look.on
        } else if touch.over {
            look.changed
        } else {
            look.field
        };
        self.paint.fill(area_, ground);
        self.paint
            .frame(area_, if touch.over { look.on_line } else { look.line2 });
        let wide = self.wide(words);
        let x = area_.x + ((area_.w - wide) / 2.0).round();
        let y = area_.y + ((area_.h - 16.0) / 2.0).round();
        self.say([x, y], words, if live { look.ink } else { look.off });
        self.halo(name, area_);
        touch.click || pushed
    }

    pub fn icon_button(
        &mut self,
        name: &str,
        area_: Area,
        icon: &str,
        on: bool,
        live: bool,
    ) -> bool {
        let touch = if live {
            self.touch(name, area_)
        } else {
            self.name(name, area_);
            Touch::default()
        };
        self.show_icon(touch, area_, icon, on, !live)
    }

    pub fn word_button(
        &mut self,
        name: &str,
        area_: Area,
        icon: &str,
        words: &str,
        on: bool,
    ) -> bool {
        let look = self.look();
        let touch = self.touch(name, area_);
        if let Some(skin) = self.skin() {
            self.hot(touch, area_, &skin.tool, on);
        } else {
            if on || touch.held.is_some() && touch.over {
                self.paint.fill(area_, look.on);
            }
            if on || touch.over {
                self.paint.frame(area_, look.on_line);
            }
        }
        let y = area_.y + ((area_.h - 16.0) / 2.0).floor();
        self.paint.icon(icon, area_.x + 4.0, y, 255);
        let ink = match self.skin() {
            Some(skin) if touch.held.is_some() && touch.over => skin.tool[2].ink,
            Some(skin) if on => skin.tool[1].ink,
            Some(skin) if touch.over => skin.tool[0].ink,
            _ => look.ink,
        };
        self.say([area_.x + 23.0, y], words, ink);
        touch.click
    }

    pub fn pale_button(&mut self, name: &str, area_: Area, icon: &str) -> bool {
        let touch = self.touch(name, area_);
        self.show_icon(touch, area_, icon, false, true)
    }

    fn show_icon(&mut self, touch: Touch, area_: Area, icon: &str, on: bool, pale: bool) -> bool {
        let look = self.look();
        let down = touch.held.is_some() && touch.over;
        if let Some(skin) = self.skin() {
            self.hot(touch, area_, &skin.tool, on);
        } else {
            if on || down {
                self.paint.fill(area_, look.on);
            }
            if on || touch.over {
                self.paint.frame(area_, look.on_line);
            }
        }
        let x = area_.x + ((area_.w - 16.0) / 2.0).round();
        let y = area_.y + ((area_.h - 16.0) / 2.0).floor();
        self.paint.icon(icon, x, y, if pale { 84 } else { 255 });
        touch.click
    }

    pub fn check(
        &mut self,
        name: &str,
        at: [f32; 2],
        words: &str,
        on: bool,
        tint: Option<Tint>,
    ) -> bool {
        let look = self.look();
        let inner = look.typing();
        let wide = self.wide(words);
        let box_ = area(at[0], at[1], 13.0, 13.0);
        let all = area(at[0], at[1] - 2.0, 18.0 + wide, 18.0);
        let touch = self.touch(name, all);
        let pushed = self.pushed(name);
        match (on, tint) {
            (true, Some(tint)) => {
                self.paint.fill(box_, tint);
                self.paint.frame(box_, look.edge);
            }
            (false, Some(tint)) => {
                self.paint.fill(box_, look.field);
                self.paint.ring(box_, 2.0, tint);
            }
            (_, None) => {
                self.paint.fill(box_, inner.field);
                match self.skin() {
                    Some(skin) => {
                        let edge = match skin.field[usize::from(touch.over)] {
                            Edge::Sunk(top, _) if look.dark && !touch.over => {
                                Edge::Sunk(top, look.grey)
                            }
                            edge => edge,
                        };
                        self.paint.edge(box_, edge);
                    }
                    None => self
                        .paint
                        .frame(box_, if touch.over { look.on_line } else { look.line2 }),
                }
            }
        }
        if on {
            let ink = if tint.is_some() { rgb(0) } else { inner.ink };
            self.tick(at, ink);
        }
        self.say(
            [at[0] + 18.0, at[1] - 1.0],
            words,
            if on || self.skin().is_some() {
                look.ink
            } else {
                look.dim
            },
        );
        self.halo(name, all);
        touch.click || pushed
    }

    pub fn tick(&mut self, at: [f32; 2], tint: Tint) {
        let p = |x: f32, y: f32| [at[0] + 1.0 + x, at[1] + 1.0 + y];
        self.paint.line(p(2.0, 5.5), p(4.5, 8.0), 1.5, tint);
        self.paint.line(p(4.0, 8.5), p(9.5, 2.0), 1.5, tint);
    }

    pub fn radio(&mut self, name: &str, at: [f32; 2], words: &str, on: bool) -> bool {
        let look = self.look();
        let wide = self.wide(words);
        let all = area(at[0], at[1] - 2.0, 18.0 + wide, 18.0);
        let touch = self.touch(name, all);
        let pushed = self.pushed(name);
        self.paint
            .icon(if on { "radio.on" } else { "radio" }, at[0], at[1], 255);
        self.say([at[0] + 18.0, at[1] - 2.0], words, look.ink);
        self.halo(name, all);
        !on && (touch.click || pushed)
    }

    pub fn slider(&mut self, name: &str, area_: Area, value: f32) -> Option<f32> {
        let look = self.look();
        let touch = self.touch(name, area_);
        let here = self.ring(name);
        let run = area_.w - 9.0;
        let mut value = value.clamp(0.0, 1.0);
        let before = value;
        if touch.held == Some(Button::Left) {
            value = ((self.mouse[0] - area_.x - 4.5) / run).clamp(0.0, 1.0);
        }
        if here && self.live() {
            for (code, by) in [(keys::LEFT, -0.01), (keys::RIGHT, 0.01)] {
                if self.take_key(code).is_some() {
                    value = (value + by).clamp(0.0, 1.0);
                }
            }
        }
        let middle = (area_.y + area_.h / 2.0).round();
        let line = area(area_.x, middle - 2.0, area_.w, 4.0);
        self.paint.fill(line, look.field);
        self.paint.frame(line, look.line2);
        let thumb = area((area_.x + run * value).round(), middle - 8.0, 9.0, 16.0);
        let hot = touch.held.is_some() || touch.over;
        self.paint
            .fill(thumb, if hot { look.on } else { look.field });
        self.paint
            .frame(thumb, if hot { look.on_line } else { look.line2 });
        self.halo(name, area_);
        (value != before).then_some(value)
    }

    pub fn tabs(
        &mut self,
        name: &str,
        area_: Area,
        words: &[&str],
        on: usize,
        bright: bool,
    ) -> Option<usize> {
        let look = self.look();
        let low = area_.y + area_.h - 1.0;
        self.paint.across(area_.x, low, area_.w, look.line2);
        let mut x = area_.x + 6.0;
        let mut out = None;
        for (i, word) in words.iter().enumerate() {
            let wide = self.whole(word) + 18.0;
            let tab = area(x, low - 20.0, wide, 21.0);
            let touch = self.touch(&format!("{name}.{}", slug(word)), tab);
            if i == on {
                self.paint
                    .fill(tab, if bright { look.field } else { look.ground });
                self.paint.across(tab.x, tab.y, tab.w, look.line2);
                self.paint.down(tab.x, tab.y, tab.h, look.line2);
                self.paint
                    .down(tab.x + tab.w - self.paint.hair(), tab.y, tab.h, look.line2);
                self.say([x + 9.0, low - 18.0], word, look.ink);
            } else {
                let tint = if touch.over { look.ink } else { look.dim };
                self.say([x + 9.0, low - 17.0], word, tint);
                if touch.press == Some(Button::Left) {
                    out = Some(i);
                }
            }
            x += wide;
        }
        out
    }

    pub fn split(&mut self, name: &str, area_: Area, across: bool) -> f32 {
        let touch = self.touch(name, area_);
        if touch.over || touch.held.is_some() {
            self.cursor = if across { Shape::Across } else { Shape::Down };
        }
        match touch.held {
            Some(Button::Left) if across => touch.by[0],
            Some(Button::Left) => touch.by[1],
            _ => 0.0,
        }
    }

    pub fn arrow_down(&mut self, x: f32, y: f32, tint: Tint) {
        self.paint
            .shape(&[[x, y], [x + 7.0, y], [x + 3.5, y + 4.0]], tint);
    }

    pub fn tag(&mut self, middle: [f32; 2], words: &str, tint: Tint) -> Area {
        let wide = self.whole(words) + 6.0;
        let place = area(
            (middle[0] - wide / 2.0).round(),
            (middle[1] - 8.0).round(),
            wide,
            15.0,
        );
        let room = self.paint.clipped().map(|c| (c, c.cross(&place)));
        let place = match room {
            Some((room, both)) if both.w > 0.0 && both.h > 0.0 => place.kept_in(&room),
            _ => place,
        };
        self.tags.push(place);
        self.paint.fill(place, [0, 0, 0, 220]);
        self.say([place.x + 3.0, place.y], words, tint);
        place
    }

    pub fn grip(&mut self, middle: [f32; 2], hot: bool) {
        let box_ = area(middle[0].round() - 4.0, middle[1].round() - 4.0, 9.0, 9.0);
        self.tags.push(box_);
        self.paint.fill(box_, rgb(0));
        let inner = box_.shrink(1.0);
        self.paint
            .fill(inner, if hot { view::CHOSEN } else { rgb(0xff_ff_ff) });
    }

    pub fn dial(&mut self, name: &str, middle: [f32; 2], angle: f64) -> Option<f64> {
        let look = self.look();
        let touch = self.touch(name, area(middle[0] - 9.0, middle[1] - 9.0, 18.0, 18.0));
        self.paint
            .icon("dial", middle[0] - 8.5, middle[1] - 8.5, 255);
        let turn = angle.to_radians();
        let tip = [
            middle[0] - 6.0 * turn.sin() as f32,
            middle[1] - 6.0 * turn.cos() as f32,
        ];
        if angle.is_finite() {
            self.paint.line(middle, tip, 2.0, rgb(0xd9_40_2f));
        }
        if touch.over {
            self.paint.frame(
                area(middle[0] - 9.0, middle[1] - 9.0, 18.0, 18.0),
                look.on_line,
            );
        }
        let [dx, dy] = [middle[0] - self.mouse[0], middle[1] - self.mouse[1]];
        let far = dx.hypot(dy) > 2.0;
        if touch.held != Some(Button::Left) || touch.by == [0.0; 2] && touch.press.is_none() || !far
        {
            return None;
        }
        let step = if keys::shift(self.mods) { 1.0 } else { 15.0 };
        let next = f64::from(dx.atan2(dy)).to_degrees();
        let next = ((next / step).round() * step).rem_euclid(360.0);
        (next != angle).then_some(next)
    }

    pub fn swatch(&mut self, name: &str, area_: Area, tint: [u8; 3]) -> Option<[u8; 3]> {
        let look = self.look();
        let touch = self.touch(name, area_);
        let pushed = self.pushed(name);
        self.paint.fill(area_, look.field);
        self.paint
            .fill(area_.shrink(2.0), [tint[0], tint[1], tint[2], 255]);
        self.paint
            .frame(area_, if touch.over { look.on_line } else { look.line2 });
        self.halo(name, area_);
        let panel = format!("{name}.colours");
        if touch.click || pushed {
            self.open_panel(&panel, area_);
        }
        let mut out = None;
        self.panel(&panel, [212.0, 128.0], |ui, mut room| {
            out = ui.mixer(&panel, &mut room, tint);
        });
        out
    }

    fn mixer(&mut self, name: &str, room: &mut Area, tint: [u8; 3]) -> Option<[u8; 3]> {
        let look = self.look();
        let key = |i: usize| -> Id { id(&format!("{name}.{i}")) };
        let kept = [0, 1, 2].map(|i| self.scrolls.get(&key(i)).copied().unwrap_or(0.0));
        let mut mix = if to_rgb(kept) == tint {
            kept
        } else {
            to_mix(tint)
        };
        let mut out = None;
        for (i, words) in ["Colour", "Strength", "Light"].iter().enumerate() {
            let mut row = room.top(24.0);
            let left = row.left(58.0);
            self.say([left.x, left.y + 4.0], words, look.dim);
            let width = row.w / 16.0;
            for n in 0..16 {
                let mut sample = if i == 0 { [0.0, 1.0, 1.0] } else { mix };
                sample[i] = n as f32 / 15.0;
                let [r, g, b] = to_rgb(sample);
                self.paint.fill(
                    area(row.x + width * n as f32, row.y, width, 4.0),
                    [r, g, b, 255],
                );
            }
            if let Some(value) = self.slider(&format!("{name}.{}", slug(words)), row, mix[i]) {
                mix[i] = value;
                out = Some(to_rgb(mix));
            }
        }
        room.top(8.0);
        let mut row = room.top(20.0);
        let now = out.unwrap_or(tint);
        self.paint
            .fill(row.left(50.0), [now[0], now[1], now[2], 255]);
        row.left(8.0);
        let words = format!("{:02x}{:02x}{:02x}", now[0], now[1], now[2]);
        let style = super::Field::default();
        if let Some(words) = self.field(&format!("{name}.code"), row.left(64.0), &words, &style)
            && let Ok(value) = u32::from_str_radix(words.trim_start_matches('#'), 16)
            && words.trim_start_matches('#').len() == 6
        {
            let [r, g, b, _] = rgb(value);
            out = Some([r, g, b]);
            mix = to_mix([r, g, b]);
        }
        for (i, part) in mix.into_iter().enumerate() {
            self.scrolls.insert(key(i), part);
        }
        out
    }
}

pub fn slug(words: &str) -> String {
    let lower = words.to_lowercase();
    lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

fn to_mix(tint: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = tint.map(|v| f32::from(v) / 255.0);
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let span = most - least;
    let turn = if span == 0.0 {
        0.0
    } else if most == r {
        ((g - b) / span).rem_euclid(6.0)
    } else if most == g {
        (b - r) / span + 2.0
    } else {
        (r - g) / span + 4.0
    };
    [
        turn / 6.0,
        if most == 0.0 { 0.0 } else { span / most },
        most,
    ]
}

fn to_rgb([turn, strong, light]: [f32; 3]) -> [u8; 3] {
    [5.0, 3.0, 1.0].map(|n| {
        let k = (n + turn * 6.0) % 6.0;
        let part = light - light * strong * k.min(4.0 - k).clamp(0.0, 1.0);
        (part * 255.0).round() as u8
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_come_back_the_same() {
        for tint in [
            [0, 0, 0],
            [255, 255, 255],
            [200, 10, 60],
            [12, 200, 199],
            [90, 80, 230],
            [7, 7, 7],
        ] {
            assert_eq!(to_rgb(to_mix(tint)), tint);
        }
    }

    #[test]
    fn names_for_the_driver_have_no_spaces() {
        assert_eq!(slug("Doors, switches"), "doors-switches");
        assert_eq!(slug("When it dies"), "when-it-dies");
    }
}
