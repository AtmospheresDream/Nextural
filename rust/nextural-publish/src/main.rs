use nextural_publish::folder::shown;
use nextural_publish::{CLOSED, Event, Fault, Film, Open, Publication, Site, Take, open, public};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

const USAGE: &str = "usage: nextural-publish COMMAND FOLDER
  check    FOLDER                   what is wrong with the mod, and what the site will show
  record   FOLDER                   plays a level and films it
      --level MAP                   which level (the first one that has an exit)
      --skill N                     0 to 7 (2)
      --myself                      you play
  part     FOLDER FROM TO           chooses the part of the film, in seconds
  pictures FOLDER OUT               one PNG for each second of the part
  send     FOLDER                   asks in the browser, then publishes the mod and the film
      --say TEXT                    a word for the owner of nextural.dev
      --no-film                     publishes the mod without a film
  state    FOLDER                   what was sent, and whether it is public
everywhere:
  --game FOLDER                     the game (the Steam library)
  --work FOLDER                     where the film is kept (nextural-mods in the home folder)
  --json                            prints one object per line
  --site http://127.0.0.1:PORT      a site on this computer, for tests";

struct Order {
    words: Vec<String>,
    level: Option<String>,
    skill: u8,
    myself: bool,
    say: String,
    film: bool,
    game: Option<PathBuf>,
    work: Option<PathBuf>,
    json: bool,
    site: Site,
}

impl Order {
    fn read(mut given: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut order = Self {
            words: Vec::new(),
            level: None,
            skill: 2,
            myself: false,
            say: String::new(),
            film: true,
            game: None,
            work: None,
            json: false,
            site: Site::default(),
        };
        while let Some(word) = given.next() {
            let mut value = || given.next().ok_or(format!("{word} needs a value"));
            match word.as_str() {
                "--level" => order.level = Some(value()?),
                "--skill" => {
                    order.skill = value()?
                        .parse()
                        .ok()
                        .filter(|n| *n < 8)
                        .ok_or("--skill is a number from 0 to 7")?;
                }
                "--say" => order.say = value()?,
                "--game" => order.game = Some(value()?.into()),
                "--work" => order.work = Some(value()?.into()),
                "--site" => order.site = Site::local(&value()?).map_err(|f| f.text)?,
                "--myself" => order.myself = true,
                "--no-film" => order.film = false,
                "--json" => order.json = true,
                _ if word.starts_with('-') => return Err(format!("{word} is unknown\n{USAGE}")),
                _ => order.words.push(word),
            }
        }
        Ok(order)
    }

    fn publication(&self, folder: &str) -> Result<Publication, Vec<Fault>> {
        let found = || nxrun::games().into_iter().next();
        let Some(game) = self.game.clone().or_else(found) else {
            return Err(vec![Fault {
                code: "game",
                text: "Could not find Zortch. Set the game folder with --game FOLDER.".into(),
                file: None,
            }]);
        };
        let home = || {
            std::env::home_dir()
                .unwrap_or_default()
                .join("nextural-mods")
        };
        let work = self.work.clone().unwrap_or_else(home);
        let mut publication = Publication::new(folder.as_ref(), &game, &work)?;
        publication.site = self.site.clone();
        Ok(publication)
    }
}

struct Teller {
    json: bool,
}

impl Teller {
    fn say(&self, value: Value, words: &str) {
        if self.json {
            println!("{value}");
        } else {
            words.lines().for_each(|line| println!("{}", shown(line)));
        }
    }

    fn fault(&self, fault: &Fault) {
        if self.json {
            println!(
                "{}",
                json!({"event": "fault", "code": fault.code, "text": fault.text, "file": fault.file})
            );
        } else {
            eprintln!("{}", shown(&fault.to_string()));
        }
    }

    fn event(&self, event: Event) -> Option<Result<(), Vec<Fault>>> {
        match event {
            Event::Playing => self.say(json!({"event": "playing"}), "The level runs."),
            Event::Recorded(seconds) => {
                let words = format!("{seconds} seconds of film");
                let words = if seconds % 10 == 0 { &words } else { "" };
                self.say(json!({"event": "recorded", "seconds": seconds}), words);
            }
            Event::Said(line) => self.say(json!({"event": "said", "line": line}), &line),
            Event::Film(Ok(run)) => {
                let (from, to) = run.part;
                let time = f64::from(run.steps) / 60.0;
                let words = if run.finished {
                    format!("The run took {time:.1} seconds. The film shows seconds {from} to {to}.")
                } else {
                    format!("The level was not finished. The film shows seconds {from} to {to}.")
                };
                self.say(
                    json!({"event": "film", "map": run.map, "by": run.by, "steps": run.steps,
                        "finished": run.finished, "from": from, "to": to, "whole": run.whole()}),
                    &words,
                );
                return Some(Ok(()));
            }
            Event::Browser { address, number } => self.say(
                json!({"event": "browser", "address": address, "number": number}),
                &format!("Approve the upload in your browser. If it doesn't open, go to\n{address}\nCheck that the page shows {number} before you approve."),
            ),
            Event::Allowed => self.say(json!({"event": "allowed"}), "Upload approved. Sending files."),
            Event::Progress { done, all } => {
                self.say(json!({"event": "progress", "done": done, "all": all}), "");
            }
            Event::Checking => self.say(json!({"event": "checking"}), "Checking ..."),
            Event::Published { id, address } => {
                self.say(
                    json!({"event": "published", "id": id, "address": address}),
                    &format!("Published. {address}"),
                );
                return Some(Ok(()));
            }
            Event::Back { why } => {
                self.say(
                    json!({"event": "back", "why": why}),
                    &format!("Not published: {why}"),
                );
                return Some(Err(Vec::new()));
            }
            Event::Film(Err(fault)) | Event::Failed(fault) => return Some(Err(vec![fault])),
        }
        None
    }

    fn follow(&self, mut events: impl FnMut() -> Vec<Event>) -> Result<(), Vec<Fault>> {
        loop {
            for event in events() {
                if let Some(end) = self.event(event) {
                    return end;
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

fn check(order: &Order, tell: &Teller, folder: &str) -> Result<(), Vec<Fault>> {
    let publication = order.publication(folder)?;
    let facts = publication.facts();
    let asked = open(&publication.site);
    let taken = match &asked {
        Ok(Open::All) => ("all", ""),
        Ok(Open::Owner) => (
            "owner",
            "nextural.dev takes mods only from its owner at the moment.",
        ),
        Ok(Open::None) => ("none", CLOSED),
        Err(fault) if fault.is_final() => ("unknown", fault.text.as_str()),
        Err(_) => ("unknown", "nextural.dev does not answer."),
    };
    let known = public(&publication.site, &facts.id, &facts.version).unwrap_or(false);
    if tell.json {
        let levels: Vec<_> = facts
            .levels
            .iter()
            .map(|l| json!({"map": l.map, "title": l.title, "ends": l.ends}))
            .collect();
        println!(
            "{}",
            json!({"event": "checked", "id": facts.id, "title": facts.title,
                "version": facts.version, "author": facts.author, "about": facts.about,
                "levels": levels, "bytes": facts.bytes, "left_out": facts.left_out,
                "warnings": facts.warnings, "open": taken.0, "public": known})
        );
        return Ok(());
    }
    let mut lines = vec![
        format!("{} {} ({})", facts.title, facts.version, facts.id),
        format!("  made by: {}", facts.author),
        format!("  about: {}", facts.about),
        format!("  {} bytes as an archive", facts.bytes),
    ];
    let levels = facts.levels.iter();
    lines.extend(levels.map(|l| format!("  level: {} ({})", l.title, l.map)));
    lines.extend(facts.left_out.iter().map(|l| format!("  stays out: {l}")));
    lines.extend(facts.warnings.iter().map(|l| format!("  {l}")));
    lines.push(format!("Nothing is wrong with it. {}", taken.1));
    if known {
        lines.push(format!(
            "Version {} is already on nextural.dev. Give this version a higher number.",
            facts.version
        ));
    }
    for line in lines {
        println!("{}", shown(line.trim_end()));
    }
    Ok(())
}

fn record(order: &Order, tell: &Teller, folder: &str) -> Result<(), Vec<Fault>> {
    let mut publication = order.publication(folder)?;
    let levels = &publication.facts().levels;
    let first = || Some(levels.iter().find(|l| l.ends)?.map.clone());
    let map = match &order.level {
        Some(map) if map.contains("__") => map.clone(),
        Some(map) => format!("{}__{map}", publication.facts().id),
        None => first().ok_or_else(|| {
            vec![Fault {
                code: "mod",
                text: "The mod has no level with an exit. Choose one with --level and play it with --myself, or publish it with --no-film.".into(),
                file: None,
            }]
        })?,
    };
    let skill = order.skill;
    let take = if order.myself {
        Take::Person { map, skill }
    } else {
        Take::Pilot { map, skill }
    };
    let mut recording = publication.record(&take).map_err(|f| vec![f])?;
    tell.follow(|| recording.events())
}

fn part(order: &Order, tell: &Teller, folder: &str, from: u32, to: u32) -> Result<(), Vec<Fault>> {
    let mut publication = order.publication(folder)?;
    publication.part(from, to).map_err(|f| vec![f])?;
    if let Some(run) = publication.run() {
        tell.event(Event::Film(Ok(run)));
    }
    Ok(())
}

fn pictures(order: &Order, tell: &Teller, folder: &str, out: &str) -> Result<(), Vec<Fault>> {
    let publication = order.publication(folder)?;
    let (Some(run), Some(mut film)) = (publication.run(), publication.film()) else {
        return Err(vec![Fault {
            code: "film",
            text: "Record a film of this version first.".into(),
            file: None,
        }]);
    };
    let out = PathBuf::from(out);
    shots(&mut film, run.part, &out).map_err(|f| vec![f])?;
    let count = run.part.1 - run.part.0;
    tell.say(
        json!({"event": "pictures", "folder": out, "count": count}),
        &format!("{count} pictures are in {}", out.display()),
    );
    Ok(())
}

fn shots(film: &mut Film, (from, to): (u32, u32), out: &Path) -> Result<(), Fault> {
    let disk = |e: std::io::Error| Fault {
        code: "disk",
        text: format!("{}: {e}", out.display()),
        file: None,
    };
    std::fs::create_dir_all(out).map_err(disk)?;
    let mut rgb = Vec::new();
    for second in from..to {
        film.picture(second * 30, &mut rgb)?;
        let (dots, _) = rgb.as_chunks::<3>();
        let image = nxmap::Image {
            width: 960,
            height: 540,
            pixels: dots.iter().map(|[r, g, b]| [*r, *g, *b, 255]).collect(),
        };
        std::fs::write(out.join(format!("second_{second:03}.png")), image.encode())
            .map_err(disk)?;
    }
    Ok(())
}

fn send(order: &Order, tell: &Teller, folder: &str) -> Result<(), Vec<Fault>> {
    let mut publication = order.publication(folder)?;
    let mut sending = publication
        .send(&order.say, order.film)
        .map_err(|f| vec![f])?;
    tell.follow(|| sending.events())?;
    if order.film && !tell.json {
        println!("The film follows when it is turned into a video.");
    }
    Ok(())
}

fn state(order: &Order, tell: &Teller, folder: &str) -> Result<(), Vec<Fault>> {
    let publication = order.publication(folder)?;
    let Some(sent) = publication.sent() else {
        tell.say(
            json!({"event": "state", "state": "new"}),
            "You haven't sent it from here yet.",
        );
        return Ok(());
    };
    let site = &publication.site;
    let id = &publication.facts().id;
    let public = public(site, id, &sent.version).map_err(|f| vec![f])?;
    let (word, address, words) = if public {
        let address = site.page(&format!("/mods/{id}"));
        let words = format!("Version {} is public: {address}", sent.version);
        ("public", address, words)
    } else {
        let address = site.page("/account/mods");
        let words = format!(
            "Version {} has been sent. It isn't public yet. Check its status at {address}.",
            sent.version
        );
        ("sent", address, words)
    };
    tell.say(
        json!({"event": "state", "state": word, "version": sent.version, "id": sent.id, "when": sent.when, "address": address}),
        &words,
    );
    Ok(())
}

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--watch") {
        nxrun::watch::main();
        return ExitCode::SUCCESS;
    }
    let order = match Order::read(std::env::args().skip(1)) {
        Ok(order) => order,
        Err(why) => {
            eprintln!("{why}");
            return ExitCode::from(2);
        }
    };
    let tell = Teller { json: order.json };
    let words: Vec<_> = order.words.iter().map(String::as_str).collect();
    let done = match words.as_slice() {
        ["check", folder] => check(&order, &tell, folder),
        ["record", folder] => record(&order, &tell, folder),
        ["part", folder, from, to] if let (Ok(from), Ok(to)) = (from.parse(), to.parse()) => {
            part(&order, &tell, folder, from, to)
        }
        ["pictures", folder, out] => pictures(&order, &tell, folder, out),
        ["send", folder] => send(&order, &tell, folder),
        ["state", folder] => state(&order, &tell, folder),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(faults) => {
            for fault in &faults {
                tell.fault(fault);
            }
            ExitCode::FAILURE
        }
    }
}
