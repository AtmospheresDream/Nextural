use super::{Space, connect, space_stroke, stands, texture};
use crate::commands::Do;
use crate::desk::{Desk, Page, Tool};
use crate::keys;
use crate::live::Shape;
use crate::look::{Tint, view as colour};
use crate::plan::{Place, links, rows, size};
use crate::ui::{Touch, Ui};
use crate::view::{self, Flat};
use std::collections::BTreeSet;

type Point = [f64; 3];

pub struct Repeat {
    pub count: f64,
    pub most: usize,
    pub step: Point,
    bounds: size::Limits,
}

impl Repeat {
    fn new(desk: &Desk) -> Option<Self> {
        let all = desk.doc.chosen();
        if all.is_empty()
            || all.len() > 512
            || !all.iter().all(|p| {
                p.part.is_none()
                    && match p.list {
                        "blocks" | "pillars" | "walls" | "ramps" | "stairs" | "hulls" | "props" => {
                            true
                        }
                        "actors" => desk.doc.row(p).is_some_and(|row| {
                            links::waiting(row)
                                || matches!(
                                    rows::word(row, "kind"),
                                    "jumpnode" | "jumpnode_autolink"
                                )
                        }),
                        _ => false,
                    }
            })
        {
            return None;
        }
        let bounds = view::limits(&desk.live.shape, all)?;
        let rows = rows::selected(desk.doc.kept(), all);
        let bytes = rows.iter().try_fold(0usize, |total, (_, row)| {
            let len = serde_json::to_vec(row).ok()?.len();
            Some(total.saturating_add(len))
        })?;
        let most = 512usize
            .checked_div(rows.len())?
            .min(128)
            .min((4 << 20) / bytes.max(1));
        if most == 0 {
            return None;
        }
        let across = (bounds.1[0] - bounds.0[0]).max(f64::from(desk.grid.size));
        Some(Self {
            count: 3.0_f64.min(most as f64),
            most,
            step: [across, 0.0, 0.0],
            bounds,
        })
    }

    fn last(&self) -> Point {
        self.step.map(|v| v * self.count)
    }

    fn outline<'a>(shape: &'a Shape, all: &'a [Place]) -> impl Iterator<Item = &'a [[f32; 3]; 2]> {
        all.iter()
            .filter_map(|p| shape.body(p))
            .flat_map(|b| &b.lines)
    }

    pub fn length(&self, shape: &Shape, all: &[Place]) -> (f64, f64) {
        let last = self.last();
        let distance = last[0].hypot(last[1]).hypot(last[2]);
        if distance == 0.0 {
            return (0.0, 0.0);
        }
        let direction = last.map(|v| v / distance);
        let mut low = f64::INFINITY;
        let mut high = f64::NEG_INFINITY;
        for p in Self::outline(shape, all).flatten() {
            let along = (0..3).map(|i| f64::from(p[i]) * direction[i]).sum::<f64>();
            low = low.min(along);
            high = high.max(along);
        }
        (distance, distance + (high - low).max(0.0))
    }

    pub fn problem(&self) -> Option<&'static str> {
        let last = self.last();
        if last == [0.0; 3] {
            return Some("How far apart? Type a distance");
        }
        if (0..3)
            .any(|i| self.bounds.0[i] + last[i] < -32000.0 || self.bounds.1[i] + last[i] > 32000.0)
        {
            return Some("That lies outside the map");
        }
        None
    }

    fn put(
        &self,
        plan: &mut serde_json::Value,
        all: &[Place],
        lock: bool,
        told: &BTreeSet<i64>,
    ) -> Vec<Place> {
        let original = rows::selected(plan, all);
        let mut added = vec![];
        for i in 1..=self.count as usize {
            let by = self.step.map(|v| v * i as f64);
            added.extend(rows::put(
                plan,
                original.clone(),
                by,
                lock,
                rows::Paste::Copy(told),
            ));
        }
        added
    }
}

pub enum Action {
    Repeat(Repeat),
    Drop(Vec<stands::Landing>),
    Paint(texture::Facing),
}

pub struct Preview {
    pub action: Action,
    version: u64,
    picks: u64,
}

impl Preview {
    fn current(&self, desk: &Desk) -> bool {
        desk.page == Page::Map
            && self.version == desk.doc.version()
            && self.picks == desk.doc.picks()
    }

    pub fn ready(&self, desk: &Desk) -> bool {
        self.current(desk)
            && match &self.action {
                Action::Drop(all) => !all.is_empty(),
                Action::Repeat(r) => r.problem().is_none(),
                Action::Paint(f) => f.count() > 0 && !desk.column.texture.is_empty(),
            }
    }

    fn lines(&self, desk: &Desk, mut line: impl FnMut(Point, Point, Tint)) {
        match &self.action {
            Action::Paint(f) => f.outlines(|a, b| line(a, b, colour::TRIGGER)),
            Action::Drop(all) => {
                for item in all {
                    line(item.from, item.hit.at, colour::CHOSEN);
                    let face = item.hit.mark();
                    for i in 0..4 {
                        line(face[i], face[(i + 1) % 4], colour::TRIGGER);
                    }
                    let at = item.hit.at;
                    for i in 0..3 {
                        let (mut p, mut q) = (at, at);
                        p[i] -= 24.0;
                        q[i] += 24.0;
                        line(p, q, colour::CHOSEN);
                    }
                }
            }
            Action::Repeat(r) => {
                let by = r.last();
                let from = size::middle(r.bounds);
                let moved = |p: Point| [0, 1, 2].map(|i| p[i] + by[i]);
                line(from, moved(from), colour::TRIGGER);
                for pair in Repeat::outline(&desk.live.shape, desk.doc.chosen()) {
                    let [a, b] = pair.map(|p| moved(p.map(f64::from)));
                    line(a, b, colour::TRIGGER);
                }
            }
        }
    }
}

pub fn cancel(desk: &mut Desk) {
    desk.preview = None;
    desk.say("");
}

pub fn apply(desk: &mut Desk) {
    if !desk.preview.as_ref().is_some_and(|p| p.ready(desk)) {
        return;
    }
    let Some(preview) = desk.preview.take() else {
        return;
    };
    match preview.action {
        Action::Drop(all) => {
            desk.doc
                .change("Put on the floor", |plan| stands::drop_all(plan, &all));
            desk.say(&format!("{} stand on the floor now.", all.len()));
        }
        Action::Repeat(r) => {
            let all = desk.doc.chosen().to_vec();
            let lock = desk.lock;
            let told = connect::told(desk);
            let added = desk
                .doc
                .change("Repeat", |plan| r.put(plan, &all, lock, &told));
            desk.doc.choose(&added);
            desk.say(&format!("{} pieces added.", added.len()));
        }
        Action::Paint(f) => {
            let texture = &desk.column.texture;
            desk.doc
                .change("Paint walls that match", |plan| f.put(plan, texture));
            desk.say(&format!("{texture} is on {} sides now.", f.count()));
        }
    }
}

pub fn order(id: Do, desk: &mut Desk) -> bool {
    if desk.preview.is_some()
        && (Tool::of(id).is_some()
            || matches!(id, Do::Undo | Do::Redo | Do::Delete | Do::FrameDoor))
    {
        cancel(desk);
        if matches!(id, Do::Undo | Do::Redo | Do::Delete) {
            return true;
        }
    }
    if !matches!(id, Do::Repeat | Do::DropThings | Do::PaintFacing) {
        return false;
    }
    if desk.doc.is_sketch() || !desk.live.is_fresh(&desk.doc) {
        desk.say("Finish what you are doing first.");
        return true;
    }
    let action = match id {
        Do::Repeat => {
            let Some(r) = Repeat::new(desk) else {
                desk.say("This works for blocks, scenery, jump nodes and enemies that wait. Rooms cannot be repeated.");
                return true;
            };
            Action::Repeat(r)
        }
        Do::DropThings => {
            let all = stands::landings(desk);
            if all.is_empty() {
                desk.say("Everything you chose stands or hangs in its place already.");
                return true;
            }
            Action::Drop(all)
        }
        _ => {
            let Some(f) = texture::Facing::new(desk) else {
                desk.say("Choose a room, a block or one side of it first.");
                return true;
            };
            desk.tool = Tool::Texture;
            Action::Paint(f)
        }
    };
    desk.preview = Some(Preview {
        action,
        version: desk.doc.version(),
        picks: desk.doc.picks(),
    });
    desk.say("Green shows what you get. Enter does it, Esc drops it.");
    true
}

pub fn tick(ui: &mut Ui, desk: &mut Desk) -> bool {
    let Some(p) = &desk.preview else { return false };
    if !p.current(desk) || ui.key(keys::ESC).is_some() {
        cancel(desk);
    } else if ui.key(keys::ENTER).is_some() || ui.key(keys::PAD_ENTER).is_some() {
        apply(desk);
    }
    true
}

fn face(ui: &mut Ui, desk: &mut Desk, normal: Option<Point>) {
    if let Some(Preview {
        action: Action::Paint(f),
        ..
    }) = &mut desk.preview
    {
        f.direction = normal;
        ui.again();
    }
}

pub fn flat(ui: &mut Ui, desk: &mut Desk, view: &Flat, touch: &Touch) -> bool {
    let Some(p) = &desk.preview else { return false };
    if touch.click && matches!(p.action, Action::Paint(_)) {
        let side = texture::Texture::flat_hit(ui, view, desk);
        let normal = side.and_then(|(place, side)| {
            let side = side?;
            desk.live
                .shape
                .geometry
                .flanks
                .iter()
                .find(|f| f.place == place && f.name == side)
                .map(|f| f.normal)
        });
        face(ui, desk, normal);
    }
    true
}

pub fn space(ui: &mut Ui, desk: &mut Desk, view: &Space, touch: &Touch) -> bool {
    let Some(p) = &desk.preview else { return false };
    if touch.click && matches!(p.action, Action::Paint(_)) {
        let hit = texture::hit(desk, view.eye.at, view.ray(ui.mouse));
        face(ui, desk, hit.map(|h| h.normal));
    }
    true
}

pub fn flat_over(ui: &mut Ui, desk: &Desk, view: &Flat) -> bool {
    let Some(p) = &desk.preview else { return false };
    ui.paint.clip(view.area);
    p.lines(desk, |a, b, tint| {
        ui.paint.line(view.to_view(a), view.to_view(b), 2.0, tint)
    });
    ui.paint.unclip();
    true
}

pub fn space_over(ui: &mut Ui, desk: &Desk, view: &Space) -> bool {
    let Some(p) = &desk.preview else { return false };
    ui.paint.clip(view.area);
    p.lines(desk, |a, b, tint| space_stroke(ui, view, a, b, 2.5, tint));
    ui.paint.unclip();
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn repeated_enemies_share_the_door_but_count_their_own_deaths() {
        let mut plan = json!({
            "doors":[{"sends":1}],
            "actors":[
                {"kind":"beast_hollow","wait":"hidden","tag":1,"sends":3,"at":[384,0,-900]},
                {"kind":"beast_hollow","wait":"hidden","tag":1,"sends":3,"at":[-384,0,-1200]},
                {"kind":"beast_brute","wait":"hidden","tag":2,"at":[448,0,-1280]},
                {"kind":"toastcounter","tag":3,"sends":2,"editor":{"link":"all"}}
            ]
        });
        let r = Repeat {
            count: 1.0,
            most: 128,
            step: [-192.0, 0.0, 0.0],
            bounds: ([0.0; 3], [16.0; 3]),
        };
        let all = [0, 1, 2].map(|i| Place::row("actors", i));
        let added = r.put(&mut plan, &all, true, &BTreeSet::new());
        assert_eq!(added.len(), 3);
        assert_eq!(links::out(&plan, &Place::row("doors", 0)).len(), 4);
        for group in [&all[..], &added] {
            let callers = links::into(&plan, &group[2]);
            assert_eq!(callers.len(), 2);
            assert!(
                callers
                    .iter()
                    .all(|c| c.all.is_some() && group.contains(&c.at))
            );
        }
    }

    #[test]
    fn copies_are_offsets_from_the_original_and_include_its_width_in_the_span() {
        let r = Repeat {
            count: 3.0,
            most: 128,
            step: [-32.0, 0.0, 0.0],
            bounds: ([0.0; 3], [16.0; 3]),
        };
        let mut plan = json!({"blocks":[{"min":[0,0,0],"max":[16,16,16],"extra":42}]});
        let all = [Place::row("blocks", 0)];
        let shape = Shape {
            bodies: crate::live::outline(&plan, &all),
            ..Shape::default()
        };
        let added = r.put(&mut plan, &all, true, &BTreeSet::new());
        assert_eq!(added.len(), 3);
        assert_eq!(r.length(&shape, &all), (96.0, 112.0));
        assert_eq!(plan["blocks"][3]["min"], json!([-96, 0, 0]));
        assert_eq!(plan["blocks"][3]["extra"], 42);
        let mut invalid = r;
        invalid.step = [0.0; 3];
        assert!(invalid.problem().is_some());
        invalid.step = [32000.0, 0.0, 0.0];
        assert!(invalid.problem().is_some());
    }
}
