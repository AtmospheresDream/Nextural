mod browser;
#[cfg(unix)]
mod curl;
pub mod folder;
mod recording;
mod sending;
mod site;
#[cfg(windows)]
mod winhttp;

pub use nxfilm::Film;
pub use recording::Recording;
pub use sending::{CLOSED, Sending};
pub use site::{Open, Site, open, public};

use folder::Packed;
use nxparse::content::within;
use nxparse::get::{
    OPEN_ARCHIVE_MAX, OPEN_FILE_MAX, OPEN_UNPACKED_MAX, OPEN_WORK_MAX, check_inside, check_names,
    check_open_archive, check_words, words,
};
use nxparse::mods::Summary;
use nxrun::files::{read_plain, write_atomic};
use recording::Studio;
use sending::{Parcel, sum};
use serde_json::{Value, json};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

pub const PART: std::ops::RangeInclusive<u32> = 2..=90;
const NOTE_MAX: usize = 4_096;
const SAY_MAX: usize = 500;
const RATE: u32 = 60;
const NOTICED: (u32, u32) = (2, 5);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub code: &'static str,
    pub text: String,
    pub file: Option<String>,
}

impl Fault {
    pub fn new(code: &'static str, text: impl Into<String>) -> Self {
        Self {
            code,
            text: text.into(),
            file: None,
        }
    }

    pub fn is_final(&self) -> bool {
        self.code == "windows"
    }

    pub(crate) fn offline() -> Self {
        #[cfg(windows)]
        if winhttp::too_old() {
            return Self::new(
                "windows",
                "This Windows is too old for a safe connection to nextural.dev. Publish from another computer.",
            );
        }
        Self::new(
            "offline",
            "nextural.dev does not answer. Your film is kept. Try again later.",
        )
    }

    pub(crate) fn stopped() -> Self {
        Self::new("stopped", "Stopped.")
    }

    pub(crate) fn waits() -> Self {
        Self::new(
            "waits",
            "It is still being checked. nextural.dev, My mods, says how it stands.",
        )
    }

    pub(crate) fn refused() -> Self {
        Self::new(
            "refused",
            "You did not allow it in the browser, or ten minutes are over.",
        )
    }
}

impl From<folder::Wrong> for Fault {
    fn from(wrong: folder::Wrong) -> Self {
        Self {
            code: "mod",
            text: wrong.why,
            file: wrong.file,
        }
    }
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.file {
            Some(file) => write!(f, "{file}: {}", self.text),
            None => f.write_str(&self.text),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Playing,
    Recorded(u32),
    Said(String),
    Film(Result<Run, Fault>),
    Browser { address: String, number: String },
    Allowed,
    Progress { done: u64, all: u64 },
    Checking,
    Published { id: String, address: String },
    Back { why: String },
    Failed(Fault),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Take {
    Pilot { map: String, skill: u8 },
    Person { map: String, skill: u8 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Level {
    pub map: String,
    pub title: String,
    pub ends: bool,
}

#[derive(Clone, Debug)]
pub struct Facts {
    pub id: String,
    pub title: String,
    pub version: String,
    pub author: String,
    pub about: String,
    pub levels: Vec<Level>,
    pub bytes: u64,
    pub left_out: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub map: String,
    pub skill: u8,
    pub by: &'static str,
    pub steps: u32,
    pub finished: bool,
    pub secrets: Vec<u32>,
    pub needed: Vec<u32>,
    pub seconds: u32,
    pub part: (u32, u32),
    tree: String,
}

impl Run {
    pub fn whole(&self) -> bool {
        self.part == (0, self.seconds)
    }

    pub fn avoid(&self) -> Vec<(u32, u32)> {
        let shown = self.secrets.iter().filter(|s| !self.needed.contains(s));
        shown
            .map(|step| {
                let second = step / RATE;
                (second.saturating_sub(NOTICED.0), second + NOTICED.1 + 1)
            })
            .collect()
    }

    fn text(&self) -> String {
        json!({
            "map": self.map, "skill": self.skill, "by": self.by, "steps": self.steps,
            "finished": self.finished, "secrets": self.secrets, "needed": self.needed,
            "seconds": self.seconds, "part": [self.part.0, self.part.1], "tree": self.tree,
        })
        .to_string()
    }

    fn read(data: &[u8]) -> Option<Self> {
        let of: Value = serde_json::from_slice(data).ok()?;
        let words = |key: &str| Some(of.get(key)?.as_str()?.to_owned());
        let steps = |key: &str| -> Option<Vec<u32>> {
            let all = of.get(key)?.as_array()?.iter();
            all.map(|n| n.as_u64()?.try_into().ok()).collect()
        };
        let [from, to] = steps("part")?.try_into().ok()?;
        Some(Self {
            map: words("map")?,
            skill: of.get("skill")?.as_u64()?.try_into().ok()?,
            by: ["pilot", "person"]
                .into_iter()
                .find(|by| words("by").as_deref() == Some(by))?,
            steps: of.get("steps")?.as_u64()?.try_into().ok()?,
            finished: of.get("finished")?.as_bool()?,
            secrets: steps("secrets")?,
            needed: steps("needed")?,
            seconds: of.get("seconds")?.as_u64()?.try_into().ok()?,
            part: (from, to),
            tree: words("tree")?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sent {
    pub id: String,
    pub version: String,
    pub when: u64,
}

pub struct Publication {
    pub site: Site,
    pub host: nxrun::Host,
    pub game: PathBuf,
    folder: PathBuf,
    work: PathBuf,
    own: PathBuf,
    facts: Facts,
    packed: Packed,
}

impl Publication {
    pub fn new(folder: &Path, game: &Path, work: &Path) -> Result<Self, Vec<Fault>> {
        let one = |code, text: String| vec![Fault::new(code, text)];
        let faults = |all: Vec<folder::Wrong>| all.into_iter().map(Fault::from).collect::<Vec<_>>();
        let folder = nxrun::system::real_path(folder)
            .map_err(|e| one("mod", format!("{}: {e}", folder.display())))?;
        let game = nxrun::games::folder(game).map_err(|why| one("game", why))?;
        let found = folder::read(&folder).map_err(faults)?;
        folder::game(&game, &found.files).map_err(faults)?;
        checked(&folder)?;
        let levels = levels(&folder, &game, &found)?;
        let summary = &found.summary;
        let packed = folder::pack(&summary.id, &found.files, nxmap::deflate)
            .map_err(|why| one("mod", why))?;
        let large = |f: &&folder::File| f.data.len() > OPEN_FILE_MAX as usize;
        let (small, whole) = (packed.archive.len(), u64::from(packed.unpacked));
        let mut wrong: Vec<_> = found.files.iter().filter(large).map(too_large).collect();
        for (what, size, most) in [
            ("The packed mod", small as u64, OPEN_ARCHIVE_MAX as u64),
            ("The unpacked mod", whole, OPEN_UNPACKED_MAX),
        ] {
            if size > most {
                let text = format!("{what} has {}, and {} are allowed.", mib(size), mib(most));
                wrong.push(Fault::new("mod", text));
            }
        }
        if !wrong.is_empty() {
            return Err(wrong);
        }
        accepted(summary, &packed.archive).map_err(|why| one("mod", why))?;
        let own = work.join(".publish").join(&summary.id);
        Ok(Self {
            site: Site::default(),
            host: nxrun::Host::default(),
            facts: facts(summary, levels, &found, packed.archive.len()),
            folder,
            game,
            work: work.into(),
            own,
            packed,
        })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn facts(&self) -> &Facts {
        &self.facts
    }

    pub fn run(&self) -> Option<Run> {
        let run = Run::read(&read_plain(&self.own.join("run.json"), 65_536)?)?;
        (run.tree == sending::text(&self.packed.tree)).then_some(run)
    }

    pub fn film(&self) -> Option<Film> {
        self.run()?;
        Film::open(&self.own.join("recording.nxf")).ok()
    }

    pub fn record(&mut self, take: &Take) -> Result<Recording, Fault> {
        let (Take::Pilot { map, .. } | Take::Person { map, .. }) = take;
        let level = self.facts.levels.iter().find(|l| l.map == *map);
        let level = level.ok_or_else(|| Fault::new("mod", format!("There is no level {map}.")))?;
        let pilot = matches!(take, Take::Pilot { .. });
        if pilot && !level.ends {
            return Err(Fault::new(
                "stuck",
                format!(
                    "{} has no exit. Play it yourself, or publish the mod without a film.",
                    level.title
                ),
            ));
        }
        let crashed = |why: String| Fault::new("crashed", why);
        let folder = nxrun::Folder::open(&self.game, &self.work).map_err(crashed)?;
        let starts = self.host.starts(&folder.game, &folder.work, pilot);
        let start = starts.map_err(crashed)?.into_iter().next();
        let studio = Studio {
            id: self.facts.id.clone(),
            from: self.folder.clone(),
            folder,
            start: start.ok_or_else(|| crashed(nxrun::host::NONE.into()))?,
            own: self.own.clone(),
            tree: self.packed.tree,
            take: take.clone(),
        };
        Ok(studio.begin())
    }

    pub fn part(&mut self, from: u32, to: u32) -> Result<(), Fault> {
        let (Some(mut run), Some(mut film)) = (self.run(), self.film()) else {
            return Err(no_film());
        };
        recording::choose(&film, &run, from, to)?;
        run.part = (from, to);
        recording::cut(&mut film, &run, &self.own)
    }

    pub fn sent(&self) -> Option<Sent> {
        let text = String::from_utf8(read_plain(&self.own.join("sent.txt"), 4_096)?).ok()?;
        let mut words = text.split_whitespace().map(str::to_owned);
        Some(Sent {
            id: words.next()?,
            version: words.next()?,
            when: words.next()?.parse().ok()?,
        })
    }

    fn keep(&self, name: &str, data: &[u8]) -> Result<PathBuf, Fault> {
        let path = self.own.join(name);
        fs::create_dir_all(&self.own)
            .and_then(|()| write_atomic(&path, data))
            .map_err(|e| Fault::new("disk", format!("{}: {e}", path.display())))?;
        Ok(path)
    }

    pub fn send(&mut self, say: &str, film: bool) -> Result<Sending, Fault> {
        let say = say.trim();
        if say.chars().count() > SAY_MAX || say.chars().any(|c| c.is_control() || folder::turns(c))
        {
            return Err(Fault::new(
                "say",
                format!("Your words can have {SAY_MAX} characters, in one line."),
            ));
        }
        let mut parts = Vec::new();
        let (mut film_note, mut run_note) = (Value::Null, Value::Null);
        if film {
            let run = self.run().ok_or_else(no_film)?;
            let path = self.own.join("run.nxf");
            let data = fs::File::open(&path).and_then(|file| {
                let mut data = Vec::new();
                file.take(FILM_MAX + 1).read_to_end(&mut data)?;
                Ok(data)
            });
            let data = data.map_err(|e| Fault::new("film", format!("{}: {e}", path.display())))?;
            if data.len() as u64 > FILM_MAX {
                return Err(Fault::new("film", "The film is too large. Make it again."));
            }
            let (from, to) = run.part;
            film_note = json!({"size": data.len(), "sha256": sum(&data), "seconds": to - from});
            run_note = json!({
                "map": run.map, "skill": run.skill, "by": run.by, "steps": run.steps,
                "finished": run.finished, "whole": run.whole(),
            });
            parts.push(("film", path, data.len() as u64));
        }
        let Facts {
            id, version, title, ..
        } = &self.facts;
        let archive = &self.packed.archive;
        let note = json!({
            "format": 1, "nextural": nextural(), "say": say,
            "mod": {"id": id, "version": version, "title": title, "size": archive.len(), "sha256": sum(archive)},
            "film": film_note, "run": run_note,
        })
        .to_string();
        if note.len() > NOTE_MAX {
            return Err(Fault::new("say", "Your words are too long."));
        }
        let packed = self.keep("mod.zip", archive)?;
        self.keep("note.json", note.as_bytes())?;
        parts.insert(0, ("mod", packed, archive.len() as u64));
        let parcel = Parcel {
            site: self.site.clone(),
            id: id.clone(),
            version: version.clone(),
            note,
            files: parts,
            sent: self.own.join("sent.txt"),
            gone: OURS.iter().map(|name| self.own.join(name)).collect(),
        };
        Ok(parcel.send())
    }
}

fn mib(bytes: u64) -> String {
    format!("{:.1} MiB", bytes as f64 / 1_048_576.0)
}

fn too_large(file: &folder::File) -> Fault {
    let (size, most) = (file.data.len() as u64, u64::from(OPEN_FILE_MAX));
    Fault {
        code: "mod",
        text: format!("the file has {}, and {} are allowed", mib(size), mib(most)),
        file: Some(folder::shown(&file.name)),
    }
}

fn no_film() -> Fault {
    Fault::new(
        "film",
        "The film is missing or the mod has changed since you recorded it. Record a new film first.",
    )
}

const FILM_MAX: u64 = 26_214_400;
const OURS: [&str; 7] = [
    "recording.body",
    "recording.nxf",
    "part.nxf",
    "run.json",
    "run.nxf",
    "mod.zip",
    "note.json",
];

fn nextural() -> &'static str {
    let version = include_str!("../../../VERSION").trim();
    version.split('-').next().unwrap_or(version)
}

fn checked(folder: &Path) -> Result<(), Vec<Fault>> {
    let one = |text: String| vec![Fault::new("mod", text)];
    let checker = nxrun::check::checker(None).ok_or_else(|| {
        one("The program nextural-check is not beside this one. Unpack the whole download again, or run the installer of Nextural again.".into())
    })?;
    match nxrun::check::look(&checker, folder).map_err(one)? {
        (true, _) => Ok(()),
        (false, lines) => Err(lines
            .iter()
            .map(|l| Fault::new("mod", folder::shown(l)))
            .collect()),
    }
}

fn accepted(summary: &Summary, archive: &[u8]) -> Result<(), String> {
    let look = || {
        let found = check_open_archive(&summary.id, archive)
            .map_err(|why| format!("nextural.dev would refuse this mod: {why:?}"))?;
        check_inside(&found, |_, _| false)?;
        check_names(summary)?;
        words(summary)
            .into_iter()
            .try_for_each(|(what, text)| check_words(what, text))
    };
    within(OPEN_WORK_MAX, look)
        .unwrap_or_else(|| Err("Its files take too long to unpack and to check, so nextural.dev would refuse it. Save the pictures, sounds and scripts again with a usual program.".into()))
}

fn levels(folder: &Path, game: &Path, found: &folder::Mod) -> Result<Vec<Level>, Vec<Fault>> {
    let summary = &found.summary;
    let stock = nxmap::stock_textures(game).unwrap_or_default();
    let ours = found.files.iter().filter_map(|f| {
        let name = f.name.to_ascii_lowercase();
        let name = name.strip_prefix("mapskin/")?.strip_suffix(".png")?;
        Some(name.to_owned())
    });
    let textures: Vec<String> = stock.iter().cloned().chain(ours).collect();
    let scripts = found.files.iter().filter_map(|f| {
        let text = f.name.ends_with(".luau").then_some(&f.data)?;
        Some((f.name.as_str(), std::str::from_utf8(text).ok()?))
    });
    let scripts: Vec<(&str, &str)> = scripts.collect();
    let looked = folder::each(&summary.maps, |(id, dir)| {
        let of = |text| Fault {
            code: "mod",
            text,
            file: Some(dir.clone()),
        };
        let place = folder.join(dir);
        if !place.join("map.mdx4").is_file() {
            return Ok(false);
        }
        let map = nxmap::read_map(&place).map_err(|why| vec![of(why)])?;
        let mut told = nxmap::check_told(&map, &nxmap::told_in(&scripts, id));
        if !stock.is_empty() {
            told.extend(nxmap::check_textures(&map, &textures));
        }
        told.retain(|p| p.weight == nxmap::Weight::Error);
        if told.is_empty() {
            Ok(map.exits().next().is_some())
        } else {
            Err(told.into_iter().map(|p| of(p.message)).collect::<Vec<_>>())
        }
    });
    let mut all = Vec::new();
    let mut faults = Vec::new();
    for (((id, _), title), ends) in summary.maps.iter().zip(&summary.map_titles).zip(looked) {
        match ends {
            Ok(ends) => all.push((
                id,
                Level {
                    map: format!("{}__{id}", summary.id),
                    title: title.clone(),
                    ends,
                },
            )),
            Err(told) => faults.extend(told),
        }
    }
    if !faults.is_empty() {
        return Err(faults);
    }
    let episodes = summary.campaigns.iter().flat_map(|c| &c.episodes);
    let order: Vec<&String> = episodes.flat_map(|(_, maps)| maps).collect();
    all.sort_by_key(|(id, _)| {
        order
            .iter()
            .position(|map| map == id)
            .unwrap_or(order.len())
    });
    Ok(all.into_iter().map(|(_, level)| level).collect())
}

fn facts(summary: &Summary, levels: Vec<Level>, found: &folder::Mod, bytes: usize) -> Facts {
    Facts {
        id: summary.id.clone(),
        title: summary.title.clone(),
        version: summary.version.to_string(),
        author: summary.author.clone(),
        about: summary.description.clone(),
        levels,
        bytes: bytes as u64,
        left_out: found.left_out.clone(),
        warnings: found.warnings.clone(),
    }
}
