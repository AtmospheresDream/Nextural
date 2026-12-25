mod binary;
mod ffi;
mod inflate;
mod map;
mod script;
#[cfg(test)]
mod tests;
mod vorbis;
mod xml;

use crate::vfs;
use std::sync::Mutex;
use std::time::Instant;

const FILE_SIZE_MAX: usize = 128 << 20;
const VFS_FILE: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
enum Error {
    Ok = 0,
    Arg,
    Path,
    Size,
    Magic,
    Frame,
    Header,
    Dimension,
    Audio,
    Count,
    Unconfirmed,
    Nul,
    Utf8,
    Xml,
    XmlDecl,
    Depth,
    Byte,
    Lines,
    Line,
    Quote,
    Func,
    Nomem,
    Command,
    Arguments,
    Map,
    Mesh,
    Wide,
    Surface,
    Zone,
    Outside,
    Bones,
    Debris,
    Late,
}

type Result<T = ()> = core::result::Result<T, Error>;

static UNTIL: Mutex<Option<Instant>> = Mutex::new(None);

fn in_time() -> Result {
    match UNTIL.lock() {
        Ok(until) if until.is_some_and(|until| Instant::now() >= until) => Err(Error::Late),
        _ => Ok(()),
    }
}

pub type Reason = &'static str;
pub use binary::{Mesh, Path, TRIANGLES_MAX, VERTICES_MAX};
pub use map::VIS_MAX;
pub use xml::Attribute;

impl Error {
    fn reason(self) -> Reason {
        ffi::REASONS
            .get(self as usize)
            .and_then(|r| r.to_str().ok())
            .unwrap_or("unknown content error")
    }
}

pub fn level_mesh(data: &[u8]) -> core::result::Result<Mesh<'_>, Reason> {
    binary::level(data).map_err(Error::reason)
}

pub fn mover_meshes(data: &[u8]) -> core::result::Result<Vec<Mesh<'_>>, Reason> {
    binary::meshes(data).map_err(Error::reason)
}

pub fn mover_paths(data: &[u8]) -> core::result::Result<Vec<Path<'_>>, Reason> {
    binary::paths(data).map_err(Error::reason)
}

pub fn elements<'a>(
    data: &'a [u8],
    visit: impl FnMut(&'a [u8], &[Attribute<'a>]),
) -> core::result::Result<(), Reason> {
    xml::walk(data, false, visit).map_err(Error::reason)
}

pub fn accept(
    path: &str,
    data: &[u8],
    movers: &[u8],
) -> core::result::Result<Vec<(u64, Reason)>, Reason> {
    let mut dropped = Vec::new();
    check(path.as_bytes(), data, |text, mover| {
        let mut table = match movers {
            _ if !mover => None,
            [] => Some(Vec::new()),
            bytes => Some(binary::meshes(bytes)?),
        };
        script::Checked::new(text, b"mod", mover)?.emit(
            table.as_deref_mut(),
            |_| Ok(()),
            |line, error| dropped.push((line, error.reason())),
        )
    })
    .map_err(Error::reason)?;
    if path.ends_with("map.zone") {
        let table = if movers.is_empty() {
            Vec::new()
        } else {
            binary::meshes(movers).map_err(Error::reason)?
        };
        for (line, _, why) in map::unsafe_rows(data, &table).map_err(Error::reason)? {
            dropped.push((line, why.reason()));
        }
    }
    Ok(dropped)
}

fn text(data: &[u8]) -> Result {
    let mut rest = data;
    while let Some((&lead, tail)) = rest.split_first() {
        let (width, min, mask) = match lead {
            0 => return Err(Error::Nul),
            1..=127 => {
                rest = tail;
                continue;
            }
            194..=223 => (1, 128, 31),
            224..=239 => (2, 2048, 15),
            240..=244 => (3, 65536, 7),
            _ => return Err(Error::Utf8),
        };
        let (continuations, next) = tail.split_at_checked(width).ok_or(Error::Utf8)?;
        let mut cp = u32::from(lead & mask);
        for &byte in continuations {
            if byte == 0 {
                return Err(Error::Nul);
            }
            if byte & 192 != 128 {
                return Err(Error::Utf8);
            }
            cp = (cp << 6) | u32::from(byte & 63);
        }
        if cp < min || char::from_u32(cp).is_none() {
            return Err(Error::Utf8);
        }
        rest = next;
    }
    Ok(())
}

fn check(path: &[u8], data: &[u8], filter: impl FnOnce(&[u8], bool) -> Result) -> Result {
    if data.len() > FILE_SIZE_MAX {
        return Err(Error::Size);
    }
    let path = vfs::normalize(path, VFS_FILE).map_err(|_| Error::Path)?;
    let file = path.as_bytes().rsplit(|&c| c == b'/').next();
    let extension = path
        .as_bytes()
        .rsplit(|&c| c == b'.')
        .next()
        .ok_or(Error::Path)?;
    match extension {
        b"png" => binary::png(data),
        b"ogg" => binary::ogg(data).map(drop),
        b"wav" => binary::wav(data).map(drop),
        b"mdx4" if file == Some(b"map.mdx4") => binary::level(data).map(drop),
        b"mdx4" => binary::model(data).map(drop),
        b"mdv4" => binary::meshes(data).map(drop),
        b"pbin" => binary::paths(data).map(drop),
        b"xskb" => binary::skeleton(data),
        b"xska" => binary::animation(data),
        b"surf" => map::surfaces(data),
        b"zone" | b"xms" => xml::check(data, false),
        b"xfnt" => xml::check(data, true),
        b"script" => filter(data, file == Some(b"mover.script")),
        b"gd" if data.len() > 256 << 10 => Err(Error::Size),
        b"txt" | b"luau" | b"gd" => text(data),
        _ => Err(Error::Unconfirmed),
    }
}
