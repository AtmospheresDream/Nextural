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
pub struct Nextural {
    pub version: Version,
    pub loader: Packed,
    pub foehn: Packed,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct List {
    pub serial: u32,
    pub made: i64,
    pub until: i64,
    pub nextural: Option<Nextural>,
    pub mods: Vec<Mod>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Contents {
    pub unpacked: u32,
    pub files: u32,
    pub tree: [u8; 32],
    pub manifest: Vec<u8>,
}
