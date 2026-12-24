use super::fights::{Need, entry, mouths};
use super::space::{Area, Floor, Rng, Role, Room, Spot, Way};
use serde_json::{Value, json};

struct Gun {
    kind: &'static str,
    holds: i64,
    ammo: &'static str,
    worth: i64,
    share: u32,
    from: u32,
    often: u32,
}

const fn gun(
    kind: &'static str,
    holds: i64,
    ammo: &'static str,
    worth: i64,
    share: u32,
    from: u32,
    often: u32,
) -> Gun {
    Gun {
        kind,
        holds,
        ammo,
        worth,
        share,
        from,
        often,
    }
}

const GUNS: [Gun; 8] = [
    gun("gun_shotgun", 2340, "ammo_shell", 2340, 40, 1, 100),
    gun("gun_pistol", 780, "ammo_pistol", 780, 12, 2, 50),
    gun("gun_subgun", 570, "ammo_mach", 950, 30, 3, 90),
    gun("ammo_remote", 1850, "ammo_remote", 1850, 6, 4, 45),
    gun("gun_launcher", 1020, "ammo_grenadebox", 1360, 20, 5, 70),
    gun("gun_flame", 4800, "ammo_flame", 1600, 12, 7, 45),
    gun("ammo_tripmine", 750, "ammo_tripmine", 750, 4, 8, 25),
    gun("gun_bloop", 3000, "ammo_bloop", 1200, 14, 9, 45),
];

const ALWAYS: i64 = 255;

struct Shelf {
    laid: Vec<Spot>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Near,
    Far,
    Any,
}

fn distance(a: Spot, b: Spot) -> i64 {
    let (x, z) = (i64::from(a[0] - b[0]), i64::from(a[2] - b[2]));
    x * x + z * z
}

fn square(n: i64) -> i64 {
    n * n
}

pub fn ammo_percent(floor: u32) -> i64 {
    130 + 1400 / (i64::from(floor) + 19)
}

pub fn health_percent(floor: u32) -> i64 {
    4 + 60 / (i64::from(floor) + 9)
}

impl Shelf {
    fn lay(
        &mut self,
        level: &mut Floor,
        index: usize,
        kind: &str,
        mask: i64,
        place: Place,
        rng: &mut Rng,
    ) -> bool {
        let doors = mouths(level, index);
        let door = entry(level, index).map(|e| e.1);
        let Some(room) = level.rooms.get_mut(index) else {
            return false;
        };
        let mut spots = room.spots(96, 96);
        rng.shuffle(&mut spots);
        let clear = |s: &Spot, gap: i64| {
            self.laid.iter().all(|l| distance(*s, *l) >= square(gap))
                && doors.iter().all(|d| distance(*s, *d) >= square(224))
        };
        let mut good: Vec<Spot> = spots.iter().copied().filter(|s| clear(s, 384)).collect();
        if good.is_empty() {
            good = spots.iter().copied().filter(|s| clear(s, 160)).collect();
        }
        if let Some(door) = door {
            match place {
                Place::Near => good.sort_by_key(|s| (distance(*s, door) / square(320)).max(3)),
                Place::Far => good.sort_by_key(|s| -(distance(*s, door) / square(320))),
                Place::Any => {}
            }
        }
        let Some(&at) = good.first() else {
            return false;
        };
        room.take(Area::around(at, 96, 96));
        self.laid.push(at);
        let actor = if mask == ALWAYS {
            json!({"kind": kind, "at": at})
        } else {
            json!({"kind": kind, "at": at, "skill": mask})
        };
        level.add("actors", actor);
        true
    }
}

fn ahead(room: &Room, start: Spot, angle: i32) -> Option<Spot> {
    let (x, z) = f64::from(angle).to_radians().sin_cos();
    let [x, z] = [x, z].map(|part| (part * 416.0).round() as i32);
    let wanted = [start[0] - x, start[1], start[2] - z];
    let mut spots = room.spots(96, 96);
    spots.retain(|s| s[1] == start[1] && distance(*s, start) >= square(192));
    spots.sort_by_key(|s| (distance(*s, wanted), *s));
    spots.first().copied()
}

pub fn first_gun(level: &mut Floor, rng: &mut Rng) -> Result<(), String> {
    let (start, angle) = level.start;
    let kind = if level.number >= 4 && rng.chance(35) {
        "gun_subgun"
    } else {
        "gun_shotgun"
    };
    let home = level
        .rooms
        .iter_mut()
        .find(|r| r.role == Role::Start)
        .ok_or("no room to start in")?;
    let at = ahead(home, start, angle).ok_or("no place for the first gun")?;
    home.take(Area::around(at, 96, 96));
    level.add("actors", json!({"kind": kind, "at": at}));
    Ok(())
}

fn starts_with(level: &Floor) -> Option<(&'static str, Spot)> {
    let Some(Value::Array(actors)) = level.plan.get("actors") else {
        return None;
    };
    actors.iter().find_map(|a| {
        let kind = a.get("kind")?.as_str()?;
        let gun = GUNS.iter().find(|g| g.kind == kind)?;
        let at = a.get("at")?.as_array()?;
        let one = |i: usize| at.get(i).and_then(Value::as_i64).map(|n| n as i32);
        Some((gun.kind, [one(0)?, one(1)?, one(2)?]))
    })
}

struct Owned {
    gun: &'static Gun,
    step: u32,
}

fn choose_ammo(owned: &[Owned], step: u32, most: i64, rng: &mut Rng) -> Option<&'static Gun> {
    let able: Vec<&Owned> = owned.iter().filter(|o| o.step <= step).collect();
    let fitting: Vec<&Owned> = able
        .iter()
        .copied()
        .filter(|o| o.gun.worth <= most.max(1000))
        .collect();
    let able = if fitting.is_empty() { able } else { fitting };
    let mut at = rng.below(able.iter().map(|o| o.gun.share).sum());
    for one in &able {
        if at < one.gun.share {
            return Some(one.gun);
        }
        at -= one.gun.share;
    }
    able.first().map(|o| o.gun)
}

fn parent(level: &Floor, index: usize) -> usize {
    entry(level, index).map_or(index, |e| e.0)
}

fn way_there(level: &Floor, hidden: bool) -> Vec<usize> {
    let mut rooms: Vec<usize> = (0..level.rooms.len())
        .filter(|&i| (level.rooms[i].role == Role::Secret) == hidden)
        .collect();
    rooms.sort_by_key(|&i| (level.rooms[i].step, i));
    rooms
}

fn food(due: i64) -> Option<(&'static str, i64)> {
    [
        ("item_chocbar", 200),
        ("food_sixpack", 120),
        ("food_burger", 30),
        ("food_soda", 20),
    ]
    .into_iter()
    .find(|f| f.1 <= due)
}

fn armour(floor: u32) -> &'static str {
    match floor {
        0..=3 => "armor_low",
        4..=11 => "armor_med",
        _ => "armor_high",
    }
}

fn find_secrets(level: &mut Floor) {
    let known: Vec<Value> = match level.plan.get("triggers") {
        Some(Value::Array(list)) => list
            .iter()
            .filter(|t| t.get("kind").and_then(Value::as_str) == Some("secret"))
            .cloned()
            .collect(),
        _ => Vec::new(),
    };
    let corner = |t: &Value, key: &str| {
        let list = t.get(key)?.as_array()?;
        let one = |i: usize| list.get(i).and_then(Value::as_i64).map(|n| n as i32);
        Some([one(0)?, one(1)?, one(2)?])
    };
    for index in way_there(level, true) {
        let area = level.rooms[index].area;
        let marked = known
            .iter()
            .any(|t| match (corner(t, "min"), corner(t, "max")) {
                (Some(min), Some(max)) => Area { min, max }.meets(&area),
                _ => false,
            });
        if !marked {
            level.add(
                "triggers",
                json!({"kind": "secret", "min": area.min, "max": area.max}),
            );
        }
    }
}

pub fn stock(level: &mut Floor, needs: &[Need], rng: &mut Rng) -> Result<(), String> {
    let floor = level.number.max(1);
    let (first, at) = starts_with(level).ok_or("no gun at the start")?;
    let mut shelf = Shelf { laid: vec![at] };
    find_secrets(level);
    let way = way_there(level, false);
    let secrets = way_there(level, true);
    if floor >= 3
        && let Some(&home) = way.first()
    {
        shelf.lay(level, home, armour(floor), ALWAYS, Place::Any, rng);
    }
    let mut owned: Vec<Owned> = GUNS
        .iter()
        .filter(|g| g.kind == first)
        .map(|gun| Owned { gun, step: 0 })
        .collect();
    let mut have: i64 = owned.iter().map(|o| o.gun.holds).sum();

    let calm: Vec<usize> = way
        .iter()
        .copied()
        .filter(|&i| matches!(level.rooms[i].role, Role::Quiet | Role::Fight | Role::Key))
        .collect();
    let behind: Vec<usize> = level
        .links
        .iter()
        .filter(|l| matches!(l.way, Way::Switch(_)))
        .map(|l| l.to)
        .filter(|&i| level.rooms.get(i).is_some_and(|r| r.role != Role::Secret))
        .collect();
    let mut hoard: Vec<&'static Gun> = Vec::new();
    for gun in GUNS.iter().filter(|g| g.kind != first && g.from <= floor) {
        let new = gun.from == floor;
        let needed = matches!(gun.kind, "gun_shotgun") || new;
        if !needed && !rng.chance(gun.often) {
            if gun.from >= 5 {
                hoard.push(gun);
            }
            continue;
        }
        let early = calm
            .iter()
            .take(if needed { 2 } else { calm.len().div_ceil(2) })
            .copied()
            .collect::<Vec<_>>();
        let index = if gun.from >= 5 && !new && !behind.is_empty() && rng.chance(50) {
            rng.pick(&behind).copied()
        } else {
            rng.pick(&early).copied().or_else(|| way.first().copied())
        };
        let Some(index) = index else {
            continue;
        };
        if shelf.lay(level, index, gun.kind, ALWAYS, Place::Far, rng) {
            let step = level.rooms[index].step;
            owned.push(Owned { gun, step });
        }
    }

    let (much, some) = (ammo_percent(floor), health_percent(floor));
    let mut need = 0;
    let mut extra = [0i64; 2];
    let mut hunger = [0i64; 3];
    let mut late: Vec<bool> = owned.iter().map(|o| o.step == 0).collect();
    for one in needs {
        let step = level.rooms.get(one.room).map_or(0, |r| r.step);
        for (i, gun) in owned.iter().enumerate() {
            if !late[i] && gun.step <= step {
                late[i] = true;
                have += gun.gun.holds;
            }
        }
        let before = parent(level, one.room);
        need += one.work[0] * much / 100;
        let mut laid = 0;
        while need > have && laid < 24 {
            let inside = if one.hard {
                laid % 3 != 0
            } else {
                laid % 3 == 1
            };
            let index = if inside { one.room } else { before };
            let own = level.rooms.get(index).map_or(0, |r| r.step);
            let short = need - have;
            if floor >= 12
                && short > 7000
                && laid < 6
                && shelf.lay(level, before, "ammo_box", ALWAYS, Place::Any, rng)
            {
                have += 5000;
                laid += 1;
                continue;
            }
            let Some(gun) = choose_ammo(&owned, own, short, rng) else {
                break;
            };
            let place = if inside { Place::Far } else { Place::Any };
            if shelf.lay(level, index, gun.ammo, ALWAYS, place, rng)
                || shelf.lay(level, one.room, gun.ammo, ALWAYS, Place::Any, rng)
                || shelf.lay(level, before, gun.ammo, ALWAYS, Place::Any, rng)
            {
                have += gun.worth;
            }
            laid += 1;
        }
        for (tier, mask) in [(0, 248), (1, 240)] {
            extra[tier] += one.work[tier + 1] * much / 100;
            for _ in 0..4 {
                let Some(gun) =
                    choose_ammo(&owned, step, extra[tier], rng).filter(|g| g.worth <= extra[tier])
                else {
                    break;
                };
                if !shelf.lay(level, one.room, gun.ammo, mask, Place::Any, rng) {
                    break;
                }
                extra[tier] -= gun.worth;
            }
        }
        if one.hard && shelf.lay(level, before, "item_healthkit", ALWAYS, Place::Any, rng) {
            hunger[0] -= 100;
        }
        if level
            .rooms
            .get(one.room)
            .is_some_and(|r| r.role == Role::Boss)
        {
            shelf.lay(level, before, armour(floor), ALWAYS, Place::Any, rng);
        }
        for (tier, mask) in [(0, ALWAYS), (1, 248), (2, 240)] {
            hunger[tier] += one.health[tier] * some / 100;
            for _ in 0..5 {
                let Some((kind, gives)) = food(hunger[tier]) else {
                    break;
                };
                let index = if one.hard || rng.chance(40) {
                    one.room
                } else {
                    before
                };
                if !shelf.lay(level, index, kind, mask, Place::Any, rng) {
                    break;
                }
                hunger[tier] -= gives;
            }
        }
    }

    for index in behind {
        shelf.lay(level, index, armour(floor), ALWAYS, Place::Near, rng);
    }
    for index in secrets {
        shelf.lay(level, index, armour(floor), ALWAYS, Place::Any, rng);
        let prize = if !hoard.is_empty() && rng.chance(60) {
            let gun = hoard.remove(rng.below(hoard.len() as u32) as usize);
            shelf.lay(level, index, gun.ammo, ALWAYS, Place::Any, rng);
            gun.kind
        } else {
            match rng.below(4) {
                0 if floor >= 10 => "powerup_sphere",
                0 | 1 if floor >= 4 => "powerup_damage",
                2 => "item_chocbar",
                _ => "food_sixpack",
            }
        };
        shelf.lay(level, index, prize, ALWAYS, Place::Any, rng);
    }
    if way.is_empty() {
        return Err("no rooms".into());
    }
    Ok(())
}
