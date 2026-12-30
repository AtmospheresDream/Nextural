mod abi;
mod config;
mod discovery;
#[cfg(not(target_family = "wasm"))]
mod ffi;
#[cfg(target_family = "wasm")]
#[path = "portable.rs"]
mod ffi;
pub(crate) mod manifest;
mod resolve;
#[cfg(test)]
mod tests;

use crate::{ffi::write_cstr, vfs};
use std::ffi::CStr;

pub(crate) use abi::Dependency;
pub use abi::Version;

const FILE_MAX: usize = 65536;
pub(crate) const LINES: usize = 2000;
const LINE_MAX: usize = 1024;
const MOD_MAX: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(i32)]
pub(crate) enum Error {
    Ok,
    Syntax,
    Limit,
    Required,
    Value,
    DupKey,
    DupSection,
    Reference,
    IdMismatch,
    Io,
    Memory,
    Dependency,
    Version,
    Cycle,
    Conflict,
    Runtime,
}

use Error as E;
pub(crate) type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Copy, Eq, Debug)]
#[repr(transparent)]
pub(crate) struct Field<const N: usize>([u8; N]);

impl<const N: usize> PartialEq for Field<N> {
    fn eq(&self, other: &Self) -> bool {
        self.bytes() == other.bytes()
    }
}
impl<const N: usize> Ord for Field<N> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.bytes().cmp(other.bytes())
    }
}
impl<const N: usize> PartialOrd for Field<N> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl<const N: usize> Default for Field<N> {
    fn default() -> Self {
        Self([0; N])
    }
}
impl<const N: usize> Field<N> {
    fn new(text: &str) -> Self {
        let mut field = Self::default();
        write_cstr(&mut field.0, text.as_bytes());
        field
    }
    fn bytes(&self) -> &[u8] {
        self.0.split(|&b| b == 0).next().unwrap_or_default()
    }
    pub(crate) fn text(&self) -> &str {
        std::str::from_utf8(self.bytes()).unwrap_or_default()
    }
    fn cstr(&self) -> Result<&CStr> {
        CStr::from_bytes_until_nul(&self.0).map_err(|_| E::Value)
    }
}

pub(crate) type Id = Field<33>;
type Name = Field<25>;
type Path = Field<241>;

fn normalized(s: &str, file: bool, keep_case: bool) -> Result<Path> {
    let flags = u32::from(file) | (u32::from(keep_case) << 1);
    let p = vfs::normalize(s.as_bytes(), flags).map_err(|_| E::Value)?;
    Ok(Path::new(
        std::str::from_utf8(p.as_bytes()).map_err(|_| E::Value)?,
    ))
}
const FOLDER_NAME: &str = "a folder name needs 2 to 32 of a-z, 0-9 and _, starting with a letter";

pub(crate) fn mod_id(s: &str) -> Result<Id> {
    if vfs::valid_mod_id(s.as_bytes()) && normalized(s, false, false).is_ok() {
        Ok(Id::new(s))
    } else {
        Err(E::Value)
    }
}
fn local(s: &str) -> Result<Name> {
    if vfs::valid_local_name(s.as_bytes()) && normalized(s, false, false).is_ok() {
        Ok(Name::new(s))
    } else {
        Err(E::Value)
    }
}
pub(crate) fn trim(s: &str) -> &str {
    s.trim_matches([' ', '\t'])
}
pub(crate) fn words(s: &str) -> impl Iterator<Item = &str> {
    s.split([' ', '\t']).filter(|v| !v.is_empty())
}
pub(crate) fn key_valid(s: &str) -> bool {
    s.len() <= 32
        && s.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}
pub(crate) fn pair(s: &str) -> Option<(&str, &str)> {
    let (key, value) = s.split_once('=')?;
    key_valid(trim(key)).then_some((trim(key), trim(value)))
}
fn integer(s: &str) -> Result<i32> {
    if s.starts_with('+') {
        return Err(E::Value);
    }
    s.parse().map_err(|_| E::Value)
}

#[derive(Debug)]
pub(crate) struct Diagnostic {
    code: Error,
    line: u32,
    reason: String,
}
impl Diagnostic {
    fn new(code: Error, line: u32, reason: impl Into<String>) -> Self {
        Self {
            code,
            line,
            reason: reason.into(),
        }
    }
}
pub(crate) type Parsed<T> = std::result::Result<T, Diagnostic>;

pub(crate) struct Lines<'a> {
    text: &'a str,
}
impl<'a> Lines<'a> {
    pub(crate) fn new(data: &'a [u8]) -> Parsed<Self> {
        if data.len() > FILE_MAX {
            return Err(Diagnostic::new(E::Limit, 0, "file exceeds 64 KiB"));
        }
        Self::up_to(data, LINES)
    }
    pub(crate) fn up_to(data: &'a [u8], most: usize) -> Parsed<Self> {
        let data = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data);
        let lines = || data.split_inclusive(|&c| c == b'\n');
        if lines().count() > most {
            let reason = format!("file exceeds {most} lines");
            return Err(Diagnostic::new(E::Limit, 0, reason));
        }
        for (i, raw) in lines().enumerate() {
            let bytes = raw
                .strip_suffix(b"\r\n")
                .or_else(|| raw.strip_suffix(b"\n"))
                .unwrap_or(raw);
            let line = (i as u32).saturating_add(1);
            if bytes.len() > LINE_MAX {
                return Err(Diagnostic::new(E::Limit, line, "line exceeds 1024 bytes"));
            }
            if !std::str::from_utf8(bytes)
                .is_ok_and(|s| s.chars().all(|c| c == '\t' || !c.is_control()))
            {
                return Err(Diagnostic::new(
                    E::Syntax,
                    line,
                    "invalid UTF-8 or control byte",
                ));
            }
        }
        Ok(Self {
            text: std::str::from_utf8(data)
                .map_err(|_| Diagnostic::new(E::Syntax, 0, "invalid UTF-8 or control byte"))?,
        })
    }
    pub(crate) fn iter(&self) -> impl Iterator<Item = (u32, &str)> {
        self.text
            .lines()
            .enumerate()
            .map(|(i, s)| ((i as u32).saturating_add(1), trim(s)))
            .filter(|(_, s)| !s.is_empty() && !s.starts_with('#'))
    }
}

pub struct Summary {
    pub id: String,
    pub title: String,
    pub version: Version,
    pub author: String,
    pub description: String,
    pub campaign: bool,
    pub net: bool,
    pub script: bool,
    pub main: String,
    pub gamedata: Vec<String>,
    pub saves_from: Vec<Version>,
    pub requires: Vec<String>,
    pub needs: Vec<String>,
    pub campaigns: Vec<CampaignSummary>,
    pub maps: Vec<(String, String)>,
    pub map_titles: Vec<String>,
}

pub struct CampaignSummary {
    pub id: String,
    pub title: String,
    pub endless: bool,
    pub episodes: Vec<(String, Vec<String>)>,
    pub episode_titles: Vec<String>,
}

impl std::str::FromStr for Version {
    type Err = String;
    fn from_str(s: &str) -> std::result::Result<Self, String> {
        manifest::version(s, false).map_err(|_| "expected three numbers such as 1.2.3".to_owned())
    }
}

pub(crate) fn own_id(manifest: &[u8]) -> Option<Id> {
    Lines::new(manifest).ok()?.iter().find_map(|(_, s)| {
        let (key, value) = pair(s)?;
        (key == "id").then(|| mod_id(value).ok()).flatten()
    })
}

fn entrance<'a>(
    map: &Name,
    mut episodes: impl Iterator<Item = (&'a Name, &'a [Name])>,
    mut endless: impl Iterator<Item = &'a [Name]>,
) -> bool {
    episodes
        .find(|(_, maps)| maps.first() == Some(map))
        .is_some_and(|(id, _)| endless.any(|ids| ids.contains(id)))
}

pub(crate) fn missing_path<'a>(
    folder: &str,
    data: &[u8],
    paths: impl Iterator<Item = &'a str> + Clone,
) -> Option<String> {
    let lines = Lines::new(data).ok()?;
    let model = manifest::parse(&lines, folder, |_, _| {}).ok()?;
    for map in &model.maps {
        if entrance(
            &map.id,
            model
                .episodes
                .iter()
                .map(|(e, maps)| (&e.id, maps.as_slice())),
            model
                .campaigns
                .iter()
                .filter(|(c, _)| c.endless != 0)
                .map(|(_, ids)| ids.as_slice()),
        ) {
            continue;
        }
        let dir = map.dir.text();
        if !paths.clone().any(|path| {
            path.strip_prefix(dir)
                .is_some_and(|tail| tail.starts_with('/'))
        }) {
            return Some(dir.to_owned());
        }
    }
    let mut header = model.header;
    let found = paths.fold(0, |bits, path| {
        bits | discovery::match_files(&mut header, path)
    });
    discovery::missing_file(&header, found).map(|p| p.text().to_owned())
}

pub fn summary(folder: &str, data: &[u8]) -> std::result::Result<Summary, String> {
    let error = |d: Diagnostic| format!("mod.txt line {}: {}", d.line, d.reason);
    let lines = Lines::new(data).map_err(error)?;
    let model = manifest::parse(&lines, folder, |_, _| {}).map_err(error)?;
    let names = |list: &[Name]| list.iter().map(|n| n.text().to_owned()).collect::<Vec<_>>();
    let maps_of = |episode: &Name| {
        model
            .episodes
            .iter()
            .find(|(e, _)| e.id == *episode)
            .map(|(_, maps)| names(maps))
            .unwrap_or_default()
    };
    let title_of = |episode: &Name| {
        let found = model.episodes.iter().find(|(e, _)| e.id == *episode);
        found.map_or("", |(e, _)| e.title.text()).to_owned()
    };
    let head = &model.header;
    let saves_from = head.saves_from.get(..head.saves_from_count);
    Ok(Summary {
        id: head.id.text().to_owned(),
        title: head.title.text().to_owned(),
        version: head.version,
        author: head.author.text().to_owned(),
        description: head.description.text().to_owned(),
        campaign: head.scope == 1,
        net: head.net == 1,
        script: !head.script.bytes().is_empty(),
        main: head.script.text().to_owned(),
        gamedata: head
            .gamedata
            .iter()
            .take(head.gamedata_count)
            .map(|file| file.text().to_owned())
            .collect(),
        saves_from: saves_from.unwrap_or_default().to_vec(),
        requires: model
            .requires
            .iter()
            .map(|d| d.id.text().to_owned())
            .collect(),
        needs: model
            .requires
            .iter()
            .map(|d| match d.compare {
                1 => format!("{}={}", d.id.text(), d.version),
                2 => format!("{}>={}", d.id.text(), d.version),
                _ => d.id.text().to_owned(),
            })
            .collect(),
        campaigns: model
            .campaigns
            .iter()
            .map(|(c, episodes)| CampaignSummary {
                id: c.id.text().to_owned(),
                title: c.title.text().to_owned(),
                endless: c.endless == 1,
                episodes: episodes
                    .iter()
                    .map(|e| (e.text().to_owned(), maps_of(e)))
                    .collect(),
                episode_titles: episodes.iter().map(title_of).collect(),
            })
            .collect(),
        maps: model
            .maps
            .iter()
            .map(|m| (m.id.text().to_owned(), m.dir.text().to_owned()))
            .collect(),
        map_titles: model
            .maps
            .iter()
            .map(|m| m.title.text().to_owned())
            .collect(),
    })
}

pub fn required_order(
    id: &str,
    manifest: &[u8],
    order: &[u8],
    mut read: impl FnMut(&str) -> Option<Vec<u8>>,
) -> std::result::Result<Vec<String>, String> {
    let ranks = Lines::new(order)
        .ok()
        .map(|l| config::order(&l, |_, _| {}))
        .unwrap_or_default();
    let mut pending = vec![(id.to_owned(), manifest.to_vec())];
    let mut seen = std::collections::BTreeSet::from([id.to_owned()]);
    let mut models = Vec::new();
    while let Some((name, data)) = pending.pop() {
        let error = |d: Diagnostic| format!("{name}/mod.txt line {}: {}", d.line, d.reason);
        let lines = Lines::new(&data).map_err(error)?;
        let model = manifest::parse(&lines, &name, |_, _| {}).map_err(error)?;
        for dep in &model.requires {
            let next = dep.id.text();
            if seen.insert(next.into()) {
                if seen.len() > MOD_MAX {
                    return Err("Too many required mods.".into());
                }
                if let Some(bytes) = read(next) {
                    pending.push((next.into(), bytes))
                }
            }
        }
        models.push(model);
    }
    let mut nodes = models
        .iter()
        .map(|m| resolve::Node {
            id: m.header.id,
            version: m.header.version,
            requires: &m.requires,
            after: &m.after,
            conflicts: &m.conflicts,
            enabled: true,
            rank: ranks
                .iter()
                .position(|id| id == &m.header.id)
                .unwrap_or(usize::MAX),
        })
        .collect::<Vec<_>>();
    let mut first = None;
    let order = resolve::resolve(&mut nodes, |i, _, why| {
        if let Some(model) = models.get(i) {
            first.get_or_insert_with(|| format!("{} {why}", model.header.id.text()));
        }
    })
    .map_err(|_| "Cannot order required mods.")?;
    if let Some(why) = first {
        return Err(why);
    }
    Ok(order
        .into_iter()
        .filter_map(|i| models.get(i))
        .map(|m| m.header.id.text())
        .filter(|name| *name != id)
        .map(str::to_owned)
        .collect())
}
