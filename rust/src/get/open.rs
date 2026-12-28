use super::list::{self, Rules};
use super::{Error, List, Mod, Release};
use ed25519_compact::{PublicKey, Signature};
use std::fmt::Write as _;

pub const OPEN_DOMAIN: &[u8; 21] = b"nextural open list 1\n";
pub const OPEN_LIST_MAX: usize = 524_288;
pub const OPEN_MODS_MAX: usize = 256;
pub const OPEN_ARCHIVE_MAX: usize = 33_554_432;
pub const OPEN_UNPACKED_MAX: u64 = 134_217_728;
pub const OPEN_FILE_MAX: u32 = 33_554_432;

const EARLY: i64 = 2 * 86_400;
const OWN_NAMES: [&str; 2] = ["nextural", "foehn"];
const RULES: Rules = Rules {
    magic: b"NXOPEN1\n",
    domain: OPEN_DOMAIN,
    size: OPEN_LIST_MAX,
    lines: 16_384,
    life: 15 * 86_400,
    mods: OPEN_MODS_MAX,
    releases: 1,
    archive: OPEN_ARCHIVE_MAX as u64,
    unpacked: OPEN_UNPACKED_MAX,
    open: true,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Open {
    pub list: List,
    pub keys: Vec<[u8; 32]>,
}

pub fn author_ok(name: &str) -> bool {
    (3..=24).contains(&name.len())
        && name.trim() == name
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b' ' | b'-' | b'_' | b'.'))
}

pub fn alike(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .map(|c| match c {
            '0' => 'o',
            '1' | 'i' => 'l',
            '3' => 'e',
            '4' => 'a',
            '5' => 's',
            '7' => 't',
            c => c,
        })
        .collect::<String>()
        .replace("rn", "m")
        .replace("vv", "w")
}

pub(super) fn owned(text: &str) -> bool {
    let text = alike(text);
    OWN_NAMES.contains(&text.as_str()) || text.contains(OWN_NAMES[0])
}

pub fn copies(owner: &List, of: &Mod) -> bool {
    let same = |ours: &str, theirs: &str| {
        let ours = alike(ours);
        !ours.is_empty() && ours == alike(theirs)
    };
    [&of.id, &of.title, &of.author]
        .into_iter()
        .any(|text| owned(text))
        || owner.mods.iter().any(|own| {
            same(&own.id, &of.id) || same(&own.title, &of.title) || same(&own.author, &of.author)
        })
}

pub fn statement(key: &[u8; 32], of: &Mod, release: &Release) -> String {
    let hex = |bytes: &[u8; 32]| list::text(bytes);
    let versions: Vec<_> = release.saves_from.iter().map(|v| v.to_string()).collect();
    let mut text = "nextural mod version 1\n".to_owned();
    for value in [
        hex(key),
        of.id.clone(),
        release.version.to_string(),
        release.nextural.to_string(),
        release.made.to_string(),
        release.size.to_string(),
        release.unpacked.to_string(),
        release.files.to_string(),
        hex(&release.sha256),
        hex(&release.tree),
        hex(&release.manifest),
        versions.join(","),
        release.requires.join(","),
        of.title.clone(),
        of.about.clone(),
    ] {
        let _ = writeln!(text, "{value}");
    }
    text
}

pub fn vouched(of: &Mod) -> bool {
    of.key.is_some_and(|key| {
        !of.releases.is_empty()
            && of.releases.iter().all(|release| {
                release.sign.is_some_and(|sign| {
                    PublicKey::new(key)
                        .verify(statement(&key, of, release), &Signature::new(sign))
                        .is_ok()
                })
            })
    })
}

pub fn open_keys(owner: &List, now: i64) -> Vec<[u8; 32]> {
    let good = |site: &&super::SiteKey| now < site.until && now < owner.until;
    let good = owner.open.iter().filter(good);
    good.map(|site| site.key).collect()
}

pub fn read_open(data: &[u8], keys: &[[u8; 32]]) -> Result<Open, Error> {
    let (body, keys) = list::signed(data, keys, &RULES).ok_or(Error::NotSigned)?;
    let list = list::read(body, &RULES).ok_or(Error::Damaged)?;
    Ok(Open { list, keys })
}

pub fn check_open(
    data: &[u8],
    owner: &List,
    now: i64,
    seen: &[([u8; 32], u32)],
) -> Result<Open, Error> {
    let mut open = read_open(data, &open_keys(owner, now))?;
    let list = &mut open.list;
    if now < list.made.saturating_sub(EARLY) {
        return Err(Error::Early);
    }
    if now >= list.until {
        return Err(Error::Stale);
    }
    let old = |(key, serial): &([u8; 32], u32)| open.keys.contains(key) && *serial > list.serial;
    if seen.iter().any(old) {
        return Err(Error::OldList);
    }
    if !list.mods.iter().all(vouched) {
        return Err(Error::NotSigned);
    }
    list.mods.retain(|of| !copies(owner, of));
    Ok(open)
}
