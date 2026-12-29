use super::Part;
use super::checks::room_name;
use crate::commands::Do;
use crate::desk::Desk;
use crate::files::Files;
use crate::keys;
use crate::look::Tint;
use crate::paint::{Area, area};
use crate::plan::kinds::{self, LEVELS};
use crate::plan::{Class, Place, class, links, rows};
use crate::ui::{Field, List, Ui};
use crate::view;
use crate::view::wire::tint;
use std::collections::BTreeSet;

const TAG: usize = 8;
const GROUPS: [(&str, Option<Class>); 9] = [
    ("Everything", None),
    ("Rooms", Some(Class::Room)),
    ("Blocks", Some(Class::Block)),
    ("Doors, switches", Some(Class::Door)),
    ("Enemies", Some(Class::Enemy)),
    ("Pick-ups", Some(Class::Item)),
    ("Boxes, sounds", Some(Class::Trigger)),
    ("Lights", Some(Class::Light)),
    ("Signal number", None),
];
const ROWS: usize = 4095;

struct Entry {
    place: Place,
    title: String,
    kind: String,
    room: String,
    class: Class,
    tint: Tint,
}

#[derive(Default)]
pub struct Find {
    words: String,
    group: usize,
    row: usize,
    made: Option<(u64, u64)>,
    all: Vec<Entry>,
    tag: Option<i64>,
    senders: BTreeSet<Place>,
    receivers: BTreeSet<Place>,
    visited: bool,
}

impl Find {
    fn read(&mut self, desk: &Desk) {
        let made = Some((desk.doc.version(), desk.live.shape.version));
        if self.made == made {
            return;
        }
        self.made = made;
        self.tag = None;
        let plan = desk.doc.plan();
        let entry = |place: Place| {
            let row = rows::row(plan, &place)?;
            if kinds::is_helper(row) {
                return None;
            }
            let class = class(&place, row);
            let body = desk.live.shape.body(&place);
            let kind = match place.list {
                "start" | "exit" => String::new(),
                list => {
                    let kind = rows::word(row, "kind");
                    let list = if kind.is_empty() {
                        list.strip_suffix('s').unwrap_or(list)
                    } else {
                        list
                    };
                    kinds::kind_words(list, if kind.is_empty() { list } else { kind })
                }
            };
            Some(Entry {
                place,
                title: desk.title(&place),
                kind,
                room: body.map_or(String::new(), |b| room_name(desk, b.middle())),
                class,
                tint: tint(class),
            })
        };
        self.all = rows::places(plan).into_iter().filter_map(entry).collect();
    }

    fn trace(&mut self, desk: &Desk) {
        let n = self.words.trim().parse::<i64>().ok().filter(|n| *n != 0);
        if self.tag != n || n.is_none() {
            self.tag = n;
            (self.senders, self.receivers) = n
                .map(|n| links::tagged(desk.doc.plan(), n))
                .unwrap_or_default();
        }
    }

    fn found(&self) -> Vec<&Entry> {
        if self.group == TAG {
            let senders = self.all.iter().filter(|e| self.senders.contains(&e.place));
            let others = self
                .all
                .iter()
                .filter(|e| self.receivers.contains(&e.place) && !self.senders.contains(&e.place));
            return senders.chain(others).collect();
        }
        let all = self.words.trim().to_lowercase();
        let words: Vec<&str> = all.split_whitespace().collect();
        let group = GROUPS.get(self.group).and_then(|g| g.1);
        let fits = |e: &&Entry| {
            let text = format!("{} {} {}", e.title, e.kind, e.room).to_lowercase();
            group.is_none_or(|g| g == e.class) && words.iter().all(|w| text.contains(w))
        };
        let rank = |e: &&Entry| {
            let title = e.title.to_lowercase();
            let has = |text: &str| words.iter().all(|w| text.contains(w));
            let ranks = [
                title == all,
                title.starts_with(&all),
                has(&title),
                has(&format!("{title} {}", e.kind.to_lowercase())),
            ];
            ranks.iter().position(|r| *r).unwrap_or(ranks.len())
        };
        let mut found: Vec<&Entry> = self.all.iter().filter(fits).collect();
        found.sort_by_cached_key(rank);
        found
    }

    fn page(&mut self, ui: &mut Ui, mut room: Area, desk: &mut Desk) -> bool {
        let look = ui.look();
        let mut top = room.top(20.0);
        let box_ = top.right(130.0);
        top.right(8.0);
        let names: Vec<&str> = GROUPS.iter().map(|g| g.0).collect();
        let style = Field::default();
        if let Some(pick) = ui.drop_list("find.group", box_, &names, Some(self.group), &style) {
            (self.group, self.row, self.visited) = (pick, 0, false);
            ui.focus("find.words");
        }
        let by_tag = self.group == TAG;
        let count = self.found().len();
        for (code, by) in [(keys::DOWN, 1), (keys::UP, -1)] {
            if ui.pressed_in("find.words", &[code]) {
                let next = self.row as i32 + by;
                self.row = next.clamp(0, count.max(1) as i32 - 1) as usize;
                ui.reveal("find.list", self.row as f32 * 19.0, 19.0, room.h - 40.0);
            }
        }
        let mut done = ui.pressed_in("find.words", &[keys::ENTER, keys::PAD_ENTER]);
        let style = Field {
            hint: if by_tag {
                "signal number"
            } else {
                "part of a name, a kind or a room"
            },
            icon: "look",
            live: true,
            ..Field::default()
        };
        if let Some(words) = ui.field("find.words", top, &self.words.clone(), &style) {
            (self.words, self.row, self.visited) = (words, 0, false);
            ui.reveal("find.list", 0.0, 19.0, room.h - 40.0);
        }
        if by_tag {
            self.trace(desk);
            let summary = room.top(22.0);
            let script = if self
                .tag
                .is_some_and(|n| desk.script.code.sent().contains(&n))
            {
                "   A script also sends this number."
            } else {
                ""
            };
            ui.say(
                [summary.x, summary.y + 5.0],
                &format!(
                    "{} send it     {} wait for it{script}",
                    self.senders.len(),
                    self.receivers.len()
                ),
                look.dim,
            );
        }
        room.top(8.0);
        let mut foot = room.bottom(24.0);
        room.bottom(8.0);
        ui.paint.fill(room, look.field);
        ui.paint.frame(room, look.line2);
        let found = self.found();
        let count = found.len();
        let list = List {
            high: 19.0,
            count: found.len(),
            chosen: Some(self.row).filter(|r| *r < found.len()),
            lined: false,
        };
        let pick = ui.list("find.list", room.shrink(1.0), &list, |ui, i, line, _| {
            let entry = found[i];
            let y = line.y + 1.0;
            let mark = area(line.x + 7.0, y + 4.0, 8.0, 8.0);
            ui.paint.fill(mark, entry.tint);
            ui.paint.frame(mark, look.edge);
            let half = ((line.w - 22.0) * 0.4).round();
            ui.say_in(
                area(line.x + 22.0, y, half - 6.0, 16.0),
                &entry.title,
                look.ink,
            );
            let kind = area(line.x + 22.0 + half, y, half * 0.8 - 6.0, 16.0);
            let role = match (
                by_tag,
                self.senders.contains(&entry.place),
                self.receivers.contains(&entry.place),
            ) {
                (true, true, true) => "Sends it and waits for it",
                (true, true, false) => "Sends it",
                (true, false, true) => "Waits for it",
                _ => &entry.kind,
            };
            ui.say_in(kind, role, look.dim);
            let x = kind.x + half * 0.8;
            let rest = area(x, y, line.x + line.w - x - 4.0, 16.0);
            ui.say_in(rest, &entry.room, look.dim);
        });
        let mut goes = pick.map(|p| p.row).or(done.then_some(self.row));
        let every: Vec<Place> = found.iter().map(|e| e.place).collect();
        if found.is_empty() {
            let words = match (by_tag, self.tag) {
                (true, None) => "Type the number that connected things share.",
                (true, Some(_)) => "Nothing in this map uses this number.",
                _ => "Nothing in this map has that name.",
            };
            ui.say([room.x + 8.0, room.y + 6.0], words, look.dim);
        }
        done |= pick.is_some_and(|p| p.twice);
        let box_ = foot.right(76.0);
        foot.right(8.0);
        if ui.button("find.close", box_, "Close", true) {
            return true;
        }
        let available: Vec<_> = every
            .iter()
            .copied()
            .filter(|p| desk.doc.pickable(*p))
            .collect();
        let words = format!("Choose all {}", available.len());
        let wide = (ui.wide(&words) + 28.0).round();
        if ui.button("find.all", foot.right(wide), &words, !available.is_empty()) {
            desk.doc.choose(&available);
            view::go(desk, &available);
            return true;
        }
        foot.right(8.0);
        if ui.button("find.go", foot.right(76.0), "Go there", count > 0) {
            goes = Some(self.row);
            done = true;
        }
        foot.right(8.0);
        if ui.button("find.next", foot.right(70.0), "Next", count > 0) && count > 0 {
            let next = (self.row + usize::from(self.visited)) % count;
            ui.reveal("find.list", next as f32 * 19.0, 19.0, room.h - 2.0);
            goes = Some(next);
        }
        if let Some(at) = goes {
            self.visited = true;
            self.row = at;
            if let Some(place) = every.get(at) {
                desk.doc.choose(&[*place]);
                view::go(desk, &[*place]);
                desk.column.tab = 0;
            }
        }
        done && !every.is_empty()
    }
}

fn count(desk: &Desk) -> Vec<(String, String)> {
    let plan = desk.doc.plan();
    let all: Vec<_> = rows::places(plan)
        .into_iter()
        .filter_map(|p| Some((p, rows::row(plan, &p)?)))
        .collect();
    let of = |f: &dyn Fn(Class) -> bool| {
        all.iter()
            .filter(|(p, r)| !kinds::is_helper(r) && f(class(p, r)))
            .count()
    };
    let geometry = &desk.live.shape.geometry;
    let mut out = vec![
        ("Rooms".to_owned(), of(&|c| c == Class::Room).to_string()),
        ("Blocks".into(), of(&|c| c == Class::Block).to_string()),
        (
            "Doors, switches".into(),
            of(&|c| c == Class::Door).to_string(),
        ),
        ("Pick-ups".into(), of(&|c| c == Class::Item).to_string()),
        (
            "Boxes, sounds".into(),
            of(&|c| c == Class::Trigger).to_string(),
        ),
        ("Lights".into(), of(&|c| c == Class::Light).to_string()),
    ];
    for (name, bit) in LEVELS {
        let foes = all.iter().filter(|(p, r)| {
            class(p, r) == Class::Enemy && kinds::skill(r) & bit != 0 && kinds::hostile(r)
        });
        let later = foes
            .clone()
            .filter(|(_, row)| crate::plan::links::waiting(row))
            .count();
        let total = foes.count();
        let words = if later == 0 {
            total.to_string()
        } else if later == 1 {
            format!("{total} (1 waits)")
        } else {
            format!("{total} ({later} wait)")
        };
        out.push((format!("Enemies on {name}"), words));
    }
    let things = geometry.things.len() + geometry.movers.len();
    out.push(("Things for the game".into(), format!("{things} of {ROWS}")));
    out.push((
        "Triangles".into(),
        geometry.mesh.triangles.len().to_string(),
    ));
    out
}

impl Part for Find {
    fn show(&mut self, ui: &mut Ui, _: Area, _: usize, desk: &mut Desk) {
        if ui.is_open("find") {
            self.read(desk);
            let mut done = false;
            let title = if self.group == TAG {
                "Find by signal number"
            } else {
                "Find by name"
            };
            ui.dialog("find", title, [560.0, 420.0], |ui, room| {
                done = self.page(ui, room, desk);
            });
            if done {
                ui.close("find");
                ui.again();
            }
        }
        if ui.is_open("numbers") {
            let all = count(desk);
            let high = 26.0 + 20.0 + all.len() as f32 * 18.0 + 34.0;
            let mut done = false;
            ui.dialog(
                "numbers",
                "What is in the map",
                [320.0, high],
                |ui, mut room| {
                    let look = ui.look();
                    for (words, number) in &all {
                        let line = room.top(18.0);
                        ui.say([line.x, line.y], words, look.dim);
                        let wide = ui.wide(number);
                        ui.say([line.x + line.w - wide, line.y], number, look.ink);
                    }
                    let mut foot = room.bottom(24.0);
                    let enter = ui.key(keys::ENTER).is_some();
                    done = ui.button("numbers.close", foot.right(76.0), "Close", true) || enter;
                },
            );
            if done {
                ui.close("numbers");
                ui.again();
            }
        }
    }

    fn order(&mut self, id: Do, ui: &mut Ui, desk: &mut Desk, _: &mut Files) -> bool {
        match id {
            Do::Find | Do::FindTag => {
                self.visited = false;
                (self.row, self.group) = (0, if id == Do::FindTag { TAG } else { 0 });
                self.words.clear();
                ui.open_dialog("find");
                ui.focus("find.words");
            }
            Do::Numbers => ui.open_dialog("numbers"),
            Do::JumpNodes => match nxmap::jump_nodes(desk.doc.kept()) {
                Err(why) => desk.fails(&why),
                Ok(nodes) if nodes.is_empty() => {
                    desk.say("No new jumps found. An enemy needs room above the ledge.")
                }
                Ok(nodes) => {
                    let added: Vec<_> = desk.doc.change("Add jumps for enemies", |plan| {
                        nodes
                            .into_iter()
                            .filter_map(|row| rows::add(plan, "actors", row))
                            .collect()
                    });
                    desk.shown.triggers = true;
                    desk.doc.choose(&added);
                    desk.say(&format!(
                        "{} jump nodes added. Drag one to move where an enemy lands.",
                        added.len()
                    ));
                }
            },
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_comes_before_a_kind_and_a_kind_before_a_room() {
        let entry = |title: &str, kind: &str, room: &str| Entry {
            place: Place::whole("start"),
            title: title.into(),
            kind: kind.into(),
            room: room.into(),
            class: Class::Block,
            tint: [0; 4],
        };
        let find = Find {
            words: "Landing ".into(),
            all: vec![
                entry("Player start", "", "landing"),
                entry("Lamp", "Landing light", "hall"),
                entry("Door to landing", "Door", "hall"),
                entry("landing 2", "Room", ""),
                entry("landing", "Room", ""),
            ],
            ..Find::default()
        };
        let names: Vec<&str> = find.found().iter().map(|e| e.title.as_str()).collect();
        let wanted = [
            "landing",
            "landing 2",
            "Door to landing",
            "Lamp",
            "Player start",
        ];
        assert_eq!(names, wanted);
    }
}
