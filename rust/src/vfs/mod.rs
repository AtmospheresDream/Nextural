use core::ffi::CStr;

#[cfg(not(target_family = "wasm"))]
mod ffi;
#[cfg(test)]
mod tests;
mod trace;

const PATH_MAX: usize = 240;
const DEPTH_MAX: usize = 16;
const MOD_ID_MAX: usize = 32;
const LOCAL_NAME_MAX: usize = 24;
const FILE: u32 = 1;
const KEEP_CASE: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub(crate) enum Error {
    Ok = 0,
    Arg,
    Empty,
    TooLong,
    Dot,
    Absolute,
    Unc,
    Drive,
    Colon,
    Byte,
    Char,
    Trailing,
    Shortname,
    Device,
    Ext,
    Depth,
    Name,
    Folder,
    Size,
    ModSize,
    Count,
    Dup,
    Nomem,
    Notfound,
    Io,
    NotRegular,
    Reparse,
    Links,
    Escape,
    Changed,
    Place,
}

const ERROR_TEXT: &[(Error, &CStr)] = &[
    (Error::Ok, c"ok"),
    (Error::Arg, c"bad argument"),
    (Error::Empty, c"empty path or empty final component"),
    (Error::TooLong, c"path longer than 240 bytes"),
    (Error::Dot, c"'.' or '..' component"),
    (Error::Absolute, c"absolute path"),
    (Error::Unc, c"UNC or device path"),
    (Error::Drive, c"drive letter"),
    (Error::Colon, c"':' in path"),
    (Error::Byte, c"NUL, control or non-ASCII byte"),
    (Error::Char, c"reserved character"),
    (Error::Trailing, c"component ends in '.' or space"),
    (Error::Shortname, c"8.3 short name"),
    (Error::Device, c"device name"),
    (
        Error::Ext,
        c"this ending is not allowed: use png for pictures, wav for sounds, ogg for music",
    ),
    (Error::Depth, c"folder too deep"),
    (Error::Name, c"bad mod id or local name"),
    (
        Error::Folder,
        c"never used: the loader does not read this folder, see the manifest guide",
    ),
    (Error::Size, c"file too large"),
    (Error::ModSize, c"mod too large"),
    (Error::Count, c"too many files"),
    (Error::Dup, c"duplicate path in one mod"),
    (Error::Nomem, c"out of memory"),
    (Error::Notfound, c"not found"),
    (Error::Io, c"I/O error"),
    (Error::NotRegular, c"not a regular file"),
    (Error::Reparse, c"symlink or reparse point"),
    (Error::Links, c"more than one hard link"),
    (Error::Escape, c"path escapes the mod folder"),
    (Error::Changed, c"file changed after indexing"),
    (
        Error::Place,
        c"never used: wav belongs in assets/data3, ogg in assets/data5, the rest in assets/data",
    ),
];

pub(crate) fn error_text(code: i32) -> &'static CStr {
    ERROR_TEXT
        .iter()
        .find(|(err, _)| *err as i32 == code)
        .map_or(c"unknown error", |(_, text)| *text)
}

pub(crate) struct Path {
    bytes: [u8; PATH_MAX],
    len: usize,
}

impl Path {
    fn new() -> Self {
        Self {
            bytes: [0; PATH_MAX],
            len: 0,
        }
    }

    pub(crate) fn as_bytes(&self) -> &[u8] {
        self.bytes.get(..self.len).unwrap_or_default()
    }

    fn push(&mut self, bytes: &[u8], fold: bool) -> Result<(), Error> {
        let end = self.len.checked_add(bytes.len()).ok_or(Error::TooLong)?;
        let dest = self.bytes.get_mut(self.len..end).ok_or(Error::TooLong)?;
        dest.copy_from_slice(bytes);
        if fold {
            dest.make_ascii_lowercase();
        }
        self.len = end;
        Ok(())
    }

    fn from_parts(parts: &[&[u8]]) -> Result<Self, Error> {
        let mut path = Self::new();
        for part in parts {
            path.push(part, false)?;
        }
        Ok(path)
    }
}

const EXTENSIONS: &[&[u8]] = &[
    b"png", b"ogg", b"wav", b"mdx4", b"xskb", b"xska", b"xms", b"xfnt", b"script", b"surf",
    b"zone", b"mdv4", b"pbin", b"nxr", b"luau", b"gd", b"txt",
];

fn ext_allowed(ext: &[u8]) -> bool {
    EXTENSIONS
        .iter()
        .any(|allowed| ext.eq_ignore_ascii_case(allowed))
}

fn editor_only(path: &[u8]) -> bool {
    path.rsplitn(2, |&c| c == b'.').next().is_some_and(|ext| {
        [b"xtmap".as_slice(), b"xca", b"xcm"]
            .iter()
            .any(|name| ext.eq_ignore_ascii_case(name))
    })
}

fn is_sep(c: u8) -> bool {
    matches!(c, b'/' | b'\\')
}

fn is_device(component: &[u8]) -> bool {
    let mut base = component.split(|&c| c == b'.').next().unwrap_or_default();
    while let Some(rest) = base.strip_suffix(b" ") {
        base = rest;
    }
    match base {
        [a, b, c, d] if d.is_ascii_digit() => {
            let prefix = [*a, *b, *c];
            prefix.eq_ignore_ascii_case(b"com") || prefix.eq_ignore_ascii_case(b"lpt")
        }
        _ => [
            b"con".as_slice(),
            b"prn",
            b"aux",
            b"nul",
            b"conin$",
            b"conout$",
        ]
        .iter()
        .any(|name| base.eq_ignore_ascii_case(name)),
    }
}

fn check_component(component: &[u8]) -> Result<(), Error> {
    if matches!(component, b"." | b"..") {
        return Err(Error::Dot);
    }
    let mut bytes = component.iter().copied().peekable();
    while let Some(c) = bytes.next() {
        match c {
            0..=0x1f | 0x7f..=0xff => return Err(Error::Byte),
            b':' => return Err(Error::Colon),
            b'<' | b'>' | b'"' | b'|' | b'?' | b'*' => return Err(Error::Char),
            b'~' if bytes.peek().is_some_and(u8::is_ascii_digit) => return Err(Error::Shortname),
            _ => {}
        }
    }
    if matches!(component.last(), Some(b'.' | b' ')) {
        return Err(Error::Trailing);
    }
    if is_device(component) {
        return Err(Error::Device);
    }
    Ok(())
}

pub(crate) fn normalize(input: &[u8], flags: u32) -> Result<Path, Error> {
    let first = input.first().copied().ok_or(Error::Empty)?;
    if first.is_ascii_alphabetic() && input.get(1) == Some(&b':') {
        return Err(Error::Drive);
    }
    if is_sep(first) {
        return Err(if input.get(1).copied().is_some_and(is_sep) {
            Error::Unc
        } else {
            Error::Absolute
        });
    }
    if input.last().copied().is_some_and(is_sep) {
        return Err(Error::Empty);
    }

    let mut out = Path::new();
    let mut last = &[][..];
    for component in input.split(|&c| is_sep(c)).filter(|c| !c.is_empty()) {
        check_component(component)?;
        if out.len != 0 {
            out.push(b"/", false)?;
        }
        out.push(component, flags & KEEP_CASE == 0)?;
        last = component;
    }
    if flags & FILE != 0 {
        let mut parts = last.rsplitn(2, |&c| c == b'.');
        let ext = parts.next().unwrap_or_default();
        if !parts.next().is_some_and(|stem| !stem.is_empty()) || !ext_allowed(ext) {
            return Err(Error::Ext);
        }
    }
    Ok(out)
}

fn name_chars(name: &[u8]) -> bool {
    name.iter()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_')
        && !name.windows(2).any(|pair| pair == b"__")
}

pub(crate) fn valid_mod_id(name: &[u8]) -> bool {
    (2..=MOD_ID_MAX).contains(&name.len())
        && name.first().is_some_and(u8::is_ascii_lowercase)
        && name_chars(name)
}

pub(crate) fn valid_local_name(name: &[u8]) -> bool {
    (1..=LOCAL_NAME_MAX).contains(&name.len()) && name.first() != Some(&b'_') && name_chars(name)
}

pub(crate) fn valid_resource_name(name: &[u8], custom: bool) -> bool {
    (1..=32).contains(&name.len())
        && name_chars(name)
        && (!custom || name.first() != Some(&b'_'))
        && !is_device(name)
}

fn map_name_ok(name: &[u8]) -> bool {
    valid_local_name(name) && name != b"ending"
}

const SHARED: &str = "not in a folder that a mod can be shared with, those are maps, mapskin, music, sky, scripts, gamedata, ui and assets. A level goes into maps/map_NAME, without a dir in mod.txt";

pub fn mod_file(id: &str, path: &str) -> Result<String, &'static str> {
    let text = |e: Error| match e {
        Error::Folder => SHARED,
        _ => error_text(e as i32).to_str().unwrap_or("bad path"),
    };
    let path = normalize(path.as_bytes(), FILE).map_err(text)?;
    if path.as_bytes().iter().filter(|&&c| c == b'/').count() > DEPTH_MAX {
        return Err(text(Error::Depth));
    }
    if path.as_bytes() != b"mod.txt" {
        map_path(id.as_bytes(), [], path.as_bytes()).map_err(text)?;
    }
    Ok(String::from_utf8_lossy(path.as_bytes()).into_owned())
}

pub fn place(id: &str, levels: &[(String, String)], path: &str) -> Result<String, &'static str> {
    let text = |e: Error| error_text(e as i32).to_str().unwrap_or("bad path");
    let path = normalize(path.as_bytes(), FILE).map_err(text)?;
    if path.as_bytes() == b"mod.txt" {
        return Ok("mod.txt".into());
    }
    let dirs = levels
        .iter()
        .map(|(level, dir)| Some((dir.as_bytes(), level.as_bytes())));
    let (place, _) = map_path(id.as_bytes(), dirs, path.as_bytes()).map_err(text)?;
    Ok(String::from_utf8_lossy(place.as_bytes()).into_owned())
}

pub fn mod_id_ok(id: &str) -> bool {
    valid_mod_id(id.as_bytes()) && normalize(id.as_bytes(), 0).is_ok()
}

pub fn map_id_ok(id: &str) -> bool {
    map_name_ok(id.as_bytes()) && normalize(id.as_bytes(), 0).is_ok()
}

fn split_path(path: &[u8]) -> Option<(&[u8], &[u8])> {
    let mut components = path.splitn(2, |&c| c == b'/');
    Some((components.next()?, components.next()?))
}

fn map_path<'a>(
    id: &[u8],
    dirs: impl IntoIterator<Item = Option<(&'a [u8], &'a [u8])>>,
    path: &[u8],
) -> Result<(Path, bool), Error> {
    if !valid_mod_id(id) {
        return Err(Error::Name);
    }
    if path.is_empty() || path.len() > PATH_MAX {
        return Err(Error::Arg);
    }
    for dir in dirs {
        let (dir, name) = dir.ok_or(Error::Name)?;
        if !map_name_ok(name) {
            return Err(Error::Name);
        }
        if !dir.is_empty()
            && let Some((head, rest)) = path.split_at_checked(dir.len())
            && head.eq_ignore_ascii_case(dir)
            && let Some(rest) = rest.strip_prefix(b"/")
        {
            return Ok((
                Path::from_parts(&[b"custom/map_", id, b"__", name, b"/", rest])?,
                false,
            ));
        }
    }

    let (top, rest) = split_path(path).ok_or(Error::Folder)?;
    let mapped = match top {
        b"assets" => {
            let (archive, _) = split_path(rest).ok_or(Error::Folder)?;
            if !matches!(archive, b"data" | b"data3" | b"data5") {
                return Err(Error::Folder);
            }
            Path::from_parts(&[rest])?
        }
        b"maps" => {
            let (folder, file) = split_path(rest).ok_or(Error::Folder)?;
            let name = folder
                .strip_prefix(b"map_")
                .filter(|n| !n.is_empty())
                .ok_or(Error::Folder)?;
            if !map_name_ok(name) {
                return Err(Error::Name);
            }
            Path::from_parts(&[b"custom/map_", id, b"__", name, b"/", file])?
        }
        b"music" => {
            if rest.contains(&b'/') {
                return Err(Error::Folder);
            }
            let name = rest
                .strip_suffix(b".ogg")
                .filter(|n| !n.is_empty())
                .ok_or(Error::Folder)?;
            if !valid_resource_name(name, true) {
                return Err(Error::Name);
            }
            Path::from_parts(&[b"custom/", id, b"__", name, b".ogg"])?
        }
        b"sky" => {
            let (name, file) = split_path(rest).ok_or(Error::Folder)?;
            if !valid_resource_name(name, true) {
                return Err(Error::Name);
            }
            Path::from_parts(&[b"custom/sky/", id, b"__", name, b"/", file])?
        }
        b"mapskin" => Path::from_parts(&[b"data/custom/mapskin/", rest])?,
        b"scripts" if path.ends_with(b".luau") => return Ok((Path::from_parts(&[path])?, true)),
        b"gamedata" if path.ends_with(b".gd") => return Ok((Path::from_parts(&[path])?, true)),
        b"ui" if path.ends_with(b".png") || path.ends_with(b".txt") => {
            return Ok((Path::from_parts(&[path])?, true));
        }
        _ => return Err(Error::Folder),
    };
    Ok((mapped, false))
}

fn report_text(path: &[u8], truncated: bool) -> [u8; PATH_MAX + 4] {
    let mut out = [0; PATH_MAX + 4];
    let n = path.len().min(PATH_MAX);
    for (dst, &c) in out.iter_mut().zip(path.iter().take(n)) {
        *dst = if (0x20..0x7f).contains(&c) { c } else { b'?' };
    }
    if (truncated || path.len() > PATH_MAX)
        && let Some(tail) = out.get_mut(n..)
    {
        crate::ffi::write_cstr(tail, b"...");
    }
    out
}
