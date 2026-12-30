use super::{Part, sample};
use crate::desk::{Desk, Pane, Tool};
use crate::files::Files;
use crate::look::Theme;
use crate::paint::{Area, area};
use crate::plan::kinds::KINDS;
use crate::plan::mend::{self, Mend};
use crate::plan::{Place, rows, size};
use crate::tools::{connect, thing};
use crate::ui::{List, Side, Ui};
use crate::view;
use nxmap::{Problem, Weight};
use serde_json::Value;
use std::cell::Cell;

#[derive(Default)]
pub struct Shared {
    pub about: String,
    pub at: Option<Place>,
    pub silent: usize,
    pub cause: Option<(Place, bool)>,
}

struct Row {
    bad: bool,
    room: String,
    title: String,
    words: String,
    mend: Option<Mend>,
    goal: Goal,
}

#[derive(Clone)]
enum Goal {
    Fault(usize),
    Script(String, usize),
    Thing(Place, u64),
    Lighting,
}

#[derive(Default)]
pub struct Checks {
    rows: Vec<Row>,
    made: (u64, usize, bool, usize, u64, bool, u64),
    time: String,
    scripts: Vec<(String, usize, String, bool)>,
    row: usize,
}

fn room_of(desk: &Desk, problem: &Problem) -> String {
    let own = || Some(desk.live.shape.body(&problem.place?)?.middle());
    let at = problem.at.map(|p| p.map(f64::from)).or_else(own);
    at.map_or(String::new(), |at| room_name(desk, at))
}

pub fn room_name(desk: &Desk, at: [f64; 3]) -> String {
    let room = view::room_at(&desk.live.shape, at);
    room.map(|b| desk.title(&b.place)).unwrap_or_default()
}

fn fault(desk: &Desk, at: usize) -> Option<Problem> {
    let mut problem = desk.live.faults.get(at)?.clone();
    if let Some(place) = problem.place.filter(|p| *p != Place::PLAN) {
        let whole = Place {
            part: None,
            ..place
        };
        let now = desk.doc.now(whole, desk.live.checked())?;
        problem.place = Some(Place {
            part: place.part,
            ..now
        });
    }
    Some(problem)
}

fn row_of(desk: &Desk, at: usize, problem: &Problem) -> Row {
    let place = problem.place.filter(|p| *p != Place::PLAN);
    Row {
        bad: problem.weight == Weight::Error,
        room: room_of(desk, problem),
        title: place.map_or("Map".into(), |p| desk.title(&p)),
        words: mend::words(problem),
        mend: mend::of(desk.doc.kept(), problem),
        goal: Goal::Fault(at),
    }
}

fn mends(desk: &mut Desk, at: usize, mend: Mend) {
    let Some(problem) = fault(desk, at) else {
        return;
    };
    match mend {
        Mend::Repair(what) => {
            let told = connect::told(desk);
            let title = problem.place.map(|p| desk.title(&p));
            let words = format!("Repair {}", title.as_deref().unwrap_or("map"));
            desk.doc
                .change(&words, |plan| mend::repair(plan, &problem, &told));
            desk.say(&format!("Repaired. {what}."));
        }
        Mend::Put(list, kind) => {
            let at = KINDS.iter().position(|k| k.list == list && k.kind == kind);
            if let Some(at) = at {
                desk.tool = Tool::Thing;
                thing::take(desk, at);
            }
        }
        Mend::Connect => {
            go_there(desk, at);
            desk.checks.cause = problem
                .place
                .map(|p| (p, problem.code == "enemy-unreached"));
            desk.tool = Tool::Connect;
        }
    }
}

fn in_script((file, line, words, bad): &(String, usize, String, bool)) -> Row {
    let name = file.rsplit('/').next().unwrap_or(file);
    Row {
        bad: *bad,
        room: "Script".into(),
        title: format!("{name}, {line}"),
        words: words.clone(),
        mend: None,
        goal: Goal::Script(file.clone(), *line),
    }
}

fn silent(desk: &Desk, (place, words): (Place, String)) -> Row {
    let body = desk.live.shape.body(&place);
    Row {
        bad: false,
        room: body.map_or(String::new(), |b| room_name(desk, b.middle())),
        title: desk.title(&place),
        words,
        mend: None,
        goal: Goal::Thing(place, desk.doc.version()),
    }
}

fn shape_goal(desk: &Desk, place: Place) -> Goal {
    Goal::Thing(place, desk.live.shape.version)
}

fn named(desk: &Desk, goal: &Goal) -> Option<Place> {
    let place = match goal {
        Goal::Fault(at) => fault(desk, *at)?.place?,
        Goal::Thing(place, version) => desk.doc.now(*place, *version)?,
        Goal::Script(..) | Goal::Lighting => return None,
    };
    let whole = Place {
        part: None,
        ..place
    };
    (whole != Place::PLAN && desk.doc.row(&whole).is_some()).then_some(whole)
}

fn goes(desk: &mut Desk, goal: &Goal) {
    desk.page = crate::desk::Page::Map;
    match goal {
        Goal::Fault(at) => go_there(desk, *at),
        Goal::Script(file, line) => desk.script.go = Some((file.clone(), *line)),
        Goal::Lighting => {}
        Goal::Thing(..) => {
            if let Some(place) = named(desk, goal) {
                desk.doc.choose(&[place]);
                view::go(desk, &[place]);
            }
        }
    }
}

pub fn missing_doors(plan: &Value, found: &mut Vec<Problem>) {
    if !found
        .iter()
        .any(|p| p.place.is_some_and(|p| p.list == "rooms"))
    {
        return;
    }
    let rooms = plan["rooms"].as_array().into_iter().flatten();
    let names: std::collections::HashMap<_, _> = rooms
        .enumerate()
        .map(|(i, r)| (rows::word(r, "name"), Place::row("rooms", i)))
        .collect();
    let broken: std::collections::HashSet<_> = found
        .iter()
        .filter(|p| p.weight == Weight::Error)
        .filter_map(|p| p.place)
        .collect();
    for (i, door) in plan["doors"].as_array().into_iter().flatten().enumerate() {
        let place = Place::row("doors", i);
        if broken.contains(&place) {
            continue;
        }
        for key in ["from", "to"] {
            let name = rows::word(door, key);
            let message = match names.get(name) {
                None => format!("There is no room called {name}."),
                Some(p) if broken.contains(p) => {
                    format!("Fix the room {name} before fitting this door.")
                }
                _ => continue,
            };
            found.push(Problem {
                weight: Weight::Error,
                code: "door-room",
                place: Some(place),
                message,
                key: key.into(),
                at: None,
            });
            break;
        }
    }
}

pub fn door_limits(plan: &Value, place: Place) -> Option<view::Limits> {
    let door = rows::row(plan, &place)?;
    let room = |key| size::limits("rooms", rows::room(plan, rows::word(door, key))?);
    let (a, b) = (room("from")?, room("to")?);
    let (side, across) = rows::opening(plan, &place)?;
    let axis = 2 - side;
    let mut min = a.0;
    let mut max = a.1;
    let half = size::value(door, "width", 256.0) / 2.0;
    min[side] = across - half;
    max[side] = across + half;
    min[axis] = a.1[axis].min(b.1[axis]);
    max[axis] = a.0[axis].max(b.0[axis]);
    min[1] = a.0[1].max(b.0[1]);
    max[1] = min[1] + size::value(door, "height", 256.0);
    (0..3)
        .all(|i| min[i] < max[i] && min[i].abs().max(max[i].abs()) <= 1e6)
        .then_some((min, max))
}

fn face_door(desk: &mut Desk, place: Place) {
    let Some((min, max)) = door_limits(desk.doc.kept(), place) else {
        return;
    };
    let Some((side, _)) = rows::opening(desk.doc.kept(), &place) else {
        return;
    };
    let axis = 2 - side;
    let middle = size::middle((min, max));
    let mut best = 0.0;
    let shape = &desk.live.shape;
    for sign in [-1.0, 1.0] {
        let mut from = middle;
        from[axis] = if sign < 0.0 {
            min[axis] - 2.0
        } else {
            max[axis] + 2.0
        };
        if view::room_at(shape, from).is_none() {
            continue;
        }
        let mut back = [0.0; 3];
        back[axis] = sign;
        let far = view::pick::free(shape, &[place], from, back);
        let want = (max[1] - min[1]).max(max[side] - min[side]) * 1.8;
        let far = (far - 24.0).min(want);
        if far > best {
            best = far;
            desk.space.at = from;
            desk.space.at[axis] += sign * far;
            desk.space.yaw = (-back[0]).atan2(back[2]).to_degrees().rem_euclid(360.0);
            desk.space.pitch = 0.0;
        }
    }
}

fn go_there(desk: &mut Desk, at: usize) {
    if let Some(place) = named(desk, &Goal::Fault(at)) {
        desk.doc.choose(&[place]);
        if view::go(desk, &[place]) {
            if place.list == "doors" {
                face_door(desk, place);
            }
            return;
        }
    }
    let spot = fault(desk, at).and_then(|p| p.at);
    if let Some(spot) = spot {
        view::go_to(desk, spot.map(f64::from));
    }
}

fn heads(ui: &mut Ui, row: Area) {
    let Some(skin) = ui.skin() else {
        return;
    };
    let mut rest = row;
    for (words, wide) in [
        ("", 30.0),
        ("Where", 104.0),
        ("What", 130.0),
        ("Problem", row.w),
    ] {
        let cell = rest.left(wide.min(rest.w));
        ui.slab(cell, &skin.heading);
        let line = area(cell.x + 6.0, cell.y + 1.0, cell.w - 8.0, 16.0);
        ui.say_in(line, words, skin.heading.ink);
    }
}

pub fn waits(desk: &Desk) -> bool {
    let draws = desk.doc.is_sketch() && desk.theme != Theme::Classic;
    !desk.live.is_checked(&desk.doc) && !draws
}

impl Part for Checks {
    fn tick(&mut self, _: &mut Ui, desk: &mut Desk, _: &mut Files) {
        if desk.sample {
            return;
        }
        let hint = desk.doc.map().is_some()
            && desk.live.is_checked(&desk.doc)
            && desk.light.bright_floor(desk.doc.version());
        let made = (
            desk.live.checked(),
            desk.live.faults.len(),
            hint,
            desk.models.missing.len(),
            desk.skins.version,
            desk.sky.missing.is_some(),
            desk.live.shape.stamp(),
        );
        let ready = made.1 == 0 || desk.live.is_fresh(&desk.doc);
        if ready && (self.made != made || self.scripts != desk.script.faults) {
            if self.made.0 != made.0 {
                self.time = crate::window::clock();
            }
            self.made = made;
            self.scripts.clone_from(&desk.script.faults);
            let told = connect::told(desk);
            let mut silent = mend::silent(desk.doc.kept(), &told);
            silent.retain(|(place, _)| {
                !desk
                    .live
                    .faults
                    .iter()
                    .any(|p| p.code == "enemy-skill" && p.place == Some(*place))
            });
            desk.checks.silent = silent.len();
            let own = desk.live.faults.iter().enumerate();
            let own = own.map(|(i, p)| row_of(desk, i, p));
            let more = silent.into_iter().map(|s| self::silent(desk, s));
            let scripts = self.scripts.iter().map(in_script);
            self.rows = own.chain(more).chain(scripts).collect();
            let mut reported = std::collections::BTreeSet::new();
            let files = &desk.skins.library.files;
            for why in &files.issues {
                self.rows.push(Row {
                    bad: true,
                    room: "Mod".into(),
                    title: "Files".into(),
                    words: why.clone(),
                    mend: None,
                    goal: shape_goal(desk, Place::PLAN),
                });
            }
            let game = desk.game.iter().map(|p| p.display().to_string());
            let dirs = files
                .folders
                .iter()
                .map(|p| p.display().to_string())
                .chain(game)
                .collect::<Vec<_>>()
                .join(", ");
            for zone in &desk.live.shape.geometry.things {
                if let Some(place) = zone.place
                    && let Some(why) = desk.models.missing.get(&zone.kind)
                    && reported.insert(why)
                {
                    self.rows.push(Row {
                        bad: false,
                        room: "Model".into(),
                        title: desk.title(&place),
                        words: format!("Missing or unreadable {why}. Looked in {dirs}."),
                        mend: None,
                        goal: shape_goal(desk, place),
                    });
                }
            }
            if desk.game.is_some() {
                let sky = desk.sky.missing.as_deref().map(|name| ("Sky", name));
                let liquids = desk
                    .skins
                    .missing_liquids()
                    .map(|name| ("Liquid", name.trim_start_matches("liquid:")));
                for (kind, name) in sky.into_iter().chain(liquids) {
                    self.rows.push(Row {
                        bad: false,
                        room: kind.into(),
                        title: name.into(),
                        words: format!(
                            "Cannot load {name}. Quarry will try again. Looked in {dirs}."
                        ),
                        mend: None,
                        goal: shape_goal(desk, Place::PLAN),
                    });
                }
            }
            let geometry = &desk.live.shape.geometry;
            let faces = geometry.faces.iter().map(|f| (&f.texture, Some(f.place)));
            let movers = geometry.movers.iter().map(|m| (&m.zone.skin, m.zone.place));
            for (name, place) in faces.chain(movers) {
                if !desk.skins.is_missing(name) || !reported.insert(name) || desk.game.is_none() {
                    continue;
                }
                let about = format!("{name}.png");
                if let Some(row) = self.rows.iter_mut().find(|r| {
                    matches!(r.goal, Goal::Fault(i) if desk.live.faults[i].code == "texture")
                        && r.words.split_whitespace().any(|word| word == about)
                }) {
                    row.words = format!(
                        "Missing or unreadable {about}. Quarry will try again. Looked in {dirs}."
                    );
                } else {
                    self.rows.push(Row {
                        bad: false,
                        room: "Texture".into(),
                        title: name.clone(),
                        words: format!("Missing or unreadable {about}. Quarry will try again. Looked in {dirs}."),
                        mend: None,
                        goal: shape_goal(desk,place.unwrap_or(Place::PLAN)),
                    });
                }
            }
            if hint {
                self.rows.push(Row {
                    bad: false,
                    room: "Hint".into(),
                    title: "Lighting".into(),
                    words: "Almost nothing in this map is dark. Try a shorter lamp reach.".into(),
                    mend: None,
                    goal: Goal::Lighting,
                });
            }
            self.row = self.row.min(self.rows.len().saturating_sub(1));
        }
        desk.checks.about = match (desk.facts.map, desk.live.is_checked(&desk.doc)) {
            (false, _) => String::new(),
            (true, true) => format!("{}, checked {}", desk.facts.map_title, self.time),
            (true, false) => format!("{}, checking", desk.facts.map_title),
        };
        let open = desk.is_shown(Pane::Problems);
        let row = self.rows.get(self.row).filter(|_| open);
        desk.checks.at = row.and_then(|row| named(desk, &row.goal));
    }

    fn show(&mut self, ui: &mut Ui, mut area_: Area, _: usize, desk: &mut Desk) {
        let look = ui.look();
        ui.paint.fill(area_, look.field);
        if desk.sample {
            sample::checks(ui, area_, 0, desk);
            return;
        }
        if self.rows.is_empty() {
            let words = if !desk.facts.map {
                "No map is open."
            } else if waits(desk) {
                "Checking"
            } else {
                "Nothing is wrong with this map."
            };
            ui.say([area_.x + 10.0, area_.y + 5.0], words, look.dim);
            return;
        }
        let goal = &self.rows[self.row].goal;
        let place = named(desk, goal);
        let has_button = can_go(desk, goal);
        let chosen = place.map_or(desk.doc.chosen().is_empty(), |p| desk.doc.is_chosen(&p));
        let [mut high, mut down, mut button_high] =
            [(area_.h / 3.0).floor().clamp(22.0, 25.0), 4.0, 20.0];
        if look.skin.is_some() {
            [high, down, button_high] = [20.0, 2.0, 17.0];
            heads(ui, area_.top(19.0));
        }
        let list = List {
            high,
            count: self.rows.len(),
            chosen: chosen.then_some(self.row),
            lined: true,
        };
        let mut go = None;
        let (rows, here) = (&self.rows, self.row);
        let edges = Cell::new([f32::MAX; 2]);
        let pick = ui.list("checks", area_, &list, |ui, i, line, _| {
            let (row, on) = (&rows[i], i == here);
            let y = line.y + down;
            let hint = matches!(row.goal, Goal::Lighting);
            if hint {
                ui.paint.icon("tool.light", line.x + 4.0, line.y, 255);
            } else {
                let icon = if row.bad { "err" } else { "warn" };
                ui.paint.icon(icon, line.x + 10.0, y, 255);
            }
            ui.say_in(area(line.x + 36.0, y, 98.0, 16.0), &row.room, look.ink);
            let start = if hint && line.w < 760.0 {
                110.0
            } else {
                ui.say_in(area(line.x + 140.0, y, 124.0, 16.0), &row.title, look.ink);
                270.0
            };
            let more = if row.mend.is_some() { 82.0 } else { 0.0 };
            let jump = if has_button { 82.0 } else { 0.0 };
            let wide = line.w - start - if on { 10.0 + jump + more } else { 6.0 };
            let text = area(line.x + start, y, wide, 16.0);
            ui.say_in(text, &row.words, look.ink);
            if ui.whole(&row.words) > wide {
                ui.hint(
                    &format!("checks.words.{i}"),
                    text,
                    &row.words,
                    "",
                    Side::Below,
                );
            }
            if !on {
                return;
            }
            let button = area(line.x + line.w - 86.0, line.y + 1.0, 76.0, button_high);
            if has_button {
                if hint {
                    ui.button("checks.dismiss", button, "Dismiss", true);
                } else {
                    ui.button("checks.go", button, "Go there", true);
                }
                edges.set([button.x - area_.x; 2]);
            }
            if let Some(mend) = row.mend {
                let button = area(button.x - jump, button.y, 76.0, button_high);
                edges.set([button.x - area_.x, edges.get()[1]]);
                ui.button("checks.mend", button, mend.button(), true);
                ui.hint("checks.mend", button, mend.hint(), "", Side::Below);
            }
        });
        if let Some(pick) = pick {
            let same = pick.row == self.row;
            let x = pick.x.filter(|_| same).unwrap_or(-1.0);
            let [first, last] = edges.get();
            let button = x >= last;
            let mend = self.rows[pick.row].mend;
            let second = same && x >= first && !button;
            self.row = pick.row;
            if matches!(self.rows[pick.row].goal, Goal::Lighting) {
                if button {
                    desk.doc.change("Dismiss lighting hint", |plan| {
                        rows::set_note(plan, "hide_bright_floor", Some(true.into()));
                    });
                }
                ui.again();
                return;
            }
            let place = named(desk, &self.rows[pick.row].goal);
            desk.doc.choose(place.as_slice());
            if let Some(mend) = mend.filter(|_| second) {
                mends(desk, pick.row, mend);
            } else if pick.twice || button {
                go = Some(pick.row);
            }
            ui.again();
        }
        if let Some(at) = go {
            let goal = self.rows[at].goal.clone();
            goes(desk, &goal);
            ui.again();
        }
    }
}

fn can_go(desk: &Desk, goal: &Goal) -> bool {
    let known = match goal {
        Goal::Script(..) | Goal::Lighting => true,
        Goal::Fault(at) => desk.live.faults.get(*at).is_some_and(|p| p.at.is_some()),
        Goal::Thing(..) => false,
    };
    known || named(desk, goal).is_some_and(|p| desk.live.shape.body(&p).is_some())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::live;
    use serde_json::json;

    #[test]
    fn a_new_shape_can_move_a_missing_model_before_checks_finish() {
        let mut desk = Desk {
            doc: crate::doc::Doc::shown(
                "Models",
                r#"{"actors":[{"kind":"lamp"},{"kind":"console"},{"kind":"vending"}]}"#,
            ),
            ..Desk::default()
        };
        desk.doc.change("Remove first", |p| {
            p["actors"].as_array_mut().unwrap().remove(0);
        });
        desk.live.shape = live::Shape {
            version: desk.doc.version(),
            ..Default::default()
        }
        .into();
        let place = Place::row("actors", 1);
        assert_eq!(named(&desk, &shape_goal(&desk, place)), Some(place));
    }

    #[test]
    fn doors_are_still_listed_when_a_room_cannot_be_built() {
        let mut plan: Value =
            serde_json::from_str(include_str!("../../../examples/two_rooms/plan.json")).unwrap();
        plan["rooms"][0]["max"] = plan["rooms"][0]["min"].clone();
        plan["doors"]
            .as_array_mut()
            .unwrap()
            .push(json!({"from": "gone", "to": "vault"}));
        let found = live::faults(&plan, &Default::default(), &[]);
        for i in 0..2 {
            assert_eq!(
                found
                    .iter()
                    .filter(|p| p.place == Some(Place::row("doors", i)))
                    .count(),
                1
            );
        }
    }

    #[test]
    fn a_door_between_uneven_floors_has_an_outline() {
        let mut plan: Value =
            serde_json::from_str(include_str!("../../../examples/two_rooms/plan.json")).unwrap();
        plan["rooms"][0]["min"][1] = json!(64);
        let geometry = nxmap::geometry(&plan);
        let bodies = live::bodies(&plan, &geometry);
        let door = Place::row("doors", 0);
        let body = bodies.iter().find(|b| b.place == door).unwrap();
        assert!(!body.lines.is_empty());
        assert_eq!(body.middle(), [0.0, 192.0, -32.0]);
    }
}
