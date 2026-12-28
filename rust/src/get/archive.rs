use super::{
    ARCHIVE_MAX, Contents, DEPTH_MAX, Error, FILE_MAX, FILES_MAX, OPEN_ARCHIVE_MAX, OPEN_FILE_MAX,
    OPEN_UNPACKED_MAX, PROGRAM_MAX, PROGRAM_UNPACKED_MAX, Packed, Program, Release, UNPACKED_MAX,
};
use crate::crypto::{Sha256, ct_equal, hex, sha256};
use crate::{content, mods, vfs};
use std::borrow::Cow;
use std::collections::BTreeSet;

mod ordinary;
pub(super) use ordinary::unlisted;

const LOCAL: &[u8; 4] = b"PK\x03\x04";
const ENTRY: &[u8; 4] = b"PK\x01\x02";
const END: &[u8; 4] = b"PK\x05\x06";
const MANIFEST: &str = "mod.txt";
const PAPERS: [&str; 6] = [
    "readme.md",
    "readme.txt",
    "license.md",
    "license.txt",
    "credits.md",
    "credits.txt",
];

pub(super) struct Limits {
    archive: usize,
    unpacked: u64,
    file: u32,
}

pub(super) const LIMITS: Limits = Limits {
    archive: ARCHIVE_MAX,
    unpacked: UNPACKED_MAX,
    file: FILE_MAX,
};

pub(super) const OPEN_LIMITS: Limits = Limits {
    archive: OPEN_ARCHIVE_MAX,
    unpacked: OPEN_UNPACKED_MAX,
    file: OPEN_FILE_MAX,
};

pub fn paper(path: &str) -> bool {
    PAPERS.contains(&path.to_ascii_lowercase().as_str())
}

pub fn crc32(data: &[u8]) -> u32 {
    const TABLE: [u32; 256] = {
        let mut table = [0u32; 256];
        let mut rest: &mut [u32] = &mut table;
        let mut at = 0u32;
        while let Some((slot, tail)) = rest.split_first_mut() {
            let (mut value, mut bit) = (at, 0u8);
            while bit < 8 {
                value = value >> 1 ^ 0xedb8_8320 & 0u32.wrapping_sub(value & 1);
                bit = bit.wrapping_add(1);
            }
            *slot = value;
            at = at.wrapping_add(1);
            rest = tail;
        }
        table
    };
    !data.iter().fold(u32::MAX, |crc, &byte| {
        let slot = usize::from(crc as u8 ^ byte);
        crc >> 8 ^ TABLE.get(slot).copied().unwrap_or_default()
    })
}

#[derive(Default)]
pub(super) struct Tree(Sha256);

impl Tree {
    pub(super) fn add(&mut self, path: &str, mark: &[u8]) {
        self.0.update(path.to_ascii_lowercase().as_bytes());
        self.0.update(b"\0");
        self.0.update(mark);
        self.0.update(b"\n");
    }
    pub(super) fn file(&mut self, path: &str, data: &[u8]) {
        self.add(path, &hex(&sha256(data)));
    }
    pub(super) fn finish(self) -> [u8; 32] {
        self.0.finish()
    }
}

pub struct Entry<'a> {
    pub path: &'a str,
    pub size: u32,
    pub crc: u32,
    packed: bool,
    body: &'a [u8],
}

impl<'a> Entry<'a> {
    pub fn data(&self) -> Result<Cow<'a, [u8]>, Error> {
        let data = if self.packed {
            content::inflated(self.body, self.size as usize)
                .map(Cow::Owned)
                .map_err(|e| match e {
                    content::Error::Nomem => Error::Memory,
                    _ => Error::Archive,
                })?
        } else {
            Cow::Borrowed(self.body)
        };
        if data.len() == self.size as usize && crc32(&data) == self.crc {
            Ok(data)
        } else {
            Err(Error::Archive)
        }
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (now, later) = self.0.split_at_checked(n)?;
        self.0 = later;
        Some(now)
    }
    fn is(&mut self, expected: &[u8]) -> Option<()> {
        (self.take(expected.len())? == expected).then_some(())
    }
    fn half(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn word(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
}

fn name_ok(id: &str, path: &str, lower: &str) -> bool {
    path.bytes().all(|c| (32..127).contains(&c))
        && path.bytes().filter(|c| *c == b'/').count() <= DEPTH_MAX
        && (paper(lower)
            || vfs::mod_file(id, path).is_ok_and(|plain| plain == lower)
                && (lower != MANIFEST || path == MANIFEST))
}

fn same_folders(path: &str, before: &str) -> bool {
    path.match_indices('/').all(|(at, _)| {
        let (ours, theirs) = (path.get(..=at), before.get(..=at));
        ours == theirs
            || !ours
                .zip(theirs)
                .is_some_and(|(a, b)| a.eq_ignore_ascii_case(b))
    })
}

fn read<'a>(
    id: &str,
    data: &'a [u8],
    limits: &Limits,
    allowed: impl Fn(&str, &str) -> bool,
) -> Option<Vec<Entry<'a>>> {
    let mut end = Reader(data.get(data.len().checked_sub(22)?..)?);
    end.is(END)?;
    end.is(&[0; 4])?;
    let count = end.half()?;
    end.is(&count.to_le_bytes())?;
    let (length, start) = (end.word()? as usize, end.word()? as usize);
    end.is(&[0; 2])?;
    let count = usize::from(count);
    if !(1..=FILES_MAX).contains(&count)
        || start.checked_add(length)?.checked_add(22)? != data.len()
    {
        return None;
    }
    let (files, rest) = data.split_at_checked(start)?;
    let mut files = Reader(files);
    let mut directory = Reader(rest.get(..length)?);
    let mut entries: Vec<Entry<'a>> = Vec::with_capacity(count);
    let mut names = BTreeSet::new();
    let (mut before, mut total) = ("", 0u64);
    for _ in 0..count {
        let at = start.checked_sub(files.0.len())?;
        directory.is(ENTRY)?;
        directory.is(&[20, 0])?;
        let shared = directory.take(26)?;
        directory.is(&[0; 10])?;
        directory.is(&u32::try_from(at).ok()?.to_le_bytes())?;
        files.is(LOCAL)?;
        files.is(shared)?;

        let mut head = Reader(shared);
        head.is(&[20, 0, 0, 0])?;
        let packed = match head.half()? {
            0 => false,
            8 => true,
            _ => return None,
        };
        head.take(4)?;
        let (crc, inside, size) = (head.word()?, head.word()?, head.word()?);
        let label = usize::from(head.half()?);
        head.is(&[0; 2])?;
        let label = files.take(label)?;
        directory.is(label)?;
        let path = std::str::from_utf8(label)
            .ok()?
            .strip_prefix(id)?
            .strip_prefix('/')?;
        let body = files.take(inside as usize)?;

        total = total.checked_add(size.into())?;
        if size > limits.file || total > limits.unpacked || !packed && inside != size {
            return None;
        }
        let lower = path.to_ascii_lowercase();
        if !allowed(path, &lower)
            || names.last().is_some_and(|last| *last >= lower)
            || !same_folders(path, before)
            || lower
                .match_indices('/')
                .any(|(at, _)| lower.get(..at).is_some_and(|folder| names.contains(folder)))
        {
            return None;
        }
        names.insert(lower);
        before = path;
        entries.push(Entry {
            path,
            size,
            crc,
            packed,
            body,
        });
    }
    (files.0.is_empty() && directory.0.is_empty()).then_some(entries)
}

pub struct Archive<'a> {
    pub entries: Vec<Entry<'a>>,
    pub contents: Contents,
    pub about: mods::Summary,
}

pub(super) fn folder(data: &[u8]) -> Option<&str> {
    let mut first = Reader(data);
    first.is(LOCAL)?;
    first.take(22)?;
    let len = usize::from(first.half()?);
    first.is(&[0; 2])?;
    let (id, _) = std::str::from_utf8(first.take(len)?)
        .ok()?
        .split_once('/')?;
    vfs::mod_id_ok(id).then_some(id)
}

pub(super) fn open<'a>(
    id: &str,
    data: &'a [u8],
    limits: &Limits,
    step: impl FnMut(u32) -> Result<(), Error>,
) -> Result<Archive<'a>, Error> {
    if data.len() > limits.archive || !vfs::mod_id_ok(id) {
        return Err(Error::Archive);
    }
    let allowed = |path: &str, lower: &str| name_ok(id, path, lower);
    let entries = read(id, data, limits, allowed).ok_or(Error::Archive)?;
    finish(id, entries, step)
}

fn finish<'a>(
    id: &str,
    entries: Vec<Entry<'a>>,
    mut step: impl FnMut(u32) -> Result<(), Error>,
) -> Result<Archive<'a>, Error> {
    if !entries.iter().any(|entry| entry.path == MANIFEST) {
        return Err(Error::Archive);
    }
    let mut tree = Tree::default();
    let mut manifest = Vec::new();
    let mut unpacked = 0u32;
    for entry in &entries {
        step(entry.size)?;
        let data = entry.data()?;
        tree.file(entry.path, &data);
        unpacked = unpacked.saturating_add(entry.size);
        if entry.path == MANIFEST {
            manifest = data.into_owned();
        }
    }
    let about = mods::summary(id, &manifest).map_err(|_| Error::Manifest)?;
    Ok(Archive {
        contents: Contents {
            unpacked,
            files: entries.len() as u32,
            tree: tree.finish(),
            manifest,
        },
        entries,
        about,
    })
}

pub(super) enum Source {
    Signed(&'static Limits),
    Disk,
}

pub(super) fn open_release<'a>(
    id: &str,
    release: &Release,
    data: &'a [u8],
    source: Source,
    mut step: impl FnMut(u32) -> Result<(), Error>,
) -> Result<Archive<'a>, Error> {
    if data.len() != release.size as usize {
        return Err(Error::Size);
    }
    if !ct_equal(&sha256(data), &release.sha256) {
        return Err(Error::Hash);
    }
    step(release.size)?;
    let archive = match source {
        Source::Signed(limits) => open(id, data, limits, step)?,
        Source::Disk => unlisted(data, &mut String::new(), step)?,
    };
    let found = &archive.contents;
    if found.unpacked != release.unpacked
        || found.files != release.files
        || found.tree != release.tree
    {
        return Err(Error::Archive);
    }
    if archive.about.id != id
        || sha256(&found.manifest) != release.manifest
        || archive.about.version != release.version
    {
        return Err(Error::Manifest);
    }
    Ok(archive)
}

pub fn check_archive(id: &str, data: &[u8]) -> Result<Contents, Error> {
    open(id, data, &LIMITS, |_| Ok(())).map(|archive| archive.contents)
}

pub fn check_open_archive<'a>(id: &str, data: &'a [u8]) -> Result<Archive<'a>, Error> {
    open(id, data, &OPEN_LIMITS, |_| Ok(()))
}

pub fn check_release(id: &str, release: &Release, data: &[u8]) -> Result<Contents, Error> {
    let limits = if release.sign.is_some() {
        &OPEN_LIMITS
    } else {
        &LIMITS
    };
    open_release(id, release, data, Source::Signed(limits), |_| Ok(()))
        .map(|archive| archive.contents)
}

pub fn check_program(kind: Program, want: &Packed, data: &[u8]) -> Result<Vec<u8>, Error> {
    if data.len() > PROGRAM_MAX || data.len() != want.size as usize {
        return Err(Error::Size);
    }
    if !ct_equal(&sha256(data), &want.sha256) {
        return Err(Error::Hash);
    }
    let (name, start): (_, &[u8]) = match kind {
        Program::Loader => ("nextural.dll", b"MZ"),
        Program::Foehn => ("foehn", b"\x7fELF"),
    };
    let entries = read("nextural", data, &LIMITS, |path, _| path == name).ok_or(Error::Archive)?;
    let [entry] = entries.as_slice() else {
        return Err(Error::Archive);
    };
    if entry.size > PROGRAM_UNPACKED_MAX {
        return Err(Error::Archive);
    }
    let program = entry.data()?;
    if program.starts_with(start) {
        Ok(program.into_owned())
    } else {
        Err(Error::Archive)
    }
}
