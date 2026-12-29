use super::{Space, draft, space_line, stands};
use crate::desk::{Desk, Kind, Shown};
use crate::look::{Tint, rgb};
use crate::plan::near::{self, ROCK, THIN};
use crate::plan::size::{self, Limits};
use crate::plan::{Place, rows};
use crate::ui::{Touch, Ui};
use crate::view::{Flat, names::is_free};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::sync::Arc;

const NEAR: f64 = 8.0;
const LINES: f64 = 3.0;
const KEEPS: f64 = 4.0;
const WENT: f64 = 24.0;
const BESIDE: f64 = 64.0;
const AROUND: f64 = 128.0;
const ROOMS: f64 = 640.0;
const INK: Tint = rgb(0xff_6a_d5);

const LOW: u8 = 1;
const HIGH: u8 = 2;
const MID: u8 = 4;
const ALL: u8 = LOW | HIGH | MID;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Snap {
    #[default]
    Parts,
    Both,
    Off,
}

impl Snap {
    pub const ALL: [Snap; 3] = [Snap::Parts, Snap::Both, Snap::Off];

    pub fn name(self) -> &'static str {
        match self {
            Snap::Parts => "To parts",
            Snap::Both => "To parts and grid",
            Snap::Off => "Off",
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Snap::Parts => "parts",
            Snap::Both => "both",
            Snap::Off => "off",
        }
    }
}

#[derive(Clone, Copy)]
pub enum Look {
    Flat(Flat),
    Space(Space),
}

pub struct Magnet {
    pub parts: bool,
    pub again: Snap,
    look: Cell<Option<Look>>,
    kind: Cell<Option<Kind>>,
    around: RefCell<Around>,
    holds: RefCell<Vec<Hold>>,
}

impl Default for Magnet {
    fn default() -> Magnet {
        Magnet {
            parts: true,
            again: Snap::Parts,
            look: Cell::default(),
            kind: Cell::default(),
            around: RefCell::default(),
            holds: RefCell::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sort {
    Room,
    Solid,
    Way,
    Spot,
}

#[derive(Clone, Copy, Debug)]
struct Part {
    place: Place,
    sort: Sort,
    limits: Limits,
    mid: [f64; 3],
    bent: bool,
}

#[derive(Clone, Copy, Debug)]
struct Wall {
    place: Place,
    normal: [f64; 3],
    limits: Limits,
    ends: [[f64; 3]; 2],
}

#[derive(Default)]
struct Around {
    key: Option<Key>,
    parts: Vec<Part>,
    walls: Vec<Wall>,
}

struct Key {
    plan: Arc<Value>,
    shape: u64,
    hidden: usize,
    shown: Shown,
    skip: Vec<Place>,
}

#[derive(Clone, Copy, Debug)]
struct Own {
    sort: Sort,
    limits: Limits,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Hold {
    axis: usize,
    at: f64,
    word: &'static str,
    place: Option<Place>,
    part: Limits,
    own: Limits,
    slant: Option<[[f64; 3]; 2]>,
}

#[derive(Clone, Copy)]
struct Scale {
    dots: [f64; 3],
    seen: [bool; 3],
}

fn sort(list: &str) -> Sort {
    match list {
        "rooms" | "tunnels" => Sort::Room,
        "doors" | "corridors" | "windows" => Sort::Way,
        "lights" | "actors" | "start" => Sort::Spot,
        _ => Sort::Solid,
    }
}

fn plus(p: [f64; 3], by: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| p[i] + by[i])
}

fn shifted((min, max): Limits, by: [f64; 3]) -> Limits {
    (plus(min, by), plus(max, by))
}

fn apart(a: &Limits, b: &Limits, i: usize) -> f64 {
    (a.0[i] - b.1[i]).max(b.0[i] - a.1[i])
}

impl Around {
    fn is(&self, desk: &Desk, skip: &[Place]) -> bool {
        self.key.as_ref().is_some_and(|k| {
            Arc::ptr_eq(&k.plan, desk.doc.kept())
                && k.shape == desk.live.shape.version
                && k.hidden == desk.doc.hidden().len()
                && k.shown == crate::view::shown(desk)
                && k.skip == skip
        })
    }

    fn of(desk: &Desk, skip: &[Place]) -> Around {
        let plan = desk.doc.kept();
        let shape = &desk.live.shape;
        let shown = crate::view::shown(desk);
        let along: HashSet<Place> = desk.doc.with_inside(skip, &[]).into_iter().collect();
        let usable = |place: Place| {
            let place = desk.now(Place {
                part: None,
                ..place
            })?;
            let free = !along.contains(&place) && !desk.doc.is_hidden(&place);
            free.then_some(place)
        };
        let mut parts = vec![];
        for body in shape.bodies.iter().filter(|b| shown.has(b.class)) {
            if matches!(body.place.list, "trims" | "tunnels") {
                continue;
            }
            let Some(place) = usable(body.place) else {
                continue;
            };
            let Some(row) = rows::row(plan, &place) else {
                continue;
            };
            let limits = size::limits(place.list, row).unwrap_or((body.min, body.max));
            let at = size::point(row, "at");
            let sort = match place.list {
                "exit" if at.is_some() => Sort::Spot,
                list => sort(list),
            };
            let middle = size::middle(limits);
            let mid = at
                .filter(|_| sort == Sort::Spot)
                .map_or(middle, |at| [at[0], middle[1], at[2]]);
            parts.push(Part {
                place,
                sort,
                limits,
                mid,
                bent: size::corners(row).is_some() || size::limits(place.list, row).is_none(),
            });
        }
        let mut walls = vec![];
        for flank in &shape.geometry.flanks {
            let upright = flank.normal[1].abs() < 0.01;
            if !upright || matches!(flank.place.list, "pillars" | "stairs" | "ramps" | "trims") {
                continue;
            }
            let Some(place) = usable(flank.place) else {
                continue;
            };
            let bent = |row: &Value| {
                place.list == "tunnels"
                    || size::corners(row).is_some()
                    || size::limits(place.list, row).is_none()
            };
            if !rows::row(plan, &place).is_some_and(bent) {
                continue;
            }
            let Some(limits) = size::around(flank.ring.iter().copied()) else {
                continue;
            };
            let along = [-flank.normal[2], 0.0, flank.normal[0]];
            let far = |p: &&[f64; 3]| p[0] * along[0] + p[2] * along[2];
            let low = flank.ring.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
            let high = flank.ring.iter().max_by(|a, b| far(a).total_cmp(&far(b)));
            if let (Some(low), Some(high)) = (low, high) {
                walls.push(Wall {
                    place,
                    normal: flank.normal,
                    limits,
                    ends: [*low, *high].map(|p| [p[0], limits.0[1], p[2]]),
                });
            }
        }
        Around {
            key: Some(Key {
                plan: plan.clone(),
                shape: shape.version,
                hidden: desk.doc.hidden().len(),
                shown,
                skip: skip.to_vec(),
            }),
            parts,
            walls,
        }
    }

    fn home(&self, own: &Own) -> Limits {
        let holds = |p: &&Part| {
            p.sort == Sort::Room && (0..3).all(|i| apart(&p.limits, &own.limits, i) < 0.0)
        };
        let rooms = self.parts.iter().filter(holds);
        let ends = rooms.flat_map(|p| [p.limits.0, p.limits.1]);
        size::around(ends.chain([own.limits.0, own.limits.1])).unwrap_or(own.limits)
    }
}

impl Scale {
    fn of(look: Look, at: [f64; 3]) -> Scale {
        match look {
            Look::Flat(view) => {
                let (a, b, _) = view.kind.axes();
                Scale {
                    dots: [view.place.zoom; 3],
                    seen: [0, 1, 2].map(|i| i == a || i == b),
                }
            }
            Look::Space(view) => {
                let ahead = view.eye.ahead();
                let deep: f64 = (0..3).map(|i| (at[i] - view.eye.at[i]) * ahead[i]).sum();
                let half = f64::from(view.area.h) / 2.0 / crate::parts::space::HALF_VIEW;
                let usual = half / deep.max(16.0);
                let step = deep.max(16.0) * 0.05;
                let from = view.to_view(at);
                let dots = [0, 1, 2].map(|i| {
                    let mut to = at;
                    to[i] += step;
                    let far = from.zip(view.to_view(to)).map_or(usual, |(p, q)| {
                        f64::from((p[0] - q[0]).hypot(p[1] - q[1])) / step
                    });
                    far.max(usual * 0.3)
                });
                Scale {
                    dots,
                    seen: [true; 3],
                }
            }
        }
    }
}

fn side_word(part: &Part, axis: usize, high: bool) -> &'static str {
    match (part.sort, part.place.list, axis, high) {
        (Sort::Way, "windows", ..) => "Window",
        (Sort::Way, "corridors", ..) => "Opening",
        (Sort::Way, ..) => "Door",
        (Sort::Room, _, 1, false) => "Floor",
        (Sort::Room, _, 1, true) => "Ceiling",
        (Sort::Room, ..) => "Wall",
        (_, _, 1, true) => "Top",
        (_, _, 1, false) => "Bottom",
        (_, "stairs", ..) => "Stairs",
        (_, "ramps", ..) => "Ramp",
        _ => "Side",
    }
}

#[derive(Clone, Copy)]
struct Offer {
    at: f64,
    ways: u8,
    meets: bool,
    word: &'static str,
    less: f64,
}

fn offers(own: &Own, part: &Part, i: usize, moves: bool) -> [Option<Offer>; 5] {
    let (low, high, mid) = (part.limits.0[i], part.limits.1[i], part.mid[i]);
    let (less, more) = (side_word(part, i, false), side_word(part, i, true));
    let offer = |at, ways, meets, word, less| {
        Some(Offer {
            at,
            ways,
            meets,
            word,
            less,
        })
    };
    let middle = |meets| {
        let ways = if moves { MID } else { ALL };
        offer(mid, ways, meets, "Middle", 4.0).filter(|_| moves || meets)
    };
    let open = part.bent && i != 1;
    match (own.sort, part.sort) {
        (Sort::Room, Sort::Room) => [
            offer(high + ROCK, LOW, true, "Gap", 0.0),
            offer(low - ROCK, HIGH, true, "Gap", 0.0),
            offer(low, LOW, false, less, 0.5),
            offer(high, HIGH, false, more, 0.5),
            middle(false),
        ],
        (Sort::Room, Sort::Solid) if !moves => [
            offer(low, LOW | HIGH, true, less, 0.0),
            offer(high, LOW | HIGH, true, more, 0.0),
            None,
            None,
            None,
        ],
        (Sort::Way, Sort::Room | Sort::Way) => [
            offer(low, LOW, false, less, 0.5),
            offer(high, HIGH, false, more, 0.5),
            middle(false),
            None,
            None,
        ],
        (Sort::Room | Sort::Way, _) => [None; 5],
        (_, Sort::Room) => [
            offer(low, LOW, true, less, 0.0).filter(|_| !open),
            offer(high, HIGH, true, more, 0.0).filter(|_| !open),
            middle(true),
            None,
            None,
        ],
        (Sort::Solid, Sort::Solid) => [
            offer(high, LOW, true, more, 0.0).filter(|_| !open),
            offer(low, HIGH, true, less, 0.0).filter(|_| !open),
            offer(low, LOW, false, less, 0.5).filter(|_| !open),
            offer(high, HIGH, false, more, 0.5).filter(|_| !open),
            middle(false),
        ],
        (Sort::Spot, Sort::Solid) => [
            offer(high, LOW, true, more, 0.0).filter(|_| !open),
            offer(low, HIGH, true, less, 0.0).filter(|_| !open),
            middle(false),
            None,
            None,
        ],
        (_, Sort::Way) => [
            offer(low, LOW | HIGH, false, less, 0.5),
            offer(high, LOW | HIGH, false, more, 0.5),
            middle(false),
            None,
            None,
        ],
        (_, Sort::Spot) => {
            let lamps = part.place.list == "lights";
            [
                middle(false).filter(|_| i != 1 || lamps),
                None,
                None,
                None,
                None,
            ]
        }
    }
}

struct Pull<'a> {
    own: Own,
    scale: Scale,
    around: &'a Around,
    home: Limits,
    moves: bool,
}

#[derive(Clone, Copy)]
struct Best {
    cost: f64,
    by: f64,
    up: Option<bool>,
    hold: Hold,
}

impl Pull<'_> {
    fn feature(&self, i: usize, way: u8) -> f64 {
        match way {
            LOW => self.own.limits.0[i],
            HIGH => self.own.limits.1[i],
            _ => f64::midpoint(self.own.limits.0[i], self.own.limits.1[i]),
        }
    }

    fn offer(&self, best: &mut Option<Best>, i: usize, ways: u8, part: &Part, offer: Offer) {
        let far = NEAR / self.scale.dots[i];
        for way in [LOW, HIGH, MID] {
            if way & ways & offer.ways == 0 {
                continue;
            }
            let by = offer.at - self.feature(i, way);
            if by.abs() > far {
                continue;
            }
            let off = by.abs() * self.scale.dots[i];
            let mut cost = off + offer.less;
            let mut touches = true;
            let near = (0..3).filter(|j| *j != i).all(|j| {
                let gap = apart(&part.limits, &self.own.limits, j);
                let dots = self.scale.dots[j];
                cost += gap.max(0.0) * dots * 0.01;
                if gap <= 0.0 {
                    return true;
                }
                touches &= gap <= NEAR / dots;
                match (offer.meets, self.scale.seen[j], self.own.sort) {
                    (true, seen, _) => seen && gap <= NEAR / dots,
                    (false, _, Sort::Room) => gap <= ROOMS,
                    (false, true, _) => gap <= (BESIDE / dots).min(AROUND),
                    (false, false, _) => apart(&part.limits, &self.home, j) <= 0.0,
                }
            });
            let far = !offer.meets && !touches && self.own.sort != Sort::Room;
            let faint = far || offer.word == "Middle";
            let free = faint && off > LINES;
            if far {
                cost += 2.0;
            }
            if near && !free && best.is_none_or(|b| cost < b.cost) {
                let solid = self.own.sort == Sort::Solid;
                *best = Some(Best {
                    cost,
                    by,
                    up: offer
                        .meets
                        .then_some((way == LOW) != solid)
                        .filter(|_| way != MID),
                    hold: Hold {
                        axis: i,
                        at: offer.at,
                        word: offer.word,
                        place: Some(part.place),
                        part: part.limits,
                        own: self.own.limits,
                        slant: None,
                    },
                });
            }
        }
    }

    fn axis(&self, i: usize, ways: u8, marks: &[[f64; 3]]) -> Option<Best> {
        let mut best = None;
        for part in &self.around.parts {
            for offer in offers(&self.own, part, i, self.moves).into_iter().flatten() {
                self.offer(&mut best, i, ways, part, offer);
            }
        }
        let inside = self.own.sort == Sort::Solid || self.own.sort == Sort::Spot;
        for wall in self.around.walls.iter().filter(|_| inside && i != 1) {
            if wall.normal[i].abs() > 0.999 {
                let part = Part {
                    place: wall.place,
                    sort: Sort::Room,
                    limits: wall.limits,
                    mid: size::middle(wall.limits),
                    bent: true,
                };
                let offer = Offer {
                    at: wall.limits.0[i],
                    ways: if wall.normal[i] > 0.0 { LOW } else { HIGH },
                    meets: true,
                    word: "Wall",
                    less: 0.0,
                };
                self.offer(&mut best, i, ways, &part, offer);
            }
        }
        for mark in marks {
            let by = mark[i] - self.feature(i, LOW);
            let cost = by.abs() * self.scale.dots[i];
            if cost <= NEAR && best.is_none_or(|b| cost < b.cost) {
                best = Some(Best {
                    cost,
                    by,
                    up: None,
                    hold: Hold {
                        axis: i,
                        at: mark[i],
                        word: "Corner",
                        place: None,
                        part: (*mark, *mark),
                        own: self.own.limits,
                        slant: None,
                    },
                });
            }
        }
        best
    }

    fn slant(&self) -> Option<([f64; 3], Hold)> {
        let dots = self.scale.dots[0].max(self.scale.dots[2]);
        let (min, max) = self.own.limits;
        let ring = [
            [min[0], min[2]],
            [max[0], min[2]],
            [max[0], max[2]],
            [min[0], max[2]],
        ];
        let mut best: Option<(f64, [f64; 3], Hold)> = None;
        for wall in &self.around.walls {
            let n = wall.normal;
            if n[0].abs() > 0.999
                || n[2].abs() > 0.999
                || apart(&wall.limits, &self.own.limits, 1) > 0.0
            {
                continue;
            }
            let base = wall.ends[0];
            let deep = |c: &[f64; 2]| (c[0] - base[0]) * n[0] + (c[1] - base[2]) * n[2];
            let Some(corner) = ring.iter().min_by(|a, b| deep(a).total_cmp(&deep(b))) else {
                continue;
            };
            let far = deep(corner);
            let slack = NEAR / dots;
            let on = [(0, corner[0]), (2, corner[1])]
                .iter()
                .all(|(i, v)| *v >= wall.limits.0[*i] - slack && *v <= wall.limits.1[*i] + slack);
            if !on || far.abs() * dots > NEAR || best.is_some_and(|b| b.0 <= far.abs()) {
                continue;
            }
            let hold = Hold {
                axis: 0,
                at: 0.0,
                word: "Wall",
                place: Some(wall.place),
                part: wall.limits,
                own: self.own.limits,
                slant: Some(wall.ends),
            };
            let clear = self.own.sort == Sort::Spot;
            let by = n.map(|v| {
                let by = -far * v;
                if v == 0.0 {
                    0.0
                } else if (v > 0.0) == clear {
                    by.ceil()
                } else {
                    by.floor()
                }
            });
            best = Some((far.abs(), by, hold));
        }
        best.map(|b| (b.1, b.2))
    }
}

fn round(v: f64, up: Option<bool>) -> f64 {
    let whole = v.round();
    if (v - whole).abs() < 1e-6 {
        return whole;
    }
    match up {
        Some(true) => v.ceil(),
        Some(false) => v.floor(),
        None => whole,
    }
}

fn own_of(desk: &Desk, limits: Limits, places: &[Place]) -> Own {
    if let Some(list) = draft::list(desk) {
        return Own {
            sort: sort(list),
            limits,
        };
    }
    let has = |s: Sort| places.iter().any(|p| sort_of(desk, p) == s);
    let all = |s: Sort| !places.is_empty() && places.iter().all(|p| sort_of(desk, p) == s);
    let sort = if has(Sort::Room) {
        Sort::Room
    } else if all(Sort::Way) {
        Sort::Way
    } else if all(Sort::Spot) {
        Sort::Spot
    } else {
        Sort::Solid
    };
    Own { sort, limits }
}

fn sort_of(desk: &Desk, place: &Place) -> Sort {
    let row = rows::row(desk.doc.kept(), place);
    match place.list {
        "exit" if row.is_some_and(|r| r.get("at").is_some()) => Sort::Spot,
        list => sort(list),
    }
}

fn hung(desk: &Desk, places: &[Place], old: Limits) -> Limits {
    let [one] = places else {
        return old;
    };
    let body = desk.live.shape.body(one).and_then(|b| b.stand.as_ref());
    let at = rows::row(desk.doc.kept(), one).and_then(|r| size::point(r, "at"));
    let (Some(stand), Some(at)) = (body.filter(|s| s.hung), at) else {
        return old;
    };
    let mut out = old;
    for i in [0, 2] {
        if stand.front[i].abs() > 0.5 {
            (out.0[i], out.1[i]) = (at[i] - 1.0, at[i] + 1.0);
        }
    }
    out
}

fn on(desk: &Desk) -> Option<Look> {
    let look = desk.magnet.look.get();
    look.filter(|_| desk.magnet.parts && !desk.grid.loose)
}

struct Caught {
    axes: [Option<Best>; 3],
    slant: Option<([f64; 3], Hold)>,
}

fn catch(desk: &Desk, own: Own, skip: &[Place], ways: [u8; 3], marks: &[[f64; 3]]) -> Caught {
    let mut out = Caught {
        axes: [None; 3],
        slant: None,
    };
    let Some(look) = on(desk) else {
        return out;
    };
    if !desk.magnet.around.borrow().is(desk, skip) {
        let around = Around::of(desk, skip);
        *desk.magnet.around.borrow_mut() = around;
    }
    let around = desk.magnet.around.borrow();
    let pull = Pull {
        own,
        scale: Scale::of(look, size::middle(own.limits)),
        home: around.home(&own),
        around: &around,
        moves: ways.iter().all(|w| matches!(*w, 0 | ALL)) && marks.is_empty(),
    };
    for (i, way) in ways.into_iter().enumerate().filter(|w| w.1 != 0) {
        out.axes[i] = pull.axis(i, way, marks);
    }
    let round = pull.moves && ways[0] != 0 && ways[2] != 0;
    let free = out.axes[0].is_none() && out.axes[2].is_none();
    if round && free && matches!(own.sort, Sort::Solid | Sort::Spot) {
        out.slant = pull.slant();
    }
    out
}

fn holds(desk: &Desk, all: Vec<Hold>) {
    *desk.magnet.holds.borrow_mut() = all;
}

pub fn enter(desk: &Desk, touch: &Touch, kind: Kind, look: Look) {
    let magnet = &desk.magnet;
    if touch.over || touch.held.is_some() {
        magnet.look.set(Some(look));
        magnet.kind.set(Some(kind));
        if touch.held.is_none() {
            clear(desk);
        }
    } else if magnet.kind.get() == Some(kind) {
        clear(desk);
    }
}

pub fn leave(desk: &Desk, touch: &Touch) {
    if touch.drop.is_some() {
        clear(desk);
    }
}

pub fn clear(desk: &Desk) {
    desk.magnet.holds.borrow_mut().clear();
}

fn keeps_off(desk: &Desk, old: Limits, by: [f64; 3], places: &[Place]) -> [f64; 3] {
    let Some(rock) = rock(desk) else {
        return by;
    };
    let mut rooms = near::rooms(desk.doc.kept());
    rooms.retain(|r| !places.contains(&r.place) && !desk.doc.is_hidden(&r.place));
    let push = |by: [f64; 3]| {
        let way = by.map(|v| if v > 0.0 { 1 } else { -i8::from(v < 0.0) });
        let now = shifted(old, by);
        let off = near::keeps(&rooms, now, way, rock);
        [0, 1, 2].map(|i| {
            by[i]
                + if way[i] > 0 {
                    off.1[i] - now.1[i]
                } else {
                    off.0[i] - now.0[i]
                }
        })
    };
    let new = push(by);
    if push(new) == new { new } else { by }
}

pub fn rock(desk: &Desk) -> Option<f64> {
    match desk.snaps() {
        _ if desk.grid.loose => None,
        Snap::Off => None,
        Snap::Parts => Some(THIN),
        Snap::Both => Some(ROCK),
    }
}

pub fn from_home(desk: &Desk, at: [f64; 3], by: [f64; 3]) -> [f64; 3] {
    let Some(look) = on(desk) else {
        return by;
    };
    let dots = Scale::of(look, at).dots;
    if (0..3).all(|i| by[i].abs() * dots[i] <= LINES) {
        [0.0; 3]
    } else {
        by
    }
}

fn plain(desk: &Desk, v: f64, skip: &[Place]) -> f64 {
    let first = skip.is_empty() && desk.magnet.around.borrow().parts.is_empty();
    if first && on(desk).is_some() {
        let step = f64::from(desk.grid.size);
        (v / step).round() * step
    } else {
        desk.snapped(v)
    }
}

pub fn carried(
    desk: &Desk,
    old: Limits,
    anchor: [f64; 3],
    by: [f64; 3],
    places: &[Place],
    copy: bool,
) -> [f64; 3] {
    let by = from_home(desk, size::middle(old), by);
    let up = [0.0, lift(desk, by, places), 0.0];
    let own = shifted(shifted(hung(desk, places, old), by), up);
    let own = own_of(desk, own, places);
    let mut goes = by.map(|v| v.abs() > 1e-9);
    if let ([way], Sort::Way) = (places, own.sort) {
        let across = rows::opening(desk.doc.kept(), way).map(|o| o.0);
        goes = [0, 1, 2].map(|i| goes[i] && across == Some(i));
    }
    let skip = if copy { &[] } else { places };
    let ways = goes.map(|on| if on { ALL } else { 0 });
    let mut caught = catch(desk, own, skip, ways, &[]);
    if let Some(look) = on(desk) {
        let scale = Scale::of(look, size::middle(own.limits));
        let far = [0, 1, 2].map(|i| by[i].abs() * scale.dots[i]);
        for i in 0..3 {
            let straight = goes[i] && far[i] <= KEEPS && (0..3).any(|j| far[j] >= WENT);
            if straight && caught.axes[i].is_none_or(|b| b.cost > far[i]) {
                caught.axes[i] = Some(Best {
                    cost: far[i],
                    by: -by[i],
                    up: None,
                    hold: Hold {
                        axis: i,
                        at: f64::midpoint(old.0[i], old.1[i]),
                        word: "Straight",
                        place: None,
                        part: old,
                        own: own.limits,
                        slant: None,
                    },
                });
                caught.slant = None;
            }
        }
    }
    let mut to = [0, 1, 2].map(|i| match caught.axes[i] {
        _ if by[i].abs() <= 1e-9 => 0.0,
        Some(b) if b.hold.word == "Straight" => 0.0,
        Some(b) => round(anchor[i] + by[i] + b.by, b.up) - anchor[i],
        None => desk.snapped(anchor[i] + by[i]) - anchor[i],
    });
    if let Some((more, _)) = caught.slant {
        for i in [0, 2] {
            to[i] = (anchor[i] + by[i] + more[i]).round() - anchor[i];
        }
    }
    let mut all: Vec<Hold> = caught.axes.iter().flatten().map(|b| b.hold).collect();
    all.extend(caught.slant.map(|s| s.1));
    let room = draft::list(desk).map_or(places.len() == 1 && places[0].list == "rooms", |l| {
        l == "rooms"
    });
    if room {
        let off = keeps_off(desk, old, to, skip);
        all.retain(|h| off[h.axis] == to[h.axis]);
        to = off;
    }
    let now = shifted(shifted(old, to), up);
    for hold in &mut all {
        hold.own = now;
    }
    holds(desk, all);
    to
}

fn lift(desk: &Desk, by: [f64; 3], places: &[Place]) -> f64 {
    let follows = matches!(desk.magnet.kind.get(), Some(Kind::Top | Kind::Space));
    if !follows || places.len() != 1 || desk.doc.chosen() != places {
        return 0.0;
    }
    stands::lifts(desk, by).first().map_or(0.0, |l| l.1)
}

pub fn moved(
    desk: &Desk,
    old: Limits,
    anchor: [f64; 3],
    by: [f64; 3],
    places: &[Place],
) -> [f64; 3] {
    carried(desk, old, anchor, by, places, false)
}

pub fn sized(desk: &Desk, old: Limits, ways: [i8; 3], by: [f64; 3], places: &[Place]) -> Limits {
    let (mut min, mut max) = old;
    let mid = size::middle(old);
    let by = [0, 1, 2].map(|i| {
        let mut one = [0.0; 3];
        one[i] = by[i];
        from_home(desk, mid, one)[i]
    });
    let goes = [0, 1, 2].map(|i| ways[i] != 0 && by[i].abs() > 1e-9);
    for i in (0..3).filter(|i| goes[*i]) {
        if ways[i] < 0 {
            min[i] = (min[i] + by[i]).min(max[i] - 1.0);
        } else {
            max[i] = (max[i] + by[i]).max(min[i] + 1.0);
        }
    }
    let own = own_of(desk, (min, max), places);
    let sides = [0, 1, 2].map(|i| match ways[i] {
        _ if !goes[i] => 0,
        ..0 => LOW,
        _ => HIGH,
    });
    let caught = catch(desk, own, places, sides, &[]);
    let mut all = vec![];
    for i in (0..3).filter(|i| goes[*i]) {
        let side = if ways[i] < 0 { &mut min } else { &mut max };
        let to = match caught.axes[i] {
            Some(b) => round(side[i] + b.by, b.up),
            None => desk.snapped(side[i]),
        };
        side[i] = to;
        if ways[i] < 0 {
            min[i] = min[i].min(max[i] - 1.0);
        } else {
            max[i] = max[i].max(min[i] + 1.0);
        }
        all.extend(caught.axes[i].map(|b| b.hold));
    }
    for hold in &mut all {
        hold.own = (min, max);
    }
    holds(desk, all);
    (min, max)
}

pub fn drawn(desk: &Desk, list: &str, limits: Limits, axes: &[usize]) -> Limits {
    let own = Own {
        sort: sort(list),
        limits,
    };
    let (mut min, mut max) = limits;
    let mut all = vec![];
    for (way, side) in [(LOW, &mut min), (HIGH, &mut max)] {
        let ways = [0, 1, 2].map(|i| if axes.contains(&i) { way } else { 0 });
        let caught = catch(desk, own, &[], ways, &[]);
        for i in axes.iter().copied() {
            side[i] = match caught.axes[i] {
                Some(b) => round(side[i] + b.by, b.up),
                None => plain(desk, side[i], &[]),
            };
            all.extend(caught.axes[i].map(|b| b.hold));
        }
    }
    for hold in &mut all {
        hold.own = (min, max);
    }
    holds(desk, all);
    (min, max)
}

pub fn put(
    desk: &Desk,
    list: &str,
    at: [f64; 3],
    around: Limits,
    axes: &[usize],
    marks: &[[f64; 3]],
    skip: &[Place],
) -> [f64; 3] {
    let own = Own {
        sort: sort(list),
        limits: (plus(at, around.0), plus(at, around.1)),
    };
    let ways = [0, 1, 2].map(|i| if axes.contains(&i) { ALL } else { 0 });
    let caught = catch(desk, own, skip, ways, marks);
    let mut to = at;
    for i in axes.iter().copied() {
        to[i] = match (caught.axes[i], caught.slant) {
            (Some(b), _) => round(at[i] + b.by, b.up),
            (None, Some((by, _))) if i != 1 => (at[i] + by[i]).round(),
            _ => plain(desk, at[i], skip),
        };
    }
    let mut all: Vec<Hold> = caught.axes.iter().flatten().map(|b| b.hold).collect();
    all.extend(caught.slant.map(|s| s.1));
    for hold in &mut all {
        hold.own = (plus(to, around.0), plus(to, around.1));
    }
    holds(desk, all);
    to
}

pub fn checks(desk: &Desk, now: Limits) {
    let mut all = desk.magnet.holds.borrow_mut();
    all.retain_mut(|h| {
        h.own = now;
        let (low, high) = (now.0[h.axis], now.1[h.axis]);
        let near = |v: f64| (v - h.at).abs() <= 1.0;
        h.slant.is_some() || near(low) || near(high) || near(f64::midpoint(low, high))
    });
}

pub fn says(desk: &Desk) -> String {
    let all = desk.magnet.holds.borrow();
    if let Some((place, _)) = corner(&all) {
        return format!(", corner of {}", desk.title(&place));
    }
    let mut out = String::new();
    for hold in all.iter() {
        let word = hold.word.to_lowercase();
        out += &match hold.place {
            _ if hold.word == "Straight" => continue,
            None => format!(", {word}"),
            Some(place) if hold.word == "Gap" => format!(", gap to {}", desk.title(&place)),
            Some(place) if sort(place.list) == Sort::Way => {
                format!(", side of {}", desk.title(&place))
            }
            Some(place) => format!(", {word} of {}", desk.title(&place)),
        };
    }
    out
}

fn corner(all: &[Hold]) -> Option<(Place, [Hold; 2])> {
    let sides = |h: &&Hold| h.slant.is_none() && !matches!(h.word, "Middle" | "Gap" | "Straight");
    let sides: Vec<&Hold> = all.iter().filter(sides).collect();
    for (i, a) in sides.iter().enumerate() {
        for b in &sides[i + 1..] {
            if let Some(place) = a.place.filter(|p| Some(*p) == b.place && a.axis != b.axis) {
                return Some((place, [**a, **b]));
            }
        }
    }
    None
}

impl Hold {
    fn line(&self, along: usize) -> [[f64; 3]; 2] {
        if let Some(ends) = self.slant {
            return ends;
        }
        let mut ends = [self.own.0; 2];
        for end in &mut ends {
            end[self.axis] = self.at;
        }
        ends[0][along] = self.own.0[along].min(self.part.0[along]);
        ends[1][along] = self.own.1[along].max(self.part.1[along]);
        ends
    }
}

fn word(ui: &mut Ui, ends: [[f32; 2]; 2], words: &str) {
    let [p, q] = ends;
    let long = (q[0] - p[0]).hypot(q[1] - p[1]);
    let way = if long > 0.0 {
        [(q[0] - p[0]) / long, (q[1] - p[1]) / long]
    } else {
        [0.0, 1.0]
    };
    let wide = ui.whole(words) + 6.0;
    let out = 11.0 + way[0].abs() * wide / 2.0;
    let mid = [0, 1].map(|i| f32::midpoint(p[i], q[i]));
    let mut all = vec![
        [q[0] + way[0] * out, q[1] + way[1] * out],
        [p[0] - way[0] * out, p[1] - way[1] * out],
        [mid[0] - way[1] * (wide / 2.0 + 6.0), mid[1] + way[0] * 13.0],
    ];
    all.extend((1..8).flat_map(|i| {
        let by = i as f32 * 16.0;
        [[mid[0], mid[1] + by], [mid[0], mid[1] - by]]
    }));
    let room = ui.paint.clipped();
    let free = |at: &&[f32; 2]| {
        let tag = crate::paint::area(at[0] - wide / 2.0, at[1] - 8.0, wide, 15.0);
        let inside = room.is_none_or(|r| r.cross(&tag).w >= wide - 1.0 && r.cross(&tag).h >= 14.0);
        inside && is_free(&tag, &ui.tags)
    };
    let at = all.iter().find(free).unwrap_or(&all[2]);
    ui.tag(*at, words, INK);
}

fn show(ui: &mut Ui, all: &[Hold], mut line: impl FnMut(&mut Ui, &Hold) -> Option<[[f32; 2]; 2]>) {
    let corner = corner(all).map(|c| c.1);
    let mut said = false;
    for hold in all {
        let Some(ends) = line(ui, hold) else {
            continue;
        };
        if corner.is_some_and(|c| c.contains(hold)) {
            if !std::mem::replace(&mut said, true) {
                word(ui, ends, "Corner");
            }
        } else {
            word(ui, ends, hold.word);
        }
    }
}

pub fn flat_over(ui: &mut Ui, view: &Flat, desk: &Desk) {
    let all = desk.magnet.holds.borrow();
    if all.is_empty() {
        return;
    }
    let (a, b, _) = view.kind.axes();
    ui.paint.clip(view.area);
    show(ui, &all, |ui, hold| {
        let along = match hold.axis {
            _ if hold.slant.is_some() => b,
            i if i == a => b,
            i if i == b => a,
            _ => return None,
        };
        let ends = hold.line(along).map(|p| view.to_view(p));
        let near = [0, 1].map(|i| {
            let (low, high) = if i == 0 {
                (view.area.x, view.area.x + view.area.w)
            } else {
                (view.area.y, view.area.y + view.area.h)
            };
            [ends[0][i], ends[1][i]].map(|v| v.clamp(low - 40.0, high + 40.0))
        });
        let ends = [0, 1].map(|k| [near[0][k], near[1][k]]);
        ui.paint.line(ends[0], ends[1], 1.0, INK);
        Some(ends)
    });
    ui.paint.unclip();
}

pub fn space_over(ui: &mut Ui, view: &Space, desk: &Desk) {
    let all = desk.magnet.holds.borrow();
    if all.is_empty() {
        return;
    }
    ui.paint.clip(view.area);
    show(ui, &all, |ui, hold| {
        let long = |i: usize| hold.own.1[i].max(hold.part.1[i]) - hold.own.0[i].min(hold.part.0[i]);
        let along = match hold.axis {
            1 if long(0) >= long(2) => 0,
            1 => 2,
            i => 2 - i,
        };
        let ends = hold.line(along);
        space_line(ui, view, ends[0], ends[1], INK);
        let ends = ends.map(|p| view.to_view(p));
        ends[0].zip(ends[1]).map(|(p, q)| [p, q])
    });
    ui.paint.unclip();
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::live::{self, Shape};
    use crate::paint::area;
    use crate::parts::flat;
    use serde_json::json;
    use std::path::PathBuf;

    struct Folder(PathBuf);

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn desk(name: &str, plan: &Value, zoom: f64) -> (Folder, Desk) {
        let root =
            std::env::temp_dir().join(format!("quarry-magnet-{name}-{}", std::process::id()));
        let folder = root.join("mod");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("mod.txt"), "[map a]\n").unwrap();
        std::fs::write(folder.join("plan.json"), plan.to_string()).unwrap();
        let mut desk = Desk {
            doc: crate::doc::Doc::at(root.join("home")),
            ..Desk::default()
        };
        desk.doc.open(&folder.join("plan.json")).unwrap();
        let geometry = nxmap::geometry(plan);
        desk.live.shape = Arc::new(Shape {
            version: desk.doc.version(),
            bodies: live::bodies(plan, &geometry),
            geometry,
            ..Shape::default()
        });
        sees(&desk, Kind::Top, zoom);
        (Folder(root), desk)
    }

    fn sees(desk: &Desk, kind: Kind, zoom: f64) {
        let view = Flat {
            kind,
            area: area(0.0, 0.0, 800.0, 600.0),
            place: flat::Place { at: [0.0; 3], zoom },
            port: None,
        };
        desk.magnet.look.set(Some(Look::Flat(view)));
    }

    fn hall() -> Value {
        json!({
            "rooms": [{"name": "hall", "min": [0, 0, 0], "max": [1024, 384, 1024]}],
            "blocks": [
                {"min": [100, 0, 100], "max": [200, 128, 200]},
                {"min": [500, 0, 500], "max": [564, 64, 564]}
            ],
            "lights": [{"at": [300, 300, 700]}]
        })
    }

    const FIRST: Place = Place::row("blocks", 0);
    const SECOND: Place = Place::row("blocks", 1);
    const BOX: Limits = ([500., 0., 500.], [564., 64., 564.]);

    fn go(desk: &Desk, by: [f64; 3]) -> [f64; 3] {
        moved(desk, BOX, BOX.0, by, &[SECOND])
    }

    fn words(desk: &Desk) -> Vec<&'static str> {
        desk.magnet.holds.borrow().iter().map(|h| h.word).collect()
    }

    #[test]
    fn a_block_goes_freely_and_clicks_to_what_is_near() {
        let (_folder, mut desk) = desk("moves", &hall(), 1.0);
        assert_eq!(go(&desk, [-101.3, 0., 33.4]), [-101., 0., 33.]);
        assert!(words(&desk).is_empty());
        assert_eq!(go(&desk, [-295., 0., -391.]), [-300., 0., -391.]);
        assert_eq!(words(&desk), ["Side"]);
        assert_eq!(go(&desk, [-294., 0., -396.]), [-300., 0., -400.]);
        assert_eq!(says(&desk), ", corner of Block");
        assert_eq!(go(&desk, [30., 0., 455.]), [30., 0., 460.]);
        assert_eq!(says(&desk), ", wall of hall");
        assert_eq!(go(&desk, [-20., 0., 460.]), [-20., 0., 460.]);
        desk.grid.loose = true;
        assert_eq!(go(&desk, [-295.2, 0., -396.]), [-295., 0., -396.]);
        assert!(words(&desk).is_empty());
        desk.grid.loose = false;
        desk.snap_to(Snap::Off);
        assert_eq!(go(&desk, [-295.2, 0., -396.]), [-295., 0., -396.]);
        desk.snap_to(Snap::Both);
        assert_eq!(go(&desk, [-295.2, 0., -391.]), [-300., 0., -372.]);
        assert_eq!(go(&desk, [-90., 0., 40.]), [-116., 0., 12.]);
    }

    #[test]
    fn close_means_dots_of_the_screen() {
        let (_folder, desk) = desk("dots", &hall(), 0.25);
        assert_eq!(go(&desk, [-270., 0., -380.])[0], -300.);
        sees(&desk, Kind::Top, 1.0);
        assert_eq!(go(&desk, [-270., 0., -380.])[0], -270.);
        sees(&desk, Kind::Top, 4.0);
        assert_eq!(go(&desk, [-297., 0., -380.])[0], -297.);
    }

    #[test]
    fn a_push_along_one_way_stays_in_line() {
        let (_folder, desk) = desk("line", &hall(), 1.0);
        assert_eq!(go(&desk, [90., 0., 3.]), [90., 0., 0.]);
        assert_eq!(words(&desk), ["Straight"]);
        assert_eq!(go(&desk, [10., 0., 3.]), [10., 0., 3.]);
    }

    #[test]
    fn a_thing_goes_back_to_where_it_was() {
        let plan = json!({
            "rooms": [{"name": "hall", "min": [0, 0, 0], "max": [1024, 384, 1024]}],
            "blocks": [
                {"min": [440, 0, 503], "max": [497, 64, 561]},
                {"min": [500, 0, 500], "max": [564, 64, 564]}
            ]
        });
        let (_folder, mut desk) = desk("home", &plan, 1.0);
        assert_eq!(go(&desk, [-2.4, 0., 2.6]), [0.; 3]);
        assert_eq!(go(&desk, [-4., 0., 2.6]), [-3., 0., 3.]);
        let side = |desk: &Desk, x: f64| sized(desk, BOX, [-1, 0, 0], [x, 0., 0.], &[SECOND]);
        assert_eq!(side(&desk, -2.4), BOX);
        assert_eq!(side(&desk, -4.).0[0], 497.);
        assert_eq!(from_home(&desk, BOX.0, [2., 0., 9.]), [2., 0., 9.]);
        desk.grid.loose = true;
        assert_eq!(go(&desk, [-2.4, 0., 2.6]), [-2., 0., 3.]);
    }

    #[test]
    fn a_door_far_away_does_not_hold_a_thing() {
        let plan = json!({
            "rooms": [
                {"name": "a", "min": [0, 0, 0], "max": [1024, 384, 1024]},
                {"name": "b", "min": [1152, 0, 0], "max": [2048, 384, 1024]}
            ],
            "doors": [{"from": "a", "to": "b", "across": 512}],
            "actors": [{"kind": "beast_gunbot", "at": [700, 0, 200]}]
        });
        let (_folder, desk) = desk("doors", &plan, 0.2);
        let body = |x: f64| ([x - 32., 0., 168.], [x + 32., 160., 232.]);
        let bot = [Place::row("actors", 0)];
        let go = |x: f64| {
            let to = moved(&desk, body(x), [x, 0., 200.], [0., 0., 218.], &bot);
            (to[2], says(&desk))
        };
        assert_eq!(go(700.), (218., String::new()));
        assert_eq!(go(960.), (216., ", side of Door to b".into()));
    }

    #[test]
    fn the_first_room_of_a_map_takes_the_grid() {
        let (_folder, mut desk) = desk("first", &json!({}), 1.0);
        desk.grid.size = 64;
        let new = ([5., 0., -30.], [1375., 384., 1275.]);
        let on = ([0., 0., 0.], [1344., 384., 1280.]);
        assert_eq!(drawn(&desk, "rooms", new, &[0, 2]), on);
        desk.grid.loose = true;
        assert_eq!(drawn(&desk, "rooms", new, &[0, 2]), new);
    }

    #[test]
    fn a_side_that_is_drawn_ends_at_a_part() {
        let (_folder, desk) = desk("sides", &hall(), 1.0);
        let to = sized(&desk, BOX, [-1, 0, 0], [-295., 0., 0.], &[SECOND]);
        assert_eq!(to.0[0], 205., "not beside it");
        let low = ([500., 0., 120.], [564., 64., 180.]);
        let to = sized(&desk, low, [-1, 0, 0], [-295., 0., 0.], &[SECOND]);
        assert_eq!(to, ([200., 0., 120.], low.1));
        let to = sized(&desk, low, [1, 0, 0], [455., 0., 0.], &[SECOND]);
        assert_eq!(to.1, [1024., 64., 180.]);
        sees(&desk, Kind::Front, 1.0);
        let low = ([250., 0., 120.], [314., 64., 180.]);
        let to = sized(&desk, low, [0, 1, 0], [0., 62., 0.], &[SECOND]);
        assert_eq!(to.1[1], 128.);
        assert_eq!(words(&desk), ["Top"]);
        let new = ([203., 0., 105.], [260., 128., 297.]);
        sees(&desk, Kind::Top, 1.0);
        assert_eq!(
            drawn(&desk, "blocks", new, &[0, 2]),
            ([200., 0., 100.], [260., 128., 297.])
        );
    }

    #[test]
    fn a_room_keeps_a_gap_for_a_door() {
        let plan = json!({"rooms": [
            {"name": "a", "min": [0, 0, 0], "max": [500, 384, 500]},
            {"name": "b", "min": [900, 0, 40], "max": [1300, 384, 440]}
        ]});
        let (_folder, mut desk) = desk("rooms", &plan, 1.0);
        let b = [Place::row("rooms", 1)];
        let own = ([900., 0., 40.], [1300., 384., 440.]);
        let go = |desk: &Desk, x: f64, z: f64| moved(desk, own, own.0, [x, 0., z], &b);
        assert_eq!(go(&desk, -268., 20.), [-272., 0., 20.]);
        assert_eq!(says(&desk), ", gap to a");
        assert_eq!(go(&desk, -330., 20.), [-330., 0., 20.]);
        assert_eq!(go(&desk, -390., 20.), [-368., 0., 20.], "a door needs 32");
        assert_eq!(go(&desk, -100., -37.), [-100., 0., -40.]);
        desk.grid.loose = true;
        assert_eq!(go(&desk, -390., 20.), [-390., 0., 20.]);
        desk.grid.loose = false;
        desk.snap_to(Snap::Both);
        assert_eq!(go(&desk, -330., 20.)[0], -272.);
    }

    #[test]
    fn nothing_that_touches_leaves_a_slit() {
        let plan = json!({
            "rooms": [{"name": "hall", "min": [0, 0, 0], "max": [1024, 384, 1024]}],
            "blocks": [
                {"min": [100, 0, 100], "max": [200, 128, 200], "turn": 30},
                {"min": [500, 0, 500], "max": [564, 64, 564]},
                {"min": [600.5, 0, 100], "max": [700.5, 64, 200]}
            ],
            "start": {"at": [900, 0, 900]},
            "exit": {"at": [900, 0, 700]}
        });
        let (_folder, desk) = desk("slits", &plan, 1.0);
        let by = go(&desk, [40., 0., -380.]);
        assert_eq!(by[0], 37., "into the block at 600.5");
        let by = go(&desk, [-282., 0., -400.]);
        let geometry = |by: [f64; 3]| {
            let mut plan = plan.clone();
            let to = shifted(BOX, by);
            plan["blocks"][1] = json!({"min": to.0, "max": to.1});
            nxmap::geometry(&plan)
        };
        assert_eq!(words(&desk), ["Wall"]);
        let problems = geometry(by).problems;
        assert!(problems.is_empty(), "{by:?} {problems:?}");
        let normal = [30f64.to_radians().cos(), 0., -30f64.to_radians().sin()];
        let far = |p: [f64; 2]| (p[0] - 150.) * normal[0] + (p[1] - 150.) * normal[2] - 50.;
        let to = shifted(BOX, by);
        let deep = far([to.0[0], to.1[2]]);
        assert!((-1.5..=0.0).contains(&deep), "{deep}");
    }

    #[test]
    fn two_thousand_things_are_quick() {
        let all = (0..2000).map(|i| {
            let (x, z) = (f64::from(i % 50) * 160.0, f64::from(i / 50) * 160.0);
            json!({"min": [x, 0, z], "max": [x + 64.0, 64, z + 64.0]})
        });
        let plan = json!({
            "rooms": [{"name": "hall", "min": [-64, 0, -64], "max": [8192, 384, 8192]}],
            "blocks": all.collect::<Vec<_>>()
        });
        let (_folder, desk) = desk("many", &plan, 0.5);
        let own = ([0., 0., 0.], [64., 64., 64.]);
        let since = std::time::Instant::now();
        for i in 0..200 {
            moved(
                &desk,
                own,
                own.0,
                [f64::from(i) * 7.0, 0., f64::from(i) * 3.0],
                &[FIRST],
            );
        }
        assert!(since.elapsed().as_millis() < 1000, "{:?}", since.elapsed());
    }
}
