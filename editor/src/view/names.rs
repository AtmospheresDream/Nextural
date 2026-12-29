use super::plan::{self, Filled, Ground};
use super::{Flat, is_near};
use crate::desk::{Desk, Kind};
use crate::live::{Body, Shape};
use crate::look::{Tint, view as colour};
use crate::paint::{Area, area};
use crate::plan::{Class, Place, fields::key_of};
use crate::ui::Ui;
use std::collections::HashSet;

const HIGH: f32 = 15.0;
const NEAR: f32 = 14.0;
const MOST: usize = 60;
const TRIES: usize = 240;
const FAULT: u8 = 0;
const CHOSEN: u8 = 1;
const THING: u8 = 2;
const ROOM: u8 = 3;
const PICKUP: u8 = 4;

fn covers(tag: &Area, other: &Area) -> f32 {
    let both = tag.cross(other);
    both.w * both.h
}

pub fn is_free(tag: &Area, taken: &[Area]) -> bool {
    taken.iter().all(|t| covers(tag, t) <= 0.0)
}

fn spots(rank: u8, room: bool, box_: Area, seen: Area, [wide, high]: [f32; 2]) -> Vec<Area> {
    let at = |x: f32, y: f32| area(x.round(), y.round(), wide, high);
    let [x, y] = [
        box_.x + (box_.w - wide) / 2.0,
        box_.y + (box_.h - high) / 2.0,
    ];
    let ends = |a: Area| [a.x, a.x + a.w - wide, a.y, a.y + a.h - high];
    let mut out = vec![];
    let large = rank == ROOM || seen.w > wide * 2.0 && seen.h > high * 4.0;
    if room && large && seen.w > wide + 12.0 && seen.h > 24.0 {
        let [left, right, top, low] = ends(seen.shrink(5.0));
        out = vec![at(left, low), at(right, low), at(left, top), at(right, top)];
        if high > HIGH {
            out.push(at(f32::midpoint(left, right), low));
        }
    }
    let (near, far) = if rank == CHOSEN {
        (16.0, 34.0)
    } else {
        (5.0, 5.0)
    };
    let (low, over) = (box_.y + box_.h + near, box_.y - far - high);
    let [left, right] = [box_.x - 8.0 - wide, box_.x + box_.w + 8.0];
    let under = [at(x, low), at(box_.x, low), at(box_.x + box_.w - wide, low)];
    let beside = [at(right, y), at(left, y)];
    if rank == ROOM {
        let [_, _, top, low] = ends(box_.shrink(3.0));
        out.extend([at(right, top), at(left, top), at(right, low), at(left, low)]);
    }
    out.extend(under);
    out.extend(beside);
    out.push(at(x, over));
    if rank != ROOM {
        out.push(at(x, low + high + 2.0));
    }
    out
}

fn settle(all: &[Area], room: Area, taken: &[Area], things: &[Area]) -> Option<(Area, f32)> {
    let all = all
        .iter()
        .filter(|tag| tag.w <= room.w && tag.h <= room.h)
        .map(|tag| tag.kept_in(&room));
    let free = all.filter(|tag| is_free(tag, taken));
    let cost = |tag: Area| (tag, things.iter().map(|t| covers(&tag, t)).sum::<f32>());
    let mut best: Option<(Area, f32)> = None;
    for one in free.map(cost) {
        if best.is_none_or(|b| one.1 < b.1) {
            best = Some(one);
        }
    }
    best
}

fn rank(body: &Body, desk: &Desk, shape: &Shape, chosen: &HashSet<&Place>) -> Option<u8> {
    if Some(body.place) == desk.checks.at {
        Some(FAULT)
    } else if chosen.contains(&body.place) && chosen.len() <= 12 {
        Some(CHOSEN)
    } else if !desk.shown.names {
        None
    } else if body.class == Class::Enemy || key_of(&shape.plan, &body.place).is_some() {
        Some(THING)
    } else if body.class == Class::Item && body.place.list != "start" {
        Some(PICKUP)
    } else {
        (body.place.list == "rooms").then_some(ROOM)
    }
}

pub fn flat(
    ui: &mut Ui,
    view: &Flat,
    shape: &Shape,
    lag: [f64; 3],
    desk: &Desk,
    filled: Option<&Filled>,
) {
    let look = ui.look();
    let high = look.sizes.text + 3.0 + f32::from(u8::from(filled.is_some()));
    let shut = filled.map(|_| plan::shut(desk)).unwrap_or_default();
    ui.paint.clip(view.area);
    let around = desk.wire.as_ref().and_then(|w| w.around);
    let shown = super::shown(desk);
    let near = |b: &Body| shown.has(b.class) && is_near(around, view.kind, b);
    let chosen: HashSet<&Place> = desk.doc.chosen().iter().collect();
    let (a, b, down) = view.kind.axes();
    let mut things = vec![];
    let mut named = vec![];
    for body in &shape.bodies {
        let mut box_ = view.box_of(body.min, body.max);
        if chosen.contains(&body.place) {
            box_.x += (lag[a] * view.place.zoom) as f32;
            box_.y += (lag[b] * down * view.place.zoom) as f32;
        }
        let seen = box_.cross(&view.area);
        if seen.w <= 0.0 || seen.h <= 0.0 {
            continue;
        }
        let near = near(body);
        if near && matches!(body.class, Class::Enemy | Class::Item) {
            things.push(seen);
        }
        if let Some(rank) = rank(body, desk, shape, &chosen).filter(|r| *r < THING || near) {
            named.push((rank, box_, seen, body.place));
        }
    }
    named.sort_by_key(|n| n.0);
    let head = ui.whole(view.kind.name()) + 24.0;
    let tall = if filled.is_some() { 28.0 } else { 18.0 };
    ui.tags.push(area(view.area.x, view.area.y, head, tall));
    ui.tags.extend(&desk.tour.covers);
    let (mut count, mut tries) = (0, 0);
    for (rank, box_, seen, place) in named {
        if rank == FAULT {
            ui.paint.ring(box_.shrink(-6.0), 3.0, colour::FAULT);
        }
        let Some(title) = shape.titles.get(&place) else {
            continue;
        };
        if rank >= THING
            && (count >= MOST
                || tries >= TRIES
                || filled.is_some() && rank != ROOM && box_.w.max(box_.h) < NEAR
                || if rank == PICKUP {
                    view.kind != Kind::Top
                } else {
                    box_.w.max(box_.h) <= 10.0
                })
        {
            continue;
        }
        tries += 1;
        let key = key_of(&shape.plan, &place);
        let keyed = key.map(|key| format!("{title}, {} key", ["red", "green", "blue"][key]));
        let title = keyed.as_deref().unwrap_or(title);
        let wide = ui.whole(title) + 6.0;
        let mut all = spots(rank, place.list == "rooms", box_, seen, [wide, high]);
        if let Some(filled) = filled.filter(|_| rank == ROOM) {
            all.retain(|tag| filled.ground(view, tag.kept_in(&view.area)) != Ground::Both);
        }
        let tag = match settle(&all, view.area, &ui.tags, &things) {
            Some((tag, over)) if rank < THING || over < wide * HIGH / 6.0 => tag,
            _ => continue,
        };
        count += 1;
        let tint = match (rank, key) {
            (FAULT, _) => colour::FAULT,
            (CHOSEN, _) => colour::CHOSEN,
            (THING, Some(key)) => colour::KEYS[key],
            (PICKUP, _) => colour::ITEM,
            (THING, None) => colour::ENEMY_NAME,
            _ => colour::NAME,
        };
        let Some(filled) = filled else {
            ui.tag([tag.x + wide / 2.0, tag.y + 8.0], title, tint);
            continue;
        };
        ui.tags.push(tag);
        let ground = filled.ground(view, tag);
        let tint = match (rank, ground) {
            (ROOM, Ground::Rock) => look.plan.out_name,
            (ROOM, _) => look.plan.name,
            _ => tint,
        };
        if rank != ROOM {
            ui.paint.fill(tag, look.plan.room);
        }
        ui.say([tag.x + 3.0, tag.y + 1.0], title, tint);
        if shut.contains(&place) {
            no_way(ui, view, tag, tint);
        }
    }
    ui.paint.unclip();
}

fn no_way(ui: &mut Ui, view: &Flat, name: Area, tint: Tint) {
    let words = "No way in yet";
    let tag = area(name.x, name.y - name.h, ui.whole(words) + 6.0, name.h);
    if is_free(&tag, &ui.tags) && tag.cross(&view.area) == tag {
        ui.tags.push(tag);
        ui.say([tag.x + 3.0, tag.y + 1.0], words, tint);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_name_goes_where_nothing_else_is_and_stays_in_the_view() {
        let room = area(0.0, 0.0, 400.0, 300.0);
        let find = |rank, box_: Area, taken: &[Area], things: &[Area]| {
            let all = spots(rank, rank == ROOM, box_, box_.cross(&room), [60.0, HIGH]);
            settle(&all, room, taken, things)
        };
        let small = area(100.0, 100.0, 20.0, 20.0);
        let (first, _) = find(THING, small, &[], &[]).unwrap();
        assert_eq!((first.x, first.y), (80.0, 125.0), "below it");
        let (second, over) = find(THING, small, &[first], &[small]).unwrap();
        assert!(is_free(&second, &[first, small]) && over == 0.0);
        let (third, _) = find(THING, small, &[], &[area(60.0, 122.0, 100.0, 20.0)]).unwrap();
        assert!(third.y < 122.0 - HIGH, "not on another thing: {third:?}");
        assert!(find(THING, small, &[room], &[]).is_none());
        assert!(find(CHOSEN, small, &[room], &[]).is_none());
        assert!(settle(&[room], small, &[], &[]).is_none());
        let edge = area(-10.0, 285.0, 20.0, 20.0);
        let (kept, _) = find(THING, edge, &[], &[]).unwrap();
        assert_eq!((kept.x, kept.y + kept.h), (0.0, 300.0));
        let large = area(-500.0, -500.0, 700.0, 700.0);
        let (inside, _) = find(ROOM, large, &[], &[]).unwrap();
        assert_eq!(
            (inside.x, inside.y),
            (5.0, 180.0),
            "in the part that is seen"
        );
    }
}
