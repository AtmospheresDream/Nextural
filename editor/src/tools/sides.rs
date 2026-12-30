use super::handles::{ARM, Form, Sight, Spot, beside};
use super::pull::breaks;
use super::{Space, draft, grips, select, texture};
use crate::commands::{self, Do};
use crate::desk::{Desk, Tool};
use crate::look::{thin, view as colour};
use crate::paint::area;
use crate::plan::faces::{self, Few};
use crate::plan::size::{self, Limits};
use crate::plan::{Place, near, rows};
use crate::ui::Ui;
use crate::view::names::is_free;
use crate::view::pick::{self, Hit};
use crate::view::{self, Flat};
use crate::window::Shape;
use grips::Grip;
use nxmap::{Lie, Sheet};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

type P = [f64; 3];

const COMPASS: [&str; 4] = ["north", "east", "south", "west"];
const NAMED: usize = 12;
const LONG: f32 = 58.0;
const LEAST: f32 = 24.0;
const SMALL: f32 = 12.0;
const AHEAD: f64 = 0.85;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Side {
    pub name: String,
    pub words: String,
}

pub struct Mark {
    pub place: Place,
    pub side: String,
    pub sheets: Vec<Sheet>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Whole(Place),
    Side(Place, String),
}

#[derive(Clone)]
struct Copied {
    texture: String,
    entry: Value,
}

type Listed = (u64, HashMap<Place, Rc<Vec<Side>>>);
type Open = (u64, HashMap<([u64; 3], [u64; 3]), bool>);
type Marked = ((u64, u64), Rc<Vec<Mark>>);

#[derive(Default)]
pub struct Shared {
    marks: RefCell<Marked>,
    listed: RefCell<Listed>,
    open: RefCell<Open>,
    last: Option<(Vec<Pick>, usize)>,
    copied: Option<Copied>,
    checked: (u64, u64),
}

impl Shared {
    pub fn has_look(&self) -> bool {
        self.copied.is_some()
    }

    pub fn forgets(&mut self) {
        self.copied = None;
    }

    pub fn takes(&mut self, all: &[Pick]) {
        self.last = Some((all.to_vec(), 0));
    }
}

fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn plus(a: P, b: P, by: f64) -> P {
    [0, 1, 2].map(|i| a[i] + b[i] * by)
}

fn is_air(place: &Place) -> bool {
    matches!(place.list, "rooms" | "pits")
}

fn is_wall(place: &Place, name: &str) -> bool {
    is_air(place) && !matches!(name, "floor" | "ceiling")
}

pub fn words(place: &Place, side: &str) -> String {
    grips::side_title(side, is_air(place)).to_lowercase()
}

pub fn said(desk: &Desk, place: &Place, side: &str) -> String {
    let all = all(desk, *place);
    let own = all.iter().find(|s| s.name == side);
    own.map_or_else(|| words(place, side), |s| s.words.clone())
}

fn order(name: &str) -> (u8, usize) {
    if let Some(i) = COMPASS.iter().position(|c| *c == name) {
        return (0, i);
    }
    match name {
        "floor" | "top" => (2, 0),
        "ceiling" | "bottom" => (3, 0),
        _ => {
            let number = name.trim_start_matches(|c: char| !c.is_ascii_digit());
            (1, number.parse().unwrap_or(0))
        }
    }
}

pub fn all(desk: &Desk, place: Place) -> Rc<Vec<Side>> {
    let mut listed = desk.sides.listed.borrow_mut();
    if listed.0 != desk.doc.version() {
        *listed = (desk.doc.version(), HashMap::new());
    }
    let made = || {
        let mut names = Few::new(desk.doc.plan(), &[place]).names(&place);
        names.sort_by_key(|n| order(n));
        let side = |(i, name): (usize, String)| {
            let mut words = words(&place, &name);
            if words == "side" {
                words = format!("side {}", i + 1);
            }
            Side { name, words }
        };
        Rc::new(names.into_iter().enumerate().map(side).collect())
    };
    listed.1.entry(place).or_insert_with(made).clone()
}

pub fn marks(desk: &Desk) -> Rc<Vec<Mark>> {
    let key = (desk.doc.version(), desk.doc.picks());
    let mut kept = desk.sides.marks.borrow_mut();
    if kept.0 != key {
        let few = Few::new(desk.doc.plan(), &places(desk));
        let mark = |(place, side): &(Place, String)| Mark {
            place: *place,
            side: side.clone(),
            sheets: few.sheets(place, side),
        };
        let marks = desk.doc.chosen_sides().iter().map(mark).collect();
        *kept = (key, Rc::new(marks));
    }
    kept.1.clone()
}

pub fn places(desk: &Desk) -> Vec<Place> {
    let mut out: Vec<Place> = vec![];
    for (place, _) in desk.doc.chosen_sides() {
        if !out.contains(place) {
            out.push(*place);
        }
    }
    out
}

fn title_one(desk: &Desk, place: &Place, side: &str) -> String {
    format!("{}, {}", desk.title(place), said(desk, place, side))
}

pub fn title(desk: &Desk) -> String {
    match desk.doc.chosen_sides() {
        [(place, side)] => title_one(desk, place, side),
        all if all.iter().all(|(place, side)| is_wall(place, side)) => {
            format!("{} walls", all.len())
        }
        all => format!("{} sides", all.len()),
    }
}

fn subject(desk: &Desk) -> String {
    match desk.doc.chosen_sides() {
        [(place, side)] => format!("The {} of {}", said(desk, place, side), desk.title(place)),
        [(first, _), rest @ ..] if rest.iter().all(|s| s.0 == *first) => {
            format!("A part of {}", desk.title(first))
        }
        _ => "A part of a room or a block".into(),
    }
}

fn whole_words(desk: &Desk) -> String {
    match places(desk).as_slice() {
        [one] => desk.title(one),
        all => format!("{} things", all.len()),
    }
}

pub fn help(desk: &Desk) -> &'static str {
    let rooms = places(desk).iter().all(is_air);
    match (desk.doc.chosen_sides().len(), rooms) {
        (1, true) => "The arrow pushes it. Ctrl+click adds more. Another click takes the room.",
        (1, false) => "The arrow pushes it. Ctrl+click adds more. Another click takes all of it.",
        _ => "An arrow pushes them all. Ctrl+click adds one or leaves it out.",
    }
}

pub fn choose(desk: &mut Desk, place: Place, side: &str, more: bool) {
    let mut all = if more {
        desk.doc.chosen_sides().to_vec()
    } else {
        vec![]
    };
    let one = (place, side.to_owned());
    if all.contains(&one) {
        all.retain(|s| *s != one);
    } else {
        all.push(one);
    }
    desk.doc.choose_sides(&all);
    desk.put = 0;
}

fn choose_whole(desk: &mut Desk) {
    let all = places(desk);
    desk.doc.choose(&all);
}

fn is_whole(desk: &Desk, place: Place) -> bool {
    let chosen = desk.doc.chosen();
    let mates = rows::mates(desk.doc.kept(), place);
    chosen.len() == mates.len() && mates.iter().all(|p| chosen.contains(p))
}

fn no_sides(desk: &mut Desk, place: Place) {
    let title = desk.title(&place);
    desk.say(&format!(
        "{title} has no walls to choose. Ctrl and a click takes more walls now."
    ));
}

pub fn lands(desk: &mut Desk, place: Place, side: Option<&str>, more: bool) {
    let sides = desk.doc.chosen_sides();
    let some = !sides.is_empty();
    let direct = desk.strip.select_wall || more && some;
    let Some(side) = side.filter(|_| desk.tool == Tool::Select) else {
        if more && some {
            no_sides(desk, place);
        } else {
            select::choose(desk, place, more);
        }
        return;
    };
    let on = matches!(sides, [one] if one.0 == place && one.1 == side);
    let inside = sides.iter().any(|s| s.0 == place) || !some && is_whole(desk, place);
    if direct || inside && !more && !on {
        choose(desk, place, side, more);
        return;
    }
    select::choose(desk, place, more);
    if !more {
        let title = desk.title(&place);
        let part = said(desk, &place, side);
        desk.say(&format!(
            "This is all of {title}. Click again for the {part} alone."
        ));
    }
}

fn near_line(sheets: &[Sheet], view: &Flat, mouse: [f32; 2]) -> f32 {
    let (a, b, _) = view.kind.axes();
    let deep = 3 - a - b;
    let edges = sheets.iter().filter(|s| s.normal[deep].abs() < 0.5);
    let edges = edges.flat_map(|s| s.ring.iter().zip(s.ring.iter().cycle().skip(1)));
    let far = edges.map(|(p, q)| beside(mouse, view.to_view(*p), view.to_view(*q)));
    far.fold(f32::INFINITY, f32::min)
}

pub fn picks(hits: &[Hit], view: &Flat, mouse: [f32; 2], desk: &Desk) -> Vec<Pick> {
    if desk.tool != Tool::Select {
        return hits.iter().map(|h| Pick::Whole(h.place)).collect();
    }
    let at = view.to_map(mouse);
    let shape = &desk.live.shape;
    let side = |hit: &Hit| {
        let body = shape
            .bodies
            .iter()
            .find(|b| hit.firm && desk.now(b.place) == Some(hit.place))?;
        let box_ = view.box_of(body.min, body.max);
        let small = box_.w.min(box_.h);
        if small < SMALL {
            return None;
        }
        let reach = f64::from(small / 5.0).min(select::REACH);
        let (name, far) = pick::side(shape, body.place, view.kind, at)?;
        let far = far * view.place.zoom;
        let inside = (0..3).all(|i| {
            let (a, b, _) = view.kind.axes();
            i != a && i != b || at[i] >= body.min[i] && at[i] <= body.max[i]
        });
        let rank = far - if inside { 1.5 } else { 0.0 };
        (far <= reach).then_some((name, far, rank))
    };
    let sides: Vec<Option<(String, f64, f64)>> = hits.iter().map(side).collect();
    let airs = hits
        .iter()
        .zip(&sides)
        .filter(|(hit, _)| is_air(&hit.place));
    let wall = airs.filter_map(|(_, side)| Some(side.as_ref()?.1));
    let wall = wall.fold(f64::INFINITY, f64::min);
    let mut airs: Vec<(f64, Place, String)> = vec![];
    let mut out = vec![];
    let mut first = None;
    for (hit, side) in hits.iter().zip(sides) {
        match side {
            Some((name, _, rank)) if is_air(&hit.place) => {
                first.get_or_insert(out.len());
                airs.push((rank, hit.place, name));
            }
            Some((name, far, _)) => {
                if wall < far + 1.0 {
                    first.get_or_insert(out.len());
                }
                let mut both = [Pick::Whole(hit.place), Pick::Side(hit.place, name)];
                if desk.strip.select_wall {
                    both.reverse();
                }
                out.extend(both);
            }
            None => out.push(Pick::Whole(hit.place)),
        }
    }
    airs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let airs = airs
        .into_iter()
        .flat_map(|(_, place, name)| [Pick::Side(place, name), Pick::Whole(place)]);
    if let Some(at) = first {
        out.splice(at..at, airs);
    }
    out
}

impl Pick {
    pub fn place(&self) -> Place {
        match self {
            Pick::Whole(place) | Pick::Side(place, _) => *place,
        }
    }

    pub fn is_on(&self, desk: &Desk) -> bool {
        match self {
            Pick::Whole(place) => desk.doc.is_chosen(place),
            Pick::Side(place, side) => {
                let all = desk.doc.chosen_sides().iter();
                all.into_iter().any(|s| s.0 == *place && s.1 == *side)
            }
        }
    }

    fn take(&self, desk: &mut Desk, more: bool) {
        match self {
            Pick::Whole(place) => select::choose(desk, *place, more),
            Pick::Side(place, side) => choose(desk, *place, side, more),
        }
    }
}

fn next(all: &[Pick], through: bool, desk: &Desk) -> Option<usize> {
    let first = (!all.is_empty()).then_some(0);
    let Some(on) = all.iter().position(|p| p.is_on(desk)) else {
        return first;
    };
    let behind = (on + 1) % all.len();
    let again = |(list, i): &(Vec<Pick>, usize)| list == all && *i == on;
    if through && desk.sides.last.as_ref().is_some_and(again) {
        return Some(behind);
    }
    let place = all[on].place();
    if through || place == all[0].place() {
        let other = match &all[on] {
            Pick::Side(..) if desk.doc.chosen_sides().len() > 1 => Some(on),
            Pick::Side(..) => all.iter().position(|p| *p == Pick::Whole(place)),
            Pick::Whole(_) => {
                let side = |p: &Pick| matches!(p, Pick::Side(own, _) if *own == place);
                all.iter().position(side).filter(|_| is_whole(desk, place))
            }
        };
        if other.is_some() {
            return other;
        }
    }
    if through { Some(behind) } else { first }
}

pub fn clicks(all: &[Pick], more: bool, through: bool, desk: &mut Desk) {
    if more {
        let some = !desk.doc.chosen_sides().is_empty();
        let side = all.iter().find(|p| matches!(p, Pick::Side(..)));
        match (side, all.first()) {
            (Some(side), _) if some => side.take(desk, true),
            (_, Some(first)) if desk.doc.chosen().is_empty() && !some => first.take(desk, true),
            (_, Some(first)) if some => no_sides(desk, first.place()),
            (_, Some(first)) => select::choose(desk, first.place(), true),
            (_, None) => {}
        }
        desk.sides.last = None;
        return;
    }
    let next = next(all, through, desk);
    match next {
        Some(i) => all[i].take(desk, false),
        None => desk.doc.choose(&[]),
    }
    desk.sides.last = next.map(|i| (all.to_vec(), i));
}

pub fn under(view: &Flat, mouse: [f32; 2], desk: &Desk) -> Option<(Grip, Shape)> {
    let marks = marks(desk);
    let near = marks.iter().map(|m| (m, near_line(&m.sheets, view, mouse)));
    let near = near.filter(|n| n.1 <= select::REACH as f32);
    let (mark, _) = near.min_by(|a, b| a.1.total_cmp(&b.1))?;
    let (grip, _) = grips::wall_grip(desk, &mark.place, &mark.side)?;
    let Grip::Wall { out, .. } = &grip else {
        return None;
    };
    let (a, b, _) = view.kind.axes();
    let shape = if out[a].abs() > out[b].abs() {
        Shape::Across
    } else {
        Shape::Down
    };
    Some((grip, shape))
}

fn bounds(mark: &Mark) -> Option<Limits> {
    size::around(mark.sheets.iter().flat_map(|s| s.ring.iter().copied()))
}

pub fn middle(desk: &Desk) -> Option<P> {
    let marks = marks(desk);
    marks.last().and_then(bounds).map(size::middle)
}

fn flat_arrow(view: &Flat, at: [f32; 2], out: P) -> Option<([f32; 2], [f32; 2], bool)> {
    let (a, b, down) = view.kind.axes();
    let way = [out[a] as f32, (out[b] * down) as f32];
    let long = way[0].hypot(way[1]);
    if long < 0.3 {
        return None;
    }
    let room = view.area.shrink(8.0);
    let to = |far: f32| [0, 1].map(|i| at[i] + way[i] / long * far);
    let sign = if room.has(to(LONG)) || !room.has(to(-LONG)) {
        1.0
    } else {
        -1.0
    };
    Some((to(3.0 * sign), to(LONG * sign), sign < 0.0))
}

fn space_arrow(view: &Space, at: P, spot: [f32; 2], mark: &Mark, out: P) -> Option<[f32; 2]> {
    if dot(out, view.eye.ahead()).abs() > AHEAD {
        return Some([spot[0], spot[1] - LONG]);
    }
    let sight = Sight::Space(view);
    let long = sight.per(at)? * f64::from(ARM);
    let to = sight.spot(plus(at, mark.sheets.first()?.normal, long))?;
    let far = (to[0] - spot[0]).hypot(to[1] - spot[1]);
    (far >= LEAST).then_some(to)
}

fn is_open(view: &Space, at: P, desk: &Desk) -> bool {
    let from = view.eye.at;
    let way = plus(at, from, -1.0);
    let far = dot(way, way).sqrt();
    if far < 1.0 {
        return false;
    }
    let ray = way.map(|v| v / far);
    let shape = &desk.live.shape;
    let mut open = pick::wall(shape, from, ray).is_none_or(|hit| hit.far > far - 24.0);
    pick::leaves(shape, from, ray, |_, leaf, _, _| {
        open &= leaf > far - 24.0;
    });
    open
}

fn space_at(view: &Space, bounds: Limits, last: bool, desk: &Desk) -> Option<P> {
    let mid = size::middle(bounds);
    let spot = view.to_view(mid).filter(|p| view.area.shrink(20.0).has(*p));
    let key = (view.eye.at.map(f64::to_bits), mid.map(f64::to_bits));
    let version = desk.live.shape.stamp();
    let mut open = desk.sides.open.borrow_mut();
    if open.0 != version || open.1.len() > 4 * NAMED {
        *open = (version, HashMap::new());
    }
    let mut free = || {
        let seen = || is_open(view, mid, desk);
        *open.1.entry(key).or_insert_with(seen)
    };
    if spot.is_some() && free() {
        return Some(mid);
    }
    let (picks, off) = desk.grasp.filter(|_| last)?;
    let at = plus(mid, off, 1.0);
    let seen = view.to_view(at).is_some_and(|p| view.area.has(p));
    (picks == desk.doc.picks() && seen).then_some(at)
}

pub fn spots(sight: Sight, desk: &Desk) -> Vec<Spot> {
    if !matches!(sight, Sight::Space(_)) && (desk.tool != Tool::Select || !desk.arrows) {
        return vec![];
    }
    let marks = marks(desk);
    let mut out = vec![];
    let many = if marks.len() > NAMED {
        marks.len() - 1
    } else {
        0
    };
    for (i, mark) in marks.iter().enumerate().skip(many) {
        let grip = grips::wall_grip(desk, &mark.place, &mark.side);
        let Some((bounds, (grip, _))) = bounds(mark).zip(grip) else {
            continue;
        };
        let Grip::Wall { out: way, .. } = &grip else {
            continue;
        };
        let at = match sight {
            Sight::Space(view) => space_at(view, bounds, i + 1 == marks.len(), desk),
            Sight::Flat(_) => sight.anchor(bounds, desk),
        };
        let Some((at, spot)) = at.and_then(|at| Some((at, sight.spot(at)?))) else {
            continue;
        };
        let (at, form) = match sight {
            Sight::Flat(view) => match flat_arrow(view, spot, *way) {
                Some((from, to, _)) => (to, Form::Arrow(from)),
                None => continue,
            },
            Sight::Space(view) => {
                let to = space_arrow(view, at, spot, mark, *way).filter(|_| desk.arrows);
                to.map_or((spot, Form::Square), |to| (to, Form::Arrow(spot)))
            }
        };
        out.push(Spot {
            grip,
            at,
            form,
            shape: Shape::Hand,
        });
    }
    out
}

pub fn parts(sheet: &Sheet) -> Vec<Vec<P>> {
    let whole = || vec![sheet.ring.clone()];
    let high = |a: &usize, b: &usize| sheet.normal[*a].abs().total_cmp(&sheet.normal[*b].abs());
    let Some(deep) = (0..3).max_by(high).filter(|_| sheet.ring.len() > 4) else {
        return whole();
    };
    let (a, b) = ((deep + 1) % 3, (deep + 2) % 3);
    let ring: Vec<[f64; 2]> = sheet.ring.iter().map(|p| [p[a], p[b]]).collect();
    let (normal, level) = (sheet.normal, dot(sheet.normal, sheet.ring[0]));
    let lift = |[x, y]: [f64; 2]| {
        let mut p = [0.0; 3];
        (p[a], p[b]) = (x, y);
        p[deep] = (level - normal[a] * x - normal[b] * y) / normal[deep];
        p
    };
    match nxmap::convex_parts(&ring) {
        Some(all) => all
            .into_iter()
            .map(|part| part.into_iter().map(lift).collect())
            .collect(),
        None => whole(),
    }
}

pub fn flat_over(ui: &mut Ui, view: &Flat, desk: &Desk) {
    let marks = marks(desk);
    let (a, b, _) = view.kind.axes();
    let deep = 3 - a - b;
    let tint = colour::CHOSEN;
    for mark in marks.iter() {
        for sheet in &mark.sheets {
            let ring: Vec<[f32; 2]> = sheet.ring.iter().map(|p| view.to_view(*p)).collect();
            let faces = sheet.normal[deep].abs() > 0.5;
            if faces {
                for part in parts(sheet) {
                    let part: Vec<[f32; 2]> = part.iter().map(|p| view.to_view(*p)).collect();
                    ui.paint.shape(&part, thin(tint, 60));
                }
            }
            let wide = if faces { 1.0 } else { 3.0 };
            for (p, q) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                ui.paint.line(*p, *q, wide, tint);
            }
        }
    }
}

pub fn flat_names(ui: &mut Ui, view: &Flat, desk: &Desk) {
    let marks = marks(desk);
    if marks.len() > NAMED {
        return;
    }
    let (a, b, down) = view.kind.axes();
    for mark in marks.iter() {
        let at = bounds(mark).and_then(|b| Sight::Flat(view).anchor(b, desk));
        let Some([x, y]) = at.map(|at| view.to_view(at)) else {
            continue;
        };
        let words = said(desk, &mark.place, &mark.side);
        let half = (ui.whole(&words) + 6.0) / 2.0;
        let normal = mark.sheets.first().map_or([0.0; 3], |s| s.normal);
        let back = if is_air(&mark.place) { 1.0 } else { -1.0 };
        let way = [normal[a], normal[b] * down].map(|v| (v * back) as f32);
        let long = way[0].hypot(way[1]);
        let mut spot = [x, y];
        if long > 0.3 {
            let way = way.map(|v| v / long);
            let far = way[0].abs() * half + way[1].abs() * 8.0 + 8.0;
            spot = [x + way[0] * far, y + way[1] * far];
            let out = normal.map(|v| -v * back);
            if flat_arrow(view, [x, y], out).is_some_and(|a| a.2) {
                spot[0] += way[1].abs() * (half + 12.0);
                spot[1] += way[0].abs() * 20.0;
            }
        }
        let place = area(spot[0] - half, spot[1] - 8.0, half * 2.0, 15.0);
        if marks.len() == 1 || is_free(&place, &ui.tags) {
            ui.tag(spot, &words, colour::CHOSEN);
        }
    }
}

pub fn space_names(ui: &mut Ui, view: &Space, desk: &Desk) {
    let marks = marks(desk);
    if marks.len() > NAMED {
        return;
    }
    let sight = Sight::Space(view);
    for (i, mark) in marks.iter().enumerate() {
        let Some(bounds) = bounds(mark) else {
            continue;
        };
        let at = space_at(view, bounds, i + 1 == marks.len(), desk);
        if let Some([x, y]) = at.and_then(|at| sight.spot(at)) {
            let words = said(desk, &mark.place, &mark.side);
            ui.tag([x, y + 24.0], &words, colour::CHOSEN);
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Wall {
    pub place: Place,
    pub side: String,
    pub out: P,
    pub axis: Option<usize>,
    pub box_: Option<Limits>,
    ring: Vec<P>,
}

impl Wall {
    fn new(desk: &Desk, place: Place, side: &str, ring: Vec<P>, out: P) -> Wall {
        let axis = (0..3).find(|i| out[*i].abs() > 0.99);
        let row = desk.doc.row(&place);
        let limits = row.and_then(|r| size::limits(place.list, r));
        let cut = size::around(ring.iter().copied());
        let cut = cut.filter(|_| row.is_some_and(|r| r.get("corners").is_some()));
        let own = |((mut min, mut max), axis): (Limits, usize)| {
            if let Some((low, high)) = cut {
                for i in 0..3 {
                    if i != axis {
                        (min[i], max[i]) = (low[i], high[i]);
                    } else if out[i] > 0.0 {
                        max[i] = high[i];
                    } else {
                        min[i] = low[i];
                    }
                }
            }
            (min, max)
        };
        Wall {
            place,
            side: side.to_owned(),
            out,
            axis,
            box_: limits.zip(axis).map(own),
            ring,
        }
    }

    pub fn edges(&self) -> impl Iterator<Item = (P, P)> {
        let next = self.ring.iter().cycle().skip(1);
        self.ring.iter().copied().zip(next.copied())
    }

    pub fn way(&self) -> [i8; 3] {
        let mut way = [0; 3];
        if let Some(i) = self.axis {
            way[i] = if self.out[i] > 0.0 { 1 } else { -1 };
        }
        way
    }

    pub fn pushed(&self, far: f64) -> Option<Limits> {
        let ((mut min, mut max), i) = self.box_.zip(self.axis)?;
        if self.out[i] > 0.0 {
            max[i] = (max[i] + far).max(min[i] + 1.0);
        } else {
            min[i] = (min[i] - far).min(max[i] - 1.0);
        }
        Some((min, max))
    }

    pub fn gone(&self, desk: &Desk) -> Option<f64> {
        let few = Few::new(desk.doc.plan(), &[self.place]);
        let sheets = few.sheets(&self.place, &self.side);
        let now = &sheets.first()?.ring;
        let went = now.iter().zip(&self.ring);
        let went = went.map(|(p, q)| dot(plus(*p, *q, -1.0), self.out));
        let most = went.max_by(|a, b| a.abs().total_cmp(&b.abs()))?;
        (now.len() == self.ring.len()).then(|| most.round())
    }

    pub fn push(&self, plan: &mut Value, place: Place, far: f64) {
        if let Some(row) = rows::row_mut(plan, &place) {
            size::push(place.list, row, &self.side, self.out, far);
        }
    }
}

fn wall(desk: &Desk, few: &Few, place: Place, side: &str, out: P) -> Wall {
    let sheets = few.sheets(&place, side);
    let ring = sheets.first().map(|s| s.ring.clone()).unwrap_or_default();
    Wall::new(desk, place, side, ring, out)
}

pub fn pushed(desk: &Desk, place: Place, side: &str, out: P) -> Vec<Wall> {
    let few = Few::new(desk.doc.kept(), &[place]);
    let mut all = vec![wall(desk, &few, place, side, out)];
    let sides = desk.doc.chosen_sides();
    if sides.iter().any(|s| s.0 == place && s.1 == side) {
        let mut more = walls(desk);
        more.retain(|w| w.place != place || w.side != side);
        all.extend(more);
    }
    all
}

pub fn walls(desk: &Desk) -> Vec<Wall> {
    let few = Few::new(desk.doc.kept(), &places(desk));
    let one = |(place, side): &(Place, String)| {
        let (grip, _) = grips::wall_grip(desk, place, side)?;
        let Grip::Wall { out, .. } = grip else {
            return None;
        };
        Some(wall(desk, &few, *place, side, out))
    };
    desk.doc.chosen_sides().iter().filter_map(one).collect()
}

pub fn nudge(desk: &mut Desk, by: P) {
    let walls = walls(desk);
    let goes = |w: &Wall| {
        let far = dot(w.out, by);
        (far.abs() > 1e-6).then_some((w.clone(), far))
    };
    let goes: Vec<(Wall, f64)> = walls.iter().filter_map(goes).collect();
    if goes.is_empty() {
        desk.say("A wall goes in and out only. Use the arrow keys that lead there.");
        return;
    }
    let own = places(desk);
    let pins = near::pins(desk.doc.kept(), &own);
    desk.doc.sketch(&own, |plan| {
        for (wall, far) in &goes {
            wall.push(plan, wall.place, *far);
        }
        near::pin(plan, &pins);
    });
    let lost = breaks(desk);
    let title = title(desk);
    desk.doc.keep_on(&format!("Push {title}"));
    desk.say(&format!("{}{lost}", select::says(by)));
}

#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub texture: Option<String>,
    pub usual: Option<String>,
    pub own: bool,
    pub shift: [Option<f64>; 2],
    pub size: [Option<f64>; 2],
    pub turn: Option<f64>,
    pub glows: Option<Option<bool>>,
    pub finish: [Option<Option<u64>>; 2],
    pub emission: Option<Option<u16>>,
    pub sky: bool,
}

pub fn shows_sky(plan: &Value, place: &Place, side: &str) -> bool {
    let row = rows::row(plan, place);
    let from = row.and_then(|r| r.get("sky")).and_then(Value::as_f64);
    let Some(from) = from.filter(|_| place.list == "rooms") else {
        return false;
    };
    side == "ceiling" || from <= 0.0 && side != "floor"
}

fn same<T: PartialEq>(mut all: impl Iterator<Item = T>) -> Option<T> {
    let first = all.next()?;
    all.all(|v| v == first).then_some(first)
}

fn round(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

pub fn read(desk: &Desk) -> Look {
    let marks = marks(desk);
    let plan = desk.doc.plan();
    let entry = |m: &Mark| faces::entry(plan, &m.place, &m.side);
    let texture = |m: &Mark| {
        let own = entry(m).map(|e| rows::word(e, "texture").to_owned());
        own.filter(|w| !w.is_empty())
    };
    let usual = |m: &Mark| {
        let normal = m.sheets.first().map_or([1.0, 0.0, 0.0], |s| s.normal);
        faces::inherits(plan, &m.place, faces::part(normal)).unwrap_or_default()
    };
    let shift = |m: &Mark, i: usize| {
        let shift = entry(m).and_then(|e| rows::numbers::<2>(e.get("shift")));
        shift.unwrap_or_default()[i]
    };
    let size = |m: &Mark, i: usize| m.sheets.first().map(|s| round(s.lie.size[i]));
    let turn = |m: &Mark| entry(m).map_or(0.0, |e| size::value(e, "turn", 0.0));
    Look {
        texture: same(marks.iter().map(|m| texture(m).unwrap_or_else(|| usual(m)))),
        usual: same(marks.iter().map(usual)),
        own: marks.iter().any(|m| texture(m).is_some()),
        shift: [0, 1].map(|i| same(marks.iter().map(|m| shift(m, i)))),
        size: [0, 1].map(|i| same(marks.iter().map(|m| size(m, i))).flatten()),
        turn: same(marks.iter().map(turn)),
        emission: same(marks.iter().map(|m| {
            faces::entry(plan, &m.place, &m.side)
                .and_then(|v| v["emission"].as_u64())
                .map(|v| v as u16)
        })),
        glows: same(marks.iter().map(|m| faces::glows(plan, &m.place, &m.side))),
        finish: ["reflection", "roughness"].map(|key| {
            same(
                marks
                    .iter()
                    .map(|m| entry(m).and_then(|e| e.get(key)?.as_u64())),
            )
        }),
        sky: marks.iter().all(|m| shows_sky(plan, &m.place, &m.side)),
    }
}

pub fn shift_all(desk: &mut Desk, all: &[(Place, String)], to: [Option<f64>; 2]) {
    desk.doc.change_on("Shift the texture", |plan| {
        for (place, side) in all {
            let entry = faces::entry(plan, place, side);
            let mut entry = entry.cloned().unwrap_or_else(|| json!({}));
            let had = rows::numbers::<2>(entry.get("shift")).unwrap_or_default();
            let new = [0, 1].map(|i| to[i].unwrap_or(had[i]));
            entry["shift"] = json!(new.map(rows::number));
            if let Some(fields) = entry.as_object_mut().filter(|_| new == [0.0; 2]) {
                fields.remove("shift");
            }
            faces::put_entry(plan, place, side, entry);
        }
    });
}

pub fn set_shift(desk: &mut Desk, axis: usize, value: f64) {
    let mut to = [None; 2];
    to[axis] = Some(value);
    let all = desk.doc.chosen_sides().to_vec();
    shift_all(desk, &all, to);
}

fn lays(desk: &mut Desk, words: &str, lie: impl Fn(&Place, &Sheet) -> Lie) {
    let few = Few::new(desk.doc.kept(), &places(desk));
    let one = |(place, side, sheet): (Place, String, Sheet)| {
        let laid = few.laid(&sheet, &lie(&place, &sheet))?;
        Some((place, side, laid))
    };
    let sheets = texture::sheets(desk, &few).into_iter();
    let all: Vec<_> = sheets.filter_map(one).collect();
    desk.doc
        .change_on(words, |plan| texture::put_all(plan, all));
}

pub fn set_size(desk: &mut Desk, axis: usize, value: f64) {
    lays(desk, "Size of the texture", |_, sheet| {
        let mut size = sheet.lie.size;
        size[axis] = value.max(1.0);
        texture::sized(sheet, size)
    });
}

pub fn set_turn(desk: &mut Desk, value: f64) {
    let plan = desk.doc.kept().clone();
    lays(desk, "Turn the texture", |place, sheet| {
        let entry = faces::entry(&plan, place, &sheet.name);
        let was = entry.map_or(0.0, |e| size::value(e, "turn", 0.0));
        texture::rotated(sheet, value - was)
    });
}

pub fn set_finish(desk: &mut Desk, key: &str, value: Option<u8>) {
    let all = desk.doc.chosen_sides().to_vec();
    desk.doc.change("Change the reflection of a side", |plan| {
        for (place, side) in &all {
            faces::set_finish(plan, place, side, key, value);
        }
    });
}

pub fn set_emission(desk: &mut Desk, amount: Option<u16>) {
    let all = desk.doc.chosen_sides().to_vec();
    desk.doc.change("Change light from a surface", |plan| {
        for (place, side) in &all {
            faces::set_emission(plan, place, side, amount);
        }
    });
}

pub fn set_glows(desk: &mut Desk, on: Option<bool>) {
    let all = desk.doc.chosen_sides().to_vec();
    desk.doc.change("Change the glow of a side", |plan| {
        for (place, side) in &all {
            faces::set_glows(plan, place, side, on);
        }
    });
}

pub fn put_texture(desk: &mut Desk, texture: Option<&str>) {
    let all = desk.doc.chosen_sides().to_vec();
    let words = match texture {
        Some(texture) => format!("Put {texture} on"),
        None => "Back to the usual texture".into(),
    };
    let few = Few::new(desk.doc.kept(), &places(desk));
    let part = |place: &Place, side: &str| {
        let sheets = few.sheets(place, side);
        faces::part(sheets.first().map_or([1.0, 0.0, 0.0], |s| s.normal))
    };
    let every = |place: &Place| {
        let names = few.names(place).into_iter();
        let walls: Vec<(String, &'static str)> = names
            .map(|name| {
                let part = part(place, &name);
                (name, part)
            })
            .filter(|w| w.1 == "wall")
            .collect();
        let on = |w: &(String, &str)| all.iter().any(|s| s.0 == *place && s.1 == w.0);
        (is_air(place) && walls.len() > 1 && walls.iter().all(on)).then_some(walls)
    };
    let whole: Vec<(Place, Vec<(String, &'static str)>)> = places(desk)
        .iter()
        .filter_map(|p| Some((*p, every(p)?)))
        .collect();
    desk.doc.change(&words, |plan| {
        for (place, walls) in &whole {
            if let Some(texture) = texture {
                faces::put_whole(plan, place, "wall", walls, texture);
            }
        }
        for (place, side) in &all {
            let own = |w: &(Place, Vec<(String, &str)>)| {
                w.0 == *place && w.1.iter().any(|n| n.0 == *side)
            };
            match texture {
                Some(_) if whole.iter().any(own) => {}
                Some(texture) => faces::put(plan, place, (side, part(place, side)), texture),
                None => faces::take_off(plan, place, side),
            }
        }
    });
    let sky = all
        .iter()
        .any(|(place, side)| shows_sky(desk.doc.kept(), place, side));
    if sky {
        desk.say(&format!("{words}. The open sky hides it."));
    } else {
        desk.say(&words);
    }
}

fn copy(desk: &mut Desk) {
    let marks = marks(desk);
    let Some(mark) = marks.last() else {
        return;
    };
    let entry = faces::entry(desk.doc.kept(), &mark.place, &mark.side);
    let texture = mark.sheets.first().map(|s| s.texture.clone());
    desk.sides.copied = Some(Copied {
        texture: texture.unwrap_or_default(),
        entry: entry.cloned().unwrap_or_else(|| json!({})),
    });
    desk.work.clip.clear();
    let title = title_one(desk, &mark.place, &mark.side);
    let key = desk.key(Do::Paste).to_owned();
    desk.say(&format!(
        "Copied the look of {title}. Choose other walls, {key} puts it on."
    ));
}

fn paste(desk: &mut Desk, look: &Copied) {
    let all = desk.doc.chosen_sides().to_vec();
    if all.is_empty() {
        desk.say("This is the look of a wall. Choose the walls that get it.");
        return;
    }
    let few = Few::new(desk.doc.kept(), &places(desk));
    desk.doc.change("Copy the look", |plan| {
        for (place, side) in &all {
            faces::put_entry(plan, place, side, look.entry.clone());
            let sheets = few.sheets(place, side);
            let normal = sheets.first().map_or([1.0, 0.0, 0.0], |s| s.normal);
            if !look.texture.is_empty() {
                faces::put(plan, place, (side, faces::part(normal)), &look.texture);
            }
        }
    });
    desk.say(&match all.len() {
        1 => "1 side has the look now".into(),
        n => format!("{n} sides have the look now"),
    });
}

fn all_walls(desk: &mut Desk) {
    let chosen = desk.doc.chosen().iter().copied();
    let places: Vec<Place> = chosen.chain(places(desk)).collect();
    let few = Few::new(desk.doc.kept(), &places);
    let mut out = vec![];
    for place in &places {
        for side in all(desk, *place).iter() {
            let sheets = few.sheets(place, &side.name);
            if sheets.iter().any(|s| faces::part(s.normal) == "wall") {
                out.push((*place, side.name.clone()));
            }
        }
    }
    if out.is_empty() {
        desk.say("Choose a room or a block first. This takes all its walls.");
        return;
    }
    desk.tool = Tool::Select;
    desk.doc.choose_sides(&out);
}

pub fn go(desk: &mut Desk) {
    let marks = marks(desk);
    let all = marks.iter().filter_map(bounds).flat_map(|b| [b.0, b.1]);
    let Some(limits) = size::around(all) else {
        return;
    };
    view::fit(desk, limits, true);
    if let Some(sheet) = marks.last().and_then(|m| m.sheets.first()) {
        let own = marks.last().and_then(bounds).unwrap_or(limits);
        view::look_at_side(desk, own, sheet.normal);
    }
}

pub fn title_of(id: Do, desk: &Desk) -> Option<&'static str> {
    let rooms = places(desk).iter().all(|p| p.list == "rooms");
    let pick = |room: &'static str, thing: &'static str| Some(if rooms { room } else { thing });
    match id {
        Do::Paste if desk.sides.has_look() => Some("Put the look on"),
        _ if desk.doc.chosen_sides().is_empty() => None,
        Do::Copy => Some("Copy the look"),
        Do::Whole => pick("Choose the whole room", "Choose the whole thing"),
        Do::Hide => pick("Hide the whole room", "Hide the whole thing"),
        Do::Freeze => pick("Lock the whole room", "Lock the whole thing"),
        _ => None,
    }
}

pub fn order_of(id: Do, desk: &mut Desk) -> bool {
    if id == Do::Walls {
        draft::keep(desk);
        all_walls(desk);
        return true;
    }
    if id == Do::Paste
        && let Some(look) = desk.sides.copied.clone()
    {
        paste(desk, &look);
        return true;
    }
    if desk.doc.chosen_sides().is_empty() || desk.column.fresh.is_some() {
        return false;
    }
    let whole = whole_words(desk);
    let name = commands::of(id).name.trim_end_matches('.');
    match id {
        Do::Whole => choose_whole(desk),
        Do::Copy => copy(desk),
        Do::Cut | Do::Delete => {
            let what = if id == Do::Cut { "cut out" } else { "deleted" };
            let key = desk.key(id).to_owned();
            let part = subject(desk);
            desk.say(&format!(
                "{part} cannot be {what} alone. For all of {whole}, click it again and press {key}."
            ));
        }
        Do::Hide => {
            let all = places(desk);
            desk.doc.hide(&all);
            let key = desk.key(Do::ShowAll).to_owned();
            desk.say(&format!("All of {whole} is hidden. {key} shows it again."));
        }
        Do::Go => go(desk),
        Do::Turn
        | Do::FlipAcross
        | Do::FlipDeep
        | Do::Group
        | Do::Ungroup
        | Do::SameKind
        | Do::DropThings
        | Do::Repeat
        | Do::MoreConnect
        | Do::OpenScript => {
            desk.say(&format!(
                "{name}: this needs a whole thing. Click the wall again to take all of {whole}."
            ));
        }
        _ => return false,
    }
    true
}

pub fn tick(ui: &mut Ui, desk: &mut Desk) {
    let now = (desk.doc.version(), desk.doc.picks());
    if desk.sides.checked == now || desk.doc.chosen_sides().is_empty() || desk.doc.is_sketch() {
        return;
    }
    let old = desk.doc.chosen_sides().to_vec();
    let mut left = old.clone();
    left.retain(|(place, side)| all(desk, *place).iter().any(|s| s.name == *side));
    if left.is_empty() {
        choose_whole(desk);
        ui.again();
    } else if left.len() < old.len() {
        desk.doc.choose_sides(&left);
        ui.again();
    }
    desk.sides.checked = (desk.doc.version(), desk.doc.picks());
}

pub fn popup(desk: &Desk) -> Vec<crate::ui::Row> {
    commands::some(
        &[
            Do::Walls,
            Do::Whole,
            Do::Copy,
            Do::Paste,
            Do::PaintFacing,
            Do::Go,
            Do::Hide,
            Do::Freeze,
        ],
        desk,
    )
}

pub fn right_click(desk: &mut Desk, place: Place, side: Option<&str>) {
    if desk.doc.is_chosen(&place) {
        return;
    }
    let sides = desk.doc.chosen_sides();
    let on = |s: &(Place, String)| s.0 == place && Some(s.1.as_str()) == side;
    if sides.iter().any(on) {
        return;
    }
    match side {
        Some(side) if !sides.is_empty() => choose(desk, place, side, false),
        _ => select::choose(desk, place, false),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::doc::Doc;
    use crate::live::Shape;
    use std::fs;
    use std::sync::Arc;

    fn map(test: &str, run: impl FnOnce(&mut Desk)) {
        let root = std::env::temp_dir().join(format!("quarry-{test}-{}", std::process::id()));
        let folder = root.join("mod");
        fs::create_dir_all(&folder).unwrap();
        fs::write(
            folder.join("mod.txt"),
            include_str!("../../../examples/two_rooms/mod.txt"),
        )
        .unwrap();
        fs::write(folder.join("plan.json"), PLAN).unwrap();
        let mut desk = Desk {
            doc: Doc::at(root.join("home")),
            ..Desk::default()
        };
        desk.doc.open(&folder).unwrap();
        desk.live.shape = Arc::new(Shape {
            version: desk.doc.version(),
            plan: desk.doc.plan().clone(),
            geometry: nxmap::geometry(desk.doc.plan()),
            ..Shape::default()
        });
        run(&mut desk);
        desk.doc.end();
        fs::remove_dir_all(root).unwrap();
    }

    const PLAN: &str = r#"{
  "floor": "tile157", "wall": "tile514", "ceiling": "tile124",
  "start": {"at": [256, 0, 256], "angle": 0},
  "rooms": [
    {"name": "hall", "min": [0, 0, 0], "max": [512, 384, 512]},
    {"name": "ell", "bottom": 0, "top": 384,
     "corners": [[1024, 0], [2048, 0], [2048, 512], [1536, 512], [1536, 1024], [1024, 1024]]}
  ],
  "blocks": [{"min": [64, 0, 64], "max": [128, 64, 128]}]
}
"#;

    fn hall() -> Place {
        Place::row("rooms", 0)
    }

    fn ell() -> Place {
        Place::row("rooms", 1)
    }

    fn block() -> Place {
        Place::row("blocks", 0)
    }

    fn named(desk: &Desk) -> Vec<(Place, &str)> {
        let all = desk.doc.chosen_sides().iter();
        all.map(|s| (s.0, s.1.as_str())).collect()
    }

    #[test]
    fn sides_are_listed_with_words_for_people() {
        map("sides-listed", |desk| {
            let words = |place| -> Vec<String> {
                let all = all(desk, place);
                all.iter()
                    .map(|s| format!("{} {}", s.name, s.words))
                    .collect()
            };
            let want = [
                "north north wall",
                "east east wall",
                "south south wall",
                "west west wall",
                "floor floor",
                "ceiling ceiling",
            ];
            assert_eq!(words(hall()), want);
            assert_eq!(words(ell()).len(), 8);
            assert_eq!(words(ell())[2], "wall2 wall 3");
            assert_eq!(words(ell())[7], "ceiling ceiling");
            assert_eq!(words(block())[1], "east east side");
            assert_eq!(words(block())[4], "top top");
            assert!(words(Place::whole("start")).is_empty());
        });
    }

    #[test]
    fn the_second_click_takes_the_wall_and_the_third_the_room() {
        map("sides-lands", |desk| {
            desk.tool = Tool::Select;
            lands(desk, hall(), Some("north"), false);
            assert_eq!(desk.doc.chosen(), [hall()]);
            lands(desk, hall(), Some("north"), false);
            assert_eq!(named(desk), [(hall(), "north")]);
            assert!(desk.doc.chosen().is_empty());
            lands(desk, hall(), Some("east"), false);
            assert_eq!(named(desk), [(hall(), "east")]);
            lands(desk, ell(), Some("wall1"), true);
            assert_eq!(named(desk), [(hall(), "east"), (ell(), "wall1")]);
            lands(desk, hall(), Some("east"), true);
            assert_eq!(named(desk), [(ell(), "wall1")]);
            lands(desk, ell(), Some("wall1"), false);
            assert_eq!(desk.doc.chosen(), [ell()]);
            lands(desk, hall(), Some("floor"), false);
            assert_eq!(desk.doc.chosen(), [hall()]);
        });
    }

    #[test]
    fn clicks_on_the_plan_go_round_all_that_lies_there() {
        map("sides-clicks", |desk| {
            desk.tool = Tool::Select;
            let line = [
                Pick::Side(hall(), "east".into()),
                Pick::Whole(hall()),
                Pick::Side(ell(), "wall5".into()),
                Pick::Whole(ell()),
            ];
            clicks(&line, false, true, desk);
            assert_eq!(named(desk), [(hall(), "east")]);
            clicks(&line, false, true, desk);
            assert_eq!(desk.doc.chosen(), [hall()]);
            clicks(&line, false, true, desk);
            assert_eq!(named(desk), [(ell(), "wall5")]);
            clicks(&[Pick::Whole(hall())], false, true, desk);
            assert_eq!(desk.doc.chosen(), [hall()]);
            clicks(&[], false, true, desk);
            assert!(desk.doc.picks() == 0 || desk.doc.chosen().is_empty());
        });
    }

    #[test]
    fn chosen_walls_go_out_by_the_same_step() {
        map("sides-nudge", |desk| {
            desk.doc
                .choose_sides(&[(hall(), "west".into()), (ell(), "wall3".into())]);
            nudge(desk, [-64.0, 0.0, 0.0]);
            let rooms = &desk.doc.kept()["rooms"];
            assert_eq!(rooms[0]["min"], json!([-64, 0, 0]));
            assert_eq!(rooms[0]["max"], json!([512, 384, 512]));
            let ell = json!([
                [1024, 0],
                [2048, 0],
                [2048, 512],
                [1472, 512],
                [1472, 1024],
                [1024, 1024]
            ]);
            assert_eq!(rooms[1]["corners"], ell);
            assert_eq!(desk.doc.chosen_sides().len(), 2);
            desk.doc.undo();
            assert_eq!(desk.doc.kept()["rooms"][0]["min"], json!([0, 0, 0]));
        });
    }

    #[test]
    fn a_texture_stays_on_its_wall_and_all_walls_are_written_as_one() {
        map("sides-texture", |desk| {
            desk.doc.choose_sides(&[(hall(), "north".into())]);
            put_texture(desk, Some("tile315"));
            let room = desk.doc.kept()["rooms"][0].clone();
            assert_eq!(room["faces"], json!({"north": {"texture": "tile315"}}));
            put_texture(desk, Some("tile514"));
            assert!(desk.doc.kept()["rooms"][0].get("faces").is_none());
            all_walls(desk);
            assert_eq!(desk.doc.chosen_sides().len(), 4);
            put_texture(desk, Some("tile315"));
            let room = desk.doc.kept()["rooms"][0].clone();
            assert_eq!(room["wall"], json!("tile315"));
            assert!(room.get("faces").is_none());
            assert_eq!(read(desk).texture.as_deref(), Some("tile315"));
        });
    }

    #[test]
    fn a_look_is_copied_onto_other_walls() {
        map("sides-look", |desk| {
            desk.doc.choose_sides(&[(hall(), "north".into())]);
            put_texture(desk, Some("tile315"));
            set_shift(desk, 0, 32.0);
            set_turn(desk, 90.0);
            assert!(order_of(Do::Copy, desk));
            desk.doc
                .choose_sides(&[(ell(), "wall2".into()), (block(), "top".into())]);
            assert!(order_of(Do::Paste, desk));
            let plan = desk.doc.kept();
            let look = plan["rooms"][0]["faces"]["north"].clone();
            assert_eq!(look["texture"], json!("tile315"));
            assert_eq!(look["turn"], json!(90));
            assert_eq!(plan["rooms"][1]["faces"], json!({"wall2": look}));
            assert_eq!(plan["blocks"][0]["faces"], json!({"top": look}));
        });
    }

    #[test]
    fn delete_on_a_wall_leaves_the_room() {
        map("sides-delete", |desk| {
            let before = desk.doc.kept().clone();
            desk.doc.choose_sides(&[(hall(), "north".into())]);
            assert!(order_of(Do::Delete, desk));
            assert!(order_of(Do::Cut, desk));
            assert_eq!(desk.doc.kept(), &before);
            assert!(!desk.doc.is_unsaved());
            assert!(order_of(Do::Whole, desk));
            assert_eq!(desk.doc.chosen(), [hall()]);
            assert!(!order_of(Do::Delete, desk));
        });
    }

    #[test]
    fn choosing_and_saving_leaves_the_file_as_it_was() {
        map("sides-saved", |desk| {
            desk.doc.choose_sides(&[(hall(), "north".into())]);
            nudge(desk, [0.0, 0.0, -64.0]);
            desk.doc.undo();
            desk.doc.save().unwrap();
            let file = desk.doc.folder().unwrap().join("plan.json");
            assert_eq!(fs::read_to_string(file).unwrap(), PLAN);
        });
    }

    #[test]
    fn a_floor_with_corners_is_drawn_in_whole_pieces() {
        map("sides-parts", |desk| {
            let few = Few::new(desk.doc.plan(), &[ell()]);
            let area = |ring: &[P]| {
                let turn = ring.iter().zip(ring.iter().cycle().skip(1));
                let all: f64 = turn.map(|(p, q)| p[0] * q[2] - q[0] * p[2]).sum();
                (all / 2.0).abs()
            };
            let floor = few.sheets(&ell(), "floor");
            let pieces: f64 = floor.iter().flat_map(parts).map(|p| area(&p)).sum();
            assert_eq!(pieces, 1024.0 * 512.0 + 512.0 * 512.0);
        });
    }
}
