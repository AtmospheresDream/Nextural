#![deny(clippy::indexing_slicing)]

struct Bits<'a> {
    data: std::slice::Iter<'a, u8>,
    hold: u32,
    count: u32,
}

impl Bits<'_> {
    fn take(&mut self, n: u32) -> Option<u32> {
        while self.count < n {
            self.hold |= u32::from(*self.data.next()?) << self.count;
            self.count += 8;
        }
        let value = self.hold & ((1 << n) - 1);
        self.hold >>= n;
        self.count -= n;
        Some(value)
    }
}

struct Codes {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Codes {
    fn new(lengths: &[u8]) -> Option<Self> {
        let mut counts = [0u16; 16];
        for &length in lengths {
            *counts.get_mut(usize::from(length))? += 1;
        }
        counts[0] = 0;
        let mut symbols = Vec::with_capacity(lengths.len());
        for length in 1..16 {
            symbols.extend(
                lengths
                    .iter()
                    .enumerate()
                    .filter(|&(_, &l)| l == length)
                    .map(|(i, _)| i as u16),
            );
        }
        Some(Self { counts, symbols })
    }

    fn next(&self, bits: &mut Bits<'_>) -> Option<u16> {
        let [mut code, mut first, mut index] = [0i32; 3];
        for &count in self.counts.iter().skip(1) {
            let count = i32::from(count);
            code |= bits.take(1)? as i32;
            if code - count < first {
                return self
                    .symbols
                    .get(usize::try_from(index + code - first).ok()?)
                    .copied();
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        None
    }
}

const LENGTHS: [(u16, u32); 29] = [
    (3, 0),
    (4, 0),
    (5, 0),
    (6, 0),
    (7, 0),
    (8, 0),
    (9, 0),
    (10, 0),
    (11, 1),
    (13, 1),
    (15, 1),
    (17, 1),
    (19, 2),
    (23, 2),
    (27, 2),
    (31, 2),
    (35, 3),
    (43, 3),
    (51, 3),
    (59, 3),
    (67, 4),
    (83, 4),
    (99, 4),
    (115, 4),
    (131, 5),
    (163, 5),
    (195, 5),
    (227, 5),
    (258, 0),
];
const DISTANCES: [(u16, u32); 30] = [
    (1, 0),
    (2, 0),
    (3, 0),
    (4, 0),
    (5, 1),
    (7, 1),
    (9, 2),
    (13, 2),
    (17, 3),
    (25, 3),
    (33, 4),
    (49, 4),
    (65, 5),
    (97, 5),
    (129, 6),
    (193, 6),
    (257, 7),
    (385, 7),
    (513, 8),
    (769, 8),
    (1025, 9),
    (1537, 9),
    (2049, 10),
    (3073, 10),
    (4097, 11),
    (6145, 11),
    (8193, 12),
    (12289, 12),
    (16385, 13),
    (24577, 13),
];
const ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

fn fixed() -> Option<(Codes, Codes)> {
    let mut lengths = [8u8; 288];
    lengths.get_mut(144..256)?.fill(9);
    lengths.get_mut(256..280)?.fill(7);
    Some((Codes::new(&lengths)?, Codes::new(&[5; 30])?))
}

fn dynamic(bits: &mut Bits<'_>) -> Option<(Codes, Codes)> {
    let literals = bits.take(5)? as usize + 257;
    let distances = bits.take(5)? as usize + 1;
    let count = bits.take(4)? as usize + 4;
    let mut lengths = [0u8; 19];
    for &i in ORDER.iter().take(count) {
        *lengths.get_mut(i)? = bits.take(3)? as u8;
    }
    let codes = Codes::new(&lengths)?;
    let mut lengths: Vec<u8> = Vec::with_capacity(320);
    while lengths.len() < literals + distances {
        let (value, repeat) = match codes.next(bits)? {
            16 => (*lengths.last()?, bits.take(2)? + 3),
            17 => (0, bits.take(3)? + 3),
            18 => (0, bits.take(7)? + 11),
            n => (n as u8, 1),
        };
        lengths.extend((0..repeat).map(|_| value));
    }
    let (first, second) = lengths.split_at_checked(literals)?;
    Some((Codes::new(first)?, Codes::new(second.get(..distances)?)?))
}

pub fn inflate(data: &[u8], limit: usize) -> Option<Vec<u8>> {
    let mut bits = Bits {
        data: data.iter(),
        hold: 0,
        count: 0,
    };
    let mut out: Vec<u8> = Vec::new();
    loop {
        let last = bits.take(1)? == 1;
        let (literals, distances) = match bits.take(2)? {
            0 => {
                (bits.hold, bits.count) = (0, 0);
                let length = bits.take(16)?;
                if bits.take(16)? != length ^ 0xffff || out.len() + length as usize > limit {
                    return None;
                }
                let (block, rest) = bits.data.as_slice().split_at_checked(length as usize)?;
                out.extend_from_slice(block);
                bits.data = rest.iter();
                if last {
                    return Some(out);
                }
                continue;
            }
            1 => fixed()?,
            2 => dynamic(&mut bits)?,
            _ => return None,
        };
        loop {
            match literals.next(&mut bits)? {
                256 => break,
                byte @ 0..256 => out.push(byte as u8),
                symbol => {
                    let &(base, extra) = LENGTHS.get(usize::from(symbol) - 257)?;
                    let length = usize::from(base) + bits.take(extra)? as usize;
                    let &(base, extra) = DISTANCES.get(usize::from(distances.next(&mut bits)?))?;
                    let distance = usize::from(base) + bits.take(extra)? as usize;
                    let from = out.len().checked_sub(distance)?;
                    if out.len() + length > limit {
                        return None;
                    }
                    for i in from..from + length {
                        out.push(*out.get(i)?);
                    }
                }
            }
            if out.len() > limit {
                return None;
            }
        }
        if last {
            return Some(out);
        }
    }
}

struct Writer {
    out: Vec<u8>,
    hold: u32,
    count: u32,
}

impl Writer {
    fn put(&mut self, value: u32, n: u32) {
        self.hold |= value << self.count;
        self.count += n;
        while self.count >= 8 {
            self.out.push(self.hold as u8);
            self.hold >>= 8;
            self.count -= 8;
        }
    }

    fn symbol(&mut self, symbol: u32) {
        let (code, n) = match symbol {
            0..144 => (0x30 + symbol, 8),
            144..256 => (0x190 + symbol - 144, 9),
            256..280 => (symbol - 256, 7),
            _ => (0xc0 + symbol - 280, 8),
        };
        self.put(code.reverse_bits() >> (32 - n), n);
    }

    fn ranged(&mut self, table: &[(u16, u32)], value: usize) -> u32 {
        table
            .iter()
            .rposition(|&(base, _)| usize::from(base) <= value)
            .unwrap_or(0) as u32
    }
}

pub fn deflate(data: &[u8]) -> Vec<u8> {
    let mut w = Writer {
        out: Vec::new(),
        hold: 0,
        count: 0,
    };
    w.put(3, 3);
    let mut seen = vec![usize::MAX; 1 << 15];
    let mut i = 0;
    while let Some(&byte) = data.get(i) {
        let rest = data.get(i..).unwrap_or_default();
        let mut length = 0;
        let mut distance = 0;
        if let Some(head) = rest.first_chunk::<4>() {
            let hash = u32::from_le_bytes(*head).wrapping_mul(0x9e37_79b1) >> 17;
            if let Some(slot) = seen.get_mut(hash as usize) {
                let from = std::mem::replace(slot, i);
                if from < i && i - from <= 32_768 {
                    distance = i - from;
                    length = rest
                        .iter()
                        .zip(data.get(from..).unwrap_or_default())
                        .take(258)
                        .take_while(|(a, b)| a == b)
                        .count();
                }
            }
        }
        if length < 4 {
            w.symbol(u32::from(byte));
            i += 1;
            continue;
        }
        for (table, value, literal) in [(&LENGTHS[..], length, true), (&DISTANCES, distance, false)]
        {
            let code = w.ranged(table, value);
            if literal {
                w.symbol(257 + code);
            } else {
                w.put(code.reverse_bits() >> 27, 5);
            }
            if let Some(&(base, extra)) = table.get(code as usize) {
                w.put((value - usize::from(base)) as u32, extra);
            }
        }
        i += length;
    }
    w.symbol(256);
    w.put(0, 7);
    w.out
}
