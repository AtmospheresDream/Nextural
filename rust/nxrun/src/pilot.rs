pub mod quick;

use crate::files::{read_plain, write_atomic};
use crate::watch::{AGAIN, ANSWERS, KEYS, ORDERS};
use nxmap::plan::Room;
use nxmap::{By, Hop, Map, Need, Plan, Routes, Signal, Vec3, Zone, feeders, senders};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};

pub const PICTURES_MAX: usize = 24;
const TAKEN_MAX: usize = 60;
const LIGHT: &str = "from 100";
const SILENT: [&str; 6] = ["keep", "fast", "keys ", "hold", "hand ", "shun "];
const PLAN: &str = "plan.txt";
const PLAN_MAX: u64 = 8 << 20;
pub const STEPS_MAX: usize = 100;
const ANSWERS_MAX: u64 = 16 << 20;
const PLACE_MAX: f32 = 100_000.0;
const DEEP: usize = 12;
const TRIES: usize = 6;
const ARM_TRIES: usize = 3;
const ARM_REACH: f32 = 3000.0;
const FED: [(&str, &str, &str); 3] = [
    ("pistol", "gun_pistol", "ammo_pistol"),
    ("shotgun", "gun_shotgun", "ammo_shell"),
    ("subgun", "gun_subgun", "ammo_mach"),
];
const ROUNDS_WANTED: usize = 40;
const FADED_IN: &str = "wait 90";
const BLOW_UP: [&str; 3] = ["fight 60", "fire 240 AT", "wait 240"];
const DELAY_MAX: f64 = 18_000.0;
const PUTS: u32 = 3;
const SPRINTS: u32 = 4;
const CARRIED: &str = "wait 180 moved";
const RUN_UP: f32 = 200.0;
const SPRINT_UP: f32 = 400.0;
const HOP: f32 = 200.0;
const BREAKING: u32 = 150;
const SUNK: f32 = 60.0;
const SOLID: [&str; 9] = [
    "beast_",
    "switch_",
    "exitbutton",
    "vending",
    "xgen",
    "wgen",
    "deco",
    "box",
    "barrel",
];
const WEAK: f32 = 100.0;
const LANDINGS: usize = 3;
const PUSHED: f32 = 40.0;
const PRESS_TRIES: usize = 3;
const FOE_NEAR: f32 = 900.0;
const VIEW_EVERY: f32 = 700.0;

const LATE: Duration = Duration::from_secs(3);
const HUNTS: usize = 90;
const VAIN: usize = 6;
const ROOM: f32 = 200.0;
const BORN_NEAR: f32 = 200.0;
const IN_REACH: f32 = 180.0;
const EYE: f32 = 141.0;
const TALL: f32 = 160.0;
const OLD: &str = "The Nextural in this game folder is older than this server. Healing, weaken and the count of living enemies do not work with it. Install the Nextural that came with this server with nx-install, or ask the player to.";
const REAL: &str = "The health was real. The player fights from where he stands and does not dodge, so a person loses less. In the game's own e1m2, e1m3 and e4m2 the same player died after 43 to 55 seconds. A level in which he lives about as long is about as hard.";
const TOPPED_UP: &str = "The player's health was filled up after every hit, so this does not show that a person survives. damage_taken is what a person would have lost on this way.";
const GUNS: [&str; 8] = [
    "pistol", "shotgun", "subgun", "remote", "launcher", "flame", "tripmine", "bloop",
];
const LOADED: [Option<usize>; 8] = [
    Some(5),
    Some(0),
    Some(4),
    None,
    Some(6),
    Some(7),
    None,
    None,
];

pub static WALKING: AtomicBool = AtomicBool::new(false);
pub static OVER: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Debug, Default)]
pub struct Seen {
    how: String,
    point: usize,
    at: Vec3,
    health: f32,
    armour: f32,
    hurt: f32,
    time: f32,
    ended: bool,
    pictures: usize,
    foe: f32,
    keys: Vec<&'static str>,
    ammo: String,
    rounds: usize,
    foes: Vec<(u32, Vec3)>,
}

fn seen(line: &str) -> Option<Seen> {
    let mut words = line.split_ascii_whitespace().skip(1);
    let how = words.next()?.to_owned();
    let n: Vec<f32> = words
        .map(|w| w.parse().unwrap_or(0.0))
        .map(|v: f32| {
            if v.is_nan() {
                0.0
            } else {
                v.clamp(-PLACE_MAX, PLACE_MAX)
            }
        })
        .collect();
    let get = |i: usize| n.get(i).copied();
    let count = |i: usize| get(i).unwrap_or(0.0).max(0.0) as usize;
    get(38)?;
    let mut ammo = Vec::new();
    let mut rounds = 0;
    for (i, (gun, loaded)) in GUNS.iter().zip(LOADED).enumerate() {
        if count(15 + i) > 0 {
            let ready = loaded.map_or(0, |at| count(31 + at));
            let all = ready + count(23 + i);
            ammo.push(format!("{gun} {all}"));
            rounds += all;
        }
    }
    Some(Seen {
        how,
        point: count(0),
        at: [get(1)?, get(2)?, get(3)?],
        health: get(5)?,
        armour: get(6)?,
        hurt: get(7)?,
        time: get(8)?,
        ended: count(9) > 0,
        pictures: count(10),
        foe: get(11)?,
        keys: ["red", "blue", "green"]
            .into_iter()
            .enumerate()
            .filter(|(i, _)| count(12 + i) > 0)
            .map(|(_, k)| k)
            .collect(),
        ammo: ammo.join(", "),
        rounds,
        foes: n
            .get(39..)
            .unwrap_or_default()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[id, x, y, z]| (id as u32, [x, y, z]))
            .collect(),
    })
}

fn useful(kind: &str, carried: &str) -> bool {
    FED.iter()
        .any(|(gun, itself, rounds)| kind == *itself || kind == *rounds && carried.contains(gun))
}

enum Trouble {
    Over,
    Stuck(String),
}

type Done<T> = Result<T, Trouble>;

fn stuck<T>(why: String) -> Done<T> {
    Err(Trouble::Stuck(why))
}

pub struct Game {
    mods: PathBuf,
    ended: Arc<AtomicBool>,
    route: u64,
    read: usize,
    until: Instant,
    begun: Instant,
    play: Duration,
    now: Seen,
    old: bool,
    version: u32,
    done: usize,
    times: Vec<f32>,
}

impl Game {
    pub fn new(mods: &Path, route: u64, time: Duration, ended: Arc<AtomicBool>) -> Self {
        Self {
            mods: mods.to_owned(),
            ended,
            route,
            read: 0,
            until: Instant::now() + time,
            begun: Instant::now(),
            play: time,
            now: Seen::default(),
            old: false,
            version: 0,
            done: 0,
            times: Vec::new(),
        }
    }

    fn new_lines(&mut self) -> Vec<String> {
        let data = read_plain(&self.mods.join(ANSWERS), ANSWERS_MAX).unwrap_or_default();
        let fresh = data.get(self.read..).unwrap_or_default();
        let whole = fresh.iter().rposition(|b| *b == b'\n').map_or(0, |n| n + 1);
        self.read += whole;
        String::from_utf8_lossy(fresh.get(..whole).unwrap_or_default())
            .lines()
            .map(str::to_owned)
            .collect()
    }

    pub fn again(&mut self, keys: &str, keep: &str, fast: bool) -> Option<Seen> {
        self.ready().ok()?;
        write_atomic(&self.mods.join(AGAIN), keys.as_bytes()).ok()?;
        let fast = format!("fast {}", u8::from(fast));
        let keep = format!("keep {keep}");
        let lines = [&keep, "hold 1", &fast, "keys 1", LIGHT, "again"].map(String::from);
        let _ = self.act(&lines);
        Some(self.now.clone())
    }

    fn keys(&self) -> String {
        let data = read_plain(&self.mods.join(KEYS), ANSWERS_MAX).unwrap_or_default();
        String::from_utf8_lossy(&data).into_owned()
    }

    fn over(&self) -> bool {
        OVER.load(Ordering::Relaxed)
            || self.ended.load(Ordering::Relaxed)
            || Instant::now() > self.until
    }

    fn ready(&mut self) -> Done<()> {
        let mark = format!("ready {}", self.route);
        loop {
            self.read = 0;
            let lines = self.new_lines();
            let version = lines.first().and_then(|l| l.strip_prefix(&mark));
            if let Some(version) = version.filter(|v| v.is_empty() || v.starts_with(' ')) {
                self.read = mark.len() + version.len() + 1;
                self.begun = Instant::now();
                self.old = version.is_empty();
                self.version = version.trim().parse().unwrap_or(1);
                return Ok(());
            }
            if self.over() {
                return Err(Trouble::Over);
            }
            sleep(Duration::from_millis(50));
        }
    }

    fn send(&self, lines: &str) -> Done<()> {
        write_atomic(&self.mods.join(ORDERS), lines.as_bytes()).map_err(|_| Trouble::Over)
    }

    fn act(&mut self, lines: &[String]) -> Done<Result<(), usize>> {
        if lines.is_empty() {
            return Ok(Ok(()));
        }
        self.done = 0;
        self.times.clear();
        self.send(&(lines.join("\n") + "\n"))?;
        let wanted = lines
            .iter()
            .filter(|l| !SILENT.iter().any(|s| l.starts_with(s)))
            .count();
        loop {
            for line in self.new_lines() {
                let Some(now) = seen(&line) else {
                    continue;
                };
                let good = now.how == "done";
                self.times.push(now.time - self.now.time);
                self.now = now;
                if self.now.ended {
                    return Ok(Ok(()));
                }
                if !good {
                    return Ok(Err(self.done));
                }
                self.done += 1;
                if self.done == wanted {
                    return Ok(Ok(()));
                }
            }
            if self.over() {
                return Err(Trouble::Over);
            }
            sleep(Duration::from_millis(20));
        }
    }

    fn one(&mut self, line: String) -> Done<bool> {
        Ok(self.act(&[line])?.is_ok())
    }

    fn foes(&mut self) -> Done<Vec<(u32, Vec3)>> {
        if !self.old {
            self.one("foes".into())?;
        }
        Ok(std::mem::take(&mut self.now.foes))
    }
}

struct Picture {
    text: Value,
}

struct Order {
    line: String,
    hops: Vec<usize>,
}

fn recognise(map: &Map, skill: u32, born: &mut BTreeMap<usize, u32>, foes: &[(u32, Vec3)]) {
    let mut known: BTreeSet<_> = born.values().copied().collect();
    for &(id, at) in foes {
        if !known.insert(id) {
            continue;
        }
        let near = map
            .zones
            .iter()
            .enumerate()
            .filter(|(i, z)| z.opponent() && !born.contains_key(i))
            .filter(|(_, z)| z.skill & (1 << skill) != 0 && gap(z.at, at) < BORN_NEAR)
            .min_by(|a, b| gap(a.1.at, at).total_cmp(&gap(b.1.at, at)));
        if let Some((i, _)) = near {
            born.insert(i, id);
        }
    }
}

#[derive(Clone, Default)]
struct Mind {
    here: usize,
    opened: BTreeSet<usize>,
    sent: BTreeMap<Signal, usize>,
    used: BTreeSet<usize>,
    keys: BTreeSet<String>,
}

#[derive(Clone, Default)]
struct Gain {
    opened: Vec<usize>,
    sent: Vec<Signal>,
    used: Vec<usize>,
    key: Option<String>,
    here: Option<usize>,
}

impl Mind {
    fn take(&mut self, gain: &Gain) {
        self.opened.extend(&gain.opened);
        for &s in &gain.sent {
            *self.sent.entry(s).or_default() += 1;
        }
        self.used.extend(&gain.used);
        self.keys.extend(gain.key.clone());
        if let Some(here) = gain.here {
            self.here = here;
        }
    }
}

impl Gain {
    fn add(&mut self, more: Self) {
        self.opened.extend(more.opened);
        self.sent.extend(more.sent);
        self.used.extend(more.used);
        self.key = more.key.or(self.key.take());
        self.here = more.here.or(self.here);
    }
}

fn callers(map: &Map, zone: &Zone, skill: u32) -> Vec<usize> {
    senders(map, zone.tag)
        .filter(|&i| {
            map.zones.get(i).is_some_and(|z| {
                !std::ptr::eq(zone, z)
                    && z.present(1 << skill)
                    && zone.accepts(z.signal())
                    && (!z.kind.starts_with("beast_") || z.opponent())
            })
        })
        .collect()
}

impl Mind {
    fn received(&self, zone: &Zone) -> usize {
        zone.inputs().filter_map(|s| self.sent.get(&s)).sum()
    }

    fn counter(&self, map: &Map, zone: &Zone, skill: u32) -> Result<Option<Vec<usize>>, String> {
        let count = senders(map, zone.tag)
            .filter(|&i| map.zones.get(i).is_some_and(|z| z.present(1 << skill)))
            .count();
        let need = zone.needed(count);
        let seen = self.received(zone);
        if seen >= need {
            return Ok(None);
        }
        let mut all = callers(map, zone, skill);
        all.retain(|&i| !self.used.contains(&i) || map.zones.get(i).is_some_and(Zone::repeats));
        if all.is_empty() || need.saturating_sub(seen) > all.len().saturating_add(64) {
            return Err(format!(
                "{} needs {} more open messages",
                named(zone),
                need - seen
            ));
        }
        Ok(Some(all))
    }

    fn cross(&mut self, map: &Map, routes: &Routes, hops: &[Hop]) -> Gain {
        let mut gain = Gain::default();
        routes.trigger_entries(hops, |i| {
            if let Some(z) = map.zones.get(i)
                && !self.used.contains(&i)
                && (z.tag == 0 || self.received(z) > 0)
            {
                let more = effect(map, routes, i);
                self.take(&more);
                gain.add(more);
            }
        });
        gain
    }
}

fn effect(map: &Map, routes: &Routes, i: usize) -> Gain {
    let Some(zone) = map.zones.get(i) else {
        return Gain::default();
    };
    let signal = zone.signal();
    let open = routes.barriers.iter().enumerate();
    let open = open.filter(|(_, b)| match &b.need {
        Need::Tag(_) => map.zones.get(b.zone).is_some_and(|z| z.accepts(signal)),
        Need::Power(field) => feeders(map, field).any(|f| f == i),
        _ => false,
    });
    Gain {
        opened: open.map(|(b, _)| b).collect(),
        sent: if signal.tag == 0 {
            Vec::new()
        } else {
            vec![signal]
        },
        used: vec![i],
        ..Gain::default()
    }
}

struct Pilot<'a> {
    map: &'a Map,
    routes: Routes<'a>,
    skill: u32,
    game: Game,
    mind: Mind,
    failed: BTreeSet<usize>,
    busy: Vec<usize>,
    doubted: BTreeSet<usize>,
    taken: BTreeSet<usize>,
    views: Vec<(Option<usize>, Vec3)>,
    trail: Vec<Vec3>,
    pictures: Vec<Picture>,
    show_rooms: bool,
    events: Vec<Value>,
    aim: String,
    first: Option<usize>,
    rooms: Vec<Room>,
    born: BTreeMap<usize, u32>,
    note: Option<(&'static str, String)>,
    walked_here: bool,
    mortal: bool,
    from: Option<Vec3>,
    toward: Vec3,
}

fn round(v: Vec3) -> [i64; 3] {
    v.map(|n| n.round() as i64)
}

fn spot(p: Vec3) -> String {
    let [x, y, z] = p;
    format!("{x:.0} {y:.0} {z:.0}")
}

fn gap(a: Vec3, b: Vec3) -> f32 {
    let ([ax, _, az], [bx, _, bz]) = (a, b);
    (ax - bx).hypot(az - bz)
}

fn raised(p: Vec3, by: f32) -> Vec3 {
    let [x, y, z] = p;
    [x, y + by, z]
}

fn named(zone: &Zone) -> String {
    format!("{} at {:?}", zone.kind, round(zone.at))
}

fn relay(zone: &Zone) -> bool {
    matches!(
        zone.kind.as_str(),
        "timed_trig" | "trigcounter" | "toastcounter"
    )
}

fn chain<'a>(
    map: &'a Map,
    mut i: usize,
    mut zone: &'a Zone,
    skill: u32,
    mind: &Mind,
) -> Result<Vec<(usize, &'a Zone)>, String> {
    let mut links = Vec::new();
    let mut seen = BTreeSet::new();
    loop {
        if !seen.insert(i) {
            return Err(format!("the tags form a loop at {}", named(zone)));
        }
        links.push((i, zone));
        if !relay(zone) || mind.received(zone) > 0 {
            break;
        }
        let sources = callers(map, zone, skill);
        if sources.is_empty() && zone.accepts(zone.signal()) {
            return Err(format!("the tags form a loop at {}", named(zone)));
        }
        let [next] = sources[..] else {
            break;
        };
        let Some(source) = map.zones.get(next) else {
            break;
        };
        if !relay(source) || zone.needed(1) > 1 {
            break;
        }
        (i, zone) = (next, source);
    }
    Ok(links)
}

impl<'a> Pilot<'a> {
    fn new(map: &'a Map, game: Game, skill: u32) -> Self {
        Self {
            map,
            routes: Routes::new(map),
            skill,
            game,
            mind: Mind::default(),
            failed: BTreeSet::new(),
            busy: Vec::new(),
            doubted: BTreeSet::new(),
            taken: BTreeSet::new(),
            views: Vec::new(),
            trail: Vec::new(),
            pictures: Vec::new(),
            show_rooms: false,
            events: Vec::new(),
            aim: String::new(),
            first: None,
            rooms: Vec::new(),
            born: BTreeMap::new(),
            note: None,
            walked_here: false,
            mortal: false,
            from: None,
            toward: [0.0; 3],
        }
    }

    fn begin(&mut self) -> Done<()> {
        self.game.ready()?;
        let foes = self.game.foes()?;
        recognise(self.map, self.skill, &mut self.born, &foes);
        self.game.one(FADED_IN.to_owned())?;
        self.first = self.routes.stands(self.game.now.at);
        self.trail.push(self.game.now.at);
        self.from.map_or(Ok(()), |at| self.put(at))
    }

    fn floor(&self, at: Vec3) -> Done<usize> {
        let node = self.routes.standing(at);
        if let Some(node) = node.filter(|&n| gap(self.routes.at(n), at) < 96.0) {
            return Ok(node);
        }
        let near = self.routes.floor_near(at).map_or(String::new(), |p| {
            format!(". The nearest floor is at {:?}", round(p))
        });
        stuck(format!(
            "there is no floor to stand on near {:?}{near}",
            round(at)
        ))
    }

    fn put(&mut self, at: Vec3) -> Done<()> {
        if self.game.version < PUTS {
            return stuck(format!("the player cannot be put anywhere. {OLD}"));
        }
        self.floor(at)?;
        if !self.game.one(format!("put {}", spot(at)))? {
            if self.game.now.how == "died" {
                return stuck("the player died".into());
            }
            return stuck(format!(
                "the game could not put the player at {:?}",
                round(at)
            ));
        }
        self.game.one("wait 180 still".into())?;
        if self.game.now.how == "died" {
            return stuck("the player died".into());
        }
        self.first = self.routes.stands(self.game.now.at);
        self.trail.push(self.game.now.at);
        Ok(())
    }

    fn passed(&mut self, here: usize) -> bool {
        let Some(first) = self.first else {
            return false;
        };
        let known = self.routes.path(first, &[here], &self.mind.opened, &[]);
        let all: BTreeSet<usize> = (0..self.routes.barriers.len()).collect();
        let way = match known {
            None => self.routes.path(first, &[here], &all, &[]),
            Some(_) => None,
        };
        let open = self
            .routes
            .barriers_on(&way.unwrap_or_default(), &self.mind.opened);
        for &barrier in &open {
            self.event(format!("came through {}", self.door(barrier)));
        }
        self.mind.opened.extend(&open);
        !open.is_empty()
    }

    fn room(&self, at: Vec3) -> Option<&str> {
        let inside = self.rooms.iter().find(|r| r.outline.holds(at));
        inside.map(|r| r.name.as_str())
    }

    fn went_off(&mut self, i: usize) {
        self.mind.take(&effect(self.map, &self.routes, i));
    }

    fn ahead(&self, to: Vec3) -> Option<&'a Zone> {
        let here = self.game.now.at;
        let long = gap(here, to).max(1.0);
        let [x, y, z] = here;
        let [tx, _, tz] = to;
        let front = [
            x + (tx - x) / long * 40.0,
            y + TALL / 2.0,
            z + (tz - z) / long * 40.0,
        ];
        let open = |i: usize| {
            let mut opened = self.mind.opened.iter();
            opened.any(|b| self.routes.barriers.get(*b).is_some_and(|b| b.zone == i))
        };
        let things = self.map.zones.iter().enumerate().filter(|(i, z)| {
            let solid = SOLID.iter().any(|s| z.kind.contains(s));
            (z.spec == "mover" || solid) && self.there(z) && !open(*i)
        });
        things
            .map(|(i, z)| (self.routes.nearest_part(i, front), z))
            .filter(|((part, _), _)| {
                let ([_, py, _], [_, fy, _]) = (*part, front);
                gap(*part, front) < 48.0 && (py - fy).abs() < TALL / 2.0
            })
            .min_by(|a, b| a.0.1.total_cmp(&b.0.1))
            .map(|(_, z)| z)
    }

    fn zone(&self, i: usize) -> Option<&'a Zone> {
        self.map.zones.get(i)
    }

    fn there(&self, zone: &Zone) -> bool {
        zone.present(1 << self.skill)
    }

    fn event(&mut self, did: String) {
        let now = &self.game.now;
        self.events.push(json!({
            "did": did,
            "at": round(now.at),
            "time": (f64::from(now.time) * 10.0).round() / 10.0,
        }));
    }

    fn picture(&mut self, from: Vec3, to: Vec3, more: Value) -> [String; 2] {
        let number = self.pictures.len() + 1;
        let mut text = json!({"picture": number, "from": round(from), "looking_at": round(to)});
        if let (Some(all), Some(more)) = (text.as_object_mut(), more.as_object()) {
            all.extend(more.clone());
        }
        self.pictures.push(Picture { text });
        [format!("look {}", spot(to)), "shot".to_owned()]
    }

    fn walked(&mut self, hops: &[Hop]) -> Vec<Order> {
        let mut orders = Vec::new();
        let mut going: Vec<(Vec3, usize)> = Vec::new();
        let mortal = self.mortal;
        let order = |line: String, hop: usize| Order {
            line,
            hops: vec![hop],
        };
        let mut low = false;
        let ducks = self.game.version >= SPRINTS;
        let close = |going: &mut Vec<(Vec3, usize)>, orders: &mut Vec<Order>, low: bool| {
            let Some(&(_, last)) = going.last() else {
                return;
            };
            let points: Vec<String> = going.iter().map(|g| spot(g.0)).collect();
            orders.push(Order {
                line: format!("{} {}", if low { "crawl" } else { "go" }, points.join(" ")),
                hops: going.drain(..).map(|g| g.1).collect(),
            });
            if mortal {
                orders.push(order("fight 3600".to_owned(), last));
            }
        };
        for (i, pair) in hops.windows(2).enumerate() {
            let [from, to] = pair else { continue };
            let i = i + 1;
            if to.by != By::Foot {
                close(&mut going, &mut orders, low);
                low = false;
            }
            match to.by {
                By::Foot => {
                    let lower = ducks && self.routes.low(from.at, to.at);
                    if lower != low {
                        close(&mut going, &mut orders, low);
                        low = lower;
                    }
                    for at in self.new_views(from.at, to.at) {
                        going.push((at, i));
                        close(&mut going, &mut orders, low);
                        orders.extend(self.view(at).map(|line| order(line, i)));
                    }
                    going.push((to.at, i));
                }
                By::Leap | By::Sprint => {
                    let (verb, long) = if to.by == By::Leap {
                        ("leap", RUN_UP)
                    } else {
                        ("sprint", SPRINT_UP)
                    };
                    if gap(from.at, to.at) > HOP {
                        let start = self.routes.run_up(from.at, to.at, long);
                        if gap(start, from.at) > 48.0 {
                            going.push((start, i));
                        }
                    }
                    close(&mut going, &mut orders, low);
                    let line = format!("{verb} {} {}", spot(from.at), spot(to.at));
                    orders.push(order(line, i));
                }
                By::Lift(zone) => {
                    let [_, floor, _] = to.at;
                    let (middle, level) = self.routes.lift(zone, floor).unwrap_or((from.at, floor));
                    going.push((middle, i));
                    close(&mut going, &mut orders, low);
                    orders.push(order("wait 420 moved".to_owned(), i));
                    orders.push(order(format!("wait 1800 level {level:.0}"), i));
                    going.push((to.at, i));
                }
                By::Break(zone) => {
                    going.push((from.at, i));
                    close(&mut going, &mut orders, low);
                    let (part, _) = self.routes.nearest_part(zone, from.at);
                    orders.push(order(format!("fire {BREAKING} {}", spot(part)), i));
                    orders.push(order("wait 240 still".to_owned(), i));
                }
                By::Ladder | By::Shaft(_) => {
                    close(&mut going, &mut orders, low);
                    orders.push(order(format!("climb {}", spot(to.at)), i));
                }
                By::Water => {
                    close(&mut going, &mut orders, low);
                    orders.push(order(format!("swim {}", spot(to.at)), i));
                }
                By::Teleport => {
                    close(&mut going, &mut orders, low);
                    orders.push(order(CARRIED.to_owned(), i));
                }
                By::Throw => {
                    close(&mut going, &mut orders, low);
                    orders.push(order("wait 400 still".to_owned(), i));
                }
            }
        }
        close(&mut going, &mut orders, low);
        orders
    }

    fn went(&mut self, hops: &[Hop], stopped: Option<&Order>, point: usize) {
        let done = stopped.map_or(hops.len(), |o| {
            let hop = o.hops.get(point).or(o.hops.last());
            hop.copied().unwrap_or_default()
        });
        for pair in hops.get(..done).unwrap_or_default().windows(2) {
            let [from, to] = pair else { continue };
            if !matches!(to.by, By::Teleport | By::Throw) {
                self.trail.extend(along(from.at, to.at));
            }
            self.trail.push(to.at);
        }
        self.trail.push(self.game.now.at);
    }

    fn new_views(&mut self, from: Vec3, to: Vec3) -> Vec<Vec3> {
        let mut out = Vec::new();
        if !self.show_rooms {
            return out;
        }
        let mut inside = (None, 0);
        for at in along(from, to) {
            let node = self.routes.standing(at);
            let room = node.and_then(|node| self.routes.room(node));
            inside = (room, if inside.0 == room { inside.1 + 1 } else { 0 });
            let deep = inside.1 >= 4 || at == to;
            let new = room.is_some() && !self.views.iter().any(|v| v.0 == room);
            let long = self.views.iter().all(|v| gap(v.1, at) > VIEW_EVERY);
            let more = self.pictures.len() + out.len() + 1 < TAKEN_MAX;
            if more && (deep && new || long) {
                self.views.push((room, at));
                out.push(at);
            }
        }
        out
    }

    fn view(&mut self, at: Vec3) -> [String; 2] {
        let to = self.routes.outlook(at);
        let more = self.room(at).map_or(json!({}), |r| json!({"room": r}));
        self.picture(at, to, more)
    }

    fn standing(&mut self) -> Done<usize> {
        for _ in 0..LANDINGS {
            if let Some(node) = self.routes.stands(self.game.now.at) {
                return Ok(node);
            }
            self.game.one("wait 180 still".into())?;
        }
        stuck("the player is outside the floor that nxmap knows".into())
    }

    fn follow(&mut self, hops: &[Hop]) -> Done<Result<(), String>> {
        let (pictures, views) = (self.pictures.len(), self.views.len());
        let here = self.game.now.at;
        if hops.iter().any(|h| h.by == By::Sprint) && self.game.version < SPRINTS {
            return Ok(Err(format!(
                "the way needs a jump that only a sprint makes. {OLD}"
            )));
        }
        let mut whole = hops.to_vec();
        if let Some(first) = hops.first().filter(|h| gap(h.at, here) > 40.0) {
            whole.insert(0, Hop { at: here, ..*first });
        }
        let orders = self.walked(&whole);
        if self.mortal && self.game.now.health < WEAK {
            self.game.one("heal".into())?;
        }
        let mut next = 0;
        let result = loop {
            let left = orders.iter().skip(next);
            let lines: Vec<String> = left.map(|o| o.line.clone()).collect();
            let at = match self.game.act(&lines) {
                Ok(Ok(())) => break Ok(()),
                Ok(Err(at)) => at,
                Err(over) => {
                    self.went(&whole, orders.get(next + self.game.done), 0);
                    return Err(over);
                }
            };
            next += at;
            let mut after = orders.iter().enumerate().skip(next + 1);
            let after = after.find(|(_, o)| !o.line.starts_with("fight"));
            match after.filter(|(_, o)| self.game.now.how == "sent" && o.line == CARRIED) {
                Some((at, _)) => next = at + 1,
                None => break Err(next),
            }
        };
        let point = self.game.now.point;
        let stopped = result.err().and_then(|at| orders.get(at));
        self.went(&whole, stopped, point);
        if result.is_ok() {
            self.mind.cross(self.map, &self.routes, hops);
        }
        let Err(at) = result else {
            return Ok(Ok(()));
        };
        let taken = orders.iter().take(at).filter(|o| o.line == "shot").count();
        self.pictures.truncate(pictures + taken);
        self.views.truncate(views + taken);
        let doing = orders.get(at).map_or("", |o| o.line.as_str());
        let toward = doing.split_ascii_whitespace().skip(1 + point * 3).take(3);
        let toward: Vec<&str> = toward.collect();
        let mut goal = toward.iter().filter_map(|n| n.parse().ok());
        let goal = [0, 1, 2].map(|_| goal.next().unwrap_or(0.0));
        self.toward = goal;
        let thing = self.in_the_way(goal);
        let how = self.game.now.how.as_str();
        Ok(Err(match (doing.split(' ').next(), how) {
            (_, "died") => "the player died".into(),
            (_, "sent") => format!(
                "{} sent the player to {:?} on the way to [{}]",
                self.sender(),
                round(self.game.now.at),
                toward.join(", ")
            ),
            (Some("go" | "crawl"), "fell") => {
                format!("fell off the way to [{}]", toward.join(", "))
            }
            (Some("go" | "crawl"), _) => format!(
                "something is in the way to [{}], probably {thing}",
                toward.join(", ")
            ),
            (Some(verb @ ("leap" | "sprint")), _) => {
                let rest = doing.get(verb.len() + 1..).unwrap_or_default();
                let n: Vec<&str> = rest.split(' ').collect();
                let (from, to) = n.split_at(n.len() / 2);
                format!(
                    "{} from [{}] to [{}] failed, and he came down at {:?}",
                    if verb == "leap" {
                        "the jump"
                    } else {
                        "the running jump"
                    },
                    from.join(", "),
                    to.join(", "),
                    round(self.game.now.at)
                )
            }
            (Some("swim"), _) => format!(
                "could not swim to [{}]. Look there for an opening lower than the player ({TALL:.0}), or an edge more than 96 above the water",
                toward.join(", ")
            ),
            (Some("fight"), _) => "a fight lasted longer than a minute".into(),
            (Some("wait"), _) if doing.ends_with("moved") => "the lift did not start".into(),
            (Some("wait"), _) => "the lift did not arrive".into(),
            (Some(what), _) => format!("could not {what}"),
            _ => "could not go on".into(),
        }))
    }

    fn in_the_way(&self, goal: Vec3) -> String {
        if let Some(zone) = self.ahead(goal) {
            return named(zone);
        }
        let here = self.game.now.at;
        let doors = self.map.zones.iter().filter(|z| {
            matches!(z.kind.as_str(), "swingdoor" | "rotdoor" | "wooddoor") && self.there(z)
        });
        let near = doors.min_by(|a, b| gap(a.at, here).total_cmp(&gap(b.at, here)));
        match near.filter(|z| gap(z.at, here) < 200.0) {
            Some(door) => format!("the open leaf of {}", named(door)),
            None => "a part of the map itself, such as a wall, a prop or a step".to_owned(),
        }
    }

    fn sender(&self) -> String {
        let here = self.game.now.at;
        let zones = &self.map.zones;
        let arrives = |tag: i64| zones.iter().any(|z| z.tag == tag && gap(z.at, here) < ROOM);
        let mut senders = zones.iter().filter(|z| {
            matches!(z.kind.as_str(), "telezone" | "teleport") && z.sends != 0 && arrives(z.sends)
        });
        senders.next().map_or("something".to_owned(), named)
    }

    fn touch(&mut self, zone: &Zone, deep: usize) -> Done<()> {
        let goals = self.routes.touching(zone.at);
        self.reach(&goals, &named(zone), deep)?;
        self.dive(zone.at)
    }

    fn dive(&mut self, at: Vec3) -> Done<()> {
        let over = self.game.now.at;
        let ([_, y, _], [_, bottom, _]) = (over, at);
        if self.routes.sunk(at).is_empty() || bottom > y - SUNK {
            return Ok(());
        }
        for to in [at, over] {
            if !self.game.one(format!("swim {}", spot(to)))? {
                return stuck(format!("could not dive to {:?}", round(at)));
            }
        }
        Ok(())
    }

    fn reach(&mut self, goals: &[usize], what: &str, deep: usize) -> Done<()> {
        let mut blocked = Vec::new();
        let mut last = String::new();
        for _ in 0..TRIES {
            let from = self.standing()?;
            if let Some(hops) = self.routes.path(from, goals, &self.mind.opened, &blocked) {
                match self.follow(&hops)? {
                    Ok(()) => return Ok(()),
                    Err(why) => last = why,
                }
                if self.game.now.how == "died" {
                    return stuck("the player died".into());
                }
                if let Some(shut) = self.still_shut(&hops) {
                    let door = self.door(shut);
                    if !self.doubted.insert(shut) {
                        return stuck(format!(
                            "{last}, on the way to {what}. The way leads through {door}. What opens it has gone off twice, so either it is still shut or something beside it is in the way: look there with run_game"
                        ));
                    }
                    self.event(format!("found {door} still shut"));
                    continue;
                }
                if self.game.now.how == "sent" {
                    blocked.push(self.toward);
                    continue;
                }
                let near = self.game.now.foe;
                if (0.0..FOE_NEAR).contains(&near) {
                    self.game.one("fight 600".into())?;
                    continue;
                }
                if let Some(off) = self.routes.step_off(self.game.now.at) {
                    self.game.one(format!("go {}", spot(off)))?;
                    continue;
                }
                let ahead = hops
                    .iter()
                    .map(|h| h.at)
                    .filter(|p| gap(*p, self.game.now.at) > 24.0)
                    .min_by(|a, b| gap(*a, self.game.now.at).total_cmp(&gap(*b, self.game.now.at)));
                if !blocked.is_empty() || !last.contains("lift") {
                    blocked.extend(ahead);
                }
                continue;
            }
            if self.passed(from) {
                continue;
            }
            if !blocked.is_empty() {
                break;
            }
            let all: BTreeSet<usize> = (0..self.routes.barriers.len()).collect();
            let Some(hops) = self.routes.path(from, goals, &all, &[]) else {
                return stuck(self.no_way(from, goals, what, &all));
            };
            let Some(barrier) = self
                .routes
                .barriers_on(&hops, &self.mind.opened)
                .into_iter()
                .find(|&b| {
                    self.routes
                        .barriers
                        .get(b)
                        .is_some_and(|b| b.need != Need::Force)
                })
            else {
                return stuck(format!("the way to {what} is closed"));
            };
            let door = self.door(barrier);
            if deep == 0 {
                return stuck(format!(
                    "too many locks behind each other, the last is {door}"
                ));
            }
            if self.busy.contains(&barrier) {
                return stuck(format!(
                    "{door} is locked, and what opens it lies behind it: {what}"
                ));
            }
            self.busy.push(barrier);
            let done = self.unlock(barrier, deep - 1);
            self.busy.pop();
            done?;
        }
        stuck(format!("{last}, on the way to {what}"))
    }

    fn still_shut(&mut self, hops: &[Hop]) -> Option<usize> {
        let here = self.game.now.at;
        let shut = self
            .routes
            .barriers_on(hops, &BTreeSet::new())
            .into_iter()
            .find(|b| {
                let barrier = self.routes.barriers.get(*b);
                self.mind.opened.contains(b)
                    && barrier.is_some_and(|b| {
                        matches!(b.need, Need::Tag(_) | Need::Power(_))
                            && gap(b.at, raised(here, 100.0)) < 300.0
                    })
            })?;
        if let Some(Need::Tag(tag)) = self.routes.barriers.get(shut).map(|b| &b.need) {
            self.mind.sent.retain(|s, _| s.tag != *tag);
        }
        self.mind.opened.remove(&shut);
        Some(shut)
    }

    fn arm(&mut self) -> Done<()> {
        for _ in 0..ARM_TRIES {
            if self.game.now.rounds >= ROUNDS_WANTED {
                break;
            }
            let here = self.game.now.at;
            let empty = self.game.now.rounds == 0;
            let mut near: Vec<(usize, &Zone)> = (0..self.map.zones.len())
                .filter_map(|i| Some((i, self.zone(i)?)))
                .filter(|(i, z)| {
                    useful(&z.kind, &self.game.now.ammo)
                        && self.there(z)
                        && !self.taken.contains(i)
                        && (empty || gap(z.at, here) < ARM_REACH)
                })
                .collect();
            near.sort_by(|a, b| gap(a.1.at, here).total_cmp(&gap(b.1.at, here)));
            let from = self.standing()?;
            let open = near.into_iter().find_map(|(i, zone)| {
                let goals = self.routes.touching(zone.at);
                let way = self.routes.path(from, &goals, &self.mind.opened, &[]);
                way.map(|_| (i, zone))
            });
            let Some((i, zone)) = open else {
                break;
            };
            self.taken.insert(i);
            match self.touch(zone, 0) {
                Ok(()) | Err(Trouble::Stuck(_)) if self.game.now.how != "died" => {}
                Ok(()) => return stuck("the player died".into()),
                Err(over) => return Err(over),
            }
        }
        Ok(())
    }

    fn no_way(
        &mut self,
        from: usize,
        goals: &[usize],
        what: &str,
        all: &BTreeSet<usize>,
    ) -> String {
        let Some(&goal) = goals.first() else {
            return format!("there is no floor from which {what} can be reached");
        };
        let to = self.routes.at(goal);
        let near = self.routes.nearest_to(from, to, all).unwrap_or(to);
        let ends = self.routes.missing_step(from, goals, all).unwrap_or_else(|| {
            "Look there for a step that is too high, a gap that is too wide, or an opening that is too small".into()
        });
        format!(
            "the map has no way to {what}, even with every door open. The nearest place that a player reaches is {:?}, {:.0} units from it. {ends}",
            round(near),
            gap(near, to).hypot(near[1] - to[1])
        )
    }

    fn door(&self, barrier: usize) -> String {
        let zone = self.routes.barriers.get(barrier).map(|b| b.zone);
        zone.and_then(|i| self.zone(i))
            .map(named)
            .unwrap_or_default()
    }

    fn unlock(&mut self, barrier: usize, deep: usize) -> Done<()> {
        let Some(need) = self.routes.barriers.get(barrier).map(|b| b.need.clone()) else {
            return Ok(());
        };
        let door = self.door(barrier);
        match need {
            Need::Force => {}
            Need::Key(color) => {
                if !self.game.now.keys.contains(&color.as_str()) {
                    self.fetch(&color, &door, deep)?;
                }
            }
            Need::Tag(_) => {
                if let Some(z) = self
                    .routes
                    .barriers
                    .get(barrier)
                    .and_then(|b| self.zone(b.zone))
                {
                    self.set_off(z, &door, deep)?;
                }
            }
            Need::Power(field) => {
                let feeders = feeders(self.map, &field).collect();
                let none = format!(
                    "{door} goes off with a generator (xgen) or a switch linked to it, and the map has neither"
                );
                self.any_of(feeders, none, &door, deep)?;
            }
            Need::Never => return stuck(format!("{door} never opens, because it has a tag")),
        }
        self.mind.opened.insert(barrier);
        Ok(())
    }

    fn fetch(&mut self, color: &str, door: &str, deep: usize) -> Done<()> {
        let kind = format!("item_{color}key");
        let keys: Vec<&Zone> = self
            .map
            .zones
            .iter()
            .filter(|z| z.kind == kind && self.there(z))
            .collect();
        let mut why = format!("no {kind} is placed, and {door} needs it");
        for key in keys {
            match self.touch(key, deep) {
                Ok(()) => {
                    self.game.one("wait 10".into())?;
                    if self.game.now.keys.contains(&color) {
                        self.event(format!("took {kind} for {door}"));
                        return Ok(());
                    }
                    why = format!("stood on {} and did not get it", named(key));
                }
                Err(Trouble::Stuck(new)) => why = new,
                Err(over) => return Err(over),
            }
        }
        stuck(why)
    }

    fn set_off(&mut self, zone: &Zone, wanted: &str, deep: usize) -> Done<()> {
        if self.mind.received(zone) > 0 {
            return Ok(());
        }
        let none = format!("nothing sends tag {}, which {wanted} waits for", zone.tag);
        self.any_of(callers(self.map, zone, self.skill), none, wanted, deep)
    }

    fn any_of(&mut self, all: Vec<usize>, none: String, wanted: &str, deep: usize) -> Done<()> {
        let mut why = if all.is_empty() {
            none
        } else {
            format!("what opens {wanted} cannot be reached or is missing on this skill")
        };
        let mut found: Vec<(usize, &Zone)> = all
            .into_iter()
            .filter(|i| !self.failed.contains(i))
            .filter_map(|i| Some((i, self.zone(i)?)))
            .filter(|(_, z)| self.there(z))
            .collect();
        found.sort_by_key(|(_, z)| match z.kind.as_str() {
            k if k.starts_with("trig") && z.spec == "zone" => 0,
            k if k.starts_with("switch") => 1,
            k if k.starts_with("beast_") => 3,
            _ => 2,
        });
        if deep == 0 {
            return stuck(format!(
                "too many locks behind each other, the last is {wanted}"
            ));
        }
        for (i, zone) in found {
            self.failed.insert(i);
            self.aim = format!(
                "{} opens {wanted}, and he was on the way to it",
                named(zone)
            );
            match self.trip(i, zone, deep - 1) {
                Ok(did) => {
                    self.failed.remove(&i);
                    if zone.spec != "zone" {
                        self.went_off(i);
                    }
                    self.aim.clear();
                    self.event(format!("{did} for {wanted}"));
                    return Ok(());
                }
                Err(Trouble::Stuck(new)) => why = new,
                Err(over) => return Err(over),
            }
        }
        stuck(why)
    }

    fn trip(&mut self, i: usize, zone: &Zone, deep: usize) -> Done<String> {
        let name = named(zone);
        let kind = zone.kind.as_str();
        if zone.needs_call() {
            self.set_off(zone, &name, deep)?;
        }
        if zone.calls_on_open() {
            if let Some(color) = kind.strip_prefix("keydoor_")
                && !self.game.now.keys.contains(&color)
            {
                self.fetch(color, &name, deep)?;
            }
            let goals = self.routes.at_door(i);
            self.reach(&goals, &name, deep)?;
            if matches!(kind, "usedoor" | "usedoorstay") {
                let (face, _) = self.routes.nearest_part(i, raised(self.game.now.at, 120.0));
                self.game
                    .act(&[format!("look {}", spot(face)), "use".to_owned()])?
                    .ok();
            }
            self.game.one("wait 30".into())?;
            return Ok(format!("opened {name}"));
        }
        if zone.spec == "zone" {
            let goals = self.routes.inside(i);
            if goals.contains(&self.standing()?) {
                let outside = self.routes.outside(i);
                self.reach(&outside, &name, deep)?;
            }
            if zone.repeats() && self.mind.used.remove(&i) {
                self.game.one("wait 31".into())?;
            }
            self.reach(&goals, &name, deep)?;
            if zone.kind.contains("trig") && !self.mind.used.contains(&i) {
                return stuck(format!("did not enter {name}"));
            }
            return Ok(format!("walked into {name}"));
        }
        if relay(zone) {
            let links = chain(self.map, i, zone, self.skill, &self.mind).map_err(Trouble::Stuck)?;
            let mut links = links.into_iter().rev().peekable();
            while let Some((child, zone)) = links.next() {
                let name = named(zone);
                let kind = zone.kind.as_str();
                if kind == "trigcounter" {
                    while let Some(all) = self
                        .mind
                        .counter(self.map, zone, self.skill)
                        .map_err(Trouble::Stuck)?
                    {
                        let before = self.mind.received(zone);
                        self.any_of(all, String::new(), &name, deep)?;
                        if self.mind.received(zone) <= before {
                            return stuck(format!("no new message for {name}"));
                        }
                    }
                } else if kind == "toastcounter" {
                    let all = callers(self.map, zone, self.skill);
                    if all.is_empty() {
                        return stuck(format!("{name} has no enemies on this difficulty"));
                    }
                    for &one in &all {
                        if let Some(foe) = self.zone(one) {
                            if self.game.old {
                                if deep == 0 {
                                    return stuck(format!("circular calls at {name}"));
                                }
                                self.trip(one, foe, deep - 1)?;
                            } else if foe.tag != 1900 && foe.waiting_enemy() {
                                self.set_off(foe, &name, deep)?;
                            }
                        }
                    }
                    self.hunt(&all, &name, deep)?;
                } else {
                    self.set_off(zone, &name, deep)?;
                }
                self.wait_for(zone)?;
                if let Some((_, parent)) = links.peek() {
                    self.went_off(child);
                    self.event(format!("set off {name} for {}", named(parent)));
                }
            }
            return Ok(format!("set off {name}"));
        }
        if zone.waiting_enemy() && !self.game.old {
            self.hunt(&[i], &name, deep)?;
            return Ok(format!("killed {name}"));
        }
        if kind.starts_with("beast_") || zone.spec == "mover" {
            if zone.spec != "mover" {
                self.arm()?;
            }
            let goals = self.sight(self.routes.middle(i), 500.0)?;
            self.reach(&goals, &name, deep)?;
            self.game
                .act(&[
                    format!("fire 90 {}", spot(self.routes.middle(i))),
                    "fight 1800".to_owned(),
                ])?
                .ok();
            return Ok(format!("shot at {name}"));
        }
        if matches!(kind, "xgen" | "wgen") {
            self.arm()?;
            let goals = self.sight(zone.at, 600.0)?;
            self.reach(&goals, &name, deep)?;
            self.game
                .act(&BLOW_UP.map(|l| l.replace("AT", &spot(zone.at))))?
                .ok();
            return Ok(format!("blew up {name}"));
        }
        if kind.starts_with("switch") || kind == "exitbutton" {
            self.press(i, zone, deep)?;
            return Ok(format!("pressed {name}"));
        }
        self.touch(zone, deep)?;
        Ok(format!("went to {name}"))
    }

    fn wait_for(&mut self, zone: &Zone) -> Done<()> {
        let delay = if zone.kind == "timed_trig" {
            zone.number("value")
        } else {
            0.0
        };
        let steps = delay.clamp(0.0, DELAY_MAX) + 60.0;
        self.game.one(format!("wait {steps:.0}"))?;
        Ok(())
    }

    fn sight(&mut self, at: Vec3, near: f32) -> Done<Vec<usize>> {
        let from = self.standing()?;
        let all: BTreeSet<usize> = (0..self.routes.barriers.len()).collect();
        let mut goals = Vec::new();
        for reach in [near, 1500.0, 3000.0] {
            goals = self.routes.seeing(at, reach);
            if self.routes.path(from, &goals, &all, &[]).is_some() {
                break;
            }
        }
        Ok(goals)
    }

    fn hunt(&mut self, wanted: &[usize], name: &str, deep: usize) -> Done<()> {
        let (mut before, mut vain) = ((usize::MAX, [0.0; 3]), 0);
        for _ in 0..HUNTS {
            let left = self.left(wanted)?;
            let here = self.game.now.at;
            let moved = left.len() != before.0 || gap(here, before.1) > ROOM;
            vain = if moved { 0 } else { vain + 1 };
            before = (left.len(), here);
            if vain == VAIN {
                break;
            }
            let near = left
                .iter()
                .min_by(|a, b| gap(**a, here).total_cmp(&gap(**b, here)));
            let Some(&at) = near else {
                return Ok(());
            };
            if self.game.now.rounds < ROUNDS_WANTED / 4 {
                self.arm()?;
            }
            self.aim = format!(
                "{} of the enemies that {name} waits for were still alive",
                left.len()
            );
            let goals = self.routes.seeing(at, FOE_NEAR);
            self.reach(&goals, &format!("an enemy at {:?}", round(at)), deep)?;
            self.game.one("fight 1800".into())?;
            if self.game.now.how == "died" {
                return stuck("the player died".into());
            }
            if self.game.now.ended {
                return Ok(());
            }
        }
        let left = self.left(wanted)?;
        let Some(&at) = left.first() else {
            return Ok(());
        };
        stuck(format!(
            "{} of the enemies that {name} waits for could not be killed, such as the one at {:?}. Look there for a perch or a hole that the player does not reach, and count the ammunition",
            left.len(),
            round(at)
        ))
    }

    fn left(&mut self, wanted: &[usize]) -> Done<Vec<Vec3>> {
        let foes = self.game.foes()?;
        recognise(self.map, self.skill, &mut self.born, &foes);
        let ids: Vec<u32> = wanted
            .iter()
            .filter_map(|i| self.born.get(i))
            .copied()
            .collect();
        let left = foes.into_iter().filter(|f| ids.contains(&f.0));
        Ok(left.map(|f| f.1).collect())
    }

    fn press(&mut self, i: usize, zone: &Zone, deep: usize) -> Done<()> {
        let goals = self.routes.using(i);
        for _ in 0..PRESS_TRIES {
            self.reach(&goals, &named(zone), deep)?;
            if (0.0..FOE_NEAR).contains(&self.game.now.foe) {
                self.game.one("fight 600".into())?;
                self.reach(&goals, &named(zone), deep)?;
            }
            let before = self.game.now.at;
            let mut lines = Vec::new();
            if self.show_rooms && zone.kind == "exitbutton" && self.pictures.len() < TAKEN_MAX {
                lines.extend(self.view(before));
            }
            lines.extend([format!("look {}", spot(zone.at)), "use".to_owned()]);
            self.game.act(&lines)?.ok();
            let pushed = gap(before, self.game.now.at) > PUSHED;
            if self.game.now.ended || self.game.now.how == "died" {
                break;
            }
            self.game.one("wait 30".into())?;
            if !pushed {
                break;
            }
        }
        Ok(())
    }

    fn leave(&mut self) -> Done<String> {
        let mut exits: Vec<(usize, &Zone)> = self
            .map
            .zones
            .iter()
            .enumerate()
            .filter(|(_, z)| self.map.exits().any(|e| std::ptr::eq(e, *z)) && self.there(z))
            .collect();
        exits.sort_by_key(|(_, z)| (z.kind == "exitmap", z.tag != 0));
        let mut why = "the map has no way out: no exitbutton, exitzone or exitmap".to_owned();
        for (i, exit) in exits {
            match self.leave_by(i, exit) {
                Ok(()) if self.game.now.ended => return Ok(named(exit)),
                Ok(()) => why = format!("{} was used and did not end the level", named(exit)),
                Err(Trouble::Stuck(new)) => why = new,
                Err(over) => return Err(over),
            }
            if self.game.now.ended {
                return Ok(named(exit));
            }
        }
        stuck(why)
    }

    fn leave_by(&mut self, i: usize, exit: &Zone) -> Done<()> {
        let name = named(exit);
        if exit.kind == "exitmap" {
            self.set_off(exit, &name, DEEP)?;
        } else if exit.spec == "zone" {
            let goals = self.routes.inside(i);
            self.reach(&goals, &name, DEEP)?;
        } else {
            if senders(self.map, exit.tag).next().is_some() {
                self.set_off(exit, &name, DEEP)?;
            }
            self.press(i, exit, DEEP)?;
            if !self.game.now.ended {
                self.press(i, exit, DEEP)?;
            }
        }
        if !self.game.now.ended {
            self.game.one("wait 90".into())?;
        }
        Ok(())
    }

    fn state(&self) -> Value {
        let now = &self.game.now;
        let mut out = json!({
            "at": round(now.at),
            "health": now.health.round() as i64,
            "time": (f64::from(now.time) * 10.0).round() / 10.0,
        });
        if let Some(out) = out.as_object_mut() {
            if now.armour > 0.0 {
                out.insert("armour".into(), json!(now.armour.round() as i64));
            }
            if !now.ammo.is_empty() {
                out.insert("ammo".into(), json!(now.ammo));
            }
            if !now.keys.is_empty() {
                out.insert("keys".into(), json!(now.keys.join(", ")));
            }
            if let Some(room) = self.room(now.at) {
                out.insert("room".into(), json!(room));
            }
        }
        out
    }

    fn missed(&self) -> Value {
        if self.rooms.is_empty() {
            let nodes = self.trail.iter().filter_map(|p| self.routes.standing(*p));
            let seen: BTreeSet<usize> = nodes.filter_map(|n| self.routes.room(n)).collect();
            let far = self.routes.rooms().into_iter();
            let far = far.filter(|(room, _)| !seen.contains(room));
            return far.take(20).map(|(_, at)| json!(round(at))).collect();
        }
        let empty = |r: &&Room| !self.trail.iter().any(|p| r.outline.holds(raised(*p, 40.0)));
        let names = self.rooms.iter().filter(empty);
        names.map(|r| json!(r.name)).collect()
    }

    fn walk_through(&mut self) -> Value {
        self.show_rooms = true;
        let health = if self.mortal {
            Vec::new()
        } else {
            vec!["keep 200".to_owned(), "wait 1".to_owned()]
        };
        let result = match self.begin() {
            Err(Trouble::Stuck(why)) => return json!({"result": "not walked", "why": why}),
            Err(Trouble::Over) => return json!({}),
            Ok(()) => self
                .game
                .act(&health)
                .and_then(|_| if self.mortal { self.arm() } else { Ok(()) })
                .and_then(|()| self.leave()),
        };
        let mut out = json!({});
        let (result, stuck) = match result {
            Ok(exit) => (format!("reached the exit, {exit}"), None),
            Err(Trouble::Over) if self.game.begun.elapsed() + LATE < self.game.play => {
                ("the game closed before the exit was reached".into(), None)
            }
            Err(Trouble::Over) => (
                format!(
                    "the {} seconds were over before the exit was reached{}{}",
                    self.game.play.as_secs(),
                    if self.aim.is_empty() { "" } else { ": " },
                    self.aim
                ),
                None,
            ),
            Err(Trouble::Stuck(why)) if self.game.now.how == "died" => {
                ("the player died".to_owned(), Some(why))
            }
            Err(Trouble::Stuck(why)) => ("got stuck".to_owned(), Some(why)),
        };
        if let Some(why) = stuck {
            let at = self.game.now.at;
            let ahead = why.split_once('[').and_then(|(_, rest)| {
                let mut n = rest.split(']').next()?.split(',').map(|n| n.trim().parse());
                Some([n.next()?.ok()?, n.next()?.ok()?, n.next()?.ok()?])
            });
            let lines = self.picture(
                at,
                raised(ahead.unwrap_or(at), 100.0),
                json!({"stuck": true}),
            );
            let _ = self.game.act(&lines);
            out = json!({"stuck": {"why": why, "at": round(at)}});
        }
        let born = self.born.len();
        let alive = if self.game.over() {
            None
        } else {
            let all: Vec<usize> = self.born.keys().copied().collect();
            self.left(&all).ok().map(|left| left.len())
        };
        let _ = self.game.send("end\n");
        let missed = self.missed();
        let taken = self.game.now.pictures;
        self.pictures.truncate(taken);
        let shown = spread(self.pictures.len(), PICTURES_MAX);
        let pictures: Vec<Value> = shown
            .iter()
            .enumerate()
            .filter_map(|(i, &n)| {
                let mut text = self.pictures.get(n)?.text.clone();
                *text.get_mut("picture")? = json!(i + 1);
                Some(text)
            })
            .collect();
        let more = json!({
            "result": result,
            "did": self.events,
            "state": self.state(),
            "damage_taken": self.game.now.hurt.round() as i64,
            "about_health": if self.mortal { REAL } else { TOPPED_UP },
            "enemies": alive.filter(|_| !self.game.old).map(|n| json!({"at_the_start": born, "left_alive": n})),
            "loader": self.game.old.then_some(OLD),
            "rooms_not_on_the_way": missed,
            "pictures": pictures,
            "shots": shown.iter().map(|n| n + 1).collect::<Vec<_>>(),
        });
        if let (Some(out), Some(more)) = (out.as_object_mut(), more.as_object()) {
            out.extend(more.clone());
        }
        out
    }

    fn steps(&mut self, steps: &[Value]) -> Value {
        let mut out = Vec::new();
        let mut problem = None;
        let begun = self.begin();
        if let Err(Trouble::Stuck(why)) = &begun {
            problem = Some(format!("No step was done: {why}"));
        } else if begun.is_ok() {
            for (i, step) in steps.iter().enumerate() {
                let what = step.get("do").and_then(Value::as_str).unwrap_or_default();
                let result = self.step(what, step);
                let mut told = json!({"step": i + 1, "do": what});
                if let (Some(told), Some(state)) = (told.as_object_mut(), self.state().as_object())
                {
                    told.extend(state.clone());
                    if let Some(p) = self.pictures.last()
                        && what == "picture"
                        && let Some(number) = p.text.get("picture")
                    {
                        told.insert("picture".into(), number.clone());
                    }
                    if self.game.now.ended {
                        told.insert("level_finished".into(), json!(true));
                    }
                    if let Some((name, text)) = self.note.take() {
                        told.insert(name.into(), json!(text));
                    }
                    match result {
                        Ok(()) => {}
                        Err(Trouble::Over) => {
                            problem = Some(format!(
                                "Step {} did not end: the time of this run was up or the game closed. Give more seconds or fewer steps.",
                                i + 1
                            ));
                            break;
                        }
                        Err(Trouble::Stuck(why)) => {
                            told.insert("failed".into(), json!(why));
                            out.push(Value::Object(told.clone()));
                            problem = Some(format!(
                                "Step {} failed, so the steps after it were not done: {why}. The last picture shows the player's view there.",
                                i + 1
                            ));
                            break;
                        }
                    }
                }
                out.push(told);
                if self.game.now.ended {
                    break;
                }
            }
        } else {
            problem = Some("No step was done. Either the map did not start, or the Nextural in this game folder is older than this server and does not know steps. Install it again with nx-install.".to_owned());
        }
        if problem.is_some() && begun.is_ok() && !self.game.over() {
            let _ = self.game.one("shot".into());
        }
        let _ = self.game.send("end\n");
        json!({
            "steps": out,
            "problem": problem,
            "loader": self.game.old.then_some(OLD),
            "damage_taken": self.game.now.hurt.round() as i64,
        })
    }

    fn step(&mut self, what: &str, step: &Value) -> Done<()> {
        let place = |name: &str| -> Option<Vec3> {
            let list = step.get(name)?.as_array()?;
            let mut n = list
                .iter()
                .map(|v| (v.as_f64().unwrap_or(0.0) as f32).clamp(-PLACE_MAX, PLACE_MAX));
            Some([n.next()?, n.next()?, n.next()?])
        };
        let seconds = |usual: f64| {
            let given = step.get("seconds").and_then(Value::as_f64);
            (given.unwrap_or(usual).clamp(0.05, 300.0) * 60.0).round() as u32
        };
        let at = place("at");
        match (what, at) {
            ("go", Some(at)) => {
                self.walked_here = true;
                return self.go(at);
            }
            ("go" | "look" | "put", None) => return stuck(format!("{what} needs at")),
            ("put", Some(at)) => {
                self.walked_here = true;
                return self.put(at);
            }
            ("look", Some(at)) => {
                self.game.one(format!("look {}", spot(at)))?;
            }
            ("use", at) => self.use_near(at)?,
            ("jump" | "kick" | "heal", _) => {
                let before = self.game.now.health;
                if !self.game.one(what.to_owned())? && self.game.old && self.game.now.how != "died"
                {
                    return stuck(OLD.into());
                }
                if what == "heal" && self.game.now.health <= before {
                    self.note = Some((
                        "note",
                        "The health did not rise: the player carries no first-aid kit, or needs none.".into(),
                    ));
                }
            }
            ("weaken", _) => {
                if !self.game.one(what.to_owned())? && self.game.now.how != "died" {
                    return stuck(OLD.into());
                }
            }
            ("fire", at) => {
                let at = at.map(spot).unwrap_or_default();
                self.game.one(format!("fire {} {at}", seconds(1.0)))?;
            }
            ("fight", _) => {
                let nobody = self.game.now.foe < 0.0;
                let done = self.game.one(format!("fight {}", seconds(20.0)))?;
                let (near, how) = (self.game.now.foe, self.game.now.how.as_str());
                if !done && how != "died" {
                    self.note = Some((
                        "note",
                        format!(
                            "The time for this fight was over, and an enemy is still alive {near:.0} units away."
                        ),
                    ));
                } else if near >= 0.0 && how != "died" {
                    self.note = Some((
                        "note",
                        format!(
                            "An enemy is alive {near:.0} units away. The player could not hurt it for two seconds, for example because a wall is between them. Go to where it can be seen and fight again."
                        ),
                    ));
                } else if nobody && how != "died" {
                    self.note = Some(("note", "No enemy was within 1500 units.".into()));
                }
            }
            ("wait", _) => {
                let until = step.get("for").and_then(Value::as_str).unwrap_or_default();
                let long = seconds(if until.is_empty() { 1.0 } else { 20.0 });
                if !self.game.one(format!("wait {long} {until}"))? && self.game.now.how != "died" {
                    return stuck(format!("waited, and it was never {until}"));
                }
            }
            ("picture", _) if self.pictures.len() >= PICTURES_MAX => {
                return stuck(format!("a run gives at most {PICTURES_MAX} pictures"));
            }
            ("picture", at) => {
                let here = self.game.now.at;
                let to = at.or_else(|| self.walked_here.then(|| self.routes.outlook(here)));
                let [look, shot] = self.picture(here, to.unwrap_or(here), json!({}));
                let lines = if to.is_some() {
                    vec![look, shot]
                } else {
                    vec![shot]
                };
                self.game.act(&lines)?.ok();
            }
            _ => return stuck(format!("there is no step called {what:.20}")),
        }
        if matches!(what, "look" | "use" | "fire" | "fight" | "picture") {
            self.walked_here = false;
        }
        if self.game.now.how == "died" {
            return stuck("the player died".into());
        }
        Ok(())
    }

    fn use_near(&mut self, at: Option<Vec3>) -> Done<()> {
        for _ in 0..PRESS_TRIES {
            let before = self.game.now.at;
            self.use_once(at)?;
            if self.game.now.ended || gap(before, self.game.now.at) < PUSHED {
                return Ok(());
            }
        }
        self.note = Some((
            "note",
            "Something pushed the player while the use key was down, so it may have missed. Fight first, then use again.".into(),
        ));
        Ok(())
    }

    fn use_once(&mut self, at: Option<Vec3>) -> Done<()> {
        let eye = raised(self.game.now.at, EYE);
        let usable = |z: &Zone| {
            let kinds = [
                "switch_",
                "exitbutton",
                "numpad",
                "keydoor",
                "usedoor",
                "usemover",
                "vending",
            ];
            self.there(z) && kinds.iter().any(|k| z.kind.starts_with(k))
        };
        let near = self.map.zones.iter().enumerate();
        let all: Vec<_> = near
            .filter(|(_, z)| usable(z))
            .map(|(i, z)| (self.routes.nearest_part(i, at.unwrap_or(eye)), i, z))
            .map(|(part, i, z)| (gap(part.0, eye).hypot(part.0[1] - eye[1]), part, i, z))
            .collect();
        let near = all.iter().filter(|(far, ..)| *far < IN_REACH);
        let near = near.min_by(|a, b| a.1.1.total_cmp(&b.1.1));
        let Some(&(_, (part, _), i, zone)) = near else {
            let next = all.iter().min_by(|a, b| a.0.total_cmp(&b.0));
            let next = next.map_or(String::new(), |(far, .., zone)| {
                format!(". The nearest is {}, {far:.0} units away", named(zone))
            });
            return stuck(format!(
                "nothing was pressed: no switch, exit button, vending machine or door that opens by use is within {IN_REACH:.0} units of the player's eyes. Go nearer first{next}"
            ));
        };
        let look = format!("look {}", spot(at.unwrap_or(part)));
        self.game.act(&[look, "use".to_owned()])?.ok();
        self.went_off(i);
        self.note = Some(("used", named(zone)));
        Ok(())
    }

    fn go(&mut self, at: Vec3) -> Done<()> {
        let sunk = self.routes.sunk(at);
        let goals = if sunk.is_empty() {
            vec![self.floor(at)?]
        } else {
            sunk.clone()
        };
        let from = self.standing()?;
        let mut locks = Vec::new();
        let mut hops = self.routes.path(from, &goals, &self.mind.opened, &[]);
        if hops.is_none() {
            let beside = self.routes.touching(at);
            hops = self.routes.path(from, &beside, &self.mind.opened, &[]);
        }
        if hops.is_none() {
            let all: BTreeSet<usize> = (0..self.routes.barriers.len()).collect();
            hops = self.routes.path(from, &goals, &all, &[]);
            locks = self
                .routes
                .barriers_on(hops.as_deref().unwrap_or_default(), &self.mind.opened);
        }
        let Some(mut hops) = hops else {
            let all: BTreeSet<usize> = (0..self.routes.barriers.len()).collect();
            let what = format!("{:?}", round(at));
            return stuck(self.no_way(from, &goals, &what, &all));
        };
        if let Some(end) = hops.last().copied()
            && gap(end.at, at) < 24.0
            && sunk.is_empty()
        {
            let ([x, _, z], [_, y, _]) = (at, end.at);
            hops.push(Hop {
                at: [x, y, z],
                by: By::Foot,
                ..end
            });
        }
        match self.follow(&hops)? {
            Ok(()) => {
                self.mind.opened.extend(locks);
                if !sunk.is_empty() && !self.game.one(format!("swim {}", spot(at)))? {
                    return stuck(format!("could not dive to {:?}", round(at)));
                }
                Ok(())
            }
            Err(why) => {
                if locks.is_empty() {
                    locks.extend(self.still_shut(&hops));
                }
                let closed: Vec<String> = locks.iter().filter_map(|&b| self.lock(b)).collect();
                stuck(
                    [vec![why], closed.into_iter().take(3).collect()]
                        .concat()
                        .join(". "),
                )
            }
        }
    }

    fn names(&self, zones: impl Iterator<Item = usize>) -> String {
        let all: Vec<String> = zones
            .filter_map(|i| self.zone(i))
            .take(4)
            .map(named)
            .collect();
        if all.is_empty() {
            return "nothing in this map".to_owned();
        }
        all.join(" or ")
    }

    fn lock(&self, barrier: usize) -> Option<String> {
        let barrier = self.routes.barriers.get(barrier)?;
        let door = named(self.zone(barrier.zone)?);
        match &barrier.need {
            Need::Force => None,
            Need::Never => Some(format!(
                "On the way, {door} never opens, because it has a tag"
            )),
            Need::Power(field) => Some(format!(
                "On the way, {door} goes off with {}",
                self.names(feeders(self.map, field))
            )),
            Need::Key(color) => Some(format!("On the way, {door} needs the item_{color}key")),
            Need::Tag(tag) => Some(format!(
                "On the way, {door} is opened by {}",
                self.names(senders(self.map, *tag))
            )),
        }
    }
}

fn along(from: Vec3, to: Vec3) -> impl Iterator<Item = Vec3> {
    let parts = (gap(from, to) / 32.0).ceil().clamp(1.0, 1024.0) as usize;
    (0..=parts).map(move |n| {
        if n == parts {
            return to;
        }
        let mut at = from;
        for (a, b) in at.iter_mut().zip(to) {
            *a += (b - *a) * n as f32 / parts as f32;
        }
        at
    })
}

fn spread(all: usize, most: usize) -> Vec<usize> {
    let shown = all.min(most);
    let last = (shown.max(2) - 1, all.saturating_sub(1));
    (0..shown).map(|i| i * last.1 / last.0).collect()
}

fn planned(job: &Value) -> Option<Vec<Room>> {
    let folder = Path::new(job.get("map")?.as_str()?);
    let plan = serde_json::from_slice(&read_plain(&folder.join(PLAN), PLAN_MAX)?).ok()?;
    Some(Plan::from_json(&plan).ok()?.rooms)
}

pub fn job(job: &Value, map: &Map) -> Result<Value, String> {
    let number = |name: &str| job.get(name).and_then(Value::as_u64);
    let mods = job.get("mods").and_then(Value::as_str).ok_or("no folder")?;
    let seconds = |name: &str| Duration::from_secs(number(name).unwrap_or(60));
    let route = number("route").unwrap_or_default();
    let mut game = Game::new(Path::new(mods), route, seconds("seconds"), Arc::default());
    game.play = seconds("play");
    let skill = number("skill").unwrap_or(2).min(7) as u32;
    let mut pilot = Pilot::new(map, game, skill);
    pilot.rooms = planned(job).unwrap_or_default();
    pilot.mortal = job.get("mortal") == Some(&Value::Bool(true));
    pilot.from = job.get("from").and_then(Value::as_array).and_then(|at| {
        let mut n = at.iter().map(|v| v.as_f64().unwrap_or(0.0) as f32);
        Some([n.next()?, n.next()?, n.next()?].map(|v| v.clamp(-PLACE_MAX, PLACE_MAX)))
    });
    Ok(match job.get("steps").and_then(Value::as_array) {
        Some(steps) => pilot.steps(steps),
        None => pilot.walk_through(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn loop_map(kind: &str) -> Result<Map, String> {
        let plan = Plan::from_json(&json!({
            "lightmap": 128,
            "start": {"at": [0, 0, 0]},
            "exit": {"kind": "tag", "tag": 1},
            "actors": [{"kind": kind, "at": [100, 0, 0], "tag": 1, "sends": 1}],
            "rooms": [{"name": "yard", "min": [-256, 0, -256], "max": [256, 256, 256]}]
        }))?;
        nxmap::read_files(&nxmap::map_files(&plan)?)
    }

    pub(super) fn chain_map(kind: &str, count: usize) -> Result<Map, String> {
        let actors: Vec<_> = (1..=count)
            .map(|i| {
                json!({
                    "kind": kind, "at": [32 * (i as i32 % 13) - 208, 0, 0],
                    "tag": i, "sends": i + 1, "set": {"value": if kind == "timed_trig" { 30 } else { 1 }}
                })
            })
            .collect();
        let plan = Plan::from_json(&json!({
            "draft": true, "lightmap": 128, "start": {"at": [0, 0, 160]},
            "exit": {"kind": "tag", "tag": count + 1},
            "actors": actors,
            "triggers": [{"kind": "trig", "min": [-200, 0, -216], "max": [200, 192, -100], "sends": 1}],
            "rooms": [{"name": "yard", "min": [-256, 0, -256], "max": [256, 256, 256]}]
        }))?;
        nxmap::read_files(&nxmap::map_files(&plan)?)
    }

    fn stand_in(map: &Map, mut order: Value) -> Result<(Value, Vec<String>), String> {
        let folder = crate::files::bench(&crate::files::unused());
        let orders = folder.0.join(ORDERS);
        let answers = folder.0.join(ANSWERS);
        let mut log = String::from("ready 73 5\n");
        assert!(write_atomic(&answers, log.as_bytes()).is_ok());
        let fields = order.as_object_mut().ok_or("missing order")?;
        fields.insert("mods".into(), json!(folder.0));
        fields.insert("route".into(), json!(73));
        fields.insert("seconds".into(), json!(5));
        std::thread::scope(|scope| {
            let run = scope.spawn(|| job(&order, map));
            let mut calls = Vec::new();
            let mut dead = false;
            while !run.is_finished() {
                let Some(data) = read_plain(&orders, 65536) else {
                    sleep(Duration::from_millis(2));
                    continue;
                };
                assert!(std::fs::remove_file(&orders).is_ok());
                for line in String::from_utf8_lossy(&data).lines() {
                    calls.push(line.to_owned());
                    if line.starts_with("keep") || line == "end" {
                        continue;
                    }
                    dead |= line == "wait 180 still";
                    let how = if dead { "died" } else { "done" };
                    let hp = if dead { 0 } else { 100 };
                    let ended = u8::from(line == "wait 90" && calls.len() > 2);
                    log.push_str(&format!(
                        "1 {how} 0 0 0 160 0 {hp} 0 0 0 {ended} 0 -1{}\n",
                        " 0".repeat(27)
                    ));
                }
                assert!(write_atomic(&answers, log.as_bytes()).is_ok());
            }
            Ok((run.join().map_err(|_| "pilot panicked")??, calls))
        })
    }

    #[test]
    fn the_walk_names_each_timer_in_order() -> Result<(), String> {
        let map = chain_map("timed_trig", 2)?;
        let (report, _) = stand_in(&map, json!({}))?;
        let timers: Vec<_> = report
            .get("did")
            .and_then(Value::as_array)
            .ok_or("missing events")?
            .iter()
            .filter_map(|event| event.get("did")?.as_str())
            .filter(|did| did.starts_with("set off timed_trig"))
            .collect();
        assert_eq!(timers.len(), 2, "{timers:?}");
        let first = timers.first().ok_or("missing first timer")?;
        assert!(first.starts_with("set off timed_trig at [-176,"));
        Ok(())
    }

    #[test]
    fn the_walk_follows_twelve_counters_to_the_trigger() -> Result<(), String> {
        let map = chain_map("trigcounter", 12)?;
        let (report, _) = stand_in(&map, json!({}))?;
        assert!(
            report
                .get("result")
                .and_then(Value::as_str)
                .is_some_and(|s| s.starts_with("reached the exit")),
            "{report}"
        );
        Ok(())
    }

    #[test]
    fn a_counter_that_waits_for_itself_stops_the_walk() -> Result<(), String> {
        let map = loop_map("trigcounter")?;
        let folder = crate::files::bench("counter");
        let game = Game::new(&folder.0, 1, Duration::ZERO, Arc::default());
        let mut pilot = Pilot::new(&map, game, 2);
        assert!(matches!(pilot.leave(), Err(Trouble::Stuck(why)) if why.contains("counter")));
        Ok(())
    }

    #[test]
    fn death_while_settling_stops_put_and_from() -> Result<(), String> {
        let map = loop_map("trigcounter")?;
        let (report, calls) = stand_in(
            &map,
            json!({"steps": [{"do":"put","at":[80,0,0]}, {"do":"jump"}]}),
        )?;
        let failed = report.pointer("/steps/0/failed").and_then(Value::as_str);
        assert_eq!(failed, Some("the player died"), "{calls:?}");
        assert!(!calls.iter().any(|c| c == "jump"));
        let (report, calls) = stand_in(&map, json!({"from":[80,0,0], "steps":[{"do":"jump"}]}))?;
        let why = report.get("problem").and_then(Value::as_str);
        assert_eq!(why, Some("No step was done: the player died"));
        assert!(!calls.iter().any(|c| c == "jump"));
        Ok(())
    }

    #[test]
    fn death_is_the_reason_a_step_failed() {
        let folder = crate::files::bench("died");
        let reply = format!("1 died{}\n", " 0".repeat(39));
        assert!(std::fs::write(folder.0.join(ANSWERS), reply).is_ok());
        let map = Map::default();
        let reasons = ["wait", "weaken", "jump", "kick"].map(|what| {
            let mut game = Game::new(&folder.0, 1, Duration::ZERO, Arc::default());
            game.old = matches!(what, "jump" | "kick");
            let mut pilot = Pilot::new(&map, game, 2);
            match pilot.step(what, &json!({})) {
                Err(Trouble::Stuck(why)) => why,
                _ => String::new(),
            }
        });
        assert_eq!(reasons, ["the player died"; 4]);
    }

    #[test]
    fn a_refused_put_does_not_wait_at_the_old_place() -> Result<(), String> {
        let folder = crate::files::bench("put");
        let reply = format!("1 bad{}\n", " 0".repeat(39));
        assert!(std::fs::write(folder.0.join(ANSWERS), reply).is_ok());
        let map = loop_map("trigcounter")?;
        let mut game = Game::new(&folder.0, 1, Duration::ZERO, Arc::default());
        game.version = 5;
        let mut pilot = Pilot::new(&map, game, 2);
        let result = pilot.step("put", &json!({"at": [80, 0, 0]}));
        let orders = std::fs::read_to_string(folder.0.join(ORDERS)).unwrap_or_default();
        assert_eq!(orders, "put 80 0 0\n");
        assert!(matches!(result, Err(Trouble::Stuck(why)) if why.contains("[80, 0, 0]")));
        Ok(())
    }

    #[test]
    fn a_late_arrival_keeps_its_own_number() {
        let mut map = Map::default();
        let brute = |x| Zone {
            spec: "actor".into(),
            kind: "beast_brute".into(),
            at: [x, 4.0, 0.0],
            skill: 255,
            ..Zone::default()
        };
        let mut later = brute(480.0);
        later.tag = 81;
        later.skill |= 4096;
        map.zones = vec![brute(0.0), later];
        let mut born = BTreeMap::new();
        recognise(&map, 2, &mut born, &[(7, [0.0; 3])]);
        recognise(
            &map,
            2,
            &mut born,
            &[(7, [480.0, 0.0, 0.0]), (11, [512.0, 0.0, 0.0])],
        );
        assert_eq!(born, BTreeMap::from([(0, 7), (1, 11)]));
    }

    #[test]
    fn the_player_fetches_no_rounds_for_a_gun_he_lacks() {
        assert!(useful("gun_subgun", "pistol 0"));
        assert!(!useful("ammo_mach", "pistol 0"));
        assert!(useful("ammo_mach", "pistol 0, subgun 3"));
        assert!(!useful("food_soda", "pistol 0"));
    }

    #[test]
    fn chosen_pictures_are_spread_from_the_first_to_the_last() {
        assert_eq!(spread(3, 24), [0, 1, 2]);
        assert_eq!(spread(9, 5), [0, 2, 4, 6, 8]);
        assert_eq!(spread(1, 24), [0]);
        assert!(spread(0, 24).is_empty());
        let many = spread(60, 24);
        assert_eq!((many.len(), many.last()), (24, Some(&59)));
    }
}
