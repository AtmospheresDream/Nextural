use super::{
    Error, Result,
    binary::{Mesh, TRIANGLES_MAX, WORLD_MAX},
    xml::{Attribute, walk},
};
use core::ops::Range;

pub const VIS_MAX: usize = 512;
const SAND_MAX: f64 = 16_384.0 * 16_384.0;
const SAND_SIDE_MIN: f64 = 512.0;
const DEBRIS_MAX: u32 = 1000;
const ROWS_MAX: usize = 1 << 16;

fn value<'a>(row: &[Attribute<'a>], key: &[u8]) -> &'a [u8] {
    row.iter()
        .find(|(name, _)| *name == key)
        .map_or(&[], |(_, value)| value)
}

fn count(row: &[Attribute<'_>], key: &[u8], most: u32) -> Option<u32> {
    let digits = value(row, key);
    if row.iter().all(|(name, _)| *name != key) {
        return Some(0);
    }
    if !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let number: u32 = core::str::from_utf8(digits).ok()?.parse().ok()?;
    (number <= most).then_some(number)
}

fn index(row: &[Attribute<'_>], key: &[u8]) -> Option<u32> {
    count(row, key, TRIANGLES_MAX)
}

fn leads_out(row: &[Attribute<'_>]) -> bool {
    row.iter().any(|(_, value)| {
        value.contains(&b'.')
            && value
                .split(|c| matches!(c, b'/' | b'\\'))
                .any(|part| part == b"..")
    })
}

pub(super) fn surfaces(data: &[u8]) -> Result {
    let mut ranges = Vec::new();
    let mut known = true;
    let mut inside = true;
    walk(data, false, |_, row| {
        inside &= !leads_out(row);
        match index(row, b"start").zip(index(row, b"num")) {
            Some((_, 0)) => {}
            Some((start, count)) => ranges.push((start, start.saturating_add(count))),
            None => known = false,
        }
    })?;
    if !inside {
        return Err(Error::Outside);
    }
    ranges.sort_unstable();
    let apart = ranges
        .windows(2)
        .all(|pair| matches!(pair, [(_, end), (start, _)] if end <= start));
    if known && apart && ranges.last().is_none_or(|(_, end)| *end <= TRIANGLES_MAX) {
        Ok(())
    } else {
        Err(Error::Surface)
    }
}

fn number(row: &[Attribute<'_>], key: &[u8]) -> Option<f32> {
    if row.iter().all(|(name, _)| *name != key) {
        return Some(0.0);
    }
    let number: f32 = core::str::from_utf8(value(row, key)).ok()?.parse().ok()?;
    number.is_finite().then_some(number)
}

fn side(row: &[Attribute<'_>], low: &[u8], high: &[u8]) -> Option<f64> {
    let [low, high] = [number(row, low)?, number(row, high)?];
    let inside = low.abs().max(high.abs()) <= WORLD_MAX;
    inside.then(|| (f64::from(high) - f64::from(low)).abs().max(SAND_SIDE_MIN))
}

pub(super) type Row = (u64, [Range<usize>; 2], Error);

fn place(data: &[u8], part: &[u8]) -> Range<usize> {
    let start = part.as_ptr().addr().saturating_sub(data.as_ptr().addr());
    start..start.saturating_add(part.len())
}

pub(super) fn unsafe_rows(data: &[u8], meshes: &[Mesh<'_>]) -> Result<Vec<Row>> {
    let mut found = Vec::new();
    let mut vis = Vec::new();
    let mut sand = 0.0;
    let mut debris = 0u32;
    let mut known: Vec<&[u8]> = meshes.iter().map(|mesh| mesh.name).collect();
    known.sort_unstable();
    walk(data, false, |_, row| {
        if found.len().max(vis.len()) > ROWS_MAX {
            return;
        }
        let (kind, name) = (value(row, b"type"), value(row, b"name"));
        let words = [kind, value(row, b"spec")].map(|word| match word {
            [] => 0..0,
            _ => place(data, word),
        });
        let kind = kind.to_ascii_lowercase();
        let at = row.first().map_or(0, |(_, value)| place(data, value).start);
        if leads_out(row) {
            found.push((at, words, Error::Outside));
        } else if kind == b"conveyor" {
            if name.contains(&b'&') || known.binary_search(&name).is_err() {
                found.push((at, words, Error::Mesh));
            }
        } else if kind == b"vis" {
            vis.push((at, words, Error::Zone));
        } else if kind.windows(7).any(|word| word == b"sandbox") {
            let area = side(row, b"x0", b"x1").zip(side(row, b"z0", b"z1"));
            let area = area.map_or(f64::INFINITY, |(x, z)| x * z);
            if sand + area <= SAND_MAX {
                sand += area;
            } else {
                found.push((at, words, Error::Zone));
            }
        } else if kind.windows(10).any(|word| word == b"zonedebris") {
            match count(row, b"value", DEBRIS_MAX.saturating_sub(debris)) {
                Some(more) => debris = debris.saturating_add(more),
                None => found.push((at, words, Error::Debris)),
            }
        }
    })?;
    if found.len().max(vis.len()) > ROWS_MAX {
        return Err(Error::Count);
    }
    if vis.len() > VIS_MAX {
        found.append(&mut vis);
        found.sort_unstable_by_key(|(at, _, _)| *at);
    }
    let mut line = 1u64;
    let mut seen = 0usize;
    let mut rows = Vec::new();
    for (at, words, why) in found {
        let between = data.get(seen..at).unwrap_or_default();
        let breaks = between.iter().filter(|&&c| c == b'\n').count() as u64;
        line = line.saturating_add(breaks);
        seen = at;
        rows.push((line, words, why));
    }
    Ok(rows)
}
