use super::{Part, sample};
use crate::desk::Desk;
use crate::keys::{ENTER, PAD_ENTER};
use crate::look::rgb;
use crate::paint::{Area, area};
use crate::plan::kinds::{GROUPS, Group, KINDS, Kind};
use crate::plan::rows;
use crate::tools::thing;
use crate::ui::{Field, Side, Ui};
use std::collections::BTreeSet;

#[derive(Default)]
pub struct Shelf {
    made: (u64, usize, String),
    all: Vec<usize>,
}

const EVERYTHING: usize = 0;
const HERE: usize = 1;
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
            desk.column.group = pick;
            desk.column.find.clear();
            self.sift(desk);
            if pick != EVERYTHING
                && !self.all.contains(&desk.column.kind)
                && let Some(first) = self.all.first()
            {
                thing::take(desk, *first);
            }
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
                    let words = ui.wrap(kind.name, 56.0);
                    for (n, words) in words.iter().take(3).enumerate() {
                        let at = [picture.x + 4.0, picture.y + 4.0 + n as f32 * 15.0];
                        ui.say(at, words, rgb(0xae_b4_b7));
                    }
                } else {
                    let at = area(box_.x + 7.0, box_.y + 7.0, 48.0, 48.0);
                    ui.paint.icon_in(sign, at, 255);
                }
                if on {
                    ui.paint.frame(picture.shrink(-1.0), look.on_line);
                }
                let tint = if on { look.ink } else { look.dim };
                let words = ui.wrap(kind.name, 62.0);
                let (first, more) = words.split_at(words.len().min(1));
                for (n, words) in [first, more].iter().enumerate() {
                    let y = box_.y + 61.0 + n as f32 * 15.0;
                    ui.say_in(area(box_.x, y, 62.0, 16.0), &words.join(" "), tint);
                }
                let hint = if kind.says == kind.name {
                    kind.name.to_owned()
                } else {
                    format!("{}. {}", kind.name, kind.says)
                };
                ui.hint(&format!("shelf.{i}"), box_, &hint, "", Side::Below);
            },
        );
        if let Some(row) = pick.map(|p| p.row).or(entered.then_some(0)) {
            thing::take(desk, all[row]);
        }
    }
}
