#![deny(clippy::indexing_slicing)]

use crate::deflate::{deflate, inflate};

const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[u8; 4]>,
}

impl Image {
    pub fn at(&self, x: usize, y: usize) -> [u8; 4] {
        self.pixels
            .get(y * self.width + x)
            .copied()
            .unwrap_or([255; 4])
    }

    pub fn near(&self, uv: [f32; 2]) -> [u8; 4] {
        let texel = |v: f32, n: usize| ((v.clamp(0.0, 1.0) * n as f32) as usize).min(n.max(1) - 1);
        self.at(texel(uv[0], self.width), texel(uv[1], self.height))
    }

    pub fn decode(data: &[u8]) -> Option<Self> {
        Self::read_png(data, false)
    }

    pub fn preview(data: &[u8]) -> Option<Self> {
        Self::read_png(data, true)
    }

    fn read_png(data: &[u8], preview: bool) -> Option<Self> {
        let mut depth = 8;
        let mut rest = data.strip_prefix(SIGNATURE)?;
        let [mut width, mut height, mut kind] = [0usize; 3];
        let mut packed = Vec::new();
        let mut palette: Vec<[u8; 4]> = Vec::new();
        let mut transparent = None;
        loop {
            let (length, tail) = rest.split_first_chunk::<4>()?;
            let length = u32::from_be_bytes(*length) as usize;
            let (tag, tail) = tail.split_first_chunk::<4>()?;
            let (body, tail) = tail.split_at_checked(length)?;
            rest = tail.get(4..)?;
            match tag {
                b"IHDR" => {
                    let (&w, more) = body.split_first_chunk::<4>()?;
                    let (&h, more) = more.split_first_chunk::<4>()?;
                    let &[bits, color, 0, 0, 0] = more else {
                        return None;
                    };
                    if bits != 8 && !(preview && color == 3 && matches!(bits, 1 | 2 | 4)) {
                        return None;
                    }
                    depth = usize::from(bits);
                    width = u32::from_be_bytes(w) as usize;
                    height = u32::from_be_bytes(h) as usize;
                    kind = usize::from(color);
                    if !(1..=8192).contains(&width) || !(1..=8192).contains(&height) {
                        return None;
                    }
                }
                b"PLTE" => {
                    palette = body
                        .as_chunks()
                        .0
                        .iter()
                        .map(|&[r, g, b]| [r, g, b, 255])
                        .collect()
                }
                b"tRNS" => match (kind, body) {
                    (0, &[0, v]) => transparent = Some([v; 3]),
                    (2, &[0, r, 0, g, 0, b]) => transparent = Some([r, g, b]),
                    (3, _) => palette.iter_mut().zip(body).for_each(|(c, &a)| c[3] = a),
                    _ => return None,
                },
                b"IDAT" => packed.extend_from_slice(body),
                b"IEND" if body.is_empty() && rest.is_empty() => break,
                b"IEND" => return None,
                _ => {}
            }
        }
        let alpha = |rgb| if transparent == Some(rgb) { 0 } else { 255 };
        let channels = match kind {
            0 | 3 => 1,
            2 => 3,
            4 => 2,
            6 => 4,
            _ => return None,
        };
        let stride = (width * channels * depth).div_ceil(8);
        let raw = inflate(packed.get(2..)?, (stride + 1) * height)?;
        let mut above = vec![0u8; stride];
        let mut pixels = Vec::with_capacity(width * height);
        for line in raw.chunks_exact(stride + 1) {
            let (&filter, line) = line.split_first()?;
            let mut row: Vec<u8> = Vec::with_capacity(stride);
            for (i, (&value, &up)) in line.iter().zip(&above).enumerate() {
                let back = i.checked_sub(channels);
                let left = back.and_then(|i| row.get(i)).copied().unwrap_or(0);
                let corner = back.and_then(|i| above.get(i)).copied().unwrap_or(0);
                let guess = match filter {
                    0 => 0,
                    1 => left,
                    2 => up,
                    3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                    4 => paeth(left, up, corner),
                    _ => return None,
                };
                row.push(value.wrapping_add(guess));
            }
            if depth < 8 {
                for x in 0..width {
                    let bit = x * depth;
                    let byte = row.get(bit / 8)?;
                    let index = (byte >> (8 - depth - bit % 8)) & ((1 << depth) - 1);
                    pixels.push(*palette.get(usize::from(index))?);
                }
                above = row;
                continue;
            }
            for pixel in row.chunks_exact(channels) {
                pixels.push(match *pixel {
                    [i] if kind == 3 => palette.get(usize::from(i)).copied()?,
                    [v] => [v, v, v, alpha([v; 3])],
                    [v, a] => [v, v, v, a],
                    [r, g, b] => [r, g, b, alpha([r, g, b])],
                    [r, g, b, a] => [r, g, b, a],
                    _ => return None,
                });
            }
            above = row;
        }
        (pixels.len() == width * height).then_some(Self {
            width,
            height,
            pixels,
        })
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut raw = Vec::with_capacity(self.pixels.len() * 4 + self.height);
        let mut above = vec![0u8; self.width * 4];
        for row in self.pixels.chunks(self.width) {
            let row = row.as_flattened();
            raw.push(2);
            raw.extend(row.iter().zip(&above).map(|(v, up)| v.wrapping_sub(*up)));
            above = row.to_vec();
        }
        let mut packed = vec![0x78, 1];
        packed.extend(deflate(&raw));
        packed.extend(adler(&raw).to_be_bytes());
        let mut head = Vec::new();
        head.extend((self.width as u32).to_be_bytes());
        head.extend((self.height as u32).to_be_bytes());
        head.extend([8, 6, 0, 0, 0]);
        let mut out = SIGNATURE.to_vec();
        for (tag, body) in [(b"IHDR", &head), (b"IDAT", &packed), (b"IEND", &Vec::new())] {
            out.extend((body.len() as u32).to_be_bytes());
            let start = out.len();
            out.extend(tag);
            out.extend(body);
            let sum = crc(out.get(start..).unwrap_or_default());
            out.extend(sum.to_be_bytes());
        }
        out
    }
}

fn paeth(left: u8, up: u8, corner: u8) -> u8 {
    let [a, b, c] = [left, up, corner].map(i32::from);
    let guess = a + b - c;
    let [da, db, dc] = [a, b, c].map(|v| (guess - v).abs());
    if da <= db && da <= dc {
        left
    } else if db <= dc {
        up
    } else {
        corner
    }
}

fn adler(data: &[u8]) -> u32 {
    let (a, b) = data.iter().fold((1u32, 0u32), |(a, b), &v| {
        let a = (a + u32::from(v)) % 65_521;
        (a, (b + a) % 65_521)
    });
    (b << 16) | a
}

fn crc(data: &[u8]) -> u32 {
    !data.iter().fold(u32::MAX, |sum, &v| {
        (0..8).fold(sum ^ u32::from(v), |c, _| {
            (c >> 1) ^ (0xedb8_8320 & (c & 1).wrapping_neg())
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_palette_rows_include_padding_and_use_byte_filters() {
        let mut png = SIGNATURE.to_vec();
        let mut chunk = |tag: &[u8], body: &[u8]| {
            png.extend((body.len() as u32).to_be_bytes());
            png.extend(tag);
            png.extend(body);
            png.extend(crc(&[tag, body].concat()).to_be_bytes());
        };
        chunk(b"IHDR", &[0, 0, 0, 3, 0, 0, 0, 2, 4, 3, 0, 0, 0]);
        chunk(b"PLTE", &[1, 2, 3, 4, 5, 6]);
        chunk(b"tRNS", &[7, 8]);
        let raw = [0, 0x01, 0x10, 2, 0x0f, 0xf0];
        let mut data = vec![0x78, 1];
        data.extend(deflate(&raw));
        data.extend(adler(&raw).to_be_bytes());
        chunk(b"IDAT", &data);
        chunk(b"IEND", &[]);
        let a = [1, 2, 3, 7];
        let b = [4, 5, 6, 8];
        assert_eq!(
            Image::preview(&png).map(|i| i.pixels),
            Some(vec![a, b, b, b, a, a])
        );
        assert!(Image::decode(&png).is_none());
    }
}
