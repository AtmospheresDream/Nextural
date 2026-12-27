use crate::{Film, Packer, Wrong, best, clear, part, still, whole};
use std::io::{BufWriter, Write, stdout};
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

const USAGE: &str =
    "usage: nxfilm facts FILE              length, flashes, best part, longest good part, best picture, as JSON
       nxfilm raw FILE [FROM TO]      the pictures, 960 x 540, YUV 4:2:0, 30 in a second
       nxfilm part FILE FROM TO OUT   a part from one second to another, below 25 MB
       nxfilm pack MODS OUT           packs the film of a test run that is going";

fn number(text: &str) -> Result<u32, Wrong> {
    text.parse()
        .map_err(|_| Wrong::new("use", USAGE.to_owned()))
}

fn facts(path: &Path) -> Result<String, Wrong> {
    let mut film = Film::open(path)?;
    let flashes = film.flashes(0, film.seconds())?;
    let best = best(&mut film, &[])?.map(|b| (b.from, b.to));
    let whole = whole(&mut film, &[], true)?;
    let still = still(&mut film)?;
    let shown = |part: Option<(u32, u32)>| {
        part.map_or("null".to_owned(), |(from, to)| format!("[{from},{to}]"))
    };
    Ok(format!(
        "{{\"seconds\":{},\"size\":{},\"quality\":{},\"flashes\":{flashes},\"best\":{},\"whole\":{},\"still\":{still}}}",
        film.seconds(),
        film.size(),
        film.quality(),
        shown(best),
        shown(whole),
    ))
}

fn pack(mods: &Path, out: &Path) -> Result<String, Wrong> {
    let mut packer = Packer::new(mods, out)?;
    let mut told = 0;
    while !packer.whole() {
        let seconds = packer.step()?;
        if seconds != told {
            eprintln!("{seconds} s");
            told = seconds;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let film = packer.finish()?;
    clear(mods);
    Ok(format!("{} s, {} bytes", film.seconds(), film.size()))
}

fn run(words: &[&str]) -> Result<String, Wrong> {
    let raw = |film: &Film, from, to| {
        let mut out = BufWriter::with_capacity(1 << 20, stdout().lock());
        film.raw(from, to, &mut out)?;
        let done = out.flush();
        done.map_err(|e| Wrong::new("disk", format!("Cannot write the pictures: {e}")))?;
        Ok(String::new())
    };
    match words {
        ["facts", file] => facts(Path::new(file)),
        ["raw", file] => Film::open(Path::new(file)).and_then(|f| raw(&f, 0, f.seconds())),
        ["raw", file, from, to] => raw(&Film::open(Path::new(file))?, number(from)?, number(to)?),
        ["part", file, from, to, out] => {
            let mut film = Film::open(Path::new(file))?;
            let film = part(&mut film, number(from)?, number(to)?, Path::new(out))?;
            Ok(format!("{} bytes, quality {}", film.size(), film.quality()))
        }
        ["pack", mods, out] => pack(Path::new(mods), Path::new(out)),
        _ => Err(Wrong::new("use", USAGE.to_owned())),
    }
}

pub fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    match run(&words.iter().map(String::as_str).collect::<Vec<_>>()) {
        Ok(said) if said.is_empty() => ExitCode::SUCCESS,
        Ok(said) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(wrong) => {
            eprintln!("{wrong}");
            ExitCode::from(if wrong.code == "use" { 2 } else { 1 })
        }
    }
}
