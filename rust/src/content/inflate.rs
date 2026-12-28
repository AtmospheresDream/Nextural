use super::{Effort, Error, Result, spend};

const FAST: u32 = 10;
const SYMBOL_BITS: u32 = 15 + 5 + 15 + 13;
const SPARE_INPUT: u64 = (64 << 10) + 2;
const SPARE_TABLES: u64 = 64;
const BYTES_PER_TABLE: u64 = 120;
const BLOCK_WORK: u64 = 40;
const TABLE_WORK: u64 = 6_000;
const SYMBOL_WORK: u64 = 12;
const BYTE_WORK: u64 = 8;
const LENGTHS: [(u16, u8); 29] = [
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
const ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

struct Bits<'a> {
    data: &'a [u8],
    later: &'a [&'a [u8]],
    hold: u64,
    count: u32,
    beyond: u32,
}

impl<'a> Bits<'a> {
    fn more(&mut self) -> bool {
        while self.data.is_empty() {
            let Some((&next, later)) = self.later.split_first() else {
                return false;
            };
            (self.data, self.later) = (next, later);
        }
        true
    }

    fn fill(&mut self) {
        while self.count <= 56 {
            let byte = match self.data.split_first() {
                Some((&byte, rest)) => {
                    self.data = rest;
                    byte
                }
                None if self.more() => continue,
                None => {
                    self.beyond = self.beyond.saturating_add(8);
                    0
                }
            };
            self.hold |= u64::from(byte) << self.count;
            self.count = self.count.saturating_add(8);
        }
    }

    fn drop(&mut self, n: u32) {
        self.hold >>= n;
        self.count = self.count.saturating_sub(n);
    }

    fn held(&mut self, n: u32) -> u32 {
        let value = self.hold as u32 & !(u32::MAX << n);
        self.drop(n);
        value
    }

    fn take(&mut self, n: u32) -> Result<u32> {
        self.fill();
        let value = self.held(n);
        self.real()?;
        Ok(value)
    }

    fn raw(&mut self, mut size: usize, out: &mut impl Out) -> Result {
        while size > 0 {
            if !self.more() {
                return Err(Error::Frame);
            }
            let (now, later) = self.data.split_at(size.min(self.data.len()));
            out.raw(now);
            self.data = later;
            size = size.saturating_sub(now.len());
        }
        Ok(())
    }

    fn real(&self) -> Result {
        if self.count >= self.beyond {
            Ok(())
        } else {
            Err(Error::Frame)
        }
    }
}

struct Codes {
    fast: [u16; 1 << FAST],
    first: [u32; 16],
    count: [u32; 16],
    start: [u32; 16],
    symbols: [u16; 288],
}

impl Codes {
    fn new(lengths: &[u8]) -> Option<Self> {
        let mut codes = Self {
            fast: [0; 1 << FAST],
            first: [0; 16],
            count: [0; 16],
            start: [0; 16],
            symbols: [0; 288],
        };
        for &length in lengths.iter().filter(|n| **n != 0) {
            let count = codes.count.get_mut(usize::from(length))?;
            *count = count.checked_add(1)?;
        }
        let (mut code, mut start) = (0u32, 0u32);
        for length in 1..16usize {
            code <<= 1;
            *codes.first.get_mut(length)? = code;
            *codes.start.get_mut(length)? = start;
            let count = *codes.count.get(length)?;
            code = code.checked_add(count)?;
            start = start.checked_add(count)?;
            if code > 1 << length {
                return None;
            }
        }
        let mut used = [0u32; 16];
        for (symbol, &length) in lengths.iter().enumerate().filter(|(_, n)| **n != 0) {
            let at = usize::from(length);
            let rank = used.get_mut(at)?;
            let place = codes.start.get(at)?.checked_add(*rank)?;
            let code = codes.first.get(at)?.checked_add(*rank)?;
            *rank = rank.checked_add(1)?;
            *codes.symbols.get_mut(place as usize)? = symbol as u16;
            if u32::from(length) <= FAST {
                let from = code
                    .reverse_bits()
                    .checked_shr(32u32.checked_sub(length.into())?)?;
                for slot in codes
                    .fast
                    .iter_mut()
                    .skip(from as usize)
                    .step_by(1 << length)
                {
                    *slot = (symbol as u16) << 4 | u16::from(length);
                }
            }
        }
        Some(codes)
    }

    fn next(&self, bits: &mut Bits<'_>) -> Result<u16> {
        let index = bits.hold as usize & !(usize::MAX << FAST);
        let fast = self.fast.get(index).copied().unwrap_or_default();
        if fast != 0 {
            bits.drop(u32::from(fast & 15));
            return Ok(fast >> 4);
        }
        let mut code = 0u32;
        for length in 1..16u32 {
            code = code << 1 | (bits.hold >> length.saturating_sub(1)) as u32 & 1;
            let at = length as usize;
            let rank = |of: &[u32; 16]| of.get(at).copied().ok_or(Error::Frame);
            if let Some(rank_in) = code.checked_sub(rank(&self.first)?)
                && rank_in < rank(&self.count)?
            {
                bits.drop(length);
                let place = rank(&self.start)?.saturating_add(rank_in);
                return self
                    .symbols
                    .get(place as usize)
                    .copied()
                    .ok_or(Error::Frame);
            }
        }
        Err(Error::Frame)
    }
}

fn fixed() -> Option<(Codes, Codes)> {
    let mut lengths = [8u8; 288];
    lengths.get_mut(144..256)?.fill(9);
    lengths.get_mut(256..280)?.fill(7);
    Some((Codes::new(&lengths)?, Codes::new(&[5; 32])?))
}

fn dynamic(bits: &mut Bits<'_>) -> Result<(Codes, Codes)> {
    let literals = bits.take(5)?.saturating_add(257) as usize;
    let distances = bits.take(5)?.saturating_add(1) as usize;
    let given = bits.take(4)?.saturating_add(4) as usize;
    let total = literals.saturating_add(distances);
    let mut short = [0u8; 19];
    for &at in ORDER.iter().take(given) {
        *short.get_mut(at).ok_or(Error::Frame)? = bits.take(3)? as u8;
    }
    let short = Codes::new(&short).ok_or(Error::Frame)?;
    let mut lengths = Vec::with_capacity(total);
    while lengths.len() < total {
        bits.fill();
        let symbol = short.next(bits)?;
        let (value, run) = match symbol {
            16 => (
                *lengths.last().ok_or(Error::Frame)?,
                bits.held(2).saturating_add(3),
            ),
            17 => (0, bits.held(3).saturating_add(3)),
            18 => (0, bits.held(7).saturating_add(11)),
            _ => (symbol as u8, 1),
        };
        bits.real()?;
        lengths.resize(lengths.len().saturating_add(run as usize), value);
    }
    if lengths.len() != total {
        return Err(Error::Frame);
    }
    let (first, second) = lengths.split_at_checked(literals).ok_or(Error::Frame)?;
    Codes::new(first)
        .zip(Codes::new(second))
        .ok_or(Error::Frame)
}

trait Out {
    fn len(&self) -> u64;
    fn byte(&mut self, byte: u8);
    fn copy(&mut self, distance: u32, length: u32);
    fn raw(&mut self, data: &[u8]);
}

impl Out for u64 {
    fn len(&self) -> u64 {
        *self
    }
    fn byte(&mut self, _: u8) {
        *self = self.saturating_add(1);
    }
    fn copy(&mut self, _: u32, length: u32) {
        *self = self.saturating_add(length.into());
    }
    fn raw(&mut self, data: &[u8]) {
        *self = self.saturating_add(data.len() as u64);
    }
}

impl Out for Vec<u8> {
    fn len(&self) -> u64 {
        self.len() as u64
    }
    fn byte(&mut self, byte: u8) {
        self.push(byte);
    }
    fn copy(&mut self, distance: u32, length: u32) {
        let from = Vec::len(self).saturating_sub(distance as usize);
        let mut left = length as usize;
        while left > 0 {
            let end = from.saturating_add(left).min(Vec::len(self));
            self.extend_from_within(from..end);
            left = left.saturating_sub(end.saturating_sub(from).max(1));
        }
    }
    fn raw(&mut self, data: &[u8]) {
        self.extend_from_slice(data);
    }
}

fn block(
    bits: &mut Bits<'_>,
    codes: &(Codes, Codes),
    out: &mut impl Out,
    size: u64,
    effort: &mut Effort,
) -> Result {
    let (literals, distances) = codes;
    loop {
        effort.add(SYMBOL_WORK)?;
        if bits.count < SYMBOL_BITS {
            if let Some((bytes, rest)) = bits.data.split_first_chunk::<2>() {
                bits.hold |= u64::from(u16::from_le_bytes(*bytes)) << bits.count;
                bits.data = rest;
                bits.count = bits.count.saturating_add(16);
            }
            if bits.count < SYMBOL_BITS {
                bits.fill();
            }
        }
        match literals.next(bits)? {
            symbol @ 0..256 => {
                if out.len() >= size {
                    return Err(Error::Frame);
                }
                out.byte(symbol as u8);
            }
            256 => return bits.real(),
            symbol => {
                let &(base, extra) = LENGTHS
                    .get(usize::from(symbol).saturating_sub(257))
                    .ok_or(Error::Frame)?;
                let length = u32::from(base).saturating_add(bits.held(extra.into()));
                let slot = u32::from(distances.next(bits)?);
                let extra = (slot >> 1).saturating_sub(1);
                if slot > 29 {
                    return Err(Error::Frame);
                }
                let base = if slot < 4 {
                    slot
                } else {
                    (2 | slot & 1) << extra
                };
                let distance = base.saturating_add(bits.held(extra)).saturating_add(1);
                if u64::from(distance) > out.len() || out.len().saturating_add(length.into()) > size
                {
                    return Err(Error::Frame);
                }
                out.copy(distance, length);
            }
        }
        bits.real()?;
    }
}

fn stream(bits: &mut Bits<'_>, out: &mut impl Out, size: u64, mut tables: u64) -> Result {
    let fixed = fixed().ok_or(Error::Frame)?;
    let mut effort = Effort::default();
    loop {
        let last = bits.take(1)? == 1;
        let kind = bits.take(2)?;
        effort.add(BLOCK_WORK)?;
        match kind {
            0 => {
                bits.held(bits.count & 7);
                let length = bits.take(16)?;
                if bits.take(16)? != length ^ 0xffff
                    || out.len().saturating_add(length.into()) > size
                {
                    return Err(Error::Frame);
                }
                let held = bits.count.saturating_sub(bits.beyond) >> 3;
                let inside = length.min(held);
                for _ in 0..inside {
                    out.byte(bits.held(8) as u8);
                }
                bits.raw(length.saturating_sub(inside) as usize, out)?;
            }
            1 => block(bits, &fixed, out, size, &mut effort)?,
            2 => {
                tables = tables.checked_sub(1).ok_or(Error::Count)?;
                effort.add(TABLE_WORK)?;
                let codes = dynamic(bits)?;
                block(bits, &codes, out, size, &mut effort)?;
            }
            _ => return Err(Error::Frame),
        }
        if last {
            break;
        }
    }
    if out.len() == size {
        Ok(())
    } else {
        Err(Error::Frame)
    }
}

fn bits<'a>(data: &'a [&'a [u8]]) -> Bits<'a> {
    Bits {
        data: &[],
        later: data,
        hold: 0,
        count: 0,
        beyond: 0,
    }
}

pub(super) fn useful(size: u64) -> usize {
    let most = size.saturating_mul(2).saturating_add(SPARE_INPUT);
    most.try_into().unwrap_or(usize::MAX)
}

pub(super) fn zlib(data: &[&[u8]], size: u64) -> Result {
    spend(0)?;
    let bits = &mut bits(data);
    let [method, flags] = [bits.take(8)? as u8, bits.take(8)? as u8];
    if method & 15 != 8
        || method >> 4 > 7
        || flags & 32 != 0
        || !u16::from_be_bytes([method, flags]).is_multiple_of(31)
    {
        return Err(Error::Frame);
    }
    let tables = (size / BYTES_PER_TABLE).saturating_add(SPARE_TABLES);
    stream(bits, &mut 0u64, size, tables)
}

pub(crate) fn whole(data: &[u8], size: usize) -> Result<Vec<u8>> {
    spend((size as u64).saturating_mul(BYTE_WORK))?;
    let mut out = Vec::new();
    out.try_reserve_exact(size).map_err(|_| Error::Nomem)?;
    let data = [data];
    let bits = &mut bits(&data);
    stream(bits, &mut out, size as u64, u64::MAX)?;
    let unread = bits.count.saturating_sub(bits.beyond);
    if bits.data.is_empty() && unread < 8 && bits.hold == 0 {
        Ok(out)
    } else {
        Err(Error::Frame)
    }
}
