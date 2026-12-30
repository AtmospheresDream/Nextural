use super::{Error, Result};

pub const GROUPS: usize = 64;
pub const TRIANGLES: usize = 8192;
pub const GRIDS: usize = 512;
pub const PROBES: usize = 65_536;
pub const ANCHORS: usize = 32;
pub const MASKS: usize = 256;
pub const MASK_SIDE: usize = 32;
pub const MASK_BANDS: usize = 4;
pub const MASK_WIDTH: usize = MASK_SIDE * MASK_BANDS;
const MASK_PIXELS: usize = MASK_WIDTH * MASK_SIDE;
const ORIGINAL_BYTES: usize = 8 + GROUPS * (40 + 6 * 32 * 32 * 4) + TRIANGLES * 40;
pub const MAX_BYTES: usize =
    ORIGINAL_BYTES + 4 + GRIDS * (28 + ANCHORS * 48) + PROBES * 40 + 4 + MASKS * MASK_PIXELS * 4;

pub struct Room<'a> {
    pub roughness: u8,
    pub projection: Option<[[f32; 3]; 3]>,
    pub pixels: &'a [[u8; 4]],
    pub faces: &'a [[u8; 40]],
}

pub struct Picture<'a> {
    pub quality: u8,
    pub rooms: Vec<Room<'a>>,
    pub grids: Vec<Grid<'a>>,
    pub masks: &'a [[u8; 4]],
}

pub struct Grid<'a> {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub dims: [usize; 3],
    pub anchors: &'a [[u8; 48]],
    pub probes: &'a [[u8; 40]],
}

fn word(data: &mut &[u8]) -> Result<[u8; 4]> {
    let (&value, rest) = data.split_first_chunk().ok_or(Error::Frame)?;
    *data = rest;
    Ok(value)
}

fn point(data: &mut &[u8]) -> Result<[f32; 3]> {
    let mut xyz = [0.; 3];
    for v in &mut xyz {
        *v = f32::from_le_bytes(word(data)?);
        if !(-65_536.0..=65_536.0).contains(v) {
            return Err(Error::Dimension);
        }
    }
    Ok(xyz)
}

fn records<'a, const N: usize>(data: &mut &'a [u8], n: usize) -> Result<&'a [[u8; N]]> {
    let size = n.checked_mul(N).ok_or(Error::Frame)?;
    Ok(data
        .split_off(..size)
        .ok_or(Error::Frame)?
        .as_chunks::<N>()
        .0)
}

fn anchor(mut data: &[u8]) -> Result {
    point(&mut data)?;
    let radius = f32::from_le_bytes(word(&mut data)?);
    let colour = point(&mut data)?;
    let normal = point(&mut data)?;
    let half_height = f32::from_le_bytes(word(&mut data)?);
    let [_, _, a, b] = word(&mut data)?;
    if !(radius > 0. && radius <= 8192.)
        || !(half_height > 0. && half_height <= 8192.)
        || [a, b] != [0, 0]
        || !colour.into_iter().all(|v| (0.0..=1.0).contains(&v))
        || (normal != [0.; 3]
            && !(0.99..=1.01).contains(&normal.into_iter().map(|v| v * v).sum::<f32>().sqrt()))
    {
        return Err(Error::Dimension);
    }
    Ok(())
}

fn grids<'a>(data: &mut &'a [u8]) -> Result<Vec<Grid<'a>>> {
    let count = usize::try_from(u32::from_le_bytes(word(data)?)).map_err(|_| Error::Count)?;
    if count > GRIDS {
        return Err(Error::Count);
    }
    let mut out = Vec::new();
    out.try_reserve_exact(count).map_err(|_| Error::Nomem)?;
    let mut left = PROBES;
    for _ in 0..count {
        let min = point(data)?;
        let max = point(data)?;
        let [x, y, z, n] = word(data)?;
        let dims = [x, y, z].map(usize::from);
        if min.into_iter().zip(max).any(|(a, b)| a >= b)
            || !dims.into_iter().all(|d| (1..=128).contains(&d))
        {
            return Err(Error::Dimension);
        }
        if usize::from(n) > ANCHORS {
            return Err(Error::Count);
        }
        let cells = dims
            .into_iter()
            .try_fold(1usize, usize::checked_mul)
            .ok_or(Error::Count)?;
        left = left.checked_sub(cells).ok_or(Error::Count)?;
        let anchors = records::<48>(data, usize::from(n))?;
        for a in anchors {
            anchor(a)?;
        }
        let probes = records::<40>(data, cells)?;
        let forbidden = u32::MAX.checked_shl(u32::from(n)).unwrap_or(0);
        for p in probes {
            let bits = p.last_chunk().ok_or(Error::Frame)?;
            if u32::from_le_bytes(*bits) & forbidden != 0 {
                return Err(Error::Header);
            }
        }
        out.push(Grid {
            min,
            max,
            dims,
            anchors,
            probes,
        });
    }
    Ok(out)
}

fn masks<'a>(data: &mut &'a [u8], grids: &[Grid<'_>]) -> Result<&'a [[u8; 4]]> {
    let count = usize::try_from(u32::from_le_bytes(word(data)?)).map_err(|_| Error::Count)?;
    if count > MASKS {
        return Err(Error::Count);
    }
    for anchor in grids.iter().flat_map(|g| g.anchors) {
        let &[_, index, _, _] = anchor.last_chunk().ok_or(Error::Frame)?;
        if usize::from(index) >= count {
            return Err(Error::Count);
        }
    }
    let pixels = records::<4>(data, count.checked_mul(MASK_PIXELS).ok_or(Error::Count)?)?;
    const LAST: usize = MASK_SIDE - 1;
    let edge = |n: usize| matches!(n % MASK_SIDE, 0 | LAST);
    for (y, row) in pixels.as_chunks::<MASK_WIDTH>().0.iter().enumerate() {
        for (x, &[r, g, b, a]) in row.iter().enumerate() {
            if a != 255 || ((edge(x) || edge(y)) && [r, g, b] != [0; 3]) {
                return Err(Error::Header);
            }
        }
    }
    Ok(pixels)
}

fn parse(mut data: &[u8]) -> Result<Picture<'_>> {
    let directional = data.starts_with(b"NXR3");
    let limit = if directional {
        MAX_BYTES
    } else {
        ORIGINAL_BYTES
    };
    if data.len() > limit {
        return Err(Error::Size);
    }
    let (magic, rest) = data.split_first_chunk::<4>().ok_or(Error::Magic)?;
    let projected = match magic {
        b"NXR1" => false,
        b"NXR2" | b"NXR3" => true,
        _ => return Err(Error::Magic),
    };
    data = rest;
    let (&[quality, count, a, b], rest) = data.split_first_chunk().ok_or(Error::Frame)?;
    data = rest;
    let count = usize::from(count);
    if !(1..=3).contains(&quality) || (directional && quality == 1) || [a, b] != [0, 0] {
        return Err(Error::Header);
    }
    if count > GROUPS || (quality == 1 && count != 0) {
        return Err(Error::Count);
    }
    let mut rooms = Vec::new();
    rooms.try_reserve_exact(count).map_err(|_| Error::Nomem)?;
    let mut left = TRIANGLES;
    let bytes = if quality == 3 {
        6 * 32 * 32 * 4
    } else {
        6 * 16 * 16 * 4
    };
    for _ in 0..count {
        let (&[roughness, reserved, lo, hi], rest) =
            data.split_first_chunk().ok_or(Error::Frame)?;
        data = rest;
        if roughness > 100 || reserved != 0 {
            return Err(Error::Header);
        }
        let n = usize::from(u16::from_le_bytes([lo, hi]));
        if n == 0 {
            return Err(Error::Count);
        }
        left = left.checked_sub(n).ok_or(Error::Count)?;
        let projection = if projected {
            let values = [point(&mut data)?, point(&mut data)?, point(&mut data)?];
            let [min, max, at] = values;
            if min
                .into_iter()
                .zip(max)
                .zip(at)
                .any(|((a, b), p)| !(a < p && p < b))
            {
                return Err(Error::Dimension);
            }
            Some(values)
        } else {
            None
        };
        let pixels = data
            .split_off(..bytes)
            .ok_or(Error::Frame)?
            .as_chunks::<4>()
            .0;
        let faces = records::<40>(&mut data, n)?;
        for face in faces {
            let (points, tail) = face.split_last_chunk::<4>().ok_or(Error::Frame)?;
            if !matches!(tail, [1..=100, 0..=1, 0, 0]) {
                return Err(Error::Header);
            }
            for &word in points.as_chunks::<4>().0 {
                if !(-65_536.0..=65_536.0).contains(&f32::from_le_bytes(word)) {
                    return Err(Error::Dimension);
                }
            }
        }
        rooms.push(Room {
            projection,
            roughness,
            pixels,
            faces,
        });
    }
    let grids = if directional {
        grids(&mut data)?
    } else {
        vec![]
    };
    let masks = if directional {
        masks(&mut data, &grids)?
    } else {
        &[]
    };
    if !data.is_empty() {
        return Err(Error::Frame);
    }
    Ok(Picture {
        quality,
        rooms,
        grids,
        masks,
    })
}

pub fn read(data: &[u8]) -> Option<Picture<'_>> {
    parse(data).ok()
}

pub(super) fn check(data: &[u8]) -> Result {
    parse(data).map(drop)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::indexing_slicing, clippy::arithmetic_side_effects)]
    use super::*;

    fn grid(data: &mut Vec<u8>, [x, y, z, n]: [u8; 4], visible: u32) {
        for v in [-65_536_f32, -1., -1., 1., 1., 65_536.] {
            data.extend(v.to_le_bytes());
        }
        data.extend([x, y, z, n]);
        for _ in 0..n {
            for v in [0_f32, 0., 0., 8192., 0., 0.5, 1., 0., -1., 0., 8192., 0.] {
                data.extend(v.to_le_bytes());
            }
        }
        for _ in 0..[x, y, z].into_iter().map(usize::from).product::<usize>() {
            data.extend([255; 36]);
            data.extend(visible.to_le_bytes());
        }
    }

    fn atlas(data: &mut Vec<u8>, count: u32) {
        data.extend(count.to_le_bytes());
        for _ in 0..count {
            for _ in 0..MASK_PIXELS {
                data.extend([0, 0, 0, 255]);
            }
        }
    }

    #[test]
    fn shapes_are_bounded_and_shared_between_grids() -> Result {
        let mut data = b"NXR3\x03\0\0\0\x02\0\0\0".to_vec();
        grid(&mut data, [1, 1, 1, 1], 1);
        grid(&mut data, [1, 1, 1, 1], 1);
        let start = data.len();
        atlas(&mut data, 0);
        assert_eq!(check(&data), Err(Error::Count));
        data.truncate(start);
        atlas(&mut data, 256);
        data[85] = 255;
        data[201] = 255;
        let pixel = |x, y| start + 4 + (y * MASK_WIDTH + x) * 4;
        let last = pixel(126, 8190);
        data[last..last + 3].copy_from_slice(&[255, 0, 113]);
        let picture = read(&data).ok_or(Error::Frame)?;
        assert_eq!(picture.masks.len(), MASKS * MASK_PIXELS);
        assert_eq!(picture.masks[8190 * MASK_WIDTH + 126], [255, 0, 113, 255]);
        data[start] = 1;
        assert_eq!(check(&data), Err(Error::Count));
        data[start] = 0;
        data[start + 1] = 0;
        data[start] = 255;
        assert_eq!(check(&data), Err(Error::Count));
        data[start] = 0;
        data[start + 1] = 1;
        for (x, y) in [
            (0, 1),
            (1, 0),
            (31, 1),
            (32, 1),
            (1, 31),
            (1, 32),
            (127, 8190),
            (126, 8191),
        ] {
            data[pixel(x, y)] = 1;
            assert_eq!(check(&data), Err(Error::Header));
            data[pixel(x, y)] = 0;
        }
        data[last + 3] = 254;
        assert_eq!(check(&data), Err(Error::Header));
        Ok(())
    }

    #[test]
    fn grids_have_exact_frames_and_bounded_values() -> Result {
        let mut data = b"NXR3\x02\0\0\0\x01\0\0\0".to_vec();
        grid(&mut data, [2, 1, 3, 1], 1);
        atlas(&mut data, 1);
        let ok = |bytes: &[u8]| super::super::accept("maps/map_a/map.nxr", bytes, &[]).is_ok();
        assert!(ok(&data));
        let pic = read(&data).ok_or(Error::Frame)?;
        assert_eq!(pic.grids.len(), 1);
        let g = &pic.grids[0];
        assert_eq!(g.dims, [2, 1, 3]);
        assert_eq!(g.min, [-65536., -1., -1.]);
        assert_eq!(g.max, [1., 1., 65536.]);
        assert_eq!(g.anchors.len(), 1);
        assert_eq!(g.probes.len(), 6);
        for n in 0..data.len() {
            assert!(!ok(&data[..n]));
        }
        for (i, bad) in [
            (4, 1),
            (9, 3),
            (36, 0),
            (37, 129),
            (38, 255),
            (39, 33),
            (124, 2),
            (85, 1),
            (86, 1),
            (87, 255),
            (data.len() - 1, 128),
        ] {
            let mut copy = data.clone();
            copy[i] = bad;
            assert!(!ok(&copy));
        }
        for (i, bad) in [
            (12, f32::NAN),
            (16, 1.),
            (24, -65536.),
            (28, f32::INFINITY),
            (32, 65537.),
            (40, -65537.),
            (44, f32::NEG_INFINITY),
            (52, 0.),
            (52, 8192.5),
            (52, f32::NAN),
            (56, -0.01),
            (60, 1.01),
            (64, f32::NAN),
            (68, 0.9),
            (72, -0.1),
            (76, f32::INFINITY),
            (80, 0.),
            (80, 8193.),
            (80, f32::NAN),
        ] {
            let mut copy = data.clone();
            copy[i..i + 4].copy_from_slice(&bad.to_le_bytes());
            assert!(!ok(&copy));
        }
        data[68..80].fill(0);
        data[84] = 255;
        assert!(ok(&data));
        data.push(0);
        assert!(!ok(&data));
        Ok(())
    }

    #[test]
    fn probe_budget_is_shared_between_grids() {
        let mut data = b"NXR3\x03\0\0\0\0\0\0\0".to_vec();
        assert_eq!(check(&data), Err(Error::Frame));
        atlas(&mut data, 0);
        assert_eq!(check(&data), Ok(()));
        data.truncate(12);
        data[8] = 1;
        grid(&mut data, [128, 128, 4, 0], 0);
        atlas(&mut data, 0);
        assert_eq!(check(&data), Ok(()));
        data[76] = 1;
        assert_eq!(check(&data), Err(Error::Header));
        data[76] = 0;
        data[8] = 2;
        data.truncate(data.len() - 4);
        grid(&mut data, [1, 1, 1, 0], 0);
        atlas(&mut data, 0);
        assert_eq!(check(&data), Err(Error::Count));
        data[8..12].copy_from_slice(&513u32.to_le_bytes());
        assert_eq!(check(&data), Err(Error::Count));
    }

    #[test]
    fn projected_room_limits() {
        let mut data = b"NXR2\x03\x40\0\0".to_vec();
        for _ in 0..GROUPS {
            data.extend([35, 0, 128, 0]);
            for value in [-65536_f32, -1., -1., 1., 1., 65536., 0., 0., 0.] {
                data.extend(value.to_le_bytes());
            }
            data.resize(data.len() + 6 * 32 * 32 * 4, 0);
            for _ in 0..128 {
                data.extend([0; 36]);
                data.extend([100, 1, 0, 0]);
            }
        }
        assert_eq!(data.len(), ORIGINAL_BYTES);
        assert_eq!(check(&data), Ok(()));
        data.push(0);
        assert_eq!(check(&data), Err(Error::Size));
        data.pop();
        for i in 12..48 {
            assert_eq!(check(&data[..i]), Err(Error::Frame));
        }
        for (at, bad) in [
            (12, f32::NAN),
            (16, 1.),
            (24, f32::INFINITY),
            (32, 65537.),
            (36, -65536.),
            (44, 65536.),
        ] {
            let old = data[at..at + 4].to_vec();
            data[at..at + 4].copy_from_slice(&bad.to_le_bytes());
            assert_eq!(check(&data), Err(Error::Dimension));
            data[at..at + 4].copy_from_slice(&old);
        }
        data[3] = b'3';
        data.extend(512u32.to_le_bytes());
        for _ in 0..GRIDS {
            grid(&mut data, [8, 4, 4, 32], u32::MAX);
        }
        atlas(&mut data, 256);
        assert_eq!(data.len(), MAX_BYTES);
        assert_eq!(check(&data), Ok(()));
        data.push(0);
        assert_eq!(check(&data), Err(Error::Size));
    }

    #[test]
    fn reflection_limits() {
        let mut data = b"NXR1\x02\x01\0\0\x32\0\x01\0".to_vec();
        data.resize(12 + 6 * 16 * 16 * 4 + 40, 0);
        let face = data.len() - 40;
        data[face + 36] = 12;
        let ok = |bytes: &[u8]| super::super::accept("maps/map_a/map.nxr", bytes, &[]).is_ok();
        assert!(ok(&data));
        assert_eq!(check(&data[..19]), Err(Error::Frame));
        for n in [0, 3, 7, 10, 12, face - 1, face, face + 39] {
            assert!(!ok(&data[..n]));
        }
        for (i, value) in [
            (0, 0),
            (4, 1),
            (4, 4),
            (5, 65),
            (6, 1),
            (8, 101),
            (9, 1),
            (10, 0),
            (11, 33),
            (face + 36, 101),
            (face + 37, 2),
            (face + 39, 1),
        ] {
            let mut bad = data.clone();
            bad[i] = value;
            assert!(!ok(&bad));
        }
        for value in [f32::NAN, f32::INFINITY, -2e6] {
            data[face..face + 4].copy_from_slice(&value.to_le_bytes());
            assert!(!ok(&data));
        }
        data[face..face + 4].fill(0);
        data.push(0);
        assert!(!ok(&data));
        assert!(!ok(&vec![0; MAX_BYTES + 1]));
    }
}
