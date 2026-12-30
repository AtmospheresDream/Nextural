pub mod rules;
use super::{Part, sample};
use crate::code::complete::{self, Item, Place as Spot};
use crate::code::host::{After, Ask, module};
use crate::code::lex::Kind;
use crate::code::names::Known;
use crate::code::pen::Pen;
use crate::code::sheet::Sheet;
use crate::code::state::{self, Paper};
use crate::code::{Code, help, pieces};
use crate::commands::Do;
use crate::desk::{Aimed, Desk, Kind as View, Pane, Tool, Want};
use crate::doc::{Doc, disk};
use crate::files::Files;
use crate::keys;
use crate::look::{Look, Tint, rgb, thin};
use crate::paint::{Area, Face, area};
use crate::plan::{Class, Place};
use crate::ui::{Field, Press, Row, Side, Twig, Ui};
use crate::view::{self, pick};
use crate::window::{self, Button, Shape};
use nxmap::letters;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;
use std::time::{Duration, Instant};

const HIGH: f32 = 16.0;
const GUTTER: f32 = 34.0;
const PAD: f32 = 3.0;
const PAUSE: Duration = Duration::from_millis(600);
const ROWS: usize = 9;
const OPENS: [&str; 3] = ["luau", "txt", "json"];
const NAME: &str = "script.text";
const YELLOW: Tint = rgb(0xe8_b8_00);

#[derive(Default)]
pub struct Shared {
    pub rules: bool,
    pub new_rule: Option<crate::code::rules::Clause>,
    pub rule_at: Option<usize>,
    pub tab: usize,
    pub file: String,
    pub code: Code,
    pub faults: Vec<(String, usize, String, bool)>,
    pub go: Option<(String, usize)>,
    pub edit: Option<(String, Range<usize>)>,
    pub caret: usize,
    pub other: String,
    pub position: Option<String>,
}

#[derive(Clone, Default)]
struct Page {
    text: Arc<str>,
    caret: usize,
    anchor: usize,
    column: Option<usize>,
    across: f32,
    aims: bool,
}

struct Offers {
    from: usize,
    to: Option<usize>,
    all: Vec<Item>,
    fit: Vec<usize>,
    hot: usize,
    top: usize,
    at: Option<Area>,
    asked: bool,
}

#[derive(Default)]
pub struct Script {
    rules: rules::Rules,
    pages: HashMap<String, Page>,
    shown: String,
    offers: Option<Offers>,
    gave: Option<(usize, &'static str)>,
    due: Option<(usize, String, bool)>,
    waits: Option<(u64, usize, String, bool)>,
    stamp: u64,
    hints: bool,
    find: Option<String>,
    picks: u64,
    last: Option<(Place, String)>,
    turns: u64,
    open: HashSet<String>,
    menu: Option<String>,
    help: String,
    undone: bool,
    typed: Option<Instant>,
    travels: u64,
    follow: bool,
    left: bool,
    high: f32,
    odd: Option<u64>,
}

struct Lay {
    room: Area,
    from: [f32; 2],
    step: f32,
    gutter: f32,
}

pub fn marks(ui: &mut Ui, desk: &Desk, room: Area, project: impl Fn([f64; 3]) -> Option<[f32; 2]>) {
    if desk.pane != Some(Pane::Script) {
        return;
    }
    let Some(paper) = desk.script.code.paper(&desk.script.file) else {
        return;
    };
    if desk.script.rules {
        rules::marks(ui, desk, paper, room, &project);
    }
    let current = paper.sheet.line(desk.script.caret) + 1;
    let mut count = 0;
    for &(line, point) in &paper.sheet.spots {
        let Some([x, y]) = project(point).filter(|p| room.has(*p)) else {
            continue;
        };
        if count >= 60 && line != current {
            continue;
        }
        let tint = if line == current {
            crate::look::view::CHOSEN
        } else {
            crate::look::view::LINK
        };
        ui.paint.fill(area(x - 5.0, y - 1.0, 11.0, 3.0), tint);
        ui.paint.fill(area(x - 1.0, y - 5.0, 3.0, 11.0), tint);
        let words = format!("line {line}");
        let w = ui.whole(&words) + 6.0;
        let tag = [y - 8.0, y + 7.0, y - 23.0]
            .into_iter()
            .flat_map(|top| {
                [x + 8.0, x - w - 8.0].map(|left| area(left, top, w, 15.0).kept_in(&room))
            })
            .find(|a| !a.has([x, y]) && view::names::is_free(a, &ui.tags));
        if let Some(tag) = tag {
            ui.tag(tag.middle(), &words, tint);
        }
        count += 1;
    }
}

fn matches_in(text: &str, words: &str) -> Vec<Range<usize>> {
    if words.is_empty() {
        return vec![];
    }
    let needle = words.to_lowercase();
    if text.is_ascii() {
        return text
            .to_ascii_lowercase()
            .match_indices(&needle)
            .map(|(i, w)| i..i + w.len())
            .collect();
    }
    let mut lower = String::with_capacity(text.len());
    let mut offsets = vec![0];
    for (i, c) in text.char_indices() {
        lower.extend(c.to_lowercase());
        offsets.resize(lower.len(), usize::MAX);
        offsets.push(i + c.len_utf8());
    }
    lower
        .match_indices(&needle)
        .filter_map(|(i, w)| {
            let (a, b) = (offsets[i], offsets[i + w.len()]);
            (a < b && b <= text.len()).then_some(a..b)
        })
        .collect()
}

fn advance(ui: &mut Ui, x: f32, c: char, step: f32) -> f32 {
    match c {
        '\t' => ((x / step / 4.0 + 0.01).floor() + 1.0) * 4.0 * step,
        '\r' => x,
        c if c.is_ascii() => x + step,
        c => x + ui.paint.wide(Face::Code, 12.0, c.encode_utf8(&mut [0; 4])),
    }
}

fn wide(ui: &mut Ui, words: &str, step: f32) -> f32 {
    if words.is_ascii() && !words.contains(['\t', '\r']) {
        return words.len() as f32 * step;
    }
    words.chars().fold(0.0, |x, c| advance(ui, x, c, step))
}

fn nearest(ui: &mut Ui, words: &str, x: f32, step: f32) -> usize {
    let mut last = 0.0;
    for (i, c) in words.char_indices() {
        let next = advance(ui, last, c, step);
        if x < f32::midpoint(last, next) {
            return i;
        }
        last = next;
    }
    words.trim_end_matches('\r').len()
}

fn tint(look: &Look, kind: Kind) -> Tint {
    match kind {
        Kind::Word => look.word,
        Kind::Text => look.text,
        Kind::Number => look.number,
        Kind::Note => look.dim,
        Kind::Name | Kind::Sign => look.ink,
    }
}

fn wave(ui: &mut Ui, from: f32, to: f32, y: f32, tint: Tint) {
    let mut x = from;
    let mut low = false;
    while x < to.min(from + 2000.0) {
        let next = (x + 2.5).min(to);
        let (a, b) = if low { (2.0, 0.0) } else { (0.0, 2.0) };
        ui.paint.line([x, y + a], [next, y + b], 1.1, tint);
        (x, low) = (next, !low);
    }
}

pub fn open(desk: &mut Desk, file: &str, line: usize) {
    desk.script.go = Some((file.into(), line));
}

impl Script {
    fn file(&self, desk: &Desk) -> Option<String> {
        match desk.script.tab {
            0 | 1 => state::map_file(&desk.doc),
            2 => Some(state::main_file(&desk.doc)),
            _ => Some(desk.script.other.clone()),
        }
    }

    fn turn_to(&mut self, desk: &mut Desk, file: &str) {
        let map = state::map_file(&desk.doc).as_deref() == Some(file);
        desk.script.tab = if map {
            desk.script.tab.min(1)
        } else if state::main_file(&desk.doc) == file {
            2
        } else {
            desk.script.other = file.into();
            3
        };
    }

    fn chosen(desk: &Desk) -> Option<(Place, String)> {
        match desk.doc.chosen() {
            [place] => Some((*place, desk.title(place))),
            _ => None,
        }
    }

    fn page(&mut self, file: &str) -> &mut Page {
        self.pages.entry(file.into()).or_default()
    }

    fn pen(&mut self, file: &str) -> Pen {
        let page = self.page(file);
        Pen {
            text: page.text.to_string(),
            caret: page.caret,
            anchor: page.anchor,
            column: page.column,
        }
    }

    fn paper(&mut self, ui: &mut Ui, desk: &Desk, file: &str) -> Option<Paper> {
        let mut paper = desk.script.code.paper(file).cloned()?;
        let rest = self.typed.and_then(|t| PAUSE.checked_sub(t.elapsed()));
        if let Some(rest) = rest.filter(|_| ui.has_focus(NAME)) {
            let line = paper.sheet.line(self.page(file).caret);
            let all = paper.faults.len();
            paper
                .faults
                .retain(|f| f.line != line && f.line != line + 1);
            if paper.faults.len() < all {
                ui.wake_in(rest);
            }
        }
        Some(paper)
    }

    fn take_text(&mut self, file: &str, text: &Arc<str>) {
        let undone = self.undone;
        let page = self.page(file);
        if Arc::ptr_eq(&page.text, text) {
            return;
        }
        if page.text == *text {
            page.text = text.clone();
            return;
        }
        let (was, is) = state::changed(&page.text, text);
        page.text = text.clone();
        let to = |at: usize| {
            if undone {
                is.end
            } else if at <= was.start {
                at
            } else if at >= was.end {
                at - was.end + is.end
            } else {
                is.end
            }
        };
        (page.caret, page.anchor) = (to(page.caret), to(page.anchor));
        page.column = None;
        page.aims |= undone;
        self.offers = None;
        self.waits = None;
        self.due = None;
    }

    fn go(&mut self, ui: &mut Ui, desk: &mut Desk, file: &str, range: Range<usize>) {
        desk.script.rules = false;
        desk.page = crate::desk::Page::Map;
        desk.pane = Some(Pane::Script);
        self.turn_to(desk, file);
        if let Ok(Some(text)) = desk.doc.text(file) {
            self.take_text(file, &text);
            let mut pen = self.pen(file);
            pen.choose(range);
            let page = self.page(file);
            (page.caret, page.anchor, page.aims) = (pen.caret, pen.anchor, true);
            ui.focus(NAME);
        }
        self.offers = None;
    }

    fn keep(&mut self, desk: &mut Desk, file: &str, pen: Pen, goes_on: bool) {
        let old = self.page(file).clone();
        if *old.text != *pen.text {
            let name = file.rsplit('/').next().unwrap_or(file);
            let words = format!("Typing in {name}");
            if let Err(why) = state::write(desk, &words, goes_on, file, &pen.text) {
                desk.say(&why);
                return;
            }
        }
        let text = desk.doc.text(file).ok().flatten().unwrap_or_default();
        let head = text.len().saturating_sub(pen.text.len());
        let page = self.page(file);
        page.text = text;
        page.aims = true;
        (page.caret, page.anchor) = (pen.caret + head, pen.anchor + head);
        page.column = pen.column;
        if *old.text != *pen.text {
            self.typed = Some(Instant::now());
            state::tick(desk, file);
        }
    }

    fn put(&mut self, ui: &mut Ui, desk: &mut Desk, file: &str, f: impl FnOnce(&mut Pen, &Sheet)) {
        let mut pen = self.pen(file);
        let sheet = Sheet::new(&pen.text);
        f(&mut pen, &sheet);
        self.keep(desk, file, pen, false);
        ui.focus(NAME);
    }

    fn aims(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let Some(file) = self.file(desk) else {
            return;
        };
        if let Some(Aimed::Thing(place)) = desk.aimed("script.name") {
            let title = desk.title(&place);
            let known = desk
                .script
                .code
                .names
                .at(&place)
                .is_some_and(|n| n.is_seen());
            if !known {
                desk.aim_at("script.name", Want::Thing);
                desk.say(&format!(
                    "Scripts can't see {title}. Click an enemy, door or other thing. Esc cancels."
                ));
                return;
            }
            let names = map_of(desk, &file).is_some();
            desk.say("");
            self.put(ui, desk, &file, |pen, sheet| {
                match sheet.text_at(pen.caret, &pen.text) {
                    Some(range) => {
                        let call = sheet.call_at(range.start, &pen.text);
                        let quote = pen.text.as_bytes()[range.start] as char;
                        if call.is_some_and(|c| c.0 == "map.thing") {
                            pen.choose(range);
                            pen.put(&crate::code::names::quoted(&title));
                        } else {
                            pen.put(&crate::code::names::escaped(&title, quote));
                        }
                    }
                    None if names => pen.put(&pieces::thing(sheet, &title)),
                    None => pen.put(&crate::code::names::quoted(&title)),
                }
            });
        }
        if let Some(Aimed::Spot(at)) = desk.aimed("script.place") {
            let words = pieces::place(floor(desk, at));
            desk.say("");
            self.put(ui, desk, &file, |pen, sheet| {
                let end = sheet.tokens.partition_point(|t| t.from < pen.caret);
                let word = |i: usize| sheet.tokens.get(i).map_or("", |t| &pen.text[t.range()]);
                let head = (0..end).rev().find(|i| word(*i) == "vector");
                let whole = head.and_then(|i| {
                    let close = sheet.pairs.get(i + 3).copied().flatten()?;
                    let to = sheet.tokens[close].to;
                    let fits = word(i + 2) == "create" && to >= pen.caret;
                    fits.then(|| sheet.tokens[i].from..to)
                });
                if let Some(whole) = whole {
                    pen.choose(whole);
                }
                pen.put(&words);
            });
        }
    }

    fn follow(&mut self, desk: &mut Desk) {
        let picks = desk.doc.picks();
        if std::mem::replace(&mut self.picks, picks) == picks {
            return;
        }
        let now = Script::chosen(desk);
        if std::mem::replace(&mut self.last, now.clone()) == now
            || desk.pane != Some(Pane::Script)
            || std::mem::take(&mut self.follow)
        {
            return;
        }
        let (Some((_, title)), Some(file)) = (now, state::map_file(&desk.doc)) else {
            return;
        };
        if self.file(desk).as_ref() != Some(&file) {
            return;
        }
        let Some(paper) = desk.script.code.paper(&file) else {
            return;
        };
        let first = paper.sheet.whens.iter().find(|w| w.thing == title);
        let first = first.map(|w| w.whole.start);
        let named = paper.sheet.things.iter().find(|t| t.name == title);
        if let Some(at) = first.or(named.map(|t| t.at.start)) {
            let line = paper.sheet.range(paper.sheet.line(at), &paper.text);
            let page = self.page(&file);
            (page.caret, page.anchor, page.column) = (line.end, line.end, None);
            page.aims = true;
        }
    }
}

fn map_of<'a>(desk: &'a Desk, file: &str) -> Option<(String, Option<&'a Known>)> {
    let code = &desk.script.code;
    let paper = code.paper(file)?;
    let id = paper.sheet.map(&paper.text)?.0;
    let known = code.known(&desk.doc, &id);
    Some((id, known))
}

pub fn floor(desk: &Desk, at: [f64; 3]) -> [f64; 3] {
    let shape = &desk.live.shape;
    let [x, y, z] = at;
    let rooms = shape.bodies.iter().filter(|b| {
        b.class == Class::Room && b.min[0] <= x && x <= b.max[0] && b.min[2] <= z && z <= b.max[2]
    });
    let rooms: Vec<_> = rooms.collect();
    let top = desk.views.get(desk.active) == Some(&View::Top);
    let inside = rooms
        .iter()
        .find(|b| b.min[1] - 1.0 <= y && y <= b.max[1] + 1.0);
    let highest = || rooms.iter().max_by(|a, b| a.max[1].total_cmp(&b.max[1]));
    let Some(room) = inside.or_else(highest) else {
        return at.map(f64::round);
    };
    let from = if top || inside.is_none() {
        room.max[1] - 1.0
    } else {
        (y + 2.0).min(room.max[1] - 1.0)
    };
    let hit = pick::wall(shape, [x, from, z], [0.0, -1.0, 0.0]);
    let low = hit.map_or(room.min[1], |h| h.at[1]);
    [x.round(), low.round(), z.round()]
}

impl Script {
    fn ask(&mut self, desk: &mut Desk, file: &str, forced: bool) {
        let page = self.page(file).clone();
        let Some(paper) = desk.script.code.paper(file) else {
            return;
        };
        let sheet = &paper.sheet;
        let known = map_of(desk, file).and_then(|m| m.1);
        let own: Vec<String> = desk
            .script
            .code
            .own_scripts()
            .map(|p| p.file.clone())
            .collect();
        let modules: Vec<&str> = own
            .iter()
            .filter(|f| *f != file)
            .filter_map(|f| module(f))
            .collect();
        let maps: Vec<String> = desk.doc.maps().map(|m| m.0.id.clone()).collect();
        let maps: Vec<&str> = maps.iter().map(String::as_str).collect();
        let around = complete::Around {
            known,
            modules: &modules,
            maps: &maps,
        };
        match complete::place(&page.text, sheet, page.caret, &around) {
            Spot::Nowhere => self.offers = None,
            Spot::Words { from, to, all } => {
                self.offers = Some(Offers {
                    from,
                    to: Some(to),
                    all,
                    fit: vec![],
                    hot: 0,
                    top: 0,
                    at: None,
                    asked: forced,
                });
                self.sift(&page.text, page.caret);
            }
            Spot::Code { from, on } => {
                if self
                    .offers
                    .as_ref()
                    .is_some_and(|o| o.from == from && o.to.is_none())
                {
                    self.sift(&page.text, page.caret);
                    return;
                }
                self.offers = None;
                if from == page.caret && on.is_empty() && !forced {
                    self.waits = None;
                    return;
                }
                self.due = Some((from, on, forced));
            }
        }
    }

    fn sift(&mut self, text: &str, caret: usize) {
        let Some(offers) = &mut self.offers else {
            return;
        };
        if !text.is_char_boundary(offers.from) || caret < offers.from || caret > text.len() {
            self.offers = None;
            return;
        }
        let word = &text[offers.from..caret];
        let fit = complete::fitting(&offers.all, word);
        let done = fit.len() == 1 && offers.all[fit[0]].label == word;
        if fit.is_empty() || done && !offers.asked {
            self.offers = None;
            return;
        }
        if fit != offers.fit {
            (offers.hot, offers.top) = (0, 0);
        }
        offers.fit = fit;
    }

    fn accept(&mut self, desk: &mut Desk, file: &str) {
        let Some(offers) = self.offers.take() else {
            return;
        };
        let Some(item) = offers.fit.get(offers.hot).and_then(|i| offers.all.get(*i)) else {
            return;
        };
        let mut pen = self.pen(file);
        let mut gave = None;
        if let Some(to) = offers.to {
            let quote = pen.text.as_bytes()[offers.from - 1] as char;
            let shut = pen.text[to..].starts_with(quote);
            pen.choose(offers.from..to);
            pen.put(&crate::code::names::escaped(&item.label, quote));
            let end = if quote == '\'' { "'" } else { "\"" };
            if shut {
                pen.go(pen.caret + 1, false);
            } else {
                pen.put(end);
            }
            gave = Some(end);
        } else {
            let to = pen.word_at(pen.caret).end.max(pen.caret);
            pen.choose(offers.from..to);
            pen.put(&item.label);
            let called = pen.text[pen.caret..].starts_with(['(', '"', '{']);
            if item.after != After::Nothing && !called {
                pen.put("()");
                gave = Some("(");
                if item.after == After::Inside {
                    pen.go(pen.caret - 1, false);
                }
            }
        }
        self.hints = true;
        self.gave = gave.map(|g| (pen.caret, g));
        self.keep(desk, file, pen, false);
    }

    fn offered(&mut self, desk: &mut Desk, file: &str) {
        if let Some((from, on, forced)) = self.due.take() {
            let page = self.page(file).clone();
            let Some(paper) = desk.script.code.paper(file) else {
                return;
            };
            let sheet = &paper.sheet;
            let line = sheet.line(page.caret);
            self.stamp += 1;
            self.waits = Some((self.stamp, from, on, forced));
            desk.script.code.ask(Ask {
                file: file.into(),
                at: (line, page.caret - sheet.starts[line]),
                stamp: self.stamp,
            });
        }
        let Some((stamp, all)) = desk.script.code.offers() else {
            return;
        };
        if self.waits.as_ref().is_some_and(|w| w.0 == stamp)
            && let Some((_, from, on, forced)) = self.waits.take()
        {
            self.offers = Some(Offers {
                from,
                to: None,
                all: complete::taken(all, &on),
                fit: vec![],
                hot: 0,
                top: 0,
                at: None,
                asked: forced,
            });
            let page = self.page(file).clone();
            self.sift(&page.text, page.caret);
        }
    }

    fn keys(&mut self, ui: &mut Ui, desk: &mut Desk, file: &str, room: Area, rows: usize) {
        for press in ui.write(NAME, room, true) {
            let mut pen = self.pen(file);
            self.waits = None;
            self.due = None;
            let open = self.offers.is_some();
            let mut goes_on = false;
            let mut asks = false;
            let gave = self.gave.take();
            match press {
                Press::Text(words) if gave.is_some_and(|g| g == (pen.caret, words.as_str())) => {
                    if words == "(" && pen.text[..pen.caret].ends_with(')') {
                        pen.go(pen.caret - 1, false);
                    }
                }
                Press::Text(words) => {
                    pen.type_(&words);
                    goes_on = words.chars().count() == 1;
                    asks = !words.ends_with([' ', '\n']);
                    if words.ends_with(['(', ',']) {
                        self.hints = true;
                    }
                }
                Press::Key(keys::ESC, _) => {
                    if self.offers.take().is_none() {
                        if self.hints {
                            self.hints = false;
                        } else {
                            ui.leave();
                        }
                    }
                    continue;
                }
                Press::Key(code @ (keys::UP | keys::DOWN | keys::PAGE_UP | keys::PAGE_DOWN), 0)
                    if open =>
                {
                    if let Some(offers) = &mut self.offers {
                        let last = offers.fit.len().saturating_sub(1);
                        offers.hot = match code {
                            keys::UP if offers.hot == 0 => last,
                            keys::UP => offers.hot - 1,
                            keys::DOWN if offers.hot == last => 0,
                            keys::DOWN => offers.hot + 1,
                            keys::PAGE_UP => offers.hot.saturating_sub(ROWS),
                            _ => (offers.hot + ROWS).min(last),
                        };
                        offers.top = offers
                            .top
                            .clamp((offers.hot + 1).saturating_sub(ROWS), offers.hot);
                    }
                    continue;
                }
                Press::Key(keys::ENTER | keys::PAD_ENTER | keys::TAB, 0) if open => {
                    let whole = self.offers.as_ref().is_some_and(|o| {
                        let item = o.fit.get(o.hot).and_then(|i| o.all.get(*i));
                        item.is_some_and(|i| {
                            pen.text[o.from..].starts_with(&i.label)
                                && pen.caret == o.from + i.label.len()
                        }) && o.to.is_none()
                    });
                    if !whole {
                        self.accept(desk, file);
                        continue;
                    }
                    self.offers = None;
                    pen.key(keys::ENTER, 0, rows);
                }
                Press::Key(122, mods) if keys::ctrl(mods) => {
                    desk.order(if keys::shift(mods) {
                        Do::Redo
                    } else {
                        Do::Undo
                    });
                    continue;
                }
                Press::Key(121, mods) if keys::ctrl(mods) => {
                    desk.order(Do::Redo);
                    continue;
                }
                Press::Key(code @ (99 | 120), mods) if keys::ctrl(mods) => {
                    if pen.words().is_empty() {
                        let line = pen.line();
                        let end = (line.end + 1).min(pen.text.len());
                        window::copy(&(pen.text[line.clone()].to_owned() + "\n"));
                        if code == 120 {
                            pen.choose(line.start..end);
                        }
                    } else {
                        window::copy(pen.words());
                    }
                    if code == 99 {
                        continue;
                    }
                    pen.put("");
                }
                Press::Key(118, mods) if keys::ctrl(mods) => {
                    pen.put(&window::paste().replace("\r\n", "\n"));
                }
                Press::Key(code, mods) => {
                    if !pen.key(code, mods, rows) {
                        continue;
                    }
                    goes_on = matches!(code, keys::BACK | keys::DELETE);
                    asks = goes_on && open;
                    if !goes_on {
                        self.offers = None;
                    }
                }
            }
            self.keep(desk, file, pen, goes_on);
            if asks {
                self.ask(desk, file, false);
            } else if goes_on || self.offers.is_some() {
                self.offers = None;
            }
        }
    }

    fn mouse(
        &mut self,
        ui: &mut Ui,
        desk: &mut Desk,
        file: &str,
        paper: Option<&Paper>,
        lay: &Lay,
    ) {
        let touch = ui.touch(NAME, lay.room);
        ui.ring(NAME);
        let text = self.page(file).text.clone();
        let line = ((ui.mouse[1] - lay.from[1]) / HIGH).max(0.0) as usize;
        let side = ui.mouse[0] < lay.room.x + lay.gutter;
        if touch.over && !side {
            ui.cursor = Shape::Text;
        }
        let spot = |ui: &mut Ui, sheet: &Sheet| {
            let range = sheet.range(line.min(sheet.lines() - 1), &text);
            let x = ui.mouse[0] - lay.from[0];
            range.start + nearest(ui, &text[range], x, lay.step)
        };
        let empty = Sheet::new("");
        let sheet = paper.map_or(&empty, |p| &*p.sheet);
        if touch.press.is_some() {
            self.waits = None;
            self.offers = None;
            self.hints = false;
        }
        let mut pen = self.pen(file);
        match touch.press {
            Some(Button::Left) => {
                ui.focus(NAME);
                let at = spot(ui, sheet);
                if side {
                    let range = sheet.range(line.min(sheet.lines() - 1), &text);
                    pen.choose(range.start..(range.end + 1).min(text.len()));
                } else if touch.twice {
                    pen.choose(pen.word_at(at));
                } else {
                    pen.go(at, keys::shift(ui.mods));
                }
                self.keep(desk, file, pen, false);
                return;
            }
            Some(Button::Right) => {
                ui.focus(NAME);
                let at = spot(ui, sheet);
                if !pen.chosen().contains(&at) {
                    pen.go(at, false);
                    self.keep(desk, file, pen.clone(), false);
                }
                let thing = sheet.thing_at(at, &text).map(str::to_owned);
                self.menu(ui, desk, &pen, thing);
                return;
            }
            _ => {}
        }
        if touch.held == Some(Button::Left) && touch.by != [0.0; 2] && !side {
            let at = spot(ui, sheet);
            if at != pen.caret {
                pen.go(at, true);
                self.keep(desk, file, pen, false);
            }
        } else if touch.click && !touch.twice && !side && pen.words().is_empty() {
            let at = spot(ui, sheet);
            if let Some(name) = sheet.thing_at(at, &text) {
                self.follow = show(desk, name);
            }
        }
    }

    fn menu(&mut self, ui: &mut Ui, desk: &Desk, pen: &Pen, thing: Option<String>) {
        let none = pen.words().is_empty();
        let row = |words: &str, key: &str, tag: usize, off: bool| Row {
            key: key.into(),
            off,
            ..Row::new(words, tag)
        };
        let mut rows = vec![];
        if let Some(thing) = &thing {
            rows.push(row(&format!("Show {thing}"), "", 7, false));
            rows.push(Row::bar());
        }
        rows.extend([
            row("Cut", "Ctrl+X", 0, none),
            row("Copy", "Ctrl+C", 1, none),
            row("Paste", "Ctrl+V", 2, false),
            Row::bar(),
            row("Find", "Ctrl+F", 3, false),
            row("Turn into a note, and back", "Ctrl+/", 4, false),
            Row::bar(),
            row("Script functions", desk.key(Do::HelpScript), 5, false),
            row("Open in another program", desk.key(Do::ScriptOut), 6, false),
        ]);
        self.menu = thing;
        let at = area(ui.mouse[0], ui.mouse[1], 0.0, 0.0);
        ui.open_popup("script.menu", at, rows, 0);
    }

    fn picked(&mut self, ui: &mut Ui, desk: &mut Desk, file: &str) {
        let Some(tag) = ui.picked("script.menu") else {
            return;
        };
        let mut pen = self.pen(file);
        match tag {
            0 | 1 => {
                window::copy(pen.words());
                if tag == 0 {
                    pen.put("");
                }
            }
            2 => pen.put(&window::paste().replace("\r\n", "\n")),
            3 => {
                self.start_find(ui, &pen);
                return;
            }
            4 => pen.note(),
            5 => desk.order(Do::HelpScript),
            6 => desk.order(Do::ScriptOut),
            _ => {
                if let Some(thing) = self.menu.take() {
                    self.follow = show(desk, &thing);
                }
            }
        }
        self.keep(desk, file, pen, false);
        ui.focus(NAME);
    }

    fn start_find(&mut self, ui: &mut Ui, pen: &Pen) {
        let words = pen.words();
        let old = self.find.take().unwrap_or_default();
        let new = !words.is_empty() && !words.contains('\n');
        self.find = Some(if new { words.into() } else { old });
        ui.focus("script.find");
    }

    fn find(&mut self, ui: &mut Ui, desk: &mut Desk, file: &str, bar: Area) -> Vec<Range<usize>> {
        let look = ui.look();
        let Some(words) = self.find.clone() else {
            return vec![];
        };
        ui.paint.fill(bar, look.ground);
        ui.paint
            .across(bar.x, bar.y + bar.h - 1.0, bar.w, look.line);
        let mut by = 0;
        if ui.pressed_in("script.find", &[keys::ENTER, keys::PAD_ENTER]) {
            by = if keys::shift(ui.mods) { -1 } else { 1 };
        }
        let ends = ui.pressed_in("script.find", &[keys::ESC]);
        let style = Field {
            hint: "find in this script",
            icon: "look",
            live: true,
            ..Field::default()
        };
        let box_ = area(bar.x + 6.0, bar.y + 3.0, 200.0f32.min(bar.w * 0.5), 18.0);
        let new = ui.field("script.find", box_, &words, &style);
        let typed = new.is_some();
        if let Some(new) = new {
            self.find = Some(new);
        }
        let text = self.page(file).text.clone();
        let all = matches_in(&text, self.find.as_deref().unwrap_or_default());
        let mut x = box_.x + box_.w + 6.0;
        for (name, words, way) in [("script.before", "Before", -1), ("script.next", "Next", 1)] {
            let wide = ui.whole(words) + 16.0;
            if ui.button(
                name,
                area(x, bar.y + 2.0, wide, 20.0),
                words,
                !all.is_empty(),
            ) {
                by = way;
            }
            x += wide + 4.0;
        }
        let here = self.page(file).anchor.min(self.page(file).caret);
        let at = all.iter().position(|a| a.start == here);
        let count = match (at, all.len()) {
            (_, 0) if words.is_empty() => String::new(),
            (_, 0) => "not there".into(),
            (Some(i), n) => format!("{} of {n}", i + 1),
            (None, n) => format!("{n} times"),
        };
        ui.say([x + 4.0, bar.y + 4.0], &count, look.dim);
        let close = area(bar.x + bar.w - 24.0, bar.y + 1.0, 22.0, 22.0);
        if ui.icon_button("script.find-close", close, "x", false, true) || ends {
            self.find = None;
            ui.focus(NAME);
            return vec![];
        }
        if by != 0 && !all.is_empty() {
            let n = all.len();
            let next = if by > 0 {
                all.iter()
                    .position(|a| a.start > here || at.is_none() && a.start >= here)
                    .unwrap_or(0)
            } else {
                all.iter().rposition(|a| a.start < here).unwrap_or(n - 1)
            };
            let mut pen = self.pen(file);
            pen.choose(all[next].clone());
            self.keep(desk, file, pen, false);
            ui.focus("script.find");
        } else if typed {
            ui.again();
        }
        all
    }
}

pub fn show(desk: &mut Desk, name: &str) -> bool {
    let Some(place) = desk.script.code.names.get(name).map(|n| n.place) else {
        return false;
    };
    let Some(place) = desk.now(place) else {
        return false;
    };
    let new = desk.doc.chosen() != [place];
    if new {
        desk.doc.choose(&[place]);
    }
    view::go(desk, &[place]);
    new
}

impl Script {
    fn draw(
        &mut self,
        ui: &mut Ui,
        desk: &Desk,
        file: &str,
        paper: &Paper,
        lay: &Lay,
        found: &[Range<usize>],
    ) {
        let look = ui.look();
        let (text, sheet) = (&paper.text, &paper.sheet);
        let page = self.page(file).clone();
        let here = ui.has_focus(NAME);
        let chosen = Script::chosen(desk);
        let map = state::map_file(&desk.doc).as_deref() == Some(file);
        let about = chosen.filter(|_| map).map(|c| sheet.about(&c.1, text));
        let about = about.unwrap_or_default();
        let only = desk.script.tab == 0 && !about.is_empty();
        let room = lay.room;
        let first = ((room.y - lay.from[1]) / HIGH).max(0.0) as usize;
        let last = sheet.lines().min(first + (room.h / HIGH) as usize + 2);
        let caret = sheet.line(page.caret);
        let mut whens = sheet.whens.iter();
        let around = whens.find(|w| w.whole.contains(&page.caret));
        let around = around.map_or(caret..caret + 1, |w| {
            sheet.line(w.whole.start)..sheet.line(w.whole.end) + 1
        });
        let picked = page.caret.min(page.anchor)..page.caret.max(page.anchor);
        let gutter = lay.gutter;
        let side = area(room.x, room.y, gutter, room.h);
        let paper_area = area(room.x + gutter, room.y, room.w - gutter, room.h);
        ui.paint.fill(side, look.ground);
        for line in first..last {
            let y = lay.from[1] + line as f32 * HIGH;
            let number = (line + 1).to_string();
            let x = room.x + gutter - 8.0 - number.len() as f32 * lay.step;
            let mut errors = desk.play.errors.iter();
            if let Some(error) = errors.find(|e| e.0 == file && e.1 == line + 1) {
                let place = area(room.x, y, gutter, HIGH);
                ui.paint.fill(place, look.fault);
                let words = format!("In the last run: {}", error.2);
                let name = format!("script.ran.{line}");
                ui.hint(&name, place, &words, "", Side::Below);
                ui.code([x, y], &number, look.field);
                continue;
            }
            let on = here && line == caret;
            ui.code([x, y], &number, if on { look.ink } else { look.dim });
        }
        ui.paint.clip(paper_area);
        for line in first..last {
            let y = lay.from[1] + line as f32 * HIGH;
            let own = about.iter().any(|r| r.contains(&line));
            if own {
                ui.paint.fill(area(room.x + gutter, y, 3.0, HIGH), YELLOW);
            }
            let range = sheet.range(line, text);
            let row = &text[range.clone()];
            let at = |ui: &mut Ui, i: usize| {
                let i = row.floor_char_boundary(i.clamp(range.start, range.end) - range.start);
                lay.from[0] + wide(ui, &row[..i], lay.step)
            };
            if here && line == caret && picked.is_empty() {
                let bar = area(room.x + gutter + 3.0, y, paper_area.w, HIGH);
                ui.paint.fill(bar, thin(look.ground, 130));
            }
            let left = nearest(ui, row, paper_area.x - lay.from[0] - lay.step, lay.step);
            let right = nearest(
                ui,
                row,
                paper_area.x + paper_area.w - lay.from[0] + lay.step,
                lay.step,
            );
            let visible = range.start + left..range.start + right;
            let first = found.partition_point(|hit| hit.end <= visible.start);
            for hit in found[first..]
                .iter()
                .take_while(|hit| hit.start < visible.end)
            {
                let (a, b) = (at(ui, hit.start), at(ui, hit.end));
                ui.paint.fill(area(a, y, b - a, HIGH), look.mark);
            }
            if picked.start < range.end + 1 && picked.end > range.start && !picked.is_empty() {
                let (a, b) = (at(ui, picked.start), at(ui, picked.end));
                let more = if picked.end > range.end {
                    lay.step
                } else {
                    0.0
                };
                ui.paint.fill(area(a, y, b - a + more, HIGH), look.on);
            }
            let from = sheet.tokens.partition_point(|t| t.to <= visible.start);
            for (i, token) in sheet.tokens.iter().enumerate().skip(from) {
                if token.from >= visible.end {
                    break;
                }
                let (a, b) = (token.from.max(visible.start), token.to.min(visible.end));
                let mut ink = tint(&look, token.kind);
                if token.kind == Kind::Name && known(sheet, text, i) {
                    ink = look.word;
                }
                if only && !own && !(here && around.contains(&line)) {
                    ink = thin(ink, 130);
                }
                let mut from = a;
                for part in text[a..b].split('\t') {
                    let x = at(ui, from);
                    ui.code([x, y], part, ink);
                    from += part.len() + 1;
                }
            }
            for fault in paper
                .faults
                .iter()
                .filter(|f| f.at.start <= range.end && f.at.end >= range.start)
            {
                if fault.at.end == range.start && fault.at.start < range.start {
                    continue;
                }
                let (a, mut b) = (at(ui, fault.at.start), at(ui, fault.at.end));
                b = b.max(a + lay.step);
                let ink = if fault.bad { look.fault } else { YELLOW };
                wave(ui, a, b, y + HIGH - 3.0, ink);
                let place = area(a, y, b - a, HIGH);
                let name = format!("script.fault.{}", fault.at.start);
                ui.hint(&name, place, &fault.words, "", Side::Below);
            }
            if let Some(words) = self.beside(desk, sheet, line, map) {
                let x = lay.from[0] + wide(ui, row, lay.step) + 18.0;
                ui.say([x, y], &words, look.dim);
            }
            if here && line == caret && ui.live() {
                let x = at(ui, page.caret).round();
                ui.paint.down(x, y, HIGH, look.ink);
                ui.typing = Some(area(x, y, 1.0, HIGH));
            }
        }
        if page.text.is_empty() {
            let at = [lay.from[0] + 4.0, lay.from[1]];
            let words = match (map, desk.tool) {
                (true, Tool::Select) if look.is_classic() => {
                    "Write here, or choose a piece on the right."
                }
                (true, Tool::Select) => "Write here, or choose one of the pieces.",
                (true, _) => "Type here or use Select to see the pieces.",
                _ => "Write code for the whole mod here.",
            };
            ui.say(at, words, look.dim);
        }
        ui.paint.unclip();
    }

    fn beside(&self, desk: &Desk, sheet: &Sheet, line: usize, map: bool) -> Option<String> {
        if !map {
            return None;
        }
        let when = sheet
            .whens
            .iter()
            .find(|w| !w.thing.is_empty() && sheet.line(w.whole.start) == line)?;
        let missing = desk.script.code.names.get(&when.thing)?.missing_on();
        (!missing.is_empty()).then(|| format!("not there on {}", missing.join(", ")))
    }

    fn popup(&mut self, ui: &mut Ui, room: Area, at: [f32; 2]) {
        let Some(offers) = &mut self.offers else {
            return;
        };
        let look = ui.look();
        let rows = offers.fit.len().min(ROWS);
        let shown: Vec<&Item> = offers
            .fit
            .iter()
            .filter_map(|i| offers.all.get(*i))
            .collect();
        let mut one = 90.0f32;
        let mut two = 0.0f32;
        for item in shown.iter().take(200) {
            one = one.max(ui.paint.wide(Face::Code, 12.0, &item.label));
            two = two.max(ui.wide(&item.about).min(240.0));
        }
        let w = (one + two + 34.0).min(room.w - 8.0);
        let h = rows as f32 * 18.0 + 2.0;
        let under = at[1] + HIGH + 2.0;
        let y = if under + h <= room.y + room.h {
            under
        } else if at[1] - h - 2.0 >= room.y {
            at[1] - h - 2.0
        } else {
            room.y + room.h - h
        };
        let x = (at[0] - 6.0)
            .min(room.x + room.w - w - 4.0)
            .max(room.x + 2.0);
        let box_ = area(x, y, w, h);
        offers.at = Some(box_);
        let layer = ui.paint.layer(2);
        ui.paint.clip_anew();
        ui.shadow(area(x, y, w, h), 2.0);
        ui.paint.fill(box_, look.field);
        for (i, item) in shown.iter().enumerate().skip(offers.top).take(rows) {
            let y = y + 1.0 + (i - offers.top) as f32 * 18.0;
            if i == offers.hot {
                ui.paint.fill(area(x + 1.0, y, w - 2.0, 18.0), look.on);
            }
            ui.code([x + 6.0, y + 1.0], &item.label, look.ink);
            let right = area(x + one + 22.0, y + 1.0, w - one - 32.0, 16.0);
            if right.w > 20.0 {
                ui.say_in(right, &item.about, look.dim);
            }
        }
        if offers.fit.len() > rows {
            let run = h - 4.0;
            let long = (run * rows as f32 / offers.fit.len() as f32).max(12.0);
            let most = (offers.fit.len() - rows) as f32;
            let at = y + 2.0 + (run - long) * offers.top as f32 / most;
            ui.paint.fill(area(x + w - 5.0, at, 3.0, long), look.line2);
        }
        ui.paint.frame(box_, look.line2);
        ui.paint.unclip();
        ui.paint.layer(layer);
    }

    fn popup_mouse(&mut self, ui: &mut Ui, desk: &mut Desk, file: &str) {
        let Some(offers) = &mut self.offers else {
            return;
        };
        let Some(box_) = offers.at else {
            return;
        };
        let rows = offers.fit.len().min(ROWS);
        let most = offers.fit.len() - rows;
        let by = ui.wheel(box_);
        offers.top = (offers.top as f32 - by * 3.0).clamp(0.0, most as f32) as usize;
        let mut hit = None;
        for i in 0..rows {
            let line = area(box_.x, box_.y + 1.0 + i as f32 * 18.0, box_.w, 18.0);
            let touch = ui.touch(&format!("script.offer.{i}"), line);
            if touch.press == Some(Button::Left) {
                hit = Some(offers.top + i);
            }
        }
        if let Some(hit) = hit {
            offers.hot = hit;
            self.accept(desk, file);
        }
    }

    fn call(&self, ui: &mut Ui, room: Area, page: &Page, sheet: &Sheet, at: [f32; 2]) {
        if !self.hints || self.offers.is_some() {
            return;
        }
        let Some((call, place)) = sheet.call_at(page.caret, &page.text) else {
            return;
        };
        let Some(help) = help::of(&call) else {
            return;
        };
        let look = ui.look();
        let bare = help.shape.trim_matches(['(', ')']);
        let head = format!("{}(", call.trim_start_matches(':'));
        let mut words = vec![(head, look.dim, false)];
        let parts: Vec<&str> = bare.split(", ").filter(|p| !p.is_empty()).collect();
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                words.push((", ".into(), look.dim, false));
            }
            let on = i == place;
            words.push(((*part).into(), if on { look.ink } else { look.dim }, on));
        }
        words.push((")".into(), look.dim, false));
        let step = ui.paint.wide(Face::Code, 12.0, "m");
        let one: f32 = words
            .iter()
            .map(|w| w.0.chars().count() as f32 * step)
            .sum();
        let most = (room.w - 20.0).min(520.0);
        let lines = ui.wrap(help.words, most);
        let two = lines.iter().map(|l| ui.wide(l)).fold(0.0, f32::max);
        let (w, h) = (one.max(two) + 14.0, 22.0 + lines.len() as f32 * 16.0);
        let y = if at[1] - h - 3.0 >= room.y {
            at[1] - h - 3.0
        } else {
            at[1] + HIGH + 3.0
        };
        let x = (at[0] - 20.0)
            .min(room.x + room.w - w - 4.0)
            .max(room.x + 2.0);
        let box_ = area(x, y, w, h);
        let layer = ui.paint.layer(2);
        ui.paint.clip_anew();
        ui.shadow(area(x, y, w, h), 2.0);
        ui.paint.fill(box_, look.tip);
        ui.paint.frame(box_, look.line2);
        let mut x = x + 7.0;
        for (words, tint, on) in &words {
            let wide = words.chars().count() as f32 * step;
            ui.code([x, y + 2.0], words, *tint);
            if *on {
                ui.paint.across(x, y + 17.0, wide, look.ink);
            }
            x += wide;
        }
        for (i, line) in lines.iter().enumerate() {
            ui.say([box_.x + 7.0, y + 19.0 + i as f32 * 16.0], line, look.dim);
        }
        ui.paint.unclip();
        ui.paint.layer(layer);
    }

    fn strip(&mut self, ui: &mut Ui, desk: &mut Desk, file: &str, paper: &Paper, bar: Area) {
        let look = ui.look();
        let page = self.page(file).clone();
        let line = paper.sheet.line(page.caret);
        let mut all = paper.faults.iter();
        let under = all.rposition(|f| f.at.start <= page.caret && page.caret <= f.at.end);
        let here = under.or_else(|| paper.faults.iter().position(|f| f.line == line));
        let first = paper.faults.iter().position(|f| f.bad).unwrap_or(0);
        let at = here.unwrap_or(first);
        let Some(fault) = paper.faults.get(at) else {
            return;
        };
        ui.paint.fill(bar, look.tip);
        ui.paint.across(bar.x, bar.y, bar.w, look.line);
        let icon = if fault.bad { "err" } else { "warn" };
        ui.paint.icon(icon, bar.x + 8.0, bar.y + 2.0, 255);
        let more = match paper.faults.len() {
            1 => String::new(),
            n => format!("{} of {n}", at + 1),
        };
        let wide = ui.whole(&more);
        let words = format!("Line {}: {}", fault.line + 1, fault.words);
        let better = fault.better(&paper.text);
        let mends = better.is_some() || fault.thing.is_some();
        let shift = if mends { 64.0 } else { 0.0 };
        let rest = area(bar.x, bar.y, bar.w - wide - 14.0 - shift, bar.h);
        let touch = ui.touch("script.fault", rest);
        let room = area(bar.x + 30.0, bar.y + 2.0, bar.w - wide - 50.0 - shift, 16.0);
        ui.say_in(room, &words, look.ink);
        if ui.whole(&words) > room.w {
            ui.hint("script.fault", rest, &fault.words, "", Side::Below);
        }
        ui.say([bar.x + bar.w - wide - 8.0, bar.y + 2.0], &more, look.dim);
        let button = area(bar.x + bar.w - wide - 72.0, bar.y, 56.0, bar.h);
        if mends && ui.button("script.repair", button, "Repair", true) {
            if let Some(word) = better {
                let at = fault.at.clone();
                self.put(ui, desk, file, |pen, _| {
                    pen.choose(at);
                    pen.put(&word);
                });
            } else if let Some(name) = &fault.thing {
                super::pieces::repair(desk, name);
            }
            ui.focus(NAME);
            return;
        }
        if touch.over {
            ui.cursor = Shape::Hand;
        }
        if touch.press == Some(Button::Left) {
            let next = if here.is_some() {
                (at + 1) % paper.faults.len()
            } else {
                at
            };
            let mut to = paper.faults[next].at.clone();
            let word = |c: char| c.is_alphanumeric() || c == '_';
            if !paper.text[to.clone()].chars().all(word) {
                to.end = to.start;
            }
            self.go(ui, desk, file, to);
        }
    }

    fn tree(&mut self, ui: &mut Ui, desk: &mut Desk, file: &str, room: Area) {
        let look = ui.look();
        ui.paint.down(room.x, room.y, room.h, look.line);
        let map = state::map_file(&desk.doc);
        let main = state::main_file(&desk.doc);
        let mut files: Vec<String> = map.into_iter().chain([main]).collect();
        for paper in desk.script.code.own_scripts() {
            if !files.contains(&paper.file) {
                files.push(paper.file.clone());
            }
        }
        let mut twigs = vec![];
        let mut ends: Vec<(String, Option<Range<usize>>, String)> = vec![];
        for name in &files {
            let paper = desk.script.code.paper(name);
            let mut inner: Vec<(&str, Range<usize>)> = vec![];
            for when in paper.iter().flat_map(|p| &p.sheet.whens) {
                let title = if when.thing.is_empty() {
                    &when.what
                } else {
                    &when.thing
                };
                if !inner.iter().any(|i| i.0 == title) {
                    inner.push((title, when.whole.start..when.whole.start));
                }
            }
            let shut = self.open.contains(name);
            let bad = paper.is_some_and(|p| p.faults.iter().any(|f| f.bad));
            let short = name.strip_prefix("scripts/").unwrap_or(name);
            twigs.push(Twig {
                depth: 0,
                words: short.into(),
                icon: if bad { "err" } else { "scr" },
                open: (!inner.is_empty()).then_some(!shut),
                dim: paper.is_none(),
            });
            ends.push((name.clone(), None, String::new()));
            for (title, at) in inner.into_iter().filter(|_| !shut) {
                twigs.push(Twig {
                    depth: 1,
                    words: title.into(),
                    icon: "",
                    open: None,
                    dim: false,
                });
                ends.push((name.clone(), Some(at), title.into()));
            }
        }
        let caret = self.page(file).caret;
        let here = |e: &(String, Option<Range<usize>>, String)| {
            e.0 == file && e.1.as_ref().is_none_or(|r| r.start <= caret)
        };
        let chosen = ends.iter().rposition(here);
        let mut inner = room;
        inner.left(1.0);
        let (pick, turned) = ui.tree("script.tree", inner, &twigs, chosen);
        if let Some(row) = turned
            && !self.open.remove(&ends[row].0)
        {
            self.open.insert(ends[row].0.clone());
        }
        if let Some(pick) = pick {
            let (name, at, title) = ends[pick.row].clone();
            match at {
                Some(at) => {
                    self.go(ui, desk, &name, at);
                    self.follow = show(desk, &title);
                }
                None => {
                    self.turn_to(desk, &name);
                    if desk.script.tab == 0 {
                        desk.script.tab = 1;
                    }
                }
            }
        }
    }

    fn functions(&mut self, ui: &mut Ui, desk: &mut Desk) {
        if !ui.is_open("script.help") {
            return;
        }
        let look = ui.look();
        let high = (ui.size[1] - 80.0).min(620.0);
        let mut words = self.help.clone();
        let mut pick = None;
        let mut ends = false;
        let file = self.file(desk);
        ui.dialog(
            "script.help",
            "Script functions",
            [620.0, high],
            |ui, mut room| {
                let top = room.top(24.0);
                let style = Field {
                    hint: "find",
                    icon: "look",
                    live: true,
                    ..Field::default()
                };
                let box_ = area(top.x, top.y, 220.0, 18.0);
                if let Some(new) = ui.field("script.help.find", box_, &words, &style) {
                    words = new;
                }
                if file.is_some() {
                    let says = "Click a function to insert it in the script.";
                    ui.say([top.x + 232.0, top.y + 1.0], says, look.dim);
                }
                let mut foot = room.bottom(24.0);
                room.bottom(8.0);
                ends = ui.button("script.help.close", foot.right(76.0), "Close", true);
                ui.paint.fill(room, look.field);
                ui.paint.frame(room.shrink(-1.0), look.line2);
                let find = words.to_lowercase();
                let fits = |h: &&help::Help| {
                    h.name.to_lowercase().contains(&find) || h.words.to_lowercase().contains(&find)
                };
                let mut rows: Vec<(f32, Option<&help::Help>, bool, String)> = vec![];
                let mut y = 6.0;
                for (group, all) in help::GROUPS {
                    let all: Vec<_> = all.iter().filter(fits).collect();
                    if all.is_empty() {
                        continue;
                    }
                    rows.push((y, None, true, group.into()));
                    y += 20.0;
                    for help in all {
                        rows.push((y, Some(help), false, format!("{}{}", help.name, help.shape)));
                        y += 17.0;
                        for line in ui.wrap(help.words, room.w - 50.0) {
                            rows.push((y, None, false, line));
                            y += 16.0;
                        }
                        y += 5.0;
                    }
                    y += 8.0;
                }
                ui.scroll("script.help.list", room, y, |ui, room, off| {
                    for (at, help, head, words) in &rows {
                        let y = room.y + at - off;
                        if y < room.y - 20.0 || y > room.y + room.h {
                            continue;
                        }
                        let at = [room.x + 20.0, y];
                        match help {
                            Some(help) => {
                                let row = area(room.x, y, room.w, 17.0);
                                let name = format!("script.help.{}", help.name);
                                let touch = ui.touch(&name, row);
                                if touch.over && file.is_some() {
                                    ui.paint.fill(row, look.changed);
                                    ui.cursor = Shape::Hand;
                                }
                                if touch.click {
                                    pick = Some(*help);
                                }
                                ui.code(at, words, look.word);
                            }
                            None if *head => ui.bold([room.x + 10.0, y], words, look.ink),
                            None => ui.say(at, words, look.ink),
                        }
                    }
                });
            },
        );
        self.help = words;
        if ends {
            ui.close("script.help");
        }
        if let (Some(help), Some(file)) = (pick, file) {
            ui.close("script.help");
            let on = if map_of(desk, &file).is_some() {
                "map.on"
            } else {
                "on"
            };
            desk.pane = Some(Pane::Script);
            self.put(ui, desk, &file, |pen, _| {
                let (words, back) = called(help, on);
                if help.name.starts_with('"') {
                    let end = pen.text.trim_end().len();
                    pen.go(end, false);
                    pen.go(pen.text.len(), true);
                    pen.put(if end == 0 { "" } else { "\n\n" });
                }
                pen.put(&words);
                pen.go(pen.caret - back, false);
            });
            self.hints = true;
        }
    }
}

fn called(help: &help::Help, on: &str) -> (String, usize) {
    if help.name.starts_with('"') {
        let end = "\nend)\n";
        let words = format!("{on}({}, function{}\n    {end}", help.name, help.shape);
        return (words, end.len());
    }
    let name = help.name.strip_prefix("thing").unwrap_or(help.name);
    match help.shape {
        "" => (name.into(), 0),
        "()" => (format!("{name}()"), 0),
        _ => (format!("{name}()"), 1),
    }
}

fn known(sheet: &Sheet, text: &str, i: usize) -> bool {
    let word = |k: usize| sheet.tokens.get(k).map_or("", |t| &text[t.range()]);
    let alone = i == 0 || !matches!(word(i - 1), "." | ":");
    let own = [
        "world", "player", "game", "ui", "store", "assets", "log", "net", "on", "map", "require",
    ];
    alone && own.contains(&word(i)) && matches!(word(i + 1), "." | "(")
}

fn odd_letters(doc: &mut Doc) -> Vec<(String, usize, String, bool)> {
    let stories = doc.maps().map(|m| super::story::file(&m.0.id));
    let files = [disk::MANIFEST.to_owned()].into_iter().chain(stories);
    let files: Vec<String> = files.collect();
    let mut out = vec![];
    for file in files {
        let text = doc.text(&file).ok().flatten().unwrap_or_default();
        for (i, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
            if let Some(odd) = letters::odd(line).filter(|_| !line.starts_with('#')) {
                out.push((file.clone(), i + 1, letters::about(odd), false));
            }
        }
    }
    out
}

impl Part for Script {
    fn tick(&mut self, ui: &mut Ui, desk: &mut Desk, _: &mut Files) {
        if desk.sample {
            return;
        }
        desk.script.position = None;
        let first = self.file(desk).unwrap_or_default();
        state::tick(desk, &first);
        self.rules.tick(ui, desk);
        let travels = desk.doc.travels();
        self.undone =
            std::mem::replace(&mut self.travels, travels) != travels && ui.has_focus(NAME);
        if std::mem::replace(&mut self.turns, desk.script.code.turns()) != desk.script.code.turns()
        {
            self.odd = None;
        }
        if self.odd != Some(desk.doc.turns()) {
            self.odd = Some(desk.doc.turns());
            desk.script.faults = desk.script.code.faults();
            let more = odd_letters(&mut desk.doc);
            desk.script.faults.extend(more);
        }
        if let Some((file, line)) = desk.script.go.take() {
            desk.script.code.take_in(&mut desk.doc, &file);
            if let Some(paper) = desk.script.code.paper(&file) {
                let line = line.max(1) - 1;
                let range = paper
                    .sheet
                    .range(line.min(paper.sheet.lines() - 1), &paper.text);
                let row = &paper.text[range.clone()];
                let at = range.start + row.len() - row.trim_start().len();
                self.go(ui, desk, &file, at..at);
            } else {
                desk.say(&format!("There is no {file} in this mod."));
            }
        }
        if let Some((file, range)) = desk.script.edit.take() {
            self.go(ui, desk, &file, range);
            self.hints = false;
            self.left = true;
        }
        self.aims(ui, desk);
        self.follow(desk);
        let file = self.file(desk).unwrap_or_default();
        if file != self.shown {
            self.shown = file.clone();
            self.offers = None;
            self.waits = None;
            self.hints = false;
        }
        desk.script.file = file.clone();
        if !file.is_empty() {
            let text = desk.doc.text(&file).ok().flatten().unwrap_or_default();
            self.take_text(&file, &text);
            self.undone = false;
            self.offered(desk, &file);
            desk.script.caret = self.page(&file).caret;
        }
    }

    fn over(&mut self, ui: &mut Ui, desk: &mut Desk) {
        self.functions(ui, desk);
    }

    fn show(&mut self, ui: &mut Ui, area_: Area, _: usize, desk: &mut Desk) {
        let look = ui.look();
        ui.paint.fill(area_, look.field);
        if desk.sample {
            sample::script(ui, area_, desk);
            return;
        }
        if desk.script.rules {
            self.rules.show(ui, area_, desk);
            return;
        }
        let Some(file) = self.file(desk) else {
            let words = if desk.facts.map {
                state::no_map_file(&desk.doc)
            } else {
                "No map is open."
            };
            ui.say([area_.x + 10.0, area_.y + 8.0], words, look.dim);
            return;
        };
        if let Some(paper) = desk.script.code.paper(&file) {
            self.take_text(&file, &paper.text);
        }
        let mut room = area_;
        if room.w >= 560.0 {
            let side = room.right(170.0);
            self.tree(ui, desk, &file, side);
        }
        if ui.has_focus(NAME) {
            let pen = self.pen(&file);
            if ui.shortcut((102, 0x40)) {
                self.start_find(ui, &pen);
            }
            if ui.shortcut((47, 0x40)) || ui.shortcut((55, 0x41)) || ui.shortcut((35, 0x40)) {
                let mut pen = pen;
                pen.note();
                self.keep(desk, &file, pen, false);
            }
            if ui.shortcut((keys::SPACE, 0x40)) {
                self.ask(desk, &file, true);
            }
        } else if ui.has_focus("script.find") && ui.shortcut((102, 0x40)) {
            ui.focus("script.find");
        }
        self.picked(ui, desk, &file);
        let mut found = vec![];
        if self.find.is_some() {
            let bar = room.top(24.0);
            found = self.find(ui, desk, &file, bar);
        }
        let empty = Paper::empty(&file);
        let paper = self.paper(ui, desk, &file);
        let bar = paper
            .as_ref()
            .filter(|p| !p.faults.is_empty())
            .map(|_| room.bottom(19.0));
        let step = ui.paint.wide(Face::Code, 12.0, "m");
        let rows = (room.h / HIGH) as usize;
        let lines = paper.as_ref().map_or(1, |p| p.sheet.lines());
        let gutter = GUTTER.max(12.0 + (lines.ilog10() + 1) as f32 * step);
        if room.h < std::mem::replace(&mut self.high, room.h) && ui.has_focus(NAME) {
            self.page(&file).aims = true;
        }
        let page = self.page(&file).clone();
        if page.aims {
            let sheet = &paper.as_ref().unwrap_or(&empty).sheet;
            let line = sheet.line(page.caret).min(lines - 1);
            let y = line as f32 * HIGH;
            ui.reveal("script.page", y, HIGH + PAD * 2.0, room.h);
            let range = sheet.range(line, &page.text);
            let left = page
                .text
                .get(range.start..page.caret)
                .unwrap_or("")
                .to_owned();
            let x = if std::mem::take(&mut self.left) {
                0.0
            } else {
                wide(ui, &left, step)
            };
            let space = room.w - gutter - 40.0;
            let across = page.across.max(x - space).min((x - 20.0).max(0.0));
            let page = self.page(&file);
            page.across = if x < space { 0.0 } else { across };
            page.aims = false;
        }
        let whole = lines as f32 * HIGH + PAD * 2.0;
        self.popup_mouse(ui, desk, &file);
        let mut lay = None;
        ui.scroll("script.page", room, whole, |ui, inner, off| {
            let from = [
                inner.x + gutter + 6.0 - self.page(&file).across,
                inner.y + PAD - off,
            ];
            let here = Lay {
                room: inner,
                from,
                step,
                gutter,
            };
            self.mouse(ui, desk, &file, paper.as_ref(), &here);
            self.keys(ui, desk, &file, room, rows);
            let paper = self.paper(ui, desk, &file).unwrap_or(empty);
            self.draw(ui, desk, &file, &paper, &here, &found);
            let page = self.page(&file).clone();
            if *page.text == *paper.text && ui.has_focus(NAME) {
                let line = paper.sheet.line(page.caret);
                let start = paper.sheet.starts[line];
                let column = Pen::columns(&page.text[start..page.caret]) + 1;
                desk.script.position = Some(format!("Line {}, column {column}", line + 1));
                let x = from[0] + wide(ui, &page.text[start..page.caret], step);
                let y = from[1] + line as f32 * HIGH;
                lay = Some(([x, y], page, paper));
            }
        });
        if let Some((at, page, paper)) = lay {
            if self.page(&file).aims {
                ui.again();
            }
            if ui.live() {
                self.call(ui, room, &page, &paper.sheet, at);
                self.popup(ui, room, at);
            }
        } else {
            self.offers = None;
        }
        if let (Some(bar), Some(paper)) = (bar, self.paper(ui, desk, &file)) {
            self.strip(ui, desk, &file, &paper, bar);
        }
    }

    fn order(&mut self, id: Do, ui: &mut Ui, desk: &mut Desk, _: &mut Files) -> bool {
        match id {
            Do::Rules => {
                rules::open(desk);
                ui.leave();
            }
            Do::Script if desk.script.rules && desk.page == crate::desk::Page::Map => {
                desk.script.rules = false;
                desk.pane = Some(Pane::Script);
                ui.focus(NAME);
            }
            Do::Script if desk.page != crate::desk::Page::Map => {
                desk.script.rules = false;
                if let Some(file) = desk.campaign.chosen.clone() {
                    if desk.doc.map() != Some(&file) && !super::work::open_map(&file, desk) {
                        return true;
                    }
                    desk.doc.select_row(desk.campaign.chosen_id.clone());
                    desk.page = crate::desk::Page::Map;
                    desk.script.tab = 1;
                    desk.pane = Some(Pane::Script);
                    ui.focus(NAME);
                } else {
                    desk.say("Choose a map first.");
                }
            }
            Do::HelpScript => {
                ui.open_dialog("script.help");
                ui.focus("script.help.find");
            }
            Do::OpenScript => {
                desk.script.rules = false;
                desk.pane = Some(Pane::Script);
                desk.script.tab = 0;
                (self.picks, self.last, self.follow) = (0, None, false);
                self.follow(desk);
                ui.focus(NAME);
            }
            Do::ScriptName => desk.aim_at("script.name", Want::Thing),
            Do::ScriptPlace => desk.aim_at("script.place", Want::Spot),
            Do::ScriptOut => self.out(ui, desk),
            _ => return false,
        }
        true
    }
}

impl Script {
    fn out(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let Some(file) = self.file(desk) else {
            return;
        };
        if !matches!(desk.doc.text(&file), Ok(Some(_))) {
            desk.say("There is no script here yet.");
            return;
        }
        if desk.doc.is_unsaved() && !super::work::save(ui, desk) {
            return;
        }
        let Some(folder) = desk.doc.folder() else {
            return;
        };
        let path = folder.join(&file);
        if !OPENS.contains(&file.rsplit('.').next().unwrap_or_default()) {
            let words = "Only .luau, .txt and .json files are opened in another program.";
            desk.say(words);
            return;
        }
        if !window::open_file(&path) {
            desk.say(&format!("No program opens {}.", path.display()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_returns_the_original_bytes_when_case_changes_the_length() {
        let text = "Kit\r\nİ\tKIt";
        let found = matches_in(text, "kit");
        assert_eq!(&text[found[0].clone()], "Kit");
        assert_eq!(&text[found[1].clone()], "KIt");
    }
}
