use super::{Error, Result, inflate, spend, vorbis};

const PAGE_WORK: u64 = 100;

fn take<'a>(input: &mut &'a [u8], len: usize) -> Result<&'a [u8]> {
    let (part, rest) = input.split_at_checked(len).ok_or(Error::Frame)?;
    *input = rest;
    Ok(part)
}

fn field<const N: usize>(data: &[u8], offset: usize) -> Result<[u8; N]> {
    data.get(offset..)
        .and_then(|rest| rest.first_chunk())
        .copied()
        .ok_or(Error::Frame)
}

pub(super) fn png(data: &[u8]) -> Result {
    let mut chunks = data
        .strip_prefix(b"\x89PNG\r\n\x1a\n")
        .ok_or(Error::Magic)?;
    let mut format = None;
    let mut palette = false;
    let mut seen_idat = false;
    let mut pixels = Vec::new();
    let mut room = 0;
    let mut ended_idat = false;
    while !chunks.is_empty() {
        let size = u32::from_be_bytes(field(chunks, 0)?);
        if size > i32::MAX as u32 {
            return Err(Error::Frame);
        }
        take(&mut chunks, 4)?;
        let kind = take(&mut chunks, 4)?;
        let body = take(&mut chunks, size as usize)?;
        take(&mut chunks, 4)?;
        if !kind.iter().all(u8::is_ascii_alphabetic)
            || !kind.get(2).is_some_and(u8::is_ascii_uppercase)
        {
            return Err(Error::Header);
        }
        let Some((color, depth, decoded)) = format else {
            if kind != b"IHDR" || body.len() != 13 {
                return Err(Error::Header);
            }
            dimensions(body)?;
            let [depth, color, 0, 0, laced @ 0..=1] = field(body, 8)? else {
                return Err(Error::Header);
            };
            let samples = match (color, depth) {
                (0 | 3, 1 | 2 | 4 | 8) | (0, 16) => 1,
                (4, 8 | 16) => 2,
                (2, 8 | 16) => 3,
                (6, 8 | 16) => 4,
                _ => return Err(Error::Header),
            };
            if depth == 16 {
                return Err(Error::Wide);
            }
            let decoded = scanlines(body, u32::from(depth).saturating_mul(samples), laced == 1)?;
            format = Some((color, depth, decoded));
            room = inflate::useful(decoded);
            continue;
        };
        match kind {
            b"IDAT" if !ended_idat && (color != 3 || palette) => {
                seen_idat = true;
                let body = body.get(..room).unwrap_or(body);
                if !body.is_empty() {
                    pixels.push(body);
                }
                room = room.saturating_sub(body.len());
            }
            b"IEND" if body.is_empty() && !pixels.is_empty() && chunks.is_empty() => {
                return inflate::zlib(&pixels, decoded);
            }
            b"PLTE"
                if !palette
                    && !seen_idat
                    && !matches!(color, 0 | 4)
                    && (1..=768).contains(&size)
                    && size.is_multiple_of(3)
                    && (color != 3
                        || 1u32
                            .checked_shl(depth.into())
                            .is_some_and(|n| size / 3 <= n)) =>
            {
                palette = true
            }
            _ if kind.first().is_some_and(u8::is_ascii_lowercase) => ended_idat |= seen_idat,
            _ => return Err(Error::Header),
        }
    }
    Err(Error::Header)
}

fn dimensions(body: &[u8]) -> Result {
    let width = u32::from_be_bytes(field(body, 0)?);
    let height = u32::from_be_bytes(field(body, 4)?);
    let decoded = u64::from(width)
        .checked_mul(height.into())
        .and_then(|pixels| pixels.checked_mul(4));
    if !(1..=8192).contains(&width)
        || !(1..=8192).contains(&height)
        || decoded.is_none_or(|bytes| bytes > 256 << 20)
    {
        return Err(Error::Dimension);
    }
    Ok(())
}

fn scanlines(body: &[u8], bits: u32, laced: bool) -> Result<u64> {
    let width = u32::from_be_bytes(field(body, 0)?);
    let height = u32::from_be_bytes(field(body, 4)?);
    let passes: &[(u32, u32, u32, u32)] = if laced {
        &[
            (0, 8, 0, 8),
            (4, 8, 0, 8),
            (0, 4, 4, 8),
            (2, 4, 0, 4),
            (0, 2, 2, 4),
            (1, 2, 0, 2),
            (0, 1, 1, 2),
        ]
    } else {
        &[(0, 1, 0, 1)]
    };
    let mut total = 0u64;
    for &(x, across, y, down) in passes {
        let columns = width.saturating_sub(x).div_ceil(across);
        let rows = height.saturating_sub(y).div_ceil(down);
        if columns > 0 {
            let row = columns.saturating_mul(bits).div_ceil(8).saturating_add(1);
            total = total.saturating_add(u64::from(row).saturating_mul(rows.into()));
        }
    }
    Ok(total)
}

pub(super) fn ogg(mut pages: &[u8]) -> Result<u64> {
    if !pages.starts_with(b"OggS") {
        return Err(Error::Magic);
    }
    let mut serial = None;
    let mut seq = 0u32;
    let mut stream = vorbis::Stream::default();
    let mut held = Vec::new();
    let mut continued = false;
    let mut eos = false;
    while !pages.is_empty() {
        spend(PAGE_WORK)?;
        let page = take(&mut pages, 27)?;
        if !page.starts_with(b"OggS") {
            return Err(Error::Frame);
        }
        let [version, flags] = field(page, 4)?;
        let [count] = field(page, 26)?;
        let lacing = take(&mut pages, usize::from(count))?;
        let body_size = lacing
            .iter()
            .try_fold(0usize, |size, &n| size.checked_add(n.into()))
            .ok_or(Error::Frame)?;
        let mut packet = take(&mut pages, body_size)?;
        if lacing.is_empty() {
            return Err(Error::Frame);
        }
        if version != 0 || flags > 7 || eos || (flags & 1 != 0) != continued {
            return Err(Error::Header);
        }
        let page_serial = field::<4>(page, 14)?;
        let page_seq = u32::from_le_bytes(field(page, 18)?);
        if let Some(id) = serial {
            if flags & 2 != 0 || id != page_serial || seq != page_seq {
                return Err(Error::Header);
            }
        } else {
            if flags & 2 == 0 || lacing != [30] || page_seq != 0 {
                return Err(Error::Header);
            }
            let [channels] = field(packet, 11)?;
            let [block, framing] = field(packet, 28)?;
            if !packet.starts_with(b"\x01vorbis\0\0\0\0")
                || framing != 1
                || block & 15 < 6
                || block >> 4 > 13
                || block & 15 > block >> 4
            {
                return Err(Error::Header);
            }
            if !matches!(channels, 1 | 2)
                || !(8000..=192000).contains(&u32::from_le_bytes(field(packet, 12)?))
            {
                return Err(Error::Audio);
            }
            serial = Some(page_serial);
            stream = vorbis::Stream::new(channels, block);
        }
        for &size in lacing {
            held.extend_from_slice(take(&mut packet, size.into())?);
            if size < 255 {
                stream.packet(&held)?;
                held.clear();
            }
        }
        if lacing.iter().any(|&size| size < 255) {
            stream.page_end(u64::from_le_bytes(field(page, 6)?))?;
        }
        if let Some(last) = lacing.last() {
            continued = *last == 255;
        }
        eos = flags & 4 != 0;
        if eos && continued {
            return Err(Error::Header);
        }
        seq = seq.checked_add(1).ok_or(Error::Frame)?;
    }
    if eos {
        stream.end()
    } else {
        Err(Error::Header)
    }
}

const PCM_GUID: &[u8] = b"\x01\0\0\0\0\0\x10\0\x80\0\0\xaa\0\x38\x9b\x71";

fn pcm_alignment(body: &[u8]) -> Result<(u32, u16)> {
    let encoding = match (u16::from_le_bytes(field(body, 0)?), body.len()) {
        (tag, 16) => tag,
        (tag, 18) if body.ends_with(&[0, 0]) => tag,
        (0xfffe, 40)
            if body.get(16..18) == Some(&[22, 0])
                && body.get(18..20) == body.get(14..16)
                && body.ends_with(PCM_GUID) =>
        {
            1
        }
        (0xfffe, 40) => return Err(Error::Audio),
        _ => return Err(Error::Header),
    };
    let channels = u16::from_le_bytes(field(body, 2)?);
    let rate = u32::from_le_bytes(field(body, 4)?);
    let bits = u16::from_le_bytes(field(body, 14)?);
    if encoding != 1
        || !(1..=2).contains(&channels)
        || !(8000..=192000).contains(&rate)
        || !matches!(bits, 8 | 16 | 24)
    {
        return Err(Error::Audio);
    }
    let align = u32::from(channels)
        .checked_mul(u32::from(bits / 8))
        .ok_or(Error::Audio)?;
    if u32::from(u16::from_le_bytes(field(body, 12)?)) != align
        || Some(u32::from_le_bytes(field(body, 8)?)) != rate.checked_mul(align)
    {
        return Err(Error::Audio);
    }
    Ok((align, channels))
}

pub(super) fn wav(data: &[u8]) -> Result<u64> {
    if !data.starts_with(b"RIFF") || data.get(8..12) != Some(b"WAVE") {
        return Err(Error::Magic);
    }
    if u64::from(u32::from_le_bytes(field(data, 4)?)).checked_add(8) != Some(data.len() as u64) {
        return Err(Error::Frame);
    }
    let mut chunks = data.get(12..).ok_or(Error::Frame)?;
    let mut align = None;
    let mut audio = None;
    while !chunks.is_empty() {
        let kind = take(&mut chunks, 4)?;
        let size = u32::from_le_bytes(field(chunks, 0)?);
        take(&mut chunks, 4)?;
        let body = take(&mut chunks, size as usize)?;
        take(&mut chunks, (size & 1) as usize)?;
        match kind {
            b"fmt " if align.is_none() => align = Some(pcm_alignment(body)?),
            b"data" if audio.is_none() => {
                let (align, channels) = align.ok_or(Error::Header)?;
                if !size.is_multiple_of(align) {
                    return Err(Error::Audio);
                }
                let samples = u64::from(size.checked_div(align).unwrap_or(0));
                audio = Some(samples.saturating_mul(u64::from(channels) << 1));
            }
            b"fmt " | b"data" => return Err(Error::Header),
            _ => {}
        }
    }
    audio.ok_or(Error::Header)
}

fn table<'a>(
    data: &mut &'a [u8],
    tags: &[&'static [u8]],
    max: u32,
) -> Result<(&'static [u8], &'a [[u8; 32]])> {
    let head = take(data, 32)?;
    let tag = tags
        .iter()
        .find(|tag| head.starts_with(tag))
        .ok_or(Error::Magic)?;
    let count = within(u32::from_le_bytes(field(take(data, 4)?, 0)?), 0, max)?;
    let size = count.checked_mul(32).ok_or(Error::Count)?;
    let names = take(data, size as usize)?.as_chunks().0;
    if names.iter().all(|name| name.contains(&0)) {
        Ok((tag, names))
    } else {
        Err(Error::Header)
    }
}

fn within(value: u32, min: u32, max: u32) -> Result<u32> {
    if (min..=max).contains(&value) {
        Ok(value)
    } else {
        Err(Error::Count)
    }
}

fn add(total: &mut u32, value: u32, max: u32) -> Result {
    *total = within(total.saturating_add(value), 0, max)?;
    Ok(())
}

fn finite<const N: usize>(data: &[u8]) -> Result<[f32; N]> {
    let mut out = [0.0; N];
    for (value, bytes) in out.iter_mut().zip(data.as_chunks().0) {
        *value = f32::from_le_bytes(*bytes);
        if !value.is_finite() {
            return Err(Error::Dimension);
        }
    }
    Ok(out)
}

fn position(data: &[u8]) -> Result<[f32; 3]> {
    inside(finite(data)?, WORLD_MAX)
}

fn inside(at: [f32; 3], limit: f32) -> Result<[f32; 3]> {
    if at.iter().all(|v| v.abs() <= limit) {
        Ok(at)
    } else {
        Err(Error::Dimension)
    }
}

fn cells(min: f32, max: f32) -> u32 {
    ((f64::from(max) - f64::from(min) + 256.0) / 128.0 + 2.0) as u32
}

pub(super) const WORLD_MAX: f32 = 65536.0;
const MODEL_MAX: f32 = 32768.0;
const TABLE_MAX: u32 = 1024;
pub const TRIANGLES_MAX: u32 = 393_216;
pub const VERTICES_MAX: u32 = 786_432;
pub const MODEL_TRIANGLES_MAX: u32 = 131_072;
pub const MODEL_VERTICES_MAX: u32 = 262_144;
const CELLS_MAX: u32 = 262_144;
const CELL_TRIANGLES_MAX: u32 = 16_777_216;
const PATH_FRAMES_MAX: u32 = 4096;
const FRAMES_MAX: u32 = 65_536;
const BONES_MAX: u32 = 256;
const SKIN_VERTICES_MAX: u32 = 4095;
const POSES_MAX: u32 = 65_536;

pub struct Mesh<'a> {
    pub name: &'a [u8],
    pub triangles: u32,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub indices: &'a [[u8; 12]],
    pub vertices: &'a [[u8; 32]],
    pub(super) slots: u32,
}

#[derive(PartialEq)]
enum Use {
    Model,
    Level,
    Mover,
}

#[derive(Default)]
struct Totals {
    triangles: u32,
    vertices: u32,
    grid: u32,
    work: u32,
}

fn name(field: &[u8; 32]) -> &[u8] {
    field.split(|&c| c == 0).next().unwrap_or_default()
}

pub fn valid_beam(count: usize, field: impl Fn(usize) -> [f32; 2]) -> bool {
    if !(16..=160).contains(&count) || !count.is_multiple_of(4) {
        return false;
    }
    let [panes, level] = field(3);
    if !matches!(level, 1. | 2. | 3.) || !(1.0..=8.).contains(&panes.abs()) || panes.fract() != 0. {
        return false;
    }
    for i in (0..count).step_by(4) {
        let tag = field(i);
        let [x, y] = field(i.saturating_add(1));
        let [u, v] = field(i.saturating_add(2));
        let [axis, seed] = field(i.saturating_add(3));
        if i < 16 {
            if tag != [0.3125, 0.78125]
                || !(0.1..=140.).contains(&x)
                || !(0.0..=2.).contains(&y)
                || !(0.0..=1.).contains(&u)
                || !(1.0..=330.).contains(&v)
                || [axis, seed] != [panes, level]
            {
                return false;
            }
        } else if tag != [0.3125, 0.875]
            || !matches!(axis, 0. | 1. | 2.)
            || !(0.0..=1.).contains(&seed)
            || !(x >= 0. && y >= 0. && u <= 1. && v <= 1. && u - x > 0.01 && v - y > 0.01)
        {
            return false;
        }
    }
    true
}

fn mesh<'a>(
    data: &mut &'a [u8],
    name: &'a [u8],
    usage: &Use,
    totals: &mut Totals,
) -> Result<Mesh<'a>> {
    let head = take(data, 80)?;
    let triangles = u32::from_le_bytes(field(head, 0)?);
    let points = u32::from_le_bytes(field(head, 4)?);
    let (faces, vertices) = if *usage == Use::Level {
        (TRIANGLES_MAX, VERTICES_MAX)
    } else {
        (MODEL_TRIANGLES_MAX, MODEL_VERTICES_MAX)
    };
    add(&mut totals.triangles, triangles, faces)?;
    add(&mut totals.vertices, points, vertices)?;
    let min = position(head.get(12..).ok_or(Error::Frame)?)?;
    let max = position(head.get(24..).ok_or(Error::Frame)?)?;
    let bounded = *usage != Use::Model;
    if bounded && min.iter().zip(&max).any(|(low, high)| low > high) {
        return Err(Error::Dimension);
    }
    if *usage == Use::Mover {
        let ([x0, _, z0], [x1, _, z1]) = (min, max);
        let area = cells(x0, x1).saturating_mul(cells(z0, z1));
        add(&mut totals.grid, area, CELLS_MAX)?;
        add(
            &mut totals.work,
            area.saturating_mul(triangles),
            CELL_TRIANGLES_MAX,
        )?;
    }
    let indices = take(data, triangles.saturating_mul(12) as usize)?
        .as_chunks()
        .0;
    if indices
        .as_flattened()
        .as_chunks()
        .0
        .iter()
        .any(|index| u32::from_le_bytes(*index) >= points)
    {
        return Err(Error::Count);
    }
    let vertices = take(data, points.saturating_mul(32) as usize)?
        .as_chunks()
        .0;
    for vertex in vertices {
        let at = position(vertex)?;
        if bounded
            && (min.iter().zip(&at).any(|(low, v)| v < low)
                || max.iter().zip(&at).any(|(high, v)| v > high))
        {
            return Err(Error::Dimension);
        }
    }
    if *usage == Use::Mover && !vertices.is_empty() {
        let pair = |i: usize, j: usize| {
            let value = |offset| {
                vertices
                    .get(i)
                    .and_then(|v| field(v, offset).ok())
                    .map(f32::from_le_bytes)
                    .unwrap_or(f32::NAN)
            };
            [value(j), value(j.saturating_add(4))]
        };
        if pair(0, 12) == [1. / 128.; 2]
            && pair(0, 20) == [0.3125, 0.78125]
            && (points != triangles.saturating_mul(2)
                || !valid_beam(vertices.len(), |i| pair(i, 20)))
        {
            return Err(Error::Frame);
        }
    }
    if *usage == Use::Level {
        for triangle in indices {
            let mut low = [f32::MAX; 3];
            let mut high = [f32::MIN; 3];
            for index in triangle.as_chunks().0 {
                let vertex = vertices
                    .get(u32::from_le_bytes(*index) as usize)
                    .ok_or(Error::Count)?;
                for ((low, high), v) in low.iter_mut().zip(&mut high).zip(position(vertex)?) {
                    *low = low.min(v);
                    *high = high.max(v);
                }
            }
            let ([x0, _, z0], [x1, _, z1]) = (low, high);
            let area = cells(x0, x1).saturating_mul(cells(z0, z1));
            add(&mut totals.work, area, CELL_TRIANGLES_MAX)?;
        }
    }
    Ok(Mesh {
        name,
        triangles,
        min,
        max,
        indices,
        vertices,
        slots: 0,
    })
}

fn ended(data: &[u8]) -> Result {
    if data.is_empty() {
        Ok(())
    } else {
        Err(Error::Frame)
    }
}

fn single(mut data: &[u8], usage: Use) -> Result<Mesh<'_>> {
    let mesh = mesh(&mut data, &[], &usage, &mut Totals::default())?;
    ended(data)?;
    Ok(mesh)
}

pub(super) fn model(data: &[u8]) -> Result<Mesh<'_>> {
    single(data, Use::Model)
}

pub(super) fn level(data: &[u8]) -> Result<Mesh<'_>> {
    single(data, Use::Level)
}

pub(super) fn meshes(mut data: &[u8]) -> Result<Vec<Mesh<'_>>> {
    spend(data.len() as u64)?;
    let (_, names) = table(&mut data, &[b"mdx4vec\0"], TABLE_MAX)?;
    let mut totals = Totals::default();
    let mut out = Vec::with_capacity(names.len());
    for field in names {
        out.push(mesh(&mut data, name(field), &Use::Mover, &mut totals)?);
    }
    ended(data)?;
    Ok(out)
}

pub struct Path<'a> {
    pub name: &'a [u8],
    raw: bool,
    count: usize,
    frames: &'a [u8],
}

impl Path<'_> {
    pub fn frames(&self) -> impl Iterator<Item = ([f32; 7], i32)> {
        (0..self.count).filter_map(|i| self.frame(i))
    }

    fn frame(&self, i: usize) -> Option<([f32; 7], i32)> {
        if self.raw {
            let frame = self.frames.as_chunks::<64>().0.get(i)?;
            let wait = i32::from_le_bytes(field(frame, 32).ok()?);
            return Some((finite(frame).ok()?, wait));
        }
        let (at, turn) = self.frames.split_at_checked(self.count.checked_mul(12)?)?;
        let [x, y, z] = finite(at.as_chunks::<12>().0.get(i)?).ok()?;
        let [a, b, c, d] = finite(turn.as_chunks::<16>().0.get(i)?).ok()?;
        Some(([x, y, z, a, b, c, d], 0))
    }
}

pub(super) fn paths(mut data: &[u8]) -> Result<Vec<Path<'_>>> {
    let (tag, names) = table(&mut data, &[b"vecpath3\0", b"vecpath\0"], TABLE_MAX)?;
    let raw = tag.len() == 9;
    let mut total = 0;
    let mut out = Vec::with_capacity(names.len());
    for field_name in names {
        let count = within(
            u32::from_le_bytes(field(take(&mut data, 4)?, 0)?),
            1,
            PATH_FRAMES_MAX,
        )?;
        add(&mut total, count, FRAMES_MAX)?;
        let count = count as usize;
        let frames = take(&mut data, count.saturating_mul(if raw { 64 } else { 28 }))?;
        if raw {
            for frame in frames.chunks(64) {
                position(frame)?;
                finite::<7>(frame)?;
            }
        } else {
            let (at, turn) = frames
                .split_at_checked(count.saturating_mul(12))
                .ok_or(Error::Frame)?;
            for at in at.chunks(12) {
                position(at)?;
            }
            for turn in turn.chunks(16) {
                finite::<4>(turn)?;
            }
        }
        out.push(Path {
            name: name(field_name),
            raw,
            count,
            frames,
        });
    }
    ended(data)?;
    Ok(out)
}

fn bones_head<'a>(data: &mut &'a [u8], tag: &[u8; 12], max: u32) -> Result<(u32, u32)> {
    let head: &'a [u8] = take(data, 36)?;
    if !head.starts_with(tag) {
        return Err(Error::Magic);
    }
    let bones = within(u32::from_le_bytes(field(head, 12)?), 1, BONES_MAX)?;
    let count = within(u32::from_le_bytes(field(head, 16)?), 1, max)?;
    if field::<16>(head, 20)? != [0; 16] {
        return Err(Error::Header);
    }
    Ok((bones, count))
}

fn placement(data: &[u8]) -> Result {
    let [x, y, z, a, b, c, d, _, _, _] = finite::<10>(data)?;
    inside([x, y, z], MODEL_MAX)?;
    let length = [a, b, c, d].iter().map(|v| v * v).sum::<f32>().sqrt();
    if (0.99..=1.01).contains(&length) {
        Ok(())
    } else {
        Err(Error::Dimension)
    }
}

pub(super) fn skeleton(mut data: &[u8]) -> Result {
    let (bones, vertices) = bones_head(&mut data, b"SKELBINF004\0", SKIN_VERTICES_MAX)?;
    let table = take(&mut data, bones.saturating_mul(76) as usize)?;
    if take(&mut data, 8)? != b"SKINPAR\0" {
        return Err(Error::Header);
    }
    let skin = take(&mut data, vertices.saturating_mul(60) as usize)?;
    ended(data)?;
    let mut depths: Vec<i32> = Vec::with_capacity(bones as usize);
    for bone in table.as_chunks::<76>().0 {
        let parent = i32::from_le_bytes(field(bone, 4)?);
        let depth = i32::from_le_bytes(field(bone, 8)?);
        let expected = match usize::try_from(parent) {
            Ok(parent) => depths
                .get(parent)
                .and_then(|d| d.checked_add(1))
                .ok_or(Error::Count)?,
            Err(_) if parent == -1 => 0,
            Err(_) => return Err(Error::Count),
        };
        if depth != expected {
            return Err(Error::Count);
        }
        depths.push(depth);
        placement(bone.get(12..).ok_or(Error::Frame)?)?;
        finite::<6>(bone.get(52..).ok_or(Error::Frame)?)?;
    }
    for vertex in skin.as_chunks::<60>().0 {
        let [x, y, z, _, _, _] = finite::<6>(vertex)?;
        inside([x, y, z], MODEL_MAX)?;
        let used = within(u32::from_le_bytes(field(vertex, 24)?), 1, 4)? as usize;
        let mut sum = 0.0;
        for (bone, weight) in field::<16>(vertex, 28)?
            .as_chunks()
            .0
            .iter()
            .zip(field::<16>(vertex, 44)?.as_chunks().0)
            .take(used)
        {
            let weight = f32::from_le_bytes(*weight);
            if u32::from_le_bytes(*bone) >= bones {
                return Err(Error::Count);
            }
            if !(0.0..=1.01).contains(&weight) {
                return Err(Error::Dimension);
            }
            sum += weight;
        }
        if !(0.99..=1.01).contains(&sum) {
            return Err(Error::Dimension);
        }
    }
    Ok(())
}

pub(super) fn bones_fit(skeleton: &[u8], animation: &[u8]) -> Result {
    let [held, moved] = [skeleton, animation].map(|file| field(file, 12).map(u32::from_le_bytes));
    if moved? > held? {
        return Err(Error::Bones);
    }
    Ok(())
}

pub(super) fn animation(mut data: &[u8]) -> Result {
    let (bones, frames) = bones_head(&mut data, b"BAX003_2013\0", PATH_FRAMES_MAX)?;
    let poses = within(bones.saturating_mul(frames), 1, POSES_MAX)?;
    let table = take(&mut data, poses.saturating_mul(40) as usize)?;
    ended(data)?;
    table
        .as_chunks::<40>()
        .0
        .iter()
        .try_for_each(|p| placement(p))
}
