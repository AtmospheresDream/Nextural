pub trait Coder {
    fn bit(&mut self, odds: &mut Odds, bit: bool) -> bool;
    fn even(&mut self, bit: bool) -> bool;
}

#[derive(Clone, Copy)]
pub struct Odds {
    quick: u16,
    slow: u16,
}

pub const EVEN: Odds = Odds {
    quick: 1 << 15,
    slow: 1 << 15,
};

impl Odds {
    fn split(self, range: u32) -> u32 {
        let odds = (u32::from(self.quick) + u32::from(self.slow)) >> 5;
        (range >> 12) * odds.clamp(32, 4096 - 32)
    }

    fn learn(&mut self, bit: bool) {
        let aim = if bit { u16::MAX } else { 0 };
        self.quick = near(self.quick, aim, 4);
        self.slow = near(self.slow, aim, 7);
    }
}

fn near(from: u16, to: u16, shift: u32) -> u16 {
    if to > from {
        from + ((to - from) >> shift)
    } else {
        from - ((from - to) >> shift)
    }
}

pub struct Writer {
    low: u64,
    range: u32,
    held: u8,
    waiting: u64,
    out: Vec<u8>,
}

impl Default for Writer {
    fn default() -> Self {
        Self {
            low: 0,
            range: u32::MAX,
            held: 0,
            waiting: 0,
            out: Vec::new(),
        }
    }
}

impl Writer {
    fn shift(&mut self) {
        let top = self.low >> 32;
        if self.low < 0xFF00_0000 || top > 0 {
            if self.waiting > 0 {
                self.out.push(self.held.wrapping_add(top as u8));
                for _ in 1..self.waiting {
                    self.out.push(0xFFu8.wrapping_add(top as u8));
                }
            }
            self.held = (self.low >> 24) as u8;
            self.waiting = 0;
        }
        self.waiting += 1;
        self.low = (self.low & 0x00FF_FFFF) << 8;
    }

    fn settle(&mut self) {
        while self.range < 1 << 24 {
            self.range <<= 8;
            self.shift();
        }
    }

    pub fn finish(mut self) -> Vec<u8> {
        for _ in 0..5 {
            self.shift();
        }
        self.out
    }
}

impl Coder for Writer {
    fn bit(&mut self, odds: &mut Odds, bit: bool) -> bool {
        let split = odds.split(self.range);
        if bit {
            self.range = split;
        } else {
            self.low += u64::from(split);
            self.range -= split;
        }
        odds.learn(bit);
        self.settle();
        bit
    }

    fn even(&mut self, bit: bool) -> bool {
        self.range >>= 1;
        if bit {
            self.low += u64::from(self.range);
        }
        self.settle();
        bit
    }
}

pub struct Reader {
    data: std::vec::IntoIter<u8>,
    code: u32,
    range: u32,
    beyond: bool,
}

impl Reader {
    pub fn new(data: Vec<u8>) -> Self {
        let mut reader = Self {
            data: data.into_iter(),
            code: 0,
            range: u32::MAX,
            beyond: false,
        };
        for _ in 0..4 {
            reader.take();
        }
        reader
    }

    fn take(&mut self) {
        let next = self.data.next();
        self.beyond |= next.is_none();
        self.code = self.code << 8 | u32::from(next.unwrap_or(0));
    }

    fn settle(&mut self) {
        while self.range < 1 << 24 {
            self.range <<= 8;
            self.take();
        }
    }

    pub fn beyond(&self) -> bool {
        self.beyond
    }

    pub fn whole(&self) -> bool {
        !self.beyond && self.data.len() == 0
    }
}

impl Coder for Reader {
    fn bit(&mut self, odds: &mut Odds, _: bool) -> bool {
        let split = odds.split(self.range);
        let bit = self.code < split;
        if bit {
            self.range = split;
        } else {
            self.code -= split;
            self.range -= split;
        }
        odds.learn(bit);
        self.settle();
        bit
    }

    fn even(&mut self, _: bool) -> bool {
        self.range >>= 1;
        let bit = self.code >= self.range;
        if bit {
            self.code -= self.range;
        }
        self.settle();
        bit
    }
}

pub fn number<C: Coder>(coder: &mut C, odds: &mut [Odds], value: u32) -> u32 {
    let mut got = 0;
    for one in odds {
        if !coder.bit(one, value > got) {
            return got;
        }
        got += 1;
    }
    let rest = value.wrapping_sub(got).wrapping_add(1);
    let mut wide = 0;
    while wide < 12 && coder.even(rest >> (wide + 1) > 0) {
        wide += 1;
    }
    let mut out = 1;
    for shift in (0..wide).rev() {
        out = out << 1 | u32::from(coder.even(rest >> shift & 1 == 1));
    }
    got + out - 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_bits_come_back() {
        let mut values = Vec::new();
        let mut seed = 7u32;
        for _ in 0..50_000 {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let wide = seed >> 28;
            values.push(seed >> 8 & ((1 << (wide % 12)) - 1));
        }
        let run = |coder: &mut dyn FnMut(&mut [Odds], u32) -> u32| {
            let mut odds = [EVEN; 6];
            values
                .iter()
                .map(|v| coder(&mut odds, *v))
                .collect::<Vec<_>>()
        };
        let mut writer = Writer::default();
        run(&mut |odds, v| number(&mut writer, odds, v));
        let data = writer.finish();
        let mut reader = Reader::new(data.clone());
        assert_eq!(run(&mut |odds, _| number(&mut reader, odds, 0)), values);
        assert!(reader.whole());
        let short = data.get(..data.len() - 9).unwrap_or_default();
        let mut short = Reader::new(short.to_vec());
        run(&mut |odds, _| number(&mut short, odds, 0));
        assert!(short.beyond());
    }
}
