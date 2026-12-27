#![deny(clippy::indexing_slicing)]

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Mutex;

const DIRECTORY_MAX: u64 = 64 << 20;
const MEMBER_MAX: u64 = 256 << 20;

struct Member {
    header: u64,
    method: u16,
    sum: u32,
    packed: u64,
    size: u64,
}

pub struct Archive {
    file: Mutex<File>,
    members: BTreeMap<String, Member>,
}

fn number(data: &[u8], at: usize, width: usize) -> Option<u64> {
    let bytes = data.get(at..at.checked_add(width)?)?;
    Some(
        bytes
            .iter()
            .rev()
            .fold(0, |sum, &b| (sum << 8) | u64::from(b)),
    )
}

fn at(mut file: &File, offset: u64, length: u64) -> Option<Vec<u8>> {
    let mut data = Vec::new();
    file.seek(SeekFrom::Start(offset)).ok()?;
    file.take(length).read_to_end(&mut data).ok()?;
    (data.len() as u64 == length).then_some(data)
}

impl Archive {
    pub fn open(path: &Path) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::directory(&file)
            .map(|members| Self {
                file: Mutex::new(file),
                members,
            })
            .ok_or_else(|| format!("{}: not a readable archive", path.display()))
    }

    fn directory(file: &File) -> Option<BTreeMap<String, Member>> {
        let length = file.metadata().ok()?.len();
        let tail_length = length.min(65_557);
        let tail = at(file, length.checked_sub(tail_length)?, tail_length)?;
        let end = tail.windows(4).rposition(|w| w == b"PK\x05\x06")?;
        let count = number(&tail, end.checked_add(10)?, 2)?;
        let size = number(&tail, end.checked_add(12)?, 4)?;
        let start = number(&tail, end.checked_add(16)?, 4)?;
        let table = at(file, start, Some(size).filter(|&n| n <= DIRECTORY_MAX)?)?;
        let mut rest = table.as_slice();
        let mut members = BTreeMap::new();
        for _ in 0..count {
            if !rest.starts_with(b"PK\x01\x02") {
                return None;
            }
            let [name, extra, comment] = [28, 30, 32].map(|i| number(rest, i, 2));
            let name_end = 46usize.checked_add(name? as usize)?;
            let next = name_end.checked_add((extra? + comment?) as usize)?;
            let member = Member {
                method: number(rest, 10, 2)? as u16,
                sum: number(rest, 16, 4)? as u32,
                packed: number(rest, 20, 4)?,
                size: number(rest, 24, 4)?,
                header: number(rest, 42, 4)?,
            };
            let name = String::from_utf8_lossy(rest.get(46..name_end)?)
                .replace('\\', "/")
                .to_ascii_lowercase();
            if !name.ends_with('/') {
                members.insert(name, member);
            }
            rest = rest.get(next..)?;
        }
        Some(members)
    }

    pub fn names(&self) -> impl Iterator<Item = (&str, u64)> {
        self.members.iter().map(|(name, m)| (name.as_str(), m.size))
    }

    pub fn has(&self, name: &str) -> bool {
        self.members.contains_key(name)
    }

    pub fn sums(&self) -> impl Iterator<Item = (u64, u32)> {
        self.members.values().map(|m| (m.size, m.sum))
    }

    pub fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        let member = self
            .members
            .get(name)
            .ok_or_else(|| format!("{name}: not in the archive"))?;
        self.contents(member)
            .ok_or_else(|| format!("{name}: damaged archive entry"))
    }

    fn contents(&self, member: &Member) -> Option<Vec<u8>> {
        if member.size > MEMBER_MAX || member.packed > MEMBER_MAX {
            return None;
        }
        let file = self.file.lock().ok()?;
        let head = at(&file, member.header, 30)?;
        if !head.starts_with(b"PK\x03\x04") {
            return None;
        }
        let skip = 30 + number(&head, 26, 2)? + number(&head, 28, 2)?;
        let packed = at(&file, member.header.checked_add(skip)?, member.packed)?;
        drop(file);
        let data = match member.method {
            0 => packed,
            8 => crate::deflate::inflate(&packed, member.size as usize)?,
            _ => return None,
        };
        (data.len() as u64 == member.size).then_some(data)
    }
}
