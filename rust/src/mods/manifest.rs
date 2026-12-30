use super::{abi::*, *};
use std::collections::{BTreeMap, BTreeSet};

const CAMPAIGNS_MAX: usize = 64;
const EPISODES_MAX: usize = 256;
const EPISODE_MAPS_MAX: usize = 64;

#[derive(Default)]
pub(super) struct Model {
    pub header: Manifest,
    pub requires: Vec<Dependency>,
    pub after: Vec<Id>,
    pub conflicts: Vec<Id>,
    pub campaigns: Vec<(Campaign, Vec<Name>)>,
    pub episodes: Vec<(Episode, Vec<Name>)>,
    pub maps: Vec<Map>,
    episode_lines: Vec<u32>,
    maps_lines: Vec<u32>,
}

pub(crate) fn version(s: &str, short: bool) -> Result<Version> {
    let mut parts = s.split('.');
    let mut part = |required: bool| match parts.next() {
        Some(s) if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) => {
            s.parse::<u16>().map_err(|_| E::Value)
        }
        None if !required => Ok(0),
        _ => Err(E::Value),
    };
    let v = Version {
        major: part(true)?,
        minor: part(!short)?,
        patch: part(!short)?,
    };
    if parts.next().is_some() {
        Err(E::Value)
    } else {
        Ok(v)
    }
}
pub(crate) fn dependency(s: &str) -> Result<Dependency> {
    let Some(at) = s.find(['<', '>', '=', '!']) else {
        return Ok(Dependency {
            id: mod_id(s)?,
            ..Default::default()
        });
    };
    let (id, tail) = s.split_at_checked(at).ok_or(E::Value)?;
    let (cmp, num) = tail
        .strip_prefix(">=")
        .map(|v| (2, v))
        .or_else(|| tail.strip_prefix('=').map(|v| (1, v)))
        .ok_or(E::Value)?;
    Ok(Dependency {
        id: mod_id(trim(id))?,
        compare: cmp,
        version: version(trim(num), true)?,
    })
}
pub(crate) fn title(s: &str) -> Result<Field<49>> {
    if (1..=48).contains(&s.len())
        && s.bytes()
            .all(|b| (32..127).contains(&b) && b != b'"' && b != b'\\')
    {
        Ok(Field::new(s))
    } else {
        Err(E::Value)
    }
}
pub(crate) fn description(s: &str) -> Result<Field<513>> {
    if s.len() > 512 {
        Err(E::Value)
    } else {
        Ok(Field::new(s))
    }
}
fn number(s: &str) -> Result<f64> {
    let negative = s.starts_with('-');
    let unsigned = s.strip_prefix(['-', '+']).unwrap_or(s);
    let (digits, exponent) = unsigned
        .split_once(['e', 'E'])
        .map_or((unsigned, None), |(d, e)| (d, Some(e)));
    let mut fraction = false;
    let mut seen = false;
    let mut kept = 0u8;
    let mut mantissa = 0u64;
    let mut scale = 0i32;
    for b in digits.bytes() {
        if b == b'.' && !fraction {
            fraction = true;
            continue;
        }
        if !b.is_ascii_digit() {
            return Err(E::Value);
        }
        seen = true;
        if kept < 18 {
            mantissa = mantissa
                .checked_mul(10)
                .and_then(|v| v.checked_add(u64::from(b.abs_diff(b'0'))))
                .ok_or(E::Value)?;
            if mantissa != 0 {
                kept = kept.saturating_add(1)
            }
            if fraction {
                scale = scale.saturating_sub(1)
            }
        } else if !fraction {
            scale = scale.saturating_add(1);
        }
    }
    if !seen {
        return Err(E::Value);
    }
    if let Some(exp) = exponent {
        let digits = exp.strip_prefix(['-', '+']).unwrap_or(exp);
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err(E::Value);
        }
        let power = digits.bytes().fold(0i32, |n, b| {
            n.saturating_mul(10)
                .saturating_add(i32::from(b.abs_diff(b'0')))
        });
        scale = if exp.starts_with('-') {
            scale.saturating_sub(power)
        } else {
            scale.saturating_add(power)
        };
    }
    let magnitude = if mantissa == 0 || scale < -400 {
        0.0
    } else {
        let digits = mantissa.ilog10() as i32;
        let exponent = scale.saturating_add(digits);
        if exponent > 308
            || (exponent == 308
                && mantissa.saturating_mul(10u64.pow(17u32.saturating_sub(digits as u32)))
                    > 179_769_313_486_231_570)
        {
            return Err(E::Value);
        }
        ffi::scale_decimal(mantissa, scale)?
    };
    if magnitude > f64::from(f32::MAX) {
        return Err(E::Value);
    }
    Ok(if negative { -magnitude } else { magnitude })
}
fn file_path(s: &str, prefix: &str, ext: &str) -> Result<Path> {
    let path = normalized(s, true, true)?;
    let lower = path.text().to_ascii_lowercase();
    if !lower
        .strip_prefix(prefix)
        .and_then(|v| v.strip_suffix(ext))
        .is_some_and(|v| !v.is_empty())
        || lower.matches('/').count() > 16
    {
        return Err(E::Value);
    }
    Ok(path)
}
fn directory(s: &str) -> Result<Path> {
    let path = normalized(s, false, true)?;
    let lower = path.text().to_ascii_lowercase();
    if matches!(
        lower.split('/').next(),
        Some(
            "assets"
                | "music"
                | "sky"
                | "mapskin"
                | "scripts"
                | "gamedata"
                | "ui"
                | "save"
                | "store.dat"
                | "log.txt"
                | "mod.txt"
        )
    ) || lower.split('/').count() > 16
    {
        return Err(E::Value);
    }
    Ok(path)
}
fn resource(s: &str, prefix: &str) -> Result<(Field<33>, i32)> {
    let custom = s.strip_prefix(prefix);
    let name = custom.unwrap_or(s);
    if !vfs::valid_resource_name(name.as_bytes(), custom.is_some()) {
        return Err(E::Value);
    }
    Ok((Field::new(name), i32::from(custom.is_some())))
}
fn map(id: Name, line: u32) -> Map {
    Map {
        id,
        dir: Path::new(&format!("maps/map_{}", id.text())),
        title: Field::new(id.text()),
        line,
        ..Default::default()
    }
}

impl Model {
    fn top(&mut self, key: &str, s: &str, folder: &str) -> Result<()> {
        let h = &mut self.header;
        match key {
            "format" => match integer(s)? {
                1 => h.format = 1,
                2 => h.format = 2,
                _ => return Err(E::Value),
            },
            "id" => {
                h.id = mod_id(s)?;
                if s != folder {
                    return Err(E::IdMismatch);
                }
            }
            "title" => h.title = title(s)?,
            "version" => h.version = version(s, false)?,
            "author" => h.author = description(s)?,
            "description" => h.description = description(s)?,
            "game_build" => {
                h.game_build = integer(s)?;
                h.has_game_build = 1
            }
            "requires" => {
                for v in s.split(',') {
                    self.requires.push(dependency(trim(v))?)
                }
            }
            "load_after" | "conflicts" => {
                let list = if key == "load_after" {
                    &mut self.after
                } else {
                    &mut self.conflicts
                };
                for v in s.split(',') {
                    list.push(mod_id(trim(v))?)
                }
            }
            "scope" if matches!(s, "global" | "campaign") => h.scope = i32::from(s == "campaign"),
            "net" if matches!(s, "none" | "host_authority") => {
                h.net = i32::from(s == "host_authority")
            }
            "players" => {
                let n = integer(s)?;
                if !(2..=25).contains(&n) {
                    return Err(E::Value);
                }
                h.players = n as u32
            }
            "memory_mb" => {
                let n = integer(s)?;
                if !(1..=64).contains(&n) {
                    return Err(E::Value);
                }
                h.memory_mb = n as u32
            }
            "script" => h.script = file_path(s, "scripts/", ".luau")?,
            "script_required" if matches!(s, "0" | "1") => h.script_required = i32::from(s == "1"),
            "gamedata" => {
                for v in s.split(',') {
                    *h.gamedata.get_mut(h.gamedata_count).ok_or(E::Limit)? =
                        file_path(trim(v), "gamedata/", ".gd")?;
                    h.gamedata_count = h.gamedata_count.saturating_add(1)
                }
            }
            "saves_from" => {
                for v in s.split(',') {
                    *h.saves_from.get_mut(h.saves_from_count).ok_or(E::Limit)? =
                        version(trim(v), false)?;
                    h.saves_from_count = h.saves_from_count.saturating_add(1)
                }
            }
            _ => return Err(E::Value),
        }
        Ok(())
    }
    fn value(&mut self, kind: &str, key: &str, s: &str, folder: &str) -> Result<()> {
        match kind {
            "" => self.top(key, s, folder)?,
            "campaign" => {
                let (c, eps) = self.campaigns.last_mut().ok_or(E::Value)?;
                match key {
                    "title" => c.title = title(s)?,
                    "description" => c.description = description(s)?,
                    "endless" if matches!(s, "0" | "1") => c.endless = i32::from(s == "1"),
                    "endless" => return Err(E::Value),
                    _ => {
                        for v in s.split(',') {
                            eps.push(local(trim(v))?)
                        }
                    }
                }
            }
            "episode" => {
                let (ep, maps) = self.episodes.last_mut().ok_or(E::Value)?;
                if key == "title" {
                    ep.title = title(s)?
                } else {
                    let mut iter = words(s).peekable();
                    while let Some(id) = iter.next() {
                        if maps.len() == EPISODE_MAPS_MAX && id != "ending" {
                            return Err(E::Limit);
                        }
                        if id == "ending" && iter.peek().is_some() {
                            return Err(E::Value);
                        }
                        maps.push(local(id)?);
                    }
                    if maps.len() < 2 || !maps.last().is_some_and(|id| id.text() == "ending") {
                        return Err(E::Value);
                    }
                }
            }
            "map" => {
                let m = self.maps.last_mut().ok_or(E::Value)?;
                match key {
                    "dir" => {
                        m.dir = directory(s)?;
                        m.explicit_dir = 1
                    }
                    "bgm" => (m.bgm, m.custom_bgm) = resource(s, "@music/")?,
                    "sky" => {
                        let mut it = words(s);
                        (m.sky, m.custom_sky) = resource(it.next().ok_or(E::Value)?, "@sky/")?;
                        if let Some(v) = it.next() {
                            if v != "plane" || it.next().is_some() {
                                return Err(E::Value);
                            }
                            m.plane = 1
                        }
                    }
                    "sun" => {
                        let mut it = words(s);
                        for v in &mut m.sun {
                            *v = number(it.next().ok_or(E::Value)?)?
                        }
                        if it.next().is_some() {
                            return Err(E::Value);
                        }
                        m.has_sun = 1
                    }
                    _ => m.title = title(s)?,
                }
            }
            _ => (),
        }
        Ok(())
    }
    fn references(&mut self) -> Parsed<()> {
        let episodes: BTreeSet<_> = self.episodes.iter().map(|(ep, _)| ep.id).collect();
        let mut used = BTreeSet::new();
        let listed = self.campaigns.iter().flat_map(|(_, ids)| ids);
        for (id, &line) in listed.zip(&self.episode_lines) {
            let why = if !episodes.contains(id) {
                "has no [episode] section"
            } else if !used.insert(*id) {
                "is listed more than once"
            } else {
                continue;
            };
            return Err(Diagnostic::new(
                E::Reference,
                line,
                format!("episode {} {why}", id.text()),
            ));
        }
        let explicit = self.maps.len();
        let mut known: BTreeSet<_> = self.maps.iter().map(|m| m.id).collect();
        let mut mapped = BTreeSet::new();
        for ((ep, ids), &line) in self.episodes.iter().zip(&self.maps_lines) {
            if !used.contains(&ep.id) {
                return Err(Diagnostic::new(
                    E::Reference,
                    ep.line,
                    format!("no campaign lists episode {}", ep.id.text()),
                ));
            }
            for id in ids.iter().take_while(|id| id.text() != "ending") {
                if !mapped.insert(*id) {
                    return Err(Diagnostic::new(
                        E::Reference,
                        line,
                        format!(
                            "map {} is used twice; copy its folder under a second name",
                            id.text()
                        ),
                    ));
                }
                if known.insert(*id) {
                    if self.maps.len() >= 1024 {
                        return Err(Diagnostic::new(E::Limit, line, "too many maps"));
                    }
                    self.maps.push(map(*id, line));
                }
            }
        }
        let dirs: Vec<_> = self
            .maps
            .iter()
            .map(|m| m.dir.text().to_ascii_lowercase())
            .collect();
        if let Some((a, b)) = overlapping_dir(dirs.iter().map(String::as_str), explicit)
            .and_then(|(a, b)| self.maps.get(a).zip(self.maps.get(b)))
        {
            return Err(Diagnostic::new(
                E::Value,
                a.line,
                format!(
                    "maps {} and {} share the folder {}; copy it for the second map",
                    a.id.text(),
                    b.id.text(),
                    a.dir.text()
                ),
            ));
        }
        Ok(())
    }
}

pub(super) fn overlapping_dir<'a>(
    dirs: impl Iterator<Item = &'a str> + Clone,
    explicit: usize,
) -> Option<(usize, usize)> {
    let mut first = BTreeMap::new();
    let mut conflict = (explicit, 0);
    for (i, dir) in dirs.clone().enumerate() {
        let prior = *first.entry(dir).or_insert(i);
        if prior != i {
            conflict = conflict.min((prior, i));
        }
    }
    for (i, dir) in dirs.enumerate() {
        for (slash, _) in dir.match_indices('/') {
            if let Some(&parent) = dir.get(..slash).and_then(|p| first.get(p)) {
                conflict = conflict.min((parent.min(i), parent.max(i)));
            }
        }
    }
    (conflict.0 < explicit).then_some(conflict)
}

fn expected(kind: &str, key: &str) -> &'static str {
    match (kind, key) {
        ("", "format") => "1 or 2",
        ("", "id") => "2 to 32 of a-z, 0-9 and _, starting with a letter",
        (_, "title") => "1 to 48 plain characters without quotes or backslashes",
        ("", "version") => "three numbers such as 1.2.3",
        ("", "saves_from") => "versions such as 1.0.0 with commas between them",
        ("", "requires") => "mod ids such as core_lib, core_lib>=1.2 or core_lib=1.2.3",
        ("", "load_after" | "conflicts") => "mod ids with commas between them",
        ("", "scope") => "global or campaign",
        ("", "net") => "none or host_authority",
        ("", "players") => "2 to 25",
        ("", "memory_mb") => "1 to 64",
        ("", "script") => "a file such as scripts/main.luau",
        ("", "script_required") | ("campaign", "endless") => "0 or 1",
        ("", "gamedata") => "files such as gamedata/main.gd",
        ("", "game_build") => "a whole number",
        (_, "author" | "description") => "at most 512 bytes",
        ("campaign", "episode") => "episode ids with commas between them",
        ("episode", "maps") => "map ids, then the word ending",
        ("map", "dir") => "a folder of its own inside the mod, such as maps/map_first",
        ("map", "bgm") => "a music name, or @music/ and a name",
        ("map", "sky") => "a sky name, or @sky/ and a name, then plane if wanted",
        ("map", "sun") => "four numbers",
        _ => "1",
    }
}

fn missing(kind: &str, seen: &BTreeSet<&str>, line: u32) -> Parsed<()> {
    let required: &[&str] = match kind {
        "" => &["format", "id", "title", "version"],
        "campaign" => &["title", "episode"],
        "episode" => &["title", "maps"],
        _ => &[],
    };
    for &key in required {
        if !seen.contains(key) {
            return Err(Diagnostic::new(
                E::Required,
                line.max(1),
                format!("missing required key: {key}"),
            ));
        }
    }
    Ok(())
}

pub(super) fn parse(
    lines: &Lines<'_>,
    folder: &str,
    mut warn: impl FnMut(u32, &str),
) -> Parsed<Model> {
    if mod_id(folder).is_err() {
        return Err(Diagnostic::new(E::Value, 0, FOLDER_NAME));
    }
    let mut model = Model::default();
    model.header.players = 25;
    model.header.memory_mb = 32;
    let mut kind = "";
    let mut section_line = 0;
    let mut seen = BTreeSet::new();
    let mut sections = BTreeMap::<&str, BTreeSet<Name>>::new();
    let mut scope_explicit = false;
    for (line, s) in lines.iter() {
        if let Some(header) = s.strip_prefix('[') {
            missing(kind, &seen, section_line)?;
            let bad = || Diagnostic::new(E::Syntax, line, "invalid section header or id");
            let mut it = words(
                header
                    .strip_suffix(']')
                    .filter(|_| s.len() >= 3)
                    .ok_or_else(|| Diagnostic::new(E::Syntax, line, "invalid section header"))?,
            );
            kind = it.next().ok_or_else(bad)?;
            let id = it.next().ok_or_else(bad)?;
            if !key_valid(kind) || it.next().is_some() {
                return Err(bad());
            }
            seen.clear();
            section_line = line;
            if !matches!(kind, "campaign" | "episode" | "map") {
                warn(line, "unknown section kind ignored");
                continue;
            }
            let id = local(id).map_err(|_| bad())?;
            if !sections.entry(kind).or_default().insert(id) {
                return Err(Diagnostic::new(E::DupSection, line, "duplicate section id"));
            }
            match kind {
                "campaign" => {
                    if model.campaigns.len() >= CAMPAIGNS_MAX {
                        let why = format!("a mod has at most {CAMPAIGNS_MAX} campaigns");
                        return Err(Diagnostic::new(E::Limit, line, why));
                    }
                    model.campaigns.push((
                        Campaign {
                            id,
                            line,
                            ..Default::default()
                        },
                        Vec::new(),
                    ));
                    if !scope_explicit {
                        model.header.scope = 1
                    }
                }
                "episode" => {
                    if model.episodes.len() >= EPISODES_MAX {
                        let why = format!("a mod has at most {EPISODES_MAX} episodes");
                        return Err(Diagnostic::new(E::Limit, line, why));
                    }
                    model.episodes.push((
                        Episode {
                            id,
                            line,
                            ..Default::default()
                        },
                        Vec::new(),
                    ))
                }
                _ => {
                    if id.text() == "ending" {
                        return Err(Diagnostic::new(E::Value, line, "reserved map id"));
                    }
                    if model.maps.len() >= 1024 {
                        return Err(Diagnostic::new(E::Limit, line, "too many maps"));
                    }
                    model.maps.push(map(id, line))
                }
            }
            continue;
        }
        let (key, value) =
            pair(s).ok_or_else(|| Diagnostic::new(E::Syntax, line, "expected key = value"))?;
        let known = match kind {
            "" => matches!(
                key,
                "format"
                    | "id"
                    | "title"
                    | "version"
                    | "author"
                    | "description"
                    | "game_build"
                    | "requires"
                    | "load_after"
                    | "conflicts"
                    | "scope"
                    | "net"
                    | "players"
                    | "memory_mb"
                    | "script"
                    | "script_required"
                    | "gamedata"
                    | "saves_from"
            ),
            "campaign" => matches!(key, "title" | "description" | "episode" | "endless"),
            "episode" => matches!(key, "title" | "maps"),
            "map" => matches!(key, "dir" | "bgm" | "sky" | "sun" | "title"),
            _ => continue,
        };
        if !known {
            warn(line, "unknown key ignored");
            continue;
        }
        if !seen.insert(key)
            && !matches!(
                key,
                "requires" | "load_after" | "conflicts" | "gamedata" | "saves_from" | "episode"
            )
        {
            return Err(Diagnostic::new(E::DupKey, line, "repeated non-list key"));
        }
        scope_explicit |= kind.is_empty() && key == "scope";
        if let Err(e) = model.value(kind, key, value, folder) {
            let why = match e {
                E::Limit if key == "maps" => {
                    format!("an episode has at most {EPISODE_MAPS_MAX} levels before ending")
                }
                E::Limit => "limit exceeded".to_owned(),
                E::IdMismatch => format!("the folder must have the same name, {value}"),
                _ if kind.is_empty() && key == "format" && integer(value).is_ok_and(|n| n > 2) => {
                    "this mod needs a newer Nextural".to_owned()
                }
                _ => format!("bad value, expected {}", expected(kind, key)),
            };
            return Err(Diagnostic::new(e, line, format!("{key}: {why}")));
        }
        match (kind, key) {
            ("campaign", "episode") => {
                let listed = model.campaigns.iter().map(|(_, ids)| ids.len()).sum();
                model.episode_lines.resize(listed, line);
            }
            ("episode", "maps") => model.maps_lines.push(line),
            ("map", "dir") => {
                if let Some(m) = model.maps.last_mut() {
                    m.line = line
                }
            }
            _ => (),
        }
    }
    missing(kind, &seen, section_line)?;
    model.references()?;
    Ok(model)
}
