use super::{Error, Result, spend};

const BOOK_MAX: u32 = 1 << 20;
const BOOKS_MAX: u32 = 1 << 22;
const TREES_MAX: usize = 1 << 16;
const ENTRY_WORK: u64 = 10;
const LEAF_WORK: u64 = 150;
const PACKET_WORK: u64 = 150;
const SOUND_WORK: u64 = 30;
const POINTS_MAX: usize = 65;
const DECODED_MAX: u64 = 256 << 20;

struct Bits<'a> {
    data: &'a [u8],
    hold: u64,
    count: u32,
    ended: bool,
}

impl<'a> Bits<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            hold: 0,
            count: 0,
            ended: false,
        }
    }

    fn take(&mut self, n: u32) -> u32 {
        while self.count < n {
            let Some((&byte, rest)) = self.data.split_first() else {
                self.ended = true;
                return 0;
            };
            self.data = rest;
            self.hold |= u64::from(byte) << self.count;
            self.count = self.count.saturating_add(8);
        }
        let value = self.hold & !(u64::MAX << n);
        self.hold >>= n;
        self.count = self.count.saturating_sub(n);
        value as u32
    }

    fn need(&mut self, n: u32) -> Result<u32> {
        let value = self.take(n);
        if self.ended {
            Err(Error::Frame)
        } else {
            Ok(value)
        }
    }

    fn flag(&mut self) -> Result<bool> {
        Ok(self.need(1)? == 1)
    }

    fn count(&mut self, n: u32) -> Result<u32> {
        Ok(self.need(n)?.saturating_add(1))
    }

    fn below(&mut self, n: u32, limit: usize) -> Result<usize> {
        let value = self.need(n)? as usize;
        known(value < limit)?;
        Ok(value)
    }

    fn skip(&mut self, n: u32, times: u32) -> Result {
        for _ in 0..times {
            self.need(n)?;
        }
        Ok(())
    }
}

fn known(good: bool) -> Result {
    if good { Ok(()) } else { Err(Error::Header) }
}

fn width(value: u32) -> u32 {
    u32::BITS.saturating_sub(value.leading_zeros())
}

struct Book {
    dimensions: u32,
    lengths: Vec<u8>,
    vectors: bool,
}

impl Book {
    fn read(bits: &mut Bits<'_>, total: &mut u32) -> Result<Self> {
        known(bits.need(24)? == 0x56_4342)?;
        let dimensions = bits.need(16)?;
        let entries = bits.need(24)?;
        let size = dimensions.saturating_mul(entries);
        *total = total.saturating_add(size);
        if !(1..=BOOK_MAX).contains(&size) || *total > BOOKS_MAX {
            return Err(Error::Count);
        }
        spend(u64::from(entries).saturating_mul(ENTRY_WORK))?;
        let lengths = Self::lengths(bits, entries as usize)?;
        let vectors = match bits.need(4)? {
            0 => false,
            kind @ 1..=2 => {
                bits.skip(32, 2)?;
                let size_of_each = bits.count(4)?;
                bits.need(1)?;
                let values = if kind == 1 {
                    root(entries, dimensions)
                } else {
                    size
                };
                bits.skip(size_of_each, values)?;
                true
            }
            _ => return Err(Error::Header),
        };
        Ok(Self {
            dimensions,
            lengths,
            vectors,
        })
    }

    fn lengths(bits: &mut Bits<'_>, entries: usize) -> Result<Vec<u8>> {
        let mut lengths = Vec::with_capacity(entries);
        if bits.flag()? {
            let mut length = bits.count(5)?;
            while let left @ 1.. = entries.saturating_sub(lengths.len()) {
                let run = bits.need(width(left as u32))? as usize;
                known(run <= left && length < 32)?;
                lengths.resize(lengths.len().saturating_add(run), length as u8);
                length = length.saturating_add(1);
            }
        } else {
            let sparse = bits.flag()?;
            for _ in 0..entries {
                let used = !sparse || bits.flag()?;
                lengths.push(if used { bits.count(5)? as u8 } else { 0 });
            }
        }
        let mut leaves = 0u64;
        let mut used = 0u32;
        for &length in lengths.iter().filter(|&&n| n != 0) {
            known(length < 32)?;
            leaves = leaves.saturating_add((1u64 << 31) >> length);
            used = used.saturating_add(1);
        }
        known(leaves == 1 << 31 || used == 1 && leaves == 1 << 30)?;
        Ok(lengths)
    }

    fn tree(&self) -> Result<Tree> {
        spend((self.lengths.len() as u64).saturating_mul(LEAF_WORK))?;
        let mut tree = Tree(vec![[Node::Free; 2]]);
        let mut free = [None; 32];
        *free.first_mut().ok_or(Error::Header)? = Some(0u32);
        for (entry, &length) in self.lengths.iter().enumerate().filter(|(_, n)| **n != 0) {
            let shorter = free
                .get_mut(..=usize::from(length))
                .ok_or(Error::Header)?
                .iter_mut();
            let mut code = None;
            for (depth, slot) in shorter.enumerate().rev() {
                code = slot.take().map(|code| (code, depth));
                if code.is_some() {
                    break;
                }
            }
            let (code, depth) = code.ok_or(Error::Header)?;
            for (depth, slot) in free
                .iter_mut()
                .enumerate()
                .take(usize::from(length).saturating_add(1))
                .skip(depth.saturating_add(1))
            {
                *slot = Some(code | (1u32 << 31) >> depth.saturating_sub(1));
            }
            tree.put(code, length, entry as u32)?;
        }
        Ok(tree)
    }
}

fn root(entries: u32, dimensions: u32) -> u32 {
    if dimensions == 1 {
        return entries;
    }
    let fits = |n: &u32| {
        n.checked_pow(dimensions)
            .is_some_and(|power| power <= entries)
    };
    (2..=entries).take_while(fits).last().unwrap_or(1)
}

#[derive(Clone, Copy)]
enum Node {
    Free,
    Branch(u32),
    Entry(u32),
}

struct Tree(Vec<[Node; 2]>);

impl Tree {
    fn put(&mut self, code: u32, length: u8, entry: u32) -> Result {
        let mut at = 0u32;
        for depth in 1..=u32::from(length) {
            let next = self.0.len() as u32;
            let side = code >> 32u32.saturating_sub(depth) & 1;
            let slot = self
                .0
                .get_mut(at as usize)
                .and_then(|pair| pair.get_mut(side as usize))
                .ok_or(Error::Header)?;
            match *slot {
                Node::Free if depth == u32::from(length) => *slot = Node::Entry(entry),
                Node::Free => {
                    *slot = Node::Branch(next);
                    self.0.push([Node::Free; 2]);
                    at = next;
                }
                Node::Branch(to) if depth < u32::from(length) => at = to,
                _ => return Err(Error::Header),
            }
        }
        Ok(())
    }

    fn next(&self, bits: &mut Bits<'_>) -> Result<u32> {
        let mut at = 0u32;
        loop {
            let side = bits.take(1);
            if bits.ended {
                return Ok(0);
            }
            match self
                .0
                .get(at as usize)
                .and_then(|pair| pair.get(side as usize))
            {
                Some(&Node::Branch(to)) => at = to,
                Some(&Node::Entry(entry)) => return Ok(entry),
                _ => return Err(Error::Frame),
            }
        }
    }
}

#[derive(Default)]
struct Class {
    dimensions: u32,
    subclasses: u32,
    master: Option<usize>,
    books: Vec<Option<usize>>,
}

struct Floor {
    partitions: Vec<usize>,
    classes: Vec<Class>,
    range: i32,
    points: Vec<i32>,
    beside: Vec<(usize, usize)>,
}

impl Floor {
    fn read(bits: &mut Bits<'_>, books: usize) -> Result<Self> {
        known(bits.need(16)? == 1)?;
        let mut partitions = Vec::new();
        for _ in 0..bits.need(5)? {
            partitions.push(bits.need(4)? as usize);
        }
        let mut classes = Vec::new();
        for _ in 0..partitions.iter().max().map_or(0, |n| n.saturating_add(1)) {
            let dimensions = bits.count(3)?;
            let subclasses = bits.need(2)?;
            let master = match subclasses {
                0 => None,
                _ => Some(bits.below(8, books)?),
            };
            let mut choice = Vec::new();
            for _ in 0..1u32 << subclasses {
                choice.push(match bits.need(8)?.checked_sub(1) {
                    None => None,
                    Some(book) if (book as usize) < books => Some(book as usize),
                    Some(_) => return Err(Error::Header),
                });
            }
            classes.push(Class {
                dimensions,
                subclasses,
                master,
                books: choice,
            });
        }
        let range = match bits.need(2)? {
            0 => 256,
            1 => 128,
            3 => 64,
            _ => return Err(Error::Header),
        };
        let size = bits.need(4)?;
        let mut points = vec![0, 1 << size];
        for &class in &partitions {
            for _ in 0..classes.get(class).ok_or(Error::Header)?.dimensions {
                points.push(bits.need(size)? as i32);
            }
        }
        let mut sorted = points.clone();
        sorted.sort_unstable();
        sorted.dedup();
        known(sorted.len() == points.len() && points.len() <= POINTS_MAX)?;
        let mut beside = Vec::new();
        for (i, &x) in points.iter().enumerate().skip(2) {
            let earlier = || points.iter().enumerate().take(i);
            let low = earlier().filter(|(_, p)| **p < x).max_by_key(|(_, p)| **p);
            let high = earlier().filter(|(_, p)| **p > x).min_by_key(|(_, p)| **p);
            beside.push((low.ok_or(Error::Header)?.0, high.ok_or(Error::Header)?.0));
        }
        Ok(Self {
            partitions,
            classes,
            range,
            points,
            beside,
        })
    }

    fn check(&self, bits: &mut Bits<'_>, trees: &[Option<Tree>], half: u32) -> Result {
        let decode = |bits: &mut Bits<'_>, book: Option<usize>| match book {
            None => Ok(0),
            Some(book) => trees
                .get(book)
                .and_then(Option::as_ref)
                .ok_or(Error::Header)?
                .next(bits),
        };
        if bits.take(1) == 0 {
            return Ok(());
        }
        let ends = width((self.range as u32).saturating_sub(1));
        let mut heights = vec![bits.take(ends) as i32, bits.take(ends) as i32];
        for &class in &self.partitions {
            let class = self.classes.get(class).ok_or(Error::Header)?;
            let mut choice = decode(bits, class.master)?;
            for _ in 0..class.dimensions {
                let book = choice & !(u32::MAX << class.subclasses);
                choice >>= class.subclasses;
                let book = class.books.get(book as usize).ok_or(Error::Header)?;
                heights.push(decode(bits, *book)? as i32);
            }
        }
        if bits.ended {
            return Ok(());
        }
        self.curve(&mut heights, half).ok_or(Error::Frame)
    }

    fn curve(&self, heights: &mut [i32], half: u32) -> Option<()> {
        let half = i32::try_from(half).ok()?;
        let mut used = [false; POINTS_MAX];
        for (i, &(low, high)) in self.beside.iter().enumerate() {
            let i = i.checked_add(2)?;
            let (x0, x1, x) = (
                *self.points.get(low)?,
                *self.points.get(high)?,
                *self.points.get(i)?,
            );
            let (y0, y1) = (*heights.get(low)?, *heights.get(high)?);
            let step = y1
                .checked_sub(y0)?
                .checked_abs()?
                .checked_mul(x.checked_sub(x0)?)?
                .checked_div(x1.checked_sub(x0)?)?;
            let guess = if y1 < y0 {
                y0.checked_sub(step)?
            } else {
                y0.checked_add(step)?
            };
            let above = self.range.checked_sub(guess)?;
            let height = heights.get_mut(i)?;
            let value = *height;
            if value == 0 {
                *height = guess;
                continue;
            }
            for i in [low, high, i] {
                *used.get_mut(i)? = true;
            }
            *height = if value >= above.min(guess).checked_mul(2)? {
                if above > guess {
                    value
                } else {
                    self.range.checked_sub(value)?.checked_sub(1)?
                }
            } else if value & 1 == 1 {
                guess.checked_sub(value.checked_add(1)? >> 1)?
            } else {
                guess.checked_add(value >> 1)?
            };
            if !(0..self.range).contains(height) {
                return None;
            }
        }
        let outside = self
            .points
            .iter()
            .zip(used)
            .skip(2)
            .any(|(&x, used)| used && x >= half);
        (!outside).then_some(())
    }
}

struct Residue {
    joined: bool,
    end: u32,
}

impl Residue {
    fn read(bits: &mut Bits<'_>, books: &[Book]) -> Result<Self> {
        let kind = bits.below(16, 3)?;
        let begin = bits.need(24)?;
        let end = bits.need(24)?;
        let part = bits.count(24)?;
        let classes = bits.count(6)?;
        bits.below(8, books.len())?;
        known(begin <= end)?;
        let mut passes = 0u32;
        for _ in 0..classes {
            passes = passes.saturating_add(bits.need(3)?.count_ones());
            if bits.flag()? {
                passes = passes.saturating_add(bits.need(5)?.count_ones());
            }
        }
        for _ in 0..passes {
            let book = books
                .get(bits.need(8)? as usize)
                .filter(|book| book.vectors)
                .ok_or(Error::Header)?;
            known(part.is_multiple_of(book.dimensions))?;
        }
        Ok(Self {
            joined: kind == 2,
            end,
        })
    }
}

struct Mapping {
    floors: Vec<usize>,
    widest: u32,
}

impl Mapping {
    fn read(
        bits: &mut Bits<'_>,
        channels: u32,
        floors: usize,
        residues: &[Residue],
    ) -> Result<Self> {
        known(bits.need(16)? == 0)?;
        let maps = if bits.flag()? { bits.count(4)? } else { 1 };
        let coupled = bits.flag()?;
        if coupled {
            known(bits.count(8)? < channels)?;
            let size = width(channels.saturating_sub(1));
            let (one, other) = (bits.need(size)?, bits.need(size)?);
            known(one != other && one < channels && other < channels)?;
        }
        known(bits.need(2)? == 0)?;
        let mut of = Vec::new();
        for _ in 0..channels {
            of.push(match maps {
                1 => 0,
                _ => bits.below(4, maps as usize)?,
            });
        }
        let mut parts = Vec::new();
        for _ in 0..maps {
            bits.need(8)?;
            let floor = bits.below(8, floors)?;
            let residue = bits.below(8, residues.len())?;
            parts.push((floor, residues.get(residue).ok_or(Error::Header)?));
        }
        let mut widest = 0;
        for (i, (_, residue)) in parts.iter().enumerate() {
            let sharing = of.iter().filter(|map| **map == i).count() as u32;
            known(sharing > 0)?;
            let shares = if residue.joined { sharing } else { 1 };
            known(shares == 1 || coupled)?;
            widest = residue.end.div_ceil(shares).max(widest);
        }
        let floors = of.iter().filter_map(|map| Some(parts.get(*map)?.0));
        Ok(Self {
            floors: floors.collect(),
            widest,
        })
    }
}

struct Setup {
    trees: Vec<Option<Tree>>,
    floors: Vec<Floor>,
    mappings: Vec<Mapping>,
    modes: Vec<(u32, usize)>,
}

impl Setup {
    fn read(packet: &[u8], channels: u32, blocks: [u32; 2]) -> Result<Self> {
        let bits = &mut Bits::new(packet.strip_prefix(b"\x05vorbis").ok_or(Error::Header)?);
        let mut total = 0;
        let mut books = Vec::new();
        for _ in 0..bits.count(8)? {
            books.push(Book::read(bits, &mut total)?);
        }
        for _ in 0..bits.count(6)? {
            known(bits.need(16)? == 0)?;
        }
        let mut floors = Vec::new();
        for _ in 0..bits.count(6)? {
            floors.push(Floor::read(bits, books.len())?);
        }
        let mut residues = Vec::new();
        for _ in 0..bits.count(6)? {
            residues.push(Residue::read(bits, &books)?);
        }
        let mut mappings = Vec::new();
        for _ in 0..bits.count(6)? {
            mappings.push(Mapping::read(bits, channels, floors.len(), &residues)?);
        }
        let mut modes = Vec::new();
        for _ in 0..bits.count(6)? {
            let [short, long] = blocks;
            let block = if bits.flag()? { long } else { short };
            known(bits.need(32)? == 0)?;
            let mapping = bits.below(8, mappings.len())?;
            let fits = mappings
                .get(mapping)
                .is_some_and(|m: &Mapping| m.widest <= block >> 1);
            known(fits)?;
            modes.push((block, mapping));
        }
        known(bits.flag()?)?;
        let mut leaves = 0usize;
        let mut trees: Vec<Option<Tree>> = books.iter().map(|_| None).collect();
        for class in floors.iter().flat_map(|floor| &floor.classes) {
            for &book in class.books.iter().chain([&class.master]).flatten() {
                let slot = trees.get_mut(book).ok_or(Error::Header)?;
                if slot.is_none() {
                    let book = books.get(book).ok_or(Error::Header)?;
                    leaves = leaves.saturating_add(book.lengths.len());
                    if leaves > TREES_MAX {
                        return Err(Error::Count);
                    }
                    *slot = Some(book.tree()?);
                }
            }
        }
        Ok(Self {
            trees,
            floors,
            mappings,
            modes,
        })
    }

    fn audio(&self, packet: &[u8], long: u32) -> Result<u32> {
        let size = packet.len() as u64;
        spend(size.saturating_mul(SOUND_WORK).saturating_add(PACKET_WORK))?;
        let bits = &mut Bits::new(packet);
        let kind = bits.need(1)?;
        let mode = bits.need(width((self.modes.len() as u32).saturating_sub(1)))?;
        let &(block, mapping) = self.modes.get(mode as usize).ok_or(Error::Frame)?;
        if kind != 0 {
            return Err(Error::Frame);
        }
        if block == long {
            bits.take(2);
        }
        for &floor in &self.mappings.get(mapping).ok_or(Error::Frame)?.floors {
            self.floors
                .get(floor)
                .ok_or(Error::Frame)?
                .check(bits, &self.trees, block >> 1)?;
        }
        Ok(block)
    }
}

fn comments(packet: &[u8]) -> Option<()> {
    let mut rest = packet.strip_prefix(b"\x03vorbis")?;
    let mut number = |skip: bool| {
        let (size, tail) = rest.split_first_chunk()?;
        let size = u32::from_le_bytes(*size);
        rest = if skip {
            tail.get(size as usize..)?
        } else {
            tail
        };
        Some(size)
    };
    number(true)?;
    for _ in 0..number(false)? {
        number(true)?;
    }
    (rest.first()? & 1 == 1).then_some(())
}

#[derive(Default)]
pub(super) struct Stream {
    channels: u32,
    blocks: [u32; 2],
    packets: u32,
    setup: Option<Setup>,
    last: Option<u32>,
    fresh: u64,
    position: u64,
    total: u64,
}

impl Stream {
    pub(super) fn new(channels: u8, blocks: u8) -> Self {
        Self {
            channels: channels.into(),
            blocks: [1 << (blocks & 15), 1 << (blocks >> 4)],
            ..Self::default()
        }
    }

    pub(super) fn packet(&mut self, packet: &[u8]) -> Result {
        let [_, long] = self.blocks;
        self.packets = self.packets.saturating_add(1);
        match (&self.setup, self.packets) {
            (_, 1) => {}
            (_, 2) => comments(packet).ok_or(Error::Frame)?,
            (None, _) => self.setup = Some(Setup::read(packet, self.channels, self.blocks)?),
            (Some(setup), _) => {
                let block = setup.audio(packet, long)?;
                let added = self.last.map_or(0, |last| last.saturating_add(block) >> 2);
                self.last = Some(block);
                self.fresh = self.fresh.saturating_add(added.into());
                self.total = self.total.saturating_add(added.into());
                if self.bytes() > DECODED_MAX {
                    return Err(Error::Size);
                }
            }
        }
        Ok(())
    }

    pub(super) fn page_end(&mut self, position: u64) -> Result {
        if self.last.is_none() || position == u64::MAX {
            return Ok(());
        }
        match position.checked_sub(self.position) {
            Some(n) if n <= self.fresh => {
                self.position = position;
                self.fresh = 0;
                Ok(())
            }
            _ => Err(Error::Frame),
        }
    }

    fn bytes(&self) -> u64 {
        self.total
            .saturating_mul(self.channels.saturating_mul(2).into())
    }

    pub(super) fn end(&self) -> Result<u64> {
        if self.total > 0 {
            Ok(self.bytes())
        } else {
            Err(Error::Frame)
        }
    }
}
