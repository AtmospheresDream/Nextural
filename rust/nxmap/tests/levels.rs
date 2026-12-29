#![allow(clippy::unwrap_used)]

use nxmap::{
    Act, By, Map, Need, Pace, Plan, Routes, Weight, check, check_textures, feeders, measure,
    measure_stock, read_map, write_map,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn read(name: &str) -> Value {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/two_rooms");
    let plan = folder.join(name);
    serde_json::from_str(&fs::read_to_string(plan).unwrap()).unwrap()
}

fn example() -> Value {
    read("plan.json")
}

fn build(name: &str, plan: &Value) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    write_map(&Plan::from_json(plan).unwrap(), &dir).unwrap();
    dir
}

fn codes(map: &Map) -> BTreeSet<&'static str> {
    check(map).iter().map(|p| p.code).collect()
}

fn add(plan: &mut Value, list: &str, item: Value) {
    let plan = plan.as_object_mut().unwrap();
    let list = plan.entry(list).or_insert_with(|| json!([]));
    list.as_array_mut().unwrap().push(item);
}

#[test]
fn setbgm_uses_the_game_name() {
    let mut plan = example();
    for name in ["ember__theme", "zortch88", "@music/theme"] {
        add(
            &mut plan,
            "actors",
            json!({"kind":"setbgm","at":[0,0,0],"tag":8,"set":{"wname":name}}),
        );
    }
    let map = read_map(&build("map_music", &plan)).unwrap();
    let issues = check(&map);
    let mut warnings = issues.iter().filter(|p| p.code == "setbgm-name");
    assert!(warnings.next().unwrap().message.contains("mod_id__track"));
    assert!(warnings.next().is_none());
}

#[test]
fn a_built_level_reads_back_as_planned() {
    let dir = build("map_sound", &example());
    let map = read_map(&dir).unwrap();
    assert!(map.faults.is_empty(), "{:?}", map.faults);
    assert_eq!(check(&map), []);
    let stats = measure(&map);
    let same = [
        ("/doors/openings", 1.0),
        ("/doors/width/median", 256.0),
        ("/doors/height/median", 256.0),
        ("/doors/thickness/median", 32.0),
        ("/stairs/flights", 1.0),
        ("/stairs/rise/median", 32.0),
        ("/stairs/run/median", 48.0),
        ("/stairs/steps/median", 8.0),
        ("/stairs/width/median", 512.0),
        ("/rooms/count", 2.0),
        ("/enemies/count", 3.0),
        ("/supplies/rounds/shells", 60.0),
        ("/supplies/health", 120.0),
        ("/counts/lights", 5.0),
    ];
    for (path, value) in same {
        assert_eq!(
            stats.pointer(path).and_then(Value::as_f64),
            Some(value),
            "{path}"
        );
    }
    let route = stats["walk"]["route"].as_f64().unwrap();
    assert!((2_900.0..3_300.0).contains(&route), "{route}");
    let light = stats["light"]["floors"]["median"].as_f64().unwrap();
    assert!((0.3..0.9).contains(&light), "{light}");
}

#[test]
fn an_enemy_without_a_skill_mask_appears_on_every_difficulty() {
    let mut plan = example();
    plan["actors"] = json!([{"kind": "beast_brute", "at": [0, 0, 900]}]);
    let dir = build("map_default_skill", &plan);
    let file = dir.join("map.zone");
    let rows = fs::read_to_string(&file).unwrap();
    fs::write(&file, rows.replace("skill=\"255\"", "")).unwrap();
    let map = read_map(&dir).unwrap();
    let brute = map.zones.iter().find(|z| z.kind == "beast_brute").unwrap();
    assert_eq!(brute.text("skill"), "");
    let stats = measure(&map);
    let shares = &stats["enemies"]["share_on"];
    assert_eq!(shares["visitor"], 1.0);
    assert_eq!(shares["maxed"], 1.0);
}

#[test]
fn a_fight_only_on_not_that_maxed_counts_for_ammunition() {
    let mut plan = example();
    plan["actors"] = json!([
        {"kind": "beast_brute", "at": [-200, 0, 900], "skill": 128},
        {"kind": "beast_brute", "at": [0, 0, 900], "skill": 128},
        {"kind": "beast_brute", "at": [200, 0, 900], "skill": 128}
    ]);
    let map = read_map(&build("map_last_skill", &plan)).unwrap();
    let stats = measure(&map);
    assert_eq!(stats["enemies"]["share_on"]["maxed"], 0.0);
    assert_eq!(stats["enemies"]["share_on"]["not_that_maxed"], 1.0);
    assert!(codes(&map).contains("ammo-short"));
}

#[test]
fn an_interrupted_build_does_not_block_the_next_one() {
    let game = Path::new(env!("CARGO_TARGET_TMPDIR")).join("interrupted");
    let dir = build("interrupted/custom/map_yard", &example());
    let pending = dir.join(".nxmap-build");
    fs::create_dir(&pending).unwrap();
    fs::write(pending.join("0"), "unfinished mesh").unwrap();
    fs::write(pending.join("3"), "unfinished light").unwrap();
    let plan = Plan::from_json(&read("parts.json")).unwrap();
    write_map(&plan, &dir).unwrap();
    assert!(!pending.exists());
    assert_eq!(nxmap::stock_maps(&game).unwrap().len(), 1);
    assert_eq!(check(&read_map(&dir).unwrap()), []);
    for (name, bytes) in nxmap::map_files(&plan).unwrap() {
        assert!(fs::read(dir.join(name)).unwrap() == bytes, "{name}");
    }
}

#[test]
fn a_rebuild_leaves_unrelated_work_alone() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("map_notes");
    let pending = dir.join(".nxmap-build");
    fs::create_dir_all(&pending).unwrap();
    let notes = pending.join("notes.txt");
    fs::write(&notes, "keep this").unwrap();
    write_map(&Plan::from_json(&example()).unwrap(), &dir).unwrap();
    assert_eq!(fs::read_to_string(notes).unwrap(), "keep this");
}

#[test]
fn two_builds_leave_one_complete_level() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("map_together");
    let _ = fs::remove_dir_all(&dir);
    let plans = [("plan.json", [1, 0, 0]), ("parts.json", [0, 1, 0])].map(|(name, colour)| {
        let mut value = read(name);
        value["draft"] = json!(true);
        for i in 0..4 {
            add(
                &mut value,
                "pictures",
                json!({"name": format!("foam{i}"), "kind": "fall", "bright": colour}),
            );
        }
        Plan::from_json(&value).unwrap()
    });
    let start = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        for plan in &plans {
            scope.spawn(|| {
                start.wait();
                write_map(plan, &dir).unwrap();
            });
        }
    });
    let matches = |plan: &Plan| {
        let files = nxmap::map_files(plan).unwrap();
        files
            .into_iter()
            .map(|(name, data)| (name.to_owned(), data))
            .chain(nxmap::pictures(plan))
            .all(|(name, bytes)| fs::read(dir.join(name)).unwrap() == bytes)
    };
    assert!(plans.iter().any(matches));
    assert_eq!(fs::read_dir(dir).unwrap().count(), 11);
}

#[test]
fn a_blocked_picture_leaves_the_previous_level_alone() {
    let dir = build("map_blocked", &example());
    let mesh = dir.join("map.mdx4");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&mesh, fs::Permissions::from_mode(0o600)).unwrap();
    }
    let permissions = fs::metadata(&mesh).unwrap().permissions();
    let before = fs::read(&mesh).unwrap();
    fs::create_dir(dir.join("foam.png")).unwrap();
    let mut plan = read("parts.json");
    add(
        &mut plan,
        "pictures",
        json!({"name": "foam", "kind": "fall"}),
    );
    let error = write_map(&Plan::from_json(&plan).unwrap(), &dir).unwrap_err();
    assert!(fs::read(&mesh).unwrap() == before, "the old mesh changed");
    assert!(error.contains("foam.png"), "{error}");
    fs::remove_dir(dir.join("foam.png")).unwrap();
    write_map(&Plan::from_json(&plan).unwrap(), &dir).unwrap();
    assert_eq!(fs::metadata(&mesh).unwrap().permissions(), permissions);
    assert!(dir.join("foam.png").is_file());
    assert_eq!(check(&read_map(&dir).unwrap()), []);
}

#[cfg(unix)]
#[test]
fn a_rebuild_does_not_write_through_a_link() {
    let dir = build("map_link", &example());
    let notes = dir.join("notes.txt");
    fs::write(&notes, "keep this").unwrap();
    let zones = dir.join("map.zone");
    fs::remove_file(&zones).unwrap();
    std::os::unix::fs::symlink(&notes, zones).unwrap();
    let result = write_map(&Plan::from_json(&example()).unwrap(), &dir);
    assert!(
        fs::read_to_string(notes).unwrap() == "keep this",
        "notes changed"
    );
    assert!(result.unwrap_err().contains("map.zone"));
}

#[test]
fn every_part_of_a_plan_builds() {
    let map = read_map(&build("map_parts", &read("parts.json"))).unwrap();
    assert_eq!(check(&map), []);
    let stats = measure(&map);
    let same = [
        ("/rooms/count", 4.0),
        ("/stairs/steps/median", 6.0),
        ("/counts/movers", 4.0),
        ("/counts/triggers", 1.0),
        ("/counts/secrets", 1.0),
    ];
    for (path, value) in same {
        assert_eq!(
            stats.pointer(path).and_then(Value::as_f64),
            Some(value),
            "{path}"
        );
    }
}

#[test]
fn a_level_in_an_archive_reads_like_the_folder() {
    let dir = build("map_packed", &example());
    let archive = pack(&dir);
    let packed = read_map(&archive.join("levels/map_packed")).unwrap();
    assert_eq!(measure(&packed), measure(&read_map(&dir).unwrap()));
}

#[test]
fn two_readers_can_share_a_level_archive() {
    let dir = build("shared_archive", &example());
    let archive = nxmap::Archive::open(&pack(&dir)).unwrap();
    let start = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        for file in ["map.mdx4", "lmap_big.png"] {
            let (archive, start) = (&archive, &start);
            let body = fs::read(dir.join(file)).unwrap();
            scope.spawn(move || {
                let name = format!("levels/map_packed/{file}");
                start.wait();
                for _ in 0..64 {
                    let read = archive.read(&name).unwrap();
                    assert!(read == body, "wrong bytes for {name}");
                }
            });
        }
    });
}

fn pack(dir: &Path) -> PathBuf {
    let archive = dir.with_extension("dat");
    let (mut data, mut table, mut count) = (Vec::new(), Vec::new(), 0u16);
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let body = fs::read(&path).unwrap();
        let name = format!(
            "levels/map_packed/{}",
            path.file_name().unwrap().to_str().unwrap()
        );
        let size = (body.len() as u32).to_le_bytes();
        let start = (data.len() as u32).to_le_bytes();
        let fixed = [
            &[0; 14][..],
            &size,
            &size,
            &(name.len() as u16).to_le_bytes(),
            &[0; 2],
        ];
        let fixed = fixed.concat();
        data.extend([b"PK\x03\x04", &fixed[..], name.as_bytes(), &body].concat());
        table.extend(
            [
                b"PK\x01\x02\0\0",
                &fixed[..],
                &[0; 10],
                &start,
                name.as_bytes(),
            ]
            .concat(),
        );
        count += 1;
    }
    let start = (data.len() as u32).to_le_bytes();
    let size = (table.len() as u32).to_le_bytes();
    let count = count.to_le_bytes();
    data.extend(&table);
    data.extend(
        [
            b"PK\x05\x06\0\0\0\0",
            &count[..],
            &count,
            &size,
            &start,
            &[0; 2],
        ]
        .concat(),
    );
    fs::write(&archive, data).unwrap();
    archive
}

#[test]
fn check_names_each_problem() {
    let mut cases: Vec<(&str, Weight, Value)> = Vec::new();
    let mut case = |code, weight, change: &dyn Fn(&mut Value)| {
        let mut plan = example();
        change(&mut plan);
        cases.push((code, weight, plan));
    };
    use Weight::{Error, Warning};
    case("exit-unreachable", Error, &|p| {
        add(
            p,
            "blocks",
            json!({"min": [-896, 0, -600], "max": [896, 832, -500]}),
        );
    });
    case("exit-unreachable", Error, &|p| {
        p["doors"] = json!([]);
        add(
            p,
            "movers",
            json!({"kind": "destpathvator_trig", "tag": 21, "min": [-128, 0, -48], "max": [128, 256, -16],
                   "path": [{"by": [0, 250, 0], "seconds": 1}]}),
        );
        add(
            p,
            "triggers",
            json!({"kind": "trig", "min": [-100, 0, 100], "max": [100, 100, 200], "sends": 21}),
        );
    });
    case("door-narrow", Warning, &|p| {
        add(
            p,
            "blocks",
            json!({"min": [-128, 0, -64], "max": [-20, 256, 0]}),
        );
        add(
            p,
            "blocks",
            json!({"min": [20, 0, -64], "max": [128, 256, 0]}),
        );
    });
    case("door-low", Warning, &|p| {
        add(
            p,
            "blocks",
            json!({"min": [-128, 80, -64], "max": [128, 256, 0]}),
        );
    });
    case("tag-unheard", Warning, &|p| {
        add(
            p,
            "actors",
            json!({"kind": "beast_hollow", "at": [0, 0, 700], "sends": 77}),
        );
    });
    case("exit-locked", Error, &|p| p["exit"]["tag"] = json!(78));
    case("thing-unreachable", Warning, &|p| {
        add(
            p,
            "rooms",
            json!({"name": "cell", "min": [2000, 0, 0], "max": [2512, 512, 512]}),
        );
        add(
            p,
            "actors",
            json!({"kind": "item_healthkit", "at": [2256, 0, 256]}),
        );
    });
    for (code, weight, plan) in cases {
        let map = read_map(&build(&format!("map_{code}"), &plan)).unwrap();
        let problems = check(&map);
        let found = problems
            .iter()
            .any(|p| p.code == code && p.weight == weight);
        assert!(found, "{code}: {problems:?}");
    }
}

#[test]
fn a_tag_exit_cannot_be_set_off_by_zero() {
    let mut map = read_map(&build("map_zero_tag", &example())).unwrap();
    let exit = map
        .zones
        .iter_mut()
        .find(|z| z.kind == "exitbutton")
        .unwrap();
    exit.kind = "exitmap".into();
    assert_eq!(exit.tag, 0);
    let problems = check(&map);
    let locked = problems.iter().find(|p| p.code == "exit-locked");
    assert_eq!(locked.map(|p| p.weight), Some(Weight::Error));
}

#[test]
fn a_thing_behind_a_wall_is_out_of_reach() {
    let plan = json!({
        "start": {"at": [0, 0, 700]},
        "exit": {"at": [0, 0, -900], "angle": 180},
        "rooms": [
            {"name": "hall", "min": [-512, 0, -1024], "max": [512, 400, 1024]},
            {"name": "cell", "min": [544, 0, -200], "max": [900, 300, 200]}
        ],
        "actors": [{"kind": "armor_low", "at": [580, 0, 0]}]
    });
    let map = read_map(&build("map_behind", &plan)).unwrap();
    assert!(codes(&map).contains("thing-unreachable"));
    let mut plan = plan;
    plan["exit"] = json!({"at": [610, 0, 0], "angle": 270});
    let map = read_map(&build("map_exit_behind", &plan)).unwrap();
    assert!(codes(&map).contains("exit-unreachable"));
}

#[test]
fn the_order_of_keys_and_generators_cannot_unlock_a_door() {
    let mut plan = example();
    plan["lightmap"] = json!(128);
    add(
        &mut plan,
        "rooms",
        json!({"name":"attic","min":[-3200,0,0],"max":[-2200,700,1280]}),
    );
    for (door, item) in [("keydoor_red", "item_redkey"), ("energydoor", "xgen")] {
        plan["doors"][0] = json!({"kind":door,"from":"landing","to":"vault"});
        plan["actors"] = json!([
            {"kind":item,"skill":1,"at":[-2700,0,800]},
            {"kind":item,"skill":190,"at":[-320,0,-1360]},
            {"kind":"beast_hollow","wait":"hidden","tag":42,"at":[-256,0,400]}
        ]);
        if door == "keydoor_red" {
            plan["doors"][0]["sends"] = json!(42);
        } else {
            plan["actors"].as_array_mut().unwrap().pop();
        }
        for _ in 0..2 {
            let found = check(&read_map(&build("map_key_order", &plan)).unwrap());
            assert!(
                found
                    .iter()
                    .any(|p| p.code == "exit-behind-lock" && p.weight == Weight::Error),
                "{found:?}"
            );
            assert!(!found.iter().any(|p| p.code == "key-unreached"));
            if door == "keydoor_red" {
                assert!(found.iter().any(|p| p.code == "key-locked"));
                assert!(found.iter().any(|p| p.code == "enemy-unreached"
                    && p.message.contains("visitor, pushover")
                    && p.message.contains("not that maxed")));
            }
            plan["actors"].as_array_mut().unwrap().swap(0, 1);
        }
        plan["actors"][0]["at"] = json!([-300, 0, 800]);
        plan["actors"][1]["at"] = json!([-150, 0, 800]);
        assert!(codes(&read_map(&build("map_key_order", &plan)).unwrap()).is_empty());
    }
}

#[test]
fn a_door_with_no_reachable_key_cannot_call_an_enemy() {
    let mut plan = example();
    plan["doors"][0] = json!({"kind":"keydoor_red","from":"landing","to":"vault","sends":42});
    plan["actors"] = json!([
        {"kind":"item_redkey","at":[-2700,0,800]},
        {"kind":"beast_hollow","wait":"hidden","tag":42,"at":[-256,0,400]}
    ]);
    let found = codes(&read_map(&build("map_key_call", &plan)).unwrap());
    assert!(found.contains("key-unreached"));
    assert!(found.contains("enemy-unreached"));
}

#[test]
fn a_key_above_a_solid_ceiling_is_out_of_reach() {
    let mut plan = example();
    plan["doors"][0]["kind"] = json!("keydoor_red");
    add(
        &mut plan,
        "rooms",
        json!({"name": "attic", "min": [-256, 640, 256], "max": [256, 960, 768]}),
    );
    add(
        &mut plan,
        "actors",
        json!({"kind": "item_redkey", "at": [0, 640, 512]}),
    );
    let map = read_map(&build("map_key_above", &plan)).unwrap();
    let found = codes(&map);
    assert!(found.contains("thing-unreachable"), "{found:?}");
    assert!(found.contains("key-unreached"), "{found:?}");
    assert!(nxmap::check_finish(&map).is_err());
    plan["actors"][0]["sends"] = json!(27);
    plan["actors"][3]["wait"] = json!("hidden");
    plan["actors"][3]["tag"] = json!(27);
    let map = read_map(&build("map_key_above_call", &plan)).unwrap();
    let found = codes(&map);
    assert!(found.contains("key-unreached"), "{found:?}");
    assert!(!found.contains("exit-behind-lock"), "{found:?}");
    assert!(nxmap::check_finish(&map).is_err());
    add(
        &mut plan,
        "rooms",
        json!({"name":"store","min":[-512,0,-3136],"max":[512,512,-2112]}),
    );
    add(
        &mut plan,
        "doors",
        json!({"from":"vault","to":"store","kind":"destpathvator_trig","tag":9}),
    );
    plan["stairs"] = json!([]);
    plan["blocks"] = json!([]);
    plan["exit"] = json!({"at":[0,0,-3072],"angle":180});
    add(
        &mut plan,
        "actors",
        json!({"kind":"switch_7","at":[500,0,700],"angle":90,"sends":8}),
    );
    add(
        &mut plan,
        "actors",
        json!({"kind":"trigcounter","at":[0,0,0],"tag":8,"sends":9,"set":{"value":2}}),
    );
    let map = read_map(&build("map_key_above_counter", &plan)).unwrap();
    let found = check(&map);
    assert!(
        found
            .iter()
            .any(|p| p.code == "exit-behind-lock" && p.weight == Weight::Warning),
        "{found:?}"
    );
    assert!(nxmap::check_finish(&map).is_err());
}

fn chasm(gap: i32) -> Value {
    json!({
        "start": {"at": [0, 0, 1800], "angle": 0},
        "exit": {"at": [0, 0, -1900], "angle": 180},
        "rooms": [{"name": "hall", "min": [-256, 0, -2000], "max": [256, 640, 2000]}],
        "pits": [{"min": [-256, -800, -gap / 2], "max": [256, 0, gap - gap / 2]}],
        "lights": [{"at": [0, 500, 0], "radius": 3000}]
    })
}

#[test]
fn a_sprint_reaches_only_the_exit_across_the_gap() {
    let mut plan = chasm(1000);
    add(
        &mut plan,
        "rooms",
        json!({"name": "sealed", "min": [512, 0, -512], "max": [1024, 512, 512]}),
    );
    add(
        &mut plan,
        "triggers",
        json!({"kind": "exitzone", "min": [600, 0, 0], "max": [900, 128, 256]}),
    );
    let map = read_map(&build("map_two_exits", &plan)).unwrap();
    let problems = check(&map);
    let weight = |kind: &str| {
        problems
            .iter()
            .find(|p| p.code == "exit-unreachable" && p.message.contains(kind))
            .map(|p| p.weight)
    };
    assert_eq!(weight("exitbutton"), Some(Weight::Warning));
    assert_eq!(weight("exitzone"), Some(Weight::Error));
}

#[test]
fn check_follows_keys_lifts_jumps_and_ammunition() {
    use Weight::{Error, Warning};
    let changed = |change: &dyn Fn(&mut Value)| {
        let mut plan = example();
        change(&mut plan);
        plan
    };
    let locked = |key: Option<Value>| {
        changed(&|p| {
            p["doors"][0]["kind"] = json!("keydoor_red");
            if let Some(at) = &key {
                add(p, "actors", json!({"kind": "item_redkey", "at": at}));
            }
        })
    };
    let lift = |kind: &str, sender: Option<Value>| {
        changed(&|p| {
            add(
                p,
                "blocks",
                json!({"min": [-640, 0, 1250], "max": [-300, 304, 1536]}),
            );
            add(
                p,
                "movers",
                json!({"kind": kind, "min": [-600, 0, 1040], "max": [-400, 16, 1246],
                    "path": [{"by": [0, 288, 0], "seconds": 1.5}], "tag": 40}),
            );
            if let Some(sender) = &sender {
                let list = if sender.get("min").is_some() {
                    "triggers"
                } else {
                    "actors"
                };
                add(p, list, sender.clone());
            }
        })
    };
    let away = json!({"kind": "switch_1", "at": [500, 100, 700], "angle": 90, "sends": 40});
    let walked = json!({"kind": "trig", "min": [100, 0, 600], "max": [300, 200, 800], "sends": 40});
    let aboard =
        json!({"kind": "trig", "min": [-560, 20, 1080], "max": [-440, 200, 1200], "sends": 40});
    let cases = [
        ("key-locked", Some(Error), locked(Some(json!([0, 0, -400])))),
        (
            "exit-behind-lock",
            Some(Error),
            locked(Some(json!([0, 0, -400]))),
        ),
        ("key-missing", Some(Error), locked(None)),
        ("key-locked", None, locked(Some(json!([0, 0, 400])))),
        (
            "exit-behind-lock",
            Some(Error),
            changed(&|p| {
                p["doors"][0]["kind"] = json!("energydoor");
            }),
        ),
        (
            "exit-behind-lock",
            None,
            changed(&|p| {
                p["doors"][0]["kind"] = json!("energydoor");
                add(p, "actors", json!({"kind": "xgen", "at": [0, 0, 400]}));
            }),
        ),
        (
            "does-nothing",
            Some(Warning),
            changed(&|p| {
                add(
                    p,
                    "movers",
                    json!({"kind": "jumppad", "min": [-64, 0, 600], "max": [64, 16, 728]}),
                );
            }),
        ),
        (
            "exit-behind-lock",
            None,
            changed(&|p| {
                p["doors"][0]["kind"] = json!("usedoor");
                p["doors"][0]["tag"] = json!(77);
            }),
        ),
        (
            "exit-behind-lock",
            Some(Error),
            changed(&|p| {
                p["doors"][0]["kind"] = json!("keepdoor");
                p["doors"][0]["tag"] = json!(77);
            }),
        ),
        ("lift-call", Some(Warning), lift("destpathvator_trig", None)),
        (
            "lift-gone",
            Some(Warning),
            lift("destpathvator_trig", Some(away.clone())),
        ),
        ("lift-gone", None, lift("destpathvator_trig", Some(aboard))),
        ("lift-deaf", Some(Warning), lift("vator", Some(walked))),
        ("lift-deaf", None, lift("vator", Some(away))),
        ("jump-far", None, chasm(700)),
        ("jump-far", Some(Warning), chasm(1000)),
        ("exit-unreachable", Some(Warning), chasm(1000)),
        ("exit-unreachable", Some(Error), chasm(1500)),
        (
            "ammo-short",
            Some(Warning),
            changed(&|p| {
                let list = p["actors"].as_array_mut().unwrap();
                list.retain(|a| !a["kind"].as_str().unwrap().starts_with("ammo"));
                for i in 0..30 {
                    let (x, z) = (i % 6 * 180 - 450, i / 6 * 140 - 1000);
                    list.push(json!({"kind": "beast_brute", "at": [x, 0, z], "angle": 180}));
                }
            }),
        ),
    ];
    for (i, (code, weight, plan)) in cases.into_iter().enumerate() {
        let map = read_map(&build(&format!("map_walk_{i}"), &plan)).unwrap();
        let problems = check(&map);
        let found = problems.iter().find(|p| p.code == code).map(|p| p.weight);
        assert_eq!(found, weight, "{i} {code}: {problems:#?}");
    }
}

#[test]
fn a_linked_switch_opens_a_tagged_field() {
    let mut plan = json!({
        "lightmap": 128,
        "start": {"at": [0, 0, 700]},
        "exit": {"at": [0, 0, -900], "angle": 180},
        "rooms": [{"name": "hall", "min": [-512, 0, -1024], "max": [512, 512, 1024]}],
        "movers": [{"kind": "energydoor", "name": "field", "tag": 7,
                    "min": [-512, 0, -8], "max": [512, 512, 8], "texture": "energy"}],
        "actors": [{"kind": "switch_1", "at": [500, 0, 700], "angle": 90, "link": "field"}]
    });
    let map = read_map(&build("map_linked_field", &plan)).unwrap();
    let routes = Routes::new(&map);
    let barrier = &routes.barriers[0];
    let name = &map.zones[barrier.zone].name;
    assert_eq!(barrier.need, Need::Power(name.clone()));
    assert!(feeders(&map, name).any(|i| map.zones[i].kind == "switch_1"));
    assert!(
        !codes(&map).contains("exit-behind-lock"),
        "{:?}",
        check(&map)
    );
    assert_eq!(nxmap::check_finish(&map), Ok(()));
    plan["actors"][0]["at"] = json!([500, 0, -700]);
    add(
        &mut plan,
        "actors",
        json!({"kind": "xgen", "at": [300, 0, 500]}),
    );
    let map = read_map(&build("map_switch_behind", &plan)).unwrap();
    assert!(!feeders(&map, name).any(|i| map.zones[i].kind == "xgen"));
    let problems = check(&map);
    let lock = problems
        .iter()
        .find(|p| p.code == "exit-behind-lock")
        .unwrap();
    assert!(lock.message.contains("switch"), "{lock:?}");
    add(
        &mut plan,
        "triggers",
        json!({"kind": "trig", "min": [-64, 0, 200], "max": [64, 160, 400], "sends": 7}),
    );
    let map = read_map(&build("map_field_trigger", &plan)).unwrap();
    assert!(feeders(&map, name).any(|i| map.zones[i].kind == "trig"));
    assert_eq!(nxmap::check_finish(&map), Ok(()));
}

#[test]
fn every_shape_and_mechanism_builds() {
    for name in ["plan", "works"] {
        let plan = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/shapes")
            .join(format!("{name}.json"));
        let plan: Value = serde_json::from_str(&fs::read_to_string(plan).unwrap()).unwrap();
        let map = read_map(&build(&format!("map_{name}"), &plan)).unwrap();
        assert_eq!(check(&map), [], "{name}");
        let sectors = measure(&map)["counts"]["vis_boxes"].as_u64().unwrap();
        assert!((4..100).contains(&sectors), "{name}: {sectors}");
    }
}

#[test]
fn dropped_rows_are_reported_in_upper_case_zone_files() {
    let dir = build("map_upper_zone", &example());
    fs::remove_file(dir.join("map.zone")).unwrap();
    let rows = "<vecsurf>\n<zone type=\"zonedebris\" value=\"1001\" />\n</vecsurf>\n";
    fs::write(dir.join("MAP.ZONE"), rows).unwrap();
    let map = read_map(&dir).unwrap();
    let lines: Vec<_> = map
        .faults
        .iter()
        .map(|f| (f.file.as_str(), f.line))
        .collect();
    assert_eq!(lines, [("MAP.ZONE", Some(2))]);
}

#[test]
fn check_names_what_an_edited_level_breaks() {
    let dir = build("map_edited", &example());
    let sound = || read_map(&dir).unwrap();
    let start = |map: &Map| map.zones.iter().position(|z| z.kind == "start").unwrap();

    let mut map = sound();
    let i = start(&map);
    map.zones[i].at = [448.0, 0.0, 700.0];
    assert!(codes(&map).contains("start-blocked"), "{:?}", check(&map));

    let mut map = sound();
    let i = start(&map);
    map.zones.remove(i);
    assert!(codes(&map).contains("no-start"));

    let mut map = sound();
    map.zones.retain(|z| z.kind != "exitbutton");
    assert!(codes(&map).contains("no-exit"));

    let mut map = sound();
    let floor = |i: &usize| map.mesh.corners(*i).iter().all(|c| c.at[1] == 0.0);
    let gone: Vec<usize> = (0..map.mesh.triangles.len()).filter(floor).collect();
    for i in gone {
        map.mesh.triangles[i] = [0; 3];
    }
    let found = codes(&map);
    assert!(
        found.contains("hole") || found.contains("start-blocked"),
        "{found:?}"
    );

    let mut map = sound();
    let row = map.zones[0].clone();
    map.zones.extend(std::iter::repeat_n(row, 4_096));
    assert!(codes(&map).contains("limit"));

    let mut map = sound();
    map.surfaces[0].count = 1_000_000;
    assert!(codes(&map).contains("surface-range"));

    let map = sound();
    let skins: Vec<String> = map.surfaces.iter().map(|s| s.skin.clone()).collect();
    assert!(
        check_textures(&map, &[])
            .iter()
            .any(|p| p.code == "texture")
    );
    let missing = check_textures(&map, &skins);
    assert!(missing.iter().all(|p| !p.message.contains(&skins[0])));

    let movers = fs::read(dir.join("moverData.mdv4")).unwrap();
    fs::write(dir.join("moverData.mdv4"), &movers[..movers.len() / 2]).unwrap();
    assert!(codes(&sound()).contains("file"));
    fs::remove_file(dir.join("moverData.mdv4")).unwrap();
    fs::remove_file(dir.join("lmap_big.png")).unwrap();
    let found = codes(&sound());
    assert!(
        found.contains("missing-file") && found.contains("no-lightmap"),
        "{found:?}"
    );
}

#[test]
fn warnings_about_paths_cannot_hide_a_missing_path() {
    let mut map = read_map(&build("map_many_paths", &example())).unwrap();
    let door = map.zones_of("mover").next().unwrap().clone();
    let mesh = map.mover(&door.name).unwrap().clone();
    let mut path = map.mover_path(&door.name).unwrap().clone();
    map.paths.clear();
    path.frames[0].at[1] += 8.0;
    for i in 0..12 {
        let name = format!("offset{i}");
        map.zones.push(nxmap::Zone {
            name: name.clone(),
            ..door.clone()
        });
        map.movers.push(nxmap::Mover {
            name: name.clone(),
            ..mesh.clone()
        });
        map.paths.push(nxmap::MoverPath {
            name,
            ..path.clone()
        });
    }
    map.zones.reverse();
    let problems = check(&map);
    let paths: Vec<_> = problems.iter().filter(|p| p.code == "mover-path").collect();
    assert_eq!(paths.len(), 12);
    assert_eq!(paths[0].weight, Weight::Error);
    assert!(paths[0].message.contains("no path"));
}

#[test]
fn a_box_without_a_number_opens_nothing_and_a_linked_path_starts_in_place() {
    let mut plan = example();
    let trip = json!({"kind": "trig", "min": [100, 0, 100], "max": [200, 100, 200]});
    add(&mut plan, "triggers", trip);
    let slab = |name: &str, low: i32| {
        json!({"name": name, "kind": "destpathvator_trig", "tag": 21,
               "min": [100, low, 300], "max": [200, low + 32, 400],
               "path": [{"by": [0, 60, 0], "turn": [0, 90, 0], "seconds": 1}]})
    };
    add(&mut plan, "movers", slab("parent", 100));
    let mut child = slab("child", 180);
    child["link"] = json!("parent");
    add(&mut plan, "movers", child);
    let mut map = read_map(&build("map_open", &plan)).unwrap();
    let trip = map.zones.iter().position(|z| z.kind == "trig").unwrap();
    assert_eq!(map.zones[trip].sends, nxmap::UNHEARD);
    let found = codes(&map);
    assert!(!found.contains("trigger-loose") && !found.contains("mover-path"));
    let child = map.zones.iter().find(|z| !z.link.is_empty()).unwrap();
    let path = &map.mover_path(&child.name).unwrap().frames;
    let ends = [path[0].at, path[path.len() - 1].at];
    let far = |a: [f32; 3], b: [f32; 3]| (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f32::max);
    assert!(far(ends[0], child.at) < 0.1, "{ends:?} {:?}", child.at);
    let risen = [child.at[0], child.at[1] + 60.0, child.at[2]];
    assert!(far(ends[1], risen) < 0.1, "{ends:?} {:?}", child.at);
    map.zones[trip].sends = 0;
    assert!(codes(&map).contains("trigger-loose"));

    let mut plan = example();
    let block = json!({"min": [100, 0, 100], "max": [200, 64, 200]});
    add(&mut plan, "blocks", block);
    let sunk = json!({"kind": "beast_brute", "at": [150, 0, 150]});
    add(&mut plan, "actors", sunk);
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("map_sunk");
    let told = write_map(&Plan::from_json(&plan).unwrap(), &dir).unwrap_err();
    assert!(told.to_string().contains("inside a solid part"), "{told}");
}

#[test]
fn a_long_lift_path_stops_at_the_frame_limit() {
    let mut plan = example();
    let stop = json!({"by": [0, 64, 0], "seconds": 600});
    let lift = json!({"kind": "vator", "min": [0, 0, 0], "max": [128, 32, 128],
                      "path": vec![stop; 128]});
    add(&mut plan, "movers", lift);
    let made = nxmap::geometry(&plan);
    assert!(
        made.problems
            .iter()
            .any(|p| p.key == "path" && p.message.contains("4096")),
        "{:?}",
        made.problems
    );
}

#[test]
fn a_wrong_plan_says_where_it_is_wrong() {
    let wrong = |change: &dyn Fn(&mut Value), words: &[&str]| {
        let mut plan = example();
        change(&mut plan);
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("map_wrong");
        let error = Plan::from_json(&plan)
            .and_then(|plan| write_map(&plan, &dir))
            .unwrap_err();
        assert!(words.iter().all(|w| error.contains(w)), "{error}");
        assert!(!dir.exists(), "{error}");
    };
    wrong(
        &|p| p["doors"][0]["widht"] = json!(3),
        &["doors[0]", "widht"],
    );
    wrong(
        &|p| p["doors"][0]["to"] = json!("attic"),
        &["doors[0]", "attic"],
    );
    wrong(
        &|p| p["rooms"][1]["max"] = json!([0, 0, 0]),
        &["rooms[1]", "max"],
    );
    wrong(
        &|p| p["lights"][0]["at"] = json!([0, 1]),
        &["lights[0]", "at"],
    );
    wrong(&|p| p["rooms"] = json!([]), &["room"]);
    wrong(
        &|p| p["actors"][0]["kind"] = json!("a\"b"),
        &["actors[0]", "kind"],
    );
    wrong(
        &|p| {
            p["lightmap"] = json!(300);
            p["rooms"][1]["hight"] = json!(3);
            p["lights"][0]["at"] = json!([0, 1]);
            p["surfaces"] = json!([{"min": [0, 0, 0], "max": [9, 9, 9], "unlit": true}]);
        },
        &[
            "lightmap",
            "rooms[1]",
            "hight",
            "lights[0]",
            "`\"spec\": \"unlit\"`",
        ],
    );
    wrong(
        &|p| {
            let block = json!({"min": [100, 0, 100], "max": [200, 64, 200]});
            p["blocks"] = json!([block]);
            let sunk = json!({"kind": "beast_brute", "at": [150, 0, 150]});
            let lost = json!({"kind": "gun_pistol", "at": [0, 0, 0], "link": "ghost"});
            let unseen = json!({"kind": "roadblock", "at": [0, 0, 0]});
            let far = json!({"kind": "switch_1", "at": [0.12345, -0.001, 700], "angle": 0});
            p["actors"] = json!([sunk, lost, unseen, far]);
            p["lights"] = json!([{"at": [150, 32, 150], "color": [1, 1, 1]}]);
        },
        &[
            "lights[0]",
            "actors[3]",
            "[0.12, 0, 700] hangs",
            "wall behind it is 836 units away",
            "actors[0]",
            "inside a solid part that goes from [100, 0, 100] to [200, 64, 200]",
            "actors[1]",
            "ghost",
            "actors[2]",
            "shows nothing",
        ],
    );
    wrong(
        &|p| {
            let light = |x: i32| json!({"at": [x, 9000, 0], "color": [1, 1, 1]});
            p["lights"] = json!([light(0), light(64)]);
        },
        &["lights[0]", "lights[1]", "in a wall"],
    );
}

#[test]
fn a_floor_that_glows_says_nothing_about_the_light() {
    let mut plan = example();
    let slime = json!({"min": [-640, -1, 0], "max": [640, 1, 1536], "spec": "unlit"});
    plan["surfaces"] = json!([slime]);
    let map = read_map(&build("map_glow", &plan)).unwrap();
    let plan = Plan::from_json(&plan).unwrap();
    let rooms = nxmap::measure_rooms(&map, &plan.rooms)["named_rooms"].clone();
    assert!(rooms[0]["floor_light"].is_null(), "{rooms}");
    assert!(rooms[1]["floor_light"].is_number(), "{rooms}");
    assert_eq!(rooms[0]["seconds_from_start"], json!(0.0));
    let next = rooms[1]["seconds_from_start"].as_f64().unwrap();
    assert!((1.0..3.0).contains(&next), "{rooms}");
}

#[test]
fn custom_episode_numbers_do_not_change_the_stock_summary() {
    let game = Path::new(env!("CARGO_TARGET_TMPDIR")).join("episode_numbers");
    let _ = fs::remove_dir_all(&game);
    let plan = Plan::from_json(&example()).unwrap();
    for name in ["map_e1m1", "map_e5m3", "map_e6m1", "map_e1m4"] {
        write_map(&plan, &game.join("custom").join(name)).unwrap();
    }
    let stats = measure_stock(&game).unwrap();
    assert_eq!(stats["maps"].as_array().unwrap().len(), 4);
    assert_eq!(stats["summary_of"], json!(["map_e1m1", "map_e5m3"]));
}

#[test]
fn a_custom_level_with_an_upper_case_mesh_is_listed() {
    let game = Path::new(env!("CARGO_TARGET_TMPDIR")).join("upper_mesh");
    let dir = build("upper_mesh/custom/map_yard", &example());
    fs::rename(dir.join("map.mdx4"), dir.join("MAP.MDX4")).unwrap();
    assert!(read_map(&dir).is_ok());
    let maps = nxmap::stock_maps(&game).unwrap();
    assert_eq!(maps.len(), 1);
    assert_eq!(maps[0].path, dir);
}

#[test]
fn stock_levels_measure_and_have_no_errors() {
    let Some(game) = std::env::var_os("NX_GAME") else {
        eprintln!("skipped: NX_GAME is not set to a game folder");
        return;
    };
    let game = Path::new(&game);
    let textures = nxmap::stock_textures(game).unwrap();
    let maps = nxmap::stock_maps(game).unwrap();
    assert!(!maps.is_empty());
    for stock in &maps {
        let map = read_map(&stock.path).unwrap();
        let mut problems = check(&map);
        problems.extend(check_textures(&map, &textures));
        problems.retain(|p| p.weight == Weight::Error || p.code == "unknown-kind");
        assert!(problems.is_empty(), "{}: {problems:?}", stock.name);
    }
    let stats = measure_stock(game).unwrap();
    assert_eq!(stats["maps"].as_array().map(Vec::len), Some(maps.len()));
}

#[test]
fn no_example_map_has_an_error() {
    let Some(game) = std::env::var_os("NX_GAME") else {
        eprintln!("skipped: NX_GAME is not set to a game folder");
        return;
    };
    let stock = nxmap::stock_textures(Path::new(&game)).unwrap();
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let names = |folder: &Path, end: &str| -> Vec<String> {
        let files = fs::read_dir(folder).into_iter().flatten().flatten();
        let files = files.filter_map(|f| f.file_name().into_string().ok());
        files
            .filter_map(|f| Some(f.strip_suffix(end)?.to_owned()))
            .collect()
    };
    let mut maps = 0;
    for example in names(&examples, "") {
        let folder = examples.join(&example);
        let mut textures = stock.clone();
        textures.extend(names(&folder.join("mapskin"), ".png"));
        for plans in [folder.clone(), folder.join("plans")] {
            for name in names(&plans, ".json") {
                let text = fs::read_to_string(plans.join(format!("{name}.json"))).unwrap();
                let plan = serde_json::from_str(&text).unwrap();
                let mut missing = nxmap::inspect(&plan, &textures);
                missing.retain(|p| p.weight == Weight::Error);
                assert!(missing.is_empty(), "{example}, {name}: {missing:?}");
                maps += 1;
            }
        }
    }
    assert!(maps > 10);
}

#[test]
fn an_empty_door_mesh_uses_the_position_of_the_door() {
    let mut plan = example();
    plan["doors"][0]["kind"] = json!("usedoor");
    let dir = build("map_empty_door", &plan);
    let file = dir.join("moverData.mdv4");
    let mut data = fs::read(&file).unwrap();
    let header = 32 + 4 + 32;
    data.truncate(header + 80);
    data[header..].fill(0);
    fs::write(file, data).unwrap();
    let map = read_map(&dir).unwrap();
    let door = map.zones.iter().position(|z| z.kind == "usedoor").unwrap();
    let at = map.zones[door].at;
    assert!(map.movers[0].mesh.vertices.is_empty());
    let routes = Routes::new(&map);
    assert_eq!(routes.middle(door), at);
    assert_eq!(routes.nearest_part(door, at), (at, 0.0));
}

#[test]
fn a_way_goes_round_a_wall_and_stops_at_a_locked_door() {
    let dir = build(
        "map_route",
        &json!({
            "lightmap": 128,
            "start": {"at": [0, 0, 800]},
            "exit": {"at": [0, 0, -900], "angle": 180},
            "rooms": [
                {"name": "a", "min": [-512, 0, 0], "max": [512, 512, 1024]},
                {"name": "b", "min": [-512, 0, -1024], "max": [512, 512, -64]}
            ],
            "blocks": [{"min": [-300, 0, 384], "max": [300, 512, 448]}],
            "doors": [{"from": "a", "to": "b", "kind": "keydoor_red"}],
            "actors": [{"kind": "item_redkey", "at": [400, 0, 200]}]
        }),
    );
    let map = read_map(&dir).unwrap();
    let mut routes = Routes::new(&map);
    let start = routes.standing([0.0, 0.0, 800.0]).unwrap();
    let button = map.zones.iter().position(|z| z.kind == "exitbutton");
    let goals = routes.using(button.unwrap());
    let shut = BTreeSet::new();
    assert_eq!(routes.path(start, &goals, &shut, &[]), None);
    let way = routes.path(start, &goals, &BTreeSet::from([0]), &[]);
    let way = way.unwrap();
    assert!((4..=12).contains(&way.len()), "{way:?}");
    assert!(way.iter().any(|h| h.at[0].abs() > 300.0), "{way:?}");
    assert_eq!(routes.barriers_on(&way, &shut), [0]);
    let rooms: BTreeSet<_> = way.iter().filter_map(|h| routes.room(h.node)).collect();
    assert!(rooms.len() >= 2, "{rooms:?}");
    assert_eq!(routes.step_off([0.0, 0.0, -880.0]), None);
    let off = routes.step_off([0.0, 140.0, -880.0]).unwrap();
    assert!(off[1].abs() < 1.0 && off[2] > -1000.0, "{off:?}");
}

#[test]
fn a_lift_is_part_of_the_way() {
    let dir = build("map_route_lift", &read("parts.json"));
    let map = read_map(&dir).unwrap();
    let mut routes = Routes::new(&map);
    let start = routes.standing([0.0, 0.0, 800.0]).unwrap();
    let ledge = routes.touching([-448.0, 640.0, -1344.0]);
    let way = routes.path(start, &ledge, &BTreeSet::new(), &[]).unwrap();
    assert!(way.iter().any(|h| matches!(h.by, By::Lift(_))), "{way:?}");
    let zone = map.zones.iter().position(|z| z.kind == "exitzone");
    let out = routes.inside(zone.unwrap());
    assert_eq!(routes.path(start, &out, &BTreeSet::new(), &[]), None);
    let all: BTreeSet<usize> = (0..routes.barriers.len()).collect();
    let way = routes.path(start, &out, &all, &[]).unwrap();
    assert_eq!(routes.barriers_on(&way, &BTreeSet::new()).len(), 2);
}

#[test]
fn a_way_knows_what_opens_each_door() {
    let dir = build("map_route_works", &read("../shapes/works.json"));
    let map = read_map(&dir).unwrap();
    let mut routes = Routes::new(&map);
    let needs = |kind: &str| -> Vec<Need> {
        let of = routes.barriers.iter();
        let of = of.filter(|b| map.zones[b.zone].kind == kind);
        of.map(|b| b.need.clone()).collect()
    };
    assert!(needs("keydoor_green").contains(&Need::Key("green".to_owned())));
    assert!(needs("energydoor").contains(&Need::Tag(21)));
    assert_eq!(needs("closedoor"), []);
    let field = needs("energydoor").into_iter().find_map(|n| match n {
        Need::Power(name) => Some(name),
        _ => None,
    });
    let feeds: Vec<_> = feeders(&map, &field.unwrap()).collect();
    assert_eq!(feeds.len(), 1);
    assert_eq!(map.zones[feeds[0]].kind, "xgen");
    let below = routes.standing([1200.0, 0.0, -4700.0]).unwrap();
    let ledge = routes.touching([1500.0, 480.0, -4500.0]);
    let way = routes.path(below, &ledge, &BTreeSet::new(), &[]).unwrap();
    assert!(way.iter().any(|h| h.by == By::Ladder), "{way:?}");
}

#[test]
fn a_lowered_bridge_is_a_floor_and_bars_are_a_wall() {
    let plan = json!({
        "lightmap": 128,
        "start": {"at": [0, 0, 700]},
        "exit": {"at": [0, 0, -900], "angle": 180},
        "rooms": [{"name": "a", "min": [-512, 0, -1024], "max": [512, 1200, 1024]}],
        "pits": [{"min": [-512, -400, -320], "max": [512, 0, 320]}],
        "movers": [
            {"kind": "destpathvator_trig", "tag": 5, "min": [-128, 0, 304], "max": [128, 640, 320],
             "pivot": [0, 0, 320], "path": [{"by": [0, 0, 0], "seconds": 0.1, "wait": 2}, {"turn": [-90, 0, 0], "seconds": 1}]},
            {"kind": "maskmover", "min": [-512, 0, -620], "max": [200, 400, -600]}
        ],
        "actors": [{"kind": "switch_1", "at": [500, 0, 700], "angle": 90, "sends": 5}]
    });
    let map = read_map(&build("map_bridge", &plan)).unwrap();
    let bridge = map.zones.iter().find(|z| z.tag == 5).unwrap();
    let frames = map.mover_path(&bridge.name).unwrap().frames.len();
    assert_eq!(
        frames,
        1 + 6 + 120 + 60,
        "the rest at the first stop is lost"
    );
    assert_eq!(check(&map), []);
    let mut routes = Routes::new(&map);
    let start = routes.standing([0.0, 0.0, 700.0]).unwrap();
    let goal = routes.touching([0.0, 0.0, -900.0]);
    let middle = routes.touching([0.0, 0.0, 0.0]);
    let shut = BTreeSet::new();
    assert!(!middle.is_empty(), "no floor on the lowered bridge");
    assert_eq!(routes.path(start, &middle, &shut, &[]), None);
    let over = routes.path(start, &goal, &shut, &[]).unwrap();
    assert!(over.iter().any(|h| h.by == By::Leap), "{over:?}");
    let down: BTreeSet<usize> = (0..routes.barriers.len()).collect();
    let way = routes.path(start, &goal, &down, &[]).unwrap();
    assert!(way.iter().all(|h| h.by == By::Foot), "{way:?}");
    assert!(way.iter().any(|h| h.at[0] > 200.0), "{way:?}");
    let route = measure(&map)["walk"]["route"].as_f64().unwrap();
    assert!(route > 1_560.0, "{route}");
}

#[test]
fn a_bridge_that_rose_is_gone_from_below() {
    let plan = json!({
        "lightmap": 128,
        "start": {"at": [0, 0, 700]},
        "exit": {"at": [0, 0, -900], "angle": 180},
        "rooms": [{"name": "a", "min": [-512, 0, -1024], "max": [512, 800, 1024]}],
        "pits": [{"min": [-512, -400, -320], "max": [512, 0, 320]}],
        "movers": [{"kind": "destpathvator_trig", "tag": 5, "min": [-128, -352, -320], "max": [128, -320, 320],
            "path": [{"by": [0, 320, 0], "seconds": 1}]}],
        "actors": [{"kind": "switch_1", "at": [500, 0, 700], "angle": 90, "sends": 5}]
    });
    let map = read_map(&build("map_rising", &plan)).unwrap();
    let mut routes = Routes::new(&map);
    let start = routes.standing([0.0, 0.0, 700.0]).unwrap();
    let goal = routes.touching([0.0, 0.0, -900.0]);
    let up: BTreeSet<usize> = (0..routes.barriers.len()).collect();
    let way = routes.path(start, &goal, &up, &[]).unwrap();
    assert!(
        way.iter().all(|h| h.at[1] > -40.0 && h.by == By::Foot),
        "{way:?}"
    );
    let old = routes.standing([0.0, -320.0, 0.0]).unwrap();
    assert!(routes.at(old)[1] < -300.0);
    assert_eq!(routes.path(start, &[old], &up, &[]), None);
    assert_eq!(routes.path(old, &goal, &BTreeSet::new(), &[]), None);
}

fn island(x: i64, y: i64, z: i64) -> Value {
    let corner = |side: i64, up: i64| [x + side, up, z + side];
    json!({"min": corner(-192, -1500), "max": corner(192, y)})
}

#[test]
fn a_jump_reaches_less_the_higher_it_goes() {
    let walked = |x: i64, y: i64, z: i64| {
        let plan = json!({
            "lightmap": 128,
            "start": {"at": [0, 0, 0]},
            "exit": {"kind": "zone", "min": [x - 64, y, z - 64], "max": [x + 64, y + 128, z + 64]},
            "rooms": [{"name": "void", "min": [-2048, -1500, -4096], "max": [2048, 1500, 512]}],
            "blocks": [island(0, 0, 0), island(x, y, z)]
        });
        let map = read_map(&build("map_islands", &plan)).unwrap();
        let mut routes = Routes::new(&map);
        let start = routes.standing([0.0; 3]).unwrap();
        let goal = routes.touching([x as f32, y as f32, z as f32]);
        let way = routes.path(start, &goal, &BTreeSet::new(), &[]);
        let ways: BTreeSet<String> = way
            .iter()
            .flatten()
            .map(|h| format!("{:?}", h.by))
            .collect();
        let errors = check(&map)
            .into_iter()
            .filter(|p| p.weight == Weight::Error);
        (ways, errors.map(|p| p.message).collect::<Vec<_>>())
    };
    let has = |x, y, z, by: &str| {
        let (ways, errors) = walked(x, y, z);
        assert!(errors.is_empty(), "{x} {y} {z}: {errors:?}");
        assert!(ways.contains(by), "{x} {y} {z}: {ways:?}");
    };
    has(0, 0, -1100, "Leap");
    has(0, 128, -800, "Leap");
    has(300, 96, -800, "Leap");
    has(700, 0, -700, "Leap");
    has(0, -400, -1500, "Leap");
    has(0, 0, -1450, "Sprint");
    for (x, y, z, why) in [
        (0, 128, -1500, "128 up"),
        (0, 200, -500, "200 higher"),
        (900, 0, -1700, "across"),
    ] {
        let (ways, errors) = walked(x, y, z);
        assert!(ways.is_empty(), "{x} {y} {z}: {ways:?}");
        assert!(errors.iter().any(|e| e.contains(why)), "{errors:?}");
    }
}

#[test]
fn a_teleport_skips_the_trigger_and_door_between_its_ends() {
    let plan = json!({
        "lightmap": 128,
        "start": {"at": [0, 0, 900]},
        "exit": {"at": [0, 0, -900], "angle": 180},
        "rooms": [{"name": "hall", "min": [-512, 0, -1024], "max": [512, 512, 1024]}],
        "movers": [{"kind": "energydoor", "tag": 5, "min": [-512, 0, -8], "max": [512, 512, 8]}],
        "triggers": [
            {"kind": "telezone", "min": [-512, 0, 400], "max": [512, 512, 600], "sends": 7},
            {"kind": "zone", "min": [-64, 0, -700], "max": [64, 160, -500], "tag": 7},
            {"kind": "trig", "min": [-512, 0, 100], "max": [512, 512, 200], "sends": 5}
        ]
    });
    let map = read_map(&build("map_teleport_over_field", &plan)).unwrap();
    let mut routes = Routes::new(&map);
    let start = routes.standing([0.0, 0.0, 900.0]).unwrap();
    let goal = routes.touching([0.0, 0.0, -900.0]);
    let shut = BTreeSet::new();
    let way = routes.path(start, &goal, &shut, &[]).unwrap();
    assert!(way.iter().any(|h| h.by == By::Teleport));
    let crossed = routes.crossed(&way);
    let kinds: Vec<_> = crossed
        .iter()
        .map(|&i| map.zones[i].kind.as_str())
        .collect();
    assert_eq!(
        (kinds, routes.barriers_on(&way, &shut)),
        (vec!["telezone", "zone"], vec![])
    );
}

#[test]
fn a_teleport_zone_is_no_floor_and_deep_water_is_swum() {
    let plan = json!({
        "lightmap": 128,
        "start": {"at": [0, 0, 700]},
        "exit": {"at": [0, 0, -900], "angle": 180},
        "rooms": [{"name": "a", "min": [-512, 0, -1024], "max": [512, 800, 1024]}],
        "pits": [{"min": [-512, -400, -600], "max": [512, 0, 600]}],
        "blocks": [{"min": [-512, -400, -600], "max": [512, -200, -500]}],
        "actors": [{"kind": "teleport_dest", "at": [300, 0, 800], "tag": 7}]
    });
    let zone = |kind: &str, top: i64| json!({"kind": kind, "min": [-512, -400, -600], "max": [512, top, 600]});
    let way = |name: &str, more: Value| {
        let mut plan = plan.clone();
        add(&mut plan, "triggers", more);
        let map = read_map(&build(name, &plan)).unwrap();
        let mut routes = Routes::new(&map);
        let start = routes.standing([0.0, 0.0, 700.0]).unwrap();
        let goal = routes.touching([0.0, 0.0, -900.0]);
        let way = routes.path(start, &goal, &BTreeSet::new(), &[]);
        (way, codes(&map))
    };
    let mut back = zone("telezone", -100);
    back["sends"] = json!(7);
    let (none, codes) = way("map_sent_back", back);
    assert_eq!(none, None);
    assert!(codes.contains("exit-unreachable"), "{codes:?}");
    let (swum, _) = way("map_deep", zone("water", -40));
    let swum = swum.unwrap();
    let wet = |h: &&nxmap::Hop| h.at[2].abs() < 480.0;
    assert!(
        swum.iter().filter(wet).all(|h| h.at[1] > -160.0),
        "{swum:?}"
    );
    assert!(swum.iter().any(|h| h.by == By::Water), "{swum:?}");
}

#[test]
fn a_pane_is_as_clear_as_its_plan_says() {
    let mut plan = example();
    for (i, alpha) in [Some(0.4), None].into_iter().enumerate() {
        let x = i as i32 * 64;
        let mut pane = json!({"kind": "hardglass", "min": [x, 64, 0], "max": [x + 32, 96, 8], "texture": "glass"});
        if let Some(alpha) = alpha {
            pane["set"] = json!({"alpha": alpha});
        }
        add(&mut plan, "movers", pane);
    }
    let map = read_map(&build("panes", &plan)).unwrap();
    let panes = map.zones.iter().filter(|z| z.kind == "hardglass");
    let clear: Vec<u8> = panes
        .filter_map(|z| Some(map.mover(&z.name)?.mesh.vertices.first()?.color[3]))
        .collect();
    assert_eq!(clear, [102, 127]);
}

#[test]
fn floor_brightness_counts_a_picture_with_an_upper_case_extension() {
    let mut plan = example();
    plan["floor"] = json!("foam");
    add(
        &mut plan,
        "pictures",
        json!({"name": "foam", "kind": "fall"}),
    );
    let dir = build("map_upper_png", &plan);
    let seen = || {
        let map = read_map(&dir).unwrap().shaded(&Default::default());
        measure(&map)["light"]["seen"]["median"].clone()
    };
    let before = seen();
    assert!(before.is_number());
    fs::rename(dir.join("foam.png"), dir.join("Foam.PNG")).unwrap();
    assert_eq!(seen(), before);
}

#[test]
fn pictures_keep_their_transparent_colour() {
    let grey = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x02\0\0\0\x01\x08\0\0\0\0\xd1I V\
        \0\0\0\x02tRNS\0\x17\xf5@H\xff\
        \0\0\0\x0bIDATx\x9cc\x10\x97\0\0\0I\0\x30\x99\xf7\xa7\x88\
        \0\0\0\0IEND\xaeB\x60\x82";
    let rgb = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x02\0\0\0\x01\x08\x02\0\0\0{@\xe8\xdd\
        \0\0\0\x06tRNS\0\x17\0\x28\0\x50\xe1S\x0a\xaf\
        \0\0\0\x0fIDATx\x9cc\x10\xd7\x08\x10\xd7\x08\x04\0\x03\x7f\x01\x20\xd5\x96\x27\x8f\
        \0\0\0\0IEND\xaeB\x60\x82";
    let grey = nxmap::Image::decode(grey).unwrap();
    let rgb = nxmap::Image::decode(rgb).unwrap();
    assert_eq!(grey.pixels, [[23, 23, 23, 0], [24, 24, 24, 255]]);
    assert_eq!(rgb.pixels, [[23, 40, 80, 0], [23, 40, 81, 255]]);
}

#[test]
fn a_picture_without_its_end_cannot_be_imported() {
    let image = nxmap::Image {
        width: 1,
        height: 1,
        pixels: vec![[30, 60, 90, 255]],
    };
    let mut png = image.encode();
    assert_eq!(nxmap::Image::decode(&png), Some(image));
    assert!(nxmap::Image::decode(&png[..png.len() - 12]).is_none());
    png.extend_from_within(png.len() - 12..);
    assert!(nxparse::content::accept("a.png", &png, &[]).is_err());
    assert!(nxmap::Image::decode(&png).is_none());
}

#[test]
fn the_pictures_of_a_plan_lie_beside_its_level() {
    let mut plan = example();
    add(
        &mut plan,
        "pictures",
        json!({"name": "my_water", "kind": "fall"}),
    );
    let png = fs::read(build("pictures", &plan).join("my_water.png")).unwrap();
    assert!(png.starts_with(b"\x89PNG"));
}

#[test]
fn a_shorter_way_still_goes_round_a_blocked_spot() {
    let plan = json!({
        "lightmap": 128,
        "start": {"at": [0, 0, 800]},
        "exit": {"at": [0, 0, -900], "angle": 180},
        "rooms": [{"name": "hall", "min": [-512, 0, -1024], "max": [512, 512, 1024]}],
        "triggers": [{"kind": "zone", "min": [-8, 0, -8], "max": [40, 160, 40]}]
    });
    let map = read_map(&build("map_blocked_spot", &plan)).unwrap();
    let mut routes = Routes::new(&map);
    let start = routes.standing([0.0, 0.0, 800.0]).unwrap();
    let end = routes.standing([0.0, 0.0, -800.0]).unwrap();
    let shut = BTreeSet::new();
    let straight = routes.path(start, &[end], &shut, &[]).unwrap();
    assert_eq!(straight.len(), 2);
    let spot = map.zones.iter().position(|z| z.kind == "zone").unwrap();
    assert!(routes.crossed(&straight).contains(&spot));
    let blocked = routes.at(routes.standing([0.0; 3]).unwrap());
    let round = routes.path(start, &[end], &shut, &[blocked]).unwrap();
    assert!(!routes.crossed(&round).contains(&spot), "{round:?}");
}

#[test]
fn a_quick_way_keeps_away_from_a_secret() {
    let plan = json!({
        "lightmap": 128,
        "start": {"at": [0, 0, 800]},
        "exit": {"at": [0, 0, -900], "angle": 180},
        "rooms": [{"name": "a", "min": [-512, 0, -1024], "max": [512, 512, 1024]}],
        "triggers": [{"kind": "secret", "min": [-200, 0, -100], "max": [200, 128, 100]}]
    });
    let map = read_map(&build("map_secret_way", &plan)).unwrap();
    let secret = map.zones.iter().position(|z| z.kind == "secret").unwrap();
    let mut routes = Routes::new(&map);
    let start = routes.standing([0.0, 0.0, 800.0]).unwrap();
    let goal = routes.touching([0.0, 0.0, -800.0]);
    let straight = routes.path(start, &goal, &BTreeSet::new(), &[]).unwrap();
    assert!(routes.crossed(&straight).contains(&secret));
    routes.shun();
    let round = routes.path(start, &goal, &BTreeSet::new(), &[]).unwrap();
    assert!(!routes.crossed(&round).contains(&secret), "{round:?}");
}

#[test]
fn a_jump_that_failed_is_left_out_until_it_is_forgiven() {
    let map = read_map(&build("map_failed_jump", &chasm(700))).unwrap();
    let mut routes = Routes::new(&map);
    let start = routes.standing([0.0, 0.0, 1800.0]).unwrap();
    let goal = routes.touching([0.0, 0.0, -1800.0]);
    let none = BTreeSet::new();
    let way = routes.path(start, &goal, &none, &[]).unwrap();
    let leap = way.iter().position(|h| h.by == By::Leap).unwrap();
    let (from, to) = (way[leap - 1].at, way[leap].at);
    for x in [-200.0, -100.0, 0.0, 100.0, 200.0] {
        routes.ban([x, from[1], from[2]], [x, to[1], to[2]]);
    }
    let other = routes.path(start, &goal, &none, &[]);
    assert_ne!(other.as_ref(), Some(&way));
    routes.forgive();
    assert_eq!(routes.path(start, &goal, &none, &[]), Some(way.clone()));
    routes.miss(to);
    let lands =
        |h: &nxmap::Hop| h.by == By::Leap && (0..3).all(|a| (h.at[a] - to[a]).abs() < 140.0);
    let other = routes.path(start, &goal, &none, &[]).unwrap_or_default();
    assert!(!other.iter().any(lands), "{other:?}");
    routes.forgive();
    assert_eq!(routes.path(start, &goal, &none, &[]), Some(way));
}

#[test]
fn a_short_jump_respects_a_slow_pace() {
    let map = read_map(&build("map_slow_jump", &chasm(128))).unwrap();
    let mut routes = Routes::new(&map);
    let start = routes.standing([0.0, 0.0, 1800.0]).unwrap();
    let goal = routes.touching([0.0, 0.0, -1800.0]);
    let way = routes.path(start, &goal, &BTreeSet::new(), &[]).unwrap();
    let pace = Pace {
        top: 8.0,
        ..Pace::EASY
    };
    let dots = routes.track(&[&way], &pace, 0.0);
    assert!(dots.iter().any(|d| d.act == Act::Leap));
    assert!(dots.iter().all(|d| d.speed <= pace.top));
}

#[test]
fn a_quick_run_jumps_from_the_edge_and_brakes_for_a_corner() {
    let map = read_map(&build("map_quick_jump", &chasm(700))).unwrap();
    let mut routes = Routes::new(&map);
    routes.hurry(Some(Pace::QUICK));
    let start = routes.standing([0.0, 0.0, 1800.0]).unwrap();
    let goal = routes.touching([0.0, 0.0, -1800.0]);
    let way = routes.path(start, &goal, &BTreeSet::new(), &[]).unwrap();
    let dots = routes.track(&[&way], &Pace::QUICK, 0.0);
    let leap = dots.iter().position(|d| d.act == Act::Leap).unwrap();
    assert!((350.0..450.0).contains(&dots[leap].at[2]), "{dots:?}");
    assert!(dots[leap + 1].at[2] < -350.0, "{dots:?}");
    assert!(dots.iter().all(|d| d.speed <= Pace::QUICK.top), "{dots:?}");

    let plan = json!({
        "lightmap": 128,
        "start": {"at": [0, 0, 900]},
        "exit": {"at": [0, 0, -900], "angle": 180},
        "rooms": [{"name": "a", "min": [-1024, 0, -1024], "max": [1024, 512, 1024]}],
        "blocks": [{"min": [-1024, 0, -32], "max": [800, 512, 32]}]
    });
    let map = read_map(&build("map_quick_corner", &plan)).unwrap();
    let mut routes = Routes::new(&map);
    routes.hurry(Some(Pace::QUICK));
    let start = routes.standing([-900.0, 0.0, 900.0]).unwrap();
    let goal = routes.touching([-900.0, 0.0, -900.0]);
    let way = routes.path(start, &goal, &BTreeSet::new(), &[]).unwrap();
    let dots = routes.track(&[&way], &Pace::QUICK, 0.0);
    let corner = dots.iter().filter(|d| d.at[0] > 750.0);
    let slowest = corner.map(|d| d.speed).fold(f32::MAX, f32::min);
    let fastest = dots.iter().map(|d| d.speed).fold(0.0, f32::max);
    assert!(slowest < fastest * 0.8, "{slowest} {fastest}");
}

#[test]
fn a_fence_that_hangs_on_a_frame_opens_with_it() {
    let mut plan = json!({
        "lightmap": 128,
        "start": {"at": [0, 0, 700]},
        "exit": {"at": [0, 0, -900], "angle": 180},
        "rooms": [{"name": "a", "min": [-512, 0, -1024], "max": [512, 512, 1024]}],
        "movers": [
            {"kind": "destpathvator_trig", "name": "bars", "tag": 5, "min": [-512, 480, -16], "max": [512, 512, 16],
             "path": [{"by": [0, 480, 0], "seconds": 1}]},
            {"kind": "maskmover", "link": "bars", "min": [-512, 0, -4], "max": [512, 480, 4]}
        ],
        "actors": [{"kind": "switch_1", "at": [500, 0, 700], "angle": 90, "sends": 5}]
    });
    let map = read_map(&build("map_fence", &plan)).unwrap();
    assert_eq!(nxmap::check_finish(&map), Ok(()));
    plan["actors"][0]["at"] = json!([500, 0, -700]);
    let shut = read_map(&build("map_fence_shut", &plan)).unwrap();
    let problems = check(&shut);
    let lock = problems
        .iter()
        .find(|p| p.code == "exit-behind-lock")
        .unwrap();
    assert!(
        lock.at.is_some() && lock.message.contains("tag 5"),
        "{lock:?}"
    );
    assert!(nxmap::check_finish(&shut).is_err());
    let mut routes = Routes::new(&map);
    let start = routes.standing([0.0, 0.0, 700.0]).unwrap();
    let goal = routes.touching([0.0, 0.0, -900.0]);
    assert_eq!(routes.path(start, &goal, &BTreeSet::new(), &[]), None);
    let all: BTreeSet<usize> = (0..routes.barriers.len()).collect();
    let way = routes.path(start, &goal, &all, &[]).unwrap();
    let shut = routes.barriers_on(&way, &BTreeSet::new());
    assert!(!shut.is_empty());
    assert!(
        shut.iter()
            .all(|&b| routes.barriers[b].need == Need::Tag(5))
    );
}
