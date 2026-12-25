use super::list::unhex;
use super::place::{self, Disk, Kind};
use super::{
    Error, LIST_MAX, List, PROGRAM_MAX, Program, Version, archive::check_program, read_list,
};
use crate::crypto::{hex, sha256};

const EARLY: i64 = 2 * 86_400;
const NAME_MAX: usize = 32;
const PROGRAM_FILE_MAX: usize = super::PROGRAM_UNPACKED_MAX as usize;
const FOEHN: &str = "nextural/for-foehn";
const LIST: &str = "nextural/for-foehn/list";
const ARCHIVE: &str = "nextural/for-foehn/foehn.zip";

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
    name.parse::<Version>().is_ok_and(|v| v.to_string() == name)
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

    pub fn choose(&self, disk: &impl Disk, given: Version) -> Option<String> {
        let tried = self.tried(disk);
        for (first, line) in [true, false].into_iter().zip(self.lines(disk)) {
            let how = tried
                .as_ref()
                .filter(|(name, _)| first && *name == line.name)
                .map(|(_, how)| how.as_str());
            if how == Some("2")
                || !line.name.parse::<Version>().is_ok_and(|v| v > given)
                || !self.holds(disk, &line)
            {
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
        given: Version,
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
        let Some(own) = list.nextural else {
            return Ok(());
        };
        let lines = self.lines(disk);
        let new = own.version.to_string();
        let failed = self.tried(disk) == Some((new.clone(), "2".to_owned()));
        let known = |line: &Line| match line.name.parse::<Version>() {
            Ok(have) if have == own.version => failed || self.holds(disk, line),
            have => have.is_ok_and(|have| have > own.version),
        };
        if own.version <= given || lines.iter().any(known) {
            return Ok(());
        }
        let program = check_program(
            Program::Foehn,
            &own.foehn,
            &game.read(ARCHIVE, PROGRAM_MAX)?,
        )?;
        if list.serial > highest {
            self.swap(disk, "state.txt", &format!("serial = {}\n", list.serial))?;
        }
        let proven = self.tried(disk).is_some_and(|(name, how)| {
            how == "ok" && lines.first().is_some_and(|line| line.name == name)
        });
        let mut keep = lines.iter().skip(usize::from(!proven));
        let keep = keep.find(|line| line.name != new);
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

pub(super) fn hand(game: &impl Disk, list: &[u8], archive: &[u8]) -> Result<(), Error> {
    if game.room()? < place::SPARE.saturating_add(archive.len() as u64) {
        return Err(Error::DiskFull);
    }
    place::own(game, LOADERS.base)?;
    place::own(game, FOEHN)?;
    for (path, data) in [(LIST, list), (ARCHIVE, archive)] {
        let new = format!("{path}.new");
        let _ = game.remove(&new, false);
        game.create(&new, data)?;
        game.rename(&new, path, true)?;
    }
    Ok(())
}
