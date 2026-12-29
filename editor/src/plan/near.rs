use super::rows::{self, word};
use super::size::{self, Limits};
use nxmap::Place;
use serde_json::{Value, json};

pub const ROCK: f64 = 128.0;
pub const THIN: f64 = 32.0;
const REACH: f64 = 640.0;
const STEP: f64 = 32.0;
const TREAD: f64 = 24.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    pub place: Place,
    pub name: String,
    pub limits: Limits,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gap {
    pub room: Room,
    pub axis: usize,
    pub up: bool,
    pub far: f64,
}

impl Gap {
    pub fn walk(&self, own: Limits) -> f64 {
        self.far + (self.room.limits.0[1] - own.0[1]).abs()
    }
}

pub fn rooms(plan: &Value) -> Vec<Room> {
    let all = plan.get("rooms").and_then(Value::as_array);
    let all = all.into_iter().flatten().enumerate();
    all.filter_map(|(i, row)| {
        Some(Room {
            place: Place::row("rooms", i),
            name: word(row, "name").to_owned(),
            limits: size::limits("rooms", row)?,
        })
    })
    .collect()
}

fn shared(a: Limits, b: Limits, axis: usize) -> f64 {
    a.1[axis].min(b.1[axis]) - a.0[axis].max(b.0[axis])
}

pub fn gaps(rooms: &[Room], own: Limits) -> Vec<Gap> {
    let mut out = vec![];
    for room in rooms {
        for axis in 0..3 {
            if (0..3).any(|i| i != axis && shared(own, room.limits, i) <= 0.0) {
                continue;
            }
            for up in [false, true] {
                let far = if up {
                    room.limits.0[axis] - own.1[axis]
                } else {
                    own.0[axis] - room.limits.1[axis]
                };
                if far >= 0.0 {
                    out.push(Gap {
                        room: room.clone(),
                        axis,
                        up,
                        far,
                    });
                }
            }
        }
    }
    out.sort_by(|a, b| a.far.total_cmp(&b.far));
    out
}

pub fn joined(rooms: &[Room], own: Limits) -> Vec<String> {
    let open = |room: &&Room| {
        let deep: Vec<f64> = (0..3).map(|i| shared(own, room.limits, i)).collect();
        deep.iter().all(|d| *d >= 0.0) && deep.iter().filter(|d| **d == 0.0).count() < 2
    };
    rooms.iter().filter(open).map(|r| r.name.clone()).collect()
}

pub fn keeps(rooms: &[Room], own: Limits, ways: [i8; 3], rock: f64) -> Limits {
    let (mut min, mut max) = own;
    for (axis, way) in ways.into_iter().enumerate().filter(|w| w.1 != 0) {
        for room in rooms {
            if (0..3).any(|i| i != axis && shared((min, max), room.limits, i) <= 0.0) {
                continue;
            }
            let (low, high) = (room.limits.0[axis], room.limits.1[axis]);
            let near = |far: f64| far > -rock / 2.0 && far < rock;
            if way > 0 && near(low - max[axis]) && low - rock > min[axis] {
                max[axis] = low - rock;
            } else if way < 0 && near(min[axis] - high) && high + rock < max[axis] {
                min[axis] = high + rock;
            }
        }
    }
    (min, max)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    Door,
    Gate,
    Opening,
    Window,
    Balcony,
}

pub const WAYS: [Way; 5] = [
    Way::Door,
    Way::Gate,
    Way::Opening,
    Way::Window,
    Way::Balcony,
];

#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub list: &'static str,
    pub row: Value,
    pub limits: Limits,
    pub kind: Way,
}

fn whole(row: &Value) -> bool {
    row.get("min").is_some()
}

pub fn link(
    plan: &Value,
    a: &Room,
    b: &Room,
    at: Option<[f64; 3]>,
    kind: Way,
    told: &std::collections::BTreeSet<i64>,
) -> Option<Link> {
    let gap = gaps(std::slice::from_ref(b), a.limits)
        .into_iter()
        .find(|g| g.axis != 1 && g.far > 0.0)?;
    let side = 2 - gap.axis;
    let low = a.limits.0[side].max(b.limits.0[side]);
    let high = a.limits.1[side].min(b.limits.1[side]);
    let floors = [a.limits.0[1], b.limits.0[1]];
    let roof = a.limits.1[1].min(b.limits.1[1]);
    let foot = floors[0].max(floors[1]);
    let climb = (floors[0] - floors[1]).abs();
    let kind = match kind {
        Way::Window | Way::Balcony => kind,
        _ if climb == 0.0 => kind,
        _ if gap.far >= (climb / STEP).ceil() * TREAD => Way::Opening,
        _ => Way::Balcony,
    };
    let (list, usual, least): (_, f64, f64) = match kind {
        Way::Door | Way::Gate => ("doors", 256.0, 100.0),
        Way::Opening => ("corridors", 256.0, 176.0),
        Way::Window => ("windows", 160.0, 16.0),
        Way::Balcony => ("windows", 256.0, 100.0),
    };
    let wide = (high - low).min(256.0);
    let sill = if kind == Way::Window { 72.0 } else { 0.0 };
    let tall = usual.min(roof - foot - sill);
    if wide < 80.0 || tall < least {
        return None;
    }
    let mid = f64::midpoint(low, high).round();
    let across = at.map_or(mid, |p| {
        let (low, high) = (low + wide / 2.0, high - wide / 2.0);
        p[side].min(high).max(low).round()
    });
    let mut row = json!({"from": a.name, "to": b.name});
    if across != mid || !both_plain(plan, a, b) {
        row["across"] = rows::number(across);
    }
    if wide != 256.0 || list == "corridors" {
        row["width"] = rows::number(wide);
    }
    if tall != usual || matches!(kind, Way::Opening | Way::Balcony) {
        row["height"] = rows::number(tall);
    }
    if kind == Way::Balcony {
        row["sill"] = json!(0);
        row["glass"] = json!("none");
    }
    if kind == Way::Gate {
        row["kind"] = json!("destpathvator_trig");
        row["tag"] = json!(rows::free_tag(plan, told));
    }
    let (mut min, mut max) = (a.limits.0, a.limits.1);
    (min[gap.axis], max[gap.axis]) = if gap.up {
        (a.limits.1[gap.axis], b.limits.0[gap.axis])
    } else {
        (b.limits.1[gap.axis], a.limits.0[gap.axis])
    };
    (min[side], max[side]) = (across - wide / 2.0, across + wide / 2.0);
    (min[1], max[1]) = (foot + sill, foot + sill + tall);
    Some(Link {
        list,
        row,
        limits: (min, max),
        kind,
    })
}

pub fn ledge(plan: &Value, own: Limits, axis: usize, up: bool) -> Option<f64> {
    let edge = if up { own.1[axis] } else { own.0[axis] };
    let side = 2 - axis;
    let blocks = plan.get("blocks")?.as_array()?.iter();
    let tops = blocks
        .filter_map(|row| size::limits("blocks", row))
        .filter(|(min, max)| {
            let beyond = if up {
                min[axis] <= edge + 1.0 && max[axis] > edge + 1.0
            } else {
                max[axis] >= edge - 1.0 && min[axis] < edge - 1.0
            };
            beyond && min[side] < own.1[side] && max[side] > own.0[side]
        })
        .map(|(_, max)| max[1])
        .filter(|top| *top >= own.0[1] + 16.0 && *top <= own.0[1] + 2048.0);
    tops.min_by(f64::total_cmp)
}

pub struct Pin {
    place: Place,
    axis: usize,
    across: f64,
}

pub fn pins(plan: &Value, all: &[Place]) -> Vec<Pin> {
    let names: Vec<&str> = all
        .iter()
        .filter(|p| p.list == "rooms")
        .filter_map(|p| Some(rows::word(rows::row(plan, p)?, "name")))
        .collect();
    if names.is_empty() {
        return vec![];
    }
    let ways = ["doors", "corridors", "windows"]
        .into_iter()
        .flat_map(|list| {
            let count = plan.get(list).and_then(Value::as_array).map_or(0, Vec::len);
            (0..count).map(move |i| Place::row(list, i))
        });
    ways.filter_map(|place| {
        let row = rows::row(plan, &place)?;
        let own = |key| names.contains(&rows::word(row, key));
        if row.get("across").is_some() || own("from") == own("to") {
            return None;
        }
        let (axis, across) = rows::opening(plan, &place)?;
        Some(Pin {
            place,
            axis,
            across,
        })
    })
    .collect()
}

pub fn pin(plan: &mut Value, pins: &[Pin]) {
    for pin in pins {
        let fits = || {
            let row = rows::row(plan, &pin.place)?;
            if rows::opening(plan, &pin.place)? == (pin.axis, pin.across) {
                return None;
            }
            let usual = if pin.place.list == "corridors" {
                320.0
            } else {
                256.0
            };
            let half = size::value(row, "width", usual) / 2.0;
            ["from", "to"]
                .iter()
                .all(|key| {
                    let room = rows::room(plan, rows::word(row, key));
                    room.and_then(|r| size::limits("rooms", r))
                        .is_some_and(|(min, max)| {
                            pin.across - half >= min[pin.axis] && pin.across + half <= max[pin.axis]
                        })
                })
                .then_some(())
        };
        if fits().is_some()
            && let Some(row) = rows::row_mut(plan, &pin.place)
        {
            row["across"] = rows::number(pin.across);
        }
    }
}

const SIZES: [(&str, [f64; 2], [f64; 2]); 3] = [
    ("doors", [256.0, 256.0], [80.0, 100.0]),
    ("corridors", [320.0, 320.0], [80.0, 176.0]),
    ("windows", [256.0, 160.0], [16.0, 16.0]),
];

pub fn way_size(kind: &str, row: &Value) -> Option<([f64; 2], [f64; 2])> {
    let (_, usual, least) = SIZES.iter().find(|s| s.0 == kind)?;
    let size = [("width", 0), ("height", 1)].map(|(key, i)| size::value(row, key, usual[i]));
    Some((size, *least))
}

pub fn follow(kept: &Value, plan: &mut Value, all: &[Place], old: Limits, new: Limits) {
    let rooms = all.iter().filter(|p| p.list == "rooms");
    let names: Vec<&str> = rooms
        .filter_map(|p| Some(rows::word(rows::row(kept, p)?, "name")))
        .collect();
    let per = size::grows(old, new);
    for (list, [wide, high], least) in SIZES {
        let most = if list == "doors" { 1.0 } else { f64::MAX };
        let per = per.map(|v| v.min(most));
        let count = kept.get(list).and_then(Value::as_array).map_or(0, Vec::len);
        for place in (0..count).map(|i| Place::row(list, i)) {
            let Some(was) = rows::row(kept, &place) else {
                continue;
            };
            let mut ends = ["from", "to"].iter().map(|k| rows::word(was, k));
            let Some((axis, across)) = rows::opening(kept, &place) else {
                continue;
            };
            if !ends.all(|n| names.contains(&n)) {
                continue;
            }
            let Some(row) = rows::row_mut(plan, &place) else {
                continue;
            };
            if was.get("across").is_some() {
                let mut at = old.0;
                at[axis] = across;
                size::set(row, "across", size::moved_to(old, new, at)[axis]);
            }
            if (per[axis] - 1.0).abs() > 1e-9 {
                let width = size::value(was, "width", wide) * per[axis];
                size::set(row, "width", width.max(least[0]));
            }
            if (per[1] - 1.0).abs() > 1e-9 {
                let height = size::value(was, "height", high) * per[1];
                size::set(row, "height", height.max(least[1]));
                for key in ["arch", "sill"] {
                    if was.get(key).is_some() {
                        size::set(row, key, (size::value(was, key, 0.0) * per[1]).floor());
                    }
                }
            }
        }
    }
}

fn both_plain(plan: &Value, a: &Room, b: &Room) -> bool {
    [a, b]
        .iter()
        .all(|r| rows::row(plan, &r.place).is_none_or(whole))
}

pub fn neighbours(rooms: &[Room], own: Limits) -> Vec<Gap> {
    let mut all = gaps(rooms, own);
    all.retain(|g| g.axis != 1 && g.far > 0.0 && g.far <= REACH);
    all.sort_by(|a, b| a.walk(own).total_cmp(&b.walk(own)));
    all
}

pub fn between(rooms: &[Room], p: [f64; 3], axes: [usize; 2], more: f64) -> Option<(usize, usize)> {
    let mut best: Option<(f64, usize, usize)> = None;
    for (i, a) in rooms.iter().enumerate() {
        for gap in gaps(rooms, a.limits) {
            if gap.axis == 1 || !gap.up || gap.far <= 0.0 || gap.far > 4.0 * REACH {
                continue;
            }
            let Some(j) = rooms.iter().position(|r| r.place == gap.room.place) else {
                continue;
            };
            let side = 2 - gap.axis;
            let b = &rooms[j];
            let mut lies = [(0.0, 0.0); 3];
            lies[gap.axis] = (a.limits.1[gap.axis] - more, b.limits.0[gap.axis] + more);
            lies[side] = (
                a.limits.0[side].max(b.limits.0[side]),
                a.limits.1[side].min(b.limits.1[side]),
            );
            let foot = a.limits.0[1].min(b.limits.0[1]);
            lies[1] = (foot - more, a.limits.1[1].min(b.limits.1[1]) + more);
            let on = axes
                .iter()
                .all(|k| p[*k] >= lies[*k].0 && p[*k] <= lies[*k].1);
            let walk = gap.walk(a.limits);
            if on && best.is_none_or(|b| walk < b.0) {
                best = Some((walk, i, j));
            }
        }
    }
    best.map(|b| (b.1, b.2))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn plan() -> Value {
        json!({"rooms": [
            {"name": "hall", "min": [0, 0, 0], "max": [1024, 384, 1024]},
            {"name": "shed", "min": [1152, 0, 256], "max": [1664, 256, 768]},
            {"name": "loft", "min": [0, 128, -640], "max": [512, 512, -128]}
        ], "actors": [{"kind": "switch_1", "at": [0, 0, 0], "sends": 7}]})
    }

    #[test]
    fn a_framed_gate_skips_a_custom_signal() {
        let mut plan = plan();
        plan["actors"] = json!([
            {"kind":"switch_8","at":[100,0,384],"set":{"dtag":"1"}},
            {"kind":"beast_brute","at":[448,0,320],"wait":"hidden","set":{"tag":"1"}}
        ]);
        let all = rooms(&plan);
        let mut gate = link(
            &plan,
            &all[0],
            &all[1],
            None,
            Way::Gate,
            &Default::default(),
        )
        .unwrap();
        gate.row["frame"] = json!({"width":32,"depth":16});
        rows::add(&mut plan, gate.list, gate.row);
        assert_eq!(nxmap::geometry(&plan).movers[0].zone.tag, 2);
    }

    #[test]
    fn a_ledge_is_the_top_of_a_block_beside_the_box() {
        let plan = json!({"blocks": [{"min": [0, 0, 0], "max": [512, 192, 256]}]});
        let own = ([64.0, 0.0, 256.0], [256.0, 128.0, 640.0]);
        assert_eq!(ledge(&plan, own, 2, false), Some(192.0));
        assert_eq!(ledge(&plan, own, 2, true), None);
        let off = ([600.0, 0.0, 256.0], [700.0, 128.0, 640.0]);
        assert_eq!(ledge(&plan, off, 2, false), None);
    }

    #[test]
    fn a_door_stays_where_it_is_while_its_room_grows() {
        let old = json!({
            "rooms": [
                {"name": "a", "min": [0, 0, 0], "max": [512, 256, 512]},
                {"name": "b", "min": [640, 0, 0], "max": [1152, 256, 512]}
            ],
            "doors": [{"from": "a", "to": "b"}]
        });
        let room = Place::row("rooms", 1);
        let held = pins(&old, &[room]);
        let mut new = old.clone();
        new["rooms"][1]["max"] = json!([1408, 256, 512]);
        pin(&mut new, &held);
        assert_eq!(new["doors"][0], json!({"from": "a", "to": "b"}));
        new["rooms"][1]["max"] = json!([1152, 256, 448]);
        pin(&mut new, &held);
        assert_eq!(new["doors"][0]["across"], 256);
        let mut far = old.clone();
        far["rooms"][1]["max"] = json!([1152, 256, 320]);
        pin(&mut far, &held);
        assert!(far["doors"][0].get("across").is_none());
    }

    #[test]
    fn a_door_between_two_scaled_rooms_goes_with_them() {
        let was = json!({
            "start": {"at": [256, 0, 64]},
            "exit": {"at": [896, 0, 64], "angle": 180},
            "rooms": [
                {"name": "a", "min": [0, 0, 0], "max": [512, 384, 1024]},
                {"name": "b", "min": [640, 0, 0], "max": [1152, 384, 1024]}
            ],
            "doors": [{"from": "a", "to": "b", "across": 768, "arch": 64}]
        });
        let all = [Place::row("rooms", 0), Place::row("rooms", 1)];
        let old = ([0.0; 3], [1152.0, 384.0, 1024.0]);
        for (part, want) in [
            (
                2.0,
                json!({"from": "a", "to": "b", "across": 1536, "arch": 64}),
            ),
            (
                0.5,
                json!({"from": "a", "to": "b", "across": 384, "arch": 32, "width": 128, "height": 128}),
            ),
        ] {
            let new = ([0.0; 3], old.1.map(|v| v * part));
            let mut now = was.clone();
            for place in &all {
                size::stretch("rooms", rows::row_mut(&mut now, place).unwrap(), old, new);
            }
            follow(&was, &mut now, &all, old, new);
            assert_eq!(now["doors"][0], want);
            let bad = nxmap::geometry(&now).problems;
            assert!(!bad.iter().any(|p| p.code == "plan"), "{bad:?}");
            let mut one = was.clone();
            follow(&was, &mut one, &all[..1], old, new);
            assert_eq!(one, was);
        }
    }

    #[test]
    fn a_whole_map_can_be_turned_and_scaled() {
        let was: Value =
            serde_json::from_str(include_str!("../../../examples/ember_station/ember_a.json"))
                .unwrap();
        let ways = |plan: &Value| {
            let bad = nxmap::geometry(plan).problems.into_iter();
            bad.filter(|p| p.code == "plan" && p.message.contains("opening"))
                .map(|p| p.message)
                .collect::<Vec<_>>()
        };
        assert_eq!(ways(&was), Vec::<String>::new());
        let all = rows::places(&was);
        let mut now = was.clone();
        crate::plan::turn::turn(
            &mut now,
            &all,
            [1000.0, -500.0],
            crate::plan::turn::How::Turn(90.0),
        );
        assert_eq!(ways(&now), Vec::<String>::new());
        let old = ([-9000.0, -4096.0, -7000.0], [8000.0, 8192.0, 4000.0]);
        for part in [0.75, 1.5] {
            let new = (
                old.0,
                [0, 1, 2].map(|i| old.0[i] + (old.1[i] - old.0[i]) * part),
            );
            let mut now = was.clone();
            for place in all.iter().filter(|p| !rows::is_way(p)) {
                size::stretch(
                    place.list,
                    rows::row_mut(&mut now, place).unwrap(),
                    old,
                    new,
                );
            }
            follow(&was, &mut now, &all, old, new);
            assert_eq!(ways(&now), Vec::<String>::new(), "{part}");
        }
    }

    #[test]
    fn rock_stays_between_rooms_until_one_is_pulled_far_into_the_other() {
        let all = rooms(&plan());
        let own = |x: f64| ([1664.0 + x, 0.0, 256.0], [2432.0, 256.0, 512.0]);
        for (x, want) in [
            (256.0, 256.0),
            (64.0, 128.0),
            (0.0, 128.0),
            (-32.0, 128.0),
            (-64.0, -64.0),
        ] {
            let got = keeps(&all, own(x), [-1, 0, 0], ROCK);
            assert_eq!(got.0[0] - 1664.0, want, "{x}");
        }
        assert_eq!(keeps(&all, own(64.0), [1, 0, 0], ROCK), own(64.0));
        assert_eq!(joined(&all, own(0.0)), ["shed"]);
        assert!(joined(&all, own(1.0)).is_empty());
        let near = neighbours(&all, own(128.0));
        assert_eq!((near.len(), near[0].far, near[0].up), (1, 128.0, false));
    }

    #[test]
    fn the_room_that_is_nearest_to_walk_to_comes_first() {
        let plan = json!({"rooms": [
            {"name": "office", "min": [0, 512, 0], "max": [1024, 896, 1024]},
            {"name": "hall", "min": [0, 0, 0], "max": [1024, 384, 1024]},
            {"name": "dock", "min": [-1024, 0, 1536], "max": [1024, 768, 2560]}
        ]});
        let all = rooms(&plan);
        let own = ([1152.0, 0.0, 256.0], [1664.0, 1024.0, 768.0]);
        let first = |own| neighbours(&all, own)[0].room.name.clone();
        assert_eq!(first(own), "hall", "not the office upstairs");
        let own = ([256.0, 0.0, 1152.0], [768.0, 256.0, 1408.0]);
        assert_eq!(first(own), "hall", "far from the dock or not");
        let own = ([256.0, 512.0, 1152.0], [768.0, 768.0, 1408.0]);
        assert_eq!(first(own), "office");
        let at = [512.0, 0.0, 1100.0];
        let tower = json!({"name": "tower", "min": [0, 0, 1152], "max": [1024, 1024, 1400]});
        let mut more = plan.clone();
        rows::add(&mut more, "rooms", tower);
        let all = rooms(&more);
        assert_eq!(between(&all, at, [0, 2], 8.0), Some((1, 3)));
    }

    #[test]
    fn a_door_is_found_in_the_wall_and_built_without_a_fault() {
        let mut plan = plan();
        let all = rooms(&plan);
        let at = [1100.0, 0.0, 600.0];
        assert_eq!(between(&all, at, [0, 2], 8.0), Some((0, 1)));
        assert_eq!(between(&all, [1100.0, 0.0, 900.0], [0, 2], 8.0), None);
        assert_eq!(
            between(&all, [1100.0, 100.0, 0.0], [0, 1], 8.0),
            Some((0, 1))
        );
        let told = std::collections::BTreeSet::from([8]);
        for kind in WAYS {
            let door = link(&plan, &all[0], &all[1], Some(at), kind, &told).unwrap();
            assert_eq!((door.limits.0[0], door.limits.1[0]), (1024.0, 1152.0));
            assert_eq!(door.row["across"], json!(600));
            rows::add(&mut plan, door.list, door.row);
        }
        assert_eq!(plan["doors"][1]["tag"], json!(1));
        let up = link(&plan, &all[0], &all[2], None, Way::Door, &told).unwrap();
        assert_eq!((up.kind, up.list), (Way::Opening, "corridors"));
        rows::add(&mut plan, up.list, up.row);
        let high = json!({"name": "gallery", "min": [512, 320, 1152], "max": [1024, 640, 1664]});
        rows::add(&mut plan, "rooms", high);
        let all = rooms(&plan);
        for kind in [Way::Door, Way::Gate, Way::Opening, Way::Balcony] {
            let edge = link(&plan, &all[0], &all[3], None, kind, &told);
            assert_eq!(edge, None, "the hall ends 64 above the gallery's floor");
        }
        plan["rooms"][0]["max"][1] = json!(768);
        let all = rooms(&plan);
        for (kind, across) in [(Way::Door, 640.0), (Way::Balcony, 896.0)] {
            let at = Some([across, 0.0, 0.0]);
            let mut edge = link(&plan, &all[0], &all[3], at, kind, &told).unwrap();
            assert_eq!((edge.kind, edge.list), (Way::Balcony, "windows"));
            assert_eq!((edge.limits.0[1], edge.limits.1[1]), (320.0, 576.0));
            edge.row["width"] = json!(192);
            rows::add(&mut plan, edge.list, edge.row);
        }
        let made = nxmap::geometry(&plan);
        let own = |p: &&nxmap::Problem| p.place.is_some_and(|p| rows::is_way(&p));
        let bad: Vec<_> = made.problems.iter().filter(own).collect();
        assert!(bad.is_empty(), "{bad:?}");
    }
}
