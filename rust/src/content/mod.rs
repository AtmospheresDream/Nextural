mod binary;
pub use binary::valid_beam;
#[cfg(not(target_family = "wasm"))]
mod ffi;
mod inflate;
mod luau;
mod map;
pub mod reflection;
mod script;
#[cfg(test)]
mod tests;
mod vorbis;
mod xml;

use crate::vfs;
use core::ffi::CStr;
use std::sync::Mutex;
use std::thread::{self, ThreadId};
use std::time::Instant;

const FILE_SIZE_MAX: usize = 128 << 20;
const VFS_FILE: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub(crate) enum Error {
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

const SPENT_AT_ONCE: u64 = 1 << 17;
const BYTE_WORK: u64 = 5;
const SCRIPT_WORK: u64 = 30;

#[derive(Default)]
struct Effort(u64);

impl Effort {
    fn add(&mut self, work: u64) -> Result {
        self.0 = self.0.saturating_add(work);
        if self.0 < SPENT_AT_ONCE {
            return Ok(());
        }
        spend(core::mem::take(&mut self.0))
    }
}

static UNTIL: Mutex<Option<Instant>> = Mutex::new(None);
static WORK: Mutex<Option<(ThreadId, Option<u64>)>> = Mutex::new(None);

pub fn within<T>(work: u64, act: impl FnOnce() -> T) -> Option<T> {
    let hold = |next| Some(core::mem::replace(&mut *WORK.lock().ok()?, next));
    hold(Some((thread::current().id(), Some(work))));
    let done = act();
    match hold(None)? {
        Some((_, None)) => None,
        _ => Some(done),
    }
}

fn spend(work: u64) -> Result {
    if let Ok(mut held) = WORK.lock()
        && let Some((thread, left)) = held.as_mut()
        && *thread == thread::current().id()
    {
        *left = left.and_then(|left| left.checked_sub(work));
        left.ok_or(Error::Late)?;
    }
    match UNTIL.lock() {
        Ok(until) if until.is_some_and(|until| Instant::now() >= until) => Err(Error::Late),
        _ => Ok(()),
    }
}

pub type Reason = &'static str;
pub use binary::{
    MODEL_TRIANGLES_MAX, MODEL_VERTICES_MAX, Mesh, Path, TRIANGLES_MAX, VERTICES_MAX,
};
pub(crate) use inflate::whole as inflated;
pub use map::{OLD_VIS_MAX, SURFACES_MAX, VIS_MAX, ZONES_MAX, spaced};
pub use xml::Attribute;

const REASONS: &[&CStr] = &[
    c"ok",
    c"invalid argument",
    c"invalid virtual path",
    c"file too large",
    c"the contents are of another kind than the ending says: save it again in that format",
    c"the file is damaged or cut short",
    c"the file has a header that the game does not read: save it again with common settings",
    c"dimensions or coordinates out of range",
    c"a sound needs 1 or 2 channels, 8000 to 192000 Hz and, as wav, whole numbers of 8, 16 or 24 bits",
    c"invalid or excessive count",
    c"unconfirmed format or command",
    c"embedded NUL",
    c"the text is not saved as UTF-8",
    c"malformed XML",
    c"forbidden XML declaration",
    c"XML depth limit",
    c"invalid script byte",
    c"too many script lines",
    c"script line too long",
    c"unclosed quote",
    c"malformed function block",
    c"out of memory",
    c"command not allowed",
    c"invalid command arguments",
    c"map not in the mod namespace",
    c"mesh, triangle range or slot not in the mover mesh file",
    c"16 bits per channel, which the game shows as white: save it with 8",
    c"a surface starts below triangle 0, ends too high or shares triangles with another one",
    c"over 1024 vis boxes, crowded extra vis boxes, or sandbox boxes that cover more than 16384 x 16384 units",
    c"a name leads out of its folder with '..'",
    c"the animation moves more bones than the skeleton has",
    c"zonedebris boxes whose values are not plain numbers of together at most 1000",
    c"the time for the check is used up",
];

impl Error {
    fn reason(self) -> Reason {
        REASONS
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
    let work = (data.len() as u64).saturating_mul(BYTE_WORK);
    spend(work).map_err(Error::reason)?;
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

pub fn bones(skeleton: &[u8], animation: &[u8]) -> core::result::Result<(), Reason> {
    binary::bones_fit(skeleton, animation).map_err(Error::reason)
}

pub fn script(data: &[u8]) -> core::result::Result<(), String> {
    let work = (data.len() as u64).saturating_mul(SCRIPT_WORK);
    spend(work).map_err(Error::reason)?;
    luau::check(data)
}

pub fn picture(data: &[u8]) -> u64 {
    let sides = data.strip_prefix(b"\x89PNG\r\n\x1a\n").and_then(|rest| {
        let (sides, _) = rest.get(8..)?.as_chunks::<4>();
        let [width, height, ..] = sides else {
            return None;
        };
        Some([*width, *height].map(|side| u64::from(u32::from_be_bytes(side))))
    });
    sides.map_or(0, |[width, height]| {
        let bytes = width.saturating_mul(height).saturating_mul(4);
        bytes.max(data.len() as u64)
    })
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
        b"nxr" if file == Some(b"map.nxr") => reflection::check(data),
        b"zone" => map::zone(data),
        b"xms" => xml::check(data, false),
        b"xfnt" => xml::check(data, true),
        b"script" => filter(data, file == Some(b"mover.script")),
        b"gd" if data.len() > 256 << 10 => Err(Error::Size),
        b"txt" | b"luau" | b"gd" => text(data),
        _ => Err(Error::Unconfirmed),
    }
}
