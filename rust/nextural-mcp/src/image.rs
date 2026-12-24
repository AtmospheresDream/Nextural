const HEADER: usize = 54;

fn le32(data: &[u8], at: usize) -> Option<usize> {
    let bytes: [u8; 4] = data.get(at..at + 4)?.try_into().ok()?;
    usize::try_from(i32::from_le_bytes(bytes)).ok()
}

pub fn screenshot(bmp: &[u8], widest: usize) -> Option<Vec<u8>> {
    if !bmp.starts_with(b"BM") || le32(bmp, 10)? != HEADER || le32(bmp, 26)? != (1 | 24 << 16) {
        return None;
    }
    let (width, height) = (le32(bmp, 18)?, le32(bmp, 22)?);
    if !(1..=8192).contains(&width) || !(1..=8192).contains(&height) {
        return None;
    }
    let stride = (width * 3).next_multiple_of(4);
    let pixels = bmp.get(HEADER..HEADER + stride * height)?;
    let step = width.div_ceil(widest.max(1));
    let (w, h) = (width / step, (height / step).max(1));
    let mut rgb = Vec::with_capacity(w * h * 3);
    for y in 0..h {
        for x in 0..w {
            for channel in [2, 1, 0] {
                let mut sum = 0;
                let mut count = 0;
                for dy in 0..step {
                    let row = height.checked_sub(1 + y * step + dy);
                    for dx in 0..step {
                        if let Some(p) =
                            row.and_then(|r| pixels.get(r * stride + (x * step + dx) * 3 + channel))
                        {
                            sum += usize::from(*p);
                            count += 1;
                        }
                    }
                }
                rgb.push(u8::try_from(sum / count.max(1)).unwrap_or(255));
            }
        }
    }
    Some(png(w, h, &rgb))
}

pub fn png(w: usize, h: usize, rgb: &[u8]) -> Vec<u8> {
    let stride = w * 3;
    let mut raw = Vec::with_capacity((stride + 1) * h);
    let mut above = vec![0; stride];
    for row in rgb.chunks_exact(stride) {
        raw.push(4);
        for (i, &v) in row.iter().enumerate() {
            let at = |line: &[u8], back: usize| {
                i.checked_sub(back)
                    .and_then(|i| line.get(i))
                    .map_or(0, |&b| i32::from(b))
            };
            let (a, b, c) = (at(row, 3), at(&above, 0), at(&above, 3));
            let (pa, pb, pc) = ((b - c).abs(), (a - c).abs(), (a + b - 2 * c).abs());
            let guess = if pa <= pb && pa <= pc {
                a
            } else if pb <= pc {
                b
            } else {
                c
            };
            raw.push(v.wrapping_sub(guess as u8));
        }
        above.copy_from_slice(row);
    }
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = Vec::new();
    header.extend((w as u32).to_be_bytes());
    header.extend((h as u32).to_be_bytes());
    header.extend([8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &header);
    chunk(&mut out, b"IDAT", &zlib(&raw));
    chunk(&mut out, b"IEND", &[]);
    out
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend(kind);
    out.extend(data);
    let mut crc = u32::MAX;
    for &b in out.iter().skip(start) {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
        }
    }
    out.extend((!crc).to_be_bytes());
}

struct Bits {
    out: Vec<u8>,
    hold: u64,
    count: u32,
}

impl Bits {
    fn put(&mut self, value: u32, bits: u32) {
        self.hold |= u64::from(value) << self.count;
        self.count += bits;
        while self.count >= 8 {
            self.out.push(self.hold as u8);
            self.hold >>= 8;
            self.count -= 8;
        }
    }

    fn code(&mut self, value: u32, bits: u32) {
        self.put(value.reverse_bits() >> (32 - bits), bits);
    }

    fn symbol(&mut self, s: u32) {
        match s {
            0..=143 => self.code(0x30 + s, 8),
            144..=255 => self.code(0x190 + s - 144, 9),
            256..=279 => self.code(s - 256, 7),
            _ => self.code(0xc0 + s - 280, 8),
        }
    }

    fn copy(&mut self, length: u32, distance: u32) {
        if length == 258 {
            self.symbol(285);
        } else {
            let (slot, extra) = slot(length - 3, 4);
            self.symbol(257 + slot);
            self.put((length - 3) & ((1 << extra) - 1), extra);
        }
        let (slot, extra) = slot(distance - 1, 2);
        self.code(slot, 5);
        self.put((distance - 1) & ((1 << extra) - 1), extra);
    }
}

fn slot(value: u32, per_step: u32) -> (u32, u32) {
    if value < per_step * 2 {
        return (value, 0);
    }
    let extra = value.ilog2() - per_step.ilog2();
    (extra * per_step + (value >> extra), extra)
}

fn zlib(data: &[u8]) -> Vec<u8> {
    let mut bits = Bits {
        out: vec![0x78, 0x01],
        hold: 0,
        count: 0,
    };
    bits.put(0b011, 3);
    let mut seen = vec![usize::MAX; 1 << 15];
    let mut at = 0;
    while let Some(&byte) = data.get(at) {
        let mut length = 0;
        let mut distance = 0;
        if let Some(&[a, b, c]) = data.get(at..at + 3) {
            let key = (usize::from(a) << 7 ^ usize::from(b) << 4 ^ usize::from(c)) & 0x7fff;
            if let Some(last) = seen.get_mut(key) {
                let from = std::mem::replace(last, at);
                if from < at && at - from <= 32768 {
                    let here = data.iter().skip(at).take(258);
                    length = data
                        .iter()
                        .skip(from)
                        .zip(here)
                        .take_while(|(x, y)| x == y)
                        .count();
                    distance = at - from;
                }
            }
        }
        if length >= 3 {
            bits.copy(length as u32, distance as u32);
            at += length;
        } else {
            bits.symbol(u32::from(byte));
            at += 1;
        }
    }
    bits.symbol(256);
    bits.put(0, 7);
    let (mut a, mut b) = (1u32, 0u32);
    for &v in data {
        a = (a + u32::from(v)) % 65521;
        b = (b + a) % 65521;
    }
    bits.out.extend((b << 16 | a).to_be_bytes());
    bits.out
}

pub fn base64(data: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for group in data.chunks(3) {
        let at = |i: usize| group.get(i).map_or(0, |&b| u32::from(b));
        let bits = at(0) << 16 | at(1) << 8 | at(2);
        for i in 0..4 {
            let digit = (bits >> (18 - 6 * i)) & 63;
            out.push(if i <= group.len() {
                DIGITS.get(digit as usize).map_or('=', |&d| char::from(d))
            } else {
                '='
            });
        }
    }
    out
}

pub fn from_base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut hold, mut bits, mut digits) = (0u32, 0, 0usize);
    let mut padding = 0;
    for c in text.bytes().filter(|c| !c.is_ascii_whitespace()) {
        let digit = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => {
                padding += 1;
                continue;
            }
            _ => return None,
        };
        if padding > 0 {
            return None;
        }
        digits += 1;
        hold = (hold << 6 | u32::from(digit)) & 0xff_ffff;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((hold >> bits) as u8);
        }
    }
    let whole = (digits + padding).is_multiple_of(4) && padding <= 2;
    (whole && digits % 4 != 1).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_round_trip() {
        for n in 0..20u8 {
            let data: Vec<u8> = (0..n).map(|i| i.wrapping_mul(37)).collect();
            assert_eq!(from_base64(&base64(&data)), Some(data));
        }
        assert_eq!(base64(b"any carnal pleas"), "YW55IGNhcm5hbCBwbGVhcw==");
        for bad in ["a", "abc", "ab=c", "a===", "ab$=", "abcd="] {
            assert_eq!(from_base64(bad), None, "{bad}");
        }
    }

    #[test]
    fn slots_match_the_deflate_tables() {
        assert_eq!(slot(0, 4), (0, 0));
        assert_eq!(slot(8, 4), (8, 1));
        assert_eq!(slot(254, 4), (27, 5));
        assert_eq!(slot(3, 2), (3, 0));
        assert_eq!(slot(4, 2), (4, 1));
        assert_eq!(slot(32767, 2), (29, 13));
    }

    #[test]
    fn refuses_pictures_that_are_not_ours() {
        assert!(screenshot(b"", 800).is_none());
        let mut bmp = vec![0; HEADER + 16];
        for (at, bytes) in [
            (0, &b"BM"[..]),
            (10, &[54]),
            (18, &[2]),
            (22, &[2]),
            (26, &[1, 0, 24]),
        ] {
            if let Some(d) = bmp.get_mut(at..at + bytes.len()) {
                d.copy_from_slice(bytes);
            }
        }
        assert!(screenshot(&bmp, 800).is_some_and(|p| p.starts_with(b"\x89PNG")));
        bmp.truncate(HEADER + 15);
        assert!(screenshot(&bmp, 800).is_none());
    }
}
