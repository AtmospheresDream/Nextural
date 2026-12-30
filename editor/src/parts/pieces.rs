use super::{Part, sample};
use crate::code::names::{Named, words_of};
use crate::code::pieces::{self, Deed};
use crate::code::state;
use crate::desk::{Aimed, Desk, Want};
use crate::files::Files;
use crate::live::Shape;
use crate::paint::{Area, area};
use crate::plan::kinds::kind_words;
use crate::plan::links::{self, SIGN};
use crate::plan::{Class, Place, rows};
use crate::ui::{Row, Side, Ui};
use serde_json::json;

const WHOLE: f32 = 4096.0;
pub const TOP: f32 = 35.0;
const FOOT: f32 = 8.0;

const DEEDS: [(&str, &str); 5] = [
    ("say", "show a message"),
    ("open", "open something"),
    ("spawn", "let an enemy appear"),
    ("give", "give something"),
    ("start", "start a sound"),
];

const BREEDS: [(&str, &str); 5] = [
    ("Robots", "bot turret splaser"),
    ("Brutes", "jumpbrute brute"),
    ("Women", "fem"),
    ("Dinosaurs and lizards", "dino lizard"),
    ("Insects and spiders", "insect wasp spider bat"),
];

const GIFTS: [(&str, &str); 6] = [
    ("Guns", "gun_"),
    ("Ammunition", "ammo_"),
    ("Items", "item_"),
    ("Food", "food_"),
    ("Armour", "armor_"),
    ("Power-ups", "powerup_"),
];

const STARTS: [&str; 5] = [
    "xTrigSound",
    "xTrigQuake",
    "xTrigExplo",
    "xTrigToast",
    "xSetBgm",
];

#[derive(Default)]
pub struct Pieces {
    what: Option<(Option<Place>, String)>,
    enemy: String,
    used: f32,
}

struct Who {
    place: Option<Place>,
    name: String,
    whats: Vec<(String, String)>,
}

impl Who {
    fn of(desk: &Desk) -> Result<Who, &'static str> {
        match desk.doc.chosen() {
            [] => Ok(Who {
                place: None,
                name: String::new(),
                whats: vec![("map_start".into(), "the map starts".into())],
            }),
            [place] => {
                let named = desk.script.code.names.at(place).filter(|n| n.is_seen());
                let named = named.ok_or(
                    "A script does not see walls, blocks, lights and props. Choose an enemy, a switch, a door, a trigger box or something to take.",
                )?;
                let whats = named.whats().into_iter();
                Ok(Who {
                    place: Some(*place),
                    name: named.name.clone(),
                    whats: whats.map(|w| (w.into(), words_of(w).into())).collect(),
                })
            }
            _ => Err("Choose one thing. The pieces are for one at a time."),
        }
    }
}

fn free_number(desk: &Desk) -> i64 {
    let all = desk.script.code.names.all.iter();
    let most = all.flat_map(|n| [n.tag, n.sends]).filter(|n| *n < 18000);
    most.max().unwrap_or(0).max(0) + 1
}

pub fn rock(shape: &Shape, at: [f64; 3]) -> Option<[f64; 3]> {
    let half = 24.0;
    let free = |p: [f64; 3]| {
        !shape.bodies.iter().any(|b| {
            b.class == Class::Room
                && (0..3).all(|i| p[i] + half > b.min[i] && p[i] - half < b.max[i])
        })
    };
    for far in [40.0, 72.0, 136.0, 264.0, 520.0, 1032.0, 2056.0, 4104.0] {
        for way in [
            [0.0, 0.0, -1.0],
            [0.0, 0.0, 1.0],
            [-1.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, -1.0, 0.0],
        ] {
            let p = [0, 1, 2].map(|i| (at[i] + way[i] * far).round());
            if free(p) {
                return Some(p);
            }
        }
    }
    None
}

fn sign(desk: &Desk, named: &Named) -> Option<(i64, serde_json::Value)> {
    if desk.script.code.names.sign(named).is_some() {
        return None;
    }
    let at = rock(&desk.live.shape, named.at)?;
    let number = if named.sends == 0 {
        free_number(desk)
    } else {
        named.sends
    };
    let sign = json!({
        "kind": "vator", "editor": {"link": SIGN},
        "min": at.map(|v| rows::number(v - 8.0)), "max": at.map(|v| rows::number(v + 8.0)),
        "texture": "tile315", "tag": number,
        "path": [{"by": [0, 8, 0], "seconds": 0.1, "wait": 1}]
    });
    Some((number, sign))
}

const SHUT: &str = "This door now stays shut until the script opens it.";

pub(crate) fn make_ready(
    desk: &mut Desk,
    words: &str,
    used: Option<&Named>,
    opened: Option<&Named>,
) -> bool {
    let sign = used.and_then(|n| Some((n.place, sign(desk, n)?)));
    let opened = opened.filter(|t| t.tag == 0 || t.is_door());
    let number = free_number(desk) + i64::from(sign.is_some());
    let joined = sign.is_some() || opened.is_some();
    if joined {
        desk.doc.change(words, |plan| {
            if let Some((place, (number, sign))) = sign {
                if let Some(row) = rows::row_mut(plan, &place) {
                    row["sends"] = json!(number);
                }
                rows::add(plan, "movers", sign);
            }
            if let Some(named) = opened {
                links::gate(plan, &named.place);
                if named.tag == 0
                    && let Some(row) = rows::row_mut(plan, &named.place)
                {
                    row["tag"] = json!(number);
                }
            }
        });
    }
    joined
}

pub fn repair(desk: &mut Desk, name: &str) {
    let Some(named) = desk.script.code.names.get(name).cloned() else {
        return;
    };
    let words = format!("Repair {name}");
    let (used, opened) = if named.is_switch() {
        (Some(&named), None)
    } else {
        (None, Some(&named))
    };
    if !make_ready(desk, &words, used, opened) {
        desk.say("There is no solid ground near it for the sign that a script needs.");
    } else if named.is_door() {
        desk.say(SHUT);
    } else {
        desk.say("Repaired.");
    }
}

impl Pieces {
    pub fn high(&self) -> f32 {
        TOP + self.used
    }

    fn what(&self, desk: &Desk, who: &Who) -> Option<String> {
        let file = state::map_file(&desk.doc)?;
        let own = |w: &str| who.whats.iter().any(|x| x.0 == w);
        if desk.script.file == file
            && let Some(paper) = desk.script.code.paper(&file)
        {
            let caret = desk.script.caret;
            let mut whens = paper.sheet.whens.iter();
            let here = whens.find(|w| w.whole.contains(&caret) && w.thing == who.name);
            if let Some(when) = here.filter(|w| own(&w.what)) {
                return Some(when.what.clone());
            }
        }
        let last = self.what.as_ref().filter(|w| w.0 == who.place && own(&w.1));
        last.map(|w| w.1.clone())
    }

    fn put(&mut self, desk: &mut Desk, who: &Who, what: &str, deed: Option<&Deed>) {
        let Some(file) = state::map_file(&desk.doc) else {
            desk.say(state::no_map_file(&desk.doc));
            return;
        };
        let map = desk.doc.map_row().map(|r| r.id.clone()).unwrap_or_default();
        let words = match deed {
            Some(deed) => deed.words().to_owned(),
            None => format!("When {}", who.name).trim().to_owned(),
        };
        let named = who
            .place
            .and_then(|p| desk.script.code.names.at(&p).cloned());
        let used = named.filter(|_| what == "used");
        let opened = match deed {
            Some(Deed::Open(name) | Deed::Start(name)) => desk.script.code.names.get(name),
            _ => None,
        };
        let opened = opened.cloned();
        let joined = make_ready(desk, &words, used.as_ref(), opened.as_ref());
        let text = desk.doc.text(&file).ok().flatten().unwrap_or_default();
        let sheet = crate::code::sheet::Sheet::new(&text);
        let (new, range) = pieces::add(&text, &sheet, &map, &who.name, what, deed);
        let done = if joined {
            state::join(desk, &file, &new)
        } else {
            state::write(desk, &words, false, &file, &new)
        };
        match done {
            Ok(()) => {
                self.what = Some((who.place, what.into()));
                desk.script.edit = Some((file, range));
                desk.say(opened.filter(Named::is_door).map_or("", |_| SHUT));
            }
            Err(why) => desk.fails(&why),
        }
    }

    fn deed(&mut self, ui: &mut Ui, desk: &mut Desk, who: &Who, row: Area, deed: &str) {
        let what = self.what(desk, who);
        let what = what.unwrap_or_else(|| who.whats[0].0.clone());
        self.what = Some((who.place, what.clone()));
        match deed {
            "say" => self.put(desk, who, &what, Some(&Deed::Say("Hello.".into()))),
            "open" | "start" => {
                let start = deed == "start";
                let fits = |n: &Named| {
                    let class = n.class().unwrap_or("");
                    n.opens() && STARTS.contains(&class) == start
                };
                let all = desk.script.code.names.all.iter().enumerate();
                let mut rows: Vec<Row> = all
                    .filter(|n| fits(n.1))
                    .map(|(i, n)| Row::new(&n.name, i + 1))
                    .collect();
                if rows.is_empty() {
                    desk.say(if start {
                        "This map has nothing to start. Put a sound down first, with the tool Thing."
                    } else {
                        "This map has no door or gate yet. Make one with the tool Door."
                    });
                    return;
                }
                rows.sort_by(|a, b| a.words.cmp(&b.words));
                rows.insert(
                    0,
                    Row {
                        icon: "ptr",
                        ..Row::new("Click it in a view", 0)
                    },
                );
                rows.insert(1, Row::bar());
                let name = if start { "piece.starts" } else { "piece.opens" };
                ui.open_popup(name, row, rows, 0);
            }
            "spawn" => {
                let all: Vec<&str> = crate::code::names::ENEMIES.split_whitespace().collect();
                let family = |e: &str| {
                    BREEDS
                        .iter()
                        .position(|b| b.1.split(' ').any(|w| e.contains(w)))
                };
                let group = |(k, words): (usize, &str)| {
                    let own = all.iter().enumerate();
                    let own = own.filter(|e| family(e.1).unwrap_or(BREEDS.len()) == k);
                    let row = |(i, e): (usize, &&str)| {
                        Row::new(&kind_words("actors", &format!("beast_{e}")), i)
                    };
                    let mut more: Vec<Row> = own.map(row).collect();
                    more.sort_by(|a, b| a.words.cmp(&b.words));
                    Row {
                        more,
                        ..Row::new(words, usize::MAX)
                    }
                };
                let names = BREEDS.iter().map(|b| b.0).chain(["Others"]);
                let all = names.enumerate().map(group).collect();
                ui.open_popup("piece.enemy", row, all, 0);
            }
            _ => {
                let all: Vec<&str> = crate::code::names::GIFTS.split_whitespace().collect();
                let group = |(words, head): &(&str, &str)| {
                    let own = all.iter().enumerate().filter(|g| g.1.starts_with(head));
                    Row {
                        more: own
                            .map(|(i, g)| Row::new(&kind_words("actors", g), i))
                            .collect(),
                        ..Row::new(words, usize::MAX)
                    }
                };
                let rows = GIFTS.iter().map(group).collect();
                ui.open_popup("piece.gift", row, rows, 0);
            }
        }
    }

    fn answers(&mut self, ui: &mut Ui, desk: &mut Desk) {
        if let Some(i) = ui.picked("piece.enemy")
            && let Some(enemy) = crate::code::names::ENEMIES.split_whitespace().nth(i)
        {
            self.enemy = format!("beast_{enemy}");
            desk.aim_at("piece.spawn", Want::Spot);
            let words = kind_words("actors", &self.enemy);
            desk.say(&format!("Click where you want the {words}. Esc ends."));
        }
        let gift = ui.picked("piece.gift");
        let gift = gift.and_then(|i| crate::code::names::GIFTS.split_whitespace().nth(i));
        let mut deed = gift.map(|g| Deed::Give(g.into()));
        if let Some(Aimed::Spot(at)) = desk.aimed("piece.spawn") {
            deed = Some(Deed::Spawn(
                self.enemy.clone(),
                super::script::floor(desk, at),
            ));
        }
        for (name, list, words) in [
            ("piece.open", "piece.opens", "Click what opens then."),
            ("piece.start", "piece.starts", "Click what starts then."),
        ] {
            let make = |title: String| match name {
                "piece.open" => Deed::Open(title),
                _ => Deed::Start(title),
            };
            match ui.picked(list) {
                Some(0) => {
                    desk.aim_at(name, Want::Thing);
                    desk.say(&format!("{words} Esc ends."));
                }
                Some(i) => {
                    let named = desk.script.code.names.all.get(i - 1);
                    deed = named.map(|n| make(n.name.clone()));
                }
                None => {}
            }
            let Some(Aimed::Thing(place)) = desk.aimed(name) else {
                continue;
            };
            let title = desk.title(&place);
            let named = desk.script.code.names.at(&place);
            if named.is_some_and(Named::opens) {
                deed = Some(make(title));
            } else {
                desk.aim_at(name, Want::Thing);
                desk.say(&format!("A script cannot open {title}. It can open doors, gates and force fields, and start sounds, earthquakes and explosions. {words}"));
            }
        }
        if let (Some(deed), Ok(who)) = (deed, Who::of(desk)) {
            let what = self.what(desk, &who);
            let what = what.unwrap_or_else(|| who.whats[0].0.clone());
            self.put(desk, &who, &what, Some(&deed));
        }
    }
}

impl Part for Pieces {
    fn tick(&mut self, ui: &mut Ui, desk: &mut Desk, _: &mut Files) {
        if !desk.sample {
            self.answers(ui, desk);
        }
    }

    fn show(&mut self, ui: &mut Ui, area_: Area, _: usize, desk: &mut Desk) {
        if desk.sample {
            sample::shelf(ui, area_, desk);
            return;
        }
        let look = ui.look();
        let mut room = area_;
        if look.is_classic() {
            let mut top = room.top(TOP);
            top.top(6.0);
            ui.tabs("pieces", top.top(23.0), &["Pieces"], 0, false);
        }
        if !desk.facts.map {
            return;
        }
        let foreign = state::has_own_helper(desk);
        let who = if foreign {
            Err(
                "This mod has a scripts/map.luau of its own. The pieces need that name, so they cannot be used here.",
            )
        } else {
            Who::of(desk)
        };
        let who = match who {
            Ok(who) => who,
            Err(words) => {
                let lines = ui.wrap(words, room.w - 18.0);
                let used = lines.len() as f32 * 17.0 + FOOT;
                if std::mem::replace(&mut self.used, used) != used {
                    ui.again();
                }
                for line in lines {
                    let row = room.top(17.0);
                    ui.say([row.x + 8.0, row.y], &line, look.dim);
                }
                return;
            }
        };
        let used = self.used;
        ui.scroll("pieces.all", room, used, |ui, room, off| {
            let mut room = area(room.x, room.y - off, room.w, WHOLE);
            let top = room.y;
            self.list(ui, &mut room, desk, &who);
            self.used = room.y - top + FOOT;
        });
        if self.used != used {
            ui.again();
        }
    }
}

impl Pieces {
    fn list(&mut self, ui: &mut Ui, room: &mut Area, desk: &mut Desk, who: &Who) {
        let look = ui.look();
        let file = state::map_file(&desk.doc).unwrap_or_default();
        let paper = desk.script.code.paper(&file).cloned();
        let there = |what: &str| {
            let sheet = paper.as_ref().map(|p| &p.sheet);
            sheet.is_some_and(|s| pieces::find(s, &who.name, what).is_some())
        };
        let now = self.what(desk, who);
        let (edge, high) = (8.0, 18.0);
        let head = format!("When {}", who.name);
        ui.say_in(
            area(room.x + edge, room.y, room.w - 16.0, 16.0),
            head.trim(),
            look.dim,
        );
        room.top(17.0);
        let line = |ui: &mut Ui, room: &mut Area, name: &str, words: &str, on: bool| {
            let row = room.top(high);
            let touch = ui.touch(&format!("piece.{name}"), row);
            let mut left = edge + 12.0;
            if let Some(skin) = look.skin {
                let mark = area(row.x + 1.0, row.y, row.w - 2.0, row.h);
                if on {
                    ui.slab(mark, &skin.row[0]);
                } else if touch.over {
                    ui.slab(mark, &skin.tool[0]);
                }
                ui.paint.icon("scr", row.x + 15.0, row.y + 1.0, 255);
                left = 38.0;
            } else if on {
                ui.paint.fill(row, look.on);
            } else if touch.over {
                ui.paint.fill(row, look.changed);
            }
            ui.say_in(
                area(row.x + left, row.y + 1.0, row.w - left - 20.0, 16.0),
                words,
                look.ink,
            );
            (touch.click, row)
        };
        let mut hit = None;
        for (what, words) in &who.whats {
            let on = now.as_ref() == Some(what);
            let (click, row) = line(ui, room, what, words, on);
            if there(what) {
                let x = row.x + row.w - edge - 14.0;
                let icon = if look.is_classic() { "scr" } else { "tick" };
                ui.paint.icon(icon, x, row.y + 1.0, 255);
                ui.hint(
                    &format!("piece.{what}"),
                    row,
                    "Is in the script. A click goes there",
                    "",
                    Side::Below,
                );
            }
            if click {
                hit = Some(what.clone());
            }
        }
        if let Some(what) = hit {
            self.put(desk, who, &what, None);
        }
        room.top(6.0);
        ui.say([room.x + edge, room.y], "Do", look.dim);
        room.top(17.0);
        for (name, words) in DEEDS {
            let (click, row) = line(ui, room, name, words, false);
            if click {
                self.deed(ui, desk, who, row, name);
            }
        }
    }
}
