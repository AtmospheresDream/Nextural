use super::*;
use std::collections::BTreeMap;

struct Header<'a> {
    offset: usize,
    name: &'a str,
    shared: &'a [u8],
    flags: u16,
    method: u16,
    crc: u32,
    packed: u32,
    size: u32,
}

fn extras(mut fields: Reader<'_>, name: &str) -> Option<()> {
    while !fields.0.is_empty() {
        let tag = fields.half()?;
        let len = usize::from(fields.half()?);
        let value = fields.take(len)?;
        match tag {
            0x5455 | 0x5855 | 0x7855 | 0x7875 | 0x000a | 0x000d if tag != 0x000d || len == 12 => (),
            0x7075 if value.first() == Some(&1) && value.get(5..) == Some(name.as_bytes()) => (),
            _ => return None,
        }
    }
    Some(())
}

fn header<'a>(dir: &mut Reader<'a>) -> Option<Header<'a>> {
    dir.is(ENTRY)?;
    dir.half()?;
    let shared = dir.take(10)?;
    let mut common = Reader(shared);
    let version = common.half()?;
    let flags = common.half()?;
    let method = common.half()?;
    if version > 20 || !matches!(method, 0 | 8) || flags & !0x80e != 0 {
        return None;
    }
    let (crc, packed, size) = (dir.word()?, dir.word()?, dir.word()?);
    let (label, extra, comment) = (dir.half()?, dir.half()?, dir.half()?);
    dir.is(&[0; 2])?;
    dir.half()?;
    let attr = dir.word()?;
    let offset = dir.word()? as usize;
    let name = std::str::from_utf8(dir.take(usize::from(label))?).ok()?;
    extras(Reader(dir.take(usize::from(extra))?), name)?;
    dir.take(usize::from(comment))?;
    let folder = name.ends_with('/');
    let mode = attr >> 28;
    if attr & 0x448 != 0
        || (attr & 16 != 0 && !folder)
        || (mode != 0 && mode != if folder { 4 } else { 8 })
        || (folder && size != 0)
        || (method == 0 && packed != size)
    {
        return None;
    }
    Some(Header {
        offset,
        name,
        shared,
        flags,
        method,
        crc,
        packed,
        size,
    })
}

fn body<'a>(mut local: Reader<'a>, h: &Header<'a>) -> Option<Entry<'a>> {
    local.is(LOCAL)?;
    local.is(h.shared)?;
    let descriptor = h.flags & 8 != 0;
    for expected in [h.crc, h.packed, h.size] {
        let n = local.word()?;
        if n != expected && !(descriptor && n == 0) {
            return None;
        }
    }
    let (label, extra) = (local.half()?, local.half()?);
    if local.take(usize::from(label))? != h.name.as_bytes() {
        return None;
    }
    extras(Reader(local.take(usize::from(extra))?), h.name)?;
    let bytes = local.take(h.packed as usize)?;
    if descriptor {
        if local.0.len() == 16 {
            local.is(b"PK\x07\x08")?;
        }
        for n in [h.crc, h.packed, h.size] {
            local.is(&n.to_le_bytes())?;
        }
    }
    local.0.is_empty().then_some(Entry {
        path: h.name,
        size: h.size,
        crc: h.crc,
        packed: h.method == 8,
        body: bytes,
    })
}

fn directory(data: &[u8]) -> Result<(usize, Vec<Header<'_>>), Error> {
    let tail = data
        .get(data.len().saturating_sub(65557)..)
        .ok_or(Error::Archive)?;
    let pos = tail.windows(4).rposition(|w| w == END).ok_or(
        if data.len() < 4 || data.starts_with(LOCAL) {
            Error::Incomplete
        } else {
            Error::NotZip
        },
    )?;
    let mut end = Reader(tail.get(pos..).ok_or(Error::Incomplete)?);
    if end.0.len() < 22 {
        return Err(Error::Incomplete);
    }
    end.take(4).ok_or(Error::Incomplete)?;
    end.is(&[0; 4]).ok_or(Error::Archive)?;
    let count = end.half().ok_or(Error::Incomplete)?;
    end.is(&count.to_le_bytes()).ok_or(Error::Archive)?;
    let length = end.word().ok_or(Error::Incomplete)? as usize;
    let start = end.word().ok_or(Error::Incomplete)? as usize;
    let comment = usize::from(end.half().ok_or(Error::Incomplete)?);
    if end.0.len() < comment {
        return Err(Error::Incomplete);
    }
    let stop = start.checked_add(length).ok_or(Error::Archive)?;
    if comment != end.0.len() || data.len().checked_sub(comment.saturating_add(22)) != Some(stop) {
        return Err(Error::Archive);
    }
    if usize::from(count) > FILES_MAX {
        return Err(Error::Size);
    }
    let mut dir = Reader(data.get(start..stop).ok_or(Error::Archive)?);
    let mut headers = Vec::with_capacity(usize::from(count));
    let mut total = 0u64;
    for _ in 0..count {
        if dir.0.get(8).is_some_and(|flags| flags & 1 != 0) {
            return Err(Error::Locked);
        }
        let h = header(&mut dir).ok_or(Error::Archive)?;
        total = total.saturating_add(u64::from(h.size));
        if h.size > OPEN_FILE_MAX || total > OPEN_UNPACKED_MAX {
            return Err(Error::Size);
        }
        headers.push(h);
    }
    headers.sort_unstable_by_key(|h| h.offset);
    if !dir.0.is_empty() || headers.first().is_some_and(|h| h.offset != 0) {
        return Err(Error::Archive);
    }
    Ok((start, headers))
}

fn unique<'a>(paths: &mut BTreeMap<String, (&'a str, bool)>, name: &'a str) -> bool {
    let path = name.strip_suffix('/').unwrap_or(name);
    if path.contains('\\')
        || path.split('/').any(str::is_empty)
        || path.matches('/').count() > DEPTH_MAX.saturating_add(1)
        || path
            .splitn(2, '/')
            .any(|part| vfs::normalize(part.as_bytes(), 0).is_err())
    {
        return false;
    }
    for (i, _) in name.match_indices('/') {
        let Some(p) = name.get(..i) else { return false };
        if *paths.entry(p.to_ascii_lowercase()).or_insert((p, true)) != (p, true) {
            return false;
        }
    }
    name.ends_with('/')
        || paths
            .insert(path.to_ascii_lowercase(), (path, false))
            .is_none()
}

pub(in crate::get) fn unlisted<'a>(
    data: &'a [u8],
    detail: &mut String,
    mut step: impl FnMut(u32) -> Result<(), Error>,
) -> Result<Archive<'a>, Error> {
    if data.len() > OPEN_ARCHIVE_MAX {
        return Err(Error::Size);
    }
    let (end, headers) = directory(data)?;
    let mut paths = BTreeMap::new();
    let mut names = BTreeSet::new();
    let mut files = Vec::new();
    let stops = headers
        .iter()
        .skip(1)
        .map(|h| h.offset)
        .chain(std::iter::once(end));
    for (h, stop) in headers.iter().zip(stops) {
        let entry = body(Reader(data.get(h.offset..stop).ok_or(Error::Archive)?), h)
            .ok_or(Error::Archive)?;
        let name = entry.path;
        if !unique(&mut paths, name) || !names.insert(name.to_ascii_lowercase()) {
            *detail = name.to_owned();
            return Err(Error::Forbidden);
        }
        if name.ends_with('/')
            || name.starts_with("__MACOSX/")
            || name
                .rsplit('/')
                .next()
                .is_some_and(|n| n == ".DS_Store" || n.eq_ignore_ascii_case("Thumbs.db"))
        {
            step(entry.size)?;
            entry.data()?;
        } else {
            files.push(entry);
        }
    }
    let manifest = files
        .iter()
        .find(|f| f.path == MANIFEST || f.path.split_once('/').is_some_and(|(_, p)| p == MANIFEST))
        .ok_or(Error::NoManifest)?;
    let prefix = manifest
        .path
        .strip_suffix(MANIFEST)
        .ok_or(Error::NoManifest)?;
    let text = manifest.data()?;
    if mods::Lines::new(&text).ok().is_some_and(|lines| {
        lines
            .iter()
            .take_while(|(_, s)| !s.starts_with('['))
            .any(|(_, s)| {
                mods::pair(s)
                    .is_some_and(|(k, v)| k == "format" && v.parse::<u32>().is_ok_and(|n| n > 1))
            })
    }) {
        return Err(Error::NewFormat);
    }
    let id = mods::own_id(&text).ok_or(Error::Manifest)?;
    drop(text);
    let id = id.text();
    if !vfs::mod_id_ok(id) || (!prefix.is_empty() && prefix.strip_suffix('/') != Some(id)) {
        return Err(Error::Manifest);
    }
    for entry in &mut files {
        let path = entry.path.strip_prefix(prefix).ok_or_else(|| {
            *detail = entry.path.to_owned();
            Error::Forbidden
        })?;
        if !name_ok(id, path, &path.to_ascii_lowercase()) {
            *detail = path.to_owned();
            return Err(Error::Forbidden);
        }
        entry.path = path;
    }
    files.sort_by_cached_key(|f| f.path.to_ascii_lowercase());
    finish(id, files, step)
}
