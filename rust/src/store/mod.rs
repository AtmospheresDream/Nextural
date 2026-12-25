#[cfg(not(target_family = "wasm"))]
mod ffi;
mod save;

use std::collections::BTreeSet;

const STORE_MAX: usize = 256 * 1024;
const VALUE_MAX: usize = 16384;
const ENTRIES_MAX: usize = 4096;
const PAIRS_MAX: usize = 256;
const BLOCKS_MAX: usize = 1024;
const BLOCK_MAX: usize = STORE_MAX + 37;

pub(crate) fn mod_id(id: &str) -> bool {
    crate::vfs::valid_mod_id(id.as_bytes()) && crate::vfs::normalize(id.as_bytes(), 0).is_ok()
}

fn key_valid(key: &[u8]) -> bool {
    (1..=64).contains(&key.len()) && !key.contains(&0) && str::from_utf8(key).is_ok()
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Scalar<'a> {
    False,
    True,
    Number(f64),
    String(&'a [u8]),
}

#[derive(Clone, Debug, PartialEq)]
enum Value<'a> {
    Scalar(Scalar<'a>),
    Table(Vec<(Scalar<'a>, Scalar<'a>)>),
}

type Entry<'a> = (&'a [u8], Value<'a>);

#[repr(C)]
#[derive(Clone, Copy)]
enum Tag {
    False = 1,
    True,
    Number,
    String,
    Table,
}

impl Tag {
    fn from_raw(n: i32) -> Option<Self> {
        match n {
            1 => Some(Self::False),
            2 => Some(Self::True),
            3 => Some(Self::Number),
            4 => Some(Self::String),
            5 => Some(Self::Table),
            _ => None,
        }
    }
}

fn take<'a>(input: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let (data, rest) = input.split_at_checked(n)?;
    *input = rest;
    Some(data)
}

fn byte(input: &mut &[u8]) -> Option<u8> {
    Some(*take(input, 1)?.first()?)
}

fn word(input: &mut &[u8]) -> Option<usize> {
    usize::try_from(u32::from_le_bytes(take(input, 4)?.try_into().ok()?)).ok()
}

fn scalar<'a>(tag: u8, input: &mut &'a [u8]) -> Option<Scalar<'a>> {
    match tag {
        1 => Some(Scalar::False),
        2 => Some(Scalar::True),
        3 => {
            let number = f64::from_le_bytes(take(input, 8)?.try_into().ok()?);
            number.is_finite().then_some(Scalar::Number(number))
        }
        4 => {
            let len = word(input)?;
            if len > VALUE_MAX {
                return None;
            }
            Some(Scalar::String(take(input, len)?))
        }
        _ => None,
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum TableKey<'a> {
    Number(u64),
    String(&'a [u8]),
}

fn table_key(value: Scalar<'_>) -> Option<TableKey<'_>> {
    match value {
        Scalar::Number(n) if n.is_finite() => {
            Some(TableKey::Number(if n == 0.0 { 0 } else { n.to_bits() }))
        }
        Scalar::String(s) => Some(TableKey::String(s)),
        _ => None,
    }
}

fn decode<'a>(data: &'a [u8], mut visit: impl FnMut(Entry<'a>)) -> Option<()> {
    if data.len() > STORE_MAX {
        return None;
    }
    let mut input = data.strip_prefix(b"NXS1")?;
    let count = word(&mut input)?;
    if count > ENTRIES_MAX {
        return None;
    }
    let mut keys = Vec::with_capacity(count);
    for _ in 0..count {
        let len = usize::from(byte(&mut input)?);
        let key = take(&mut input, len)?;
        if !key_valid(key) {
            return None;
        }
        keys.push(key);
        let start = input.len();
        let tag = byte(&mut input)?;
        let value = if tag == 5 {
            let n = usize::from(u16::from_le_bytes(take(&mut input, 2)?.try_into().ok()?));
            if n > PAIRS_MAX {
                return None;
            }
            let mut pairs = Vec::with_capacity(n);
            let mut unique = BTreeSet::new();
            for _ in 0..n {
                let k = scalar(byte(&mut input)?, &mut input)?;
                if !unique.insert(table_key(k)?) {
                    return None;
                }
                pairs.push((k, scalar(byte(&mut input)?, &mut input)?));
            }
            Value::Table(pairs)
        } else {
            Value::Scalar(scalar(tag, &mut input)?)
        };
        if start.checked_sub(input.len())? > VALUE_MAX {
            return None;
        }
        visit((key, value));
    }
    keys.sort_unstable();
    (input.is_empty() && keys.windows(2).all(|p| p.first() != p.last())).then_some(())
}

fn valid(data: &[u8]) -> bool {
    decode(data, |_| {}).is_some()
}

trait OutputByte: Sized {
    fn copy(dst: &mut [Self], bytes: &[u8]);
}

impl OutputByte for std::mem::MaybeUninit<u8> {
    fn copy(dst: &mut [Self], bytes: &[u8]) {
        dst.write_copy_of_slice(bytes);
    }
}

#[cfg(test)]
impl OutputByte for u8 {
    fn copy(dst: &mut [Self], bytes: &[u8]) {
        dst.copy_from_slice(bytes);
    }
}

struct Writer<'a, T> {
    buf: &'a mut [T],
    used: usize,
}

impl<T: OutputByte> Writer<'_, T> {
    fn put(&mut self, data: &[u8]) -> Option<()> {
        let end = self.used.checked_add(data.len())?;
        T::copy(self.buf.get_mut(self.used..end)?, data);
        self.used = end;
        Some(())
    }

    fn scalar(&mut self, value: Scalar<'_>) -> Option<()> {
        match value {
            Scalar::False => self.put(&[1]),
            Scalar::True => self.put(&[2]),
            Scalar::Number(n) if n.is_finite() => {
                self.put(&[3])?;
                self.put(&n.to_le_bytes())
            }
            Scalar::String(s) if s.len() <= VALUE_MAX => {
                self.put(&[4])?;
                self.put(&u32::try_from(s.len()).ok()?.to_le_bytes())?;
                self.put(s)
            }
            _ => None,
        }
    }
}

fn encode<'a>(
    entries: impl ExactSizeIterator<Item = Option<Entry<'a>>>,
    out: &mut [impl OutputByte],
) -> Option<usize> {
    let count = entries.len();
    if count > ENTRIES_MAX {
        return None;
    }
    let cap = out.len().min(STORE_MAX);
    let mut w = Writer {
        buf: out.get_mut(..cap)?,
        used: 0,
    };
    w.put(b"NXS1")?;
    w.put(&u32::try_from(count).ok()?.to_le_bytes())?;
    let mut keys = BTreeSet::new();
    for entry in entries {
        let (key, value) = entry?;
        if !key_valid(key) || !keys.insert(key) {
            return None;
        }
        w.put(&[u8::try_from(key.len()).ok()?])?;
        w.put(key)?;
        let start = w.used;
        match value {
            Value::Scalar(s) => w.scalar(s)?,
            Value::Table(pairs) => {
                if pairs.len() > PAIRS_MAX {
                    return None;
                }
                w.put(&[5])?;
                w.put(&u16::try_from(pairs.len()).ok()?.to_le_bytes())?;
                let mut unique = BTreeSet::new();
                for (key, val) in pairs {
                    if !unique.insert(table_key(key)?) {
                        return None;
                    }
                    w.scalar(key)?;
                    w.scalar(val)?;
                }
            }
        }
        if w.used.checked_sub(start)? > VALUE_MAX {
            return None;
        }
    }
    Some(w.used)
}

fn encode_snapshot<'a>(
    blocks: impl ExactSizeIterator<Item = Option<(&'a str, &'a [u8])>>,
    out: &mut [impl OutputByte],
) -> Option<usize> {
    if blocks.len() > BLOCKS_MAX {
        return None;
    }
    let mut ids = BTreeSet::new();
    let mut w = Writer { buf: out, used: 0 };
    for block in blocks {
        let (id, body) = block?;
        if !mod_id(id) || !ids.insert(id) || !valid(body) {
            return None;
        }
        w.put(&[u8::try_from(id.len()).ok()?])?;
        w.put(id.as_bytes())?;
        w.put(&u32::try_from(body.len()).ok()?.to_le_bytes())?;
        w.put(body)?;
    }
    Some(w.used)
}

fn snapshot_limit(max: usize) -> Option<usize> {
    (max <= BLOCKS_MAX).then_some(())?;
    max.checked_mul(BLOCK_MAX)
}

fn snapshot<'a>(
    mut data: &'a [u8],
    max: usize,
    wanted: Option<&str>,
) -> Result<Option<&'a [u8]>, ()> {
    if data.len() > snapshot_limit(max).ok_or(())? {
        return Err(());
    }
    let mut found = None;
    let mut ids = Vec::new();
    while !data.is_empty() {
        if ids.len() >= max {
            return Err(());
        }
        let len = usize::from(byte(&mut data).ok_or(())?);
        let id = str::from_utf8(take(&mut data, len).ok_or(())?).map_err(|_| ())?;
        if !mod_id(id) {
            return Err(());
        }
        ids.push(id);
        let size = word(&mut data).filter(|n| *n <= STORE_MAX).ok_or(())?;
        let body = take(&mut data, size).ok_or(())?;
        if (wanted.is_none() || wanted == Some(id)) && !valid(body) {
            return Err(());
        }
        if wanted == Some(id) {
            found = Some(body);
        }
    }
    ids.sort_unstable();
    if ids.windows(2).any(|p| p.first() == p.last()) {
        return Err(());
    }
    Ok(found)
}

#[cfg(test)]
mod tests;
