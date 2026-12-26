mod archive;
#[cfg(not(target_family = "wasm"))]
mod ffi;
mod list;
#[cfg(not(target_family = "wasm"))]
mod place;
#[cfg(test)]
mod tests;
#[cfg(not(target_family = "wasm"))]
mod update;
#[cfg(not(target_family = "wasm"))]
mod versions;

pub use crate::mods::Version;
pub use archive::{check_archive, check_program, check_release, crc32};
pub use list::{key_id, read_list};
use std::cmp::Ordering;

pub const DOMAIN: &[u8; 20] = b"nextural mod list 1\n";
pub const LIST_MAX: usize = 65_536;
pub const MODS_MAX: usize = 64;
pub const RELEASES_MAX: usize = 8;
pub const ARCHIVE_MAX: usize = 67_108_864;
pub const UNPACKED_MAX: u64 = 268_435_456;
pub const FILE_MAX: u32 = 67_108_864;
pub const FILES_MAX: usize = 10_000;
pub const DEPTH_MAX: usize = 16;
pub const PROGRAM_MAX: usize = 16_777_216;
pub const PROGRAM_UNPACKED_MAX: u32 = 33_554_432;
pub const NEWS_MAX: usize = 90;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(i32)]
pub enum Error {
    Damaged = 1,
    NotSigned,
    OldList,
    Early,
    Stale,
    Size,
    Hash,
    Archive,
    Manifest,
    Changed,
    Linked,
    DiskFull,
    Disk,
    Memory,
    Stopped,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Release {
    pub version: Version,
    pub nextural: Version,
    pub made: i64,
    pub size: u32,
    pub unpacked: u32,
    pub files: u32,
    pub sha256: [u8; 32],
    pub tree: [u8; 32],
    pub manifest: [u8; 32],
    pub saves_from: Vec<Version>,
    pub requires: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Mod {
    pub id: String,
    pub title: String,
    pub author: String,
    pub about: String,
    pub releases: Vec<Release>,
}

impl Mod {
    pub fn fitting(&self, nextural: Version) -> Option<&Release> {
        self.releases.iter().find(|r| r.nextural <= nextural)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Program {
    Loader,
    Foehn,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(C)]
pub struct Packed {
    pub size: u32,
    pub sha256: [u8; 32],
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(C)]
pub struct Build {
    pub version: Version,
    pub beta: u16,
}

impl Ord for Build {
    fn cmp(&self, other: &Self) -> Ordering {
        let place = |build: &Self| (build.version, build.beta.wrapping_sub(1));
        place(self).cmp(&place(other))
    }
}

impl PartialOrd for Build {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl std::fmt::Display for Build {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.version)?;
        match self.beta {
            0 => Ok(()),
            beta => write!(f, "-beta.{beta}"),
        }
    }
}

impl std::str::FromStr for Build {
    type Err = String;
    fn from_str(text: &str) -> Result<Self, String> {
        let (version, beta) = text.split_once("-beta.").unwrap_or((text, "0"));
        version
            .parse()
            .ok()
            .zip(beta.parse().ok())
            .map(|(version, beta)| Self { version, beta })
            .filter(|build| build.to_string() == text)
            .ok_or_else(|| "expected a version such as 1.2.3 or 1.2.3-beta.1".to_owned())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C)]
pub struct News(pub [u8; NEWS_MAX + 1]);

impl Default for News {
    fn default() -> Self {
        Self([0; NEWS_MAX + 1])
    }
}

impl News {
    pub fn new(text: &str) -> Option<Self> {
        let mut news = Self::default();
        let fits = (1..=NEWS_MAX).contains(&text.len());
        if !fits || !text.bytes().all(|c| (b' '..=b'~').contains(&c)) {
            return None;
        }
        news.0
            .get_mut(..text.len())?
            .copy_from_slice(text.as_bytes());
        Some(news)
    }

    pub fn text(&self) -> &str {
        let text = self.0.split(|c| *c == 0).next().unwrap_or_default();
        std::str::from_utf8(text).unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(C)]
pub struct Nextural {
    pub version: Build,
    pub loader: Packed,
    pub foehn: Packed,
    pub news: News,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct List {
    pub serial: u32,
    pub made: i64,
    pub until: i64,
    pub nextural: Option<Nextural>,
    pub beta: Option<Nextural>,
    pub mods: Vec<Mod>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Contents {
    pub unpacked: u32,
    pub files: u32,
    pub tree: [u8; 32],
    pub manifest: Vec<u8>,
}
