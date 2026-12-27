use super::fights::{entry, mouths, spaces, walls};
use super::space::{Area, Floor, Hide, Nook, Rng, Role, Room, Spot};
use super::theme::{self, Theme};
use serde_json::{Value, json};

const DEEP: i32 = 192;
const GAP: i32 = 64;

struct Place {
    room: usize,
    across: i32,
    inside: Area,
    slot: Area,
    front: Area,
    around: Area,
}

const RUN: i32 = 352;

fn places(level: &Floor, room: usize, sill: i32, tall: i32) -> Vec<Place> {
    let Some(own) = level.rooms.get(room) else {
        return Vec::new();
    };
    let floor = own.floor();
    let mut out = Vec::new();
    for wall in walls(level, room) {
        let along = 2 - wall.axis;
        let slab = |near: i32, far: i32, across: i32, half: i32, up: [i32; 2]| {
            let by = |d: i32| if wall.high { wall.at + d } else { wall.at - d };
            let mut area = Area {
                min: [0, floor + up[0], 0],
                max: [0, floor + up[1], 0],
            };
            let (a, b) = (by(near), by(far));
            (area.min[wall.axis], area.max[wall.axis]) = (a.min(b), a.max(b));
            (area.min[along], area.max[along]) = (across - half, across + half);
            area
        };
        let mut across = (wall.from + 192 + 63).div_euclid(64) * 64;
        while across + 192 <= wall.to {
            out.push(Place {
                room,
                across,
                inside: slab(GAP, GAP + DEEP, across, 112, [sill, sill + tall]),
                slot: slab(2, GAP - 2, across, 80, [sill, sill + tall - 16]),
                front: slab(
                    0,
                    if sill > 0 { -RUN } else { -96 },
                    across,
                    112,
                    [0, sill + tall],
                ),
                around: slab(
                    0,
                    GAP + DEEP + 32,
                    across,
                    160,
                    [sill - 64, sill + tall + 64],
                ),
            });
            across += 64;
        }
    }
    out
}

fn carve(level: &mut Floor, taken: &mut Vec<Area>, hide: Hide, rng: &mut Rng) -> bool {
    let (sill, tall) = match hide {
        Hide::Alcove => (32 * rng.range(10, 12), 224),
        _ => (0, 208),
    };
    let mut spots = Vec::new();
    for (i, room) in level.rooms.iter().enumerate() {
        let fits = matches!(room.role, Role::Fight | Role::Quiet | Role::Key)
            && room.area.max[1] - room.floor() >= sill + tall + 96;
        if fits {
            spots.extend(places(level, i, sill, tall));
        }
    }
    rng.shuffle(&mut spots);
    let found = spots.into_iter().find(|p| {
        let room = level.rooms.get(p.room);
        let free = room.is_some_and(|r| {
            r.free(&p.front) && !taken.iter().any(|t| *t != r.area && t.meets(&p.around))
        });
        free && !level.nooks.iter().any(|n| p.around.holds(&point(n.at)))
    });
    let Some(place) = found else {
        return false;
    };
    let Some(name) = level.rooms.get(place.room).map(|r| r.name.clone()) else {
        return false;
    };
    let own = format!("nook{}", level.nooks.len());
    level.add(
        "rooms",
        json!({"name": own, "min": place.inside.min, "max": place.inside.max, "wall": format!("@{name}")}),
    );
    level.add(
        "windows",
        json!({"from": name, "to": own, "across": place.across, "width": 160, "height": tall - 16, "sill": 0, "glass": "none"}),
    );
    if hide == Hide::Wall {
        level.add(
            "movers",
            json!({"kind": "explowall", "min": place.slot.min, "max": place.slot.max, "texture": format!("@{name}")}),
        );
    }
    if let Some(room) = level.rooms.get_mut(place.room) {
        room.keep.push(place.front);
    }
    taken.push(place.around);
    let middle = [0, 2].map(|a| i32::midpoint(place.inside.min[a], place.inside.max[a]));
    level.nooks.push(Nook {
        at: [middle[0], place.inside.min[1], middle[1]],
        hide,
        room: Some(place.room),
        front: middle_of(&place.front),
    });
    true
}

fn point(at: Spot) -> Area {
    Area { min: at, max: at }
}

fn middle_of(area: &Area) -> Spot {
    [
        i32::midpoint(area.min[0], area.max[0]),
        area.min[1],
        i32::midpoint(area.min[2], area.max[2]),
    ]
}

pub fn nooks(level: &mut Floor, rng: &mut Rng) {
    let mut taken = spaces(level);
    let climbs = !level.nooks.is_empty();
    let mut wanted = vec![Hide::Alcove];
    if !climbs || rng.chance(40) {
        wanted.push(Hide::Alcove);
    }
    if level.number >= 2 && rng.chance(55) {
        wanted.push(Hide::Wall);
    }
    for hide in wanted {
        carve(level, &mut taken, hide, rng);
    }
}

fn prizes(level: &mut Floor, theme: &Theme, rng: &mut Rng) {
    let floor = level.number.max(1);
    for nook in level.nooks.clone() {
        let mut bag = vec!["item_healthkit", "item_chocbar", "food_sixpack"];
        if floor >= 3 {
            bag.extend(["powerup_damage", "armor_med"]);
        }
        if floor >= 8 {
            bag.extend(["armor_high", "ammo_box", "powerup_sphere"]);
        }
        let kind = rng.pick(&bag).copied().unwrap_or("item_healthkit");
        let at = nook.at;
        level.add("actors", json!({"kind": kind, "at": at}));
        let mut zone = Area::around(at, 192, 176);
        zone.min[1] += 4;
        level.add(
            "triggers",
            json!({"kind": "secret", "min": zone.min, "max": zone.max}),
        );
        level.add(
            "lights",
            json!({"at": [at[0], at[1] + 112, at[2]], "color": theme.counter.color, "radius": 520, "power": 1.1}),
        );
        if nook.hide == Hide::Wall
            && let Some(room) = nook.room
        {
            let mut barrel = nook.front;
            barrel[1] = at[1];
            level.add("actors", json!({"kind": "explobarrel", "at": barrel}));
            if let Some(room) = level.rooms.get_mut(room) {
                room.take(Area::around(barrel, 128, 128));
            }
        }
    }
}

fn barrels(level: &mut Floor, rng: &mut Rng) {
    for index in 0..level.rooms.len() {
        let doors = mouths(level, index);
        let Some(room) = level.rooms.get(index) else {
            continue;
        };
        if !matches!(room.role, Role::Fight | Role::Arena) || !rng.chance(55) {
            continue;
        }
        let far = |a: Spot, b: Spot| {
            let by = |i: usize| i64::from(a[i] - b[i]);
            by(0) * by(0) + by(2) * by(2)
        };
        let mut spots = room.spots(112, 128);
        spots.retain(|s| s[1] == room.area.min[1] && doors.iter().all(|d| far(*s, *d) > 480 * 480));
        rng.shuffle(&mut spots);
        let mut put: Vec<Spot> = Vec::new();
        for at in spots {
            if put.len() >= 3 {
                break;
            }
            if put.iter().all(|p| far(*p, at) > 520 * 520) {
                put.push(at);
            }
        }
        let count = put.len().min(1 + rng.below(3) as usize);
        put.truncate(count);
        for at in put {
            if let Some(room) = level.rooms.get_mut(index) {
                room.take(Area::around(at, 112, 128));
            }
            level.add("actors", json!({"kind": "explobarrel", "at": at}));
        }
    }
}

fn deep(level: &Floor, index: usize, room: &Room) -> Area {
    let door = entry(level, index).map_or(room.area.min, |e| e.1);
    let mut zone = room.area;
    zone.max[1] = room.area.min[1] + 256;
    for axis in [0, 2] {
        if door[axis] - zone.min[axis] < 128 {
            zone.min[axis] += 224;
        }
        if zone.max[axis] - door[axis] < 128 {
            zone.max[axis] -= 224;
        }
    }
    zone
}

fn dark(level: &mut Floor, rng: &mut Rng) {
    let mut able: Vec<usize> = (0..level.rooms.len())
        .filter(|&i| {
            level.rooms.get(i).is_some_and(|r| {
                matches!(r.role, Role::Quiet | Role::Key) && !r.open_sky && r.step > 0
            })
        })
        .collect();
    rng.shuffle(&mut able);
    let Some(&index) = able.first() else {
        return;
    };
    let Some(room) = level.rooms.get(index).cloned() else {
        return;
    };
    let tag = level.tag();
    let zone = deep(level, index, &room);
    level.add(
        "triggers",
        json!({"kind": "antilight", "min": room.area.min, "max": room.area.max, "tag": tag}),
    );
    level.add(
        "triggers",
        json!({"kind": "trig", "min": zone.min, "max": zone.max, "sends": tag}),
    );
    let mut at = middle_of(&room.area);
    at[1] += 200;
    level.add(
        "actors",
        json!({"kind": "trigsound", "at": at, "tag": tag, "set": {"wname": "surge"}}),
    );
}

fn shocks(level: &mut Floor) {
    let tags: Vec<(Value, Value)> = level
        .plan
        .get("doors")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|d| {
            d.get("to")
                .and_then(Value::as_str)
                .is_some_and(|t| t.ends_with(" cell 0"))
        })
        .filter_map(|d| Some((d.get("from")?.clone(), d.get("tag")?.clone())))
        .collect();
    for (name, tag) in tags {
        let room = level
            .rooms
            .iter()
            .find(|r| Some(r.name.as_str()) == name.as_str());
        let Some(mut at) = room.map(|r| middle_of(&r.area)) else {
            continue;
        };
        at[1] += 200;
        level.add("actors", json!({"kind": "trigquake", "at": at, "tag": tag}));
    }
}

fn boss(level: &mut Floor, music: &str, rng: &mut Rng) {
    let gates = super::layout::gates(level);
    let Some(room) = level.rooms.iter().find(|r| r.role == Role::Boss).cloned() else {
        return;
    };
    let Some(&(entered, done)) = gates.first() else {
        return;
    };
    let calm = level.tag();
    let middle = middle_of(&room.area);
    let mut place = 0;
    let mut effect = |level: &mut Floor, mut part: Value| {
        place += 1;
        part["at"] = json!([middle[0] + 24 * place, middle[1] + 280, middle[2] + 24]);
        level.add("actors", part);
    };
    for tag in [entered, done] {
        effect(level, json!({"kind": "trigquake", "tag": tag}));
    }
    effect(
        level,
        json!({"kind": "setbgm", "tag": entered, "set": {"wname": "zortchboss"}}),
    );
    effect(
        level,
        json!({"kind": "timed_trig", "tag": done, "sends": calm, "set": {"value": 45}}),
    );
    effect(
        level,
        json!({"kind": "setbgm", "tag": calm, "set": {"wname": music}}),
    );
    let seen = level.windows.iter().any(|w| {
        (0..3)
            .step_by(2)
            .all(|a| w.min[a] <= room.area.max[a] + 8 && room.area.min[a] <= w.max[a] + 8)
    });
    if !seen && !room.open_sky && rng.chance(65) {
        level.add(
            "triggers",
            json!({"kind": "antilight", "min": room.area.min, "max": room.area.max, "tag": entered}),
        );
        effect(
            level,
            json!({"kind": "trigsound", "tag": entered, "set": {"wname": "surge"}}),
        );
    }
}

fn hum(level: &mut Floor, theme: &Theme) {
    let rooms: Vec<Spot> = level
        .rooms
        .iter()
        .filter(|r| r.step % 2 == 1 || r.role == Role::Boss)
        .map(|r| middle_of(&r.area))
        .collect();
    let place = theme::number(theme);
    for at in rooms {
        level.add(
            "actors",
            json!({"kind": "ambient", "at": [at[0].div_euclid(32) * 32 + place, at[1] + 240, at[2]], "set": {"wname": theme.hum, "rad": 1500}}),
        );
    }
}

pub fn stage(level: &mut Floor, theme: &'static Theme, music: &str, rng: &mut Rng) {
    prizes(level, theme, rng);
    barrels(level, rng);
    if level.number >= 2 && rng.chance(25) {
        dark(level, rng);
    }
    boss(level, music, rng);
    shocks(level);
    hum(level, theme);
}
