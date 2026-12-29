use super::{Part, sample};
use crate::desk::Desk;
use crate::keys::{ENTER, PAD_ENTER};
use crate::look::rgb;
use crate::paint::{Area, Face, area};
use crate::plan::kinds::{GROUPS, Group, KINDS, Kind};
use crate::plan::rows;
use crate::tools::thing;
use crate::ui::{Field, Side, Ui, slug};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub struct Shelf {
    made: (u64, usize, String),
    all: Vec<usize>,
    health: Option<(u64, BTreeMap<&'static str, f64>)>,
}

const EVERYTHING: usize = 0;
const HERE: usize = 1;
const ENDS: usize = GROUPS.len() + 2;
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

pub fn describe(kind: &Kind, health: Option<f64>) -> String {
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
}

impl Part for Shelf {
    fn show(&mut self, ui: &mut Ui, mut room: Area, _: usize, desk: &mut Desk) {
        if desk.sample {
            sample::shelf(ui, room, desk);
            return;
        }
        let look = ui.look();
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
        if ui.places.is_some() && desk.column.find.is_empty() {
            let group = names[desk.column.group.min(names.len() - 1)];
            ui.name(&format!("shelf.in.{}", slug(group)), inner);
        }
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
                if ui.places.is_some() {
                    ui.name(&format!("shelf.{}", slug(kind.name)), box_);
                }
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
