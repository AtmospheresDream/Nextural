use super::{Error, Result, spend, text};

const ATTRIBUTES_MAX: usize = 128;
const PARTS_PER_LOOK: u32 = 1024;
const BYTE_WORK: u64 = 40;

fn space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\r' | b'\n')
}

fn name_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || matches!(c, b'_' | b':')
}

fn name_rest(c: u8) -> bool {
    name_start(c) || c.is_ascii_digit() || matches!(c, b'-' | b'.')
}

pub type Attribute<'a> = (&'a [u8], &'a [u8]);

struct Cursor<'a>(&'a [u8]);

impl<'a> Cursor<'a> {
    fn eat(&mut self, prefix: &[u8]) -> bool {
        if let Some(rest) = self.0.strip_prefix(prefix) {
            self.0 = rest;
            true
        } else {
            false
        }
    }

    fn whitespace(&mut self) -> bool {
        let before = self.0.len();
        self.0 = self.0.trim_ascii_start();
        self.0.len() != before
    }

    fn until(&mut self, end: usize) -> Result<&'a [u8]> {
        let (head, tail) = self.0.split_at_checked(end).ok_or(Error::Xml)?;
        self.0 = tail;
        Ok(head)
    }

    fn name(&mut self) -> Result<&'a [u8]> {
        if !self.0.first().copied().is_some_and(name_start) {
            return Err(Error::Xml);
        }
        let n = self
            .0
            .iter()
            .position(|&c| !name_rest(c))
            .unwrap_or(self.0.len());
        self.until(n)
    }

    fn attr(&mut self) -> Result<(&'a [u8], &'a [u8])> {
        let key = self.name()?;
        self.whitespace();
        if !self.eat(b"=") {
            return Err(Error::Xml);
        }
        self.whitespace();
        let (&quote, tail) = self.0.split_first().ok_or(Error::Xml)?;
        if !matches!(quote, b'\'' | b'"') {
            return Err(Error::Xml);
        }
        self.0 = tail;
        let end = tail.iter().position(|&c| c == quote).ok_or(Error::Xml)?;
        let value = self.until(end)?;
        self.until(1)?;
        if value.contains(&b'<') {
            return Err(Error::Xml);
        }
        entities(value)?;
        Ok((key, value))
    }

    fn declaration(&mut self) -> Result {
        let mut stage = 0;
        loop {
            let separated = self.whitespace();
            if self.eat(b"?>") {
                return if stage > 0 {
                    Ok(())
                } else {
                    Err(Error::XmlDecl)
                };
            }
            if !separated {
                return Err(Error::XmlDecl);
            }
            stage = match (stage, self.attr().map_err(|_| Error::XmlDecl)?) {
                (0, (b"version", b"1.0")) => 1,
                (1, (b"encoding", b"UTF-8" | b"utf-8")) => 2,
                (1 | 2, (b"standalone", b"yes" | b"no")) => 3,
                _ => return Err(Error::XmlDecl),
            };
        }
    }

    fn attributes(
        &mut self,
        pairs: &mut [Attribute<'a>; ATTRIBUTES_MAX],
        names: &mut [&'a [u8]; ATTRIBUTES_MAX],
    ) -> Result<(bool, usize)> {
        for count in 0..=ATTRIBUTES_MAX {
            let separated = self.whitespace();
            let closed = self.eat(b"/>");
            if closed || self.eat(b">") {
                let names = names.get_mut(..count).ok_or(Error::Count)?;
                names.sort_unstable();
                return if names.array_windows().any(|[a, b]| a == b) {
                    Err(Error::Xml)
                } else {
                    Ok((closed, count))
                };
            }
            if !separated {
                return Err(Error::Xml);
            }
            let pair = self.attr()?;
            *pairs.get_mut(count).ok_or(Error::Count)? = pair;
            *names.get_mut(count).ok_or(Error::Count)? = pair.0;
        }
        Err(Error::Count)
    }

    fn skip_until(&mut self, marker: &[u8]) -> Result {
        let end = self
            .0
            .windows(marker.len())
            .position(|w| w == marker)
            .ok_or(Error::Xml)?;
        self.until(end)?;
        Ok(())
    }
}

fn entities(data: &[u8]) -> Result {
    if data.split(|&c| c == b'&').skip(1).all(|rest| {
        [b"amp;".as_slice(), b"lt;", b"gt;", b"quot;", b"apos;"]
            .iter()
            .any(|name| rest.starts_with(name))
    }) {
        Ok(())
    } else {
        Err(Error::Xml)
    }
}

fn font_element(depth: usize, name: &[u8], pairs: &[Attribute<'_>]) -> bool {
    let (element, attributes): (&[u8], usize) = match depth {
        0 => (b"xfont", 7),
        1 => (b"char", 8),
        _ => return false,
    };
    name == element
        && pairs.len() == attributes
        && pairs
            .iter()
            .all(|(key, value)| font_value(name, key, value))
}

fn font_value(element: &[u8], key: &[u8], value: &[u8]) -> bool {
    let range = match (element, key) {
        (b"xfont", b"image") => return true,
        (b"xfont", b"w" | b"h") => 1..=8192,
        (b"char", b"c") => 0..=255,
        (b"xfont", b"size" | b"ascent" | b"descent" | b"linegap")
        | (b"char", b"x" | b"y" | b"w" | b"h" | b"ox" | b"oy" | b"addx") => -8192..=8192,
        _ => return false,
    };
    core::str::from_utf8(value)
        .ok()
        .and_then(|s| s.parse::<i32>().ok())
        .is_some_and(|n| range.contains(&n))
}

pub(super) fn check(data: &[u8], font: bool) -> Result {
    walk(data, font, |_, _| {})
}

pub(super) fn walk<'a>(
    data: &'a [u8],
    font: bool,
    mut visit: impl FnMut(&'a [u8], &[Attribute<'a>]),
) -> Result {
    spend((data.len() as u64).saturating_mul(BYTE_WORK))?;
    text(data)?;
    for (i, &c) in data.iter().enumerate() {
        match c {
            b'<' | 0xef => {
                let tail = data.get(i..).ok_or(Error::Xml)?;
                if tail.starts_with(b"<!DOCTYPE") || tail.starts_with(b"<!ENTITY") {
                    return Err(Error::XmlDecl);
                }
                if tail.starts_with(b"\xef\xbf\xbe") || tail.starts_with(b"\xef\xbf\xbf") {
                    return Err(Error::Xml);
                }
            }
            0..32 if !space(c) => return Err(Error::Xml),
            _ => {}
        }
    }
    let mut src = Cursor(data);
    src.eat(b"\xef\xbb\xbf");
    src.whitespace();
    if src.eat(b"<?xml") {
        src.declaration()?;
    }
    let mut stack: [&[u8]; 64] = [&[]; 64];
    let mut depth = 0usize;
    let mut elements = 0u32;
    let mut pairs: [Attribute<'_>; ATTRIBUTES_MAX] = [(&[], &[]); ATTRIBUTES_MAX];
    let mut names: [&[u8]; ATTRIBUTES_MAX] = [&[]; ATTRIBUTES_MAX];
    let mut parts = 0u32;
    while !src.0.is_empty() {
        if parts.is_multiple_of(PARTS_PER_LOOK) {
            spend(0)?;
        }
        parts = parts.wrapping_add(1);
        if !src.eat(b"<") {
            let n = src.0.iter().position(|&c| c == b'<').unwrap_or(src.0.len());
            let value = src.until(n)?;
            if depth == 0 && !value.iter().all(|&c| space(c))
                || value.windows(3).any(|w| w == b"]]>")
            {
                return Err(Error::Xml);
            }
            entities(value)?;
        } else if src.eat(b"!--") {
            src.skip_until(b"--")?;
            if !src.eat(b"-->") {
                return Err(Error::Xml);
            }
        } else if src.eat(b"![CDATA[") {
            if depth == 0 {
                return Err(Error::Xml);
            }
            src.skip_until(b"]]>")?;
            src.eat(b"]]>");
        } else if matches!(src.0.first(), Some(b'!' | b'?')) {
            return Err(Error::XmlDecl);
        } else if src.eat(b"/") {
            depth = depth.checked_sub(1).ok_or(Error::Xml)?;
            if stack.get(depth).copied() != Some(src.name()?) {
                return Err(Error::Xml);
            }
            src.whitespace();
            if !src.eat(b">") {
                return Err(Error::Xml);
            }
        } else {
            let name = src.name()?;
            if depth == 0 && elements != 0 {
                return Err(Error::Xml);
            }
            let slot = stack.get_mut(depth).ok_or(Error::Depth)?;
            elements = elements
                .checked_add(1)
                .filter(|&n| n <= 1_000_000)
                .ok_or(Error::Count)?;
            let (closed, count) = src.attributes(&mut pairs, &mut names)?;
            let given = pairs.get(..count).ok_or(Error::Count)?;
            if font && !font_element(depth, name, given) {
                return Err(Error::Xml);
            }
            visit(name, given);
            if !closed {
                *slot = name;
                depth = depth.checked_add(1).ok_or(Error::Depth)?;
            }
        }
    }
    if elements > 0 && depth == 0 {
        Ok(())
    } else {
        Err(Error::Xml)
    }
}
