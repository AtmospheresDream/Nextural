use super::{Part, sample};
use crate::desk::Desk;
use crate::keys::{ENTER, PAD_ENTER};
use crate::look::{Theme, rgb};
use crate::paint::{Area, Face, area};
use crate::plan::kinds::{GROUPS, Group, KINDS, Kind};
use crate::plan::rows;
use crate::tools::thing;
use crate::ui::{BAR, Field, List, Row, Side, Style, Ui};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub struct Shelf {
    made: (u64, usize, String),
    all: Vec<usize>,
    health: Option<(u64, BTreeMap<&'static str, f64>)>,
    shown: Option<usize>,
}

const EVERYTHING: usize = 0;
const HERE: usize = 1;
const ENDS: usize = GROUPS.len() + 2;
const WORDS: [(&str, usize); 3] = [("Start, exit", ENDS), ("Enemies", 2), ("Weapons", 3)];
const BARE: [&str; 4] = [
    "timed_trig",
    "toastcounter",
    "trigcounter",
    "powerup_sphere",
];

pub fn is_pictured(kind: &Kind) -> bool {
    icon(kind).is_empty() && !BARE.contains(&kind.kind)
}

pub fn icon(kind: &Kind) -> &'static str {
    match (kind.list, kind.kind, kind.group) {
        ("start", ..) => "shelf.start",
        ("exit", ..) => "shelf.exit",
        (_, "secret", _) => "shelf.secret",
        (_, "setbgm", _) => "shelf.music",
        (_, "trigexplo", _) => "shelf.boom",
        (_, "trigquake", _) => "shelf.quake",
        (_, "trigsound" | "ambient" | "ambientsound", _) => "shelf.sound",
        (_, _, Group::Boxes) => "shelf.trig",
        _ => "",
    }
}

fn here(desk: &Desk) -> BTreeSet<(&'static str, String)> {
    let plan = desk.doc.plan();
    let all = rows::places(plan).into_iter().filter_map(|p| {
        let row = rows::row(plan, &p).filter(|r| !crate::plan::kinds::is_helper(r))?;
        Some((p.list, rows::word(row, "kind").to_owned()))
    });
    all.collect()
}

fn describe(kind: &Kind, health: Option<f64>) -> String {
    let what = match kind.kind {
        "beast_minibrute" | "beast_gunbot" => "Fires small bullets",
        "beast_brute" | "beast_fembrute" => "Fires at the player",
        "beast_greenbrute" | "beast_launchbot" => "Fires rockets",
        "beast_jumpbrute" => "Jumps towards the player",
        "beast_floater" | "beast_invader" | "beast_orbbot" => "Flies and fires homing shots",
        "beast_smalleye" | "beast_bigeye" | "beast_rocketslug_small" | "beast_hunter" => {
            "Fires homing shots"
        }
        "beast_brainsucker" | "beast_brainsuckinv" => "Can raise dead enemies",
        "beast_undead" => "Hits for 57 up close",
        "beast_insect" | "beast_biginsect" => "Throws bombs",
        "beast_lizardred" => "Fires grenades",
        "beast_bloop" | "beast_minibloop" => "Fires bloop shots",
        _ if kind.name == kind.says => "",
        _ => kind.says,
    };
    let mut text = kind.name.to_string();
    if kind.group == Group::Enemies
        && let Some(info) =
            nxparse::gamedata::keys().find(|k| k.section == kind.kind && k.key == "health")
    {
        let health = health.unwrap_or(info.vanilla);
        let unit = if info.scales_with_difficulty {
            "base health"
        } else {
            "health"
        };
        text.push_str(&format!(
            ", {} {unit}",
            crate::doc::numbers::shown(&info, health)
        ));
    }
    if !what.is_empty() {
        text.push_str(". ");
        text.push_str(what);
    }
    text
}

fn caption(ui: &mut Ui, name: &str, at: [f32; 2], tint: crate::look::Tint) {
    let mut size = 11.0;
    let (first, second) = if ui.paint.wide(Face::Plain, size, name) > 56.0 {
        name.split_once(' ').unwrap_or((name, ""))
    } else {
        (name, "")
    };
    for (i, words) in [first, second].into_iter().enumerate() {
        if words.is_empty() {
            continue;
        }
        while size > 9.0 && ui.paint.wide(Face::Plain, size, words) > 56.0 {
            size -= 1.0;
        }
        let w = ui.paint.wide(Face::Plain, size, words);
        let p = [(at[0] + (62.0 - w) / 2.0).round(), at[1] + i as f32 * 14.0];
        ui.paint.words(Face::Plain, size, p, words, tint);
    }
}

impl Shelf {
    fn sift(&mut self, desk: &Desk) {
        let shared = &desk.column;
        let version = if shared.group == HERE {
            desk.doc.version()
        } else {
            0
        };
        let made = (version, shared.group, shared.find.to_lowercase());
        if self.made == made && !self.all.is_empty() {
            return;
        }
        let used = (shared.group == HERE).then(|| here(desk));
        let words: Vec<&str> = made.2.split_whitespace().collect();
        let fits = |k: &Kind| {
            let group = match shared.group {
                EVERYTHING => true,
                HERE => used.as_ref().is_some_and(|u| {
                    let one = matches!(k.list, "start" | "exit");
                    u.iter()
                        .any(|(list, kind)| *list == k.list && (one || kind == k.kind))
                }),
                ENDS => k.group == Group::Ends,
                at => GROUPS.get(at - 2).is_some_and(|g| g.0 == k.group),
            };
            let text = format!("{} {} {}", k.name, k.says, k.kind).to_lowercase();
            group && words.iter().all(|w| text.contains(w))
        };
        let all = KINDS.iter().enumerate().filter(|(_, k)| fits(k));
        self.all = all.map(|(i, _)| i).collect();
        if self.all.is_empty() && shared.group != HERE {
            let hits = |k: &Kind| {
                let text = format!("{} {} {}", k.name, k.says, k.kind).to_lowercase();
                words.iter().all(|w| text.contains(w))
            };
            self.all = (0..KINDS.len()).filter(|i| hits(&KINDS[*i])).collect();
        }
        let first = |i: &usize| {
            let name = KINDS[*i].name.to_lowercase();
            if name == made.2.trim() {
                0
            } else if name.starts_with(made.2.trim()) {
                1
            } else if words.iter().all(|w| name.contains(w)) {
                2
            } else {
                3
            }
        };
        self.all.sort_by_key(first);
        self.made = made;
    }

    fn turns(&mut self, desk: &mut Desk, group: usize) {
        desk.column.group = group;
        desk.column.find.clear();
        self.sift(desk);
        if group != EVERYTHING
            && !self.all.contains(&desk.column.kind)
            && let Some(first) = self.all.first()
        {
            thing::take(desk, *first);
        }
    }

    fn says(&mut self, kind: &Kind, desk: &mut Desk) -> String {
        let turns = desk.doc.turns();
        if kind.group == Group::Enemies && self.health.as_ref().is_none_or(|h| h.0 != turns) {
            self.health = Some((turns, desk.doc.health()));
        }
        let health = self.health.as_ref().and_then(|h| h.1.get(kind.kind));
        describe(kind, health.copied())
    }

    fn plain(&mut self, ui: &mut Ui, area_: Area, desk: &mut Desk) {
        let look = ui.look();
        let above = look.theme == Theme::Above;
        let mut names = vec!["Everything", "In this map"];
        names.extend(GROUPS.iter().map(|g| g.1));
        names.push("Start, exit");
        let entered = ui.pressed_in("shelf.find", &[ENTER, PAD_ENTER]);
        let words: &[(&str, usize)] = if above { &[] } else { &WORDS };
        let what = Sift {
            name: "shelf",
            names: &names,
            words,
            on: desk.column.group.min(ENDS),
        };
        let (mut room, pick) = sifts(ui, area_, &what, &mut desk.column.find);
        if let Some(pick) = pick {
            self.turns(desk, pick);
        }
        self.sift(desk);
        if self.all.is_empty() {
            let at = [room.x, room.y + 4.0];
            ui.put(Style::Text, at, "Nothing has that name.", look.dim);
            return;
        }
        let all = self.all.clone();
        let chosen = all.iter().position(|i| *i == desk.column.kind);
        let comes = self.shown.replace(desk.column.kind) != Some(desk.column.kind);
        let pick = if above {
            let (tiles, size) = tiles_in(room);
            room = tiles;
            let step = size[0];
            let across = ((room.w - BAR) / step) as usize;
            if comes {
                let row = chosen.map(|i| i / across);
                ui.follow("shelf.list", row, size[1], room.h);
            }
            ui.tiles(
                "shelf.list",
                room,
                size,
                all.len(),
                chosen,
                |ui, i, box_, on| {
                    let kind = &KINDS[all[i]];
                    let square = area(box_.x + LEAN, box_.y, step - 10.0, step - 10.0);
                    pictured(ui, desk, kind, square);
                    tile_name(ui, square, kind.name, on);
                    if ui.over(box_) {
                        let words = self.says(kind, desk);
                        ui.hint(&format!("shelf.{i}"), box_, &words, "", Side::Below);
                    }
                },
            )
        } else {
            let list = List {
                high: 44.0,
                count: all.len(),
                chosen,
                lined: false,
            };
            let room = area(area_.x, room.y, area_.w, room.h);
            if comes {
                ui.follow("shelf.list", chosen, list.high, room.h);
            }
            ui.list("shelf.list", room, &list, |ui, i, row, on| {
                let kind = &KINDS[all[i]];
                pictured(ui, desk, kind, area(row.x + 16.0, row.y + 2.0, 40.0, 40.0));
                let style = if on { Style::Bold } else { Style::Text };
                let words = ui.fit_in(style, kind.name, row.w - 70.0);
                ui.put(style, [row.x + 66.0, row.y + 12.0], &words, look.ink);
                if ui.over(row) {
                    let words = self.says(kind, desk);
                    ui.hint(&format!("shelf.{i}"), row, &words, "", Side::Below);
                }
            })
        };
        if let Some(row) = pick.map(|p| p.row).or(entered.then_some(0)) {
            thing::take(desk, all[row]);
        }
    }
}

pub struct Sift<'a> {
    pub name: &'a str,
    pub names: &'a [&'a str],
    pub words: &'a [(&'a str, usize)],
    pub on: usize,
}

pub fn sifts(ui: &mut Ui, area_: Area, what: &Sift, find: &mut String) -> (Area, Option<usize>) {
    let look = ui.look();
    let above = look.theme == Theme::Above;
    let left = area_.x + 16.0;
    let end = area_.x + area_.w - 16.0;
    let mut y = area_.y + 6.0;
    let mut pick = None;
    let list = format!(
        "{}.{}",
        what.name,
        if what.name == "shelf" { "kind" } else { "from" }
    );
    let mut open = None;
    let mut rest = left;
    if above {
        ui.paint.across(left, y, end - left, look.line);
        y += 10.0;
        open = ui.word_list(&list, [left, y], what.names[what.on]);
        rest = left + (ui.word_list_wide(what.names[what.on]) + 16.0).max(140.0);
    } else {
        let mut x = left;
        for (words, group) in what.words {
            let on = *group == what.on;
            let wide = ui.bold_wide(words);
            if x + wide > end + 6.0 {
                (x, y) = (left, y + 26.0);
            }
            let name = format!("{}.{}", what.name, crate::ui::slug(words));
            if ui.word(&name, [x, y], words, on, true) && !on {
                pick = Some(*group);
            }
            if on {
                ui.paint.fill(area(x, y + 21.0, wide, 3.0), look.ink);
            }
            x += wide + 16.0;
        }
        let other = !what.words.iter().any(|w| w.1 == what.on);
        let words = if other { what.names[what.on] } else { "More" };
        if x + ui.word_list_wide(words) > end + 6.0 {
            (x, y) = (left, y + 26.0);
        }
        open = ui.word_list(&list, [x, y], words).or(open);
        y += 32.0;
    }
    if let Some(spot) = open {
        let row = |(i, words): (usize, &&str)| Row {
            mark: i == what.on,
            ..Row::new(words, i)
        };
        let rows = what.names.iter().enumerate().map(row).collect();
        ui.open_popup(&list, spot, rows, 0);
    }
    pick = ui.picked(&list).or(pick);
    let style = Field {
        hint: "Find",
        live: true,
        whole: true,
        ..Field::default()
    };
    let box_ = area(rest - 4.0, y - 1.0, end - rest + 4.0, 20.0);
    if let Some(words) = ui.field(&format!("{}.find", what.name), box_, find, &style) {
        *find = words;
    }
    y += 32.0;
    let low = area_.y + area_.h;
    (area(left, y, end - left, low - y), pick)
}

pub const LEAN: f32 = 7.0;

pub fn tiles_in(room: Area) -> (Area, [f32; 2]) {
    let mut out = area(room.x - LEAN - 1.0, room.y, room.w + 17.0 + LEAN, room.h);
    let step = ((out.w - LEAN - BAR) / 3.0).floor();
    let high = step + 14.0;
    if out.h > high {
        out.h = (out.h / high).floor() * high + 2.0;
    }
    (out, [step, high])
}

pub fn tile_name(ui: &mut Ui, square: Area, words: &str, on: bool) {
    let look = ui.look();
    if on {
        let bar = area(square.x - LEAN, square.y, 4.0, square.h + 20.0);
        ui.paint.fill(bar, look.ink);
    }
    let style = if on { Style::Bold } else { Style::Text };
    let words = ui.fit_in(style, words, square.w + 6.0);
    ui.put(style, [square.x, square.y + square.h], &words, look.ink);
}

fn pictured(ui: &mut Ui, desk: &mut Desk, kind: &Kind, square: Area) {
    ui.paint.fill(square, rgb(0x12_0a_0e));
    let sign = icon(kind);
    let model = is_pictured(kind).then(|| desk.models.picture(kind.kind));
    if let Some(image) = model.flatten() {
        ui.paint.image(image, square, [0.0, 0.0, 1.0, 1.0]);
    } else if !sign.is_empty() {
        ui.paint.icon_in(sign, square.shrink(square.w * 0.12), 255);
    }
}

impl Part for Shelf {
    fn show(&mut self, ui: &mut Ui, mut room: Area, _: usize, desk: &mut Desk) {
        if desk.sample {
            sample::shelf(ui, room, desk);
            return;
        }
        let look = ui.look();
        if !look.is_classic() {
            self.plain(ui, room, desk);
            return;
        }
        ui.paint.across(room.x, room.y, room.w, look.line);
        let mut names = vec!["Everything", "In this map"];
        names.extend(GROUPS.iter().map(|g| g.1));
        let top = room.top(32.0);
        let box_ = area(top.x + 8.0, top.y + 7.0, 102.0, 18.0);
        let style = Field::default();
        if let Some(pick) =
            ui.drop_list("shelf.kind", box_, &names, Some(desk.column.group), &style)
        {
            self.turns(desk, pick);
        }
        let style = Field {
            hint: "find",
            icon: "look",
            live: true,
            ..Field::default()
        };
        let box_ = area(top.x + 114.0, top.y + 7.0, top.w - 121.0, 18.0);
        let find = desk.column.find.clone();
        let entered = ui.pressed_in("shelf.find", &[ENTER, PAD_ENTER]);
        if let Some(words) = ui.field("shelf.find", box_, &find, &style) {
            desk.column.find = words;
        }
        self.sift(desk);
        if self.all.is_empty() {
            let words = "Nothing has that name.";
            ui.say([room.x + 8.0, room.y + 6.0], words, look.dim);
            return;
        }
        let mut inner = room;
        inner.left(5.0);
        inner.right(1.0);
        let all = &self.all;
        let chosen = all.iter().position(|i| *i == desk.column.kind);
        let pick = ui.tiles(
            "shelf.list",
            inner,
            [64.0, 94.0],
            all.len(),
            chosen,
            |ui, i, box_, on| {
                let kind = &KINDS[all[i]];
                let picture = area(box_.x, box_.y, 62.0, 62.0);
                ui.paint.fill(picture, rgb(0));
                let sign = icon(kind);
                let model = is_pictured(kind).then(|| desk.models.picture(kind.kind));
                if let Some(image) = model.flatten() {
                    ui.paint.image(image, picture, [0.0, 0.0, 1.0, 1.0]);
                } else if sign.is_empty() {
                    caption(
                        ui,
                        kind.name,
                        [picture.x, picture.y + 16.0],
                        rgb(0xae_b4_b7),
                    );
                } else {
                    let at = area(box_.x + 7.0, box_.y + 7.0, 48.0, 48.0);
                    ui.paint.icon_in(sign, at, 255);
                }
                if on {
                    ui.paint.frame(picture.shrink(-1.0), look.on_line);
                }
                let tint = if on { look.ink } else { look.dim };
                caption(ui, kind.name, [box_.x, box_.y + 62.0], tint);
                if ui.over(box_) {
                    let turns = desk.doc.turns();
                    if kind.group == Group::Enemies
                        && self.health.as_ref().is_none_or(|h| h.0 != turns)
                    {
                        self.health = Some((turns, desk.doc.health()));
                    }
                    let health = self
                        .health
                        .as_ref()
                        .and_then(|h| h.1.get(kind.kind))
                        .copied();
                    let hint = describe(kind, health);
                    ui.hint(&format!("shelf.{i}"), box_, &hint, "", Side::Below);
                }
            },
        );
        if let Some(row) = pick.map(|p| p.row).or(entered.then_some(0)) {
            thing::take(desk, all[row]);
        }
    }
}
