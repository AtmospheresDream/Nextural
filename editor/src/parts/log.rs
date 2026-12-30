use super::{Part, sample};
use crate::desk::Desk;
use crate::look::{Look, Tint};
use crate::paint::{Area, Face, area};
use crate::ui::{List, Row, Side, Ui};
use crate::window::{self, Shape};
use std::collections::HashMap;
use std::ops::Range;

const HIGH: f32 = 17.0;

#[derive(Default)]
pub struct Shared {
    pub run: String,
    pub level: String,
    pub lines: Vec<String>,
    times: HashMap<usize, usize>,
}

const NEAR: usize = 12;

fn bare(line: &str) -> &str {
    line.strip_prefix('[')
        .and_then(|l| l.split_once("] "))
        .map_or(line, |l| l.1)
}

impl Shared {
    pub fn begin(&mut self, run: String, level: String) {
        *self = Shared {
            run,
            level,
            ..Shared::default()
        };
    }

    pub fn add(&mut self, line: String, most: usize) {
        let words = bare(&line);
        let first = self.lines.len().saturating_sub(NEAR);
        let near = &self.lines[first..];
        let traced = |l: &String| {
            let more = bare(l).strip_prefix(words);
            more.is_some_and(|m| m.starts_with(": "))
        };
        if near.iter().any(traced) {
            return;
        }
        let near = near.iter().rposition(|l| bare(l) == words);
        if let Some(i) = near {
            *self.times.entry(first + i).or_insert(1) += 1;
        } else if self.lines.len() < most {
            self.lines.push(line);
        }
    }
}

#[derive(Default)]
pub struct Log {
    chosen: Option<usize>,
    count: usize,
    run: String,
    rows: Vec<usize>,
}

pub const ALL: usize = 0;
pub const SCRIPTS: usize = 1;

pub fn link(line: &str) -> Option<(Range<usize>, String, usize)> {
    let end = line.find(".luau:")? + ".luau".len();
    let own = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '/' | '-');
    let from = line[..end - ".luau".len()].trim_end_matches(own).len();
    let digits = line[end + 1..]
        .bytes()
        .take_while(u8::is_ascii_digit)
        .count();
    let number = line[end + 1..end + 1 + digits].parse().ok()?;
    let name = &line[from..end];
    let file = if name.starts_with("scripts/") {
        name.to_owned()
    } else {
        format!("scripts/{name}")
    };
    Some((from..end + 1 + digits, file, number))
}

fn thing(line: &str, desk: &Desk) -> Option<(Range<usize>, String)> {
    let letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let mut best: Option<(Range<usize>, String)> = None;
    for named in &desk.script.code.names.all {
        let Some(at) = line.find(&named.name) else {
            continue;
        };
        let end = at + named.name.len();
        let whole = !letter(line[..at].chars().next_back()) && !letter(line[end..].chars().next());
        if whole && best.as_ref().is_none_or(|b| b.0.len() < named.name.len()) {
            best = Some((at..end, named.name.clone()));
        }
    }
    best
}

fn tint(line: &str, look: &Look) -> Option<Tint> {
    let has = |words: &str| line.contains(words);
    if has("error:") || has("error in ") || line.starts_with("scripts/") {
        Some(look.fault)
    } else if has("warn:") || has("warning:") {
        Some(look.text)
    } else {
        has("info:").then_some(look.ink)
    }
}

impl Log {
    fn copy(&self, desk: &Desk) {
        if let Some(line) = self.chosen.and_then(|i| desk.log.lines.get(i)) {
            window::copy(line);
        }
    }
}

impl Part for Log {
    fn show(&mut self, ui: &mut Ui, area_: Area, slot: usize, desk: &mut Desk) {
        let look = ui.look();
        ui.paint.fill(area_, look.field);
        if desk.sample {
            sample::checks(ui, area_, 1, desk);
            return;
        }
        if self.run != desk.log.run {
            self.run.clone_from(&desk.log.run);
            self.chosen = None;
        }
        let lines = desk.log.lines.iter().enumerate();
        let said = lines.filter(|l| slot == ALL || tint(l.1, &look).is_some());
        self.rows = said.map(|l| l.0).collect();
        let count = self.rows.len();
        if count != self.count {
            self.count = count;
            ui.reveal("log", (count as f32 - 1.0) * HIGH, HIGH, area_.h);
        }
        if count == 0 {
            let at = [area_.x + 10.0, area_.y + 5.0];
            let words = if desk.log.lines.is_empty() {
                "Play the map to see script output here."
            } else if look.is_classic() {
                "No script output. Open Log below for the full run."
            } else {
                "No script output. Open Log for the full run."
            };
            ui.say(at, words, look.dim);
            return;
        }
        if ui.has_focus("log") && ui.shortcut((99, 0x40)) {
            self.copy(desk);
        }
        match ui.picked("log.menu") {
            Some(0) => self.copy(desk),
            Some(_) => window::copy(&desk.log.lines.join("\n")),
            None => {}
        }
        let asks = ui.right_press(area_);
        let list = List {
            high: HIGH,
            count,
            chosen: self.rows.iter().position(|i| Some(*i) == self.chosen),
            lined: false,
        };
        let step = ui.paint.wide(Face::Code, 12.0, "m");
        let mut over = None;
        let pick = ui.list("log", area_, &list, |ui, i, row, _| {
            let i = self.rows[i];
            let line = &desk.log.lines[i];
            let at = [row.x + 8.0, row.y];
            let ink = tint(line, &look).unwrap_or(look.dim);
            ui.code(at, line, ink);
            let spot = |range: &Range<usize>| {
                let before = line[..range.start].chars().count() as f32;
                let long = line[range.clone()].chars().count() as f32;
                area(at[0] + before * step, row.y, long * step, HIGH)
            };
            let link = link(line);
            if let Some((range, ..)) = &link {
                let place = spot(range);
                ui.paint.across(place.x, place.y + 15.0, place.w, ink);
            }
            if let Some(times) = desk.log.times.get(&i) {
                let words = format!("{times} times");
                let wide = ui.whole(&words) + 12.0;
                let place = area(row.x + row.w - wide, row.y, wide, HIGH);
                ui.paint.fill(place, look.field);
                ui.say([place.x + 6.0, row.y + 1.0], &words, look.dim);
            }
            if ui.over(row) {
                let hot = link.as_ref().map(|l| spot(&l.0)).filter(|p| ui.over(*p));
                let named = thing(line, desk).map(|t| (spot(&t.0), t.1));
                let named = named.filter(|t| hot.is_none() && ui.over(t.0));
                if let Some((place, _)) = &named {
                    ui.paint.across(place.x, place.y + 15.0, place.w, ink);
                }
                if hot.is_some() || named.is_some() {
                    ui.cursor = Shape::Hand;
                }
                if line.chars().count() as f32 * step > row.w - 16.0 && hot.is_none() {
                    ui.hint(&format!("log.{i}"), row, line, "", Side::Below);
                }
                over = Some((i, hot.and(link), named.map(|n| n.1)));
            }
        });
        if asks {
            self.chosen = over.as_ref().map(|o| o.0);
            let copy = Row {
                key: "Ctrl+C".into(),
                off: over.is_none(),
                ..Row::new("Copy this line", 0)
            };
            let at = area(ui.mouse[0], ui.mouse[1], 0.0, 0.0);
            ui.open_popup("log.menu", at, vec![copy, Row::new("Copy all", 1)], 0);
            ui.focus("log");
        }
        let Some(pick) = pick else {
            return;
        };
        let row = self.rows.get(pick.row).copied();
        self.chosen = row;
        let Some((_, link, named)) = over.filter(|o| Some(o.0) == row && pick.x.is_some()) else {
            return;
        };
        if let Some((_, file, line)) = link {
            if !super::script::rules::jump(desk, &file, line) {
                desk.script.go = Some((file, line));
            }
        } else if let Some(name) = named {
            super::script::show(desk, &name);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn what_comes_again_is_counted() {
        let mut log = Shared::default();
        for second in 0..5 {
            for words in ["info: a", "error: x.luau:1: b", "error: x.luau:1"] {
                log.add(format!("[{second}.00] {words}"), 100);
            }
        }
        assert_eq!(log.lines, ["[0.00] info: a", "[0.00] error: x.luau:1: b"]);
        assert_eq!(log.times, HashMap::from([(0, 5), (1, 5)]));
    }

    #[test]
    fn a_line_of_the_log_leads_to_the_script() {
        let line = "[0.00] error: scripts/hall.luau:67: attempt to index nil with 'hp'";
        let (range, file, number) = link(line).unwrap();
        assert_eq!(
            (&line[range], file.as_str(), number),
            ("scripts/hall.luau:67", "scripts/hall.luau", 67)
        );
        assert_eq!(link("[1.00] info: nothing here"), None);
        assert_eq!(link("a.luau:"), None);
    }
}
