use super::{
    ARCHIVE_MAX, Build, DOMAIN, Error, FILES_MAX, LIST_MAX, List, MODS_MAX, Mod, News, Nextural,
    PROGRAM_MAX, Packed, RELEASES_MAX, Release, UNPACKED_MAX,
};
use crate::crypto::sha256;
use crate::mods::{self, Lines, manifest};
use ed25519_compact::{PublicKey, Signature};
use std::collections::BTreeSet;

const MAGIC: &[u8] = b"NXLIST1\n";
const LIFE_MAX: i64 = 400 * 86_400;
const TIME_MAX: u64 = 253_402_300_799;
const VALUES_MAX: usize = 16;

pub fn key_id(key: &[u8; 32]) -> [u8; 8] {
    let hash = sha256(key);
    hash.first_chunk().copied().unwrap_or_default()
}

pub(super) fn unhex<const N: usize>(text: &[u8]) -> Option<[u8; N]> {
    let digit = |c: u8| match c {
        b'0'..=b'9' => c.checked_sub(b'0'),
        b'a'..=b'f' => c.checked_sub(b'a').and_then(|n| n.checked_add(10)),
        _ => None,
    };
    let mut out = [0; N];
    if text.len() != N.checked_mul(2)? {
        return None;
    }
    for (byte, pair) in out.iter_mut().zip(text.as_chunks::<2>().0) {
        *byte = digit(pair[0])? << 4 | digit(pair[1])?;
    }
    Some(out)
}

fn sign_line(data: &[u8]) -> Option<([u8; 8], Signature, &[u8])> {
    let data = data.strip_prefix(b"sign = ")?;
    let (id, data) = data.split_at_checked(16)?;
    let data = data.strip_prefix(b" ")?;
    let (signature, data) = data.split_at_checked(128)?;
    let data = data.strip_prefix(b"\n")?;
    Some((unhex(id)?, Signature::new(unhex(signature)?), data))
}

fn signed<'a>(data: &'a [u8], keys: &[[u8; 32]]) -> Option<&'a [u8]> {
    if data.len() > LIST_MAX {
        return None;
    }
    let mut rest = data.strip_prefix(MAGIC)?;
    let mut lines = Vec::new();
    let body = loop {
        if let Some(body) = rest.strip_prefix(b"\n") {
            break body;
        }
        let (id, signature, next) = sign_line(rest)?;
        if lines.len() == 2 {
            return None;
        }
        lines.push((id, signature));
        rest = next;
    };
    let mut known = false;
    for (id, signature) in &lines {
        for key in keys.iter().filter(|key| key_id(key) == *id) {
            let mut state = PublicKey::new(*key).verify_incremental(signature).ok()?;
            state.absorb(DOMAIN);
            state.absorb(body);
            state.verify().ok()?;
            known = true;
        }
    }
    known.then_some(body)
}

fn number(text: &str, max: u64) -> Option<u64> {
    let digits = !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit());
    digits
        .then(|| text.parse().ok())
        .flatten()
        .filter(|n| *n <= max)
}

fn time(text: &str) -> Option<i64> {
    number(text, TIME_MAX)?.try_into().ok()
}

fn count(text: &str, max: u64) -> Option<u32> {
    number(text, max).filter(|n| *n > 0)?.try_into().ok()
}

fn packed(text: &str) -> Option<Packed> {
    let (size, sum) = text.split_once(' ')?;
    Some(Packed {
        size: count(size, PROGRAM_MAX as u64)?,
        sha256: unhex(sum.as_bytes())?,
    })
}

fn append<T>(list: &mut Vec<T>, text: &str, read: impl Fn(&str) -> Option<T>) -> Option<()> {
    for value in text.split(',').map(mods::trim) {
        if list.len() == VALUES_MAX {
            return None;
        }
        list.push(read(value)?);
    }
    Some(())
}

#[derive(Clone, Copy, PartialEq)]
enum Place {
    Top,
    Nextural,
    Beta,
    Mod,
    Release,
    Other,
}

impl Place {
    fn required(self) -> &'static [&'static str] {
        match self {
            Place::Top => &["format", "serial", "made", "until"],
            Place::Nextural | Place::Beta => &["loader", "foehn"],
            Place::Mod => &["title"],
            Place::Release => &[
                "version", "nextural", "made", "size", "unpacked", "files", "sha256", "tree",
                "manifest",
            ],
            Place::Other => &[],
        }
    }
    fn optional(self) -> &'static [&'static str] {
        match self {
            Place::Nextural | Place::Beta => &["news"],
            Place::Mod => &["author", "about"],
            Place::Release => &["saves_from", "requires"],
            _ => &[],
        }
    }
}

struct Draft {
    list: List,
    place: Place,
    seen: BTreeSet<String>,
}

impl Draft {
    fn close(&mut self) -> Option<()> {
        let whole = self
            .place
            .required()
            .iter()
            .all(|key| self.seen.contains(*key));
        self.seen.clear();
        if self.place == Place::Release
            && let [.., newer, older] = self.list.mods.last()?.releases.as_slice()
            && newer.version <= older.version
        {
            return None;
        }
        whole.then_some(())
    }

    fn section(&mut self, header: &str) -> Option<()> {
        self.close()?;
        let mut words = mods::words(header.strip_suffix(']')?);
        let (kind, id) = (words.next()?, words.next()?);
        if !mods::key_valid(kind) || words.next().is_some() {
            return None;
        }
        let list = &mut self.list.mods;
        self.place = match kind {
            "nextural" | "beta" => {
                let version: Build = id.parse().ok()?;
                let (own, place) = match kind {
                    "beta" => (&mut self.list.beta, Place::Beta),
                    _ => (&mut self.list.nextural, Place::Nextural),
                };
                if (version.beta > 0) != (place == Place::Beta)
                    || version == Default::default()
                    || own.is_some()
                {
                    return None;
                }
                *own = Some(Nextural {
                    version,
                    ..Default::default()
                });
                place
            }
            "mod" => {
                mods::mod_id(id).ok()?;
                if list.len() == MODS_MAX
                    || list.iter().any(|m| m.id == id)
                    || list.last().is_some_and(|m| m.releases.is_empty())
                {
                    return None;
                }
                list.push(Mod {
                    id: id.to_owned(),
                    title: String::new(),
                    author: String::new(),
                    about: String::new(),
                    releases: Vec::new(),
                });
                Place::Mod
            }
            "release" => {
                let of = list.last_mut().filter(|m| m.id == id)?;
                if of.releases.len() == RELEASES_MAX {
                    return None;
                }
                of.releases.push(Release {
                    version: Default::default(),
                    nextural: Default::default(),
                    made: 0,
                    size: 0,
                    unpacked: 0,
                    files: 0,
                    sha256: [0; 32],
                    tree: [0; 32],
                    manifest: [0; 32],
                    saves_from: Vec::new(),
                    requires: Vec::new(),
                });
                Place::Release
            }
            _ => Place::Other,
        };
        Some(())
    }

    fn value(&mut self, key: &str, value: &str) -> Option<()> {
        let many = matches!(key, "saves_from" | "requires");
        if !self.place.required().contains(&key) && !self.place.optional().contains(&key) {
            return Some(());
        }
        if !self.seen.insert(key.to_owned()) && !many {
            return None;
        }
        let version = |text: &str| manifest::version(text, false).ok();
        match self.place {
            Place::Top => match key {
                "format" => {
                    number(value, 1).filter(|n| *n == 1)?;
                }
                "serial" => self.list.serial = count(value, u32::MAX.into())?,
                "made" => self.list.made = time(value)?,
                _ => self.list.until = time(value)?,
            },
            Place::Nextural | Place::Beta => {
                let own = match self.place {
                    Place::Beta => &mut self.list.beta,
                    _ => &mut self.list.nextural,
                };
                let of = own.as_mut()?;
                match key {
                    "loader" => of.loader = packed(value)?,
                    "foehn" => of.foehn = packed(value)?,
                    _ => of.news = News::new(value)?,
                }
            }
            Place::Mod => {
                let of = self.list.mods.last_mut()?;
                match key {
                    "title" => {
                        of.title = manifest::title(value).ok()?.text().to_owned();
                    }
                    "author" => of.author = manifest::description(value).ok()?.text().to_owned(),
                    _ => of.about = manifest::description(value).ok()?.text().to_owned(),
                }
            }
            Place::Release => {
                let of = self.list.mods.last_mut()?.releases.last_mut()?;
                match key {
                    "version" => of.version = version(value)?,
                    "nextural" => of.nextural = version(value)?,
                    "made" => of.made = time(value)?,
                    "size" => of.size = count(value, ARCHIVE_MAX as u64)?,
                    "unpacked" => of.unpacked = count(value, UNPACKED_MAX)?,
                    "files" => of.files = count(value, FILES_MAX as u64)?,
                    "sha256" => of.sha256 = unhex(value.as_bytes())?,
                    "tree" => of.tree = unhex(value.as_bytes())?,
                    "manifest" => of.manifest = unhex(value.as_bytes())?,
                    "saves_from" => append(&mut of.saves_from, value, version)?,
                    _ => append(&mut of.requires, value, |text| {
                        manifest::dependency(text).ok().map(|_| text.to_owned())
                    })?,
                }
            }
            Place::Other => {}
        }
        Some(())
    }
}

fn read(body: &[u8]) -> Option<List> {
    if body.contains(&b'\r') || body.starts_with(b"\xef\xbb\xbf") {
        return None;
    }
    let lines = Lines::new(body).ok()?;
    let mut draft = Draft {
        list: List {
            serial: 0,
            made: 0,
            until: 0,
            nextural: None,
            beta: None,
            mods: Vec::new(),
        },
        place: Place::Top,
        seen: BTreeSet::new(),
    };
    for (_, line) in lines.iter() {
        if let Some(header) = line.strip_prefix('[') {
            draft.section(header)?;
        } else {
            let (key, value) = mods::pair(line)?;
            draft.value(key, value)?;
        }
    }
    draft.close()?;
    let list = draft.list;
    let life = list.until.checked_sub(list.made)?;
    let whole = list.mods.last().is_none_or(|m| !m.releases.is_empty())
        && list
            .beta
            .is_none_or(|beta| list.nextural.is_none_or(|own| own.version < beta.version));
    (whole && (1..=LIFE_MAX).contains(&life)).then_some(list)
}

pub fn read_list(data: &[u8], keys: &[[u8; 32]]) -> Result<List, Error> {
    let body = signed(data, keys).ok_or(Error::NotSigned)?;
    read(body).ok_or(Error::Damaged)
}
