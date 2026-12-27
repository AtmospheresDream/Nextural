#![allow(clippy::unwrap_used)]

use nxmap::{Image, Plan, check, measure, read_map, write_map};
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const SLOWEST: Duration = Duration::from_secs(20);

struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

fn bent(dice: &mut Dice, data: &[u8]) -> Vec<u8> {
    const WORDS: [u32; 14] = [
        0,
        1,
        2,
        0x7f,
        0xffff,
        0x7fff_ffff,
        0x8000_0000,
        u32::MAX,
        0x7f80_0000,
        0xff80_0000,
        0x7fc0_0000,
        0x7f7f_ffff,
        0x4700_0000,
        0x0080_0000,
    ];
    const TEXTS: [&str; 16] = [
        "nan",
        "inf",
        "-inf",
        "1e38",
        "-1e38",
        "4294967295",
        "-1",
        "0",
        "9223372036854775807",
        "\"",
        "<zone ",
        "/>",
        "&amp;",
        "vator",
        "keydoor_red",
        "start",
    ];
    let mut out = data.to_vec();
    for _ in 0..=dice.below(6) {
        if out.is_empty() {
            break;
        }
        let at = dice.below(out.len());
        match dice.below(8) {
            0 => out[at] ^= 1 << dice.below(8),
            1 => out[at] = dice.next() as u8,
            2 => out.truncate(at),
            3 => {
                let at = at & !3;
                let word = WORDS[dice.below(WORDS.len())].to_le_bytes();
                for (byte, new) in out[at..].iter_mut().zip(word) {
                    *byte = new;
                }
            }
            4 => {
                let end = (at + dice.below(64)).min(out.len());
                let part = out[at..end].to_vec();
                let to = dice.below(out.len());
                out.splice(to..to, part);
            }
            5 => {
                let end = (at + dice.below(64)).min(out.len());
                out.drain(at..end);
            }
            6 => {
                let quotes: Vec<usize> = (0..out.len()).filter(|&i| out[i] == b'"').collect();
                if let [first, .., last] = quotes[..]
                    && first < last
                {
                    let pick = dice.below(quotes.len() - 1);
                    let text = TEXTS[dice.below(TEXTS.len())].bytes();
                    out.splice(quotes[pick] + 1..quotes[pick + 1], text);
                }
            }
            _ => {
                let word = (dice.below(4096) as f32 * 16.0 - 32_768.0).to_le_bytes();
                for (byte, new) in out[at & !3..].iter_mut().zip(word) {
                    *byte = new;
                }
            }
        }
    }
    out
}

fn built(name: &str, plan: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(plan);
    let text = fs::read_to_string(file).unwrap();
    let plan = Plan::from_json(&serde_json::from_str(&text).unwrap()).unwrap();
    write_map(&plan, &dir).unwrap();
    dir
}

#[test]
fn only_plain_pictures_beside_the_level_are_opened() {
    let folder = built("pictures", "two_rooms/plan.json");
    let map = || read_map(&folder).unwrap();
    let skin = map().surfaces[0].skin.clone();
    let picture = |grey: u8| {
        Image {
            width: 8,
            height: 8,
            pixels: vec![[grey; 4]; 64],
        }
        .encode()
    };
    let shade = |skin: &str| {
        let mut map = map();
        map.surfaces[0].skin = skin.to_owned();
        let name = skin.to_ascii_lowercase();
        map.shaded(&BTreeMap::new()).shades.get(&name).copied()
    };
    let own = folder.join(format!("{skin}.png"));
    fs::write(&own, picture(200)).unwrap();
    assert!(shade(&skin).is_some());
    let outside = folder.with_file_name("outside.png");
    fs::write(&outside, picture(200)).unwrap();
    let whole = outside.with_extension("");
    for name in ["../outside", whole.to_str().unwrap()] {
        assert_eq!(shade(name), None, "{name}");
    }
    let started = Instant::now();
    fs::File::create(&own).unwrap().set_len(1 << 40).unwrap();
    assert_eq!(shade(&skin), None);
    #[cfg(unix)]
    for target in [Path::new("/dev/zero"), &outside] {
        fs::remove_file(&own).unwrap();
        std::os::unix::fs::symlink(target, &own).unwrap();
        assert_eq!(shade(&skin), None);
    }
    assert!(started.elapsed() < SLOWEST);
}

#[test]
fn hostile_levels_are_read_without_a_crash() {
    let seconds = std::env::var("NX_FUZZ_SECONDS").ok();
    let seconds = seconds.and_then(|v| v.parse().ok()).unwrap_or(3);
    let end = Instant::now() + Duration::from_secs(seconds);
    let seed = std::env::var("NX_FUZZ_SEED").ok();
    let seed: u64 = seed.and_then(|v| v.parse().ok()).unwrap_or(24_122_026);
    std::panic::set_hook(Box::new(|_| {}));
    let runs: Vec<(usize, Vec<String>)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..4u64)
            .map(|worker| scope.spawn(move || hunt(worker, seed, end)))
            .collect();
        workers.into_iter().map(|w| w.join().unwrap()).collect()
    });
    let _ = std::panic::take_hook();
    let count: usize = runs.iter().map(|r| r.0).sum();
    let faults: Vec<&String> = runs.iter().flat_map(|r| &r.1).collect();
    println!("{count} broken levels, {} faults", faults.len());
    assert!(count > 0);
    assert!(faults.is_empty(), "{faults:#?}");
}

fn hunt(worker: u64, seed: u64, end: Instant) -> (usize, Vec<String>) {
    let plan = ["two_rooms/plan.json", "two_rooms/parts.json"][worker as usize % 2];
    let whole = built(&format!("whole_{worker}"), plan);
    let broken = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("broken_{worker}"));
    let _ = fs::remove_dir_all(&broken);
    fs::create_dir_all(&broken).unwrap();
    let mut files: Vec<(String, Vec<u8>)> = fs::read_dir(&whole)
        .unwrap()
        .map(|e| e.unwrap().path())
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            (name, fs::read(&p).unwrap())
        })
        .collect();
    files.sort();
    let mut dice = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (worker + 1));
    let (mut count, mut faults) = (0, Vec::new());
    while Instant::now() < end && faults.len() < 5 {
        for (name, data) in &files {
            fs::write(broken.join(name), data).unwrap();
        }
        let mut changed = Vec::new();
        for _ in 0..=dice.below(2) {
            let (name, data) = &files[dice.below(files.len())];
            fs::write(broken.join(name), bent(&mut dice, data)).unwrap();
            changed.push(name.as_str());
        }
        let begin = Instant::now();
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            if let Ok(map) = read_map(&broken) {
                let _ = check(&map);
                let _ = measure(&map);
            }
        }));
        count += 1;
        let took = begin.elapsed();
        if outcome.is_err() || took > SLOWEST {
            let keep = Path::new(env!("CARGO_TARGET_TMPDIR"))
                .join(format!("fault_{worker}_{}", faults.len()));
            let _ = fs::remove_dir_all(&keep);
            fs::create_dir_all(&keep).unwrap();
            for (name, _) in &files {
                fs::copy(broken.join(name), keep.join(name)).unwrap();
            }
            let what = if outcome.is_err() {
                "a panic"
            } else {
                "too slow"
            };
            faults.push(format!(
                "{what} after {:.1} s, changed {changed:?}, kept as fault_{worker}_{}",
                took.as_secs_f32(),
                faults.len()
            ));
        }
    }
    (count, faults)
}

#[test]
fn a_plan_with_thousands_of_pictures_is_refused_before_they_are_painted() {
    let row = json!({"name": "wet", "kind": "fall"});
    let plan = json!({"pictures": vec![row; 4000]});
    assert_eq!(nxmap::painted(&plan).len(), 64);
    let found = nxmap::geometry(&plan).problems;
    assert!(
        found
            .iter()
            .any(|p| p.message.contains("at most 64 pictures"))
    );
}

#[test]
fn a_long_list_of_names_is_read_once_for_all_scripts() {
    let row = |i: usize| {
        format!(
            "[\"Gate {i}\"] = {{ kind = \"xPathDest\", tag = {} }},\n",
            i + 1
        )
    };
    let names: String = (0..40_000).map(row).collect();
    let script = format!(
        "map.thing(\"Gate 7\"):open()\n{}",
        "-- words \"and\" more\n".repeat(50_000)
    );
    let all = [
        ("scripts/names/a.luau", &*names),
        ("scripts/a.luau", &*script),
    ];
    let since = std::time::Instant::now();
    assert_eq!(nxmap::told_in(&all, "a"), [8].into());
    assert!(since.elapsed().as_millis() < 500);
}
