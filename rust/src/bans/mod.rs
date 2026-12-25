#[cfg(not(target_family = "wasm"))]
mod ffi;
#[cfg(test)]
mod tests;

use std::net::Ipv4Addr;

const FILE_MAX: usize = 128 * 1024;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct Ban {
    steam_id: u64,
    time: u64,
    ip: u32,
    name: [u8; 25],
    account: [u8; 16],
}

#[derive(Debug, Eq, PartialEq)]
enum Line {
    Ban(Ban),
    Keep,
    Malformed,
}

fn number(raw: &[u8]) -> Option<u64> {
    if raw.is_empty() || !raw.iter().all(u8::is_ascii_digit) {
        return None;
    }
    raw.iter().try_fold(0u64, |n, b| {
        n.checked_mul(10)?
            .checked_add(u64::from(b.checked_sub(b'0')?))
    })
}

fn account(hex: &[u8]) -> Option<[u8; 16]> {
    let mut out = [0; 16];
    if hex.len() != 32 || !hex.iter().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    for (o, pair) in out.iter_mut().zip(hex.as_chunks::<2>().0) {
        *o = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
    }
    (out != [0; 16]).then_some(out)
}

fn record(line: &[u8]) -> Option<Ban> {
    let mut parts = line.splitn(4, |b| *b == b' ');
    let kind = parts.next()?;
    let address = parts.next()?;
    let time = number(parts.next()?)?;
    let name = parts.next()?;
    if name.is_empty()
        || name.starts_with(b" ")
        || name.ends_with(b" ")
        || !name.iter().all(|b| (32..=126).contains(b))
        || name.len() > 24
    {
        return None;
    }
    let mut ban = Ban {
        time,
        ..Ban::default()
    };
    match kind {
        b"steam" => {
            ban.steam_id = number(address).filter(|id| *id != 0)?;
        }
        b"account" => ban.account = account(address)?,
        b"ip" => {
            ban.ip = u32::from(
                std::str::from_utf8(address)
                    .ok()?
                    .parse::<Ipv4Addr>()
                    .ok()?,
            );
        }
        _ => return None,
    }
    ban.name.get_mut(..name.len())?.copy_from_slice(name);
    Some(ban)
}

fn next_line(input: &[u8]) -> Option<(usize, Line)> {
    if input.len() > FILE_MAX {
        return None;
    }
    let raw = input.split_inclusive(|b| *b == b'\n').next()?;
    let line = raw.strip_suffix(b"\n").unwrap_or(raw);
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    let trimmed = line.trim_ascii_start();
    let parsed = if trimmed.is_empty() || trimmed.starts_with(b"#") {
        Line::Keep
    } else {
        record(line).map_or(Line::Malformed, Line::Ban)
    };
    Some((raw.len(), parsed))
}
