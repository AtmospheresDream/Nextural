use super::{Error, Result, binary::Mesh, spend};
use crate::vfs;
use std::collections::BTreeMap;

pub(super) const SIZE_MAX: usize = 1 << 20;
const BYTE_WORK: u64 = 100;

const COMMANDS: &[&[u8]] = &[
    b"SETMSKIN",
    b"SETANIM",
    b"SETMUZZLEID",
    b"SETMUZZLE2ID",
    b"SETMUZZLE3ID",
    b"SETRIBID",
    b"SETGUNID",
    b"SETGUN2ID",
    b"SETBODYFRAME",
    b"IMAGE",
    b"CHUT",
    b"APP",
    b"ADDTILE",
    b"RENTILE",
    b"TSCROLL",
    b"SETMANENTRY",
    b"ADDMANSTR",
    b"func",
    b"endfunc",
];

fn ws(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\r')
}

fn lines(data: &[u8]) -> impl Iterator<Item = &[u8]> {
    data.split_inclusive(|&c| c == b'\n').map(|s| {
        s.strip_suffix(b"\r\n")
            .or_else(|| s.strip_suffix(b"\n"))
            .unwrap_or(s)
    })
}

fn statements(data: &[u8]) -> impl Iterator<Item = (u64, &[u8])> {
    (1..).zip(lines(data)).flat_map(|(number, line)| {
        line.split(|&c| c == b';')
            .map(move |statement| (number, statement))
    })
}

fn first_command(line: &[u8]) -> &[u8] {
    line.split(|&c| ws(c))
        .find(|s| !s.is_empty())
        .unwrap_or_default()
}

fn comment(statement: &[u8]) -> bool {
    let start = first_command(statement);
    start.starts_with(b"#") || start.starts_with(b"//")
}

#[derive(Clone, Copy, Default)]
struct Token<'a> {
    bytes: &'a [u8],
    quoted: bool,
}

fn tokenize<'a, 't>(mut line: &'a [u8], tokens: &'t mut [Token<'a>; 8]) -> Result<&'t [Token<'a>]> {
    let mut count = 0usize;
    while let Some(start) = line.iter().position(|&c| !ws(c)) {
        line = line.get(start..).ok_or(Error::Arguments)?;
        let quoted = line.starts_with(b"\"");
        let bytes;
        if let Some(rest) = line.strip_prefix(b"\"") {
            let end = rest
                .iter()
                .position(|&c| c == b'"')
                .ok_or(Error::Arguments)?;
            let (value, tail) = rest.split_at_checked(end).ok_or(Error::Arguments)?;
            bytes = value;
            line = tail.strip_prefix(b"\"").ok_or(Error::Arguments)?;
            if line.first().is_some_and(|&c| !ws(c)) {
                return Err(Error::Arguments);
            }
        } else {
            let end = line.iter().position(|&c| ws(c)).unwrap_or(line.len());
            (bytes, line) = line.split_at_checked(end).ok_or(Error::Arguments)?;
        }
        if bytes.is_empty() || bytes.iter().any(|c| matches!(c, b'\\' | b'\r' | b'"')) {
            return Err(Error::Arguments);
        }
        *tokens.get_mut(count).ok_or(Error::Arguments)? = Token { bytes, quoted };
        count = count.checked_add(1).ok_or(Error::Arguments)?;
    }
    tokens.get(..count).ok_or(Error::Arguments)
}

pub(super) struct Checked<'a> {
    data: &'a [u8],
    owner: &'a [u8],
    mover: bool,
}

impl<'a> Checked<'a> {
    pub(super) fn new(data: &'a [u8], owner: &'a [u8], mover: bool) -> Result<Self> {
        if !vfs::valid_mod_id(owner) {
            return Err(Error::Arg);
        }
        if data.len() > SIZE_MAX {
            return Err(Error::Size);
        }
        spend((data.len() as u64).saturating_mul(BYTE_WORK))?;
        let mut block = false;
        let mut functions = 0u32;
        for (i, line) in lines(data).enumerate() {
            if i >= 20000 {
                return Err(Error::Lines);
            }
            if line.len() > 512 {
                return Err(Error::Line);
            }
            for &c in line {
                match c {
                    0 => return Err(Error::Nul),
                    b'\t' | b'\r' | 32..=126 => {}
                    _ => return Err(Error::Byte),
                }
            }
            for statement in line.split(|&c| c == b';').filter(|s| !comment(s)) {
                if statement.iter().filter(|&&c| c == b'"').count() % 2 != 0 {
                    return Err(Error::Quote);
                }
                let cmd = first_command(statement);
                let opening = cmd.eq_ignore_ascii_case(b"func");
                if opening || cmd.eq_ignore_ascii_case(b"endfunc") {
                    let mut storage = [Token::default(); 8];
                    let tokens = tokenize(statement, &mut storage).map_err(|_| Error::Func)?;
                    if opening == block || mover && !mover_marker(tokens, opening) {
                        return Err(Error::Func);
                    }
                    block = opening;
                    functions = functions.saturating_add(opening.into());
                }
            }
        }
        if block || mover && functions > 1 {
            Err(Error::Func)
        } else {
            Ok(Self { data, owner, mover })
        }
    }

    pub(super) fn capacity(&self) -> Result<usize> {
        self.data.len().checked_add(2).ok_or(Error::Size)
    }

    pub(super) fn emit(
        &self,
        meshes: Option<&mut [Mesh<'_>]>,
        mut write: impl FnMut(&[u8]) -> Result,
        mut log: impl FnMut(u64, Error),
    ) -> Result {
        let mut block = false;
        let mut meshes = meshes.map(named);
        for (line, statement) in statements(self.data) {
            if comment(statement) {
                write(b"\n")?;
                continue;
            }
            if first_command(statement).eq_ignore_ascii_case(b"rem") {
                write(b"rem\n")?;
                continue;
            }
            let mut storage = [Token::default(); 8];
            let checked = tokenize(statement, &mut storage).and_then(|tokens| {
                if self.mover {
                    mover(tokens, &mut block, meshes.as_mut())
                } else {
                    allowed(tokens, self.owner)
                }
            });
            match checked {
                Ok((cmd, args)) => {
                    write(cmd)?;
                    for arg in args {
                        write(if arg.quoted { b" \"" } else { b" " })?;
                        write(arg.bytes)?;
                        if arg.quoted {
                            write(b"\"")?;
                        }
                    }
                    write(b"\n")?;
                }
                Err(e) => log(line, e),
            }
        }
        write(&[0])
    }
}

type Named<'a, 'm> = BTreeMap<&'a [u8], &'m mut Mesh<'a>>;

fn named<'a, 'm>(meshes: &'m mut [Mesh<'a>]) -> Named<'a, 'm> {
    let mut all = BTreeMap::new();
    for mesh in meshes {
        all.entry(mesh.name).or_insert(mesh);
    }
    all
}

fn mover_marker(tokens: &[Token<'_>], opening: bool) -> bool {
    match tokens {
        [_, name] => opening && name.quoted && name.bytes.eq_ignore_ascii_case(b"setMover"),
        _ => !opening && tokens.len() == 1,
    }
}

fn mover<'a, 't>(
    tokens: &'t [Token<'a>],
    block: &mut bool,
    meshes: Option<&mut Named<'_, '_>>,
) -> Result<(&'static [u8], &'t [Token<'a>])> {
    let Some((cmd, args)) = tokens.split_first() else {
        return Ok((b"", &[]));
    };
    if cmd.bytes.eq_ignore_ascii_case(b"func") && !cmd.quoted {
        *block = true;
        return Ok((b"func", args));
    }
    if cmd.bytes.eq_ignore_ascii_case(b"endfunc") && !cmd.quoted {
        *block = false;
        return Ok((b"endfunc", args));
    }
    if !*block || cmd.quoted || !cmd.bytes.eq_ignore_ascii_case(b"SETMSKIN") {
        return Err(Error::Command);
    }
    set_skin(args, meshes)?;
    Ok((b"SETMSKIN", args))
}

fn set_skin(args: &[Token<'_>], meshes: Option<&mut Named<'_, '_>>) -> Result {
    let [mesh, skin, slot, first, count] = args else {
        return Err(Error::Arguments);
    };
    let (slot, first, count) = (integer(slot)?, integer(first)?, integer(count)?);
    if !bare_name(mesh.bytes, 31) || !bare_name(skin.bytes, 64) || slot >= 32 {
        return Err(Error::Arguments);
    }
    let Some(meshes) = meshes else {
        return Ok(());
    };
    let mesh = meshes.get_mut(mesh.bytes).ok_or(Error::Mesh)?;
    if slot > mesh.slots
        || mesh
            .triangles
            .checked_sub(first)
            .is_none_or(|left| count > left)
    {
        return Err(Error::Mesh);
    }
    mesh.slots = mesh.slots.max(slot.saturating_add(1));
    Ok(())
}

fn bare_name(name: &[u8], max: usize) -> bool {
    (1..=max).contains(&name.len())
        && name
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        && !name.windows(4).any(|w| w == b"func")
}

fn integer(token: &Token<'_>) -> Result<u32> {
    if token.quoted || token.bytes.len() > 9 {
        return Err(Error::Arguments);
    }
    token.bytes.iter().try_fold(0u32, |value, &c| {
        let digit = char::from(c).to_digit(10).ok_or(Error::Arguments)?;
        value
            .checked_mul(10)
            .and_then(|v| v.checked_add(digit))
            .ok_or(Error::Arguments)
    })
}

fn local<'a>(name: &'a [u8], owner: &[u8]) -> Option<&'a [u8]> {
    name.strip_prefix(owner)?.strip_prefix(b"__")
}

fn map_ok(name: &[u8], owner: &[u8]) -> bool {
    vfs::normalize(name, 0).is_ok()
        && (name == b"ending"
            || local(name, owner).is_some_and(|s| s != b"ending" && vfs::valid_local_name(s)))
}

fn asset_ok(name: &[u8], owner: &[u8]) -> bool {
    if vfs::normalize(name, 0).is_err() {
        return false;
    }
    if let Some(local) = local(name, owner) {
        return vfs::valid_resource_name(local, true);
    }
    vfs::valid_resource_name(name, false)
}

fn number(token: &Token<'_>) -> bool {
    if token.quoted || token.bytes.len() > 64 {
        return false;
    }
    let digits = token
        .bytes
        .strip_prefix(b"-")
        .or_else(|| token.bytes.strip_prefix(b"+"))
        .unwrap_or(token.bytes);
    let mut value = 0.0;
    let mut place = 0.1;
    let mut decimal = false;
    let mut seen = false;
    for &c in digits {
        match c {
            b'.' if !decimal => decimal = true,
            b'0'..=b'9' => {
                let digit = f64::from(c.abs_diff(b'0'));
                if decimal {
                    value += digit * place;
                    place *= 0.1;
                } else {
                    value = value * 10.0 + digit;
                }
                seen = true;
            }
            _ => return false,
        }
    }
    seen && value <= f64::from(f32::MAX)
}

fn allowed<'a, 't>(
    tokens: &'t [Token<'a>],
    owner: &[u8],
) -> Result<(&'static [u8], &'t [Token<'a>])> {
    let Some((cmd, args)) = tokens.split_first() else {
        return Ok((b"", &[]));
    };
    if cmd.quoted {
        return Err(Error::Command);
    }
    if let Some(cmd) = COMMANDS
        .iter()
        .find(|name| cmd.bytes.eq_ignore_ascii_case(name))
    {
        return Ok((cmd, args));
    }
    let campaign: &[&[u8]] = &[
        b"ADDCUSTOMEP",
        b"ADDMAP",
        b"SETMAPBGM",
        b"SETMAPSKY",
        b"SETMAPSUN",
    ];
    let cmd = campaign
        .iter()
        .copied()
        .find(|name| cmd.bytes.eq_ignore_ascii_case(name))
        .ok_or(Error::Command)?;
    let map = match (cmd, args) {
        (b"ADDCUSTOMEP", [title, map])
            if title.quoted
                && title.bytes.len() <= 48
                && title.bytes.iter().all(|&c| (32..=126).contains(&c))
                && map.quoted =>
        {
            map
        }
        (b"ADDMAP", [map]) => map,
        (b"SETMAPBGM" | b"SETMAPSKY", [map, asset])
            if !map.quoted && asset.quoted && asset_ok(asset.bytes, owner) =>
        {
            map
        }
        (b"SETMAPSKY", [map, asset, mode])
            if !map.quoted
                && asset.quoted
                && asset_ok(asset.bytes, owner)
                && !mode.quoted
                && mode.bytes == b"plane" =>
        {
            map
        }
        (b"SETMAPSUN", [map, numbers @ ..])
            if !map.quoted && numbers.len() == 4 && numbers.iter().all(number) =>
        {
            map
        }
        _ => return Err(Error::Arguments),
    };
    if map_ok(map.bytes, owner) {
        Ok((cmd, args))
    } else {
        Err(Error::Map)
    }
}
