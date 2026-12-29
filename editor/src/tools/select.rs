use super::handles::{Mode, mode};
use super::{Hand, Space, grips, magnet, stands};
use crate::commands::Do;
use crate::desk::{Desk, Kind, Tool};
use crate::keys;
use crate::look::{Theme, thin, view as colour};
use crate::paint::area;
use crate::plan::rows::Rows;
use crate::plan::size::{self, Limits};
use crate::plan::{Place, rows};
use crate::ui::{Touch, Ui};
use crate::view::pick::{self, Hit};
use crate::view::{Flat, limits};
use crate::window::{Button, Shape};
use serde_json::json;

pub const REACH: f64 = 5.0;
const STARTS: f32 = 3.0;

pub struct Moves {
    from: [f64; 3],
    anchor: [f64; 3],
    old: Limits,
    pub by: [f64; 3],
    copies: Option<Rows>,
    kind: Kind,
}

enum Drag {
    Waits {
        hits: Vec<Hit>,
        moves: bool,
        was: bool,
    },
    Move(Moves),
    Frame {
        from: [f64; 3],
        kind: Kind,
    },
    Struck {
        place: Place,
        at: [f64; 3],
    },
}

#[derive(Default)]
pub struct Select {
    drag: Option<Drag>,
}

fn turns(desk: &Desk) -> bool {
    mode(desk) == Mode::Turn
}

pub fn choose(desk: &mut Desk, place: Place, more: bool) {
    let mates = rows::mates(desk.doc.kept(), place);
    let mut all = if more {
        desk.doc.chosen().to_vec()
    } else {
        vec![]
    };
    let on = all.contains(&place);
    all.retain(|p| !mates.contains(p));
    if !on || !more {
        all.extend(mates.into_iter().filter(|p| *p != place));
        all.push(place);
    }
    desk.doc.choose(&all);
    desk.put = 0;
}

pub fn words(desk: &Desk, what: &str) -> String {
    match desk.doc.chosen() {
        [one] => format!("{what} {}", desk.title(one)),
        [room, rest @ ..] if room.list == "rooms" && rest.len() > 1 => {
            format!(
                "{what} {} and {} other things",
                desk.title(room),
                rest.len()
            )
        }
        all => format!("{what} {} things", all.len()),
    }
}

pub fn anchor(desk: &Desk) -> [f64; 3] {
    let shape = &desk.live.shape;
    let chosen = desk.doc.chosen();
    let corner = |p: &Place| {
        let row = desk.doc.row(p)?;
        if p.list == "pillars" {
            size::point(row, "at")
        } else {
            Some(size::limits(p.list, row)?.0)
        }
    };
    let rooms = chosen.iter().rev().filter(|p| p.list == "rooms");
    if let Some(at) = rooms.chain(chosen.iter().rev()).find_map(corner) {
        return at;
    }
    let at = chosen.last().and_then(|main| {
        let row = desk.doc.row(main)?;
        let own = ["at", "from", "min"]
            .iter()
            .find_map(|k| rows::numbers(row.get(*k)));
        let own = own.or_else(|| size::points(row)?.first().copied());
        own.or_else(|| Some(shape.body(main)?.min))
    });
    let least = || limits(shape, chosen).map(|l| l.0);
    at.or_else(least).unwrap_or_default()
}

pub fn says(by: [f64; 3]) -> String {
    let names = ["across", "up", "deep"];
    let parts = [0, 2, 1].iter().filter(|i| by[**i] != 0.0);
    let parts: Vec<String> = parts
        .map(|i| format!("{} {}", names[*i], grips::signed(by[*i])))
        .collect();
    parts.join(", ")
}

pub fn along(desk: &Desk) -> String {
    let drift = desk.doc.drift();
    come_along(drift.places.len() - drift.from.len())
}

pub fn come_along(count: usize) -> String {
    match count {
        0 => String::new(),
        1 => ", 1 thing comes along".into(),
        n => format!(", {n} things come along"),
    }
}

fn stays(desk: &Desk) -> Option<String> {
    let (kept, chosen) = (desk.doc.kept(), desk.doc.chosen());
    let stays = |p: &Place| desk.doc.row(p) == rows::row(kept, p);
    if !chosen.iter().all(stays) {
        return None;
    }
    Some(match chosen {
        [one] if one.list == "trims" => {
            let room = rows::word(desk.doc.row(one)?, "room");
            format!("Nothing moved. {} moves with {room}.", desk.title(one))
        }
        [one] => format!("Nothing moved. {} cannot go that way.", desk.title(one)),
        _ => "Nothing moved. They cannot go that way.".into(),
    })
}

pub fn hits(ui: &Ui, view: &Flat, desk: &Desk) -> Vec<Hit> {
    let at = view.to_map(ui.mouse);
    let reach = REACH / view.place.zoom;
    let shape = &desk.live.shape;
    let mut hits = pick::flat(shape, &crate::view::shown(desk), view.kind, at, reach);
    let around = desk.wire.as_ref().and_then(|w| w.around);
    let near = |b: &crate::live::Body| crate::view::is_near(around, view.kind, b);
    hits.sort_by_key(|h| !shape.body(&h.place).is_none_or(near));
    let now = |h: Hit| {
        let place = desk.now(h.place).filter(|p| desk.doc.pickable(*p))?;
        Some(Hit { place, ..h })
    };
    hits.into_iter().filter_map(now).collect()
}

pub fn click(ui: &Ui, view: &Flat, desk: &mut Desk) {
    let hits = hits(ui, view, desk);
    let was = hits.iter().any(|h| desk.doc.is_chosen(&h.place));
    Select::clicks(ui, &hits, was, desk);
}

pub fn click_space(ui: &Ui, view: &Space, desk: &mut Desk) {
    let more = keys::ctrl(ui.mods);
    let ray = view.ray(ui.mouse);
    let hit = desk.strikes(view.eye.at, ray);
    let struck = hit.as_ref().map(|h| h.at);
    let hit = hit.and_then(|h| Some((desk.now(h.place)?, h.side)));
    match hit {
        Some((place, Some(side))) if desk.strip.select_wall && desk.tool == Tool::Select => {
            let mut sides = if more {
                desk.doc.chosen_sides().to_vec()
            } else {
                vec![]
            };
            let one = (place, side);
            let on = sides.contains(&one);
            sides.retain(|s| *s != one);
            if !on {
                sides.push(one);
            }
            desk.doc.choose_sides(&sides);
        }
        Some((place, _)) => {
            let whole = Place {
                part: None,
                ..place
            };
            choose(desk, whole, more);
        }
        None if !more => desk.doc.choose(&[]),
        None => {}
    }
    let mid = grips::middle_of(desk);
    desk.grasp = struck
        .zip(mid)
        .map(|(p, mid)| (desk.doc.picks(), [0, 1, 2].map(|i| p[i] - mid[i])));
}

impl Select {
    fn starts(&mut self, ui: &Ui, view: &Flat, desk: &mut Desk) {
        let hits = hits(ui, view, desk);
        let was = hits.iter().any(|h| desk.doc.is_chosen(&h.place));
        let more = keys::ctrl(ui.mods);
        let first = hits.first().filter(|h| h.firm && !was && !more).copied();
        if let Some(first) = first {
            choose(desk, first.place, false);
        }
        self.drag = Some(Drag::Waits {
            moves: !more && (was || first.is_some()),
            was,
            hits,
        });
    }

    fn clicks(ui: &Ui, hits: &[Hit], was: bool, desk: &mut Desk) {
        let more = keys::ctrl(ui.mods);
        let through = desk.theme == Theme::Classic || keys::alt(ui.mods);
        let on = hits.iter().position(|h| desk.doc.is_chosen(&h.place));
        let next = match on {
            Some(i) if was && !more && through => hits.get((i + 1) % hits.len()),
            _ => hits.first(),
        };
        match next {
            Some(hit) => choose(desk, hit.place, more),
            None if !more => desk.doc.choose(&[]),
            None => {}
        }
    }
}

fn copy_places(plan: &serde_json::Value, rows: &Rows) -> Vec<Place> {
    let mut out: Vec<Place> = vec![];
    for (list, _) in rows {
        let count = out.iter().filter(|p| p.list == *list).count();
        let next = rows::next(plan, list).index.unwrap_or(0);
        out.push(Place::row(list, next + count));
    }
    out
}

impl Moves {
    pub fn new(from: [f64; 3], kind: Kind, copy: bool, desk: &mut Desk) -> Option<Moves> {
        let copies = copy.then(|| desk.doc.copy_selection());
        if copies.as_ref().is_some_and(Vec::is_empty) {
            desk.say("There can be only one of it.");
            return None;
        }
        Some(Moves {
            from,
            anchor: anchor(desk),
            old: grips::target(desk)?.limits,
            by: [0.0; 3],
            copies,
            kind,
        })
    }

    pub fn show(&self, ui: &mut Ui, flat: &Flat) {
        let to = |p: [f64; 3]| [0, 1, 2].map(|i| p[i] + self.by[i]);
        grips::went(ui, flat, (to(self.old.0), to(self.old.1)), self.by);
    }

    pub fn to(&mut self, to: [f64; 3], desk: &mut Desk) {
        let far = [0, 1, 2].map(|i| to[i] - self.from[i]);
        let copy = self.copies.is_some();
        let by = magnet::carried(desk, self.old, self.anchor, far, desk.doc.chosen(), copy);
        let holds = magnet::says(desk);
        if by == self.by && desk.doc.is_sketch() || by == [0.0; 3] && !desk.doc.is_sketch() {
            return;
        }
        self.by = by;
        let mut lifts = match self.kind {
            Kind::Top | Kind::Space => stands::lifts(desk, by),
            _ => vec![],
        };
        let more = stands::says(&lifts);
        if let Some(rows) = &self.copies {
            let places = copy_places(desk.doc.kept(), rows);
            let from = desk.doc.chosen().iter().filter(|p| p.index.is_some());
            let from: Vec<Place> = from.copied().collect();
            for lift in &mut lifts {
                let at = from.iter().position(|p| *p == lift.0);
                lift.0 = at.and_then(|i| places.get(i)).copied().unwrap_or(lift.0);
            }
            let lock = desk.lock;
            let sent = desk.script.code.sent();
            desk.doc.sketch(&places, |plan| {
                rows::put(plan, rows.clone(), by, lock, rows::Paste::Copy(sent));
                stands::put(plan, &lifts);
            });
            desk.say(&format!("Copy: {}{more}{holds}", says(by)));
        } else {
            desk.doc.slide_and(by, |plan| stands::put(plan, &lifts));
            if let Some(why) = stays(desk) {
                self.by = [0.0; 3];
                desk.say(&why);
                return;
            }
            let joins = grips::joins(desk, self.old);
            desk.say(&format!("{}{more}{joins}{holds}{}", says(by), along(desk)));
        }
    }

    pub fn end(self, desk: &mut Desk) {
        if self.by == [0.0; 3] {
            desk.doc.drop_sketch();
            return;
        }
        if let Some(rows) = self.copies {
            let words = words(desk, "Copy");
            let places = copy_places(desk.doc.kept(), &rows);
            desk.doc.keep(&words);
            desk.doc.choose_pasted(&places);
        } else {
            let words = words(desk, "Move");
            desk.doc.keep(&words);
        }
    }
}

pub fn nudge(ui: &mut Ui, desk: &Desk) -> [f64; 3] {
    let kind = match desk.views[desk.active] {
        Kind::Space => Kind::Top,
        kind => kind,
    };
    let (a, b, down) = kind.axes();
    let step = f64::from(desk.grid.size);
    let mut by = [0.0; 3];
    for (code, axis, way) in [
        (keys::LEFT, a, -1.0),
        (keys::RIGHT, a, 1.0),
        (keys::UP, b, -down),
        (keys::DOWN, b, down),
    ] {
        while ui.key(code).is_some() {
            by[axis] += way * step;
        }
    }
    by
}

pub fn arrows(ui: &mut Ui, desk: &mut Desk) {
    if desk.column.fresh.is_none() && desk.doc.chosen().is_empty() {
        pans(ui, desk);
        return;
    }
    let by = nudge(ui, desk);
    if by == [0.0; 3] {
        return;
    }
    let mut more = String::new();
    if let Some((place, row)) = &mut desk.column.fresh {
        let mut small = json!({ place.list: [row.take()] });
        rows::shift_all(&mut small, &[Place::row(place.list, 0)], by, desk.lock);
        *row = small[place.list][0].take();
    } else {
        let words = words(desk, "Move");
        let lifts = match desk.views[desk.active] {
            Kind::Top | Kind::Space => stands::lifts(desk, by),
            _ => vec![],
        };
        desk.doc.slide_and(by, |plan| stands::put(plan, &lifts));
        if let Some(why) = stays(desk) {
            desk.doc.drop_sketch();
            desk.say(&why);
            return;
        }
        more = stands::says(&lifts) + &along(desk);
        desk.doc.keep_on(&words);
    }
    desk.say(&format!("{}{more}", says(by)));
}

fn pans(ui: &mut Ui, desk: &mut Desk) {
    let kind = desk.views[desk.active];
    if kind == Kind::Space {
        return;
    }
    let by = nudge(ui, desk);
    let place = &mut desk.flat.places[kind as usize];
    let step = f64::from(desk.grid.size);
    for (at, by) in place.at.iter_mut().zip(by) {
        *at += by / step * 64.0 / place.zoom;
    }
}

fn floor_spot(view: &Space, mouse: [f32; 2], high: f64) -> Option<[f64; 3]> {
    let ray = view.ray(mouse);
    let far = (high - view.eye.at[1]) / ray[1];
    let near = far.is_finite() && far > 0.0 && far < 16384.0;
    near.then(|| [0, 1, 2].map(|i| view.eye.at[i] + ray[i] * far))
}

impl Hand for Select {
    fn tick(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let some = !desk.doc.chosen().is_empty() || !desk.doc.chosen_sides().is_empty();
        if (self.drag.is_some() || some) && ui.key(keys::ESC).is_some() {
            if self.drag.is_none() {
                desk.doc.choose(&[]);
            }
            self.drop(desk);
        }
        if self.drag.is_some() {
            return;
        }
        arrows(ui, desk);
    }

    fn flat(&mut self, ui: &mut Ui, view: &Flat, touch: &Touch, desk: &mut Desk) {
        if touch.press == Some(Button::Left) {
            self.starts(ui, view, desk);
        }
        if touch.held != Some(Button::Left) {
            if touch.over && self.drag.is_none() {
                let hits = hits(ui, view, desk);
                if !turns(desk) && hits.iter().any(|h| desk.doc.is_chosen(&h.place)) {
                    ui.cursor = Shape::Move;
                }
            }
            return;
        }
        let far = (0..2).any(|i| (ui.mouse[i] - touch.from[i]).abs() > STARTS);
        if far && let Some(Drag::Waits { moves, .. }) = &self.drag {
            let from = view.to_map(touch.from);
            if *moves && turns(desk) {
                self.drag = None;
                desk.say("Drag the ring to turn it.");
                return;
            }
            self.drag = if *moves && !desk.doc.chosen().is_empty() {
                Moves::new(from, view.kind, keys::shift(ui.mods), desk).map(Drag::Move)
            } else {
                Some(Drag::Frame {
                    from,
                    kind: view.kind,
                })
            };
        }
        if let Some(Drag::Move(moves)) = &mut self.drag {
            ui.cursor = Shape::Move;
            moves.to(view.to_map(ui.mouse), desk);
        }
        if touch.drop != Some(Button::Left) {
            return;
        }
        match self.drag.take() {
            Some(Drag::Waits { hits, was, moves }) if was || !moves => {
                Select::clicks(ui, &hits, was, desk);
            }
            Some(Drag::Move(moves)) => moves.end(desk),
            Some(Drag::Frame { from, kind }) => {
                let to = view.to_map(ui.mouse);
                let found =
                    pick::frame(&desk.live.shape, &crate::view::shown(desk), kind, from, to);
                let found: Vec<Place> = found.into_iter().filter_map(|p| desk.now(p)).collect();
                if !keys::ctrl(ui.mods) {
                    desk.doc.choose(&found);
                } else {
                    let all = [desk.doc.chosen(), &found].concat();
                    desk.doc.choose(&all);
                }
            }
            _ => {}
        }
        ui.again();
    }

    fn flat_over(&mut self, ui: &mut Ui, flat: &Flat, _: &mut Desk) {
        if let Some(Drag::Move(moves)) = &self.drag {
            ui.paint.clip(flat.area);
            moves.show(ui, flat);
            ui.paint.unclip();
        }
        if let Some(Drag::Frame { from, kind }) = &self.drag
            && *kind == flat.kind
        {
            let [p, q] = [flat.to_view(*from), ui.mouse];
            let (x, y) = (p[0].min(q[0]), p[1].min(q[1]));
            let box_ = area(x, y, (p[0] - q[0]).abs(), (p[1] - q[1]).abs());
            ui.paint.fill(box_, thin(colour::CHOSEN, 28));
            ui.paint.frame(box_, colour::CHOSEN);
        }
    }

    fn space(&mut self, ui: &mut Ui, view: &Space, touch: &Touch, desk: &mut Desk) {
        if touch.press == Some(Button::Left) {
            let ray = view.ray(ui.mouse);
            let hit = desk.strikes(view.eye.at, ray);
            let hit = hit.and_then(|h| Some((desk.now(h.place)?, h.at)));
            let room = |p: &Place| p.list == "rooms" || rows::is_way(p);
            self.drag = hit
                .filter(|h| !turns(desk) && !room(&h.0) && !keys::ctrl(ui.mods))
                .map(|(place, at)| Drag::Struck { place, at });
        }
        let far = (0..2).any(|i| (ui.mouse[i] - touch.from[i]).abs() > STARTS);
        if far && let Some(Drag::Struck { place, at }) = &self.drag {
            let (place, at) = (*place, *at);
            if !desk.doc.is_chosen(&place) {
                choose(desk, place, false);
            }
            self.drag = Moves::new(at, Kind::Space, false, desk).map(Drag::Move);
        }
        if let Some(Drag::Move(moves)) = &mut self.drag
            && moves.kind == Kind::Space
        {
            ui.cursor = Shape::Move;
            if let Some(to) = floor_spot(view, ui.mouse, moves.from[1]) {
                moves.to(to, desk);
            }
            if touch.drop == Some(Button::Left)
                && let Some(Drag::Move(moves)) = self.drag.take()
            {
                moves.end(desk);
                ui.again();
            }
            return;
        }
        if touch.drop == Some(Button::Left) {
            self.drag = None;
        }
        if touch.click {
            click_space(ui, view, desk);
            ui.again();
        }
    }

    fn space_over(&mut self, ui: &mut Ui, view: &Space, desk: &mut Desk) {
        if let Some(Drag::Move(moves)) = &self.drag
            && moves.by != [0.0; 3]
            && let Some(p) = view.to_view(grips::middle_of(desk).unwrap_or(moves.from))
        {
            ui.paint.clip(view.area);
            ui.tag([p[0], p[1] + 20.0], &says(moves.by), colour::CHOSEN);
            ui.paint.unclip();
        }
    }

    fn drags(&self) -> bool {
        matches!(self.drag, Some(Drag::Move(_)))
    }

    fn order(&mut self, id: Do, _: &mut Ui, desk: &mut Desk) -> bool {
        if id == Do::Undo && self.drag.is_some() {
            self.drop(desk);
            return true;
        }
        false
    }

    fn drop(&mut self, desk: &mut Desk) {
        if self.drag.take().is_some() {
            magnet::clear(desk);
            desk.doc.drop_sketch();
            desk.say("");
        }
    }
}
