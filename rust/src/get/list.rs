use super::{
    ARCHIVE_MAX, Build, DOMAIN, Error, FILES_MAX, LIST_MAX, List, MODS_MAX, Mod, News, Nextural,
    OPEN_KEYS_MAX, OPEN_LIFE_MAX, PROGRAM_MAX, Packed, RELEASES_MAX, Release, SiteKey,
    UNPACKED_MAX, author_ok,
};
use crate::crypto::sha256;
use crate::mods::{self, Lines, manifest};
use ed25519_compact::{PublicKey, Signature};
use std::collections::BTreeSet;
use std::fmt::{Display, Write as _};

const TIME_MAX: u64 = 253_402_300_799;
const VALUES_MAX: usize = 16;
const RULES: Rules = Rules {
    magic: b"NXLIST1\n",
    domain: DOMAIN,
    size: LIST_MAX,
    lines: mods::LINES,
    life: 400 * 86_400,
    mods: MODS_MAX,
    releases: RELEASES_MAX,
    archive: ARCHIVE_MAX as u64,
    unpacked: UNPACKED_MAX,
    open: false,
};

pub(super) struct Rules {
    pub magic: &'static [u8],
    pub domain: &'static [u8],
    pub size: usize,
    pub lines: usize,
    pub life: i64,
    pub mods: usize,
    pub releases: usize,
    pub archive: u64,
    pub unpacked: u64,
    pub open: bool,
}

pub fn key_id(key: &[u8; 32]) -> [u8; 8] {
    let hash = sha256(key);
    hash.first_chunk().copied().unwrap_or_default()
}

pub(super) fn text(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

pub(super) fn unhex<const N: usize>(text: &[u8]) -> Option<[u8; N]> {
    let digit = |c: u8| match c {
        b'0'..=b'9' => c.checked_sub(b'0'),
        b'a'..=b'f' => c.checked_sub(b'a').and_then(|n| n.checked_add(10)),
        _ => None,
    };
    let mut out = [0; N];
    if text.len() != N.checked_mul(2)? {
        return None;
    }
    for (byte, pair) in out.iter_mut().zip(text.as_chunks::<2>().0) {
        *byte = digit(pair[0])? << 4 | digit(pair[1])?;
    }
    Some(out)
}

fn sign_line(data: &[u8]) -> Option<([u8; 8], Signature, &[u8])> {
    let data = data.strip_prefix(b"sign = ")?;
    let (id, data) = data.split_at_checked(16)?;
    let data = data.strip_prefix(b" ")?;
    let (signature, data) = data.split_at_checked(128)?;
    let data = data.strip_prefix(b"\n")?;
    Some((unhex(id)?, Signature::new(unhex(signature)?), data))
}

pub(super) fn signed<'a>(
    data: &'a [u8],
    keys: &[[u8; 32]],
    rules: &Rules,
) -> Option<(&'a [u8], Vec<[u8; 32]>)> {
    if data.len() > rules.size {
        return None;
    }
    let mut rest = data.strip_prefix(rules.magic)?;
    let mut lines = Vec::new();
    let body = loop {
        if let Some(body) = rest.strip_prefix(b"\n") {
            break body;
        }
        let (id, signature, next) = sign_line(rest)?;
        if lines.len() == 2 {
            return None;
        }
        lines.push((id, signature));
        rest = next;
    };
    let mut known = Vec::new();
    for (id, signature) in &lines {
        for key in keys.iter().filter(|key| key_id(key) == *id) {
            let mut state = PublicKey::new(*key).verify_incremental(signature).ok()?;
            state.absorb(rules.domain);
            state.absorb(body);
            state.verify().ok()?;
            known.push(*key);
        }
    }
    (!known.is_empty()).then_some((body, known))
}

fn number(text: &str, max: u64) -> Option<u64> {
    let digits = !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit());
    digits
        .then(|| text.parse().ok())
        .flatten()
        .filter(|n| *n <= max)
}

fn time(text: &str) -> Option<i64> {
    number(text, TIME_MAX)?.try_into().ok()
}

fn count(text: &str, max: u64) -> Option<u32> {
    number(text, max).filter(|n| *n > 0)?.try_into().ok()
}

fn packed(text: &str) -> Option<Packed> {
    let (size, sum) = text.split_once(' ')?;
    Some(Packed {
        size: count(size, PROGRAM_MAX as u64)?,
        sha256: unhex(sum.as_bytes())?,
    })
}

fn append<T>(list: &mut Vec<T>, text: &str, read: impl Fn(&str) -> Option<T>) -> Option<()> {
    for value in text.split(',').map(mods::trim) {
        if list.len() == VALUES_MAX {
            return None;
        }
        list.push(read(value)?);
    }
    Some(())
}

#[derive(Clone, Copy, PartialEq)]
enum Place {
    Top,
    Nextural,
    Beta,
    Open,
    Mod,
    Release,
    BetaRelease,
    Other,
}

type Keys = &'static [&'static str];

impl Place {
    fn required(self, open: bool) -> Keys {
        match (self, open) {
            (Place::Top, _) => &["format", "serial", "made", "until"],
            (Place::Nextural | Place::Beta, _) => &["loader", "foehn"],
            (Place::Open, _) => &["until"],
            (Place::Mod, false) => &["title"],
            (Place::Mod, true) => &["title", "author", "key"],
            (Place::Release | Place::BetaRelease, false) => &[
                "version", "nextural", "made", "size", "unpacked", "files", "sha256", "tree",
                "manifest",
            ],
            (Place::Release, true) => &[
                "version", "nextural", "made", "size", "unpacked", "files", "sha256", "tree",
                "manifest", "sign",
            ],
            (Place::Other, _) | (Place::BetaRelease, true) => &[],
        }
    }
    fn optional(self, open: bool) -> Keys {
        match (self, open) {
            (Place::Top, true) => &["log"],
            (Place::Nextural | Place::Beta, _) => &["news"],
            (Place::Mod, false) => &["author", "about"],
            (Place::Mod, true) => &["about"],
            (Place::Release | Place::BetaRelease, false) => &["saves_from", "requires", "page"],
            (Place::Release, true) => &["saves_from", "requires"],
            _ => &[],
        }
    }
}

struct Draft<'a> {
    rules: &'a Rules,
    list: List,
    place: Place,
    seen: BTreeSet<String>,
}

impl Draft<'_> {
    fn close(&mut self) -> Option<()> {
        let whole = self
            .place
            .required(self.rules.open)
            .iter()
            .all(|key| self.seen.contains(*key));
        self.seen.clear();
        if matches!(self.place, Place::Release | Place::BetaRelease)
            && let [.., newer, older] = self.list.mods.last()?.releases.as_slice()
            && newer.version <= older.version
        {
            return None;
        }
        whole.then_some(())
    }

    fn section(&mut self, header: &str) -> Option<()> {
        self.close()?;
        let mut words = mods::words(header.strip_suffix(']')?);
        let (kind, id) = (words.next()?, words.next()?);
        if !mods::key_valid(kind) || words.next().is_some() {
            return None;
        }
        let list = &mut self.list.mods;
        self.place = match kind {
            "nextural" | "beta" | "open" | "beta_release" if self.rules.open => return None,
            "open" => {
                let (key, sites) = (unhex(id.as_bytes())?, &mut self.list.open);
                if sites.len() == OPEN_KEYS_MAX || sites.iter().any(|site| site.key == key) {
                    return None;
                }
                sites.push(SiteKey { key, until: 0 });
                Place::Open
            }
            "nextural" | "beta" => {
                let version: Build = id.parse().ok()?;
                let (own, place) = match kind {
                    "beta" => (&mut self.list.beta, Place::Beta),
                    _ => (&mut self.list.nextural, Place::Nextural),
                };
                if (version.beta > 0) != (place == Place::Beta)
                    || version == Default::default()
                    || own.is_some()
                {
                    return None;
                }
                *own = Some(Nextural {
                    version,
                    ..Default::default()
                });
                place
            }
            "mod" => {
                mods::mod_id(id).ok()?;
                if list.len() == self.rules.mods
                    || list.iter().any(|m| m.id == id)
                    || list.last().is_some_and(|m| m.releases.is_empty())
                {
                    return None;
                }
                list.push(Mod {
                    id: id.to_owned(),
                    title: String::new(),
                    author: String::new(),
                    about: String::new(),
                    key: None,
                    releases: Vec::new(),
                });
                Place::Mod
            }
            "release" | "beta_release" => {
                let of = list.last_mut().filter(|m| m.id == id)?;
                if of.releases.len() == self.rules.releases {
                    return None;
                }
                of.releases.push(Release {
                    version: Default::default(),
                    nextural: Default::default(),
                    made: 0,
                    size: 0,
                    unpacked: 0,
                    files: 0,
                    sha256: [0; 32],
                    tree: [0; 32],
                    manifest: [0; 32],
                    saves_from: Vec::new(),
                    requires: Vec::new(),
                    page: None,
                    sign: None,
                });
                if kind == "beta_release" {
                    Place::BetaRelease
                } else {
                    Place::Release
                }
            }
            _ => Place::Other,
        };
        Some(())
    }

    fn value(&mut self, key: &str, value: &str) -> Option<()> {
        let many = matches!(key, "saves_from" | "requires");
        let open = self.rules.open;
        if !self.place.required(open).contains(&key) && !self.place.optional(open).contains(&key) {
            return Some(());
        }
        if !self.seen.insert(key.to_owned()) && !many {
            return None;
        }
        let version = |text: &str| manifest::version(text, false).ok();
        match self.place {
            Place::Top => match key {
                "format" => {
                    number(value, 1).filter(|n| *n == 1)?;
                }
                "serial" => self.list.serial = count(value, u32::MAX.into())?,
                "made" => self.list.made = time(value)?,
                "until" => self.list.until = time(value)?,
                _ => {
                    self.list.log = value.split_once(' ').and_then(|(lines, sum)| {
                        count(lines, u32::MAX.into()).zip(unhex(sum.as_bytes()))
                    });
                }
            },
            Place::Open => {
                let last = self.list.made.checked_add(OPEN_LIFE_MAX)?;
                self.list.open.last_mut()?.until = time(value).filter(|until| *until <= last)?;
            }
            Place::Nextural | Place::Beta => {
                let own = match self.place {
                    Place::Beta => &mut self.list.beta,
                    _ => &mut self.list.nextural,
                };
                let of = own.as_mut()?;
                match key {
                    "loader" => of.loader = packed(value)?,
                    "foehn" => of.foehn = packed(value)?,
                    _ => of.news = News::new(value)?,
                }
            }
            Place::Mod => {
                let of = self.list.mods.last_mut()?;
                match key {
                    "title" => {
                        of.title = manifest::title(value).ok()?.text().to_owned();
                    }
                    "author" if open => {
                        of.author = Some(value).filter(|name| author_ok(name))?.to_owned();
                    }
                    "key" => of.key = Some(unhex(value.as_bytes())?),
                    "author" => of.author = manifest::description(value).ok()?.text().to_owned(),
                    _ => of.about = manifest::description(value).ok()?.text().to_owned(),
                }
            }
            Place::Release | Place::BetaRelease => {
                let of = self.list.mods.last_mut()?.releases.last_mut()?;
                match key {
                    "version" => of.version = version(value)?,
                    "nextural" if self.place == Place::BetaRelease => {
                        of.nextural = value.parse::<Build>().ok().filter(|v| v.beta != 0)?;
                    }
                    "nextural" => of.nextural.version = version(value)?,
                    "made" => of.made = time(value)?,
                    "size" => of.size = count(value, self.rules.archive)?,
                    "unpacked" => of.unpacked = count(value, self.rules.unpacked)?,
                    "files" => of.files = count(value, FILES_MAX as u64)?,
                    "sha256" => of.sha256 = unhex(value.as_bytes())?,
                    "tree" => of.tree = unhex(value.as_bytes())?,
                    "manifest" => of.manifest = unhex(value.as_bytes())?,
                    "page" => of.page = Some(unhex(value.as_bytes())?),
                    "sign" => of.sign = Some(unhex(value.as_bytes())?),
                    "saves_from" => append(&mut of.saves_from, value, version)?,
                    _ => append(&mut of.requires, value, |text| {
                        manifest::dependency(text).ok().map(|_| text.to_owned())
                    })?,
                }
            }
            Place::Other => {}
        }
        Some(())
    }
}

pub(super) fn read(body: &[u8], rules: &Rules) -> Option<List> {
    if body.contains(&b'\r') || body.starts_with(b"\xef\xbb\xbf") {
        return None;
    }
    let lines = Lines::up_to(body, rules.lines).ok()?;
    let mut draft = Draft {
        rules,
        list: List::default(),
        place: Place::Top,
        seen: BTreeSet::new(),
    };
    for (_, line) in lines.iter() {
        if let Some(header) = line.strip_prefix('[') {
            draft.section(header)?;
        } else {
            let (key, value) = mods::pair(line)?;
            draft.value(key, value)?;
        }
    }
    draft.close()?;
    let list = draft.list;
    let life = list.until.checked_sub(list.made)?;
    let whole = list
        .mods
        .iter()
        .all(|m| m.releases.iter().any(|r| r.nextural.beta == 0))
        && list
            .beta
            .is_none_or(|beta| list.nextural.is_none_or(|own| own.version < beta.version));
    (whole && (1..=rules.life).contains(&life)).then_some(list)
}

pub fn read_list(data: &[u8], keys: &[[u8; 32]]) -> Result<List, Error> {
    let (body, _) = signed(data, keys, &RULES).ok_or(Error::NotSigned)?;
    read(body, &RULES).ok_or(Error::Damaged)
}

pub fn body(list: &List) -> String {
    let mut body = String::new();
    let mut line = |key: &str, value: &dyn Display| {
        let _ = writeln!(body, "{key} = {value}");
    };
    line("format", &1);
    line("serial", &list.serial);
    line("made", &list.made);
    line("until", &list.until);
    if let Some((lines, sum)) = &list.log {
        line("log", &format!("{lines} {}", text(sum)));
    }
    for site in &list.open {
        line(&format!("\n[open {}]\nuntil", text(&site.key)), &site.until);
    }
    for (kind, own) in [("nextural", &list.nextural), ("beta", &list.beta)] {
        let Some(own) = own else { continue };
        let packed = |of: &Packed| format!("{} {}", of.size, text(&of.sha256));
        line(
            &format!("\n[{kind} {}]\nloader", own.version),
            &packed(&own.loader),
        );
        line("foehn", &packed(&own.foehn));
        if !own.news.text().is_empty() {
            line("news", &own.news.text());
        }
    }
    for of in &list.mods {
        line(&format!("\n[mod {}]\ntitle", of.id), &of.title);
        for (key, value) in [("author", &of.author), ("about", &of.about)] {
            if !value.is_empty() {
                line(key, value);
            }
        }
        if let Some(key) = &of.key {
            line("key", &text(key));
        }
        for r in &of.releases {
            let section = if r.nextural.beta == 0 {
                "release"
            } else {
                "beta_release"
            };
            line(&format!("\n[{section} {}]\nversion", of.id), &r.version);
            line("nextural", &r.nextural);
            line("made", &r.made);
            line("size", &r.size);
            line("unpacked", &r.unpacked);
            line("files", &r.files);
            line("sha256", &text(&r.sha256));
            line("tree", &text(&r.tree));
            line("manifest", &text(&r.manifest));
            for version in &r.saves_from {
                line("saves_from", version);
            }
            for need in &r.requires {
                line("requires", need);
            }
            if let Some(page) = &r.page {
                line("page", &text(page));
            }
            if let Some(sign) = &r.sign {
                line("sign", &text(sign));
            }
        }
    }
    body
}
