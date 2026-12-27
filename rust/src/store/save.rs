use super::{BLOCKS_MAX, mod_id};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

pub(super) const META_MAX: usize = 64 * 1024;

#[repr(C)]
pub(super) enum SaveKind {
    Slot,
    Thumbnail,
    Temp,
    Progress,
    Demo,
}

impl SaveKind {
    fn from_raw(n: i32) -> Option<Self> {
        match n {
            0 => Some(Self::Slot),
            1 => Some(Self::Thumbnail),
            2 => Some(Self::Temp),
            3 => Some(Self::Progress),
            4 => Some(Self::Demo),
            _ => None,
        }
    }
}

fn local(name: &str) -> bool {
    crate::vfs::valid_local_name(name.as_bytes())
        && crate::vfs::normalize(name.as_bytes(), 0).is_ok()
}

#[derive(Clone, Copy)]
pub(super) enum Context<'a> {
    Tainted,
    Campaign(&'a str, &'a str),
}

impl<'a> Context<'a> {
    pub(super) fn new(owner: Option<&'a str>, campaign: Option<&'a str>) -> Option<Self> {
        match (owner, campaign) {
            (None, None) => Some(Self::Tainted),
            (Some(m), Some(c)) if mod_id(m) && local(c) => Some(Self::Campaign(m, c)),
            _ => None,
        }
    }

    fn base(self) -> String {
        match self {
            Self::Tainted => "modsaves/_tainted".to_owned(),
            Self::Campaign(m, c) => format!("modsaves/{m}/{c}"),
        }
    }

    pub(super) fn sidecar(self, slot: i64, mst: bool) -> Option<String> {
        let slot = i32::try_from(slot).ok().filter(|s| *s >= 0)?;
        let ext = if mst { "mst" } else { "mod" };
        Some(format!("{}/slot{slot}.{ext}", self.base()))
    }

    pub(super) fn redirect(self, kind: i32, path: &[u8]) -> Option<String> {
        let normalized = crate::vfs::normalize(path, 0).ok()?;
        let path = str::from_utf8(normalized.as_bytes()).ok()?;
        let name = match SaveKind::from_raw(kind)? {
            SaveKind::Slot | SaveKind::Thumbnail => path.strip_prefix("save/")?,
            SaveKind::Demo => path.strip_prefix("demo/")?,
            SaveKind::Temp | SaveKind::Progress => match path.strip_prefix("save/") {
                Some(s) => s,
                None if !path.contains('/') => path,
                _ => return None,
            },
        };
        if name.split('/').any(loader_file) {
            return None;
        }
        let result = format!("{}/{name}", self.base());
        crate::vfs::normalize(result.as_bytes(), 0).ok()?;
        Some(result)
    }
}

fn loader_file(component: &str) -> bool {
    if matches!(component, "store.dat" | "store.dat.tmp" | "store.dat.bad") {
        return true;
    }
    component
        .strip_prefix("slot")
        .and_then(|s| s.split_once('.'))
        .is_some_and(|(slot, ext)| {
            !slot.is_empty()
                && slot.bytes().all(|c| c.is_ascii_digit())
                && matches!(
                    ext,
                    "mod" | "mst" | "gdb" | "mod.tmp" | "mst.tmp" | "gdb.tmp"
                )
        })
}

pub(super) fn store_path(id: &str, campaign: Option<&str>) -> Option<String> {
    if !mod_id(id) {
        return None;
    }
    match campaign {
        None | Some("_global") => Some(format!("modsaves/{id}/store.dat")),
        Some(c) if local(c) => Some(format!("modsaves/{id}/{c}/store.dat")),
        _ => None,
    }
}

fn hash(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

fn version(s: &str) -> bool {
    let mut parts = s.split('.');
    (0..3).all(|_| {
        parts.next().is_some_and(|p| {
            !p.is_empty()
                && p.len() <= 5
                && p.bytes().all(|c| c.is_ascii_digit())
                && p.parse::<u16>().is_ok()
        })
    }) && parts.next().is_none()
}

pub(super) fn metadata<'a>(
    ctx: Context<'_>,
    modset: &str,
    build: u32,
    floor: Option<&str>,
    mods: impl ExactSizeIterator<Item = Option<(&'a str, &'a str)>>,
) -> Option<String> {
    if !hash(modset) || !floor.is_none_or(hash) || mods.len() > BLOCKS_MAX {
        return None;
    }
    let campaign = match ctx {
        Context::Tainted => "none".to_owned(),
        Context::Campaign(m, c) => format!("{m}:{c}"),
    };
    let mut text =
        format!("format = 1\ncampaign = {campaign}\nmodset = {modset}\ngame_build = {build}\n");
    if let Some(floor) = floor {
        writeln!(text, "floor = {floor}").ok()?;
    }
    let mut ids = BTreeSet::new();
    for entry in mods {
        let (id, v) = entry?;
        if !mod_id(id) || !version(v) || !ids.insert(id) {
            return None;
        }
        writeln!(text, "mod = {id} {v}").ok()?;
    }
    (text.len() <= META_MAX).then_some(text)
}

struct Recorded<'a> {
    modset: &'a str,
    floor: &'a str,
    mods: BTreeMap<&'a str, &'a str>,
}

fn recorded(input: &[u8]) -> Option<Recorded<'_>> {
    if input.len() > META_MAX {
        return None;
    }
    let text = str::from_utf8(input.strip_prefix(b"\xef\xbb\xbf").unwrap_or(input)).ok()?;
    let mut fields = 0;
    let mut modset = "";
    let mut floor = "";
    let mut mods = BTreeMap::new();
    for (i, line) in text.split_inclusive('\n').enumerate() {
        let raw = line.strip_suffix('\n').unwrap_or(line);
        let line = if line.ends_with('\n') {
            raw.strip_suffix('\r').unwrap_or(raw)
        } else {
            raw
        };
        if i >= 2000 || line.len() > 1024 || line.chars().any(|c| c.is_control() && c != '\t') {
            return None;
        }
        let line = line.trim_matches([' ', '\t']);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (k, v) = line.split_once('=')?;
        let val = v.trim_matches([' ', '\t']);
        let bit = match k.trim_matches([' ', '\t']) {
            "format" if val == "1" => 1,
            "campaign" => {
                if val != "none" {
                    let (id, c) = val.split_once(':')?;
                    Context::new(Some(id), Some(c))?;
                }
                2
            }
            "modset" if hash(val) => {
                modset = val;
                4
            }
            "floor" if hash(val) => {
                floor = val;
                16
            }
            "game_build"
                if val.bytes().all(|c| c.is_ascii_digit()) && val.parse::<u32>().is_ok() =>
            {
                8
            }
            "mod" => {
                let (id, v) = val.split_once([' ', '\t'])?;
                let v = v.trim_matches([' ', '\t']);
                if mods.len() >= BLOCKS_MAX
                    || !mod_id(id)
                    || !version(v)
                    || mods.insert(id, v).is_some()
                {
                    return None;
                }
                continue;
            }
            _ => return None,
        };
        if fields & bit != 0 {
            return None;
        }
        fields |= bit;
    }
    (fields & 15 == 15).then_some(Recorded {
        modset,
        floor,
        mods,
    })
}

pub(super) fn matches_metadata(input: &[u8], expected: &str) -> Option<()> {
    (hash(expected) && recorded(input)?.modset == expected).then_some(())
}

pub(super) fn same_floor(input: &[u8], now: &str) -> bool {
    hash(now) && recorded(input).is_some_and(|r| r.floor == now)
}

pub(super) fn version_of<'a>(input: &'a [u8], id: &str) -> Option<&'a str> {
    recorded(input)?.mods.get(id).copied()
}

pub(super) fn difference(input: &[u8], now: &BTreeMap<&str, &str>) -> Option<String> {
    let saved = recorded(input)?.mods;
    if saved.is_empty() {
        return None;
    }
    let on = saved.iter().filter(|(id, v)| now.get(*id) != Some(*v));
    let off = now.keys().filter(|id| !saved.contains_key(*id));
    let mut text = String::new();
    for (head, list) in [
        ("needs ", on.map(|(id, v)| format!("{id} {v}")).collect()),
        ("made without ", off.map(ToString::to_string).collect()),
    ] {
        let list: Vec<String> = list;
        if !list.is_empty() {
            let gap = if text.is_empty() { "" } else { "; " };
            write!(text, "{gap}{head}{}", list.join(", ")).ok()?;
        }
    }
    Some(text)
}
