use crate::plan::kinds::{self, Group, KINDS};
use crate::plan::near::{self, ROCK, Room};
use crate::plan::size::{Limits, middle};
use crate::plan::{Place, faces, links, rows};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const SQUARE: f64 = 64.0;
pub const LEAST: f64 = 6.0 * SQUARE;
pub const NEAR: f64 = 6.0 * SQUARE;
const BOX: [f64; 2] = [16.0 * SQUARE, 12.0 * SQUARE];
const HIGH: f64 = 384.0;
const OFF: f64 = 24.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Target {
    Pull(Limits),
    Spot([f64; 3]),
    Look([f64; 3], [f64; 3]),
    Wall(Limits),
    Carry(Limits, Limits),
    Body(Place),
}

pub fn kind(name: &str) -> Option<usize> {
    KINDS.iter().position(|k| k.kind == name || k.list == name)
}

pub fn wide(limits: Limits, axis: usize) -> f64 {
    limits.1[axis] - limits.0[axis]
}

pub fn fits(limits: Limits) -> bool {
    wide(limits, 0) >= LEAST && wide(limits, 2) >= LEAST
}

pub fn room_at(plan: &Value, at: [f64; 3]) -> Option<Room> {
    let holds = |r: &Room| {
        let (min, max) = r.limits;
        [0, 2]
            .iter()
            .all(|i| at[*i] >= min[*i] && at[*i] <= max[*i])
            && at[1] >= min[1] - 1.0
            && at[1] <= max[1] + 1.0
    };
    near::rooms(plan).into_iter().find(holds)
}

pub fn spot(plan: &Value, list: &str) -> Option<[f64; 3]> {
    rows::numbers(plan.get(list)?.get("at"))
}

fn list<'a>(plan: &'a Value, name: &str) -> impl Iterator<Item = (usize, &'a Value)> {
    let rows = plan.get(name).and_then(Value::as_array);
    rows.into_iter().flatten().enumerate()
}

fn of_group(plan: &Value, group: Group) -> Vec<(Place, [f64; 3])> {
    let own = |row: &Value| {
        let known = KINDS.iter().find(|k| k.kind == rows::word(row, "kind"));
        known.is_some_and(|k| k.group == group)
    };
    let rows = list(plan, "actors").filter(|(_, row)| own(row));
    rows.filter_map(|(i, row)| Some((Place::row("actors", i), rows::numbers(row.get("at"))?)))
        .collect()
}

fn enemies(plan: &Value) -> Vec<(Place, [f64; 3])> {
    let mut all = of_group(plan, Group::Enemies);
    let foe = |row: &Value| rows::word(row, "kind").starts_with("beast_") && kinds::hostile(row);
    all.retain(|(place, _)| rows::row(plan, place).is_some_and(foe));
    all
}

pub fn enemy(plan: &Value) -> Option<(Place, [f64; 3])> {
    enemies(plan).pop()
}

pub fn first(plan: &Value) -> Option<Room> {
    let start = spot(plan, "start").and_then(|at| room_at(plan, at));
    let large = || near::rooms(plan).into_iter().find(|r| fits(r.limits));
    start
        .or_else(large)
        .or_else(|| near::rooms(plan).into_iter().next())
}

pub fn door(plan: &Value) -> Option<Place> {
    let known = |row: &Value| {
        ["from", "to"]
            .iter()
            .all(|k| rows::room(plan, rows::word(row, k)).is_some())
    };
    let mut doors = list(plan, "doors").filter(|(_, row)| known(row));
    doors.next().map(|(i, _)| Place::row("doors", i))
}

pub fn second(plan: &Value) -> Option<Room> {
    let own = first(plan)?;
    let row = rows::row(plan, &door(plan)?)?;
    let names = ["from", "to"].map(|k| rows::word(row, k));
    let other = |r: &Room| r.name != own.name && names.contains(&r.name.as_str());
    near::rooms(plan).into_iter().find(other)
}

pub fn waits(plan: &Value) -> bool {
    let foes = enemies(plan);
    let is_foe = |at: &Place| foes.iter().any(|f| f.0 == *at);
    list(plan, "doors").any(|(i, _)| {
        let into = links::into(plan, &Place::row("doors", i));
        into.iter().any(|l| is_foe(&l.at))
    })
}

pub fn lamp(plan: &Value) -> Option<Place> {
    let own = first(plan).map(|r| r.place);
    let near = |row: &Value| {
        let at = rows::numbers(row.get("at"));
        own.is_some() && at.and_then(|at| room_at(plan, at)).map(|r| r.place) == own
    };
    let near = list(plan, "lights").find(|(_, row)| near(row));
    let any = near.or_else(|| list(plan, "lights").next());
    any.map(|(i, _)| Place::row("lights", i))
}

pub fn lamps(plan: &Value) -> Vec<f64> {
    let power = |(_, row): (usize, &Value)| row.get("power").and_then(Value::as_f64);
    let all = list(plan, "lights").map(power);
    all.map(|p| p.unwrap_or(1.0)).collect()
}

pub fn is_coloured(row: &Value) -> bool {
    let tint = rows::numbers::<3>(row.get("color")).unwrap_or([1.0; 3]);
    let (low, high) = tint
        .iter()
        .fold((f64::MAX, 0.0), |(l, h), v| (v.min(l), v.max(h)));
    high - low > 0.25
}

pub type Looks = BTreeMap<String, Vec<String>>;

pub fn looks(plan: &Value) -> Looks {
    let mut out = Looks::new();
    for part in ["rooms", "blocks", "doors"] {
        for (i, row) in list(plan, part) {
            let name = rows::word(row, "name");
            let seen = match part {
                "rooms" => walls(plan, i, row),
                _ => faces::names(row),
            };
            out.insert(format!("{part} {i} {name}"), seen);
        }
    }
    out
}

fn walls(plan: &Value, at: usize, row: &Value) -> Vec<String> {
    let place = Place::row("rooms", at);
    let whole = ["wall", "floor", "ceiling"].map(|p| faces::inherits(plan, &place, p));
    let mut out: Vec<String> = whole.map(Option::unwrap_or_default).into();
    let sides = row.get("faces").and_then(Value::as_object);
    for (side, face) in sides.into_iter().flatten() {
        let own = rows::word(face, "texture");
        if !own.is_empty() {
            out.push(format!("{side} {own}"));
        }
    }
    out
}

fn is_papered(plan: &Value, old: &Looks) -> bool {
    let new = looks(plan);
    old.iter()
        .any(|(k, was)| new.get(k).is_some_and(|n| n != was))
}

pub fn is_done(word: &str, plan: &Value, looks: &Looks) -> bool {
    let inside = |at: Option<[f64; 3]>| at.and_then(|at| room_at(plan, at));
    match word {
        "room" => near::rooms(plan).iter().any(|r| fits(r.limits)),
        "light" => list(plan, "lights").any(|(_, r)| inside(rows::numbers(r.get("at"))).is_some()),
        "start" => inside(spot(plan, "start")).is_some(),
        "exit" => spot(plan, "exit").is_some(),
        "gun" => !of_group(plan, Group::Weapons).is_empty(),
        "enemy" => enemy(plan).is_some(),
        "second" => second(plan).is_some(),
        "moves" => match (inside(spot(plan, "start")), inside(spot(plan, "exit"))) {
            (Some(start), Some(exit)) => start.place != exit.place,
            _ => false,
        },
        "foe" => enemy(plan).is_some(),
        "opens" => waits(plan),
        "walls" => is_papered(plan, looks),
        "colour" => list(plan, "lights").any(|(_, row)| is_coloured(row)),
        _ => false,
    }
}

pub fn can(word: &str, plan: &Value) -> bool {
    match word {
        "moves" => spot(plan, "exit").is_some() && exit_next(plan).is_some(),
        "opens" => enemy(plan).is_some() && door(plan).is_some(),
        "bright" | "undo" | "colour" => lamp(plan).is_some(),
        _ => true,
    }
}

pub fn print(word: &str, plan: &Value) -> Value {
    let keys: &[&str] = match word {
        "room" | "second" => &["rooms", "doors"],
        "light" | "bright" | "undo" | "colour" => &["lights"],
        "start" => &["start"],
        "exit" | "moves" => &["exit"],
        "gun" | "enemy" | "foe" => &["actors"],
        "opens" => &["doors", "actors"],
        "walls" => &["rooms", "blocks", "doors", "wall", "floor", "ceiling"],
        _ => &[],
    };
    keys.iter()
        .map(|k| plan.get(*k).cloned().unwrap_or(json!(null)))
        .collect()
}

fn even(value: f64) -> f64 {
    (value / SQUARE).round() * SQUARE
}

fn long(limits: Limits) -> usize {
    if wide(limits, 0) >= wide(limits, 2) {
        0
    } else {
        2
    }
}

pub fn far_side(limits: Limits, from: [f64; 3]) -> (usize, bool) {
    let far = |(axis, up): (usize, bool)| {
        if up {
            limits.1[axis] - from[axis]
        } else {
            from[axis] - limits.0[axis]
        }
    };
    let all = [(0, true), (2, true), (0, false), (2, false)];
    let best = all
        .into_iter()
        .reduce(|a, b| if far(b) > far(a) { b } else { a });
    best.unwrap_or((0, true))
}

pub fn angle((axis, up): (usize, bool)) -> f64 {
    match (axis, up) {
        (0, true) => 270.0,
        (0, false) => 90.0,
        (_, true) => 180.0,
        (_, false) => 0.0,
    }
}

fn on_floor(limits: Limits) -> [f64; 3] {
    let mut out = middle(limits);
    out[1] = limits.0[1];
    out
}

pub fn start_in(limits: Limits) -> [f64; 3] {
    let axis = long(limits);
    let mut out = on_floor(limits).map(even);
    out[1] = limits.0[1];
    out[axis] = even(limits.0[axis] + (wide(limits, axis) * 0.2).min(2.0 * SQUARE));
    out
}

fn beside_wall(limits: Limits, (axis, up): (usize, bool), off: f64) -> [f64; 3] {
    let mut out = on_floor(limits);
    let across = 2 - axis;
    out[across] = even(out[across]);
    out[axis] = if up {
        limits.1[axis] - off
    } else {
        limits.0[axis] + off
    };
    out
}

fn strip(limits: Limits, side: (usize, bool)) -> Limits {
    let at = beside_wall(limits, side, SQUARE / 2.0);
    let across = 2 - side.0;
    let half = (2.0 * SQUARE).min(wide(limits, across) / 2.0);
    let (mut min, mut max) = (at, at);
    (min[across], max[across]) = (at[across] - half, at[across] + half);
    (min[side.0], max[side.0]) = (at[side.0] - SQUARE / 2.0, at[side.0] + SQUARE / 2.0);
    (min, max)
}

pub fn towards(from: [f64; 3], (axis, up): (usize, bool), by: f64) -> [f64; 3] {
    let mut out = from;
    out[axis] += if up { by } else { -by };
    out
}

pub struct Spots {
    pub start: [f64; 3],
    pub exit: [f64; 3],
    pub wall: Limits,
    pub gun: [f64; 3],
    pub enemy: [f64; 3],
    pub looks: f64,
    pub back: f64,
}

pub fn spots(plan: &Value) -> Option<Spots> {
    let room = first(plan)?;
    let limits = room.limits;
    let start =
        spot(plan, "start").filter(|at| room_at(plan, *at).is_some_and(|r| r.place == room.place));
    let start = start.unwrap_or_else(|| start_in(limits));
    let side = far_side(limits, start);
    let exit = beside_wall(limits, side, OFF);
    let way = (exit[side.0] - start[side.0]).abs();
    let ahead = |by: f64| {
        let at = towards(start, side, by);
        [even(at[0]), limits.0[1], even(at[2])]
    };
    let mut enemy = ahead((way - 3.5 * SQUARE).max(way * 0.7));
    enemy[2 - side.0] = even(start[2 - side.0]);
    Some(Spots {
        start,
        exit,
        wall: strip(limits, side),
        gun: ahead((3.0 * SQUARE).min(way * 0.35)),
        enemy,
        looks: angle(side),
        back: angle((side.0, !side.1)),
    })
}

pub fn beside(plan: &Value) -> Limits {
    let floor = |x: f64, z: f64, y: f64, w: f64, d: f64| ([x, y, z], [x + w, y + HIGH, z + d]);
    let Some(room) = first(plan) else {
        return floor(-BOX[0] / 2.0, -BOX[1] / 2.0, 0.0, BOX[0], BOX[1]);
    };
    let (min, max) = room.limits;
    let w = wide(room.limits, 0).clamp(LEAST, BOX[0]);
    let d = wide(room.limits, 2).clamp(LEAST, BOX[1]);
    let all = [
        floor(max[0] + ROCK, min[2], min[1], w, d),
        floor(min[0] - ROCK - w, min[2], min[1], w, d),
        floor(min[0], max[2] + ROCK, min[1], w, d),
        floor(min[0], min[2] - ROCK - d, min[1], w, d),
    ];
    let others = near::rooms(plan);
    let free = |own: &Limits| {
        others.iter().all(|r| {
            [0, 2]
                .iter()
                .any(|i| own.1[*i] + ROCK <= r.limits.0[*i] || own.0[*i] - ROCK >= r.limits.1[*i])
        })
    };
    let first = all[0];
    all.into_iter().find(free).unwrap_or(first)
}

pub fn exit_next(plan: &Value) -> Option<([f64; 3], f64, Limits)> {
    let (own, next) = (first(plan)?, second(plan)?);
    let side = far_side(next.limits, on_floor(own.limits));
    let at = beside_wall(next.limits, side, OFF);
    Some((at, angle((side.0, !side.1)), strip(next.limits, side)))
}

pub fn around(at: [f64; 3], half: f64) -> Limits {
    (
        [at[0] - half, at[1], at[2] - half],
        [at[0] + half, at[1], at[2] + half],
    )
}

pub fn is_quick(plan: &Value) -> bool {
    let (Some(start), Some((_, foe))) = (spot(plan, "start"), enemy(plan)) else {
        return false;
    };
    let far = (start[0] - foe[0]).hypot(start[2] - foe[2]);
    let room = first(plan).map_or(0.0, |r| wide(r.limits, 0).max(wide(r.limits, 2)));
    far < NEAR && room > 1.5 * NEAR
}

#[cfg(test)]
mod tests {
    use super::*;

    fn done(plan: &Value, looks: &Looks) -> Vec<&'static str> {
        let words = [
            "room", "light", "start", "exit", "gun", "enemy", "second", "moves", "opens", "walls",
            "colour",
        ];
        let done = |w: &&str| is_done(w, plan, looks);
        words.into_iter().filter(done).collect()
    }

    fn whole() -> Value {
        json!({
            "wall": "tile514",
            "rooms": [{"name": "room 1", "min": [-512, 0, -384], "max": [512, 384, 384]}],
            "lights": [{"at": [0, 320, 0], "color": [1, 0.94, 0.82]}],
            "start": {"at": [-384, 0, 0], "angle": 270},
            "exit": {"at": [488, 0, 0], "angle": 90},
            "actors": [
                {"kind": "gun_shotgun", "at": [-192, 0, 0]},
                {"kind": "beast_brute", "at": [256, 0, 0]}
            ]
        })
    }

    #[test]
    fn each_step_is_seen_in_the_map_and_in_nothing_else() {
        let plan = whole();
        let looks = super::looks(&plan);
        let first = ["room", "light", "start", "exit", "gun", "enemy"];
        assert_eq!(done(&plan, &looks), first);
        assert!(done(&json!({}), &Looks::new()).is_empty());
        let mut far = plan.clone();
        far["lights"][0]["at"] = json!([4000, 0, 0]);
        far["start"]["at"] = json!([4000, 0, 0]);
        far["actors"][1]["set"] = json!({"value": -9});
        assert_eq!(done(&far, &looks), ["room", "exit", "gun"]);
        far["rooms"][0]["max"] = json!([-256, 384, 384]);
        assert!(!is_done("room", &far, &looks));
        let mut more = plan;
        more["lights"][0]["color"] = json!([1, 0.5, 0.2]);
        more["rooms"][0]["wall"] = json!("tile514");
        assert!(!is_done("walls", &more, &looks));
        more["rooms"][0]["faces"] = json!({"north": {"texture": "tile157"}});
        assert!(is_done("walls", &more, &looks));
        more["rooms"][0]["faces"] = json!({});
        more["rooms"][0]["wall"] = json!("tile157");
        assert!(is_done("colour", &more, &looks) && is_done("walls", &more, &looks));
    }

    #[test]
    fn the_second_room_goes_to_a_free_side_with_a_door_of_rock_between() {
        let mut plan = whole();
        let (min, max) = beside(&plan);
        assert_eq!(
            (min[0], max[0], min[2]),
            (512.0 + ROCK, 1536.0 + ROCK, -384.0)
        );
        let next = |min: [i32; 3], max: [i32; 3]| {
            let own = json!({"name": "room 1", "min": [-512, 0, -384], "max": [512, 384, 384]});
            json!([own, {"name": "room 2", "min": min, "max": max}])
        };
        plan["rooms"] = next([700, 0, 0], [900, 384, 300]);
        assert_eq!(beside(&plan).1[0], -512.0 - ROCK);
        plan["rooms"] = next([640, 0, -384], [1664, 384, 384]);
        let looks = super::looks(&plan);
        assert!(!is_done("second", &plan, &looks) && exit_next(&plan).is_none());
        plan["doors"] = json!([{"from": "room 1", "to": "room 2"}]);
        assert!(is_done("second", &plan, &looks) && !is_done("moves", &plan, &looks));
        let Some((at, angle, _)) = exit_next(&plan) else {
            unreachable!()
        };
        assert_eq!((at, angle), ([1640.0, 0.0, 0.0], 90.0));
        plan["exit"]["at"] = json!(at);
        assert!(is_done("moves", &plan, &looks));
    }

    #[test]
    fn start_gun_enemy_and_exit_stand_in_one_line() {
        let wide = json!([{"min": [-512, 0, -384], "max": [512, 384, 384]}]);
        let deep = json!([{"min": [0, 64, 0], "max": [400, 384, 900]}]);
        for (rooms, axis) in [(wide, 0), (deep, 2)] {
            let plan = json!({ "rooms": rooms });
            let Some(s) = spots(&plan) else {
                unreachable!()
            };
            let all = [s.start, s.gun, s.enemy, s.exit];
            let floor = first(&plan).map(|r| r.limits.0[1]);
            assert!(all.iter().all(|p| Some(p[1]) == floor), "{all:?}");
            assert!(all.windows(2).all(|p| p[0][axis] < p[1][axis]), "{all:?}");
            let across = 2 - axis;
            assert!(
                all.iter()
                    .all(|p| (p[across] - s.start[across]).abs() < 1.0),
                "{all:?}"
            );
            assert_eq!(s.looks, if axis == 0 { 270.0 } else { 180.0 });
        }
    }

    #[test]
    fn an_enemy_close_to_the_start_is_quick() {
        let mut plan = whole();
        assert!(!is_quick(&plan));
        plan["actors"][1]["at"] = json!([-192, 0, 64]);
        assert!(is_quick(&plan));
    }
}
