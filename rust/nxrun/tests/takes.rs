#![allow(clippy::unwrap_used, clippy::panic)]

#[cfg(unix)]
mod bench {
    use nxrun::takes::{By, Lost, Order, Played, Take, Takes};
    use nxrun::{Folder, Host};
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::time::{Duration, Instant};

    const HOST: &str = r#"#!/bin/sh
cd "$(dirname "$1")" || exit 1
cp mods/test_run.txt ../plan.txt
[ -f ../without ] && exit
{
    echo 'test run: playing demo__yard'
    echo 'test run: film from step 30'
    echo 'test run: secret at step 90 place 0 0 0'
    echo 'test run: secret at step 150 place 400 0 700'
    echo 'test run: played to step 330'
    [ -f ../to_the_end ] && echo 'test run: level ended at step 630'
    echo shutdown
} > mods/loader.log
"#;
    const MOD: &str = "format = 1\nid = demo\ntitle = Demo\nversion = 1.0.0\n\n[campaign one]\ntitle = One\nepisode = one\n\n[episode one]\ntitle = One\nmaps = yard ending\n\n[map yard]\ntitle = Yard\n";
    const PLAN: &str = r#"{
        "lightmap": 128,
        "start": {"at": [0, 0, 800]},
        "exit": {"at": [0, 0, -900], "angle": 180},
        "rooms": [{"name": "yard", "min": [-512, 0, -1024], "max": [512, 512, 1024]}],
        "triggers": [
            {"kind": "secret", "min": [-512, 0, -64], "max": [512, 128, 64]},
            {"kind": "secret", "min": [352, 0, 640], "max": [448, 128, 736]}
        ]
    }"#;

    fn play(name: &str, how: &str) -> (Vec<Take>, Result<Played, Lost>) {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("game/mods/demo/maps")).unwrap();
        fs::write(root.join("game/Zortch.exe"), "stand-in").unwrap();
        fs::write(root.join("game/mods/demo/mod.txt"), MOD).unwrap();
        let plan = nxmap::Plan::from_json(&serde_json::from_str(PLAN).unwrap()).unwrap();
        nxmap::write_map(&plan, &root.join("game/mods/demo/maps/map_yard")).unwrap();
        fs::write(root.join("host"), HOST).unwrap();
        fs::set_permissions(root.join("host"), fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(root.join(how), "").unwrap();
        let folder = Folder::open(&root.join("game"), &root.join("work")).unwrap();
        let host = Host {
            foehn: Some(root.join("host")),
            ..Host::default()
        };
        let starts = host.starts(&folder.game, &folder.work, true).unwrap();
        let order = Order {
            id: "demo".into(),
            map: "yard".into(),
            skill: 2,
            by: By::Person,
            film: true,
        };
        let mut takes = Takes::begin(&folder, starts.first().unwrap(), &order).unwrap();
        let (mut seen, started) = (Vec::new(), Instant::now());
        loop {
            assert!(started.elapsed() < Duration::from_secs(30), "{seen:?}");
            for take in takes.events() {
                if let Take::Ended(end) = take {
                    let plan = fs::read_to_string(root.join("plan.txt")).unwrap();
                    assert!(plan.contains("play = 1\n") && plan.contains("film = 1\n"));
                    return (seen, end);
                }
                seen.push(take);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    pub fn main() {
        let (seen, end) = play("person-to-the-end", "to_the_end");
        let film = seen.iter().position(|t| *t == Take::Filming);
        let begins = seen.iter().position(|t| matches!(t, Take::Playing(_)));
        assert!(film.is_some() && film < begins, "{seen:?}");
        let played = end.unwrap();
        assert_eq!((played.steps, played.finished), (600, true));
        assert_eq!((played.secrets, played.needed), (vec![60, 120], vec![60]));

        let (_, end) = play("person-leaves", "leaves");
        let Err(Lost {
            code,
            part: Some(part),
            ..
        }) = end
        else {
            panic!("{end:?}");
        };
        assert_eq!((code, part.steps, part.finished), ("stopped", 300, false));

        let (_, end) = play("person-without", "without");
        assert!(matches!(end, Err(Lost { code: "old", .. })), "{end:?}");
        println!("a person's take: all passed");
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--watch") {
        return nxrun::watch::main();
    }
    #[cfg(unix)]
    bench::main();
}
