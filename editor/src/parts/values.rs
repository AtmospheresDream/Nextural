use super::sides::Sides;
use super::stock::{self, Ask, Names};
use super::ties::Ties;
use super::{Part, browser, map_sheet, sample, shelf};
use crate::commands::Do;
use crate::desk::{Desk, Tool};
use crate::files::Files;
use crate::look::view;
use crate::paint::{Area, area};
use crate::plan::fields::{self, Field, Range, Usual, What};
use crate::plan::kinds::{self, Kind, LEVELS};
use crate::plan::{Class, Place, links, rows, size};
use crate::tools::{connect, select};
use crate::ui::{Field as Style, Number, Row, Sheet, Side, Ui, slug};
use crate::view::wire;
use crate::window::Button;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

const AXES: [usize; 3] = [0, 2, 1];
const SKINS: [&str; 6] = ["texture", "wall", "floor", "ceiling", "panel", "lamp"];
const USED: usize = 24;
const MOST: usize = 20;
const BOXED: [&str; 8] = [
    "rooms", "pits", "tunnels", "blocks", "hulls", "movers", "triggers", "exit",
];

pub struct Line {
    pub tint: crate::look::Tint,
    pub words: String,
    pub more: String,
    pub place: Place,
}

#[derive(Default)]
struct Inside {
    ways: Vec<Line>,
    things: Vec<Line>,
}

#[derive(Default)]
pub struct Values {
    made: (u64, u64, u64),
    inside: Inside,
    square: Option<(u64, u64, bool)>,
    used: (u64, Vec<String>),
    ties: Ties,
    sides: Sides,
}

#[derive(Clone, PartialEq, Debug)]
enum Seen {
    One(Option<Value>),
    Mixed,
}

fn seen(all: &[&Value], key: &str) -> Seen {
    let dead = json!("dead");
    let mut each = all.iter().map(|r| {
        if key == "wait" && fields::number(fields::get(r, "set.value")) == Some(-9.0) {
            Some(&dead)
        } else {
            fields::get(r, key)
        }
    });
    let first = each.next().flatten();
    if each.all(|v| v == first) {
        Seen::One(first.cloned())
    } else {
        Seen::Mixed
    }
}

fn apply(desk: &mut Desk, words: &str, goes_on: bool, f: impl Fn(&mut Value)) {
    if let Some((_, row)) = &mut desk.column.fresh {
        f(row);
        return;
    }
    let all = desk.doc.chosen().to_vec();
    let act = |plan: &mut Value| {
        let mut dropped = std::collections::BTreeSet::new();
        for place in &all {
            if let Some(row) = rows::row_mut(plan, place) {
                let old = row["tag"].as_i64().filter(|_| links::waiting(row));
                f(row);
                if let Some(tag) = old
                    && !links::waiting(row)
                {
                    dropped.insert(tag);
                }
            }
        }
        links::dropped_calls(plan, dropped, desk.script.code.sent());
    };
    if goes_on {
        desk.doc.change_on(words, act);
    } else {
        desk.doc.change(words, act);
    }
}

pub fn rename(plan: &mut Value, place: &Place, new: &str) {
    let new = new.trim();
    let Some(row) = rows::row(plan, place) else {
        return;
    };
    let old = rows::word(row, "name").to_owned();
    match place.list {
        "rooms" if new.is_empty() || new == old => {}
        "rooms" | "movers" if !(new.is_empty() && place.list == "movers") => {
            let taken: Vec<String> = rows::places(plan)
                .iter()
                .filter(|p| p.list == place.list && *p != place)
                .filter_map(|p| Some(rows::word(rows::row(plan, p)?, "name").to_owned()))
                .collect();
            let new = rows::free_name(new, |n| taken.iter().any(|t| t == n));
            if place.list == "rooms" {
                rows::rename_room(plan, place, &new);
                return;
            }
            if !old.is_empty() {
                ride_along(plan, &old, &new);
            }
            if let Some(row) = rows::row_mut(plan, place) {
                row["name"] = json!(new);
            }
        }
        _ => {
            let words = (!new.is_empty()).then(|| json!(new));
            if let Some(row) = rows::row_mut(plan, place) {
                rows::drop_stray_name(place, row);
                rows::set_note(row, "name", words);
            }
        }
    }
}

fn named(plan: &Value, list: &'static str, row: &Value, new: &str) -> Value {
    let mut plan = plan.clone();
    let place = rows::add(&mut plan, list, row.clone());
    place
        .and_then(|place| {
            rename(&mut plan, &place, new);
            rows::row_mut(&mut plan, &place).map(Value::take)
        })
        .unwrap_or_else(|| row.clone())
}

fn ride_along(plan: &mut Value, old: &str, new: &str) {
    for list in ["actors", "movers"] {
        let list = plan.get_mut(list).and_then(Value::as_array_mut);
        for row in list.into_iter().flatten() {
            if rows::word(row, "link") == old {
                row["link"] = json!(new);
            }
        }
    }
}

fn mover_name(plan: &mut Value, place: &Place) -> String {
    let Some(row) = rows::row(plan, place) else {
        return String::new();
    };
    let own = rows::word(row, "name").to_owned();
    if !own.is_empty() {
        return own;
    }
    let title = crate::plan::title(plan, place);
    rename(plan, place, &title);
    rows::row(plan, place).map_or(String::new(), |r| rows::word(r, "name").to_owned())
}

pub fn used(plan: &Value) -> Vec<String> {
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    let mut rest = vec![plan];
    while let Some(value) = rest.pop() {
        match value {
            Value::Array(list) => rest.extend(list),
            Value::Object(fields) => {
                for (key, value) in fields {
                    match value.as_str() {
                        Some(name) if SKINS.contains(&key.as_str()) && !name.is_empty() => {
                            *count.entry(name).or_default() += 1;
                        }
                        _ if key == "editor" => {}
                        _ => rest.push(value),
                    }
                }
            }
            _ => {}
        }
    }
    let mut all: Vec<_> = count.into_iter().collect();
    all.sort_by_key(|(name, n)| (std::cmp::Reverse(*n), *name));
    all.truncate(USED);
    all.into_iter().map(|(name, _)| name.to_owned()).collect()
}

fn usual_skin(plan: &Value, field: &Field, row: &Value) -> String {
    let own = |key: &str| Some(rows::word(plan, key)).filter(|w| !w.is_empty());
    let every = rows::word(row, "texture");
    match field.usual {
        Usual::Plan(_) if field.key != "texture" && !every.is_empty() => every.into(),
        Usual::Plan(key) => own(key)
            .or_else(|| own("texture"))
            .unwrap_or(match key {
                "floor" => "tile157",
                "ceiling" => "tile124",
                _ => "tile514",
            })
            .into(),
        Usual::Word(word) => word.into(),
        _ => String::new(),
    }
}

struct Page<'a> {
    plan: Arc<Value>,
    all: Vec<Place>,
    used: &'a [String],
    axes: bool,
}

type Boxes = (
    &'static str,
    Vec<Option<size::Limits>>,
    Vec<Option<size::Frame>>,
    bool,
);

fn wide((limits, own): (&Option<size::Limits>, &Option<size::Frame>)) -> Option<[f64; 3]> {
    match limits {
        Some((min, max)) => Some([0, 1, 2].map(|i| max[i] - min[i])),
        None => own.map(|f| f.size()),
    }
}

impl<'a> Page<'a> {
    fn rows(&self, desk: &Desk) -> Vec<Value> {
        if let Some((_, row)) = &desk.column.fresh {
            return vec![row.clone()];
        }
        let rows = self.all.iter().filter_map(|p| rows::row(&self.plan, p));
        rows.cloned().collect()
    }

    fn label(&self, sheet: &mut Sheet, field: &Field, own: bool, desk: &mut Desk) {
        let name = format!("values.{}.label", slug(field.label));
        let box_ = sheet.next_label();
        sheet.ui.name(&name, box_);
        sheet.about = field.says;
        if !field.says.is_empty() {
            sheet.ui.hint(&name, box_, field.says, "", Side::Below);
        }
        if own && sheet.ui.touch(&name, box_).press == Some(Button::Right) {
            let row = Row::new("Back to the default", 0);
            sheet.ui.open_popup(&name, box_, vec![row], 0);
        }
        if sheet.ui.picked(&name).is_some() {
            let field = *field;
            let words = format!("Change {}", field.label.to_lowercase());
            if field.key == "sides" && desk.column.fresh.is_some() {
                desk.strip.sides = 8.0;
            }
            apply(desk, &words, false, |row| field.write(row, None));
        }
    }

    fn head(&mut self, sheet: &mut Sheet) {
        if !std::mem::replace(&mut self.axes, true) {
            sheet.axes();
        }
    }

    fn point(
        &mut self,
        sheet: &mut Sheet,
        label: &str,
        values: &[Option<[f64; 3]>],
        least: f64,
        moves: bool,
    ) -> Option<(usize, f64)> {
        self.head(sheet);
        let first = values.first().copied().flatten()?;
        let shown = AXES.map(|i| {
            let same = values.iter().all(|v| v.is_some_and(|v| v[i] == first[i]));
            if same { first[i] } else { f64::NAN }
        });
        let kind = Number {
            least,
            step: 8.0,
            ..Number::default()
        };
        let (i, value) = sheet.numbers(label, &shown, &kind, moves)?;
        Some((AXES[i], value))
    }

    fn field(&mut self, sheet: &mut Sheet, field: Field, desk: &mut Desk) {
        let mut field = field;
        if field.key == "shaft" && desk.theme == crate::look::Theme::Classic {
            field.what = What::Flag;
        }
        let all = self.rows(desk);
        let all: Vec<&Value> = all.iter().collect();
        let Some(first) = all.first().copied() else {
            return;
        };
        let own = all.iter().any(|r| field.is_own(r));
        self.label(sheet, &field, own, desk);
        let words = format!("Change {}", field.label.to_lowercase());
        let seen = seen(&all, field.key);
        let set = |desk: &mut Desk, goes_on: bool, value: Option<Value>| {
            if let Some(why) = all
                .iter()
                .find_map(|row| field.allows(row, value.as_ref()).err())
            {
                desk.say(why);
                return;
            }
            let tag = (field.key == "kind"
                && value.as_ref().and_then(Value::as_str) == Some("destpathvator_trig"))
            .then(|| {
                let told = connect::told(desk);
                links::free(desk.doc.kept(), &told)
            });
            apply(desk, &words, goes_on, |row| {
                field.write(row, value.clone());
                if let Some(tag) = tag
                    && row["tag"].as_i64().unwrap_or_default() == 0
                {
                    row["tag"] = json!(tag);
                }
            });
        };
        match field.what {
            What::Words => {
                let shown = match &seen {
                    Seen::One(value) => value.as_ref().and_then(Value::as_str).unwrap_or(""),
                    Seen::Mixed => "",
                };
                let hint = match (&seen, field.usual) {
                    (Seen::Mixed, _) => "mixed",
                    (_, Usual::Must) => "no name yet",
                    _ => "default",
                };
                if let Some(new) = sheet.words(field.label, shown, hint, own) {
                    let new = new.trim();
                    set(desk, false, (!new.is_empty()).then(|| json!(new)));
                }
            }
            What::Sound | What::Music => {
                let now = match &seen {
                    Seen::One(value) => value.as_ref().and_then(Value::as_str).unwrap_or(""),
                    Seen::Mixed => "mixed",
                };
                let ask = Ask {
                    sheet: "values",
                    label: field.label,
                    names: if field.what == What::Sound {
                        Names::Sounds
                    } else {
                        Names::Music
                    },
                    now,
                    usual: "",
                    changed: false,
                };
                if let Some(new) = stock::row(sheet, &ask, desk) {
                    set(desk, false, Some(json!(new)));
                }
            }
            What::Sky => {
                let on = all.iter().all(|r| r.get("sky").is_some());
                if sheet.check(field.label, on, on) {
                    apply(desk, "Open the sky", false, |row| {
                        let high = size::limits("rooms", row).map_or(0.0, |b| b.1[1] - b.0[1]);
                        let sky = (!on).then(|| rows::number(high));
                        fields::put(row, "sky", sky);
                    });
                }
            }
            What::Number(range) => self.number(sheet, &field, range, &all, own, desk),
            What::Point => {
                let values: Vec<_> = all
                    .iter()
                    .map(|r| rows::numbers::<3>(r.get(field.key)))
                    .collect();
                let moves = desk.doc.is_sketch();
                let next = self.point(sheet, field.label, &values, f64::NEG_INFINITY, moves);
                if let Some((axis, value)) = next {
                    apply(desk, &words, false, |row| {
                        if let Some(at) = row.get_mut(field.key).and_then(|v| v.get_mut(axis)) {
                            *at = rows::number(value);
                        }
                    });
                }
            }
            What::Angle => {
                let angles: Vec<f64> = all
                    .iter()
                    .map(|r| fields::number(r.get(field.key)).unwrap_or(0.0))
                    .collect();
                let same = angles.iter().all(|v| *v == angles[0]);
                let value = if same { angles[0] } else { f64::NAN };
                if let Some(new) = sheet.angle(field.label, value, own) {
                    set(desk, true, Some(rows::number(new)));
                }
            }
            What::Flag => {
                let on = all.iter().all(|r| {
                    let value = r.get(field.key);
                    value.map_or(matches!(field.key, "pushable" | "carryable"), |v| {
                        *v != Value::Bool(false) && (field.key != "shaft" || v == true || v == "on")
                    })
                });
                if sheet.check(field.label, on, own) {
                    set(desk, false, Some(json!(!on)));
                }
            }
            What::Pick(items) => {
                let usual = match field.usual {
                    Usual::Word(word) => word,
                    _ => "",
                };
                let now = match &seen {
                    Seen::One(value) => Some(value.as_ref().map_or(usual.to_owned(), |v| {
                        if field.key == "shaft"
                            && let Some(on) = v.as_bool()
                        {
                            return if on { "on".into() } else { "off".into() };
                        }
                        v.as_str().map_or_else(|| v.to_string(), str::to_owned)
                    })),
                    Seen::Mixed => None,
                };
                let odd = now
                    .as_ref()
                    .filter(|n| !items.iter().any(|i| i.0 == **n) && !n.is_empty())
                    .map(|n| kinds::kind_words(self.all[0].list, n));
                let mut names: Vec<&str> = items.iter().map(|i| i.1).collect();
                names.extend(odd.as_deref());
                let chosen = now.as_ref().and_then(|n| {
                    let known = items.iter().position(|i| i.0 == *n);
                    known.or(odd.as_ref().map(|_| items.len()))
                });
                let hint = if now.is_none() { "mixed" } else { "choose" };
                let pick = choice(sheet, field.label, &names, chosen, !own, own, hint);
                if let Some((value, _)) = pick.and_then(|i| items.get(i)) {
                    let number = field.key.starts_with("set.").then(|| value.parse::<i64>());
                    if field.key == "shaft" {
                        set(
                            desk,
                            false,
                            (*value != "auto").then(|| json!(*value == "on")),
                        );
                        return;
                    }
                    let value = match number {
                        Some(Ok(number)) => json!(number),
                        _ => json!(value),
                    };
                    set(desk, false, Some(value));
                }
            }
            What::Kind => {
                let list = self.all[0].list;
                let now = match &seen {
                    Seen::One(value) => value.as_ref().and_then(Value::as_str),
                    Seen::Mixed => None,
                };
                let group = kinds::of(list, rows::word(first, "kind")).map(|k| k.group);
                let mates: Vec<_> = kinds::KINDS
                    .iter()
                    .filter(|k| k.list == list && Some(k.group) == group)
                    .collect();
                let pick = kind_of(sheet, field.label, &mates, now, &self.plan, desk);
                if let Some(kind) = pick {
                    set(desk, false, Some(json!(kind.kind)));
                }
            }
            What::Colour => {
                let tint = rows::numbers::<3>(first.get(field.key)).unwrap_or([1.0, 0.93, 0.8]);
                let small = tint.map(|v| (v * 255.0).round() as u8);
                if let Some(new) = sheet.colour(field.label, small, own) {
                    let new = new.map(|v| rows::number(f64::from(v) / 255.0));
                    set(desk, true, Some(json!(new)));
                }
            }
            What::Skin => {
                let usual = usual_skin(&self.plan, &field, first);
                let now = match &seen {
                    Seen::One(value) => value.as_ref().and_then(Value::as_str),
                    Seen::Mixed => Some("mixed"),
                };
                let pick = skin(sheet, field.label, now, &usual, own, self.used, desk);
                if let Some(new) = pick {
                    set(desk, false, new.map(|n| json!(n)));
                }
            }
            What::Levels => self.levels(sheet, &all, own, desk),
            What::Rides => self.rides(sheet, &seen, own, desk),
        }
    }

    fn number(
        &self,
        sheet: &mut Sheet,
        field: &Field,
        range: Range,
        all: &[&Value],
        own: bool,
        desk: &mut Desk,
    ) {
        let usual = |i: usize| match (field.usual, field.key) {
            (Usual::Number(usual), _) => Some(usual),
            (_, "across") => {
                let place = self.all.get(i)?;
                let mut plan = Value::clone(&self.plan);
                if let Some(row) = rows::row_mut(&mut plan, place) {
                    fields::put(row, "across", None);
                }
                rows::opening(&plan, place).map(|o| o.1)
            }
            (_, "top") => fields::number(all[i].get("radius")).or(Some(64.0)),
            _ => None,
        };
        let values: Vec<Option<f64>> = all
            .iter()
            .enumerate()
            .map(|(i, r)| fields::number(fields::get(r, field.key)).or_else(|| usual(i)))
            .collect();
        let same = values.iter().all(|v| *v == values[0]);
        let shown = values[0].map(|v| v * range.times);
        let kind = Number {
            unit: range.unit,
            step: range.step,
            least: range.least,
            most: range.most,
            ..Number::default()
        };
        let line = sheet.row(field.label, 1, own);
        let style = Style {
            bare: true,
            changed: own,
            dim: !own && field.usual != Usual::Must,
            hint: "default",
            ..Style::default()
        };
        let name = format!("values.{}", slug(field.label));
        let next = match shown {
            _ if !same => sheet.ui.number(&name, line, f64::NAN, &kind, &style),
            Some(value) => sheet.ui.number(&name, line, value, &kind, &style),
            None => {
                let words = sheet.ui.field(&name, line, "", &style);
                words.and_then(|w| kind.read(&w))
            }
        };
        if let Some(value) = next {
            if field.key == "sides" && desk.column.fresh.is_some() {
                desk.strip.sides = value.round();
            }
            let value = value / range.times;
            let field = *field;
            let words = format!("Change {}", field.label.to_lowercase());
            apply(desk, &words, false, |row| {
                field.write(row, Some(rows::number(value)));
            });
        }
    }

    fn levels(&self, sheet: &mut Sheet, all: &[&Value], own: bool, desk: &mut Desk) {
        let look = sheet.ui.look();
        let skills: Vec<i64> = all.iter().map(|r| kinds::skill(r)).collect();
        let same = skills.iter().all(|s| *s == skills[0]);
        let line = sheet.row("Difficulty", 1, own);
        let words = if same {
            kinds::level_words(skills[0])
        } else {
            "mixed".into()
        };
        let box_ = area(line.x + 4.0, line.y + 1.0, line.w - 22.0, 16.0);
        let inner = sheet.look();
        sheet
            .ui
            .say_in(box_, &words, if own { inner.ink } else { inner.dim });
        sheet
            .ui
            .arrow_down(line.x + line.w - 13.0, line.y + 7.0, inner.edge);
        let touch = sheet.ui.touch("values.difficulty", line);
        if touch.over && look.is_classic() {
            sheet.ui.paint.frame(line, look.on_line);
        }
        if touch.click {
            sheet.ui.open_panel("values.levels", line);
        }
        let mut turned = None;
        let size = [150.0, 18.0 + 20.0 * LEVELS.len() as f32];
        sheet.ui.panel("values.levels", size, |ui, mut room| {
            for (i, (name, bit)) in LEVELS.iter().enumerate() {
                let row = room.top(20.0);
                if *bit == 128 && all.iter().any(|r| r["wait"] == "asleep") {
                    ui.say_in(row, "Not for enemies that sleep", look.dim);
                    continue;
                }
                let on = skills.iter().all(|s| s & bit != 0);
                let key = format!("values.levels.{}", slug(name));
                if ui.check(&key, [row.x, row.y + 2.0], name, on, None) {
                    turned = Some((i, !on));
                }
            }
        });
        if let Some((level, on)) = turned {
            apply(desk, "Change difficulty", true, |row| {
                let now = row.get("skill").and_then(Value::as_i64).unwrap_or(255);
                let next = kinds::with_level(now, level, on);
                fields::put(row, "skill", (next != 255).then(|| json!(next)));
            });
            sheet.ui.again();
        }
    }

    fn rides(&self, sheet: &mut Sheet, seen: &Seen, own: bool, desk: &mut Desk) {
        let riders = self.all.iter().filter(|p| p.list == "movers");
        let first = riders.filter_map(|p| p.index).min().unwrap_or(usize::MAX);
        let movers: Vec<Place> = rows::places(&self.plan)
            .into_iter()
            .filter(|p| p.list == "movers" && p.index.is_some_and(|i| i < first))
            .collect();
        let mut names = vec!["nothing".to_owned()];
        names.extend(movers.iter().map(|p| desk.title(p)));
        let words: Vec<&str> = names.iter().map(String::as_str).collect();
        let chosen = match seen {
            Seen::One(None) => Some(0),
            Seen::One(Some(link)) => {
                let named = |p: &Place| {
                    rows::row(&self.plan, p).is_some_and(|r| r.get("name") == Some(link))
                };
                movers.iter().position(named).map(|i| i + 1)
            }
            Seen::Mixed => None,
        };
        let hint = if *seen == Seen::Mixed {
            "mixed"
        } else {
            "gone"
        };
        let Some(pick) = choice(sheet, "Rides on", &words, chosen, !own, own, hint) else {
            return;
        };
        let on = pick.checked_sub(1).and_then(|i| movers.get(i)).copied();
        let all = desk.doc.chosen().to_vec();
        desk.doc.change("Change what it rides on", |plan| {
            let name = on.map(|p| mover_name(plan, &p));
            for place in &all {
                if let Some(row) = rows::row_mut(plan, place) {
                    fields::put(row, "link", name.as_ref().map(|n| json!(n)));
                }
            }
        });
    }

    fn boxes(&self, desk: &Desk) -> Option<Boxes> {
        let list = self.all.first().map_or("", |p| p.list);
        if !BOXED.contains(&list) || self.all.iter().any(|p| p.list != list) {
            return None;
        }
        let all = self.rows(desk);
        let boxes: Vec<_> = all.iter().map(|r| size::limits(list, r)).collect();
        let own: Vec<_> = all.iter().map(|r| size::frame(list, r)).collect();
        let turned = boxes.iter().any(Option::is_none);
        own.iter()
            .all(Option::is_some)
            .then_some((list, boxes, own, turned))
    }

    fn sized(desk: &mut Desk, list: &'static str, axis: usize, value: f64) {
        apply(desk, "Change size", false, |row| {
            if let Some((min, max)) = size::limits(list, row) {
                let mut to = max;
                to[axis] = min[axis] + value;
                size::fit(list, row, (min, max), (min, to));
            } else if let Some(own) = size::frame(list, row) {
                let (mut to, mut ways) = (own.size(), [0; 3]);
                (to[axis], ways[axis]) = (value, 1);
                size::reshape(list, row, own, own.grown(ways, to, false));
            }
        });
    }

    fn frame(&mut self, sheet: &mut Sheet, desk: &mut Desk) {
        let Some((list, boxes, own, turned)) = self.boxes(desk) else {
            return;
        };
        let moves = desk.doc.is_sketch() && desk.column.fresh.is_none();
        let sizes: Vec<_> = boxes.iter().zip(&own).map(wide).collect();
        if let Some((axis, value)) = self.point(sheet, "Size", &sizes, 1.0, moves) {
            Page::sized(desk, list, axis, value);
        }
        let place = |row: &Value| match size::limits(list, row) {
            Some((min, _)) if !turned => Some(min),
            _ => size::frame(list, row).map(|f| f.mid),
        };
        let places: Vec<_> = self.rows(desk).iter().map(&place).collect();
        let label = if turned { "Middle" } else { "Place" };
        let next = self.point(sheet, label, &places, f64::NEG_INFINITY, moves);
        if let Some((axis, value)) = next {
            let by = |row: &Value| {
                let mut by = [0.0; 3];
                by[axis] = value - place(row).map_or(value, |p| p[axis]);
                by
            };
            if desk.column.fresh.is_some() {
                apply(desk, "", false, |row| rows::shift(row, by(row)));
                return;
            }
            let all = desk.doc.chosen().to_vec();
            let lock = desk.lock;
            let along = |p: &Place| desk.doc.with_inside(&[*p], &all);
            let along: Vec<Vec<Place>> = all.iter().map(along).collect();
            desk.doc.change("Change place", |plan| {
                for (place, places) in all.iter().zip(&along) {
                    if let Some(by) = rows::row(plan, place).map(by) {
                        rows::shift_all(plan, places, by, lock);
                    }
                }
            });
            let more = along.iter().map(Vec::len).sum::<usize>() - all.len();
            if more > 0 {
                desk.say(&format!("Moved{}", select::come_along(more)));
            }
        }
    }

    fn new(used: &'a [String], desk: &Desk) -> Page<'a> {
        let fresh = desk.column.fresh.as_ref().map(|f| f.0);
        Page {
            plan: desk.doc.plan().clone(),
            all: fresh.map_or_else(|| desk.doc.chosen().to_vec(), |p| vec![p]),
            used,
            axes: false,
        }
    }

    fn name(&self, sheet: &mut Sheet, desk: &mut Desk) {
        let [place] = self.all[..] else {
            return;
        };
        let title = match &desk.column.fresh {
            Some((at, row)) => kinds::given_name(at, row).unwrap_or_default().to_owned(),
            None => desk.title(&place),
        };
        let line = sheet.words("Name", &title, "", false);
        if let Some(new) = line.filter(|n| *n != title) {
            if let Some((place, row)) = &mut desk.column.fresh {
                *row = named(desk.doc.kept(), place.list, row, &new);
            } else {
                desk.doc
                    .change("Change name", |plan| rename(plan, &place, &new));
            }
        }
    }

    fn few(&self, desk: &Desk) -> Vec<Line> {
        let line = |p: &Place| Line {
            tint: rows::row(&self.plan, p)
                .map_or(view::ROOM, |r| wire::tint(crate::plan::class(p, r))),
            words: desk.title(p),
            more: String::new(),
            place: *p,
        };
        self.all.iter().take(MOST).map(line).collect()
    }

    fn rim(&mut self, sheet: &mut Sheet, square: &mut Option<(u64, u64, bool)>, desk: &mut Desk) {
        if self.all.is_empty() || !self.all.iter().all(rows::is_way) {
            return;
        }
        let look = sheet.ui.look();
        let kept = desk.doc.version();
        let picks = desk.doc.picks();
        if square.is_none_or(|(v, p, _)| (v, p) != (kept, picks)) {
            let fits = self.all.iter().all(|p| {
                rows::row(&self.plan, p)
                    .is_some_and(|r| crate::tools::door::square(&self.plan, p.list, r))
            });
            *square = Some((kept, picks, fits));
        }
        let fits = square.is_some_and(|s| s.2);
        let rows = self.rows(desk);
        let on = rows.iter().all(|r| r["frame"].is_object());
        let any = rows.iter().any(|r| r["frame"].is_object());
        if !fits {
            sheet.says("Frame", &[("Slanted wall", look.dim)], "", "", false);
        }
        if (fits || any) && sheet.check("Frame", if fits { on } else { any }, any) {
            apply(desk, "Door frame", false, |r| {
                if !fits || on {
                    fields::put(r, "frame", None);
                } else if !r["frame"].is_object() {
                    fields::put(r, "frame", Some(json!({})));
                }
            });
        }
        if fits && on {
            for field in fields::FRAME {
                self.field(sheet, *field, desk);
            }
        }
    }

    fn goes(&self, desk: &Desk) -> bool {
        let all = self.rows(desk);
        matches!(all.as_slice(), [row] if row["path"].as_array().is_some_and(|p| !p.is_empty()))
    }

    fn path(&mut self, sheet: &mut Sheet, desk: &mut Desk) {
        let all = self.rows(desk);
        let [row] = all.as_slice() else {
            return;
        };
        let Some(stops) = row.get("path").and_then(Value::as_array) else {
            return;
        };
        let more = stops.len() > 1;
        let mut act: Option<(usize, &'static str, usize, f64)> = None;
        for (i, stop) in stops.iter().enumerate() {
            let label = |words: &str| {
                if more {
                    format!("{words} {}", i + 1)
                } else {
                    words.to_owned()
                }
            };
            self.head(sheet);
            for (words, key) in [("Goes", "by"), ("Turns", "turn")] {
                let by = rows::numbers::<3>(stop.get(key));
                if key == "turn" && by.is_none() {
                    continue;
                }
                let by = by.unwrap_or_default();
                let shown = AXES.map(|i| by[i]);
                let kind = Number {
                    step: 8.0,
                    ..Number::default()
                };
                if let Some((n, v)) = sheet.numbers(&label(words), &shown, &kind, true) {
                    act = Some((i, key, AXES[n], v));
                }
            }
            for (words, key, usual, least) in
                [("Takes", "seconds", 2.0, 0.05), ("Waits", "wait", 0.0, 0.0)]
            {
                let value = fields::number(stop.get(key)).unwrap_or(usual);
                let kind = Number {
                    unit: " s",
                    step: 0.5,
                    least,
                    most: 600.0,
                    ..Number::default()
                };
                let own = value != usual;
                if let Some((_, v)) = sheet.numbers(&label(words), &[value], &kind, own) {
                    act = Some((i, key, 0, v));
                }
            }
        }
        if let Some((i, key, n, value)) = act {
            apply(desk, "Change the way it goes", false, |row| {
                let Some(stop) = row.get_mut("path").and_then(|p| p.get_mut(i)) else {
                    return;
                };
                if matches!(key, "by" | "turn") {
                    let mut by = rows::numbers::<3>(stop.get(key)).unwrap_or_default();
                    by[n] = value;
                    stop[key] = json!(by.map(rows::number));
                } else {
                    stop[key] = rows::number(value);
                }
            });
        }
    }

    fn others(&mut self, sheet: &mut Sheet, known: &[Field], desk: &mut Desk) {
        let all = self.rows(desk);
        let [row] = all.as_slice() else {
            return;
        };
        let Some(set) = row.get("set").and_then(Value::as_object) else {
            return;
        };
        let own: Vec<_> = set
            .iter()
            .filter(|(k, _)| !known.iter().any(|f| f.key == format!("set.{k}")))
            .map(|(k, v)| {
                let words = v.as_str().map_or_else(|| v.to_string(), str::to_owned);
                (k.clone(), words)
            })
            .collect();
        if own.is_empty() {
            return;
        }
        sheet.section("For the game", false);
        for (key, words) in own {
            if let Some(new) = sheet.words(&key, &words, "", true) {
                let path = format!("set.{key}");
                let value = match new.trim().parse::<f64>() {
                    Ok(number) if number.is_finite() => rows::number(number),
                    _ => json!(new.trim()),
                };
                let value = (!new.trim().is_empty()).then_some(value);
                apply(desk, &format!("Change {key}"), false, |row| {
                    fields::put(row, &path, value.clone());
                });
            }
        }
    }
}

const SIZED: [&str; 16] = [
    "across",
    "width",
    "height",
    "sill",
    "thickness",
    "depth",
    "radius",
    "top",
    "sides",
    "step",
    "slope",
    "arch",
    "sky",
    "size",
    "lift",
    "leaves",
];

fn shelf_of(field: &Field) -> usize {
    match field.what {
        What::Point | What::Angle => 1,
        What::Skin | What::Colour => 2,
        _ if matches!(
            field.key,
            "light"
                | "power"
                | "lamp"
                | "flare"
                | "glow"
                | "glow_power"
                | "glow_radius"
                | "lighting"
                | "cone"
        ) =>
        {
            2
        }
        _ if SIZED.contains(&field.key) => 1,
        _ => 0,
    }
}

fn kind_of(
    sheet: &mut Sheet,
    label: &str,
    mates: &[&'static Kind],
    now: Option<&str>,
    plan: &Value,
    desk: &mut Desk,
) -> Option<&'static Kind> {
    let line = sheet.row(label, 1, false);
    let style = Style {
        bare: true,
        hint: "mixed",
        ..Style::default()
    };
    let name = format!("values.{}", slug(label));
    let list = mates.first().map_or("", |k| k.list);
    let shown = now.map(|n| kinds::kind_words(list, n));
    let game = desk.game.is_some();
    let mut line = line;
    if let Some(k) = mates.iter().find(|k| Some(k.kind) == now) {
        let square = line.left(line.h).shrink(1.);
        if let Some(image) = desk.models.preview(k) {
            sheet.ui.model(image, square);
        } else if !shelf::icon(k).is_empty() {
            sheet.ui.paint.icon_in(shelf::icon(k), square, 255);
        }
    }
    let rows = || {
        let there = plan.get(list).and_then(Value::as_array);
        let there: HashSet<&str> = there
            .into_iter()
            .flatten()
            .map(|r| rows::word(r, "kind"))
            .collect();
        let family = |k: &Kind| match there.contains(k.kind) {
            true => "In this map",
            false => kinds::family(k),
        };
        let mut heads = vec!["In this map"];
        for head in mates.iter().map(|k| kinds::family(k)) {
            if !heads.contains(&head) {
                heads.push(head);
            }
        }
        let mut out = vec![];
        for head in heads {
            let own = mates.iter().enumerate().filter(|m| family(m.1) == head);
            let mut own = own.peekable();
            if own.peek().is_some() {
                out.push(Row::head(if head.is_empty() { "Others" } else { head }));
            }
            out.extend(own.map(|(i, k)| Row {
                mark: now == Some(k.kind),
                says: k.says,
                icon: shelf::icon(k),
                pictured: game && shelf::is_pictured(k),
                ..Row::new(k.name, i)
            }));
        }
        out
    };
    let pick = sheet
        .ui
        .drop_rows(&name, line, shown.as_deref(), rows, &style);
    for tag in sheet.ui.popup_wants(&name) {
        let image = mates.get(tag).and_then(|k| desk.models.preview(k));
        if let Some(image) = image {
            sheet.ui.popup_picture(tag, image.clone());
            sheet.ui.again();
        }
    }
    let kind = mates.get(pick?).copied()?;
    (now != Some(kind.kind)).then_some(kind)
}

pub fn choice(
    sheet: &mut Sheet,
    label: &str,
    items: &[&str],
    chosen: Option<usize>,
    usual: bool,
    changed: bool,
    hint: &str,
) -> Option<usize> {
    let line = sheet.row(label, 1, changed);
    let style = Style {
        bare: true,
        dim: usual,
        changed,
        hint,
        ..Style::default()
    };
    let name = format!("values.{}", slug(label));
    sheet.ui.drop_list(&name, line, items, chosen, &style)
}

pub fn skin(
    sheet: &mut Sheet,
    label: &str,
    now: Option<&str>,
    usual: &str,
    own: bool,
    used: &[String],
    desk: &mut Desk,
) -> Option<Option<String>> {
    let look = sheet.look();
    let line = sheet.row(label, 1, own);
    let name = format!("values.{}", slug(label));
    let shown = now.filter(|n| !n.is_empty()).unwrap_or(usual);
    let words = if shown.is_empty() { "default" } else { shown };
    if let Some(new) = browser::picked(desk, &name) {
        sheet.ui.again();
        return Some(Some(new));
    }
    let touch = sheet.ui.touch(&name, line);
    let tint = if own { look.ink } else { look.dim };
    let room = area(line.x + 4.0, line.y + 1.0, line.w - 42.0, 16.0);
    sheet.ui.say_in(room, words, tint);
    let box_ = area(line.x + line.w - 34.0, line.y + 1.0, 17.0, 17.0);
    if !shown.is_empty() && shown != "mixed" {
        browser::picture(sheet.ui, desk, shown, box_);
        if look.dark && !look.is_classic() {
            sheet.ui.paint.frame(box_, look.off);
        }
    }
    sheet
        .ui
        .arrow_down(line.x + line.w - 13.0, line.y + 7.0, look.edge);
    if touch.over && look.is_classic() {
        sheet.ui.paint.frame(line, look.on_line);
    }
    let hand = desk.column.texture.clone();
    let offers: Vec<&String> = used.iter().filter(|u| **u != shown).collect();
    if touch.press == Some(Button::Left) {
        let title = if usual.is_empty() {
            "Default".to_owned()
        } else {
            format!("Default, {usual}")
        };
        let mut rows = vec![Row {
            mark: !own,
            ..Row::new(&title, 0)
        }];
        if !hand.is_empty() {
            rows.push(Row::new(&format!("The one in hand, {hand}"), 1));
        }
        if desk.page == crate::desk::Page::Map {
            rows.push(Row::new("Browse...", 2));
        }
        if !offers.is_empty() {
            rows.push(Row::bar());
        }
        rows.extend(
            offers
                .iter()
                .enumerate()
                .map(|(i, name)| Row::new(name, i + 3)),
        );
        for row in &mut rows {
            row.pictured = !row.bar
                && match row.tag {
                    0 => !usual.is_empty(),
                    2 => false,
                    _ => true,
                };
        }
        sheet.ui.open_popup(&name, line, rows, 0);
    }
    for tag in sheet.ui.popup_wants(&name) {
        let skin = match tag {
            0 => usual,
            1 => hand.as_str(),
            i => offers.get(i.saturating_sub(3)).map_or("", |s| s.as_str()),
        };
        if let Some(tile) = desk.skins.tile(skin) {
            sheet.ui.popup_picture(tag, tile.clone());
            sheet.ui.again();
        }
    }
    match sheet.ui.picked(&name)? {
        0 => Some(None),
        1 => Some(Some(hand)),
        2 => {
            browser::pick(desk, &name);
            None
        }
        i => offers.get(i - 3).map(|name| Some((*name).clone())),
    }
}

impl Values {
    fn inside(&mut self, desk: &Desk, place: Place) {
        let made = (
            desk.doc.version(),
            desk.doc.picks(),
            desk.live.shape.stamp(),
        );
        if self.made == made {
            return;
        }
        self.made = made;
        self.inside = Inside::default();
        let plan = desk.doc.plan();
        let Some(row) = rows::row(plan, &place) else {
            return;
        };
        let name = rows::word(row, "name");
        for way in rows::places(plan) {
            let Some(row) = rows::row(plan, &way) else {
                continue;
            };
            let ends = [rows::word(row, "from"), rows::word(row, "to")];
            if !matches!(way.list, "doors" | "windows" | "corridors") || !ends.contains(&name) {
                continue;
            }
            let other = if ends[0] == name { ends[1] } else { ends[0] };
            let title = desk.title(&way);
            let (words, more) = if kinds::given_name(&way, row).is_some() {
                (title, other.into())
            } else {
                let kind = title.split_once(" to ").map_or(title.as_str(), |s| s.0);
                (format!("{kind} to {other}"), String::new())
            };
            self.inside.ways.push(Line {
                tint: wire::tint(crate::plan::class(&way, row)),
                words,
                more,
                place: way,
            });
        }
        let shape = &desk.live.shape;
        let Some(here) = shape.body(&place) else {
            return;
        };
        let things = shape.bodies.iter().filter(|b| {
            let at = b.middle();
            !matches!(b.class, Class::Room | Class::Block | Class::Light)
                && !matches!(b.place.list, "doors" | "windows" | "corridors")
                && (0..3).all(|i| at[i] >= here.min[i] && at[i] <= here.max[i])
        });
        for body in things {
            if let Some(place) = desk.now(body.place) {
                self.inside.things.push(Line {
                    tint: wire::tint(body.class),
                    words: desk.title(&place),
                    more: String::new(),
                    place,
                });
            }
        }
        self.inside
            .things
            .sort_by_key(|l| (l.tint != view::ENEMY, l.tint));
    }

    fn counts(&mut self, desk: &Desk) {
        let kept = desk.doc.version();
        if self.used.0 != kept && !desk.doc.is_sketch() {
            self.used = (kept, used(desk.doc.plan()));
        }
    }

    fn selected(&mut self, ui: &mut Ui, room: Area, desk: &mut Desk) -> f32 {
        self.counts(desk);
        let mut page = Page::new(&self.used.1, desk);
        let all = page.all.clone();
        let fresh = desk.column.fresh.is_some();
        let look = ui.look();
        let mut sheet = Sheet::new(ui, "values", room);
        let classic = look.is_classic();
        if !classic {
            sheet.section("General", false);
        }
        if all.len() == 1 {
            page.name(&mut sheet, desk);
            if !classic
                && matches!(all[0].list, "props" | "actors" | "lights" | "movers")
                && let Some(row) = page.rows(desk).first()
            {
                let kind = rows::word(row, "kind");
                let named = kinds::given_name(&all[0], row).is_some()
                    || !rows::word(row, "name").is_empty()
                    || !rows::word(&row["set"], "wname").is_empty();
                let fixed = match all[0].list {
                    "props" => true,
                    "lights" => !named,
                    "actors" => {
                        !named
                            && rows::word(row, "link").is_empty()
                            && !nxmap::objects::native_body(kind)
                            && !kind.starts_with("beast_")
                            && row["cone"].as_f64().unwrap_or(0.) == 0.
                            && match rows::word(row, "lighting") {
                                "fixed" => true,
                                "moving" => false,
                                _ => nxmap::objects::fixed_kind(kind),
                            }
                    }
                    _ => false,
                };
                let mode = rows::word(row, "glow");
                let automatic = mode != "on"
                    && all[0].list != "lights"
                    && row["glow_color"].is_null()
                    && row["set"]["glow"].is_null()
                    && nxmap::objects::infer(kind).is_none()
                    && nxmap::objects::infer(rows::word(row, "texture")).is_none();
                let text = if mode == "off" || row["glow_power"].as_f64() == Some(0.) {
                    if fixed { "Baked, glow off" } else { "Glow off" }
                } else if !matches!(
                    page.plan["lighting"].as_str(),
                    Some("old" | "normal" | "high")
                ) {
                    "Use Old style, Normal or High"
                } else if automatic {
                    if fixed {
                        "Baked with the room"
                    } else {
                        "Takes light from the room"
                    }
                } else if fixed {
                    "Baked with the room"
                } else if all[0].list == "lights" {
                    "Switch in Rules"
                } else {
                    "Light follows this object"
                };
                sheet.says(
                    "Lighting",
                    &[(text, look.ink)],
                    "Name a lamp to switch it in Rules. Moving lights stay out of the bake.",
                    "",
                    false,
                );
            }
            if !fresh && !desk.sample && !sheet.is_shut() {
                super::script::rules::properties(&mut sheet, room, desk, all[0]);
            }
        } else if classic {
            let words = format!("{} things", all.len());
            sheet.says("Selected", &[(&words, look.ink)], "", "", false);
        }
        let fields = match &desk.column.fresh {
            Some((place, row)) => fields::of(place, row),
            None => fields::shared(&page.plan, &all),
        };
        let own = |shelf: usize| fields.iter().filter(move |f| shelf_of(f) == shelf);
        if classic {
            page.frame(&mut sheet, desk);
            for field in &fields {
                page.field(&mut sheet, *field, desk);
            }
            page.rim(&mut sheet, &mut self.square, desk);
        } else {
            for field in own(0) {
                page.field(&mut sheet, *field, desk);
            }
            if page.boxes(desk).is_some() || own(1).count() > 0 {
                sheet.section("Place and size", false);
                page.frame(&mut sheet, desk);
                for field in own(1) {
                    page.field(&mut sheet, *field, desk);
                }
                page.rim(&mut sheet, &mut self.square, desk);
            }
            if own(2).count() > 0 {
                sheet.section("Texture and light", false);
                for field in own(2) {
                    page.field(&mut sheet, *field, desk);
                }
            }
            if page.goes(desk) {
                sheet.section("The way it goes", false);
                page.axes = false;
            }
        }
        page.path(&mut sheet, desk);
        page.others(&mut sheet, &fields, desk);
        let mut y = sheet.ends();
        if all.len() > 1 {
            let few = page.few(desk);
            let mut sheet = Sheet::new(ui, "values", area(room.x, y, room.w, room.h));
            let title = match all.len() - few.len() {
                0 => "Things".to_owned(),
                more => format!("Things, and {more} more"),
            };
            sheet.section(&title, false);
            let shut = sheet.is_shut();
            y = sheet.ends();
            let few = if shut { vec![] } else { few };
            if let Some((place, _)) = lines_of(ui, room, &mut y, "Things", &few) {
                desk.doc.choose(&[place]);
                ui.again();
            }
        }
        if let [one] = all.as_slice()
            && !fresh
        {
            self.ties.show(ui, room, &mut y, *one, desk);
        }
        if let [one] = all.as_slice()
            && one.list == "rooms"
            && !fresh
        {
            self.holds(ui, room, &mut y, *one, desk);
        }
        y - room.y
    }

    fn holds(&mut self, ui: &mut Ui, room: Area, y: &mut f32, place: Place, desk: &mut Desk) {
        self.inside(desk, place);
        let mut pick = None;
        for (title, lines) in [
            ("Doors", &self.inside.ways),
            ("Things", &self.inside.things),
        ] {
            if lines.is_empty() {
                continue;
            }
            let mut sheet = Sheet::new(ui, "values", area(room.x, *y, room.w, room.h));
            sheet.section(title, false);
            let shut = sheet.is_shut();
            *y = sheet.ends();
            if !shut {
                pick = lines_of(ui, room, y, title, lines).or(pick);
            }
        }
        if let Some((place, twice)) = pick {
            desk.doc.choose(&[place]);
            if twice {
                crate::view::go(desk, &[place]);
            }
            ui.again();
        }
    }
}

fn lines_of(
    ui: &mut Ui,
    room: Area,
    y: &mut f32,
    title: &str,
    lines: &[Line],
) -> Option<(Place, bool)> {
    let (i, twice) = line_of(ui, room, y, title, lines)?;
    Some((lines[i].place, twice))
}

pub fn line_of(
    ui: &mut Ui,
    room: Area,
    y: &mut f32,
    title: &str,
    lines: &[Line],
) -> Option<(usize, bool)> {
    let look = ui.look();
    let mut out = None;
    if look.is_classic() {
        *y += 2.0;
    }
    for (i, line) in lines.iter().enumerate() {
        let box_ = area(room.x, *y, room.w, 17.0);
        *y += 17.0;
        if !look.is_classic() {
            ui.paint.fill(box_, look.field);
        }
        let touch = ui.touch(&format!("values.{}.{i}", slug(title)), box_);
        if touch.over {
            ui.paint.fill(box_, look.changed);
        }
        ui.paint
            .fill(area(box_.x + 9.0, box_.y + 5.0, 8.0, 8.0), line.tint);
        ui.paint
            .frame(area(box_.x + 9.0, box_.y + 5.0, 8.0, 8.0), look.edge);
        let more = ui.wide(&line.more).min(80.0);
        let room = area(box_.x + 23.0, box_.y, box_.w - 34.0 - more, 16.0);
        ui.say_in(room, &line.words, look.ink);
        let at = area(box_.x + box_.w - 8.0 - more, box_.y, more + 1.0, 16.0);
        ui.say_in(at, &line.more, look.dim);
        if touch.click {
            out = Some((i, touch.twice));
        }
    }
    out
}

impl Part for Values {
    fn tick(&mut self, _: &mut Ui, desk: &mut Desk, _: &mut Files) {
        stock::tick(desk);
        self.ties.tick(desk);
    }

    fn order(&mut self, id: Do, _: &mut Ui, desk: &mut Desk, _: &mut Files) -> bool {
        if id == Do::MoreConnect {
            desk.tool = Tool::Connect;
            return true;
        }
        false
    }

    fn show(&mut self, ui: &mut Ui, area_: Area, page: usize, desk: &mut Desk) {
        desk.column.used = 26.0;
        if desk.sample {
            desk.column.used = sample::values(ui, area_, page, desk);
            return;
        }
        let filled = !desk.doc.chosen().is_empty() || desk.column.fresh.is_some();
        if page == 0 && !filled && !desk.doc.chosen_sides().is_empty() {
            self.counts(desk);
            desk.column.used = self.sides.show(ui, area_, &self.used.1, desk);
            return;
        }
        if page == 0 && desk.facts.map && filled {
            desk.column.used = self.selected(ui, area_, desk);
            return;
        }
        if let Some(file) = desk.doc.map().filter(|_| page == 1).map(str::to_owned) {
            desk.column.used = map_sheet::show(ui, "values", area_, desk, &file);
            return;
        }
        let words = if desk.facts.map {
            "Nothing is selected."
        } else {
            "No map is open."
        };
        let tint = ui.look().dim;
        ui.say([area_.x + 8.0, area_.y + 6.0], words, tint);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::doc::starts;

    #[test]
    fn a_thing_named_in_hand_can_be_built() {
        let mut plan = serde_json::from_str(starts::ALL[1].plan).unwrap();
        for list in ["pillars", "blocks", "rooms"] {
            let row = json!({"min": [900, 0, 900], "max": [1300, 256, 1300]});
            let row = named(&plan, list, &row, "Post");
            assert_eq!(row.get("name").is_some(), list == "rooms", "{row}");
            let place = rows::add(&mut plan, list, row.clone()).unwrap();
            assert_eq!(kinds::given_name(&place, &row), Some("Post"));
        }
        let faults = nxmap::inspect(&plan, &[]);
        assert!(faults.iter().all(|f| f.key != "name"), "{faults:?}");
    }
}
