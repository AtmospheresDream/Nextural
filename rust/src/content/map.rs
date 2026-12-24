use super::{
    Error, Result,
    binary::{Mesh, TRIANGLES_MAX},
    xml::{Attribute, walk},
};
use core::ops::Range;

pub const VIS_MAX: usize = 512;
const SAND_MAX: f32 = 16_384.0 * 16_384.0;

fn value<'a>(row: &[Attribute<'a>], key: &[u8]) -> &'a [u8] {
    row.iter()
        .find(|(name, _)| *name == key)
        .map_or(&[], |(_, value)| value)
}

fn index(row: &[Attribute<'_>], key: &[u8]) -> Option<u32> {
    let digits = value(row, key);
    if row.iter().all(|(name, _)| *name != key) {
        return Some(0);
    }
    if !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let number: u32 = core::str::from_utf8(digits).ok()?.parse().ok()?;
    (number <= TRIANGLES_MAX).then_some(number)
}

pub(super) fn surfaces(data: &[u8]) -> Result {
    let mut ranges = Vec::new();
    let mut known = true;
    walk(data, false, |_, row| {
        match index(row, b"start").zip(index(row, b"num")) {
            Some((_, 0)) => {}
            Some((start, count)) => ranges.push((start, start.saturating_add(count))),
            None => known = false,
        }
    })?;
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

fn side(row: &[Attribute<'_>], low: &[u8], high: &[u8]) -> Option<f32> {
    Some((number(row, high)? - number(row, low)?).abs())
}

pub(super) type Row = (u64, [Range<usize>; 2], Error);

fn place(data: &[u8], part: &[u8]) -> Range<usize> {
    let start = part.as_ptr().addr().saturating_sub(data.as_ptr().addr());
    start..start.saturating_add(part.len())
}

pub(super) fn unsafe_rows(data: &[u8], meshes: &[Mesh<'_>]) -> Result<Vec<Row>> {
    let mut found = Vec::new();
    let mut vis = Vec::new();
    let mut sand = 0.0f32;
    walk(data, false, |_, row| {
        let (kind, name) = (value(row, b"type"), value(row, b"name"));
        let words = [kind, value(row, b"spec")].map(|word| match word {
            [] => 0..0,
            _ => place(data, word),
        });
        let kind = kind.to_ascii_lowercase();
        if kind == b"conveyor" {
            if name.contains(&b'&') || meshes.iter().all(|mesh| mesh.name != name) {
                found.push((words, Error::Mesh));
            }
        } else if kind == b"vis" {
            vis.push((words, Error::Zone));
        } else if kind.windows(7).any(|word| word == b"sandbox") {
            let area = side(row, b"x0", b"x1").zip(side(row, b"z0", b"z1"));
            let area = area.map_or(f32::INFINITY, |(x, z)| x * z);
            if sand + area <= SAND_MAX {
                sand += area;
            } else {
                found.push((words, Error::Zone));
            }
        }
    })?;
    if vis.len() > VIS_MAX {
        found.append(&mut vis);
        found.sort_unstable_by_key(|([kind, _], _)| kind.start);
    }
    let mut line = 1u64;
    let mut seen = 0usize;
    let mut rows = Vec::new();
    for (words, why) in found {
        let [Range { start, .. }, _] = words;
        let between = data.get(seen..start).unwrap_or_default();
        let breaks = between.iter().filter(|&&c| c == b'\n').count() as u64;
        line = line.saturating_add(breaks);
        seen = start;
        rows.push((line, words, why));
    }
    Ok(rows)
}
