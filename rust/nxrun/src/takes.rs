use crate::pilot::Game;
use crate::pilot::quick::{Hand, Lessons, Quick, Report};
use crate::run::{Event, Folder, Plan, Run};
use crate::{Start, files};
use nxmap::{Map, Routes, Vec3, Zone};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const LONGEST: u64 = 600;
const LOADING: u64 = 180;
const PEEK: Duration = Duration::from_millis(20);
const FAREWELL: Duration = Duration::from_secs(4);
const SILENCE: Duration = Duration::from_secs(90);
const PATIENCE: Duration = Duration::from_secs(170);
const CALM: Duration = Duration::from_secs(150);
const HANDS: u32 = 4;
const SPARED: &str = "55 95 165";
const SAFE: &str = "140 165 200";
const TRIES: usize = 24;
const VAIN: usize = 6;
const CRASHES: usize = 3;
const AT_ONCE: u32 = 60;
const BESIDE: f32 = 80.0;
const STOPPED: &str = "The recording was stopped.";
const CLOSED: &str = "The game closed by itself.";
const WITHOUT: &str =
    "This game starts without Nextural. Install the newest one in its folder, then try again.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Pilot,
    Person,
}

#[derive(Clone, Debug)]
pub struct Order {
    pub id: String,
    pub map: String,
    pub skill: usize,
    pub by: By,
    pub film: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Played {
    pub map: String,
    pub skill: usize,
    pub by: By,
    pub steps: u32,
    pub finished: bool,
    pub secrets: Vec<u32>,
    pub needed: Vec<u32>,
    pub route: String,
    pub keys: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lost {
    pub code: &'static str,
    pub text: String,
    pub part: Option<Played>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Take {
    Playing(String),
    Said(String),
    Filming,
    Log(String),
    Ended(Result<Played, Lost>),
}

pub struct Takes {
    told: Receiver<Take>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Takes {
    pub fn begin(folder: &Folder, start: &Start, order: &Order) -> Result<Self, String> {
        if order.skill > 7 {
            return Err("Choose a skill from 0 to 7.".into());
        }
        let (send, told) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let work = Work {
            folder: folder.clone(),
            start: start.clone(),
            order: order.clone(),
            place: map_folder(&folder.mods, &order.id, &order.map)?,
            tell: send,
            stop: Arc::clone(&stop),
        };
        let thread = std::thread::spawn(move || {
            let end = work.all();
            let _ = work.tell.send(Take::Ended(end));
        });
        Ok(Self {
            told,
            stop,
            thread: Some(thread),
        })
    }

    pub fn events(&mut self) -> Vec<Take> {
        self.told.try_iter().collect()
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Drop for Takes {
    fn drop(&mut self) {
        self.stop();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn map_folder(mods: &Path, id: &str, map: &str) -> Result<PathBuf, String> {
    let from = mods.join(id);
    let text = files::read_plain(&from.join("mod.txt"), 65536)
        .ok_or_else(|| format!("{id} is not installed."))?;
    let known = nxparse::mods::summary(id, &text)?;
    let dir = known.maps.into_iter().find(|(name, _)| name == map);
    dir.map(|(_, dir)| from.join(dir))
        .ok_or_else(|| format!("{id} has no level {map}."))
}

struct Head<'a> {
    map: &'a Map,
    routes: Routes<'a>,
    lessons: Lessons,
}

struct Work {
    folder: Folder,
    start: Start,
    order: Order,
    place: PathBuf,
    tell: Sender<Take>,
    stop: Arc<AtomicBool>,
}

#[derive(Default)]
struct Clock {
    from: u32,
    to: Option<u32>,
    seen: u32,
    secrets: Vec<(u32, Vec3)>,
    stopped: Option<String>,
    done: bool,
    awake: bool,
}

impl Clock {
    fn hear(&mut self, line: &str) {
        self.awake = true;
        let Some(line) = line.strip_prefix("test run: ") else {
            return;
        };
        let step = |rest: &str| rest.trim().parse::<u32>().unwrap_or(0);
        if let Some(at) = line.strip_prefix("film from step ") {
            *self = Self {
                from: step(at),
                stopped: self
                    .stopped
                    .take()
                    .filter(|why| why != "ten minutes are over"),
                awake: true,
                ..Self::default()
            };
        } else if let Some(at) = line.strip_prefix("secret at step ") {
            let (at, place) = at.split_once(" place ").unwrap_or((at, ""));
            let mut place = place.split(' ').map(|n| n.parse().unwrap_or(0.0));
            let place = [0; 3].map(|_| place.next().unwrap_or(0.0));
            self.secrets
                .push((step(at).saturating_sub(self.from), place));
        } else if let Some(at) = line.strip_prefix("level ended at step ") {
            self.to = Some(step(at));
        } else if let Some(at) = line.strip_prefix("played to step ") {
            self.seen = step(at);
        } else if line == "done" {
            self.done = true;
        } else if let Some(why) = line.strip_prefix("film stopped: ") {
            self.stopped = Some(why.to_owned());
        }
    }

    fn over(&self) -> bool {
        self.done || self.to.is_some()
    }

    fn steps(&self) -> u32 {
        self.to.unwrap_or(self.seen).saturating_sub(self.from)
    }
}

fn near(zone: &Zone, at: Vec3) -> bool {
    let sides = zone.min.iter().zip(&zone.max).zip(&at);
    sides
        .into_iter()
        .all(|((low, high), v)| (low - BESIDE..=high + BESIDE).contains(v))
}

fn secrets_on_the_way(map: &Map) -> Vec<&Zone> {
    let mut routes = Routes::new(map);
    routes.shun();
    let open = (0..routes.barriers.len()).collect();
    let goals: Vec<usize> = (0..map.zones.len())
        .filter(|&i| {
            map.exits()
                .any(|e| std::ptr::eq(e, map.zones.get(i).unwrap_or(e)))
        })
        .flat_map(|i| [routes.inside(i), routes.using(i)].concat())
        .collect();
    let way = map.start().and_then(|start| {
        let from = routes
            .floor_near(start.at)
            .and_then(|at| routes.stands(at))?;
        routes.path(from, &goals, &open, &[])
    });
    let crossed = routes.crossed(&way.unwrap_or_default());
    let zones = crossed.into_iter().filter_map(|i| map.zones.get(i));
    zones.filter(|z| z.is("zone", "secret")).collect()
}

fn clock(steps: u32) -> String {
    let tenths = steps / 6;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

fn stuck_text(room: Option<&str>, why: &str) -> String {
    let place = room.map_or(String::new(), |room| format!(" in {room}"));
    let why = why.trim_end_matches([' ', '.']);
    format!("The test player got stuck{place}: {why}. Change the level, or play it yourself.")
}

fn lost(code: &'static str, text: impl Into<String>, part: Option<Played>) -> Lost {
    Lost {
        code,
        text: text.into(),
        part,
    }
}

#[allow(clippy::result_large_err)]
impl Work {
    fn say(&self, take: Take) {
        let _ = self.tell.send(take);
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn name(&self) -> String {
        format!("{}__{}", self.order.id, self.order.map)
    }

    fn all(&self) -> Result<Played, Lost> {
        let map = nxmap::read_map(&self.place).map_err(|e| lost("crashed", e, None))?;
        match self.order.by {
            By::Pilot => self.pilot(&map),
            By::Person => self.person(&map),
        }
    }

    fn person(&self, map: &Map) -> Result<Played, Lost> {
        if self.order.film {
            self.say(Take::Filming);
        }
        let name = self.name();
        let plan = Plan::Author {
            map: &name,
            skill: self.order.skill,
            place: None,
            endless: false,
            film: self.order.film,
        };
        let run = self.folder.play(&self.start, &self.order.id, &plan);
        let mut run = run.map_err(|e| lost("crashed", e, None))?;
        let (mut clock, mut left, mut over) = (Clock::default(), false, None);
        while over.is_none() {
            if self.stopped() && !left {
                left = true;
                run.stop();
            }
            over = self.heard(&mut run, &mut clock);
            sleep(PEEK);
        }
        let end = over.transpose().map_err(|why| lost("crashed", why, None))?;
        let played = self.found(map, &clock, self.played())?;
        match end.as_deref() {
            _ if played.finished => Ok(played),
            _ if left => Err(lost("stopped", "The recording was stopped.", Some(played))),
            _ if !clock.awake => Err(lost("old", WITHOUT, None)),
            Some("crashed") => Err(lost("crashed", "The game crashed.", Some(played))),
            _ => Err(lost(
                "stopped",
                "The game was closed before the end of the level.",
                Some(played),
            )),
        }
    }

    fn heard(&self, run: &mut Run, clock: &mut Clock) -> Option<Result<String, String>> {
        let mut over = None;
        for event in run.events() {
            match event {
                Event::Playing(map) => self.say(Take::Playing(map)),
                Event::Log(line) => {
                    clock.hear(&line);
                    self.say(Take::Log(line));
                }
                Event::Ended(end) => {
                    let text = end.as_ref().map_or_else(|e| e.as_str(), |a| &a.output);
                    text.lines()
                        .for_each(|line| self.say(Take::Log(line.to_owned())));
                    over = Some(end.map(|answer| answer.ended));
                }
                _ => {}
            }
        }
        over
    }

    fn played(&self) -> Played {
        Played {
            map: self.name(),
            skill: self.order.skill,
            by: self.order.by,
            steps: 0,
            finished: false,
            secrets: Vec::new(),
            needed: Vec::new(),
            route: String::new(),
            keys: String::new(),
        }
    }

    fn found(&self, map: &Map, clock: &Clock, played: Played) -> Result<Played, Lost> {
        if let Some(why) = &clock.stopped {
            return Err(lost("disk", format!("The film stopped: {why}."), None));
        }
        let mut needed = Vec::new();
        if !clock.secrets.is_empty() {
            let on_the_way = secrets_on_the_way(map);
            let told = clock.secrets.iter();
            let told = told.filter(|(_, at)| on_the_way.iter().any(|z| near(z, *at)));
            needed.extend(told.map(|s| s.0));
        }
        Ok(Played {
            steps: clock.steps(),
            finished: clock.to.is_some(),
            secrets: clock.secrets.iter().map(|s| s.0).collect(),
            needed,
            ..played
        })
    }

    fn pilot(&self, map: &Map) -> Result<Played, Lost> {
        let mut head = Head {
            map,
            routes: Routes::new(map),
            lessons: Lessons::default(),
        };
        if self.order.film
            && let Some(played) = self.like_a_person(&mut head)?
        {
            return Ok(played);
        }
        head.lessons = Lessons::default();
        let begun = Instant::now();
        let (mut best, mut most): (Option<Report>, Option<Report>) = (None, None);
        let (mut vain, mut crashes, mut last) = (0, 0, Duration::ZERO);
        let mut seed = 0;
        for n in 1..=TRIES {
            let left = PATIENCE.saturating_sub(begun.elapsed());
            if left.is_zero() || vain >= VAIN || best.is_some() && last > left {
                break;
            }
            let start = Instant::now();
            self.say(Take::Said(format!("Try {n}")));
            head.lessons.seed = n as u32 - 1;
            let (report, _) = match self.once(&mut head, false) {
                Err(why) if why.code == "crashed" && crashes < CRASHES && !self.stopped() => {
                    crashes += 1;
                    self.say(Take::Log(format!("pilot: {}", why.text)));
                    continue;
                }
                other => other?,
            };
            last = start.elapsed();
            if self.stopped() {
                let part = most.or(best).unwrap_or(report);
                return Err(lost("stopped", STOPPED, Some(self.told(part))));
            }
            let time = clock(report.steps);
            self.say(Take::Said(match &report.why {
                None => format!("Try {n} reached the end in {time}"),
                Some(why) => format!("Try {n} ended after {time}: {why}"),
            }));
            if report.ended {
                let quicker = best.as_ref().is_none_or(|b| report.steps < b.steps);
                vain = if quicker { 0 } else { vain + 1 };
                if quicker {
                    best = Some(report);
                    seed = head.lessons.seed;
                }
            } else {
                let further = most.as_ref().is_none_or(|m| report.did.len() > m.did.len());
                vain = if further && best.is_none() {
                    0
                } else {
                    vain + 1
                };
                if report.steps < AT_ONCE && best.is_none() {
                    vain += VAIN / 2;
                }
                if report.did.is_empty() {
                    head.lessons.forgive();
                }
                if further {
                    most = Some(report);
                }
            }
        }
        let Some(best) = best else {
            let Some(most) = most else {
                return Err(lost("late", "There was no time for a run.", None));
            };
            let code = match () {
                () if most.died => "died",
                () if most.steps >= LONGEST as u32 * 60 => "late",
                () => "stuck",
            };
            let why = most.why.clone().unwrap_or_default();
            let text = match (code, self.room(most.at)) {
                ("died", _) => "The player died.".to_owned(),
                ("late", _) => "The run took more than ten minutes.".to_owned(),
                (_, room) => stuck_text(room.as_deref(), &why),
            };
            return Err(lost(code, text, Some(self.told(most))));
        };
        if !self.order.film {
            return Ok(self.told(best));
        }
        self.film(best, seed, &mut head)
    }

    fn told(&self, report: Report) -> Played {
        Played {
            steps: report.steps,
            finished: report.ended,
            route: report.route,
            keys: report.keys,
            ..self.played()
        }
    }

    fn room(&self, at: Vec3) -> Option<String> {
        let text = files::read_plain(&self.place.join("plan.txt"), 8 << 20)?;
        let plan = nxmap::Plan::from_json(&serde_json::from_slice(&text).ok()?).ok()?;
        let inside = plan.rooms.into_iter().find(|r| r.outline.holds(at));
        inside.map(|r| r.name)
    }

    fn like_a_person(&self, head: &mut Head) -> Result<Option<Played>, Lost> {
        let begun = Instant::now();
        let mut best: Option<(Report, Hand)> = None;
        let mut deaths = 0;
        for seed in 1..=HANDS {
            if begun.elapsed() > CALM {
                break;
            }
            self.say(Take::Said(format!("Like a person, try {seed}")));
            let keep = if deaths > 1 { SAFE } else { SPARED };
            let hand = Hand { seed, keep };
            head.lessons.hand = Some(hand);
            let (report, _) = match self.once(head, false) {
                Err(why) if why.code == "crashed" && !self.stopped() => continue,
                other => other?,
            };
            if self.stopped() {
                return Err(lost("stopped", STOPPED, Some(self.told(report))));
            }
            let time = clock(report.steps);
            if let Some(why) = &report.why {
                self.say(Take::Said(format!("Try {seed} ended after {time}: {why}")));
                deaths += u32::from(report.died);
                continue;
            }
            self.say(Take::Said(format!("Try {seed} reached the end in {time}")));
            if best.as_ref().is_none_or(|(b, _)| report.steps < b.steps) {
                best = Some((report, hand));
            }
        }
        let Some((best, hand)) = best else {
            return Ok(None);
        };
        head.lessons.hand = Some(hand);
        match self.film(best, 0, head) {
            Err(why) if why.code == "stuck" => Ok(None),
            other => other.map(Some),
        }
    }

    fn film(&self, best: Report, seed: u32, head: &mut Head) -> Result<Played, Lost> {
        let keep = best.keep;
        let mut played = self.told(best);
        for fresh in [None, Some(seed), Some(seed + 3)] {
            self.say(Take::Filming);
            let clock = if let Some(seed) = fresh {
                head.lessons.seed = seed;
                let (report, clock) = self.once(head, true)?;
                played = self.told(report);
                clock
            } else {
                let (seen, clock) = self.one(true, |game| game.again(&played.keys, keep, false))?;
                self.say(Take::Log(format!("pilot: again {seen:?}")));
                clock
            };
            played = self.found(head.map, &clock, played)?;
            if self.stopped() {
                return Err(lost("stopped", STOPPED, Some(played)));
            }
            if played.finished {
                return Ok(played);
            }
        }
        let text = "The test player reached the end, but not a second time for the film.";
        Err(lost("stuck", text, Some(played)))
    }

    fn once(&self, head: &mut Head, film: bool) -> Result<(Report, Clock), Lost> {
        self.one(film, |game| {
            let mut say = |take: Take| self.say(take);
            let skill = self.order.skill as u32;
            let (routes, lessons) = (&mut head.routes, &mut head.lessons);
            Quick::new(head.map, routes, game, skill, lessons, &mut say).play(!film)
        })
    }

    fn one<T>(&self, film: bool, play: impl FnOnce(&mut Game) -> T) -> Result<(T, Clock), Lost> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let route = (now % 999_999 + 1) as u64;
        let name = self.name();
        let plan = Plan::Take {
            map: &name,
            skill: self.order.skill,
            seconds: LONGEST,
            route,
            film,
            limit: LONGEST + LOADING,
        };
        let ended = Arc::new(AtomicBool::new(false));
        let run = self.folder.play(&self.start, &self.order.id, &plan);
        let mut run = run.map_err(|e| lost("crashed", e, None))?;
        let time = Duration::from_secs(LONGEST + LOADING);
        let mut game = Game::new(&self.folder.mods, route, time, Arc::clone(&ended));
        let over = AtomicBool::new(false);
        let begun = Instant::now();
        let mut clock = Clock::default();
        let mut watcher = Ok(false);
        let result = std::thread::scope(|scope| {
            scope.spawn(|| {
                let mut told = None;
                loop {
                    let silent = !clock.awake && begun.elapsed() > SILENCE;
                    if self.stopped() || silent {
                        ended.store(true, Ordering::Relaxed);
                    }
                    if over.load(Ordering::Relaxed) && told.is_none() {
                        told = Some(Instant::now());
                    }
                    if told.is_some_and(|t: Instant| !film || t.elapsed() > FAREWELL) {
                        run.stop();
                    }
                    if let Some(end) = self.heard(&mut run, &mut clock) {
                        let early = told.is_none() && !clock.over();
                        watcher = end.map(|_| early);
                        break;
                    }
                    sleep(PEEK);
                }
                ended.store(true, Ordering::Relaxed);
            });
            let result = play(&mut game);
            over.store(true, Ordering::Relaxed);
            result
        });
        match watcher {
            Err(why) => Err(lost("crashed", why, None)),
            _ if !clock.awake && begun.elapsed() > SILENCE && !self.stopped() => {
                Err(lost("old", WITHOUT, None))
            }
            Ok(true) if !self.stopped() => Err(lost("crashed", CLOSED, None)),
            _ => Ok((result, clock)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_starts_again_with_the_film() {
        let mut clock = Clock::default();
        for line in [
            "test run: film from step 10",
            "test run: secret at step 40 place 1 2 -3",
            "test run: film from step 100",
            "test run: played to step 160",
            "test run: secret at step 170 place 4 5 -6",
            "level ended at step 9999",
        ] {
            clock.hear(line);
        }
        assert_eq!((clock.steps(), clock.over()), (60, false));
        assert_eq!(clock.secrets, [(70, [4.0, 5.0, -6.0])]);
        clock.hear("test run: level ended at step 400");
        assert_eq!((clock.steps(), clock.over()), (300, true));
        clock.hear("test run: film stopped: the disk is full");
        assert_eq!(clock.stopped.as_deref(), Some("the disk is full"));
    }

    #[test]
    fn restarting_the_level_cannot_restart_a_failed_writer() {
        let mut clock = Clock::default();
        clock.hear("test run: film from step 10");
        clock.hear("test run: film stopped: the disk is full");
        clock.hear("test run: film from step 20");
        assert_eq!(clock.stopped.as_deref(), Some("the disk is full"));
    }

    #[test]
    fn a_stuck_player_says_where_and_why() {
        assert_eq!(
            stuck_text(Some("yard"), "the way is closed. "),
            "The test player got stuck in yard: the way is closed. Change the level, or play it yourself."
        );
    }

    #[test]
    fn times_are_told_in_minutes_and_tenths() {
        assert_eq!([clock(0), clock(3917)], ["0:00.0", "1:05.2"]);
    }
}
