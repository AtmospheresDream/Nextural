#![allow(clippy::unwrap_used)]

use nxmap::endless::{floor_attempt, floor_files};
use nxmap::{Map, Weight, Zone, check, measure, read_files};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

#[derive(Default)]
struct Survey {
    refused: BTreeMap<String, u32>,
    warned: BTreeMap<String, u32>,
    lost: Vec<(u32, u32, String)>,
    shut: usize,
    changed: Vec<(u32, u32)>,
    seconds: Vec<f64>,
    route: Vec<f64>,
    triangles: Vec<f64>,
}

struct Play<'a> {
    zones: &'a [Zone],
    time: i64,
    awake: BTreeSet<usize>,
    fired: BTreeSet<usize>,
    timers: BTreeSet<(i64, usize)>,
    switched: BTreeSet<usize>,
    opened: BTreeSet<usize>,
}

impl<'a> Play<'a> {
    fn new(zones: &'a [Zone]) -> Self {
        let on = |z: &Zone| z.kind == "energydoor" && z.number("exarg") != 1.0;
        Self {
            zones,
            time: 0,
            awake: BTreeSet::new(),
            fired: BTreeSet::new(),
            timers: BTreeSet::new(),
            switched: (0..zones.len()).filter(|&i| on(&zones[i])).collect(),
            opened: BTreeSet::new(),
        }
    }

    fn send(&mut self, tag: i64) {
        for (i, zone) in self.zones.iter().enumerate() {
            if tag == 0 || zone.tag != tag {
                continue;
            }
            match zone.kind.as_str() {
                "trig" => drop(self.awake.insert(i)),
                "timed_trig" if self.fired.insert(i) => {
                    let due = self.time + zone.number("value") as i64;
                    self.timers.insert((due, i));
                }
                "energydoor" if !self.switched.remove(&i) => drop(self.switched.insert(i)),
                "destpathvator_trig" => drop(self.opened.insert(i)),
                _ => {}
            }
        }
    }

    fn wait(&mut self, steps: i64) {
        let end = self.time + steps;
        while let Some(&(due, i)) = self.timers.first().filter(|t| t.0 <= end) {
            self.timers.pop_first();
            self.time = due;
            self.send(self.zones[i].sends);
        }
        self.time = end;
    }

    fn touch(&mut self, at: [f32; 3]) {
        for (i, zone) in self.zones.iter().enumerate() {
            let awake = zone.tag == 0 || self.awake.contains(&i);
            if zone.kind == "trig" && awake && holds(zone, at) && self.fired.insert(i) {
                self.send(zone.sends);
            }
        }
        self.wait(2);
    }

    fn kill_all(&mut self) {
        for zone in self.zones.iter().filter(|z| z.kind == "toastcounter") {
            self.send(zone.sends);
        }
        self.wait(2);
    }
}

fn holds(zone: &Zone, at: [f32; 3]) -> bool {
    (0..3).all(|k| zone.min[k] <= at[k] && at[k] <= zone.max[k])
}

fn away(zone: &Zone, at: [f32; 3]) -> f32 {
    let off = |k: usize| (zone.min[k] - at[k]).max(at[k] - zone.max[k]).max(0.0);
    off(0).hypot(off(1)).hypot(off(2))
}

fn middle(zone: &Zone) -> [f32; 3] {
    [0, 1, 2].map(|k| f32::midpoint(zone.min[k], zone.max[k]))
}

fn shut_rooms(map: &Map) -> Result<usize, String> {
    let zones = &map.zones;
    let mut rooms = 0;
    for (field, zone) in zones.iter().enumerate() {
        if zone.kind != "energydoor" || zone.number("exarg") != 1.0 {
            continue;
        }
        rooms += 1;
        let shut = zone.tag;
        let boxes = || zones.iter().filter(|z| z.kind == "trig");
        let entry = boxes()
            .find(|z| z.sends == shut)
            .ok_or("nothing shuts the room")?;
        let gate = zones
            .iter()
            .position(|z| z.kind == "destpathvator_trig" && z.tag == shut + 1)
            .ok_or("a shut room without a way on")?;
        let inside = middle(entry);
        let door = [0, 1, 2].map(|k| zone.at[k].clamp(entry.min[k], entry.max[k]));
        let others = zones
            .iter()
            .filter(|z| matches!(z.kind.as_str(), "trig" | "secret"));
        if let Some(other) = others
            .filter(|z| z.name != entry.name)
            .find(|z| away(z, door) < 400.0)
        {
            return Err(format!(
                "{} by the door swallows the box that shuts the room",
                other.name
            ));
        }
        let behind = boxes()
            .filter(|z| z.tag == shut)
            .map(middle)
            .find(|at| !holds(entry, *at))
            .ok_or("no box behind the way on")?;
        let start = || {
            let mut play = Play::new(zones);
            play.touch(inside);
            play
        };
        let verdict = |good: bool, what: &str| if good { Ok(()) } else { Err(what.to_owned()) };

        let mut play = start();
        verdict(play.switched.contains(&field), "the room does not shut")?;
        play.wait(5 * 60 * 60);
        verdict(play.opened.contains(&gate), "locked in with a living enemy")?;
        verdict(!play.switched.contains(&field), "locked out of a shut room")?;
        play.touch(inside);
        play.kill_all();
        play.touch(behind);
        play.wait(5 * 60 * 60);
        verdict(
            !play.switched.contains(&field) && play.opened.contains(&gate),
            "shut again after the way back in",
        )?;

        let mut play = start();
        play.kill_all();
        verdict(play.opened.contains(&gate), "the way on stays shut")?;
        play.touch(behind);
        verdict(!play.switched.contains(&field), "the way back stays shut")?;

        let mut play = Play::new(zones);
        play.kill_all();
        play.touch(inside);
        play.wait(5 * 60 * 60);
        verdict(
            !play.switched.contains(&field) && play.opened.contains(&gate),
            "locked out after a fight from the door",
        )?;
    }
    Ok(rooms)
}

fn spread(mut values: Vec<f64>) -> String {
    values.sort_by(f64::total_cmp);
    let at = |part: f64| {
        let i = (values.len().max(1) - 1) as f64 * part;
        values.get(i as usize).copied().unwrap_or(f64::NAN)
    };
    let shown = [0.0, 0.1, 0.5, 0.9, 1.0].map(|p| format!("{:.2}", at(p)));
    shown.join(" ")
}

fn survey(first: u32, seeds: u32, floors: u32, threads: usize) -> Survey {
    let next = AtomicU32::new(0);
    let out = Mutex::new(Survey::default());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= seeds * floors || !out.lock().unwrap().lost.is_empty() {
                        break;
                    }
                    let seed = (first + i / floors).wrapping_mul(0x9e37_79b9);
                    let floor = i % floors + 1;
                    let begun = Instant::now();
                    let made = floor_files(seed, floor);
                    let took = begun.elapsed().as_secs_f64();
                    let mut reasons = Vec::new();
                    let again = (0..12).find_map(|attempt| {
                        let tried = floor_attempt(seed, floor, attempt);
                        tried.map_err(|e| reasons.push(e)).ok()
                    });
                    let same = again.as_ref() == made.as_ref().ok();
                    let map = made.as_ref().ok().map(|files| read_files(files).unwrap());
                    let numbers = map.as_ref().map(measure);
                    let shut = map.as_ref().map_or(Ok(0), shut_rooms);
                    let problems = map.as_ref().map_or_else(Vec::new, check);
                    let mut out = out.lock().unwrap();
                    out.seconds.push(took);
                    if !same {
                        out.changed.push((seed, floor));
                    }
                    for reason in reasons {
                        let short: String = reason
                            .chars()
                            .filter(|c| !c.is_ascii_digit())
                            .take(110)
                            .collect();
                        *out.refused.entry(short).or_default() += 1;
                    }
                    if let Err(reason) = &made {
                        out.lost.push((seed, floor, reason.clone()));
                    }
                    match shut {
                        Ok(rooms) => out.shut += rooms,
                        Err(reason) => out.lost.push((seed, floor, reason)),
                    }
                    for problem in problems {
                        if problem.weight == Weight::Error {
                            out.lost.push((seed, floor, problem.message.clone()));
                        }
                        *out.warned.entry(problem.code.to_owned()).or_default() += 1;
                    }
                    if let Some(numbers) = numbers {
                        let of = |path| numbers.pointer(path).and_then(serde_json::Value::as_f64);
                        out.route.extend(of("/walk/route_seconds"));
                        out.triangles.extend(of("/counts/triangles"));
                    }
                    let done = out.seconds.len();
                    if done.is_multiple_of(200) {
                        let again: u32 = out.refused.values().sum();
                        let (lost, changed) = (out.lost.len(), out.changed.len());
                        println!("{done} floors, {lost} lost, {changed} changed, {again} attempts refused");
                    }
                }
            });
        }
    });
    out.into_inner().unwrap()
}

#[test]
fn floors_can_be_finished_and_stay_the_same() {
    let found = survey(0, 2, 5, 5);
    assert_eq!(found.lost, []);
    assert_eq!(found.changed, []);
    assert!(found.shut > 0);
}

#[test]
#[ignore = "thousands of floors, some minutes"]
fn many_floors() {
    let wanted = |name: &str, usual: u32| {
        let set = std::env::var(name).ok();
        set.and_then(|v| v.parse().ok()).unwrap_or(usual)
    };
    let found = survey(
        wanted("FIRST", 0),
        wanted("SEEDS", 120),
        wanted("FLOORS", 26),
        wanted("THREADS", 16) as usize,
    );
    println!("shut rooms {}", found.shut);
    println!("refused {:#?}", found.refused);
    println!("warned {:#?}", found.warned);
    println!("seconds {}", spread(found.seconds));
    println!("route {}", spread(found.route));
    println!("triangles {}", spread(found.triangles));
    assert_eq!(found.lost, []);
    assert_eq!(found.changed, []);
}
