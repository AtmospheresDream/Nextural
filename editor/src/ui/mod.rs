mod basic;
mod field;
mod lids;
mod list;
mod popup;
mod sheet;
mod skin;

pub use basic::{Side, slug};
pub use field::{Edit, Field, Number, WHOLE};
pub use list::{BAR, Leaves, List, Pick, Twig};
pub use popup::Row;
pub use sheet::Sheet;
pub use skin::{HEAD, Tab};

use crate::keys::{self, Mods};
use crate::look::{Look, Tint};
use crate::paint::stage::{Port, Stage};
use crate::paint::{Area, Face, Painter, area};
use crate::window::{Button, Event, Shape};
use glow::HasContext;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::time::{Duration, Instant};

pub type Id = u64;

pub fn id(name: &str) -> Id {
    let mix = |sum: u64, b: u8| (sum ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    name.bytes().fold(0xcbf2_9ce4_8422_2325, mix).max(1)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Press {
    Key(u32, Mods),
    Text(String),
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Touch {
    pub over: bool,
    pub press: Option<Button>,
    pub held: Option<Button>,
    pub drop: Option<Button>,
    pub click: bool,
    pub twice: bool,
    pub from: [f32; 2],
    pub by: [f32; 2],
}

struct Held {
    id: Id,
    which: Button,
    from: [f32; 2],
}

#[derive(Clone, Copy)]
struct Writer {
    area: Area,
    live: bool,
    seen: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum Ghost {
    Press([f32; 2]),
    Move([f32; 2]),
    Release([f32; 2]),
}

const STILL: Duration = Duration::from_millis(1000);
const BEHIND: usize = usize::MAX;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Style {
    Text,
    Bold,
    Code,
    Head,
    Big,
}

pub struct Ui {
    pub paint: Painter,
    pub stage: Stage,
    pub gl: Rc<crate::paint::Gl>,
    pub size: [f32; 2],
    pub mouse: [f32; 2],
    pub mods: Mods,
    pub cursor: Shape,
    pub grab: bool,
    pub places: Option<HashMap<String, Area>>,
    pub typing: Option<Area>,
    pub tags: Vec<Area>,
    pub odd: Option<char>,
    zoom: f32,
    dots: [i32; 2],
    wheel: f32,
    moved: [f32; 2],
    pressed: Option<(Button, u8)>,
    released: Option<Button>,
    held: Option<Held>,
    keys: Vec<Press>,
    down: HashSet<u32>,
    focus: Id,
    last: Id,
    unseen: Id,
    by_key: bool,
    ring: Vec<Id>,
    spots: Vec<(Id, [f32; 2])>,
    ghosts: VecDeque<Ghost>,
    carries: bool,
    pub row: String,
    pub explains: Option<(String, String)>,
    pub shut: HashSet<String>,
    pub mute: bool,
    writer: Option<Writer>,
    typed: Option<Instant>,
    edit: Option<Edit>,
    scrolls: HashMap<Id, f32>,
    shown: Id,
    wanted: Option<Area>,
    rolls: (Option<Area>, Option<Area>),
    depth: usize,
    lids: Vec<lids::Lid>,
    question: Option<lids::Question>,
    answered: Option<(Id, usize)>,
    popup: Option<popup::Popup>,
    picked: Option<(Id, usize)>,
    turned: i32,
    tip: lids::Tip,
    wake: Option<Instant>,
    again: bool,
}

impl Ui {
    pub fn new(gl: &Rc<crate::paint::Gl>) -> Result<Ui, String> {
        Ok(Ui {
            paint: Painter::new(gl)?,
            stage: Stage::new(gl)?,
            gl: gl.clone(),
            size: [0.0; 2],
            mouse: [-1.0; 2],
            mods: 0,
            cursor: Shape::Arrow,
            grab: false,
            places: None,
            typing: None,
            tags: vec![],
            odd: None,
            zoom: 1.0,
            dots: [0; 2],
            wheel: 0.0,
            moved: [0.0; 2],
            pressed: None,
            released: None,
            held: None,
            keys: vec![],
            down: HashSet::new(),
            focus: 0,
            last: 0,
            unseen: 0,
            by_key: false,
            ring: vec![],
            spots: vec![],
            ghosts: VecDeque::new(),
            carries: false,
            row: String::new(),
            explains: None,
            shut: HashSet::new(),
            mute: false,
            writer: None,
            typed: None,
            edit: None,
            scrolls: HashMap::new(),
            shown: 0,
            wanted: None,
            rolls: (None, None),
            depth: 0,
            lids: vec![],
            question: None,
            answered: None,
            popup: None,
            picked: None,
            turned: 0,
            tip: lids::Tip::default(),
            wake: None,
            again: false,
        })
    }

    pub fn look(&self) -> Look {
        self.paint.look
    }

    pub fn take(&mut self, queue: &mut VecDeque<Event>, per: f32) -> Vec<Event> {
        let mut out = vec![];
        if let Some(ghost) = self.ghosts.pop_front() {
            self.haunt(ghost);
            return out;
        }
        while let Some(event) = queue.front() {
            if matches!(event, Event::Key(..) | Event::Text(_)) {
                self.typed = Some(Instant::now());
            }
            if let Some(writer) = self.writer {
                let leaves = match event {
                    Event::Press(at, ..) => !writer.area.has(at.map(|v| v * per)),
                    Event::Key(keys::TAB, _) => !writer.live,
                    Event::Key(code, mods) => !writer.live && foreign(*code, *mods),
                    Event::Quit => true,
                    _ => false,
                };
                if leaves && self.popup.is_none() {
                    self.leave();
                    return out;
                }
            }
            let Some(event) = queue.pop_front() else {
                break;
            };
            match event {
                Event::Motion(at, by) => {
                    self.mouse = at.map(|v| v * per);
                    self.moved = [0, 1].map(|i| self.moved[i] + by[i] * per);
                }
                Event::Press(at, which, clicks) => {
                    self.mouse = at.map(|v| v * per);
                    if self.held.as_ref().is_none_or(|h| h.which == which) {
                        self.held = None;
                        self.pressed = Some((which, clicks));
                        self.focus = 0;
                        self.last = 0;
                        self.by_key = false;
                    }
                    break;
                }
                Event::Release(at, which) => {
                    self.mouse = at.map(|v| v * per);
                    self.released = Some(which);
                    break;
                }
                Event::Wheel(by) => self.wheel += by,
                Event::Key(code, mods) => {
                    self.mods = mods;
                    self.down.insert(code);
                    self.keys.push(Press::Key(code, mods));
                    let turns = [keys::TAB, keys::ENTER, keys::ESC, keys::PAD_ENTER];
                    if turns.contains(&code) || foreign(code, mods) {
                        break;
                    }
                }
                Event::Let(code, mods) => {
                    self.mods = mods;
                    self.down.remove(&code);
                }
                Event::Text(words) => self.keys.push(Press::Text(words)),
                Event::Gone if self.held.is_none() => self.mouse = [-1.0; 2],
                Event::Asleep => {
                    self.down.clear();
                    self.mods = 0;
                    self.released = self.held.as_ref().map(|h| h.which);
                    out.push(event);
                    break;
                }
                Event::Gone | Event::Look => {}
                Event::Quit | Event::File(_) | Event::Title => {
                    out.push(event);
                    break;
                }
            }
        }
        out
    }

    fn haunt(&mut self, ghost: Ghost) {
        let (Ghost::Press(at) | Ghost::Move(at) | Ghost::Release(at)) = ghost;
        self.moved = [0, 1].map(|i| at[i] - self.mouse[i]);
        self.mouse = at;
        match ghost {
            Ghost::Press(_) => {
                self.held = None;
                self.pressed = Some((Button::Left, 1));
            }
            Ghost::Move(_) => {}
            Ghost::Release(_) => self.released = Some(Button::Left),
        }
        self.again |= !self.ghosts.is_empty();
    }

    pub fn is_pressed(&self) -> bool {
        self.pressed.is_some()
    }

    pub fn acts_out(&mut self, all: &[Ghost]) {
        self.ghosts.extend(all);
        self.again = true;
    }

    pub fn is_still(&self) -> bool {
        self.ghosts.is_empty() && self.pressed.is_none() && self.released.is_none()
    }

    pub fn carries(&mut self) {
        self.carries = true;
    }

    pub fn begin(&mut self, dots: [i32; 2], scale: f32, look: Look) {
        self.dots = dots;
        self.size = dots.map(|v| v as f32 / scale);
        self.paint.begin(dots, scale, look);
        let [r, g, b, _] = look.ground.map(|v| f32::from(v) / 255.0);
        unsafe {
            self.gl.disable(glow::SCISSOR_TEST);
            self.gl.clear_color(r, g, b, 1.0);
            self.gl.clear(glow::COLOR_BUFFER_BIT);
        }
        self.depth = 0;
        self.explains = None;
        self.rolls = (self.rolls.1.take(), None);
        self.cursor = Shape::Arrow;
        self.grab = false;
        self.typing = None;
        self.tags.clear();
        self.ring.clear();
        self.spots.clear();
        self.wake = None;
        self.again = false;
        if let Some(writer) = &mut self.writer {
            writer.seen = false;
        }
        let open = self.popup.is_some();
        if let Some(places) = &mut self.places {
            places.retain(|name, _| open && name.starts_with("popup."));
        }
        self.tip.begin();
        for lid in &mut self.lids {
            lid.shown = false;
        }
    }

    pub fn finish(&mut self) {
        if self.place("question").is_none() {
            self.show_question();
        }
        let before = self.lids.len();
        self.lids.retain(|lid| lid.shown);
        if self.lids.len() != before {
            self.again = true;
        }
        self.show_popup();
        self.show_tip();
        if self.writer.is_some_and(|w| !w.seen) {
            self.writer = None;
        }
        self.drop_unseen();
        let focus = self.focus;
        self.edit
            .take_if(|e| e.id != focus && std::mem::replace(&mut e.stale, true));
        if self.popup.is_none()
            && let Some(mods) = self.take_key(keys::TAB)
            && !self.ring.is_empty()
        {
            self.sort_ring();
            let count = self.ring.len();
            let from = if self.focus == 0 {
                self.last
            } else {
                self.focus
            };
            let here = self.ring.iter().position(|r| *r == from);
            let next = match (here, keys::shift(mods)) {
                (None, false) => 0,
                (None, true) => count - 1,
                (Some(i), false) => (i + 1) % count,
                (Some(i), true) => (i + count - 1) % count,
            };
            self.focus = self.ring[next];
            self.by_key = true;
            self.again = true;
        }
        let ghosts = !self.ghosts.is_empty();
        if ghosts || self.pressed.is_some() || self.released.is_some() || !self.keys.is_empty() {
            self.again = true;
        }
        if self
            .held
            .as_ref()
            .is_some_and(|h| self.released == Some(h.which))
        {
            self.held = None;
        }
        self.pressed = None;
        self.released = None;
        self.carries = false;
        self.keys.clear();
        self.wheel = 0.0;
        self.moved = [0.0; 2];
        if self.paint.is_full() {
            self.again = true;
        }
        self.paint.end();
    }

    fn drop_unseen(&mut self) {
        let focus = self.focus;
        let writes = self.writer.is_some() || self.edit.as_ref().is_some_and(|e| e.id == focus);
        if focus == 0 || writes || !self.is_free() || self.ring.contains(&focus) {
            self.unseen = 0;
        } else if std::mem::replace(&mut self.unseen, focus) == focus {
            self.unseen = 0;
            self.leave();
        } else {
            self.again = true;
        }
    }

    pub fn again(&mut self) {
        self.again = true;
    }

    pub fn wants_more(&self) -> bool {
        self.again
    }

    pub fn wake_in(&mut self, time: Duration) {
        let at = Instant::now() + time;
        self.wake = Some(self.wake.map_or(at, |w| w.min(at)));
    }

    pub fn wake(&self) -> Option<Instant> {
        self.wake
    }

    pub fn live(&self) -> bool {
        self.depth == self.lids.len() && self.popup.is_none()
    }

    pub fn is_free(&self) -> bool {
        self.lids.is_empty() && self.popup.is_none()
    }

    pub fn name(&mut self, name: &str, area: Area) {
        if self.mute {
            return;
        }
        if let Some(places) = &mut self.places {
            let shown = self.paint.clipped().map_or(area, |c| c.cross(&area));
            if self.depth != BEHIND {
                places.insert(name.into(), shown.times(self.zoom));
            }
        }
    }

    pub fn within<R>(&mut self, area: Area, draw: impl FnOnce(&mut Ui) -> R) -> R {
        let outside = self.paint.enter(area);
        let size = std::mem::replace(&mut self.size, [area.w, area.h]);
        let mouse = std::mem::replace(&mut self.mouse, [-1.0; 2]);
        let depth = std::mem::replace(&mut self.depth, BEHIND);
        let tags = std::mem::take(&mut self.tags);
        let shape = (self.cursor, self.grab, self.typing);
        let out = draw(self);
        (self.cursor, self.grab, self.typing) = shape;
        self.tags = tags;
        self.depth = depth;
        self.mouse = mouse;
        self.size = size;
        self.paint.come_out(outside);
        out
    }

    pub fn zoomed<R>(&mut self, by: f32, draw: impl FnOnce(&mut Ui) -> R) -> R {
        let outside = self.paint.zoom(by);
        let look = self.paint.look;
        self.paint.look.sizes = look.sizes.times(1.0 / by);
        let whole = (self.zoom, self.size, self.mouse, self.moved);
        self.zoom *= by;
        for pair in [&mut self.size, &mut self.mouse, &mut self.moved] {
            *pair = pair.map(|v| v / by);
        }
        let out = draw(self);
        (self.zoom, self.size, self.mouse, self.moved) = whole;
        self.paint.look = look;
        self.paint.come_out(outside);
        out
    }

    pub fn place(&self, name: &str) -> Option<Area> {
        let place = self.places.as_ref()?.get(name).copied();
        place.filter(|a| a.w > 0.0 && a.h > 0.0)
    }

    pub fn over(&self, area: Area) -> bool {
        self.live()
            && area.has(self.mouse)
            && self.paint.clipped().is_none_or(|c| c.has(self.mouse))
    }

    pub fn touch(&mut self, name: &str, area: Area) -> Touch {
        if self.mute {
            return Touch::default();
        }
        if self.live() {
            let spot = [area.x, area.y + area.h / 2.0];
            self.spots.push((id(name), spot.map(|v| v * self.zoom)));
        }
        self.name(name, area);
        let id = id(name);
        let mut out = Touch {
            over: self.over(area)
                && (self.carries || self.held.as_ref().is_none_or(|h| h.id == id)),
            ..Touch::default()
        };
        if out.over
            && let Some((which, clicks)) = self.pressed.take()
        {
            out.press = Some(which);
            out.twice = clicks == 2 && which == Button::Left;
            self.held = Some(Held {
                id,
                which,
                from: self.mouse,
            });
        }
        if let Some(held) = self.held.as_ref().filter(|h| h.id == id) {
            out.held = Some(held.which);
            out.from = held.from;
            if out.press.is_none() {
                out.by = self.moved;
            }
            if self.released == Some(held.which) {
                out.drop = Some(held.which);
                out.click = held.which == Button::Left && out.over;
            }
        }
        out
    }

    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }

    pub fn presses(&self) -> Option<Button> {
        self.pressed.map(|p| p.0)
    }

    pub fn shut_popup(&mut self) {
        self.popup = None;
    }

    pub fn acts(&self) -> bool {
        self.pressed.is_some() || !self.keys.is_empty()
    }

    pub fn is_by_key(&self, name: &str) -> bool {
        self.by_key && self.has_focus(name)
    }

    pub fn holds(&self) -> bool {
        self.held.as_ref().is_some_and(|h| h.which == Button::Left)
    }

    pub fn moved(&self) -> [f32; 2] {
        self.moved
    }

    pub fn wheel(&mut self, area: Area) -> f32 {
        if self.over(area) {
            std::mem::take(&mut self.wheel)
        } else {
            0.0
        }
    }

    pub fn right_press(&mut self, area: Area) -> bool {
        let right = self.pressed.is_some_and(|p| p.0 == Button::Right);
        let mine = right && self.over(area);
        if mine {
            self.pressed = None;
        }
        mine
    }

    fn has_key(&self, code: u32) -> bool {
        let hit = |k: &Press| matches!(k, Press::Key(c, _) if *c == code);
        self.keys.iter().any(hit)
    }

    fn take_press(&mut self, wanted: impl Fn(u32, Mods) -> bool) -> Option<Mods> {
        let hit = |k: &Press| matches!(k, Press::Key(c, m) if wanted(*c, *m));
        let at = self.keys.iter().position(hit)?;
        match self.keys.remove(at) {
            Press::Key(_, mods) => Some(mods),
            Press::Text(_) => None,
        }
    }

    fn take_key(&mut self, code: u32) -> Option<Mods> {
        self.take_press(|c, _| c == code)
    }

    pub fn key(&mut self, code: u32) -> Option<Mods> {
        let listens = self.focus == 0 || code == keys::ESC;
        if !self.live() || self.writer.is_some() || !listens {
            return None;
        }
        let mods = self.take_press(|c, m| c == code && !is_command(c, m));
        if mods.is_some() && self.focus != 0 {
            self.leave();
        }
        mods
    }

    pub fn pressed_in(&self, name: &str, codes: &[u32]) -> bool {
        let one = |k: &Press| matches!(k, Press::Key(code, _) if codes.contains(code));
        self.live() && self.has_focus(name) && self.keys.iter().any(one)
    }

    pub fn hears(&self, code: u32) -> bool {
        self.live() && self.writer.is_none() && self.has_key(code)
    }

    pub fn any_key(&mut self) -> Option<(u32, Mods)> {
        let at = self
            .keys
            .iter()
            .position(|k| matches!(k, Press::Key(c, m) if keys::write(*c, *m).is_some()))?;
        match self.keys.remove(at) {
            Press::Key(code, mods) => Some((code, mods)),
            Press::Text(_) => None,
        }
    }

    pub fn is_down(&self, code: u32) -> bool {
        self.live() && self.writer.is_none() && self.down.contains(&code)
    }

    pub fn shortcut(&mut self, want: (u32, Mods)) -> bool {
        if !self.is_free() {
            return false;
        }
        let hit = |k: &Press| matches!(k, Press::Key(c, m) if keys::same(want, *c, *m));
        match self.keys.iter().position(hit) {
            Some(at) => {
                self.keys.remove(at);
                true
            }
            None => false,
        }
    }

    fn sort_ring(&mut self) {
        let spots: HashMap<Id, [f32; 2]> = self.spots.iter().copied().collect();
        let swapped = |a: Id, b: Id| match (spots.get(&a), spots.get(&b)) {
            (Some(a), Some(b)) => (a[1] - b[1]).abs() < 6.0 && a[0] > b[0],
            _ => false,
        };
        for i in 1..self.ring.len() {
            let mut k = i;
            while k > 0 && swapped(self.ring[k - 1], self.ring[k]) {
                self.ring.swap(k - 1, k);
                k -= 1;
            }
        }
    }

    pub fn ring(&mut self, name: &str) -> bool {
        let id = id(name);
        if self.mute {
            return false;
        }
        if self.live() {
            self.ring.push(id);
        }
        self.focus == id
    }

    pub fn focus(&mut self, name: &str) {
        self.leave();
        self.focus = id(name);
        self.again = true;
    }

    pub fn focus_on(&mut self, name: &str, words: &str) {
        self.focus(name);
        let mut edit = field::Edit::new(self.focus, words);
        edit.all();
        self.edit = Some(edit);
    }

    pub fn has_focus(&self, name: &str) -> bool {
        self.focus == id(name)
    }

    pub fn leave(&mut self) {
        self.last = std::mem::take(&mut self.focus);
        self.writer = None;
        self.again = true;
    }

    pub fn write(&mut self, name: &str, area: Area, live: bool) -> Vec<Press> {
        let id = id(name);
        if self.focus != id {
            return vec![];
        }
        self.writer = Some(Writer {
            area: area.times(self.zoom),
            live,
            seen: true,
        });
        if !self.live() {
            return vec![];
        }
        let mut mine = vec![];
        let mut rest = vec![];
        for press in std::mem::take(&mut self.keys) {
            let own = match &press {
                Press::Text(_) => true,
                Press::Key(keys::TAB, _) => live,
                Press::Key(code, mods) => !foreign(*code, *mods),
            };
            if own {
                mine.push(press)
            } else {
                rest.push(press)
            }
        }
        self.keys = rest;
        mine
    }

    pub fn is_writing(&self) -> bool {
        self.writer.is_some()
    }

    pub fn hands_rest(&mut self) -> bool {
        let left = self.typed.and_then(|t| STILL.checked_sub(t.elapsed()));
        if let Some(left) = left.filter(|_| self.writer.is_none()) {
            self.wake_in(left);
        }
        self.writer.is_none() && left.is_none()
    }

    fn style(&self, style: Style) -> (Face, f32) {
        let sizes = self.paint.look.sizes;
        match style {
            Style::Text => (Face::Plain, sizes.text),
            Style::Bold => (Face::Bold, sizes.text),
            Style::Code => (Face::Code, 12.0),
            Style::Head => (Face::Bold, sizes.head),
            Style::Big => (Face::Bold, sizes.big),
        }
    }

    pub fn write_in(&mut self, style: Style, at: [f32; 2], words: &str, tint: Tint) {
        let (face, size) = self.style(style);
        self.paint.words(face, size, at, words, tint);
    }

    pub fn long(&mut self, style: Style, words: &str) -> f32 {
        let (face, size) = self.style(style);
        self.paint.wide(face, size, words)
    }

    fn sunk(&self, at: [f32; 2]) -> [f32; 2] {
        [at[0], at[1] - (self.paint.look.sizes.text - 12.0) / 2.0]
    }

    pub fn say(&mut self, at: [f32; 2], words: &str, tint: Tint) {
        self.write_in(Style::Text, self.sunk(at), words, tint);
    }

    pub fn bold(&mut self, at: [f32; 2], words: &str, tint: Tint) {
        self.write_in(Style::Bold, self.sunk(at), words, tint);
    }

    pub fn code(&mut self, at: [f32; 2], words: &str, tint: Tint) {
        self.paint.words(Face::Code, 12.0, at, words, tint);
    }

    pub fn wide(&mut self, words: &str) -> f32 {
        self.long(Style::Text, words)
    }

    pub fn whole(&mut self, words: &str) -> f32 {
        (self.wide(words) - 0.05).ceil()
    }

    pub fn fit(&mut self, words: &str, room: f32) -> String {
        self.fit_in(Style::Text, words, room)
    }

    pub fn fit_in(&mut self, style: Style, words: &str, room: f32) -> String {
        if self.long(style, words) <= room {
            return words.into();
        }
        let dots = self.long(style, "...");
        let mut sum = 0.0;
        let mut out = String::new();
        for c in words.chars() {
            sum += self.long(style, c.encode_utf8(&mut [0; 4]));
            if sum + dots > room {
                break;
            }
            out.push(c);
        }
        out + "..."
    }

    pub fn say_in(&mut self, area: Area, words: &str, tint: Tint) {
        if area.w <= 0.0 {
            return;
        }
        let words = self.fit(words, area.w);
        self.say([area.x, area.y], &words, tint);
    }

    pub fn wrap(&mut self, words: &str, room: f32) -> Vec<String> {
        self.wrap_in(Style::Text, words, room)
    }

    pub fn wrap_in(&mut self, style: Style, words: &str, room: f32) -> Vec<String> {
        let mut out = vec![];
        for part in words.split('\n') {
            let mut row = String::new();
            for word in part.split(' ') {
                let next = if row.is_empty() {
                    word.into()
                } else {
                    format!("{row} {word}")
                };
                if !row.is_empty() && self.long(style, &next) > room {
                    out.push(std::mem::replace(&mut row, word.into()));
                } else {
                    row = next;
                }
                while self.long(style, &row) > room && row.chars().count() > 1 {
                    let mut rest = String::new();
                    while self.long(style, &row) > room
                        && row.chars().count() > 1
                        && let Some(last) = row.pop()
                    {
                        rest.insert(0, last);
                    }
                    out.push(std::mem::replace(&mut row, rest));
                }
            }
            out.push(row);
        }
        out
    }

    pub fn port(&mut self, area: Area, ground: Tint) -> Port {
        let [x, y, w, h] = self.paint.dots(area);
        let low = self.dots[1] - y - h;
        let (w, h) = (w.max(1), h.max(1));
        let [r, g, b, _] = ground.map(|v| f32::from(v) / 255.0);
        unsafe {
            self.gl.viewport(x, low, w, h);
            self.gl.scissor(x, low, w, h);
            self.gl.enable(glow::SCISSOR_TEST);
            self.gl.depth_mask(true);
            self.gl.clear_color(r, g, b, 1.0);
            self.gl
                .clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        }
        Port {
            size: [w as f32, h as f32],
            scale: self.paint.scale(),
        }
    }
}

fn is_command(code: u32, mods: Mods) -> bool {
    let letter = (33..127).contains(&code);
    letter && (keys::shift(mods) || keys::ctrl(mods) || keys::alt(mods))
}

fn foreign(code: u32, mods: Mods) -> bool {
    if (keys::F1..keys::F1 + 12).contains(&code) || keys::alt(mods) {
        return true;
    }
    let own = [
        97,
        99,
        118,
        120,
        121,
        122,
        keys::LEFT,
        keys::RIGHT,
        keys::HOME,
        keys::END,
        keys::BACK,
        keys::DELETE,
        0x4000_00E0,
        0x4000_00E4,
    ];
    keys::ctrl(mods) && !own.contains(&code)
}

pub fn place(area_: Area, w: f32, h: f32, room: [f32; 2]) -> Area {
    let x = area_.x.min(room[0] - w - 2.0).max(2.0);
    let under = area_.y + area_.h;
    let y = if under + h <= room[1] - 2.0 {
        under
    } else if area_.y - h >= 2.0 {
        area_.y - h
    } else {
        (room[1] - h - 2.0).max(2.0)
    };
    area(x, y, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_belong_to_the_field_and_commands_do_not() {
        assert!(!foreign(104, 0) && !foreign(104, 1) && !foreign(122, 0x40));
        assert!(foreign(115, 0x40) && foreign(keys::F1 + 8, 0) && foreign(102, 0x100));
        assert!(
            !foreign(113, 0x40 | 0x200),
            "the at sign on a German keyboard"
        );
    }

    #[test]
    fn a_letter_with_ctrl_or_shift_is_a_command() {
        let z = 'z' as u32;
        assert!(!is_command(z, 0) && is_command(z, 0x40) && is_command(z, 1));
        assert!(!is_command(keys::LEFT, 1) && !is_command(keys::ENTER, 0x40));
    }

    #[test]
    fn a_list_goes_up_when_there_is_no_room_below() {
        let room = [800.0, 600.0];
        assert_eq!(
            place(area(10.0, 10.0, 50.0, 20.0), 100.0, 200.0, room).y,
            30.0
        );
        assert_eq!(
            place(area(10.0, 500.0, 50.0, 20.0), 100.0, 200.0, room).y,
            300.0
        );
        assert_eq!(
            place(area(790.0, 0.0, 50.0, 20.0), 100.0, 700.0, room),
            area(698.0, 2.0, 100.0, 700.0)
        );
    }
}
