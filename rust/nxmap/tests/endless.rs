#![allow(clippy::unwrap_used)]

use nxmap::endless::{floor_attempt, floor_files};
use nxmap::{Weight, check, measure, read_files};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

#[derive(Default)]
struct Survey {
    refused: BTreeMap<String, u32>,
    warned: BTreeMap<String, u32>,
    lost: Vec<(u32, u32, String)>,
    changed: Vec<(u32, u32)>,
    seconds: Vec<f64>,
    route: Vec<f64>,
    triangles: Vec<f64>,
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

fn survey(seeds: u32, floors: u32, threads: usize) -> Survey {
    let next = AtomicU32::new(0);
    let out = Mutex::new(Survey::default());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= seeds * floors {
                        break;
                    }
                    let (seed, floor) = ((i / floors).wrapping_mul(0x9e37_79b9), i % floors + 1);
                    let begun = Instant::now();
                    let made = floor_files(seed, floor);
                    let took = begun.elapsed().as_secs_f64();
                    let mut reasons = Vec::new();
                    for attempt in 0..12 {
                        match floor_attempt(seed, floor, attempt) {
                            Ok(_) => break,
                            Err(e) => reasons.push(e),
                        }
                    }
                    let same = floor_files(seed, floor) == made;
                    let map = made.as_ref().ok().map(|files| read_files(files).unwrap());
                    let numbers = map.as_ref().map(measure);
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
                    for problem in map.iter().flat_map(check) {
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
                }
            });
        }
    });
    out.into_inner().unwrap()
}

#[test]
fn floors_can_be_finished_and_stay_the_same() {
    let found = survey(2, 5, 5);
    assert_eq!(found.lost, []);
    assert_eq!(found.changed, []);
}

#[test]
#[ignore = "thousands of floors, some minutes"]
fn many_floors() {
    let wanted = |name: &str, usual: u32| {
        let set = std::env::var(name).ok();
        set.and_then(|v| v.parse().ok()).unwrap_or(usual)
    };
    let found = survey(
        wanted("SEEDS", 120),
        wanted("FLOORS", 26),
        wanted("THREADS", 16) as usize,
    );
    println!("refused {:#?}", found.refused);
    println!("warned {:#?}", found.warned);
    println!("seconds {}", spread(found.seconds));
    println!("route {}", spread(found.route));
    println!("triangles {}", spread(found.triangles));
    assert_eq!(found.lost, []);
    assert_eq!(found.changed, []);
}
