use nxmap::{Plan as Map, write_map};
use nxrun::{Event, Folder, Host, Place, Plan};
use serde_json::{Value, json};
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

const USAGE: &str = "usage: author GAME WORK MOD MAP PLAN [X Y Z YAW PITCH]
GAME is a copy of the game with Nextural, WORK keeps the notes of the run, MOD is the folder of the mod.
FOEHN and SILENT=1 choose the runner and turn the sound off. Lines on standard input: scripts, stop.";

fn build(plan: &str, folder: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(plan).map_err(|e| format!("{plan}: {e}"))?;
    let mut plan: Value = serde_json::from_str(&text).map_err(|e| format!("{plan}: {e}"))?;
    if let Some(plan) = plan.as_object_mut() {
        plan.insert("draft".into(), json!(true));
    }
    write_map(&Map::from_json(&plan)?, folder).map(|_| ())
}

fn place(numbers: &[String]) -> Result<Option<Place>, String> {
    let numbers: Vec<f32> = numbers.iter().filter_map(|n| n.parse().ok()).collect();
    match numbers[..] {
        [] => Ok(None),
        [x, y, z, yaw, pitch] => Ok(Some(Place {
            at: [x, y, z],
            yaw,
            pitch,
        })),
        _ => Err(USAGE.into()),
    }
}

fn play() -> Result<(), String> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let [game, work, from, map, plan, rest @ ..] = &words[..] else {
        return Err(USAGE.into());
    };
    let place = place(rest)?;
    let from = Path::new(from);
    let id = from.file_name().and_then(|n| n.to_str()).ok_or(USAGE)?;
    let host = Host {
        foehn: std::env::var_os("FOEHN").map(PathBuf::from),
        ..Host::default()
    };
    let begun = Instant::now();
    let told = |what: &str| println!("{:6} ms  {what}", begun.elapsed().as_millis());
    build(plan, &from.join("maps").join(format!("map_{map}")))?;
    told("built");
    let folder = Folder::open(Path::new(game), Path::new(work))?;
    let left_out = folder.install(from, id)?;
    told(&format!("installed, maps not built: {left_out:?}"));
    let silent = std::env::var_os("SILENT").is_some();
    let starts = host.starts(&folder.game, &folder.work, silent)?;
    let start = starts.first().ok_or(nxrun::host::NONE)?;
    let map = format!("{id}__{map}");
    let author = Plan::Author {
        map: &map,
        skill: 2,
        place,
        endless: false,
        film: false,
    };
    let mut run = folder.play(start, id, &author)?;
    told(start.name);
    let (send, orders) = channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            let _ = send.send(line);
        }
    });
    loop {
        for event in run.events() {
            match event {
                Event::Ended(end) => {
                    told(&format!("{end:?}"));
                    return end.map(|_| ());
                }
                Event::Log(line) => told(&line),
                event => told(&format!("  {event:?}")),
            }
        }
        match orders.recv_timeout(Duration::from_millis(10)).as_deref() {
            Ok("scripts") => told(&format!("{:?}", run.read_scripts(from, id))),
            Ok("stop") => run.stop(),
            _ => std::thread::sleep(Duration::from_millis(5)),
        }
    }
}

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--watch") {
        nxrun::watch::main();
        return ExitCode::SUCCESS;
    }
    match play() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
