use crate::live::{self, Body, bodies};
use crate::plan::{Class, Place, mend, rows};
use crate::window::Waker;
use nxmap::{Problem, Stuff, Weight};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

type Edge = [[f32; 3]; 2];
type Asked = (Result<Arc<Value>, String>, Vec<String>, BTreeSet<i64>);

#[derive(Clone)]
pub struct Room {
    pub name: String,
    pub min: [f64; 3],
    pub max: [f64; 3],
}

#[derive(Clone, Default)]
pub struct Seen {
    pub fault: Option<String>,
    pub rooms: Vec<Room>,
    pub lines: Vec<[[f32; 3]; 2]>,
    pub fill: Vec<[[f32; 3]; 3]>,
    pub ways: Vec<[[f32; 3]; 3]>,
    pub doors: Vec<[[f64; 3]; 2]>,
    pub enemies: Vec<[f64; 3]>,
    pub kinds: Vec<String>,
    pub start: Option<[f64; 3]>,
    pub exit: Option<([f64; 3], Place)>,
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub problems: Vec<Problem>,
    pub words: String,
    pub checked: bool,
}

impl Seen {
    pub fn worst(&self) -> Option<&Problem> {
        let bad = |p: &&Problem| p.weight == Weight::Error;
        self.problems
            .iter()
            .find(bad)
            .or_else(|| self.problems.first())
    }

    pub fn is_bad(&self) -> bool {
        self.fault.is_some() || self.worst().is_some_and(|p| p.weight == Weight::Error)
    }

    pub fn room_at(&self, at: [f64; 3]) -> &str {
        let holds = |r: &&Room| (0..3).all(|i| at[i] >= r.min[i] - 8.0 && at[i] <= r.max[i] + 8.0);
        let size = |r: &&Room| (0..3).map(|i| r.max[i] - r.min[i]).product::<f64>();
        let rooms = self.rooms.iter().filter(holds);
        let room = rooms.min_by(|a, b| size(a).total_cmp(&size(b)));
        room.map_or("", |r| &r.name)
    }
}

pub struct Ask {
    pub file: String,
    pub plan: Result<Arc<Value>, String>,
    pub own: Vec<String>,
    pub sent: BTreeSet<i64>,
}

fn exit(plan: &Value, all: &[Body]) -> Option<([f64; 3], Place)> {
    let place = Place::whole("exit");
    let body = all.iter().find(|b| b.place == place).map(Body::middle);
    let own = rows::row(plan, &place)?;
    let at = body.or_else(|| rows::numbers::<3>(own.get("at")));
    if let Some(at) = at {
        return Some((at, place));
    }
    let tag = own.get("tag").and_then(Value::as_i64)?;
    let sends = |b: &&Body| {
        let row = rows::row(plan, &b.place);
        row.and_then(|r| r.get("sends")?.as_i64()) == Some(tag)
    };
    all.iter().find(sends).map(|b| (b.middle(), b.place))
}

fn outline(fill: &[[[f32; 3]; 3]]) -> Vec<[[f32; 3]; 2]> {
    let mut edges: HashMap<[[i32; 2]; 2], (Edge, usize)> = HashMap::new();
    for [a, b, c] in fill {
        let turn = (b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0]);
        if turn < 1.0 {
            continue;
        }
        for line in [[*a, *b], [*b, *c], [*c, *a]] {
            let mut key = line.map(|p| [p[0], p[2]].map(|v| (v * 4.0).round() as i32));
            key.sort_unstable();
            edges.entry(key).or_insert((line, 0)).1 += 1;
        }
    }
    let once = edges.into_values().filter(|e| e.1 == 1);
    once.map(|e| e.0).collect()
}

const BROKEN: &str = "This map cannot be read since the last change. Undo takes it back.";

pub fn check(
    plan: &Value,
    sent: &BTreeSet<i64>,
    own: &[String],
    stock: &[String],
) -> Result<Vec<Problem>, String> {
    let mut known = stock.to_vec();
    if !known.is_empty() {
        known.extend_from_slice(own);
    }
    let look = || live::faults(plan, sent, &known);
    catch_unwind(AssertUnwindSafe(look)).map_err(|_| BROKEN.into())
}

pub fn look(plan: &Value) -> Seen {
    let mut out = Seen::default();
    let shape = || {
        let geometry = nxmap::geometry(plan);
        (bodies(plan, &geometry), geometry)
    };
    let Ok((all, geometry)) = catch_unwind(AssertUnwindSafe(shape)) else {
        out.fault = Some(BROKEN.into());
        return out;
    };
    let small = |p: &[f64; 3]| p.map(|v| v as f32);
    let ways = geometry.solids.iter().filter(|s| s.stuff == Stuff::Air);
    for face in ways
        .filter(|s| s.place.list == "doors")
        .flat_map(|s| &s.faces)
    {
        for i in 2..face.len() {
            out.ways.push([&face[0], &face[i - 1], &face[i]].map(small));
        }
    }
    for body in &all {
        match body.class {
            Class::Room
                if matches!(body.place.list, "rooms" | "corridors" | "tunnels" | "pits") =>
            {
                let row = rows::row(plan, &body.place);
                out.rooms.push(Room {
                    name: row.map_or("", |r| rows::word(r, "name")).into(),
                    min: body.min,
                    max: body.max,
                });
                out.lines.extend(outline(&body.fill));
                out.fill.extend(&body.fill);
            }
            Class::Door if body.place.list == "doors" => out.doors.push([body.min, body.max]),
            Class::Enemy => {
                out.enemies.push(body.middle());
                let row = rows::row(plan, &body.place);
                let kind = row.map_or("", |r| rows::word(r, "kind"));
                if !out.kinds.iter().any(|k| k == kind) {
                    out.kinds.push(kind.into());
                }
            }
            _ => {}
        }
    }
    let limits = crate::view::around(all.iter().filter(|b| b.class == Class::Room));
    (out.min, out.max) = limits.unwrap_or(([-256.0; 3], [256.0; 3]));
    let start = rows::row(plan, &Place::whole("start"));
    out.start = start.and_then(|s| rows::numbers::<3>(s.get("at")));
    out.exit = exit(plan, &all);
    out
}

type Answer = (String, Arc<Seen>);

#[derive(Default)]
pub struct Survey {
    worker: Option<(Sender<Ask>, Receiver<Answer>)>,
    asked: HashMap<String, Asked>,
    game: Option<PathBuf>,
    pub seen: HashMap<String, Arc<Seen>>,
}

impl Survey {
    pub fn ask(&mut self, ask: Ask, game: Option<&PathBuf>) {
        if self.game.as_ref() != game {
            self.game = game.cloned();
            self.worker = None;
            self.asked.clear();
        }
        let same = |old: &Asked| {
            old.1 == ask.own
                && old.2 == ask.sent
                && match (&old.0, &ask.plan) {
                    (Ok(a), Ok(b)) => Arc::ptr_eq(a, b) || a == b,
                    (a, b) => a == b,
                }
        };
        if self.asked.get(&ask.file).is_some_and(same) {
            return;
        }
        let known = (ask.plan.clone(), ask.own.clone(), ask.sent.clone());
        self.asked.insert(ask.file.clone(), known);
        let game = game.cloned();
        let (orders, _) = self.worker.get_or_insert_with(|| {
            let (orders, inbox) = channel::<Ask>();
            let (send, answers) = channel();
            let run = move || {
                let stock = game.and_then(|g| nxmap::stock_textures(&g).ok());
                let stock = stock.unwrap_or_default();
                let mut left: Vec<(Ask, Arc<Value>, Seen)> = vec![];
                let tell = |file: &str, seen: Seen| {
                    let _ = send.send((file.to_owned(), Arc::new(seen)));
                    Waker.wake();
                };
                loop {
                    let next = if left.is_empty() {
                        inbox.recv().ok()
                    } else {
                        inbox.try_recv().ok()
                    };
                    if let Some(ask) = next {
                        left.retain(|l| l.0.file != ask.file);
                        match ask.plan.clone() {
                            Ok(plan) => {
                                let seen = look(&plan);
                                tell(&ask.file, seen.clone());
                                left.push((ask, plan, seen));
                            }
                            Err(why) => {
                                let fault = Some(why);
                                tell(
                                    &ask.file,
                                    Seen {
                                        fault,
                                        checked: true,
                                        ..Seen::default()
                                    },
                                );
                            }
                        }
                        continue;
                    }
                    if left.is_empty() {
                        return;
                    }
                    let (ask, plan, mut seen) = left.remove(0);
                    match check(&plan, &ask.sent, &ask.own, &stock) {
                        Ok(problems) => {
                            seen.problems = problems;
                            let words = seen.worst().map(|p| mend::sentence(&plan, p));
                            seen.words = words.unwrap_or_default();
                        }
                        Err(why) => seen.fault = Some(why),
                    }
                    seen.checked = true;
                    tell(&ask.file, seen);
                }
            };
            let thread = std::thread::Builder::new().name("survey".into());
            let _ = thread.spawn(run);
            (orders, answers)
        });
        if let Some(seen) = self.seen.get_mut(&ask.file) {
            Arc::make_mut(seen).checked = false;
        }
        let _ = orders.send(ask);
    }

    pub fn take(&mut self, files: &[String]) -> bool {
        let mut fresh = false;
        if let Some((_, answers)) = &self.worker {
            for (file, seen) in answers.try_iter() {
                self.seen.insert(file, seen);
                fresh = true;
            }
        }
        if self.asked.keys().any(|f| !files.contains(f)) {
            self.asked.retain(|f, _| files.contains(f));
            self.seen.retain(|f, _| files.contains(f));
        }
        fresh
    }

    pub fn is_busy(&self) -> bool {
        let done = |file| self.seen.get(file).is_some_and(|s: &Arc<Seen>| s.checked);
        !self.asked.keys().all(done)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn two_halves_of_a_floor_have_one_outline() {
        let p = |x: f32, z: f32| [x, 0.0, z];
        let (a, b, c, d) = (p(0.0, 0.0), p(8.0, 0.0), p(8.0, 8.0), p(0.0, 8.0));
        let lines = outline(&[[a, b, c], [a, c, d], [c, b, a]]);
        assert_eq!(lines.len(), 4);
        assert!(!lines.contains(&[a, c]) && !lines.contains(&[c, a]));
    }

    #[test]
    fn a_map_is_seen_from_above_with_its_ways_in_and_out() {
        let text = include_str!("../../../examples/two_rooms/plan.json");
        let plan: Value = serde_json::from_str(text).unwrap();
        let mut seen = look(&plan);
        seen.problems = check(&plan, &BTreeSet::new(), &[], &[]).unwrap();
        assert!(seen.fault.is_none());
        assert!(seen.rooms.iter().any(|r| r.name == "vault"));
        assert!(!seen.enemies.is_empty() && !seen.doors.is_empty());
        let start = seen.start.unwrap();
        assert!(!seen.room_at(start).is_empty());
        assert!(seen.exit.is_some());
        assert!(seen.min[0] < seen.max[0] && !seen.lines.is_empty());
        assert!(!seen.is_bad(), "{:?}", seen.problems);
        assert!(look(&Value::Null).rooms.is_empty());
    }
}
