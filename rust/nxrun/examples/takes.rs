use nxrun::takes::{By, Order, Take, Takes};
use nxrun::{Folder, Host};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

const USAGE: &str = "usage: takes GAME WORK MOD MAP [SKILL]
GAME is a copy of the game with Nextural, WORK keeps the notes of the run, MOD is the folder of the mod.
FOEHN chooses the runner, LOG=1 shows every line of the loader, ROUTE=FILE keeps the orders and the keys of the best run,\nFILM=1 films it, SECONDS_MAX=N stops after N seconds.";

fn play() -> Result<bool, String> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let [game, work, from, map, rest @ ..] = words.as_slice() else {
        return Err(USAGE.into());
    };
    let from = Path::new(from);
    let id = from.file_name().and_then(|n| n.to_str()).ok_or(USAGE)?;
    let host = Host {
        foehn: std::env::var_os("FOEHN").map(PathBuf::from),
        ..Host::default()
    };
    let folder = Folder::open(Path::new(game), Path::new(work))?;
    folder.install(from, id)?;
    let starts = host.starts(&folder.game, &folder.work, true)?;
    let start = starts.first().ok_or(nxrun::host::NONE)?;
    let order = Order {
        id: id.to_owned(),
        map: map.clone(),
        skill: rest.first().and_then(|s| s.parse().ok()).unwrap_or(2),
        by: By::Pilot,
        film: std::env::var_os("FILM").is_some(),
    };
    let log = std::env::var_os("LOG").is_some();
    let begun = Instant::now();
    let mut takes = Takes::begin(&folder, start, &order)?;
    let most = std::env::var("SECONDS_MAX")
        .ok()
        .and_then(|s| s.parse().ok());
    loop {
        if most.is_some_and(|m: u64| begun.elapsed() > Duration::from_secs(m)) {
            takes.stop();
        }
        for take in takes.events() {
            let at = begun.elapsed().as_secs_f32();
            match take {
                Take::Log(line)
                    if log || line.starts_with("pilot: ") || line.starts_with("foehn: ") =>
                {
                    println!("{at:6.1}   {line}")
                }
                Take::Log(_) => {}
                Take::Said(line) => println!("{at:6.1} {line}"),
                Take::Ended(end) => {
                    let played = match &end {
                        Ok(played) => Some(played),
                        Err(lost) => lost.part.as_ref(),
                    };
                    if let (Some(file), Some(played)) = (std::env::var_os("ROUTE"), played) {
                        let keys = Path::new(&file).with_extension("keys");
                        std::fs::write(file, &played.route).map_err(|e| e.to_string())?;
                        std::fs::write(keys, &played.keys).map_err(|e| e.to_string())?;
                    }
                    let time = played.map_or(0.0, |p| f64::from(p.steps) / 60.0);
                    match &end {
                        Ok(p) => println!(
                            "{at:6.1} finished in {time:.2} s, secrets at {:?}, needed {:?}",
                            p.secrets, p.needed
                        ),
                        Err(lost) => {
                            println!("{at:6.1} {} after {time:.2} s: {}", lost.code, lost.text)
                        }
                    }
                    return Ok(end.is_ok());
                }
                other => println!("{at:6.1} {other:?}"),
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--watch") {
        nxrun::watch::main();
        return ExitCode::SUCCESS;
    }
    match play() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
