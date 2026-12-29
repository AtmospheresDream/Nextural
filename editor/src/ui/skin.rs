use super::{BAR, Style, Touch, Ui};
use crate::look::{Edge, Grip, Sign, Skin, Slab, Tint};
use crate::paint::{Area, Image, area};
use crate::window::Button;

pub const HEAD: f32 = 20.0;
const TIP: f32 = 9.0;

#[derive(Clone, Default)]
pub struct Tab {
    pub name: String,
    pub words: String,
    pub icon: &'static str,
}

impl Tab {
    pub fn new(name: &str, words: &str, icon: &'static str) -> Tab {
        Tab {
            name: name.into(),
            words: words.into(),
            icon,
        }
    }
}

impl Ui {
    pub fn skin(&self) -> Option<&'static Skin> {
        self.paint.look.skin
    }

    pub fn bar_wide(&self) -> f32 {
        self.skin().map_or(BAR, |s| s.bar_wide)
    }

    pub fn slab(&mut self, area_: Area, slab: &Slab) {
        self.paint.slab(area_, slab);
    }

    pub fn long_bold(&mut self, words: &str) -> f32 {
        self.long(Style::Bold, words).ceil()
    }

    pub fn bold_in(&mut self, area_: Area, words: &str, tint: Tint) {
        if area_.w > 0.0 {
            let words = self.fit_in(Style::Bold, words, area_.w);
            self.bold([area_.x, area_.y], &words, tint);
        }
    }

    pub(super) fn hot(&mut self, touch: Touch, area_: Area, slabs: &[Slab; 3], on: bool) {
        let down = touch.held.is_some() && touch.over;
        if down || on && touch.over {
            self.slab(area_, &slabs[2]);
        } else if on {
            self.slab(area_, &slabs[1]);
        } else if touch.over {
            self.slab(area_, &slabs[0]);
        }
    }

    pub fn cross(&mut self, at: [f32; 2], size: f32, tint: Tint) {
        let [x, y] = at;
        self.paint.line([x, y], [x + size, y + size], 1.5, tint);
        self.paint.line([x + size, y], [x, y + size], 1.5, tint);
    }

    pub fn sign(&mut self, at: [f32; 2], open: bool, kind: Sign, ink: Tint) {
        let [x, y] = at.map(f32::round);
        match kind {
            Sign::Box { ground, edge } => {
                let box_ = area(x, y, 9.0, 9.0);
                let ink = self.look().edge;
                self.paint.fill(box_, ground);
                self.paint.frame(box_, edge);
                self.paint.fill(area(x + 2.0, y + 4.0, 5.0, 1.0), ink);
                if !open {
                    self.paint.fill(area(x + 4.0, y + 2.0, 1.0, 5.0), ink);
                }
            }
            Sign::Arrow if open => {
                self.paint
                    .shape(&[[x, y + 2.0], [x + 9.0, y + 2.0], [x + 4.5, y + 7.0]], ink);
            }
            Sign::Arrow => {
                self.paint
                    .shape(&[[x + 2.0, y], [x + 7.0, y + 4.5], [x + 2.0, y + 9.0]], ink);
            }
        }
    }

    pub fn band(&mut self, area_: Area) -> f32 {
        let Some(skin) = self.skin() else {
            return area_.x;
        };
        self.slab(area_, &skin.band);
        self.holds_on(area_, skin.grip)
    }

    fn holds_on(&mut self, area_: Area, grip: Grip) -> f32 {
        let x = area_.x + 4.0;
        match grip {
            Grip::None => return area_.x + 4.0,
            Grip::Dots(dark, light) => {
                let mut y = area_.y + 5.0;
                while y + 6.0 < area_.y + area_.h {
                    self.paint.fill(area(x + 1.0, y + 1.0, 2.0, 2.0), light);
                    self.paint.fill(area(x, y, 2.0, 2.0), dark);
                    y += 4.0;
                }
            }
            Grip::Ridge(dark, light) => {
                let high = area_.h - 8.0;
                self.paint
                    .edge(area(x, area_.y + 4.0, 3.0, high), Edge::Raised(light, dark));
            }
        }
        area_.x + 10.0
    }

    pub fn cut_line(&mut self, x: f32, y: f32, high: f32) {
        let look = self.look();
        let [dark, light] = self.skin().map_or([look.line, look.ground], |s| s.cut);
        self.paint.down(x, y, high, dark);
        self.paint.down(x + 1.0, y + 1.0, high, light);
    }

    pub fn model(&mut self, image: &Image, box_: Area) {
        if let Some(plate) = self.skin().and_then(|s| s.plate) {
            self.slab(box_, &plate);
        }
        self.paint.image(image, box_, [0.0, 0.0, 1.0, 1.0]);
    }

    pub fn title(&mut self, bar: Area) -> Tint {
        let Some(skin) = self.skin() else {
            return self.look().ink;
        };
        self.slab(bar, &skin.window);
        skin.window.ink
    }

    pub fn window_head(&mut self, name: &str, area_: Area, words: &str, on: bool) -> bool {
        let Some(skin) = self.skin() else {
            return false;
        };
        let slab = &skin.head[usize::from(on)];
        self.slab(area_, slab);
        self.name(&format!("{name}.title"), area_);
        let mut line = area(area_.x + 5.0, area_.y + 2.0, area_.w - 28.0, 16.0);
        if skin.head_grip != Grip::None {
            let from = self.holds_on(area_, skin.head_grip) + 1.0;
            line.left(from - line.x);
        }
        self.bold_in(line, words, slab.ink);
        let box_ = area(
            area_.x + area_.w - 18.0,
            area_.y + ((area_.h - 15.0) / 2.0).floor(),
            15.0,
            15.0,
        );
        let key = format!("{name}.close");
        let touch = self.touch(&key, box_);
        self.hot(touch, box_, &skin.tool, false);
        let ink = if touch.over {
            skin.tool[0].ink
        } else {
            slab.ink
        };
        self.cross([box_.x + 4.0, box_.y + 4.0], 7.0, ink);
        self.hint(
            &key,
            box_,
            "Close. View brings it back",
            "",
            super::Side::Below,
        );
        touch.click
    }

    pub fn doc_tabs(&mut self, row: Area, tabs: &[Tab], on: usize) -> Option<usize> {
        let skin = self.skin()?;
        let low = row.y + row.h;
        let mut out = None;
        let gap = skin.slant.abs();
        let room = row.w - 40.0 - gap;
        let wides: Vec<f32> = tabs.iter().map(|t| self.long_bold(&t.words)).collect();
        let whole: f32 = wides.iter().map(|w| w + 44.0).sum();
        let less = ((whole - room) / tabs.len().max(1) as f32).max(0.0).ceil();
        let mut x = row.x + 4.0;
        let mut boxes = vec![];
        for wide in wides {
            let wide = (wide + 44.0 - less).max(40.0);
            boxes.push(area(x, row.y + 3.0, wide, row.h - 3.0));
            x += wide;
        }
        let line = match skin.tabs[0].edge {
            Edge::Line(tint) => tint,
            _ => self.look().line2,
        };
        let order = (0..tabs.len()).filter(|i| *i != on).rev().chain([on]);
        self.paint.across(row.x, low - 1.0, row.w, line);
        for i in order {
            let (Some(tab), Some(box_)) = (tabs.get(i), boxes.get(i).copied()) else {
                continue;
            };
            let here = i == on;
            let slab = &skin.tabs[usize::from(!here)];
            let touch = self.touch(&tab.name, box_);
            self.leaned(box_, slab, skin.slant, here);
            let from = if skin.slant > 0.0 { gap + 2.0 } else { 7.0 };
            let mut at = area(box_.x + from, box_.y + 3.0, box_.w - gap - 6.0, 16.0);
            if !tab.icon.is_empty() {
                self.paint.icon(tab.icon, at.x, at.y, 255);
                at.left(19.0);
            }
            if here {
                self.bold_in(at, &tab.words, slab.ink);
            } else {
                self.say_in(at, &tab.words, slab.ink);
                if touch.press == Some(Button::Left) {
                    out = Some(i);
                }
            }
        }
        out
    }

    fn leaned(&mut self, box_: Area, slab: &Slab, slant: f32, here: bool) {
        let low = box_.y + box_.h - if here { 0.0 } else { 1.0 };
        let left = box_.x;
        let turn = left + slant;
        let right = box_.x + box_.w;
        let edge = slab.edge.tint().unwrap_or(slab.tints[2]);
        if slant < 0.0 {
            let turn = right + slant;
            let bare = Slab {
                edge: Edge::None,
                ..*slab
            };
            self.slab(area(left, box_.y, turn - left, low - box_.y), &bare);
            self.paint
                .shape(&[[turn, box_.y], [right, low], [turn, low]], slab.tints[1]);
            self.paint
                .line([turn, box_.y + 0.5], [right, low], 1.0, edge);
            self.paint.across(left, box_.y, turn - left, edge);
            self.paint.down(left, box_.y, low - box_.y, edge);
            return;
        }
        if slant > 0.0 {
            self.paint
                .shape(&[[turn, box_.y], [turn, low], [left, low]], slab.tints[1]);
            let bare = Slab {
                edge: Edge::None,
                ..*slab
            };
            self.slab(area(turn, box_.y, right - turn, low - box_.y), &bare);
            self.paint
                .line([left, low], [turn, box_.y + 0.5], 1.0, edge);
            self.paint.across(turn, box_.y, right - turn, edge);
        } else {
            let whole = area(left, box_.y, box_.w, low - box_.y);
            self.paint.clip(whole);
            self.slab(area(left, box_.y, box_.w, whole.h + 3.0), slab);
            self.paint.unclip();
            return;
        }
        self.paint
            .down(right - self.paint.hair(), box_.y, low - box_.y, edge);
    }

    pub fn low_tabs(&mut self, row: Area, tabs: &[Tab], on: Option<usize>) -> (Option<usize>, f32) {
        let mut x = row.x + 4.0;
        let Some(skin) = self.skin() else {
            return (None, x);
        };
        let mut out = None;
        for (i, tab) in tabs.iter().enumerate() {
            let sign = if tab.icon.is_empty() { 0.0 } else { 19.0 };
            let here = on == Some(i);
            let wide = self.whole(&tab.words) + 14.0 + sign;
            let box_ = area(x, row.y, wide, row.h - 2.0);
            let touch = self.touch(&tab.name, box_);
            let slab = &skin.low[usize::from(!here)];
            if here {
                self.slab(box_, slab);
                self.paint
                    .fill(area(box_.x + 1.0, box_.y, box_.w - 2.0, 1.0), slab.tints[0]);
            } else if touch.over {
                self.slab(box_.shrink(1.0), &skin.row[1]);
            } else if i + 1 != on.unwrap_or(usize::MAX) {
                self.paint.down(
                    box_.x + box_.w - 1.0,
                    box_.y + 4.0,
                    box_.h - 8.0,
                    skin.cut[0],
                );
            }
            let y = row.y + ((row.h - 2.0 - 16.0) / 2.0).floor();
            if sign > 0.0 {
                self.paint.icon(tab.icon, x + 6.0, y, 255);
            }
            self.say([x + 7.0 + sign, y], &tab.words, slab.ink);
            if touch.press == Some(Button::Left) && !here {
                out = Some(i);
            }
            x += wide;
        }
        (out, x)
    }

    pub fn group_head(&mut self, name: &str, row: Area, words: &str, open: bool) -> bool {
        let Some(skin) = self.skin() else {
            return false;
        };
        let touch = self.touch(name, row);
        self.slab(row, &skin.group);
        let low = row.y + row.h - 1.0;
        if skin.group.edge == Edge::None {
            self.paint.across(row.x, row.y, row.w, skin.cut[1]);
            self.paint.across(row.x, low, row.w, skin.cut[0]);
        }
        let at = [row.x + 4.0, row.y + ((row.h - 9.0) / 2.0).floor()];
        self.sign(at, open, skin.signs[0], skin.group.ink);
        let y = row.y + ((row.h - 16.0) / 2.0).floor();
        let line = area(row.x + 18.0, y, row.w - 22.0, 16.0);
        self.bold_in(line, words, skin.group.ink);
        touch.press == Some(Button::Left)
    }

    pub fn heading(&mut self, name: &str, row: Area, words: &str) -> (f32, bool) {
        let Some(skin) = self.skin() else {
            self.tabs(name, area(row.x, row.y, row.w, 23.0), &[words], 0, false);
            return (23.0, true);
        };
        let line = area(row.x, row.y, row.w, 18.0);
        self.slab(line, &skin.section);
        self.paint
            .across(line.x, line.y + 18.0, line.w, self.paint.look.line);
        let words_ = area(line.x + 17.0, line.y + 1.0, line.w - 20.0, 16.0);
        self.bold_in(words_, words, skin.section.ink);
        let key = format!("{name}.head");
        let open = !self.shut.contains(&key);
        self.sign(
            [line.x + 2.0, line.y + 4.0],
            open,
            skin.signs[0],
            skin.section.ink,
        );
        if self.touch(&key, line).press == Some(Button::Left) {
            if open {
                self.shut.insert(key);
            } else {
                self.shut.remove(&key);
            }
            self.again();
        }
        (19.0, open)
    }

    pub fn progress(&mut self, box_: Area, part: f32) {
        let look = self.look();
        let part = part.clamp(0.0, 1.0);
        self.paint.fill(box_, look.field);
        let Some(skin) = self.skin() else {
            self.paint.frame(box_, look.line2);
            let mut done = box_.shrink(1.0);
            done.w = (done.w * part).round();
            self.paint.fill(done, look.on_line);
            return;
        };
        self.paint.edge(box_, skin.field[0]);
        let mut rest = box_.shrink(2.0);
        let end = rest.x + rest.w * part;
        while rest.x < end && rest.w > 0.0 {
            let long = rest.w.min(8.0);
            self.paint.fill(rest.left(long), look.on_line);
            rest.left(2.0);
        }
    }

    pub fn drop_mark(&mut self, box_: Area, hot: bool) {
        let Some(skin) = self.skin() else {
            return;
        };
        let slab = &skin.drop[usize::from(hot)];
        self.slab(box_, slab);
        let x = box_.x + ((box_.w - 7.0) / 2.0).floor();
        let y = box_.y + ((box_.h - 4.0) / 2.0).floor();
        self.paint
            .shape(&[[x, y], [x + 7.0, y], [x + 3.5, y + 4.0]], slab.ink);
    }

    pub fn row_mark(&mut self, line: Area, on: bool, over: bool) {
        if let Some(skin) = self.skin() {
            if on {
                self.slab(line, &skin.row[0]);
            } else if over {
                self.slab(line, &skin.row[1]);
            }
        }
    }

    pub fn boxed(&mut self, area_: Area, words: &str, on: bool) -> Area {
        let mut rest = area_;
        let Some(skin) = self.skin() else {
            return rest;
        };
        let head = rest.top(HEAD);
        let slab = &skin.head[usize::from(on)];
        self.slab(head, slab);
        self.bold_in(
            area(head.x + 7.0, head.y + 2.0, head.w - 12.0, 16.0),
            words,
            slab.ink,
        );
        self.paint.fill(rest, self.paint.look.field);
        self.paint.edge(rest, skin.note.edge);
        rest.shrink(TIP)
    }
}
