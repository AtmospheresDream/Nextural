use super::{Field, Id, Ui, id, place};
use crate::keys;
use crate::look::view;
use crate::paint::{Area, Image, area};
use crate::window::Button;
use std::collections::HashMap;
use std::rc::Rc;

const LONG: usize = 16;
const FIND: f32 = 25.0;
const TALLEST: f32 = 640.0;

#[derive(Clone, Default, Debug)]
pub struct Row {
    pub words: String,
    pub key: String,
    pub icon: &'static str,
    pub mark: bool,
    pub off: bool,
    pub bar: bool,
    pub tag: usize,
    pub name: &'static str,
    pub more: Vec<Row>,
    pub says: &'static str,
    pub pictured: bool,
}

impl Row {
    pub fn new(words: &str, tag: usize) -> Row {
        Row {
            words: words.into(),
            tag,
            ..Row::default()
        }
    }

    pub fn bar() -> Row {
        Row {
            bar: true,
            ..Row::default()
        }
    }

    pub fn head(words: &str) -> Row {
        Row {
            words: words.into(),
            ..Row::bar()
        }
    }

    fn high(&self, tall: f32) -> f32 {
        match (self.bar, self.words.is_empty(), self.pictured) {
            (true, true, _) => 9.0,
            (_, _, true) => 38.0 + tall,
            _ => 20.0 + tall,
        }
    }

    fn can(&self) -> bool {
        !self.bar && !self.off
    }
}

fn tall_in(rows: &[Row], tall: f32, room: f32) -> f32 {
    let whole: f32 = rows.iter().map(|r| r.high(tall)).sum();
    let count = rows.iter().filter(|r| r.high(tall) > 9.0).count().max(1);
    let over = ((whole + 10.0 - room) / count as f32).ceil();
    (tall - over.max(0.0)).max(-tall.min(2.0))
}

struct Sheet {
    at: Area,
    rows: Vec<Row>,
    hot: Option<usize>,
    off: f32,
}

impl Sheet {
    fn follow(&mut self, room: f32, tall: f32) {
        let Some(hot) = self.hot else {
            return;
        };
        let above: f32 = self.rows[..hot].iter().map(|r| r.high(tall)).sum();
        let least = above + self.rows[hot].high(tall) + 6.0 - (room - 14.0);
        self.off = self.off.max(least).min(above);
    }
}

pub struct Popup {
    pub id: Id,
    head: usize,
    sheets: Vec<Sheet>,
    from: [f32; 2],
    free: bool,
    find: Option<String>,
    all: Vec<Row>,
    pictures: HashMap<usize, Rc<Image>>,
    wants: Vec<usize>,
}

fn sift(all: &[Row], find: &str) -> Vec<Row> {
    let find = find.to_lowercase();
    let words: Vec<&str> = find.split_whitespace().collect();
    let Some(first) = words.first() else {
        return all.to_vec();
    };
    let fits = |row: &&Row| {
        let text = format!("{} {}", row.words, row.says).to_lowercase();
        !row.bar && words.iter().all(|w| text.contains(w))
    };
    let mut out: Vec<Row> = all.iter().filter(fits).cloned().collect();
    let rank = |row: &Row| {
        let name = row.words.to_lowercase();
        (!name.starts_with(first), !name.contains(first))
    };
    out.sort_by_key(rank);
    out
}

impl Ui {
    pub fn open_popup(&mut self, name: &str, anchor: Area, rows: Vec<Row>, head: usize) {
        let hot = rows.iter().position(|r| r.mark && r.can());
        self.popup = Some(Popup {
            id: id(name),
            head,
            sheets: vec![Sheet {
                at: anchor.times(self.zoom),
                rows,
                hot,
                off: 0.0,
            }],
            from: self.mouse.map(|v| v * self.zoom),
            free: false,
            find: None,
            all: vec![],
            pictures: HashMap::new(),
            wants: vec![],
        });
        self.picked = None;
        self.again = true;
    }

    pub fn popup_wants(&mut self, name: &str) -> Vec<usize> {
        let mine = self.popup.as_mut().filter(|p| p.id == id(name));
        mine.map(|p| std::mem::take(&mut p.wants))
            .unwrap_or_default()
    }

    pub fn popup_picture(&mut self, tag: usize, image: Rc<Image>) {
        if let Some(popup) = &mut self.popup {
            popup.pictures.insert(tag, image);
        }
    }

    pub fn picked(&mut self, name: &str) -> Option<usize> {
        let id = id(name);
        self.picked.take_if(|p| p.0 == id).map(|p| p.1)
    }

    pub fn popup_head(&self, name: &str) -> Option<usize> {
        self.popup
            .as_ref()
            .filter(|p| p.id == id(name))
            .map(|p| p.head)
    }

    pub fn menu(
        &mut self,
        name: &str,
        area_: Area,
        heads: &[&str],
        rows: impl Fn(usize) -> Vec<Row>,
    ) {
        let look = self.look();
        let skin = self.skin();
        let down = ((area_.h - 18.0) / 2.0).round();
        let mut x = area_.x;
        let turned = std::mem::take(&mut self.turned);
        let open = self.popup_head(name);
        let free = self.is_free();
        let mut next = open.map(|at| (at as i32 + turned).rem_euclid(heads.len() as i32) as usize);
        let mut boxes = vec![];
        for (i, words) in heads.iter().enumerate() {
            let wide = self.whole(words) + 15.0;
            let box_ = area(x, area_.y, wide, area_.h);
            self.name(&format!("{name}.{}", words.to_lowercase()), box_);
            boxes.push(box_);
            let over = box_.has(self.mouse) && (free || open.is_some());
            if over {
                if self.pressed.is_some_and(|p| p.0 == Button::Left) {
                    self.pressed = None;
                    next = if open == Some(i) { None } else { Some(i) };
                } else if open.is_some() && self.moved != [0.0; 2] {
                    next = Some(i);
                }
            }
            match (skin, open == Some(i)) {
                (Some(skin), true) => self.slab(box_, &skin.menu_open),
                (Some(skin), _) if over => self.slab(box_, &skin.menu_hot),
                (None, true) => self.paint.fill(box_, look.on),
                (None, _) if over => self.paint.fill(box_, look.changed),
                _ => {}
            }
            let ink = match skin {
                Some(skin) if open == Some(i) => skin.menu_open.ink,
                Some(skin) if over => skin.menu_hot.ink,
                Some(skin) => skin.menu.ink,
                None => look.ink,
            };
            self.say([x + 8.0, area_.y + down], words, ink);
            x += wide;
        }
        if free && self.writer.is_none() && self.take_key(keys::F1 + 9).is_some() {
            next = Some(0);
        }
        if next != open {
            self.popup = None;
            if let Some(i) = next {
                self.open_popup(name, boxes[i], rows(i), i);
                if turned != 0
                    && let Some(popup) = &mut self.popup
                {
                    popup.sheets[0].hot = popup.sheets[0].rows.iter().position(Row::can);
                }
            }
            self.again = true;
        }
    }

    fn tall(&self) -> f32 {
        if self.skin().is_some() { 2.0 } else { 0.0 }
    }

    pub fn show_popup(&mut self) {
        let Some(mut popup) = self.popup.take() else {
            return;
        };
        if let Some(places) = &mut self.places {
            places.retain(|name, _| !name.starts_with("popup."));
        }
        let look = self.look();
        let layer = self.paint.layer(3);
        let mut stays = true;
        let mut chosen = None;
        self.popup_text(&mut popup);
        self.popup_keys(&mut popup, &mut stays, &mut chosen);
        popup.wants.clear();
        let mut inside = false;
        let mut deeper = None;
        let skin = self.skin();
        let hangs = popup.id == id("menu") && skin.is_some();
        let usual = self.tall();
        for depth in 0..popup.sheets.len() {
            let sheet = &mut popup.sheets[depth];
            let find = popup.find.as_ref().filter(|_| depth == 0);
            let (top, most, rows) = match find {
                Some(_) => (FIND, TALLEST, &popup.all),
                None => (0.0, f32::MAX, &sheet.rows),
            };
            let bar = if hangs && depth == 0 {
                sheet.at.y + sheet.at.h
            } else {
                0.0
            };
            let tall = match find {
                Some(_) => usual,
                None => tall_in(rows, usual, self.size[1] - bar),
            };
            let sink = (tall / 2.0).floor();
            let whole: f32 = rows.iter().map(|r| r.high(tall)).sum();
            let mut wide = 0.0f32;
            for row in rows {
                let more = if row.more.is_empty() { 0.0 } else { 14.0 };
                let more = more + if row.pictured { 18.0 } else { 0.0 };
                wide = wide.max(self.wide(&row.words) + self.wide(&row.key) + more);
            }
            let wide = (wide + 62.0).max(sheet.at.w).ceil();
            let high = (whole + top + 6.0).min(self.size[1] - bar - 4.0).min(most);
            let mut box_ = place(sheet.at, wide, high, self.size);
            if depth > 0 {
                box_.x = sheet.at.x + sheet.at.w - 2.0;
                box_.y = (sheet.at.y - 3.0).min(self.size[1] - high - 2.0);
                if box_.x + wide > self.size[0] - 2.0 {
                    box_.x = (sheet.at.x - wide + 2.0).max(2.0);
                }
            }
            let over = box_.has(self.mouse);
            inside |= over;
            if over {
                sheet.off -= std::mem::take(&mut self.wheel) * 40.0;
            }
            let whole: f32 = sheet.rows.iter().map(|r| r.high(tall)).sum();
            let most = (whole + top + 6.0 - high).max(0.0);
            sheet.off = sheet.off.clamp(0.0, most);
            self.shadow(box_, 2.0);
            let mut inner = box_.shrink(3.0);
            if let Some(skin) = skin {
                self.slab(box_, &skin.popup);
                let side = area(box_.x + 1.0, box_.y + 1.0, 24.0, box_.h - 2.0);
                if !rows.iter().any(|r| r.pictured) {
                    self.slab(side, &skin.popup_side);
                }
                if hangs && depth == 0 && box_.y >= sheet.at.y + sheet.at.h - 1.0 {
                    let joint = area(sheet.at.x + 1.0, box_.y, sheet.at.w - 2.0, 1.0);
                    self.paint.fill(joint, skin.menu_open.tints[2]);
                }
            } else {
                self.paint.fill(box_, look.field);
                self.paint.frame(box_, look.line2);
            }
            if let Some(find) = find {
                let line = inner.top(top);
                let at = [line.x + 26.0, line.y + 3.0];
                self.paint.icon("look", line.x + 4.0, line.y + 3.0, 255);
                self.typing = Some(line);
                if find.is_empty() {
                    self.say(at, "type to find", look.dim);
                } else {
                    let words = self.fit(find, line.w - 34.0);
                    self.say(at, &words, look.ink);
                    let end = at[0] + self.wide(&words) + 1.0;
                    self.paint
                        .fill(area(end, line.y + 4.0, 1.0, 15.0), look.ink);
                }
                self.paint
                    .across(line.x, line.y + top - 3.0, line.w, look.line);
                if sheet.rows.is_empty() {
                    let at = [inner.x + 26.0, inner.y + 2.0];
                    self.say(at, "Nothing has that name.", look.dim);
                }
            }
            self.paint.clip(inner);
            let mut y = inner.y - sheet.off;
            for (i, row) in sheet.rows.iter().enumerate() {
                let line = area(inner.x, y, inner.w, row.high(tall));
                y += row.high(tall);
                if row.bar && !row.words.is_empty() {
                    if let Some(skin) = skin {
                        self.slab(line, &skin.section);
                        let at = [line.x + 6.0, line.y + 2.0 + sink];
                        self.bold(at, &row.words, skin.section.ink);
                        continue;
                    }
                    let line = area(line.x, line.y + 1.0, line.w, line.h - 2.0);
                    self.paint.fill(line, look.ground2);
                    self.say([line.x + 6.0, line.y], &row.words, look.dim);
                    continue;
                }
                if row.bar {
                    let left = if skin.is_some() { 28.0 } else { 4.0 };
                    self.paint
                        .across(line.x + left, line.y + 4.0, line.w - left - 4.0, look.line);
                    continue;
                }
                if line.y > inner.y + inner.h || line.y + line.h < inner.y {
                    continue;
                }
                if self.places.is_some() {
                    self.name(&format!("popup.{}", super::basic::slug(&row.words)), line);
                    if !row.name.is_empty() {
                        self.name(&format!("popup.{}", row.name), line);
                    }
                }
                let here = over && line.has(self.mouse);
                if here && (self.moved != [0.0; 2] || self.pressed.is_some()) {
                    sheet.hot = Some(i);
                    if row.can() {
                        deeper = Some((depth, i, line));
                    }
                }
                let hot = sheet.hot == Some(i);
                match skin.filter(|_| hot) {
                    Some(skin) if row.off => {
                        self.paint.edge(line, skin.popup_row.edge);
                    }
                    Some(skin) => self.slab(line, &skin.popup_row),
                    None if hot => {
                        self.paint
                            .fill(line, if row.off { look.ground } else { look.on });
                    }
                    None => {}
                }
                let lit = skin.filter(|_| hot && !row.off).map(|s| s.popup_row.ink);
                let tint = match lit {
                    Some(ink) => ink,
                    None if row.off => look.off,
                    None => look.ink,
                };
                if row.mark && row.pictured {
                    self.paint.fill(line, look.on);
                } else if row.mark && row.icon.is_empty() {
                    self.tick(
                        [line.x + 4.0, line.y + 3.0 + sink],
                        lit.unwrap_or(look.edge),
                    );
                } else if !row.icon.is_empty() {
                    if row.mark {
                        let box_ = area(line.x + 1.0, line.y + sink, 20.0, 20.0);
                        self.paint.fill(box_, look.on);
                        self.paint.frame(box_, look.on_line);
                    }
                    self.paint.icon(
                        row.icon,
                        line.x + 3.0,
                        line.y + 2.0 + sink,
                        if row.off { 84 } else { 255 },
                    );
                }
                let mut at = [line.x + 26.0, line.y + 2.0 + sink];
                if row.pictured {
                    let picture = area(line.x + 3.0, line.y + 1.0 + sink, 36.0, 36.0);
                    self.paint.fill(picture, crate::look::rgb(0));
                    if let Some(image) = popup.pictures.get(&row.tag) {
                        self.paint.image(image, picture, [0.0, 0.0, 1.0, 1.0]);
                    } else {
                        popup.wants.push(row.tag);
                    }
                    at = [line.x + 46.0, line.y + 11.0 + sink];
                }
                self.say(at, &row.words, tint);
                let right = line.x + line.w - 12.0;
                if row.more.is_empty() {
                    let wide = self.wide(&row.key);
                    let ink = lit.unwrap_or(look.dim);
                    self.say([right - wide, line.y + 2.0 + sink], &row.key, ink);
                } else {
                    let (a, b) = (right - 2.0, line.y + 6.5 + sink);
                    let ink = lit.unwrap_or(look.edge);
                    self.paint
                        .shape(&[[a, b], [a + 4.0, b + 3.5], [a, b + 7.0]], ink);
                }
                if here
                    && row.can()
                    && self.released == Some(Button::Left)
                    && popup.free
                    && row.more.is_empty()
                {
                    chosen = Some(row.tag);
                }
            }
            self.paint.unclip();
        }
        if let Some((depth, row, line)) = deeper {
            let more = popup.sheets[depth].rows[row].more.clone();
            popup.sheets.truncate(depth + 1);
            if !more.is_empty() {
                popup.sheets.push(Sheet {
                    at: line,
                    rows: more,
                    hot: None,
                    off: 0.0,
                });
                self.again = true;
            }
        }
        let far = [0, 1].map(|i| (self.mouse[i] - popup.from[i]).abs());
        popup.free |= far[0] + far[1] > 5.0 || self.pressed.is_some() || self.released.is_some();
        if self.pressed.is_some() && !inside {
            stays = false;
        }
        self.pressed = None;
        self.keys.clear();
        if chosen.is_some() {
            self.picked = chosen.map(|tag| (popup.id, tag));
            stays = false;
        }
        if stays {
            self.popup = Some(popup);
        } else {
            self.again = true;
        }
        self.paint.layer(layer);
    }

    fn popup_text(&mut self, popup: &mut Popup) {
        let tall = self.tall();
        let Some(find) = &mut popup.find else {
            let depth = popup.sheets.len() - 1;
            let sheet = &mut popup.sheets[depth];
            let tall = tall_in(&sheet.rows, tall, self.size[1]);
            let count = sheet.rows.len();
            for letter in 'a'..='z' {
                if self.take_key(letter as u32).is_some() {
                    let start = sheet.hot.map_or(0, |i| i + 1);
                    let begins = |i: &usize| {
                        let row = &sheet.rows[*i];
                        row.can() && row.words.to_lowercase().starts_with(letter)
                    };
                    let next = (0..count).map(|n| (start + n) % count).find(begins);
                    sheet.hot = next.or(sheet.hot);
                    sheet.follow(self.size[1], tall);
                }
            }
            return;
        };
        let was = find.clone();
        while self.take_key(keys::BACK).is_some() {
            find.pop();
        }
        for press in &self.keys {
            if let super::Press::Text(words) = press {
                find.push_str(words);
            }
        }
        if *find != was {
            let rows = sift(&popup.all, find.trim_start());
            let hot = rows.iter().position(Row::can);
            popup.sheets.truncate(1);
            let sheet = &mut popup.sheets[0];
            (sheet.rows, sheet.hot, sheet.off) = (rows, hot, 0.0);
            self.again = true;
        }
    }

    fn popup_keys(&mut self, popup: &mut Popup, stays: &mut bool, chosen: &mut Option<usize>) {
        let depth = popup.sheets.len() - 1;
        let sheet = &mut popup.sheets[depth];
        let count = sheet.rows.len();
        let finds = popup.find.is_some();
        let tall = match finds {
            true => self.tall(),
            false => tall_in(&sheet.rows, self.tall(), self.size[1]),
        };
        let room = if finds {
            (self.size[1] - 4.0).min(TALLEST) - FIND
        } else {
            self.size[1]
        };
        for (code, down) in [(keys::DOWN, true), (keys::UP, false)] {
            while self.take_key(code).is_some() && count > 0 {
                let start = sheet.hot.unwrap_or(if down { count - 1 } else { 0 });
                let step = |n: usize| (start + if down { n } else { count - n }) % count;
                sheet.hot = (1..=count).map(step).find(|i| sheet.rows[*i].can());
                sheet.follow(room, tall);
            }
        }
        let hot = sheet.hot.filter(|i| sheet.rows[*i].can());
        let enter = [keys::ENTER, keys::PAD_ENTER, keys::SPACE]
            .iter()
            .filter(|k| !finds || **k != keys::SPACE)
            .any(|k| self.take_key(*k).is_some());
        let right = self.take_key(keys::RIGHT).is_some();
        let left = self.take_key(keys::LEFT).is_some();
        match hot {
            Some(i) if (enter || right) && !sheet.rows[i].more.is_empty() => {
                let above: f32 = sheet.rows[..i].iter().map(|r| r.high(tall)).sum();
                let box_ = place(sheet.at, sheet.at.w.max(180.0), 0.0, self.size);
                let at = area(box_.x, box_.y + 3.0 + above, box_.w, 20.0);
                let rows = sheet.rows[i].more.clone();
                let hot = rows.iter().position(Row::can);
                popup.sheets.push(Sheet {
                    at,
                    rows,
                    hot,
                    off: 0.0,
                });
            }
            Some(i) if enter => *chosen = Some(sheet.rows[i].tag),
            _ if left && depth > 0 => {
                popup.sheets.pop();
            }
            _ if left || right => {
                self.turned = if right { 1 } else { -1 };
                self.again = true;
            }
            _ => {}
        }
        if self.take_key(keys::ESC).is_some() {
            if depth > 0 {
                popup.sheets.pop();
            } else {
                *stays = false;
            }
        }
    }

    pub fn drop_list(
        &mut self,
        name: &str,
        area_: Area,
        items: &[&str],
        chosen: Option<usize>,
        style: &Field,
    ) -> Option<usize> {
        let shown = chosen.and_then(|i| items.get(i)).copied();
        let rows = || {
            let row = |(i, words): (usize, &&str)| Row {
                mark: chosen == Some(i),
                ..Row::new(words, i)
            };
            items.iter().enumerate().map(row).collect()
        };
        self.drop_rows(name, area_, shown, rows, style)
            .filter(|i| Some(*i) != chosen)
    }

    pub fn drop_rows(
        &mut self,
        name: &str,
        area_: Area,
        shown: Option<&str>,
        rows: impl FnOnce() -> Vec<Row>,
        style: &Field,
    ) -> Option<usize> {
        let look = self.look().typing();
        let touch = self.touch(name, area_);
        let here = self.ring(name);
        let skin = self.skin();
        let marked = style.changed && skin.is_none();
        self.paint
            .fill(area_, if marked { look.changed } else { look.field });
        let hot = touch.over || here && self.by_key;
        if let Some(skin) = skin {
            if !style.bare {
                self.paint.edge(area_, skin.field[usize::from(hot)]);
            } else if here && self.by_key {
                self.paint.frame(area_, look.on_line);
            }
        } else if !style.bare || hot {
            self.paint
                .frame(area_, if hot { look.on_line } else { look.line2 });
        }
        let words = shown.unwrap_or(style.hint);
        let y = area_.y + ((area_.h - 16.0) / 2.0).floor();
        let left = area_.x + if style.bare { 4.0 } else { 5.0 };
        let tint = if style.dim || shown.is_none() {
            look.dim
        } else {
            look.ink
        };
        let line = area(left, y, area_.w - 22.0, 16.0);
        if style.changed && skin.is_some() {
            self.bold_in(line, words, tint);
        } else {
            self.say_in(line, words, tint);
        }
        if skin.is_some() && (hot || !style.bare) {
            let mut box_ = area_.shrink(1.0);
            self.drop_mark(box_.right(15.0), hot);
        } else {
            self.arrow_down(area_.x + area_.w - 13.0, y + 6.0, look.edge);
        }
        let opens = here
            && self.live()
            && [keys::SPACE, keys::ENTER, keys::DOWN]
                .iter()
                .any(|k| self.take_key(*k).is_some());
        if touch.press == Some(Button::Left) || opens {
            let rows = rows();
            let usual = self.tall();
            self.open_popup(name, area_, rows.clone(), 0);
            if let Some(popup) = self.popup.as_mut().filter(|_| rows.len() > LONG) {
                popup.find = Some(String::new());
                popup.all = rows;
                popup.sheets[0].follow((self.size[1] - 4.0).min(TALLEST) - FIND, usual);
            }
        }
        self.picked(name)
    }

    pub fn view_name(
        &mut self,
        name: &str,
        at: [f32; 2],
        words: &str,
        rows: impl FnOnce() -> Vec<Row>,
    ) {
        let wide = self.whole(words) + 24.0;
        let box_ = area(at[0], at[1], wide, 17.0);
        let touch = self.touch(name, box_);
        self.paint.fill(box_, view::GROUND);
        self.say([box_.x + 5.0, box_.y], words, crate::look::rgb(0xff_ff_ff));
        let tint = if touch.over {
            crate::look::rgb(0xff_ff_ff)
        } else {
            view::ARROW
        };
        self.arrow_down(box_.x + wide - 12.0, box_.y + 7.0, tint);
        if touch.press == Some(Button::Left) {
            self.open_popup(name, box_, rows(), 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_in_a_long_list_leaves_what_fits() {
        let one = |words: &str, says, tag| Row {
            says,
            ..Row::new(words, tag)
        };
        let all = [
            Row::head("On the ground"),
            one("Shotgun brute", "Brute with a shotgun", 0),
            one("Brute", "Brute", 1),
            Row::head("Flying"),
            one("Bat", "Flies", 2),
        ];
        let tags = |find: &str| sift(&all, find).iter().map(|r| r.tag).collect::<Vec<_>>();
        assert_eq!(sift(&all, " ").len(), 5);
        assert_eq!(tags("bru"), [1, 0]);
        assert_eq!(tags("with SHOT"), [0]);
        assert_eq!(tags("flies"), [2]);
        assert!(tags("cow").is_empty());
    }
}
