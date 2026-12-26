use super::list::unhex;
use super::place::{self, Disk, Kind};
use super::{
    Build, Error, LIST_MAX, List, Nextural, PROGRAM_MAX, Program, archive::check_program, read_list,
};
use crate::crypto::{hex, sha256};

const EARLY: i64 = 2 * 86_400;
const NAME_MAX: usize = 32;
const PROGRAM_FILE_MAX: usize = super::PROGRAM_UNPACKED_MAX as usize;
const FOEHN: &str = "nextural/for-foehn";
const LIST: &str = "nextural/for-foehn/list";
const ARCHIVE: &str = "nextural/for-foehn/foehn.zip";
const BACK: &str = "nextural/for-foehn/back.txt";
const KEPT: &str = "nextural/list.txt";

pub(super) const LOADERS: Shelf<'static> = Shelf {
    base: "nextural",
    file: "nextural.dll",
};

#[derive(Clone, Copy)]
pub(super) struct Shelf<'a> {
    pub base: &'a str,
    pub file: &'a str,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Line {
    pub name: String,
    pub sha256: [u8; 32],
}

pub(super) fn name_ok(name: &str) -> bool {
    name.len() <= NAME_MAX
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-'))
}

fn is_version(name: &str) -> bool {
    name.parse::<Build>().is_ok()
}

pub(super) fn in_time(list: &List, highest: u32, now: i64) -> Result<(), Error> {
    if list.serial < highest {
        return Err(Error::OldList);
    }
    if now < list.made.saturating_sub(EARLY) {
        return Err(Error::Early);
    }
    Ok(())
}

fn noted(disk: &impl Disk, path: &str) -> Option<Build> {
    let lines = place::small(disk, path)?;
    let (_, value) = lines.into_iter().find(|(key, _)| key == "from")?;
    value.parse().ok()
}

fn read_text(disk: &impl Disk, path: &str) -> String {
    let text = disk.read(path, place::SMALL).unwrap_or_default();
    String::from_utf8_lossy(&text).into_owned()
}

impl Shelf<'_> {
    pub fn at(&self, name: &str) -> String {
        format!("{}/{name}", self.base)
    }

    pub fn lines(&self, disk: &impl Disk) -> Vec<Line> {
        read_text(disk, &self.at("current.txt"))
            .split_inclusive('\n')
            .map_while(|line| {
                let (name, sum) = line.strip_suffix('\n')?.split_once(' ')?;
                name_ok(name).then_some(Line {
                    name: name.to_owned(),
                    sha256: unhex(sum.as_bytes())?,
                })
            })
            .take(2)
            .collect()
    }

    pub fn tried(&self, disk: &impl Disk) -> Option<(String, String)> {
        let text = read_text(disk, &self.at("tries.txt"));
        let (name, how) = text.strip_suffix('\n')?.split_once(' ')?;
        (name_ok(name) && matches!(how, "1" | "2" | "ok"))
            .then(|| (name.to_owned(), how.to_owned()))
    }

    pub fn swap(&self, disk: &impl Disk, name: &str, text: &str) -> Result<(), Error> {
        for n in 1..10_000u32 {
            let new = self.at(&format!("new-{n}-{name}"));
            match disk.create(&new, text.as_bytes()) {
                Err(Error::Changed) => continue,
                done => done?,
            }
            let done = disk.rename(&new, &self.at(name), true);
            if done.is_err() {
                let _ = disk.remove(&new, false);
            }
            return done;
        }
        Err(Error::Disk)
    }

    fn holds(&self, disk: &impl Disk, line: &Line) -> bool {
        let folder = self.at(&line.name);
        place::is(disk, &folder, Kind::Folder)
            && disk
                .read(&format!("{folder}/{}", self.file), PROGRAM_FILE_MAX)
                .is_ok_and(|data| sha256(&data) == line.sha256)
    }

    pub fn works(&self, disk: &impl Disk, running: &str) -> Result<(), Error> {
        match self.tried(disk) {
            Some((name, how)) if name == running && how != "ok" => {
                self.swap(disk, "tries.txt", &format!("{running} ok\n"))
            }
            _ => Ok(()),
        }
    }

    pub fn put(
        &self,
        disk: &impl Disk,
        keep: Option<&Line>,
        name: &str,
        program: &[u8],
    ) -> Result<(), Error> {
        if !name_ok(name) || keep.is_some_and(|line| line.name == name) {
            return Err(Error::Changed);
        }
        if disk.room()? < place::SPARE.saturating_add(program.len() as u64) {
            return Err(Error::DiskFull);
        }
        let line = Line {
            name: name.to_owned(),
            sha256: sha256(program),
        };
        if !self.holds(disk, &line) {
            self.lay(disk, &line, program)?;
        }
        let text: String = std::iter::once(&line)
            .chain(keep)
            .map(|line| {
                let sum = hex(&line.sha256);
                format!("{} {}\n", line.name, String::from_utf8_lossy(&sum))
            })
            .collect();
        self.swap(disk, "current.txt", &text)?;
        if self.tried(disk).is_some_and(|(tried, _)| tried == name) {
            let _ = disk.remove(&self.at("tries.txt"), false);
        }
        self.tidy(disk);
        Ok(())
    }

    fn lay(&self, disk: &impl Disk, line: &Line, program: &[u8]) -> Result<(), Error> {
        let (folder, start) = (self.at(&line.name), self.at("new-"));
        let new = place::fresh(disk, &start)?;
        let done = disk
            .create(&format!("{new}/{}", self.file), program)
            .and_then(|()| {
                if !place::is(disk, &folder, Kind::Absent) {
                    place::aside(disk, &folder, &start)?;
                }
                disk.rename(&new, &folder, false)
            });
        if done.is_err() {
            let _ = place::remove_all(disk, &new);
            if self.holds(disk, line) {
                return Ok(());
            }
        }
        done
    }

    fn tidy(&self, disk: &impl Disk) {
        let lines = self.lines(disk);
        for found in disk.list(self.base).unwrap_or_default() {
            let (path, new) = (self.at(&found.name), found.name.starts_with("new-"));
            let old = is_version(&found.name) && !lines.iter().any(|line| line.name == found.name);
            let _ = match found.kind {
                Kind::Folder if new || old => place::remove_all(disk, &path),
                Kind::File if new => disk.remove(&path, false),
                _ => Ok(()),
            };
        }
    }

    pub fn choose(&self, disk: &impl Disk, given: Build) -> Option<String> {
        let tried = self.tried(disk);
        let left = noted(disk, &self.at("state.txt")) == Some(given);
        for (first, line) in [true, false].into_iter().zip(self.lines(disk)) {
            let how = tried
                .as_ref()
                .filter(|(name, _)| first && *name == line.name)
                .map(|(_, how)| how.as_str());
            if how == Some("2") {
                continue;
            }
            if !line.name.parse::<Build>().is_ok_and(|v| v > given || left) {
                return None;
            }
            if !self.holds(disk, &line) {
                continue;
            }
            if first && how != Some("ok") {
                let count = if how.is_some() { 2 } else { 1 };
                let text = format!("{} {count}\n", line.name);
                if self.swap(disk, "tries.txt", &text).is_err() {
                    continue;
                }
            }
            return Some(line.name);
        }
        None
    }

    pub fn take(
        &self,
        disk: &impl Disk,
        game: &impl Disk,
        given: Build,
        keys: &[[u8; 32]],
        now: i64,
        serial_min: u32,
    ) -> Result<(), Error> {
        for folder in [LOADERS.base, FOEHN] {
            match game.kind(folder)? {
                Kind::Folder => {}
                Kind::Absent => return Ok(()),
                _ => return Err(Error::Linked),
            }
        }
        if place::is(game, LIST, Kind::Absent) {
            return Ok(());
        }
        let list = read_list(&game.read(LIST, LIST_MAX)?, keys)?;
        let highest = place::serial(disk, &self.at("state.txt"));
        in_time(&list, highest.max(serial_min), now)?;
        if now >= list.until {
            return Err(Error::Stale);
        }
        let sum = game.read(ARCHIVE, PROGRAM_MAX).map(|data| sha256(&data));
        let is_it = |own: &&Nextural| sum == Ok(own.foehn.sha256);
        let offers = [list.nextural.as_ref(), list.beta.as_ref()];
        let mut offers = offers.into_iter().flatten();
        let Some(own) = offers.clone().find(is_it).or(offers.next()) else {
            return Ok(());
        };
        let loader = LOADERS.lines(game).into_iter().next();
        let loader = loader.and_then(|line| line.name.parse::<Build>().ok());
        if loader.is_some_and(|version| version != own.version) {
            return Ok(());
        }
        let lines = self.lines(disk);
        let new = own.version.to_string();
        let tried = self.tried(disk);
        let gave_up = |name: &str| {
            let is = |(tried, how): &(String, String)| tried == name && how == "2";
            tried.as_ref().is_some_and(is)
        };
        let left = noted(disk, &self.at("state.txt")) == Some(given);
        let runs = lines
            .iter()
            .find(|line| !gave_up(&line.name))
            .and_then(|line| line.name.parse().ok())
            .filter(|v| *v > given || left)
            .unwrap_or(given);
        let back = runs.beta > 0
            && own.version < runs
            && list
                .nextural
                .as_ref()
                .is_some_and(|v| v.version == own.version)
            && noted(game, BACK) == Some(runs)
            && !gave_up(&new);
        let known = match lines.iter().find(|line| line.name == new) {
            Some(line) => gave_up(&new) || runs >= own.version && self.holds(disk, line),
            None => runs > own.version,
        };
        if !back && (own.version <= given && !left || known) {
            return Ok(());
        }
        let program = check_program(
            Program::Foehn,
            &own.foehn,
            &game.read(ARCHIVE, PROGRAM_MAX)?,
        )?;
        let leaves = left || own.version < given;
        if list.serial > highest || leaves != left {
            let mut text = format!("serial = {}\n", list.serial.max(highest));
            if leaves {
                text.push_str(&format!("from = {given}\n"));
            }
            self.swap(disk, "state.txt", &text)?;
        }
        let proven = tried.as_ref().is_some_and(|(name, how)| {
            how == "ok" && lines.first().is_some_and(|line| line.name == *name)
        });
        let mut keep = lines.iter().skip(usize::from(!proven));
        let keep = keep.find(|line| line.name != new && runs != given);
        self.put(disk, keep, &new, &program)
    }
}

pub(super) fn handed(game: &impl Disk, list: &[u8], sum: &[u8; 32]) -> bool {
    [LOADERS.base, FOEHN]
        .iter()
        .all(|folder| place::is(game, folder, Kind::Folder))
        && game.read(LIST, LIST_MAX).is_ok_and(|have| have == list)
        && game
            .read(ARCHIVE, PROGRAM_MAX)
            .is_ok_and(|data| sha256(&data) == *sum)
}

pub(super) fn keep(game: &impl Disk, list: &[u8]) -> Result<(), Error> {
    let list = core::str::from_utf8(list).map_err(|_| Error::Damaged)?;
    place::own(game, LOADERS.base)?;
    LOADERS.swap(game, "list.txt", list)
}

pub(super) fn kept(game: &impl Disk) -> Option<Vec<u8>> {
    game.read(KEPT, LIST_MAX).ok()
}

pub(super) fn hand(
    game: &impl Disk,
    list: &[u8],
    archive: &[u8],
    from: Option<Build>,
) -> Result<(), Error> {
    if game.room()? < place::SPARE.saturating_add(archive.len() as u64) {
        return Err(Error::DiskFull);
    }
    place::own(game, LOADERS.base)?;
    place::own(game, FOEHN)?;
    if !place::is(game, BACK, Kind::Absent) {
        game.remove(BACK, false)?;
    }
    let back = from.map(|from| format!("from = {from}\n"));
    let back = back.as_ref().map(|text| (BACK, text.as_bytes()));
    for (path, data) in [(LIST, list), (ARCHIVE, archive)].into_iter().chain(back) {
        let new = format!("{path}.new");
        let _ = game.remove(&new, false);
        game.create(&new, data)?;
        game.rename(&new, path, true)?;
    }
    Ok(())
}
