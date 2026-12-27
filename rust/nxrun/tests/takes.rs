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
    if [ -f ../pilot_restore ] || [ -f ../pilot_stop ]; then
        rm mods/active.txt && mkdir mods/active.txt
        [ -f ../pilot_stop ] && sleep 0.3
        echo 'test run: done'
        echo shutdown
        exit
    fi
    echo 'test run: film from step 30'
    if [ -f ../timeout ] || [ -f ../second_full ]; then
        echo 'test run: played to step 36030'
        echo 'test run: film stopped: ten minutes are over'
        echo 'test run: film from step 20'
        echo 'test run: played to step 620'
        [ -f ../second_full ] && echo 'test run: film stopped: the disk is full'
        echo 'test run: level ended at step 920'
        echo shutdown
        exit
    fi
    echo 'test run: secret at step 90 place 0 0 0'
    echo 'test run: secret at step 150 place 400 0 700'
    echo 'test run: played to step 330'
    [ -f ../crash ] && exit 1
    if [ -f ../restore ]; then
        rm mods/active.txt && mkdir mods/active.txt
    fi
    if [ -f ../to_the_end ] || [ -f ../full ] || [ -f ../restore ]; then
        echo 'test run: level ended at step 630'
    fi
    [ -f ../full ] && echo 'test run: film stopped: the disk is full'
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
        fs::write(
            root.join("game/mods/active.txt"),
            "format = 1\nenabled = mine\n",
        )
        .unwrap();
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
            by: if how.starts_with("pilot_") {
                By::Pilot
            } else {
                By::Person
            },
            film: true,
        };
        let mut takes = Takes::begin(&folder, starts.first().unwrap(), &order).unwrap();
        let (mut seen, started) = (Vec::new(), Instant::now());
        loop {
            assert!(started.elapsed() < Duration::from_secs(30), "{seen:?}");
            for take in takes.events() {
                if how == "pilot_stop" && matches!(take, Take::Playing(_)) {
                    takes.stop();
                }
                if let Take::Ended(end) = take {
                    let plan = fs::read_to_string(root.join("plan.txt")).unwrap();
                    if order.by == By::Person {
                        assert!(plan.contains("play = 1\n") && plan.contains("film = 1\n"));
                    }
                    return (seen, end);
                }
                seen.push(take);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn an_invalid_skill_is_refused_before_the_game_starts() {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("bad-skill");
        fs::create_dir_all(root.join("mods/demo")).unwrap();
        fs::write(root.join("Zortch.exe"), "stand-in").unwrap();
        fs::write(root.join("mods/demo/mod.txt"), MOD).unwrap();
        let folder = Folder::open(&root, &root.join("work")).unwrap();
        let start = nxrun::Start {
            name: "unused",
            command: Vec::new(),
            set: Vec::new(),
        };
        let order = Order {
            id: "demo".into(),
            map: "yard".into(),
            skill: 64,
            by: By::Pilot,
            film: false,
        };
        let error = Takes::begin(&folder, &start, &order).err();
        assert_eq!(error.as_deref(), Some("Choose a skill from 0 to 7."));
    }

    fn film_stopped_at_the_exit() {
        let (_, end) = play("person-full", "full");
        assert!(
            matches!(&end, Err(lost) if lost.code == "disk" && lost.text.contains("the disk is full")),
            "{end:?}"
        );
    }

    fn a_restart_gets_a_new_time_limit() {
        let (_, end) = play("second-film", "timeout");
        let played = end.unwrap();
        assert_eq!((played.steps, played.finished), (900, true));
        let (_, end) = play("second-full", "second_full");
        assert!(
            matches!(&end, Err(lost) if lost.code == "disk" && lost.text.contains("the disk is full") && lost.part.is_none()),
            "{end:?}"
        );
    }

    fn a_crash_keeps_the_part_played() {
        let (_, end) = play("person-crash", "crash");
        assert!(
            matches!(&end, Err(lost) if lost.code == "crashed" && lost.part.as_ref().is_some_and(|p| p.steps == 300)),
            "{end:?}"
        );
    }

    fn the_exit_does_not_hide_a_failure_to_restore_the_mod_list() {
        let (_, end) = play("person-restore", "restore");
        assert!(
            matches!(&end, Err(lost) if lost.text.contains("Cannot put the player's active.txt back")),
            "{end:?}"
        );
    }

    fn a_failed_restore_is_not_counted_as_a_pilot_run() {
        let (seen, end) = play("pilot-restore", "pilot_restore");
        assert!(
            matches!(&end, Err(lost) if lost.text.contains("active.txt")),
            "{end:?}"
        );
        assert!(
            !seen
                .iter()
                .any(|t| matches!(t, Take::Said(line) if line.starts_with("Try 1 ended"))),
            "{seen:?}"
        );
    }

    fn stop_keeps_the_backup_name_when_restore_fails() {
        let (_, end) = play("pilot-stop", "pilot_stop");
        assert!(
            matches!(&end, Err(lost) if lost.code == "crashed" && lost.text.contains("kept as mods/active.txt.") && lost.part.is_none()),
            "{end:?}"
        );
    }

    pub fn main() {
        stop_keeps_the_backup_name_when_restore_fails();
        a_restart_gets_a_new_time_limit();
        an_invalid_skill_is_refused_before_the_game_starts();
        let (seen, end) = play("person-to-the-end", "to_the_end");
        let film = seen.iter().position(|t| *t == Take::Filming);
        let begins = seen.iter().position(|t| matches!(t, Take::Playing(_)));
        assert!(film.is_some() && film < begins, "{seen:?}");
        let played = end.unwrap();
        assert_eq!((played.steps, played.finished), (600, true));
        assert_eq!((played.secrets, played.needed), (vec![60, 120], vec![60]));

        film_stopped_at_the_exit();
        the_exit_does_not_hide_a_failure_to_restore_the_mod_list();
        a_failed_restore_is_not_counted_as_a_pilot_run();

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

        a_crash_keeps_the_part_played();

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
