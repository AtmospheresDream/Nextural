use super::{abi::*, *};
use crate::crypto::{Sha256, ct_equal, hex, sha256};

pub(super) fn rank(r: &Record) -> (bool, Id) {
    (r.requested == 0, r.folder)
}

pub(super) struct IndexedFile<'a> {
    pub path: &'a CStr,
    pub size: u64,
}

fn folded_cmp(a: &CStr, b: &CStr) -> std::cmp::Ordering {
    a.to_bytes()
        .iter()
        .map(u8::to_ascii_lowercase)
        .cmp(b.to_bytes().iter().map(u8::to_ascii_lowercase))
}

pub(super) enum HashError {
    Invalid(E),
    File(E, String),
}

pub(super) fn hash_mod<B: AsRef<[u8]>>(
    stream: &mut Sha256,
    r: &Record,
    mut files: Vec<IndexedFile<'_>>,
    mut read: impl FnMut(&CStr, u64) -> std::result::Result<B, (E, String)>,
) -> std::result::Result<[u8; 4], HashError> {
    let mut own = Sha256::new();
    files.sort_unstable_by(|a, b| folded_cmp(a.path, b.path));
    let version = r.manifest.version.to_string();
    let mut hash_file = |path: &CStr, size: u64, manifest: bool| {
        let name = path.to_str().map_err(|_| HashError::Invalid(E::Value))?;
        let data = read(path, size)
            .map_err(|(e, why)| HashError::File(e, format!("cannot hash {name}: {why}")))?;
        let digest = sha256(data.as_ref());
        if manifest && !ct_equal(&digest, &r.manifest_hash) {
            return Err(HashError::File(
                E::Io,
                "cannot hash mod.txt: changed since discovery".into(),
            ));
        }
        let norm = normalized(name, true, false).map_err(HashError::Invalid)?;
        let sum = hex(&digest);
        for part in [
            r.folder.bytes(),
            b"\0",
            version.as_bytes(),
            b"\0",
            norm.bytes(),
            b"\0",
            &sum,
            b"\n",
        ] {
            stream.update(part);
            own.update(part)
        }
        Ok(())
    };
    let mut pending = true;
    let mut previous = None;
    for file in files {
        if previous.is_some_and(|p| folded_cmp(p, file.path).is_eq()) {
            return Err(HashError::Invalid(E::Value));
        }
        if pending && folded_cmp(file.path, c"mod.txt").is_gt() {
            hash_file(c"mod.txt", r.manifest_size as u64, true)?;
            pending = false
        }
        hash_file(file.path, file.size, false)?;
        previous = Some(file.path)
    }
    if pending {
        hash_file(c"mod.txt", r.manifest_size as u64, true)?
    }
    let [a, b, c, d, ..] = own.finish();
    Ok([a, b, c, d])
}

pub(super) fn match_files(m: &mut Manifest, actual: &str) -> u32 {
    let mut found = 0;
    if m.script.text().eq_ignore_ascii_case(actual) {
        m.script = Path::new(actual);
        found |= 1
    }
    for (i, p) in m.gamedata.iter_mut().take(m.gamedata_count).enumerate() {
        if p.text().eq_ignore_ascii_case(actual) {
            *p = Path::new(actual);
            found |= 2 << i
        }
    }
    found
}
pub(super) fn missing_file(m: &Manifest, found: u32) -> Option<&Path> {
    if !m.script.bytes().is_empty() && found & 1 == 0 {
        return Some(&m.script);
    }
    m.gamedata
        .iter()
        .take(m.gamedata_count)
        .enumerate()
        .find_map(|(i, p)| (found & (2 << i) == 0).then_some(p))
}

pub(super) fn hash_set<'a, B: AsRef<[u8]>>(
    mods: &mut [Record],
    count: usize,
    mut entry: impl FnMut(usize) -> Result<(i32, IndexedFile<'a>)>,
    mut read: impl FnMut(&Record, &CStr, u64) -> std::result::Result<B, (E, String)>,
    mut issue: impl FnMut(&mut Record, E, &str),
) -> Result<[u8; 64]> {
    let mut stream = Sha256::new();
    let mut blamed = false;
    if mods.iter().any(|m| (m.enabled != 0) != (m.slot >= 0)) {
        return Err(E::Value);
    }
    if mods.len() > MOD_MAX || count > mods.len().saturating_mul(10_000) {
        return Err(E::Limit);
    }
    let mut bucket = [None; MOD_MAX];
    let mut by_slot: Vec<Vec<IndexedFile<'_>>> = Vec::new();
    for m in mods.iter().filter(|m| m.enabled != 0) {
        let slot = usize::try_from(m.slot).map_err(|_| E::Value)?;
        let owner = bucket.get_mut(slot).ok_or(E::Value)?;
        if owner.replace(by_slot.len()).is_some() {
            return Err(E::Value);
        }
        by_slot.try_reserve(1).map_err(|_| E::Memory)?;
        by_slot.push(Vec::new());
    }
    for i in 0..count {
        let (slot, file) = entry(i)?;
        let slot = usize::try_from(slot).map_err(|_| E::Value)?;
        let Some(b) = *bucket.get(slot).ok_or(E::Value)? else {
            continue;
        };
        let files = by_slot.get_mut(b).ok_or(E::Value)?;
        if files.len() >= 10_000 {
            return Err(E::Limit);
        }
        files.try_reserve(1).map_err(|_| E::Memory)?;
        files.push(file);
    }
    for m in mods {
        if m.enabled == 0 {
            continue;
        }
        let b = usize::try_from(m.slot)
            .ok()
            .and_then(|slot| bucket.get(slot).copied().flatten())
            .ok_or(E::Value)?;
        let files = std::mem::take(by_slot.get_mut(b).ok_or(E::Value)?);
        match hash_mod(&mut stream, m, files, |p, n| read(m, p, n)) {
            Err(HashError::Invalid(e)) => return Err(e),
            Err(HashError::File(E::Memory, _)) => return Err(E::Memory),
            Err(HashError::File(e, why)) => {
                issue(m, e, &why);
                blamed = true
            }
            Ok(mark) => m.mark = mark,
        }
    }
    if blamed {
        return Err(E::Io);
    }
    Ok(hex(&stream.finish()))
}
