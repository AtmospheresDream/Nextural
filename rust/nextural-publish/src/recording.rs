use crate::folder;
use crate::sending::text;
use crate::{Event, Fault, PART, RATE, Run, Take, nextural};
use nxfilm::{Film, Packer, Wrong};
use nxparse::mods::Version;
use nxrun::files::write_atomic;
use nxrun::takes::{self, By, Order, Played, Takes};
use nxrun::{Folder, Start};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

const PEEK: Duration = Duration::from_millis(20);

impl From<Wrong> for Fault {
    fn from(wrong: Wrong) -> Self {
        Self::new(wrong.code, wrong.text)
    }
}

pub struct Recording {
    told: Receiver<Event>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Recording {
    pub fn events(&mut self) -> Vec<Event> {
        self.told.try_iter().collect()
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        self.stop();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub(crate) struct Studio {
    pub id: String,
    pub from: PathBuf,
    pub folder: Folder,
    pub start: Start,
    pub own: PathBuf,
    pub tree: [u8; 32],
    pub take: Take,
}

impl Studio {
    pub fn begin(self) -> Recording {
        let (tell, told) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        let thread = std::thread::spawn(move || {
            let end = self.film(&tell, &stopped);
            let _ = tell.send(Event::Film(end));
        });
        Recording {
            told,
            stop,
            thread: Some(thread),
        }
    }

    fn film(&self, tell: &Sender<Event>, stop: &AtomicBool) -> Result<Run, Fault> {
        let disk = |e: std::io::Error| Fault::new("disk", format!("{}: {e}", self.own.display()));
        fs::create_dir_all(&self.own).map_err(disk)?;
        let crashed = |why: String| Fault::new("crashed", why);
        self.folder
            .install(&self.from, &self.id)
            .map_err(|why| Fault::new("mod", why))?;
        let now = folder::read(&self.from)
            .ok()
            .and_then(|found| folder::pack(&self.id, &found.files, <[u8]>::to_vec).ok());
        if now.is_none_or(|packed| packed.tree != self.tree) {
            return Err(Fault::new(
                "mod",
                "The mod has changed in the meantime. Check it again.",
            ));
        }
        let (map, skill, by) = match &self.take {
            Take::Pilot { map, skill } => (map, *skill, By::Pilot),
            Take::Person { map, skill } => (map, *skill, By::Person),
        };
        let order = Order {
            id: self.id.clone(),
            map: map
                .strip_prefix(&format!("{}__", self.id))
                .unwrap_or(map)
                .to_owned(),
            skill: skill.into(),
            by,
            film: true,
        };
        let recording = self.own.join("recording.nxf");
        let mut takes = Takes::begin(&self.folder, &self.start, &order).map_err(crashed)?;
        let mut packer: Option<Packer> = None;
        let mut seconds = 0;
        loop {
            if stop.load(Ordering::Relaxed) {
                takes.stop();
            }
            for take in takes.events() {
                match take {
                    takes::Take::Playing(_) => {
                        let _ = tell.send(Event::Playing);
                    }
                    takes::Take::Said(line) => {
                        let _ = tell.send(Event::Said(line));
                    }
                    takes::Take::Filming => {
                        drop(packer.take());
                        packer = Some(Packer::new(&self.folder.mods, &recording)?);
                    }
                    takes::Take::Log(line) if older(&line) => return Err(old()),
                    takes::Take::Log(_) => {}
                    takes::Take::Ended(Ok(played)) => {
                        return develop(packer, played, &self.own, &self.tree);
                    }
                    takes::Take::Ended(Err(lost)) => {
                        let filmed = packer.is_some() && seconds >= *PART.start();
                        return match lost.part {
                            Some(played) if by == By::Person && filmed => {
                                develop(packer, played, &self.own, &self.tree)
                            }
                            _ if stop.load(Ordering::Relaxed) || lost.code == "stopped" => {
                                Err(Fault::stopped())
                            }
                            _ => Err(Fault::new(lost.code, lost.text)),
                        };
                    }
                }
            }
            if let Some(packer) = &mut packer {
                let now = packer.step()?;
                if now != seconds {
                    seconds = now;
                    let _ = tell.send(Event::Recorded(seconds));
                }
            }
            std::thread::sleep(PEEK);
        }
    }
}

fn old() -> Fault {
    Fault::new(
        "old",
        "Install the newest Nextural first. This one cannot film.",
    )
}

fn older(line: &str) -> bool {
    let version = |text: &str| text.split('-').next()?.parse::<Version>().ok();
    let game = line.strip_prefix("Nextural ").and_then(version);
    game.zip(version(nextural()))
        .is_some_and(|(game, own)| game < own)
}

fn develop(
    packer: Option<Packer>,
    played: Played,
    own: &Path,
    tree: &[u8; 32],
) -> Result<Run, Fault> {
    let packer = packer.ok_or_else(old)?;
    for name in ["recording.nxf", "run.json", "run.nxf"] {
        let _ = fs::remove_file(own.join(name));
    }
    let mut film = packer.finish()?;
    if played.finished && film.seconds() + 1 < played.steps / RATE {
        return Err(Fault::new(
            "film",
            "The film stopped before the run was over. Look whether the disk is full.",
        ));
    }
    let mut run = Run {
        map: played.map,
        skill: played.skill as u8,
        by: match played.by {
            By::Pilot => "pilot",
            By::Person => "person",
        },
        steps: played.steps,
        finished: played.finished,
        secrets: played.secrets,
        needed: played.needed,
        seconds: film.seconds(),
        part: (0, 0),
        tree: text(tree),
    };
    if run.seconds < *PART.start() {
        return Err(Fault::new(
            "short",
            format!(
                "The run has {} seconds, and a film needs at least {}. Send the mod without a film.",
                run.seconds,
                PART.start()
            ),
        ));
    }
    for quiet in [false, true] {
        let Some(part) = nxfilm::whole(&mut film, &run.avoid(), quiet)? else {
            continue;
        };
        run.part = part;
        match cut(&mut film, &run, own) {
            Err(fault) if fault.code == "flashes" => {}
            done => return done.map(|()| run),
        }
    }
    Err(Fault::new(
        "flashes",
        "No part of the film can be shown: everywhere it flashes too often or shows a secret. Film again, or send the mod without a film.",
    ))
}

fn clock(second: u32) -> String {
    format!("{}:{:02}", second / 60, second % 60)
}

pub(crate) fn choose(film: &Film, run: &Run, from: u32, to: u32) -> Result<(), Fault> {
    if to > film.seconds() {
        return Err(Fault::new(
            "long",
            format!("The film has {} seconds.", film.seconds()),
        ));
    }
    let shown = |(a, b): &(u32, u32)| *a < to && *b > from;
    if let Some((a, _)) = run.avoid().iter().find(|part| shown(part)) {
        return Err(Fault::new(
            "secret",
            format!(
                "The film shows a secret at {}. Choose another part.",
                clock((*a).max(from))
            ),
        ));
    }
    Ok(())
}

pub(crate) fn cut(film: &mut Film, run: &Run, own: &Path) -> Result<(), Fault> {
    let disk = |e: std::io::Error| Fault::new("disk", format!("{}: {e}", own.display()));
    let (from, to) = run.part;
    let fresh = own.join("part.nxf");
    let done = nxfilm::part(film, from, to, &fresh);
    if done.is_err() {
        let _ = fs::remove_file(&fresh);
    }
    done?;
    fs::rename(&fresh, own.join("run.nxf")).map_err(disk)?;
    write_atomic(&own.join("run.json"), run.text().as_bytes()).map_err(disk)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use nxfilm::{HEIGHT, RATE, RAW, WIDTH};

    const SECONDS: u32 = 14;

    fn piece(second: u32) -> Vec<u8> {
        let mut raw = Vec::with_capacity(RAW * RATE as usize + 2);
        for n in 0..RATE {
            let blink = second == 12 && n / 3 % 2 == 0;
            for y in 0..HEIGHT {
                raw.extend((0..WIDTH).map(|x| match blink {
                    true => 235,
                    false => {
                        40 + ((x + (second * RATE + n) as usize * 4) / 32 * 7 + y / 32 * 5) as u8
                            % 60
                    }
                }));
            }
            raw.resize(raw.len() + RAW - WIDTH * HEIGHT, 128);
        }
        raw.extend([
            u8::from(second == 0) | u8::from(second + 1 == SECONDS) << 1,
            0,
        ]);
        raw
    }

    fn played(secrets: Vec<u32>, needed: Vec<u32>) -> Played {
        Played {
            map: "yard__yard".into(),
            skill: 2,
            by: By::Pilot,
            steps: SECONDS * 60 - 7,
            finished: true,
            secrets,
            needed,
            route: String::new(),
            keys: String::new(),
        }
    }

    #[test]
    fn an_older_game_is_known_by_the_first_line_of_its_log() {
        assert!(older("Nextural 1.0.1") && older("Nextural 1.0.2-beta.1"));
        let own = format!("Nextural {}", include_str!("../../../VERSION").trim());
        assert!(!older(&own) && !older("Nextural 99.0.0") && !older("Nextural is here"));
    }

    #[test]
    fn a_film_dims_flashes_and_leaves_out_secrets_that_nobody_needed() {
        let own = std::env::temp_dir().join(format!("nx-recording-{}", std::process::id()));
        fs::create_dir_all(&own).unwrap();
        let film = |played| {
            let mut packer = Packer::new(&own, &own.join("recording.nxf")).unwrap();
            for second in 0..SECONDS {
                let name = format!("test_film_{}.yuv", second + 1);
                fs::write(own.join(name), piece(second)).unwrap();
                packer.step().unwrap();
            }
            develop(Some(packer), played, &own, &[7; 32])
        };
        let run = film(played(vec![130], vec![130])).unwrap();
        assert_eq!(
            (run.seconds, run.part, run.whole()),
            (SECONDS, (0, SECONDS), true)
        );
        assert_eq!(
            Run::read(&fs::read(own.join("run.json")).unwrap()),
            Some(run.clone())
        );
        let mut shown = Film::open(&own.join("run.nxf")).unwrap();
        assert_eq!(shown.seconds(), SECONDS);
        assert!(shown.flashes(0, SECONDS).unwrap() <= 3.0);

        let mut whole = Film::open(&own.join("recording.nxf")).unwrap();
        assert!(whole.flashes(0, SECONDS).unwrap() > 3.0);
        let told = |run: &Run, from, to| choose(&whole, run, from, to).map_err(|f| f.text);
        assert_eq!(told(&run, 5, 14), Ok(()));
        let shy = Run {
            needed: Vec::new(),
            ..run.clone()
        };
        assert_eq!(told(&shy, 8, 11), Ok(()));
        assert!(told(&shy, 5, 11).unwrap_err().contains("secret at 0:05"));
        assert_eq!(told(&run, 8, 15), Err("The film has 14 seconds.".into()));
        for (part, code) in [((3, 4), "short"), ((9, 3), "short"), ((8, 40), "short")] {
            let wrong = cut(
                &mut whole,
                &Run {
                    part,
                    ..run.clone()
                },
                &own,
            )
            .unwrap_err();
            assert_eq!(wrong.code, code);
        }
        assert_eq!(Film::open(&own.join("run.nxf")).unwrap().seconds(), SECONDS);

        let wrong = film(played(vec![130, 400, 700], Vec::new())).unwrap_err();
        assert_eq!(wrong.code, "flashes");
        let longer = Played {
            steps: 1_200,
            ..played(vec![], vec![])
        };
        assert_eq!(film(longer).unwrap_err().code, "film");
        assert!(!own.join("run.json").exists() && !own.join("run.nxf").exists());
        assert_eq!(
            develop(None, played(vec![], vec![]), &own, &[7; 32])
                .unwrap_err()
                .code,
            "old"
        );
        fs::remove_dir_all(own).unwrap();
    }
}
