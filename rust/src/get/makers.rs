use super::Error;
use super::list::{text, unhex};
use super::place::{self, Disk, Kind};
use crate::mods::{Lines, pair, words};
use crate::vfs;

pub(super) const MAKERS: &str = "makers.txt";
const PATH: &str = "modsget/makers.txt";
const SIZE_MAX: usize = 1 << 20;
const LINES_MAX: usize = 16_384;
const SITES_MAX: usize = 4;

pub(super) type Key = [u8; 32];

#[derive(Clone, Debug, Eq, PartialEq)]
struct Kept {
    id: String,
    maker: Option<Key>,
    tree: Key,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct Makers {
    serials: Vec<(Key, u32)>,
    known: Vec<Key>,
    mods: Vec<Kept>,
}

fn kept<'a>(mut words: impl Iterator<Item = &'a str>) -> Option<Kept> {
    let (id, maker, tree) = (words.next()?, words.next()?, words.next()?);
    Some(Kept {
        id: Some(id).filter(|id| vfs::mod_id_ok(id))?.to_owned(),
        maker: match maker {
            "owner" => None,
            key => Some(unhex(key.as_bytes())?),
        },
        tree: unhex(tree.as_bytes())?,
    })
}

fn serial<'a>(mut words: impl Iterator<Item = &'a str>) -> Option<(Key, u32)> {
    Some((
        unhex(words.next()?.as_bytes())?,
        words.next()?.parse().ok()?,
    ))
}

impl Makers {
    pub fn read(disk: &impl Disk) -> Self {
        let mut all = Self::default();
        let data = disk.read(PATH, SIZE_MAX).unwrap_or_default();
        let Ok(lines) = Lines::up_to(&data, LINES_MAX) else {
            return all;
        };
        for (key, value) in lines.iter().filter_map(|(_, line)| pair(line)) {
            match key {
                "serial" => all.serials.extend(serial(words(value))),
                "known" => all.known.extend(unhex(value.as_bytes())),
                "mod" => all.mods.extend(kept(words(value))),
                _ => {}
            }
        }
        all
    }

    fn write(&self, disk: &impl Disk) -> Result<(), Error> {
        let serials = self
            .serials
            .iter()
            .map(|(key, serial)| format!("serial = {} {serial}\n", text(key)));
        let known = self
            .known
            .iter()
            .map(|key| format!("known = {}\n", text(key)));
        let mods = self.mods.iter().map(|of| {
            let maker = of.maker.map_or("owner".to_owned(), |key| text(&key));
            format!("mod = {} {maker} {}\n", of.id, text(&of.tree))
        });
        let all: String = serials.chain(known).chain(mods).collect();
        place::keep(disk, MAKERS, &all)
    }

    fn change(self, disk: &impl Disk, change: impl FnOnce(&mut Self)) -> Result<(), Error> {
        let mut new = self.clone();
        change(&mut new);
        if new == self { Ok(()) } else { new.write(disk) }
    }

    pub fn serials(&self) -> &[(Key, u32)] {
        &self.serials
    }

    pub fn saw(self, disk: &impl Disk, keys: &[Key], serial: u32) -> Result<(), Error> {
        self.change(disk, |all| {
            for key in keys {
                all.serials.retain(|(of, _)| of != key);
                all.serials.push((*key, serial));
            }
            let extra = all.serials.len().saturating_sub(SITES_MAX);
            all.serials.drain(..extra);
        })
    }

    pub fn knows(&self, maker: &Key) -> bool {
        self.known.contains(maker)
    }

    pub fn of(&self, id: &str, tree: &Key) -> Option<(Option<Key>, bool)> {
        let mut lines = self.mods.iter().filter(|of| of.id == id);
        let exact = lines.clone().find(|of| of.tree == *tree);
        let found = exact.or_else(|| lines.next())?;
        Some((found.maker, exact.is_some()))
    }

    pub fn take(
        self,
        disk: &impl Disk,
        id: &str,
        maker: Option<Key>,
        tree: &Key,
        here: &Key,
    ) -> Result<(), Error> {
        self.change(disk, |all| {
            if let Some(key) = maker.filter(|key| !all.known.contains(key)) {
                all.known.push(key);
            }
            let new = Kept {
                id: id.to_owned(),
                maker,
                tree: *tree,
            };
            all.mods
                .retain(|of| of.id != id || of.tree == *here && of.tree != *tree);
            all.mods.insert(0, new);
        })
    }

    pub fn any_open(&self, disk: &impl Disk) -> bool {
        self.mods.iter().any(|of| {
            of.maker.is_some() && place::is(disk, &format!("mods/{}", of.id), Kind::Folder)
        })
    }
}
