use super::{
    DEEP, DELAY_MAX, Done, FED, FOE_NEAR, Gain, Game, LIGHT, Mind, Seen, Trouble, callers, effect,
    gap, raised, recognise, round, spot, stuck, useful,
};
use crate::takes::Take;
use nxmap::{Act, By, Dot, Hop, Map, Need, Pace, Routes, Vec3, Zone, feeders, senders};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

const EYE_TO_HEAD: f32 = 120.0;
const PRESS_FROM: f32 = 8.0;
const GRABS: f32 = 8.0;
const AHEAD: f32 = 700.0;
const FAILS_MAX: usize = 40;
const HUNTS: usize = 240;
const SAFE: f32 = 200.0;
const CAREFUL: f32 = 300.0;
const GUN: &str = "a gun";
const VAIN: usize = 12;
const BESIDE: f32 = 200.0;
pub const FULL: &str = "200";
const LOW: usize = 5;
const MANY: usize = 30;
const ROCKETS: [&str; 2] = ["gun_launcher", "ammo_grenadebox"];
const BIG: [&str; 5] = [
    "beast_hunter",
    "beast_frogboss",
    "beast_creepboss",
    "beast_brainsuckerboss",
    "beast_largebloop",
];
const LONGEST: u32 = 36_000;
const NEXT_GUN: f32 = 1200.0;

#[derive(Clone)]
enum Deed {
    Walk(Vec<Hop>),
    Press(usize),
    Blow(usize),
    Kill(Vec<usize>),
    Wait(u32, i64),
}

#[derive(Clone)]
struct Task {
    deed: Deed,
    gain: Gain,
    why: String,
}

struct Line {
    text: String,
    task: usize,
    hops: Vec<usize>,
    dots: Vec<Dot>,
    how: Option<(Key, Style)>,
}

type Key = [i32; 7];

#[derive(Clone, Copy)]
struct Style {
    pace: Pace,
    care: f32,
}

struct Chance(u32);

impl Chance {
    fn new(seed: u32, key: Key) -> Self {
        let mix = |all: u32, n: &i32| (all ^ *n as u32).wrapping_mul(16_777_619);
        Self(key.iter().fold(seed.wrapping_mul(2_654_435_761), mix))
    }

    fn any(&mut self, low: f32, high: f32) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        low + (high - low) * (self.0 >> 16) as f32 / 65_536.0
    }
}

impl Style {
    const FIRST: Self = Self {
        pace: Pace::QUICK,
        care: 12.0,
    };

    fn other(chance: &mut Chance) -> Self {
        Self {
            pace: Pace {
                turn: chance.any(1.4, 3.2),
                brake: chance.any(1.3, 2.9),
                edge: chance.any(0.6, 1.6),
                ..Pace::QUICK
            },
            care: chance.any(9.0, 30.0),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Hand {
    pub seed: u32,
    pub keep: &'static str,
}

#[derive(Default)]
pub struct Lessons {
    pub seed: u32,
    pub hand: Option<Hand>,
    dry: bool,
    fell: Vec<(Vec3, Vec3)>,
    careful: Vec<Vec3>,
    missed: Vec<Vec3>,
    best: BTreeMap<Key, (Style, f32)>,
}

impl Gain {
    fn missed_key(&mut self, now: &Seen) -> bool {
        let has = |k: &String| now.ended || now.keys.contains(&k.as_str());
        self.key.take_if(|k| !has(k)).is_some()
    }
}

impl Lessons {
    fn style(&self, key: Key) -> Style {
        let known = self.best.get(&key).map(|b| b.0);
        let mut chance = Chance::new(self.seed, key);
        match known {
            _ if self.hand.is_some() => Style {
                pace: Pace::CALM,
                ..Style::FIRST
            },
            _ if self.seed == 0 => Style::FIRST,
            Some(known) if self.seed.is_multiple_of(3) || chance.any(0.0, 1.0) < 0.35 => known,
            _ => Style::other(&mut chance),
        }
    }

    fn took(&mut self, key: Key, style: Style, time: f32) {
        if self.best.get(&key).is_none_or(|b| time < b.1) {
            self.best.insert(key, (style, time));
        }
    }

    fn keep(&self) -> &'static str {
        self.hand.map_or(FULL, |hand| hand.keep)
    }

    fn stocks(&self) -> bool {
        self.dry && !self.seed.is_multiple_of(3)
    }

    pub fn forgive(&mut self) {
        self.fell.clear();
        self.careful.clear();
        self.missed.clear();
    }
}

pub struct Report {
    pub ended: bool,
    pub steps: u32,
    pub route: String,
    pub keys: String,
    pub keep: &'static str,
    pub did: Vec<(u32, String)>,
    pub why: Option<String>,
    pub died: bool,
    pub at: Vec3,
}

pub struct Quick<'a, 'b> {
    map: &'a Map,
    routes: &'b mut Routes<'a>,
    skill: u32,
    game: &'b mut Game,
    mind: Mind,
    lessons: &'b mut Lessons,
    born: BTreeMap<usize, u32>,
    begun: u32,
    route: String,
    did: Vec<(u32, String)>,
    doubts: BTreeMap<usize, usize>,
    fired: BTreeMap<i64, u32>,
    delays: BTreeMap<i64, u32>,
    hasty: bool,
    into: bool,
    eased: bool,
    blocked: Vec<Vec3>,
    useless: BTreeSet<usize>,
    say: &'b mut dyn FnMut(Take),
}

fn walks_on(tasks: &[Task], from: usize) -> bool {
    let mut later = tasks.iter().skip(from + 1);
    later.any(|t| matches!(t.deed, Deed::Walk(_)))
}

fn steps(now: &Seen) -> u32 {
    (f64::from(now.time) * 60.0).round() as u32
}

fn unheard(map: &Map) -> Vec<usize> {
    let hears = |tag: i64| {
        map.zones
            .iter()
            .any(|z| z.tag == tag && !z.is("zone", "zone"))
    };
    let calls = |z: &Zone| {
        let steps_in = z.is("zone", "trig") || z.is("zone", "timed_trig");
        z.sends != 0 && !hears(z.sends) && (steps_in || z.kind.starts_with("switch"))
    };
    let all = map.zones.iter().enumerate();
    all.filter(|(_, z)| calls(z)).map(|(i, _)| i).collect()
}

fn named(zone: &Zone) -> String {
    let what = match zone.kind.as_str() {
        "exitbutton" => "the exit button".to_owned(),
        "exitzone" | "exitmap" => "the exit".to_owned(),
        "toastcounter" | "trigcounter" => "the counter".to_owned(),
        "timed_trig" => "the timer".to_owned(),
        "trig" | "trig_multi" => "the trigger box".to_owned(),
        kind if kind.starts_with("switch") => "the switch".to_owned(),
        kind if kind.starts_with("beast_") => format!("the enemy {kind}"),
        kind if zone.spec == "mover" => format!("the door {kind}"),
        kind => format!("the {kind}"),
    };
    let [x, y, z] = round(zone.at);
    format!("{what} at {x}, {y}, {z}")
}

fn enemies(n: usize) -> String {
    format!("{n} {}", if n == 1 { "enemy" } else { "enemies" })
}

fn towards(from: Vec3, to: Vec3, part: f32) -> Vec3 {
    let ([x, y, z], [a, b, c]) = (from, to);
    [x + (a - x) * part, y + (b - y) * part, z + (c - z) * part]
}

fn through(from: Vec3, to: Vec3, min: Vec3, max: Vec3) -> bool {
    let sides = from.iter().zip(to).zip(min.iter().zip(max));
    let (first, last) = sides.fold((0.0f32, 1.0f32), |part, ((&from, to), (&min, max))| {
        let way = to - from;
        let way = if way.abs() < 0.01 { 0.01 } else { way };
        let (a, b) = ((min - from) / way, (max - from) / way);
        (part.0.max(a.min(b)), part.1.min(a.max(b)))
    });
    first <= last
}

fn rounds_of(ammo: &str, gun: &str) -> Option<usize> {
    let mut parts = ammo.split(", ").filter_map(|p| p.split_once(' '));
    parts.find(|p| p.0 == gun).and_then(|p| p.1.parse().ok())
}

impl<'a, 'b> Quick<'a, 'b> {
    pub fn new(
        map: &'a Map,
        routes: &'b mut Routes<'a>,
        game: &'b mut Game,
        skill: u32,
        lessons: &'b mut Lessons,
        say: &'b mut dyn FnMut(Take),
    ) -> Self {
        Self {
            map,
            routes,
            skill: skill.min(7),
            game,
            mind: Mind::default(),
            lessons,
            born: BTreeMap::new(),
            begun: 0,
            route: String::new(),
            did: Vec::new(),
            doubts: BTreeMap::new(),
            fired: BTreeMap::new(),
            delays: Self::delays(map),
            hasty: true,
            into: false,
            eased: false,
            blocked: Vec::new(),
            useless: BTreeSet::new(),
            say,
        }
    }

    pub fn play(mut self, fast: bool) -> Report {
        let result = self.run(fast);
        let keys = self.game.keys();
        let _ = self.game.send("end\n");
        let now = &self.game.now;
        let (why, died) = match result {
            Ok(()) => (None, false),
            Err(Trouble::Stuck(why)) => (Some(why), now.how == "died"),
            Err(Trouble::Over) => (Some("the time was over or the game closed".into()), false),
        };
        Report {
            ended: now.ended,
            steps: steps(now).saturating_sub(self.begun),
            route: self.route,
            keys,
            keep: self.lessons.keep(),
            did: self.did,
            why,
            died,
            at: now.at,
        }
    }

    fn there(&self, zone: &Zone) -> bool {
        zone.present(1 << self.skill)
    }

    fn boss(&self) -> bool {
        let big = |z: &&Zone| BIG.contains(&z.kind.as_str()) && self.there(z);
        self.map.zones.iter().any(|z| big(&z))
    }

    fn zone(&self, i: usize) -> Option<&'a Zone> {
        self.map.zones.get(i)
    }

    fn told(&mut self, what: String) {
        let at = steps(&self.game.now).saturating_sub(self.begun);
        (self.say)(Take::Said(format!("{:.1} {what}", f64::from(at) / 60.0)));
        self.did.push((at, what));
    }

    fn note(&mut self, what: String) {
        let at = steps(&self.game.now).saturating_sub(self.begun);
        (self.say)(Take::Log(format!(
            "pilot: {:.1} {what}",
            f64::from(at) / 60.0
        )));
    }

    fn run(&mut self, fast: bool) -> Done<()> {
        self.game.ready()?;
        if self.game.version < 5 + u32::from(self.lessons.hand.is_some()) {
            return stuck(super::OLD.into());
        }
        let fast = format!("fast {}", u8::from(fast));
        let keep = format!("keep {}", self.lessons.keep());
        let mut first = [&keep, "hold 1", &fast, "keys 1", LIGHT]
            .map(String::from)
            .to_vec();
        if let Some(hand) = self.lessons.hand {
            first.insert(0, format!("hand {}", hand.seed));
            let hidden = self.map.zones.iter().filter(|z| z.is("zone", "secret"));
            first.extend(hidden.map(|z| format!("shun {} {}", spot(z.min), spot(z.max))));
        }
        self.game.act(&first)?.ok();
        let foes = self.game.foes()?;
        self.begun = steps(&self.game.now);
        recognise(self.map, self.skill, &mut self.born, &foes);
        self.routes.forgive();
        self.routes.reopen();
        self.routes.shun();
        let calm = self.lessons.hand.is_some();
        self.routes
            .hurry(Some(if calm { Pace::CALM } else { Pace::QUICK }));
        let fell = &self.lessons.fell;
        let twice = fell.iter().enumerate().filter(|(n, jump)| {
            let before = fell.iter().take(*n);
            before
                .filter(|b| gap(b.0, jump.0) + gap(b.1, jump.1) < 80.0)
                .count()
                == 1
        });
        for (_, (from, to)) in twice {
            self.routes.ban(*from, *to);
        }
        for exit in &self.lessons.missed {
            self.routes.miss(*exit);
        }
        for _ in 0..FAILS_MAX {
            if steps(&self.game.now) > LONGEST {
                return Err(Trouble::Over);
            }
            if self.game.now.how == "died" {
                return stuck("the player died".into());
            }
            let here = self.stand()?;
            self.mind.here = here;
            self.note(format!(
                "from {:?}, standing at {:?}",
                round(self.game.now.at),
                round(self.routes.at(here))
            ));
            let mut mind = self.mind.clone();
            let mut tasks = Vec::new();
            if self.did.is_empty() && self.mind.used.is_empty() && self.boss() {
                self.armed(&mut mind, &mut tasks, MANY);
            }
            if self.did.is_empty() && self.mind.used.is_empty() && self.lessons.stocks() {
                self.stock(&mut mind, &mut tasks);
            }
            self.leave(&mut mind, &mut tasks).or_else(|why| {
                if self.eased {
                    return stuck(why);
                }
                self.eased = true;
                self.blocked.clear();
                self.routes.forgive();
                self.routes.reopen();
                Ok(())
            })?;
            if tasks.is_empty() {
                continue;
            }
            if self.carry_out(&tasks)? {
                return Ok(());
            }
        }
        stuck(
            self.did
                .last()
                .map_or("nothing worked".into(), |d| d.1.clone()),
        )
    }

    fn stand(&mut self) -> Done<usize> {
        for _ in 0..4 {
            let at = self.game.now.at;
            if let Some(here) = self.routes.stands(at) {
                return Ok(here);
            }
            let Some(floor) = self.routes.floor_near(at) else {
                break;
            };
            self.game
                .one(format!("leap {} {}", spot(at), spot(floor)))?;
            self.game.one("wait 120 still".into())?;
        }
        stuck(format!(
            "the player got out of the level at {:?}",
            round(self.game.now.at)
        ))
    }

    fn walk(&mut self, mind: &mut Mind, goals: &[usize], why: &str, tasks: &mut Vec<Task>) -> bool {
        let blocked = self.blocked.clone();
        let Some(hops) = self.routes.path(mind.here, goals, &mind.opened, &blocked) else {
            return false;
        };
        mind.here = hops.last().map_or(mind.here, |h| h.node);
        let mut gain = mind.cross(self.map, self.routes, &hops);
        gain.here = Some(mind.here);
        tasks.push(Task {
            deed: Deed::Walk(hops),
            gain,
            why: why.to_owned(),
        });
        true
    }

    fn reach(
        &mut self,
        mind: &mut Mind,
        goals: &[usize],
        why: &str,
        busy: &mut Vec<usize>,
        tasks: &mut Vec<Task>,
    ) -> Result<(), String> {
        for _ in 0..DEEP {
            if self.walk(mind, goals, why, tasks) {
                return Ok(());
            }
            let all: BTreeSet<usize> = (0..self.routes.barriers.len()).collect();
            let Some(hops) = self.routes.path(mind.here, goals, &all, &[]) else {
                let from = mind.here;
                let more = self.routes.missing_step(from, goals, &all);
                return Err(format!(
                    "there is no way to {why}, even with every door open. {}",
                    more.unwrap_or_default()
                ));
            };
            let shut = self.routes.barriers_on(&hops, &mind.opened);
            let shut = shut.into_iter().find(|&b| {
                let barrier = self.routes.barriers.get(b);
                barrier.is_some_and(|b| b.need != Need::Force)
            });
            let Some(barrier) = shut else {
                return Err(format!("the way to {why} is closed"));
            };
            if busy.contains(&barrier) || busy.len() > DEEP {
                return Err(format!(
                    "{} is locked, and what opens it lies behind it",
                    self.door(barrier)
                ));
            }
            busy.push(barrier);
            let done = self.unlock(mind, barrier, busy, tasks);
            busy.pop();
            done?;
        }
        Err(format!("too many locks on the way to {why}"))
    }

    fn door(&self, barrier: usize) -> String {
        let zone = self.routes.barriers.get(barrier).map(|b| b.zone);
        zone.and_then(|i| self.zone(i))
            .map(named)
            .unwrap_or_default()
    }

    fn unlock(
        &mut self,
        mind: &mut Mind,
        barrier: usize,
        busy: &mut Vec<usize>,
        tasks: &mut Vec<Task>,
    ) -> Result<(), String> {
        let need = self.routes.barriers.get(barrier).map(|b| b.need.clone());
        let door = self.door(barrier);
        match need {
            None | Some(Need::Force) => {}
            Some(Need::Never) => return Err(format!("{door} never opens, because it has a tag")),
            Some(Need::Key(color)) if !mind.keys.contains(&color) => {
                let kind = format!("item_{color}key");
                let keys: Vec<Vec<usize>> = self
                    .map
                    .zones
                    .iter()
                    .filter(|z| z.kind == kind && self.there(z))
                    .map(|z| self.routes.touching(z.at))
                    .collect();
                if keys.is_empty() {
                    return Err(format!("no {kind} is placed, and {door} needs it"));
                }
                let goals = keys.concat();
                self.reach(mind, &goals, &format!("the {color} key"), busy, tasks)?;
                let gain = Gain {
                    key: Some(color),
                    ..Gain::default()
                };
                mind.take(&gain);
                if let Some(task) = tasks.last_mut() {
                    task.gain.key = gain.key;
                }
            }
            Some(Need::Key(_)) => {}
            Some(Need::Tag(_)) => {
                if let Some(z) = self
                    .routes
                    .barriers
                    .get(barrier)
                    .and_then(|b| self.zone(b.zone))
                {
                    let mut movers = self.map.zones_of("mover");
                    let frame = movers.find(|f| z.kind == "maskmover" && f.name == z.link);
                    self.call(mind, frame.unwrap_or(z), busy, tasks)?;
                }
            }
            Some(Need::Power(field)) => {
                let all: Vec<usize> = feeders(self.map, &field).collect();
                self.any_of(mind, all, &door, busy, tasks)?;
            }
        }
        let gain = Gain {
            opened: vec![barrier],
            ..Gain::default()
        };
        mind.take(&gain);
        if let Some(task) = tasks.last_mut() {
            task.gain.opened.push(barrier);
        }
        Ok(())
    }

    fn any_of(
        &mut self,
        mind: &mut Mind,
        all: Vec<usize>,
        wanted: &str,
        busy: &mut Vec<usize>,
        tasks: &mut Vec<Task>,
    ) -> Result<(), String> {
        let mut why = if all.is_empty() {
            format!(
                "nothing on the map opens {wanted}. If a script opens it, play the level yourself"
            )
        } else {
            format!("nothing that can be reached opens {wanted}")
        };
        let all = if all.is_empty() {
            unheard(self.map)
        } else {
            all
        };
        let mut found: Vec<(usize, &Zone)> = all
            .into_iter()
            .filter_map(|i| Some((i, self.zone(i)?)))
            .filter(|(_, z)| self.there(z))
            .collect();
        let at = self.routes.at(mind.here);
        found.sort_by_key(|(i, z)| {
            let hard = match z.kind.as_str() {
                k if k.starts_with("beast_") => 2,
                k if k.starts_with("trig") && z.spec == "zone" => 0,
                k if k.starts_with("switch") => 0,
                _ => 1,
            };
            (hard, gap(self.routes.middle(*i), at) as i64)
        });
        for (i, zone) in found {
            let (kept, long) = (mind.clone(), tasks.len());
            match self.trip(mind, i, zone, busy, tasks) {
                Ok(()) => return Ok(()),
                Err(new) => why = new,
            }
            *mind = kept;
            tasks.truncate(long);
        }
        Err(why)
    }

    fn trip(
        &mut self,
        mind: &mut Mind,
        i: usize,
        zone: &'a Zone,
        busy: &mut Vec<usize>,
        tasks: &mut Vec<Task>,
    ) -> Result<(), String> {
        if self.useless.contains(&i) {
            return Err(format!("the tags form a loop at {}", named(zone)));
        }
        if self.useless.len() >= DEEP {
            return Err(format!("too many branches leading to {}", named(zone)));
        }
        let chain = super::chain(self.map, i, zone, self.skill, mind)?;
        self.useless.insert(i);
        let result = chain
            .into_iter()
            .rev()
            .try_for_each(|(one, part)| self.plan_trip(mind, one, part, busy, tasks));
        self.useless.remove(&i);
        result
    }

    fn call(
        &mut self,
        mind: &mut Mind,
        zone: &Zone,
        busy: &mut Vec<usize>,
        tasks: &mut Vec<Task>,
    ) -> Result<(), String> {
        if mind.received(zone) == 0 {
            self.any_of(
                mind,
                callers(self.map, zone, self.skill),
                &named(zone),
                busy,
                tasks,
            )?;
        }
        Ok(())
    }

    fn plan_trip(
        &mut self,
        mind: &mut Mind,
        i: usize,
        zone: &'a Zone,
        busy: &mut Vec<usize>,
        tasks: &mut Vec<Task>,
    ) -> Result<(), String> {
        let name = named(zone);
        let kind = zone.kind.as_str();
        if zone.needs_call() {
            self.call(mind, zone, busy, tasks)?;
        }
        let mut gain = effect(self.map, self.routes, i);
        let deed = if zone.spec == "zone" {
            let goals = self.routes.inside(i);
            if goals.contains(&mind.here) {
                let outside = self.routes.outside(i);
                self.reach(mind, &outside, &name, busy, tasks)?;
            }
            if zone.repeats() && mind.used.remove(&i) {
                tasks.push(Task {
                    deed: Deed::Wait(31, 0),
                    gain: Gain::default(),
                    why: name.clone(),
                });
            }
            self.reach(mind, &goals, &name, busy, tasks)?;
            if !mind.used.contains(&i) {
                return Err(format!("did not enter {name}"));
            }
            return Ok(());
        } else if kind == "timed_trig" {
            self.call(mind, zone, busy, tasks)?;
            Deed::Wait(
                (zone.number("value").clamp(0.0, DELAY_MAX) + 10.0) as u32,
                zone.tag,
            )
        } else if kind == "trigcounter" {
            while let Some(all) = mind.counter(self.map, zone, self.skill)? {
                let before = mind.received(zone);
                self.any_of(mind, all, &name, busy, tasks)?;
                if mind.received(zone) <= before {
                    return Err(format!("no new message for {name}"));
                }
            }
            Deed::Wait(3, 0)
        } else if kind == "toastcounter" {
            let foes = callers(self.map, zone, self.skill);
            if foes.is_empty() {
                return Err(format!("{name} has no enemies on this difficulty"));
            }
            for &f in &foes {
                if let Some(foe) = self.zone(f).filter(|z| z.needs_call()) {
                    self.call(mind, foe, busy, tasks)?;
                }
            }
            if let Some(last) = foes.last().copied() {
                let goals = self.routes.seeing(self.routes.middle(last), FOE_NEAR);
                let mut aside = Vec::new();
                self.reach(&mut mind.clone(), &goals, &name, busy, &mut aside)?;
                let walks = |t: &Task| !matches!(t.deed, Deed::Walk(_));
                if let Some(end) = aside.iter().rposition(walks) {
                    let first: Vec<Task> = aside.drain(..=end).collect();
                    first.iter().for_each(|t| mind.take(&t.gain));
                    tasks.extend(first);
                }
            }
            Deed::Kill(foes)
        } else if kind.starts_with("beast_") {
            Deed::Kill(vec![i])
        } else if kind.starts_with("switch") || kind == "exitbutton" {
            let goals = self.routes.using(i);
            self.reach(mind, &goals, &name, busy, tasks)?;
            Deed::Press(i)
        } else if zone.calls_on_open() {
            if let Some(barrier) = self.routes.barriers.iter().position(|b| b.zone == i) {
                self.unlock(mind, barrier, busy, tasks)?;
            }
            let goals = self.routes.at_door(i);
            self.reach(mind, &goals, &name, busy, tasks)?;
            if matches!(kind, "usedoor" | "usedoorstay") {
                Deed::Press(i)
            } else {
                Deed::Wait(30, 0)
            }
        } else if matches!(kind, "xgen" | "wgen") || zone.spec == "mover" {
            self.armed(mind, tasks, LOW);
            let at = self.routes.middle(i);
            let goals = self.routes.seeing(at, 600.0);
            self.reach(mind, &goals, &name, busy, tasks)?;
            Deed::Blow(i)
        } else {
            let goals = self.routes.touching(zone.at);
            self.reach(mind, &goals, &name, busy, tasks)?;
            mind.take(&gain);
            if let Some(task) = tasks.last_mut() {
                task.gain.add(gain);
            }
            return Ok(());
        };
        gain.here = Some(mind.here);
        mind.take(&gain);
        tasks.push(Task {
            deed,
            gain,
            why: name,
        });
        Ok(())
    }

    fn armed(&mut self, mind: &mut Mind, tasks: &mut Vec<Task>, low: usize) {
        let start = self.routes.at(mind.here);
        let mut taken = 0;
        let big = low == MANY;
        let most = if big { 4 } else { 3 };
        let boxes = |z: &Zone| z.kind == ROCKETS[1] && self.there(z);
        let mut empty = big
            && rounds_of(&self.game.now.ammo, "launcher").is_some_and(|n| n < 3)
            && (0..self.map.zones.len())
                .any(|i| !mind.used.contains(&i) && self.zone(i).is_some_and(boxes));
        while empty || self.game.now.rounds < low && taken < most {
            let at = self.routes.at(mind.here);
            let near = (0..self.map.zones.len())
                .filter_map(|i| Some((i, self.zone(i)?)))
                .filter(|(i, z)| {
                    let rockets = big && ROCKETS.contains(&z.kind.as_str());
                    let useful = rockets || !empty && useful(&z.kind, &self.game.now.ammo);
                    let wanted = useful && self.there(z);
                    wanted && !mind.used.contains(i) && (taken == 0 || gap(z.at, start) < NEXT_GUN)
                })
                .min_by(|a, b| gap(a.1.at, at).total_cmp(&gap(b.1.at, at)))
                .map(|(i, z)| (i, z.at));
            let Some((i, at)) = near else {
                return;
            };
            mind.used.insert(i);
            empty = false;
            taken += usize::from(self.fetch(mind, i, at, tasks));
        }
    }

    fn fetch(&mut self, mind: &mut Mind, i: usize, at: Vec3, tasks: &mut Vec<Task>) -> bool {
        let goals = self.routes.touching(at);
        let found = self.walk(mind, &goals, GUN, tasks);
        if let Some(task) = tasks.last_mut().filter(|_| found) {
            task.gain.used.push(i);
            mind.used.insert(i);
        }
        found
    }

    fn lying(&self, kind: &str, from: Vec3) -> Vec<(usize, Vec3)> {
        let all = self.map.zones.iter().enumerate();
        let mut found: Vec<(usize, Vec3)> = all
            .filter(|(_, z)| z.kind == kind && self.there(z))
            .map(|(i, z)| (i, z.at))
            .collect();
        found.sort_by(|a, b| gap(a.1, from).total_cmp(&gap(b.1, from)));
        found
    }

    fn stock(&mut self, mind: &mut Mind, tasks: &mut Vec<Task>) {
        let here = self.routes.at(mind.here);
        let mut guns: Vec<((usize, Vec3), &str)> = FED
            .iter()
            .skip(1)
            .flat_map(|(_, gun, rounds)| self.lying(gun, here).into_iter().map(|g| (g, *rounds)))
            .collect();
        guns.sort_by(|a, b| gap(a.0.1, here).total_cmp(&gap(b.0.1, here)));
        for ((gun, at), rounds) in guns {
            if self.fetch(mind, gun, at, tasks) {
                let boxes = self.lying(rounds, at).into_iter();
                for (one, place) in boxes.filter(|b| gap(b.1, at) < NEXT_GUN).take(2) {
                    self.fetch(mind, one, place, tasks);
                }
                return;
            }
        }
    }

    fn leave(&mut self, mind: &mut Mind, tasks: &mut Vec<Task>) -> Result<(), String> {
        let mut exits: Vec<(usize, &'a Zone)> = self
            .map
            .zones
            .iter()
            .enumerate()
            .filter(|(_, z)| self.map.exits().any(|e| std::ptr::eq(e, *z)) && self.there(z))
            .collect();
        exits.sort_by_key(|(_, z)| (z.kind == "exitmap", z.tag != 0));
        let mut why = "the map has no way out: no exitbutton, exitzone or exitmap".to_owned();
        for (i, exit) in exits {
            let (kept, long) = (mind.clone(), tasks.len());
            match self.leave_by(mind, i, exit, tasks) {
                Ok(()) => return Ok(()),
                Err(new) => why = new,
            }
            *mind = kept;
            tasks.truncate(long);
        }
        Err(why)
    }

    fn leave_by(
        &mut self,
        mind: &mut Mind,
        i: usize,
        exit: &'a Zone,
        tasks: &mut Vec<Task>,
    ) -> Result<(), String> {
        let name = named(exit);
        let busy = &mut Vec::new();
        let waits = exit.kind == "exitmap" || senders(self.map, exit.tag).next().is_some();
        if waits {
            self.call(mind, exit, busy, tasks)?;
        }
        if exit.kind == "exitmap" {
            tasks.push(Task {
                deed: Deed::Wait(120, 0),
                gain: Gain::default(),
                why: name,
            });
            return Ok(());
        }
        if exit.spec == "zone" {
            let goals = self.routes.inside(i);
            return self.reach(mind, &goals, &name, busy, tasks);
        }
        self.trip(mind, i, exit, busy, tasks)
    }

    fn carry_out(&mut self, tasks: &[Task]) -> Done<bool> {
        let hunts = tasks.iter().position(|t| matches!(t.deed, Deed::Kill(..)));
        let (now, rest) = tasks.split_at(hunts.unwrap_or(tasks.len()));
        if !now.is_empty() {
            let lines = self.lines(now, rest.is_empty());
            let texts: Vec<String> = lines.iter().map(|l| l.text.clone()).collect();
            let result = self.game.act(&texts)?;
            let done = result.err().unwrap_or(lines.len());
            self.learn(now, &lines, done);
            if self.game.now.ended {
                return Ok(true);
            }
            if result.is_err() {
                self.failed(now, &lines, done)?;
                return Ok(false);
            }
            if rest.is_empty() {
                self.game.one("wait 60".into())?;
                if self.game.now.ended {
                    return Ok(true);
                }
                let last = now.last().map(|t| t.why.clone()).unwrap_or_default();
                self.note(format!("{last} did not end the level"));
                if let Some(Task {
                    deed: Deed::Press(i),
                    ..
                }) = now.last()
                {
                    let count = self.doubts.entry(usize::MAX - i).or_default();
                    *count += 1;
                    if *count > 3 {
                        return stuck(format!("{last} was used and did not end the level"));
                    }
                }
                return Ok(false);
            }
        }
        if let Some(Task {
            deed: Deed::Kill(foes),
            gain,
            why,
        }) = rest.first()
        {
            self.hunt(foes, why)?;
            self.mind.take(gain);
            return Ok(self.game.now.ended);
        }
        Ok(false)
    }

    fn learn(&mut self, tasks: &[Task], lines: &[Line], done: usize) {
        let at = self.game.now.point;
        let whole = lines
            .get(done)
            .map_or(tasks.len(), |l| l.hops.get(at).copied().unwrap_or(l.task));
        let now = steps(&self.game.now);
        for task in tasks.iter().take(whole) {
            let mut gain = task.gain.clone();
            let missed = gain.missed_key(&self.game.now);
            self.mind.take(&gain);
            for tag in &task.gain.sent {
                self.fired.entry(tag.tag).or_insert(now);
            }
            if missed {
                self.note(format!("{} was missed", task.why));
            } else if !matches!(task.deed, Deed::Walk(_)) || task.gain.key.is_some() {
                self.told(task.why.clone());
            }
        }
        let times = std::mem::take(&mut self.game.times);
        for (line, time) in lines.iter().take(done).zip(times) {
            let _ = writeln!(self.route, "{}", line.text);
            if let Some((key, style)) = line.how {
                self.lessons.took(key, style, time);
            }
        }
    }

    fn failed(&mut self, tasks: &[Task], lines: &[Line], done: usize) -> Done<()> {
        let Some(line) = lines.get(done) else {
            return Ok(());
        };
        let _ = writeln!(self.route, "{}", line.text);
        let (now, verb) = (
            self.game.now.clone(),
            line.text.split(' ').next().unwrap_or(""),
        );
        if now.how == "died" {
            return stuck("the player died".into());
        }
        let why = tasks.get(line.task).map_or("", |t| t.why.as_str());
        let ahead = line.dots.get(now.point + 1).or(line.dots.last()).copied();
        self.note(format!(
            "{verb} {} at {:?} towards {} on the way to {why}",
            now.how,
            round(now.at),
            ahead.map_or(line.text.clone(), |d| format!("{:?}", round(d.at)))
        ));
        if now.how == "astray" {
            return Ok(());
        }
        if verb == "soar"
            && let Some(Task {
                deed: Deed::Walk(hops),
                ..
            }) = tasks.get(line.task)
        {
            let far = |h: &&Hop| gap([h.at[0], now.at[1], h.at[2]], now.at);
            let out = hops.iter().filter(|h| matches!(h.by, By::Shaft(_)));
            if let Some(out) = out.min_by(|a, b| far(a).total_cmp(&far(b))) {
                self.lessons.missed.push(out.at);
                self.routes.miss(out.at);
            }
            return Ok(());
        }
        if verb == "ride" {
            if let Some(off) = self.routes.aside(now.at, 260.0, 420.0) {
                self.game.one(format!("go {}", spot(off)))?;
                self.game.one("wait 240".into())?;
            }
            return Ok(());
        }
        if why == GUN {
            let used = tasks
                .iter()
                .filter(|t| t.why == GUN)
                .flat_map(|t| &t.gain.used);
            self.mind.used.extend(used);
        }
        if let Some(Task {
            deed: Deed::Walk(hops),
            ..
        }) = tasks.get(line.task)
            && let Some(shut) = self.still_shut(hops)
        {
            let count = self.doubts.entry(shut).or_default();
            *count += 1;
            if *count > 2 {
                return stuck(format!(
                    "the way leads through {}, and it stayed shut",
                    self.door(shut)
                ));
            }
            self.note(format!("{} is still shut", self.door(shut)));
            return Ok(());
        }
        if (0.0..400.0).contains(&now.foe) {
            self.game.one("clear 400".into())?;
            if self.game.now.rounds != now.rounds {
                return Ok(());
            }
        }
        let Some(ahead) = ahead else {
            return Ok(());
        };
        let jump = (now.point.saturating_sub(1)..now.point + 2).find_map(|n| {
            let (a, b) = (line.dots.get(n)?, line.dots.get(n + 1)?);
            let failed = n + 1 > now.point || gap(now.at, b.at) > 120.0;
            (failed && matches!(a.act, Act::Leap | Act::Fall)).then_some((a.at, b.at))
        });
        let jump = jump.or_else(|| {
            let done = line.dots.get(..=now.point)?;
            let mut leaps = done.windows(2).rev();
            let last = leaps.find(|w| matches!(w, [a, _] if a.act == Act::Leap))?;
            let [from, to] = last else { return None };
            (now.how == "fell" && to.at[1] > now.at[1] + 100.0).then_some((from.at, to.at))
        });
        if let Some((from, to)) = jump {
            let before = self.lessons.fell.iter().filter(|j| gap(j.1, to) < 250.0);
            if before.count() > 1 {
                self.lessons.missed.push(to);
                self.routes.miss(to);
            }
            self.lessons.fell.push((from, to));
            self.routes.ban(from, to);
            return Ok(());
        }
        if self.routes.close(now.at) {
            return Ok(());
        }
        let again = self
            .lessons
            .careful
            .iter()
            .filter(|p| gap(**p, now.at) < 200.0);
        let again = again.count();
        self.lessons.careful.push(now.at);
        if again > 0 {
            self.blocked.push(ahead.at);
        }
        if let Some(off) = self.routes.step_off(now.at) {
            self.game.one(format!("go {}", spot(off)))?;
        } else if again > 1 {
            let turn = again as f32 * 2.0;
            let off = [
                now.at[0] + turn.cos() * 160.0,
                now.at[1],
                now.at[2] + turn.sin() * 160.0,
            ];
            self.game
                .one(format!("leap {} {}", spot(now.at), spot(off)))?;
        }
        Ok(())
    }

    fn still_shut(&mut self, hops: &[Hop]) -> Option<usize> {
        let here = self.game.now.at;
        let on = self.routes.barriers_on(hops, &BTreeSet::new());
        let shut = on.into_iter().find(|b| {
            let barrier = self.routes.barriers.get(*b);
            barrier.is_some_and(|b| {
                matches!(b.need, Need::Tag(_) | Need::Power(_))
                    && gap(b.at, raised(here, 100.0)) < 260.0
            })
        })?;
        if let Some(Need::Tag(tag)) = self.routes.barriers.get(shut).map(|b| b.need.clone()) {
            self.forget(tag);
        }
        self.hasty = false;
        self.mind.opened.remove(&shut);
        Some(shut)
    }

    fn forget(&mut self, tag: i64) {
        let mut pending = vec![tag];
        let mut seen = BTreeSet::new();
        while let Some(tag) = pending.pop() {
            if tag == 0 || !seen.insert(tag) {
                continue;
            }
            self.mind.sent.retain(|s, _| s.tag != tag);
            self.fired.remove(&tag);
            for i in senders(self.map, tag) {
                self.mind.used.remove(&i);
                if let Some(zone) = self.zone(i).filter(|z| z.kind == "timed_trig") {
                    pending.push(zone.tag);
                }
            }
        }
    }

    fn left(&mut self, wanted: &[usize]) -> Done<Vec<Vec3>> {
        let foes = self.game.foes()?;
        recognise(self.map, self.skill, &mut self.born, &foes);
        let ids: Vec<u32> = wanted
            .iter()
            .filter_map(|i| self.born.get(i))
            .copied()
            .collect();
        Ok(foes
            .into_iter()
            .filter(|f| ids.contains(&f.0))
            .map(|f| f.1)
            .collect())
    }

    fn sees(&self, mind: &Mind, foe: Vec3, reach: f32) -> Vec<usize> {
        let shut = self.routes.barriers.iter().enumerate();
        let shut: Vec<(Vec3, Vec3)> = shut
            .filter(|(i, b)| !mind.opened.contains(i) && b.need != Need::Force)
            .map(|(_, b)| (b.min, b.max))
            .collect();
        let mut goals = self.routes.seeing(foe, reach);
        goals.retain(|&n| {
            let at = raised(self.routes.at(n), EYE_TO_HEAD);
            !shut.iter().any(|(min, max)| through(at, foe, *min, *max))
        });
        goals
    }

    fn hunt(&mut self, wanted: &[usize], name: &str) -> Done<()> {
        let big = |i: &usize| {
            self.zone(*i)
                .is_some_and(|z| BIG.contains(&z.kind.as_str()))
        };
        let low = if wanted.iter().any(big) { MANY } else { LOW };
        let mut last = usize::MAX;
        let (mut vain, mut since) = (0, 0);
        let mut stood: Vec<Vec3> = Vec::new();
        for _ in 0..HUNTS {
            let left = self.left(wanted)?;
            if left.is_empty() || self.game.now.ended {
                self.routes.reopen();
                self.told(format!("{name}: all are dead"));
                return Ok(());
            }
            if steps(&self.game.now) > LONGEST {
                return Err(Trouble::Over);
            }
            let fought = self.game.now.rounds != since;
            since = self.game.now.rounds;
            vain = if left.len() < last || fought {
                0
            } else {
                vain + 1
            };
            last = left.len();
            self.note(format!(
                "{name}: {} left, the nearest {:?}, player {:?}, rounds {}, last {} {}",
                left.len(),
                left.first().map(|p| round(*p)),
                round(self.game.now.at),
                self.game.now.rounds,
                self.game.now.how,
                self.game.now.ammo
            ));
            if vain > VAIN {
                break;
            }
            let here = self.stand()?;
            if vain == 0 {
                stood.clear();
            } else {
                stood.push(self.routes.at(here));
            }
            self.mind.here = here;
            let mut mind = self.mind.clone();
            let mut tasks = Vec::new();
            self.armed(&mut mind, &mut tasks, low);
            let at = self.routes.at(mind.here);
            let mut near = left.clone();
            near.sort_by(|a, b| gap(*a, at).total_cmp(&gap(*b, at)));
            let empty = self.game.now.rounds == 0;
            self.lessons.dry |= empty;
            let near_by = match (vain % 3, empty) {
                (0, false) | (2, true) => FOE_NEAR,
                (1, _) => 600.0,
                _ => 300.0,
            };
            let mut hidden = false;
            let found = near.iter().any(|foe| {
                let mut goals = self.sees(&mind, *foe, near_by);
                goals.retain(|&n| stood.iter().all(|s| gap(*s, self.routes.at(n)) > BESIDE));
                self.walk(&mut mind, &goals, "an enemy", &mut tasks)
            });
            if !found || vain % 3 == 2 {
                let foe = *near.get(vain / 3 % near.len().max(1)).unwrap_or(&at);
                let mut goals = self.routes.seeing(foe, 350.0);
                goals.retain(|&n| stood.iter().all(|s| gap(*s, self.routes.at(n)) > BESIDE));
                let reached = self.reach(&mut mind, &goals, name, &mut Vec::new(), &mut tasks);
                hidden = !found && reached.is_err();
            }
            let plain = tasks
                .iter()
                .position(|t| matches!(t.deed, Deed::Kill(..)))
                .unwrap_or(tasks.len());
            tasks.truncate(plain);
            let lines = self.lines(&tasks, false);
            let mut texts: Vec<String> = lines.iter().map(|l| l.text.clone()).collect();
            if hidden {
                texts.push("wait 60".into());
            }
            texts.push("clear 900".into());
            let result = self.game.act(&texts)?;
            let done = result.err().unwrap_or(lines.len()).min(lines.len());
            self.learn(&tasks, &lines, done);
            let _ = writeln!(self.route, "clear 900");
            if self.game.now.how == "died" {
                return stuck("the player died".into());
            }
            if done < lines.len() {
                self.failed(&tasks, &lines, done)?;
                vain = vain.saturating_sub(1);
            }
        }
        let left = self.left(wanted)?;
        if left.is_empty() {
            return Ok(());
        }
        let who = match wanted {
            [_] if name.starts_with("the enemy") => name.to_owned(),
            _ => format!("{} that {name} waits for", enemies(left.len())),
        };
        let now = &self.game.now;
        stuck(match (now.rounds, now.ammo.is_empty()) {
            (0, true) => format!("no gun was within reach, and {who} could not be killed"),
            (0, false) => {
                format!("the player ran out of ammunition, and {who} could not be killed")
            }
            _ => format!("{who} could not be killed"),
        })
    }

    fn lines(&mut self, tasks: &[Task], last: bool) -> Vec<Line> {
        let mut out: Vec<Line> = Vec::new();
        let mut going: Vec<(usize, Vec<(usize, Hop)>)> = Vec::new();
        for (n, task) in tasks.iter().enumerate() {
            match &task.deed {
                Deed::Walk(hops) => {
                    let mut leg: Vec<(usize, Hop)> = Vec::new();
                    for (h, hop) in hops.iter().enumerate() {
                        if h == 0 || matches!(hop.by, By::Foot | By::Leap | By::Sprint) {
                            leg.push((h, *hop));
                            continue;
                        }
                        let from = hops.get(h - 1).copied().unwrap_or(*hop);
                        going.push((n, std::mem::take(&mut leg)));
                        self.carried(
                            &mut out,
                            &mut going,
                            n,
                            from,
                            *hop,
                            hops.get(h..).unwrap_or_default(),
                        );
                        if let By::Lift(zone) = hop.by
                            && let Some((middle, level)) = self.routes.lift(zone, hop.at[1])
                        {
                            let at = [middle[0], level, middle[2]];
                            leg.push((
                                h,
                                Hop {
                                    at,
                                    by: By::Foot,
                                    ..*hop
                                },
                            ));
                        }
                        leg.push((
                            h,
                            Hop {
                                by: By::Foot,
                                ..*hop
                            },
                        ));
                    }
                    going.push((n, leg));
                    if task.gain.key.is_some() {
                        self.dash(&mut out, &mut going, GRABS, &[]);
                    }
                }
                Deed::Press(i) => {
                    let at = self
                        .zone(*i)
                        .map(|z| {
                            if z.calls_on_open() {
                                let feet = task
                                    .gain
                                    .here
                                    .map(|n| self.routes.at(n))
                                    .unwrap_or_default();
                                self.routes.nearest_part(*i, raised(feet, 120.0)).0
                            } else {
                                z.at
                            }
                        })
                        .unwrap_or_default();
                    self.dash(
                        &mut out,
                        &mut going,
                        PRESS_FROM,
                        &[raised(at, -EYE_TO_HEAD)],
                    );
                    out.push(Line::plain(format!("press {}", spot(at)), n));
                }
                Deed::Blow(i) => {
                    let at = self.routes.middle(*i);
                    self.dash(&mut out, &mut going, 0.0, &[raised(at, -EYE_TO_HEAD)]);
                    out.push(Line::plain(format!("fire 240 {}", spot(at)), n));
                    out.push(Line::plain("wait 120".into(), n));
                }
                Deed::Wait(_, tag) if *tag != 0 && self.hasty && walks_on(tasks, n) => {}
                Deed::Wait(long, tag) => {
                    let since = self
                        .fired
                        .get(tag)
                        .map_or(0, |at| steps(&self.game.now) - at);
                    let steps = long.saturating_sub(since).max(1);
                    self.dash(&mut out, &mut going, 0.0, &[]);
                    out.push(Line::plain(format!("wait {steps}"), n));
                }
                Deed::Kill(..) => {}
            }
        }
        let after = if last { Pace::QUICK.top } else { 12.0 };
        self.dash(&mut out, &mut going, after, &[]);
        out
    }

    fn carried(
        &mut self,
        out: &mut Vec<Line>,
        going: &mut Vec<(usize, Vec<(usize, Hop)>)>,
        task: usize,
        from: Hop,
        to: Hop,
        next: &[Hop],
    ) {
        let look = next.get(1).map_or(to.at, |h| h.at);
        match to.by {
            By::Lift(zone) => {
                let (middle, level) = self
                    .routes
                    .lift(zone, to.at[1])
                    .unwrap_or((from.at, to.at[1]));
                if let Some((_, leg)) = going.last_mut() {
                    leg.push((
                        0,
                        Hop {
                            at: middle,
                            by: By::Foot,
                            node: from.node,
                        },
                    ));
                }
                self.dash(out, going, 0.0, &[look]);
                out.push(Line::plain(
                    format!("ride {level:.0} {}", spot(raised(look, EYE_TO_HEAD))),
                    task,
                ));
            }
            By::Break(zone) => {
                let (part, _) = self.routes.nearest_part(zone, from.at);
                let mut aim = part;
                if self.lessons.hand.is_some()
                    && let Some((_, leg)) = going.last_mut()
                {
                    let middle = self.routes.middle(zone);
                    let long = gap(part, middle).max(1.0);
                    let inside = |by: f32| {
                        let at = towards(part, middle, (by / long).min(1.0));
                        [at[0], part[1], at[2]]
                    };
                    let at = inside(45.0);
                    let by = By::Foot;
                    leg.push((0, Hop { at, by, ..from }));
                    aim = inside(110.0);
                }
                self.dash(out, going, 0.0, &[part]);
                let lasts = if self.lessons.hand.is_some() {
                    400
                } else {
                    150
                };
                out.push(Line::plain(format!("fire {lasts} {}", spot(aim)), task));
                out.push(Line::plain("wait 240 still".into(), task));
            }
            By::Shaft(zone) => {
                let middle = self.routes.middle(zone);
                let (part, _) = self.routes.nearest_part(zone, from.at);
                let level = |p: Vec3| [p[0], from.at[1], p[2]];
                let (part, middle) = (level(part), level(middle));
                let rises = if self.lessons.hand.is_some() {
                    let (edge, _) = self.routes.nearest_part(zone, to.at);
                    let edge = level(edge);
                    towards(edge, middle, (45.0 / gap(edge, middle).max(1.0)).min(1.0))
                } else {
                    middle
                };
                let long = gap(part, middle).max(1.0);
                let at = towards(part, middle, (90.0 / long).min(1.0));
                if let Some((_, leg)) = going.last_mut() {
                    leg.push((
                        0,
                        Hop {
                            at,
                            by: By::Leap,
                            ..from
                        },
                    ));
                }
                self.into = true;
                self.dash(out, going, 12.0, &[look]);
                self.into = false;
                out.push(Line::plain(
                    format!("soar {} {}", spot(rises), spot(to.at)),
                    task,
                ));
            }
            By::Ladder => {
                self.dash(out, going, 8.0, &[]);
                out.push(Line::plain(format!("climb {}", spot(to.at)), task));
            }
            By::Water => {
                self.dash(out, going, 8.0, &[]);
                out.push(Line::plain(format!("swim {}", spot(to.at)), task));
            }
            By::Teleport => {
                self.dash(out, going, 20.0, &[]);
                out.push(Line::plain("wait 180 moved".into(), task));
            }
            By::Throw => {
                self.dash(out, going, 15.0, &[]);
                out.push(Line::plain("wait 400 still".into(), task));
            }
            _ => {}
        }
    }

    fn dash(
        &mut self,
        out: &mut Vec<Line>,
        going: &mut Vec<(usize, Vec<(usize, Hop)>)>,
        after: f32,
        look: &[Vec3],
    ) {
        let legs: Vec<(usize, Vec<(usize, Hop)>)> = std::mem::take(going);
        let legs: Vec<_> = legs.into_iter().filter(|l| !l.1.is_empty()).collect();
        let Some(task) = legs.last().map(|l| l.0) else {
            return;
        };
        let plain: Vec<Vec<Hop>> = legs
            .iter()
            .map(|l| l.1.iter().map(|h| h.1).collect())
            .collect();
        let refs: Vec<&[Hop]> = plain.iter().map(Vec::as_slice).collect();
        let ends = [refs.first(), refs.last()].map(|leg| leg.copied().unwrap_or_default());
        let ends = [ends[0].first(), ends[1].last()].map(|hop| hop.map_or([0.0; 3], |h| h.at));
        let [a, b] = ends.map(|at| at.map(|v| (v / 128.0).round() as i32));
        let key = [a[0], a[1], a[2], b[0], b[1], b[2], after as i32];
        let style = self.lessons.style(key);
        let pace = style.pace;
        let mut dots = self.routes.track(&refs, &pace, after);
        for dot in &mut dots {
            if self
                .lessons
                .careful
                .iter()
                .any(|p| gap(*p, dot.at) < CAREFUL)
            {
                dot.speed = dot.speed.min(style.care);
            }
        }
        Routes::brake(&mut dots, &pace);
        if dots.len() < 2 {
            return;
        }
        self.doors(&mut dots);
        let owner: Vec<usize> = legs.iter().flat_map(|l| l.1.iter().map(|_| l.0)).collect();
        let hops: Vec<usize> = dots
            .iter()
            .map(|d| owner.get(d.hop).copied().unwrap_or(task))
            .collect();
        let mut text = format!("dash {}", dots.len());
        let into = if self.into {
            dots.len().saturating_sub(2)
        } else {
            dots.len()
        };
        for (n, dot) in dots.iter().enumerate() {
            let act = match dot.act {
                Act::Run if dot.waits > 0 => (dot.waits / 10).max(10),
                Act::Run => 0,
                Act::Leap if n == into => 5,
                Act::Leap => 1,
                Act::Low => 2,
                Act::Fall => 3,
                Act::Pin => 4,
            };
            let _ = write!(text, " {} {:.0} {act}", spot(dot.at), dot.speed * 10.0);
        }
        for at in look {
            let _ = write!(text, " {}", spot(*at));
        }
        if look.is_empty()
            && let [.., a, b] = dots.as_slice()
        {
            let long = gap(a.at, b.at).max(1.0);
            let far = towards(a.at, b.at, 1.0 + AHEAD / long);
            let _ = write!(text, " {}", spot([far[0], b.at[1], far[2]]));
        }
        out.push(Line {
            text,
            task,
            hops,
            dots,
            how: Some((key, style)),
        });
    }

    fn delays(map: &Map) -> BTreeMap<i64, u32> {
        let mut timers = BTreeMap::<_, Vec<_>>::new();
        for zone in map
            .zones
            .iter()
            .filter(|z| z.kind == "timed_trig" && z.sends != 0)
        {
            let steps = zone.number("value").clamp(0.0, DELAY_MAX) as u32;
            timers
                .entry(zone.sends)
                .or_default()
                .push((zone.tag, steps));
        }
        let mut delays = BTreeMap::new();
        let mut active = BTreeSet::new();
        for &start in timers.keys() {
            let mut pending = vec![start];
            while let Some(&tag) = pending.last() {
                if delays.contains_key(&tag) {
                    pending.pop();
                    continue;
                }
                let sources = timers.get(&tag).into_iter().flatten();
                if active.insert(tag) {
                    pending.extend(sources.map(|s| s.0).filter(|t| !active.contains(t)));
                } else {
                    let times = sources.filter_map(|(t, steps)| delays.get(t).map(|n| n + steps));
                    delays.insert(tag, times.max().unwrap_or(0));
                    active.remove(&tag);
                    pending.pop();
                }
            }
        }
        delays
    }

    fn doors(&self, dots: &mut [Dot]) {
        for barrier in &self.routes.barriers {
            let waits = match &barrier.need {
                Need::Force => continue,
                Need::Tag(tag) => 240 + self.delays.get(tag).copied().unwrap_or(0),
                _ => 240,
            };
            for dot in dots.iter_mut() {
                if gap(dot.at, barrier.at) < SAFE {
                    dot.waits = dot.waits.max(waits);
                }
            }
        }
    }
}

impl Line {
    fn plain(text: String, task: usize) -> Self {
        Self {
            text,
            task,
            hops: Vec::new(),
            dots: Vec::new(),
            how: None,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    const KEY: Key = [1, 2, 3, 4, 5, 6, 7];
    #[test]
    fn a_single_timer_does_not_count_twice() {
        let mut plan = yard();
        plan["actors"].as_array_mut().unwrap().extend([
            json!({"kind":"item_redkey","at":[0,0,0],"sends":5}),
            json!({"kind":"timed_trig","at":[0,0,0],"tag":5,"sends":6}),
            json!({"kind":"trigcounter","at":[0,0,0],"tag":6,"sends":7,"set":{"value":2}}),
        ]);
        assert!(planned(&plan).is_err());
        plan["actors"][3]["set"]["value"] = json!(1);
        assert!(planned(&plan).is_ok());
    }

    use serde_json::{Value, json};

    fn yard() -> Value {
        json!({
            "lightmap":128,
            "rooms":[{"name":"yard","min":[-1024,0,-1024],"max":[1024,1024,1024]}],
            "start":{"at":[0,0,800]},
            "exit":{"at":[0,0,-960],"angle":180,"tag":8},
            "actors":[{"kind":"beast_brute","at":[512,0,0],"tag":7,"sends":8,"wait":"hidden"}]
        })
    }

    fn gate() -> Value {
        let mut plan = yard();
        plan["rooms"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name":"store","min":[-512,0,-2112],"max":[512,1024,-1088]}));
        plan["doors"] = json!([{"from":"yard","to":"store","kind":"destpathvator_trig","tag":8}]);
        plan["exit"] = json!({"at":[0,0,-2016],"angle":180});
        plan["actors"]
            .as_array_mut()
            .unwrap()
            .push(json!({"kind":"item_greenkey","at":[0,0,-1600],"sends":7}));
        plan
    }

    fn planned(plan: &Value) -> Result<Vec<Task>, String> {
        let files = nxmap::map_files(&nxmap::Plan::from_json(plan)?)?;
        let map = nxmap::read_files(&files)?;
        let mut routes = Routes::new(&map);
        let mut game = Game::new(
            std::path::Path::new("."),
            0,
            Default::default(),
            Default::default(),
        );
        let mut mind = Mind {
            here: routes.standing(map.start().unwrap().at).unwrap(),
            ..Mind::default()
        };
        let mut tasks = vec![];
        Quick::new(
            &map,
            &mut routes,
            &mut game,
            2,
            &mut Lessons::default(),
            &mut |_| {},
        )
        .leave(&mut mind, &mut tasks)?;
        Ok(tasks)
    }

    #[test]
    fn close_cannot_start_a_fight() {
        let mut plan = gate();
        plan["actors"].as_array_mut().unwrap().push(
            json!({"kind":"switch_1","angle":270,"at":[-960,0,0],"sends":7,"set":{"exarg":3}}),
        );
        assert!(planned(&plan).is_err());
    }

    #[test]
    fn a_sleeping_box_needs_a_new_crossing() {
        let mut plan = yard();
        plan["triggers"] =
            json!([{"kind":"trig","min":[-1024,0,400],"max":[1024,240,480],"tag":9,"sends":7}]);
        plan["actors"][0]["sends"] = json!(10);
        plan["actors"]
            .as_array_mut()
            .unwrap()
            .push(json!({"kind":"item_redkey","at":[0,0,0],"sends":10}));
        plan["actors"]
            .as_array_mut()
            .unwrap()
            .push(json!({"kind":"switch_1","angle":270,"at":[-960,0,0],"sends":9}));
        plan["actors"]
            .as_array_mut()
            .unwrap()
            .push(json!({"kind":"trigcounter","at":[0,0,0],"tag":10,"sends":8}));
        let tasks = planned(&plan).unwrap();
        let presses = tasks
            .iter()
            .position(|t| matches!(t.deed, Deed::Press(_)))
            .unwrap();
        let crosses = tasks
            .iter()
            .position(|t| t.gain.sent.iter().any(|s| s.tag == 7))
            .unwrap();
        let fights = tasks
            .iter()
            .position(|t| matches!(t.deed, Deed::Kill(_)))
            .unwrap();
        assert!(presses < crosses && crosses < fights);
    }

    #[test]
    fn the_first_key_is_enough_for_one_message() {
        let mut plan = gate();
        plan["actors"][1]["sends"] = json!(6);
        plan["actors"]
            .as_array_mut()
            .unwrap()
            .push(json!({"kind":"item_redkey","at":[0,0,128],"sends":6}));
        plan["actors"]
            .as_array_mut()
            .unwrap()
            .push(json!({"kind":"trigcounter","at":[0,0,0],"tag":6,"sends":7,"set":{"value":1}}));
        let tasks = planned(&plan).unwrap();
        assert!(tasks.iter().any(|t| t.why.contains("redkey")));
        assert!(!tasks.iter().any(|t| t.why.contains("greenkey")));
    }

    #[test]
    fn counting_a_box_twice_needs_two_entries() {
        let mut plan = yard();
        plan["triggers"] =
            json!([{"kind":"trig_multi","min":[-1024,0,320],"max":[1024,224,384],"sends":6}]);
        plan["actors"]
            .as_array_mut()
            .unwrap()
            .push(json!({"kind":"trigcounter","at":[0,0,0],"tag":6,"sends":7,"set":{"value":2}}));
        let tasks = planned(&plan).unwrap();
        let first = tasks
            .iter()
            .position(|t| t.gain.sent.iter().any(|s| s.tag == 6))
            .unwrap();
        let again = tasks
            .iter()
            .rposition(|t| t.gain.sent.iter().any(|s| s.tag == 6))
            .unwrap();
        assert!(
            again > first
                && tasks[first + 1..again]
                    .iter()
                    .any(|t| matches!(t.deed,Deed::Wait(n,_) if n>=30))
        );
        plan["triggers"][0]["kind"] = json!("trig");
        assert!(planned(&plan).is_err());
    }

    #[test]
    fn tall_doors_can_call_from_the_floor() {
        let mut plan = gate();
        plan["exit"] = yard()["exit"].clone();
        plan["exit"]["at"] = json!([512, 0, -960]);
        plan["actors"][1] = json!({"kind":"item_redkey","at":[-512,0,0]});
        for kind in ["closedoor", "keydoor_red", "usedoor"] {
            for height in [384, 512] {
                plan["doors"][0] =
                    json!({"from":"yard","to":"store","kind":kind,"height":height,"sends":7});
                let tasks = planned(&plan).unwrap();
                assert!(tasks.iter().any(|t| t.gain.sent.iter().any(|s| s.tag == 7)));
            }
        }
    }

    #[test]
    fn the_pilot_uses_the_loaders_highest_skill_for_large_numbers() {
        let map = Map::default();
        let mut routes = Routes::new(&map);
        let folder = crate::files::bench("skill");
        let mut game = Game::new(&folder.0, 1, Default::default(), Default::default());
        let mut lessons = Lessons::default();
        let mut say = |_| {};
        let quick = Quick::new(&map, &mut routes, &mut game, 64, &mut lessons, &mut say);
        assert!(quick.there(&Zone {
            skill: 1 << 7,
            ..Zone::default()
        }));
    }

    #[test]
    fn a_straight_chain_keeps_its_last_trigger() -> Result<(), String> {
        let folder = crate::files::bench("chain");
        for count in [12, 1000] {
            for kind in ["timed_trig", "trigcounter"] {
                let map = super::super::tests::chain_map(kind, count)?;
                let mut routes = Routes::new(&map);
                let mut mind = Mind {
                    here: routes.stands([0.0, 0.0, 160.0]).ok_or("no start")?,
                    ..Mind::default()
                };
                let mut game = Game::new(&folder.0, 1, Default::default(), Default::default());
                let mut lessons = Lessons::default();
                let mut say = |_| {};
                let mut quick = Quick::new(&map, &mut routes, &mut game, 2, &mut lessons, &mut say);
                let mut tasks = Vec::new();
                quick.leave(&mut mind, &mut tasks)?;
                assert_eq!(tasks.len(), count + 2);
                assert!(mind.sent.keys().any(|s| s.tag == count as i64 + 1));
                if kind == "timed_trig" {
                    quick.mind = mind;
                    assert_eq!(
                        quick.delays.get(&(count as i64 + 1)),
                        Some(&(count as u32 * 30))
                    );
                    quick.forget(count as i64 + 1);
                    assert!(!quick.mind.sent.keys().any(|s| s.tag == 1));
                }
            }
        }
        Ok(())
    }

    #[test]
    fn the_last_timer_calls_the_enemy_before_the_hunt() -> Result<(), String> {
        let mut map = super::super::tests::chain_map("timed_trig", 12)?;
        let exit = map
            .zones
            .iter_mut()
            .find(|z| z.kind == "exitmap")
            .ok_or("no exit")?;
        exit.tag = 14;
        let enemy = map.zones.len();
        map.zones.push(Zone {
            spec: "actor".into(),
            kind: "beast_brute".into(),
            tag: 13,
            sends: 14,
            skill: 127,
            ..Zone::default()
        });
        let mut routes = Routes::new(&map);
        let mut mind = Mind {
            here: routes.stands([0.0, 0.0, 160.0]).ok_or("no start")?,
            ..Mind::default()
        };
        let folder = crate::files::bench("arrival");
        let mut game = Game::new(&folder.0, 1, Default::default(), Default::default());
        let mut lessons = Lessons::default();
        let mut say = |_| {};
        let mut quick = Quick::new(&map, &mut routes, &mut game, 2, &mut lessons, &mut say);
        let mut tasks = Vec::new();
        quick.leave(&mut mind, &mut tasks)?;
        let before = tasks
            .iter()
            .take_while(|t| !matches!(&t.deed, Deed::Kill(foes) if foes == &[enemy]));
        assert_eq!(
            before.filter(|t| matches!(t.deed, Deed::Wait(..))).count(),
            12
        );
        assert!(mind.sent.keys().any(|s| s.tag == 14));
        Ok(())
    }

    #[test]
    fn a_timer_loop_does_not_block_orders_for_a_working_switch() -> Result<(), String> {
        let mut plan: serde_json::Value =
            serde_json::from_str(include_str!("../../../../examples/two_rooms/parts.json"))
                .map_err(|e| e.to_string())?;
        let fields = plan.as_object_mut().ok_or("missing plan")?;
        fields.insert("draft".into(), true.into());
        let actors = fields
            .get_mut("actors")
            .and_then(serde_json::Value::as_array_mut)
            .ok_or("missing actors")?;
        for i in 1..=5 {
            actors.push(serde_json::json!({
                "kind": "timed_trig", "tag": 5, "sends": 5, "at": [32*i-208,192,-900], "set": {"value":30*i}
            }));
        }
        let plan = nxmap::Plan::from_json(&plan)?;
        let map = nxmap::read_files(&nxmap::map_files(&plan)?)?;
        let mut routes = Routes::new(&map);
        let mut mind = Mind {
            here: routes
                .stands(map.start().ok_or("no start")?.at)
                .ok_or("no floor")?,
            ..Mind::default()
        };
        let folder = crate::files::bench("switch");
        let mut game = Game::new(&folder.0, 1, Default::default(), Default::default());
        let mut lessons = Lessons::default();
        let mut say = |_| {};
        let mut quick = Quick::new(&map, &mut routes, &mut game, 2, &mut lessons, &mut say);
        let mut tasks = Vec::new();
        quick.leave(&mut mind, &mut tasks)?;
        let lines = quick.lines(&tasks, true);
        assert!(lines.iter().any(|l| l.text.starts_with("press ")));
        assert!(lines.iter().flat_map(|l| &l.dots).all(|d| d.waits <= 240));
        quick.mind = mind;
        quick.forget(5);
        assert!(!quick.mind.sent.keys().any(|s| s.tag == 5));
        Ok(())
    }

    #[test]
    fn a_loop_of_tags_stops_the_route_to_the_exit() -> Result<(), String> {
        let folder = crate::files::bench("loop");
        for kind in ["timed_trig", "trigcounter"] {
            let mut map = super::super::tests::loop_map(kind)?;
            let mut routes = Routes::new(&map);
            let mut game = Game::new(&folder.0, 1, Default::default(), Default::default());
            let mut lessons = Lessons::default();
            let mut say = |_| {};
            let mut quick = Quick::new(&map, &mut routes, &mut game, 2, &mut lessons, &mut say);
            let result = quick.leave(&mut Mind::default(), &mut Vec::new());
            assert!(result.is_err_and(|why| why.contains("loop")));
            map.zones.push(Zone {
                spec: "actor".into(),
                kind: "beast_brute".into(),
                skill: 255,
                sends: 1,
                ..Zone::default()
            });
            let mut routes = Routes::new(&map);
            let mut quick = Quick::new(&map, &mut routes, &mut game, 2, &mut lessons, &mut say);
            quick.leave(&mut Mind::default(), &mut Vec::new())?;
        }
        Ok(())
    }

    #[test]
    fn a_stretch_is_run_as_it_was_quickest() {
        let mut lessons = Lessons::default();
        assert_eq!(lessons.style(KEY).care, Style::FIRST.care);
        let quick = Style {
            care: 17.0,
            ..Style::FIRST
        };
        lessons.took(KEY, Style::FIRST, 90.0);
        lessons.took(KEY, quick, 80.0);
        lessons.took(KEY, Style::FIRST, 85.0);
        lessons.seed = 3;
        assert_eq!(lessons.style(KEY).care, 17.0);
        lessons.seed = 1;
        let twice = [lessons.style(KEY).care, lessons.style(KEY).care];
        assert_eq!(twice[0], twice[1]);
        let other = (1..40).filter(|seed| {
            lessons.seed = *seed;
            lessons.style(KEY).care != 17.0
        });
        assert!((10..30).contains(&other.count()));
    }

    #[test]
    fn a_key_counts_only_when_he_has_it() {
        let red = Gain {
            key: Some("red".into()),
            ..Gain::default()
        };
        let seen = |keys: &[&'static str]| Seen {
            keys: keys.to_vec(),
            ..Seen::default()
        };
        let mut near = red.clone();
        assert!(near.missed_key(&seen(&["blue"])));
        assert_eq!(near.key, None);
        let mut taken = red.clone();
        assert!(!taken.missed_key(&seen(&["red"])));
        assert_eq!(taken.key, red.key);
        assert!(!Gain::default().missed_key(&seen(&[])));
    }

    #[test]
    fn who_ran_out_of_rounds_fetches_a_gun_first_in_most_tries() {
        let mut lessons = Lessons::default();
        let mut stocks = |dry| {
            lessons.dry = dry;
            let tries = (0..6).map(|seed| {
                lessons.seed = seed;
                lessons.stocks()
            });
            tries.collect::<Vec<_>>()
        };
        assert_eq!(stocks(false), [false; 6]);
        assert_eq!(stocks(true), [false, true, true, false, true, true]);
    }

    #[test]
    fn a_closed_door_hides_what_is_behind_it() {
        let door = ([-100.0, 0.0, -8.0], [100.0, 200.0, 8.0]);
        let sees = |x| through([0.0, 120.0, 500.0], [x, 80.0, -500.0], door.0, door.1);
        assert_eq!([sees(0.0), sees(150.0), sees(400.0)], [true, true, false]);
        assert!(!through(
            [0.0, 120.0, 500.0],
            [0.0, 80.0, 40.0],
            door.0,
            door.1
        ));
    }

    #[test]
    fn the_rounds_of_a_gun_are_read_from_the_list() {
        let ammo = "pistol 35, shotgun 12, launcher 2";
        assert_eq!(rounds_of(ammo, "launcher"), Some(2));
        assert_eq!(rounds_of(ammo, "subgun"), None);
        assert_eq!(rounds_of("", "pistol"), None);
    }
}
