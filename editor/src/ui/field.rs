use super::list::BAR;
use super::{Id, Press, Ui, id};
use crate::keys::{self, Mods};
use crate::paint::{Area, area};
use crate::window::{self, Button, Shape};
use nxmap::letters;

#[derive(Clone, Default)]
pub struct Edit {
    pub id: Id,
    pub words: String,
    pub caret: usize,
    pub anchor: usize,
    was: String,
    seen: String,
    sent: bool,
    past: Vec<(String, usize)>,
    next: Vec<(String, usize)>,
    typed: bool,
    off: f32,
    pub stale: bool,
}

impl Edit {
    pub fn new(id: Id, words: &str) -> Edit {
        Edit {
            id,
            words: words.into(),
            caret: words.len(),
            anchor: words.len(),
            was: words.into(),
            seen: words.into(),
            ..Edit::default()
        }
    }

    pub fn chosen(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    pub fn put(&mut self, words: &str) {
        let (from, to) = self.chosen();
        let letter = from == to && words.chars().count() == 1 && words != "\n";
        if !(letter && self.typed) {
            self.past.push((self.words.clone(), self.caret));
        }
        self.typed = letter;
        self.next.clear();
        self.words.replace_range(from..to, words);
        self.caret = from + words.len();
        self.anchor = self.caret;
    }

    fn meets(&mut self, words: &str, live: bool) {
        let own = std::mem::take(&mut self.sent);
        if words == self.seen {
            return;
        }
        self.seen = words.into();
        if own {
            return;
        }
        if live || self.words == self.was {
            let all = self.chosen() == (0, self.words.len());
            let last = self.caret == self.words.len();
            let caret = if last { words.len() } else { self.caret };
            self.words = words.into();
            self.past.clear();
            self.next.clear();
            self.go(words.floor_char_boundary(caret), false);
            if all {
                self.all();
            }
        }
        self.was = words.into();
    }

    pub fn go(&mut self, to: usize, keep: bool) {
        self.caret = to.min(self.words.len());
        self.typed = false;
        if !keep {
            self.anchor = self.caret;
        }
    }

    pub fn all(&mut self) {
        self.anchor = 0;
        self.go(self.words.len(), true);
    }

    fn is_all(&self) -> bool {
        self.anchor == 0 && self.caret == self.words.len()
    }

    fn before(&self, word: bool) -> usize {
        let left = &self.words[..self.caret];
        if word {
            let bare = left.trim_end_matches(|c: char| !c.is_alphanumeric());
            return bare.trim_end_matches(char::is_alphanumeric).len();
        }
        left.char_indices().next_back().map_or(0, |c| c.0)
    }

    fn after(&self, word: bool) -> usize {
        let right = &self.words[self.caret..];
        if word {
            let bare = right.trim_start_matches(char::is_alphanumeric);
            let bare = bare.trim_start_matches(|c: char| !c.is_alphanumeric());
            return self.words.len() - bare.len();
        }
        self.caret + right.chars().next().map_or(0, char::len_utf8)
    }

    fn spells(&mut self) -> Option<char> {
        let odd = letters::odd(&self.words)?;
        let to = |at: usize| letters::plain(&self.words[..at]).len();
        (self.caret, self.anchor) = (to(self.caret), to(self.anchor));
        self.words = letters::plain(&self.words);
        Some(odd)
    }

    fn turn_back(&mut self, forth: bool) {
        let (from, to) = if forth {
            (&mut self.next, &mut self.past)
        } else {
            (&mut self.past, &mut self.next)
        };
        if let Some((words, caret)) = from.pop() {
            to.push((std::mem::replace(&mut self.words, words), self.caret));
            self.caret = caret.min(self.words.len());
            self.anchor = self.caret;
            self.typed = false;
        }
    }

    pub fn key(&mut self, code: u32, mods: Mods) -> bool {
        let (keep, word) = (keys::shift(mods), keys::ctrl(mods));
        let (from, to) = self.chosen();
        match (code, word) {
            (97, true) => self.all(),
            (99, true) if from < to => window::copy(&self.words[from..to]),
            (120, true) if from < to => {
                window::copy(&self.words[from..to]);
                self.put("");
            }
            (118, true) => self.put(&window::paste().replace("\r\n", "\n")),
            (122, true) => self.turn_back(keep),
            (121, true) => self.turn_back(true),
            (keys::BACK, _) => {
                if from == to {
                    self.anchor = self.before(word);
                }
                self.put("");
            }
            (keys::DELETE, _) => {
                if from == to {
                    self.anchor = self.after(word);
                }
                self.put("");
            }
            (keys::LEFT, _) if from < to && !keep => self.go(from, false),
            (keys::RIGHT, _) if from < to && !keep => self.go(to, false),
            (keys::LEFT, _) => self.go(self.before(word), keep),
            (keys::RIGHT, _) => self.go(self.after(word), keep),
            (keys::HOME, _) => {
                let start = self.words[..self.caret].rfind('\n').map_or(0, |i| i + 1);
                self.go(if word { 0 } else { start }, keep);
            }
            (keys::END, _) => {
                let rest = &self.words[self.caret..];
                let end = self.caret + rest.find('\n').unwrap_or(rest.len());
                self.go(if word { self.words.len() } else { end }, keep);
            }
            _ => return false,
        }
        true
    }
}

#[derive(Clone, Copy, Default)]
pub struct Field<'a> {
    pub hint: &'a str,
    pub icon: &'a str,
    pub unit: &'a str,
    pub live: bool,
    pub bare: bool,
    pub changed: bool,
    pub tall: bool,
    pub dim: bool,
    pub game: bool,
    pub whole: bool,
}

#[derive(Clone, Copy)]
pub struct Number<'a> {
    pub unit: &'a str,
    pub step: f64,
    pub least: f64,
    pub most: f64,
    pub places: usize,
}

pub const WHOLE: Number = Number {
    unit: "",
    step: 1.0,
    least: f64::NEG_INFINITY,
    most: f64::INFINITY,
    places: 3,
};

impl Default for Number<'_> {
    fn default() -> Self {
        WHOLE
    }
}

impl Number<'_> {
    pub fn show(&self, value: f64) -> String {
        if !value.is_finite() {
            return String::new();
        }
        let words = format!("{value:.*}", self.places);
        let words = if words.contains('.') {
            words.trim_end_matches('0').trim_end_matches('.')
        } else {
            &words
        };
        if words == "-0" {
            "0".into()
        } else {
            words.into()
        }
    }

    pub fn read(&self, words: &str) -> Option<f64> {
        let bare = words.trim().strip_suffix(self.unit).unwrap_or(words.trim());
        let bare = bare.trim_end_matches('%').trim().replace(',', ".");
        let value: f64 = bare.parse().ok()?;
        let round = 10f64.powi(self.places as i32);
        let value = (value * round).round() / round;
        value
            .is_finite()
            .then(|| value.clamp(self.least, self.most))
    }
}

const ROW: f32 = 19.0;

struct Lay {
    rows: Vec<(usize, usize)>,
}

impl Lay {
    fn row(&self, at: usize) -> usize {
        self.rows.iter().rposition(|r| r.0 <= at).unwrap_or(0)
    }

    fn high(&self) -> f32 {
        self.rows.len() as f32 * ROW + 2.0
    }
}

impl Ui {
    fn lay(&mut self, words: &str, room: Option<f32>) -> Lay {
        let Some(room) = room else {
            return Lay {
                rows: vec![(0, words.len())],
            };
        };
        let mut rows = vec![];
        let (mut from, mut gap, mut sum) = (0, None, 0.0);
        for (i, c) in words.char_indices() {
            if c == '\n' {
                rows.push((from, i));
                (from, gap, sum) = (i + 1, None, 0.0);
                continue;
            }
            sum += self.wide(c.encode_utf8(&mut [0; 4]));
            if sum > room && i > from {
                let cut = gap.unwrap_or(i);
                rows.push((from, cut));
                from = cut;
                gap = None;
                sum = self.wide(&words[from..i + c.len_utf8()]);
            }
            if c == ' ' {
                gap = Some(i + 1);
            }
        }
        rows.push((from, words.len()));
        Lay { rows }
    }

    fn nearest(&mut self, words: &str, row: (usize, usize), x: f32) -> usize {
        let mut at = 0.0;
        for (i, c) in words[row.0..row.1].char_indices() {
            let wide = self.wide(c.encode_utf8(&mut [0; 4]));
            if x < at + wide / 2.0 {
                return row.0 + i;
            }
            at += wide;
        }
        row.1
    }

    fn rolled(&mut self, name: &str, area_: Area, words: &str, room: &mut Area) -> f32 {
        let me = id(name);
        let mine = self.edit.as_ref().filter(|e| e.id == me);
        let words = mine.map_or(words, |e| &e.words).to_owned();
        if self.lay(&words, Some(room.w)).high() <= area_.h {
            self.scrolls.remove(&me);
            return 0.0;
        }
        let mut bar = area_.shrink(1.0).right(BAR);
        bar.x += 1.0;
        room.w = bar.x - 4.0 - room.x;
        let whole = self.lay(&words, Some(room.w)).high();
        if self.over(area_) {
            self.rolls.1 = Some(area_);
        }
        let old = self.scrolls.get(&me).copied().unwrap_or(0.0);
        let off = old - self.wheel(area_) * 3.0 * ROW;
        let off = self.bar(name, bar, whole, off);
        off.clamp(0.0, (whole - area_.h).max(0.0)).round()
    }

    pub fn field(&mut self, name: &str, area_: Area, words: &str, style: &Field) -> Option<String> {
        let look = self.look();
        let me = id(name);
        let classic = look.is_classic();
        let ground = if style.changed && classic {
            look.changed
        } else {
            look.field
        };
        self.paint.fill(area_, ground);
        let mut room = area_;
        room.left(if style.bare { 4.0 } else { 5.0 });
        room.right(4.0);
        let mut off = 0.0;
        if style.tall {
            off = self.rolled(name, area_, words, &mut room);
        }
        let touch = self.touch(name, area_);
        let mut here = self.ring(name);
        if here {
            self.found(name, area_);
        }
        let mut out = None;
        if touch.over || touch.held.is_some() {
            self.cursor = Shape::Text;
        }
        let enters = touch.press == Some(Button::Left) && !here;
        if enters {
            self.focus = me;
            here = true;
        }
        if here && self.edit.as_ref().is_none_or(|e| e.id != me) {
            let mut edit = Edit::new(me, words);
            if self.by_key {
                edit.all();
            }
            self.edit = Some(edit);
        }
        if !classic {
            let low = area_.y + area_.h;
            let (left, long) = (room.x, area_.x + area_.w - room.x);
            if here {
                self.paint.fill(area(left, low - 1.0, long, 2.0), look.ink);
            } else if touch.over || !style.bare {
                let tint = if touch.over { look.ink } else { look.line2 };
                self.paint.across(left, low, long, tint);
            }
        } else if !style.bare {
            let hot = here || touch.over;
            self.paint
                .frame(area_, if hot { look.on_line } else { look.line2 });
        } else if here {
            self.paint.frame(area_, look.on_line);
        }
        if !style.icon.is_empty() && classic {
            let side = room.left(16.0);
            self.paint
                .icon(style.icon, side.x - 2.0, area_.y + 1.0, 255);
        }
        let top = if style.tall {
            1.0
        } else {
            ((area_.h - 16.0) / 2.0).floor()
        };
        let first = area_.y + top;
        let mut origin = [room.x, first - off];
        let wrap = style.tall.then_some(room.w);
        self.paint
            .clip(area(room.x - 1.0, area_.y, room.w + 2.0, area_.h));
        let mine = self.edit.take_if(|e| e.id == me);
        if let Some(mut edit) = mine {
            edit.meets(words, style.live);
            let before = edit.words.clone();
            let caret = edit.caret;
            let mut follows = false;
            let mut done = !here;
            let mut lay = self.lay(&edit.words, wrap);
            let spot = |ui: &mut Ui, lay: &Lay, edit: &Edit| {
                let row = ((ui.mouse[1] - origin[1]) / ROW).max(0.0) as usize;
                let row = lay.rows[row.min(lay.rows.len() - 1)];
                ui.nearest(&edit.words, row, ui.mouse[0] - origin[0] + edit.off)
            };
            if touch.twice || enters && (style.whole || !style.icon.is_empty()) {
                edit.all();
            } else if touch.press == Some(Button::Left) {
                let at = spot(self, &lay, &edit);
                edit.go(at, keys::shift(self.mods));
            } else if touch.held == Some(Button::Left)
                && touch.by != [0.0; 2]
                && !(style.whole && edit.is_all())
            {
                let at = spot(self, &lay, &edit);
                edit.go(at, true);
            }
            for press in self.write(name, area_, false) {
                follows = true;
                match press {
                    Press::Text(words) => edit.put(&words),
                    Press::Key(keys::ESC, _) => {
                        edit.words = edit.was.clone();
                        edit.all();
                        done = true;
                    }
                    Press::Key(keys::ENTER | keys::PAD_ENTER, mods) => {
                        if style.tall && !keys::ctrl(mods) {
                            edit.put("\n");
                        } else {
                            done = true;
                        }
                    }
                    Press::Key(code @ (keys::UP | keys::DOWN), mods) if style.tall => {
                        let row = lay.row(edit.caret);
                        let next = if code == keys::UP {
                            row.checked_sub(1)
                        } else {
                            Some(row + 1)
                        };
                        if let Some(next) = next.and_then(|n| lay.rows.get(n)).copied() {
                            let left = edit.words[lay.rows[row].0..edit.caret].to_string();
                            let x = self.wide(&left);
                            let at = self.nearest(&edit.words, next, x);
                            edit.go(at, keys::shift(mods));
                        }
                    }
                    Press::Key(code, mods) => {
                        edit.key(code, mods);
                        if !style.tall && edit.words.contains('\n') {
                            edit.words = edit.words.replace('\n', " ");
                        }
                    }
                }
                if style.game
                    && !done
                    && let Some(odd) = edit.spells()
                {
                    self.odd = Some(odd);
                }
                lay = self.lay(&edit.words, wrap);
            }
            if follows || edit.caret != caret {
                let at = lay.row(edit.caret) as f32 * ROW;
                off = off.min(at).max(at + ROW + 2.0 - area_.h);
            }
            off = off.min(lay.high() - area_.h).max(0.0);
            if !style.tall {
                off = 0.0;
            }
            origin[1] = first - off;
            self.show_edit(&mut edit, &lay, origin, room.w, here && !done);
            if style.live {
                out = (edit.words != before).then(|| edit.words.clone());
                edit.sent = out.is_some();
            } else if done && edit.words != edit.was {
                out = Some(edit.words.clone());
            }
            if done {
                if here {
                    self.leave();
                }
                self.again = true;
            } else {
                self.edit = Some(edit);
            }
        } else if words.is_empty() {
            self.say(origin, style.hint, look.dim);
        } else {
            let lay = self.lay(words, wrap);
            let tint = if style.dim { look.dim } else { look.ink };
            for (i, row) in lay.rows.iter().enumerate() {
                let line = [origin[0], origin[1] + i as f32 * ROW];
                self.say(line, words[row.0..row.1].trim_end(), tint);
            }
            if !style.unit.is_empty() {
                let wide = self.wide(words);
                self.say([origin[0] + wide + 3.0, origin[1]], style.unit, tint);
            }
        }
        if style.tall && off > 0.0 {
            self.scrolls.insert(me, off);
        } else {
            self.scrolls.remove(&me);
        }
        self.paint.unclip();
        out
    }

    fn show_edit(&mut self, edit: &mut Edit, lay: &Lay, origin: [f32; 2], room: f32, on: bool) {
        let look = self.look();
        let (from, to) = edit.chosen();
        let here = lay.row(edit.caret);
        let left = edit.words[lay.rows[here].0..edit.caret].to_string();
        let caret = self.wide(&left);
        let room = room.max(1.0);
        if lay.rows.len() == 1 {
            let whole = self.wide(&edit.words.clone());
            edit.off = edit
                .off
                .clamp(caret - room + 1.0, caret)
                .clamp(0.0, (whole - room + 1.0).max(0.0));
        }
        for (i, (a, b)) in lay.rows.iter().copied().enumerate() {
            let x = origin[0] - edit.off;
            let y = origin[1] + i as f32 * ROW;
            let (lo, hi) = (from.clamp(a, b), to.clamp(a, b));
            if on && lo < hi {
                let (s, t) = (edit.words[a..lo].to_string(), edit.words[a..hi].to_string());
                let (s, t) = (self.wide(&s), self.wide(&t));
                self.paint.fill(area(x + s, y, t - s, 16.0), look.on);
            }
            self.say([x, y], &edit.words[a..b], look.ink);
            if on && i == here {
                self.paint.down((x + caret).round(), y, 16.0, look.ink);
                self.typing = Some(area(x + caret, y, 1.0, 16.0).times(self.zoom));
            }
        }
    }

    pub fn number(
        &mut self,
        name: &str,
        area_: Area,
        value: f64,
        kind: &Number,
        style: &Field,
    ) -> Option<f64> {
        let words = kind.show(value);
        let style = Field {
            unit: kind.unit,
            whole: true,
            hint: if value.is_nan() { "mixed" } else { "" },
            ..*style
        };
        let mut steps = 0.0;
        if self.has_focus(name) && self.live() {
            for (code, by) in [(keys::UP, 1.0), (keys::DOWN, -1.0)] {
                while self.take_key(code).is_some() {
                    steps += by;
                }
            }
        }
        if steps != 0.0
            && let Some(edit) = self.edit.as_mut().filter(|e| e.id == id(name))
            && let Some(now) = kind.read(&edit.words)
        {
            let next = kind.show((now + steps * kind.step).clamp(kind.least, kind.most));
            edit.all();
            edit.put(&next);
        }
        let words = self.field(name, area_, &words, &style)?;
        kind.read(&words).filter(|v| *v != value)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn numbers_with_units_are_read_and_shown() {
        let kind = Number {
            unit: "%",
            least: 0.0,
            most: 100.0,
            ..WHOLE
        };
        assert_eq!(kind.read(" 12 % "), Some(12.0));
        assert_eq!(kind.read("12%"), Some(12.0));
        assert_eq!(kind.read("0,5"), Some(0.5));
        assert_eq!(kind.read("900"), Some(100.0));
        assert_eq!(kind.read("many"), None);
        assert_eq!(kind.read("inf"), None);
        assert_eq!(
            [
                kind.show(12.5),
                kind.show(12.0),
                kind.show(-0.0001),
                kind.show(1200.0)
            ],
            ["12.5", "12", "0", "1200"]
        );
        assert_eq!(kind.show(f64::NAN), "");
    }

    #[test]
    fn typing_is_taken_back_word_by_word() {
        let mut edit = Edit::new(1, "Tür");
        for c in ["n", "e", "u"] {
            edit.put(c);
        }
        edit.key(keys::BACK, 0);
        assert_eq!(edit.words, "Türne");
        edit.key(122, 0x40);
        assert_eq!(edit.words, "Türneu");
        edit.key(122, 0x40);
        assert_eq!(edit.words, "Tür");
        edit.key(121, 0x40);
        assert_eq!(edit.words, "Türneu");
        edit.key(keys::HOME, 1);
        edit.put("x");
        assert_eq!(edit.words, "x");
    }

    #[test]
    fn an_open_field_shows_what_came_from_outside() {
        let mut edit = Edit::new(1, "mine");
        edit.meets("theirs, ü", true);
        assert_eq!(
            (edit.words.as_str(), edit.chosen()),
            ("theirs, ü", (10, 10))
        );
        edit.go(4, false);
        edit.put("\n");
        edit.sent = true;
        edit.meets("thei\nrs", true);
        edit.meets("thei\nrs", true);
        assert_eq!(edit.words, "thei\nrs, ü");
        edit.meets("new", true);
        assert_eq!((edit.words.as_str(), edit.chosen()), ("new", (3, 3)));
        edit.key(122, 0x40);
        assert_eq!(edit.words, "new");

        let mut number = Edit::new(1, "64");
        number.meets("96", false);
        assert_eq!(number.words, "96");
        number.all();
        number.put("128");
        number.meets("32", false);
        assert_eq!((number.words.as_str(), number.was.as_str()), ("128", "32"));
    }

    #[test]
    fn the_caret_never_stands_inside_a_letter() {
        let mut edit = Edit::new(1, "aüb ж Größe");
        for code in [
            keys::LEFT,
            keys::RIGHT,
            keys::HOME,
            keys::DELETE,
            keys::BACK,
            keys::END,
        ] {
            for mods in [0, 1, 0x40, 0x41] {
                edit.key(code, mods);
                assert!(
                    edit.words.is_char_boundary(edit.caret)
                        && edit.words.is_char_boundary(edit.anchor)
                );
            }
        }
    }
}
