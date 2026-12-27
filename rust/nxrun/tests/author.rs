#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

#[cfg(unix)]
mod bench {
    use nxrun::{Event, Folder, Host, Place, Plan, Run};
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    const HOST: &str = r#"#!/bin/sh
cd "$(dirname "$1")" || exit 1
[ -n "$NEXTURAL_RUN" ] || exit 1
cat mods/active.txt mods/test_run.txt > ../seen.txt
printf 'test run: playing demo__yard\ntest run: standing at 1.0 2.0 3.0\n' > mods/loader.log
while [ ! -f ../fall ]; do
    [ -f mods/test_steps.txt ] || { sleep 0.02; continue; }
    mv mods/test_steps.txt ../orders
    case $(cat ../orders) in
    end) echo 'test run: done' >> mods/loader.log; break ;;
    scripts)
        cat mods/demo/scripts/main.luau > ../read.txt
        echo 'script error: demo scripts/main.luau:2: a: b' >> mods/loader.log
        echo 'test run: scripts read again, errors 1' >> mods/loader.log ;;
    esac
done
[ -s ../fall ] || echo shutdown >> mods/loader.log
"#;
    const ACTIVE: &str = "format = 1\nenabled = mine\n";

    struct Bench {
        root: PathBuf,
        folder: Folder,
    }

    impl Bench {
        fn new(name: &str) -> Self {
            let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("game/mods")).unwrap();
            fs::create_dir_all(root.join("demo/scripts")).unwrap();
            fs::write(root.join("game/Zortch.exe"), "stand-in").unwrap();
            fs::write(root.join("game/mods/active.txt"), ACTIVE).unwrap();
            fs::write(
                root.join("game/mods/loader.log"),
                "test run: playing old__map\nshutdown\n",
            )
            .unwrap();
            fs::write(
                root.join("demo/mod.txt"),
                "format = 1\nid = demo\ntitle = Demo\nversion = 1.0.0\nscript = scripts/main.luau\n",
            )
            .unwrap();
            fs::write(root.join("demo/scripts/main.luau"), "first").unwrap();
            fs::write(root.join("host"), HOST).unwrap();
            fs::set_permissions(root.join("host"), fs::Permissions::from_mode(0o755)).unwrap();
            let folder = Folder::open(&root.join("game"), &root.join("work")).unwrap();
            folder.install(&root.join("demo"), "demo").unwrap();
            Self { root, folder }
        }

        fn play(&self) -> Run {
            let host = Host {
                foehn: Some(self.root.join("host")),
                ..Host::default()
            };
            let starts = host
                .starts(&self.folder.game, &self.folder.work, true)
                .unwrap();
            let plan = Plan::Author {
                map: "demo__yard",
                skill: 2,
                place: Some(Place {
                    at: [1.0, 2.0, 3.0],
                    yaw: 90.0,
                    pitch: 0.0,
                }),
                endless: false,
                film: false,
            };
            self.folder.play(&starts[0], "demo", &plan).unwrap()
        }

        fn put_right(&self) {
            let mods = &self.folder.mods;
            assert_eq!(fs::read_to_string(mods.join("active.txt")).unwrap(), ACTIVE);
            for left in ["test_run.txt", "test_run.lock", "test_steps.txt"] {
                assert!(!mods.join(left).exists(), "{left} is still there");
            }
        }
    }

    fn until(run: &mut Run, seen: &mut Vec<Event>, last: impl Fn(&Event) -> bool) {
        let started = Instant::now();
        while !seen.iter().any(&last) {
            assert!(started.elapsed() < Duration::from_secs(20), "{seen:?}");
            seen.extend(run.events());
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn over(run: &mut Run, seen: &mut Vec<Event>) -> String {
        until(run, seen, |e| matches!(e, Event::Ended(_)));
        match seen.pop() {
            Some(Event::Ended(Ok(answer))) => answer.ended,
            other => panic!("{other:?}"),
        }
    }

    fn scripts_are_read_again_and_the_game_is_asked_to_end() {
        let bench = Bench::new("author-plays");
        let mut run = bench.play();
        let mut seen = Vec::new();
        until(&mut run, &mut seen, |e| matches!(e, Event::Standing(_)));
        assert!(seen.contains(&Event::Playing("demo__yard".into())));
        assert!(!seen.contains(&Event::Playing("old__map".into())));
        let plan = fs::read_to_string(bench.root.join("seen.txt")).unwrap();
        assert!(plan.contains("enabled = demo\n") && plan.contains("play = 1\nat = 1.000"));
        assert!(!plan.contains("seconds"));

        let from = bench.root.join("demo");
        fs::write(from.join("scripts/main.luau"), "second").unwrap();
        fs::write(from.join("scripts/more.luau"), "more").unwrap();
        assert_eq!(run.read_scripts(&from, "demo"), Ok(2));
        until(&mut run, &mut seen, |e| matches!(e, Event::ScriptsRead(1)));
        assert!(seen.contains(&Event::ScriptError {
            id: "demo".into(),
            file: "scripts/main.luau".into(),
            line: 2,
            message: "a: b".into(),
        }));
        let read = fs::read_to_string(bench.root.join("read.txt")).unwrap();
        assert_eq!(read, "second");

        run.stop();
        assert_eq!(over(&mut run, &mut seen), "stopped");
        assert!(seen.contains(&Event::Log("shutdown".into())), "{seen:?}");
        assert!(run.events().is_empty());
        bench.put_right();
    }

    fn a_closed_window_and_a_crash_are_told_apart() {
        for (name, fall, wanted) in [
            ("author-closes", "", "closed"),
            ("author-crash", "x", "crashed"),
        ] {
            let bench = Bench::new(name);
            let mut run = bench.play();
            let mut seen = Vec::new();
            until(&mut run, &mut seen, |e| matches!(e, Event::Standing(_)));
            fs::write(bench.root.join("fall"), fall).unwrap();
            assert_eq!(over(&mut run, &mut seen), wanted);
            bench.put_right();
        }
    }

    pub fn main() {
        scripts_are_read_again_and_the_game_is_asked_to_end();
        a_closed_window_and_a_crash_are_told_apart();
        println!("the author's run: all passed");
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--watch") {
        return nxrun::watch::main();
    }
    #[cfg(unix)]
    bench::main();
}
