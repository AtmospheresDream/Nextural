use nxparse::crypto::{Sha256, hex, sha256};
use nxparse::get::{self, FILE_MAX, crc32};
use nxparse::mods::{self, Summary};
use nxparse::{content, vfs};
use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::panic::resume_unwind;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

const PAPERS: [&str; 6] = [
    "readme.md",
    "readme.txt",
    "license.md",
    "license.txt",
    "credits.md",
    "credits.txt",
];
const OURS: [&str; 3] = ["mods", "modsget", "modsaves"];
const SMALL: usize = 37;
const HANDS: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wrong {
    pub file: Option<String>,
    pub why: String,
}

impl Wrong {
    fn all(why: impl fmt::Display) -> Self {
        Self {
            file: None,
            why: shown(&why.to_string()),
        }
    }

    fn of(file: &str, why: impl fmt::Display) -> Self {
        Self {
            file: Some(shown(file)),
            why: shown(&why.to_string()),
        }
    }
}

impl fmt::Display for Wrong {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.file {
            Some(file) => write!(f, "{file}: {}", self.why),
            None => f.write_str(&self.why),
        }
    }
}

pub struct File {
    pub name: String,
    pub data: Vec<u8>,
}

pub struct Mod {
    pub files: Vec<File>,
    pub summary: Summary,
    pub left_out: Vec<String>,
    pub warnings: Vec<String>,
}

pub struct Packed {
    pub archive: Vec<u8>,
    pub manifest: Vec<u8>,
    pub unpacked: u32,
    pub files: u32,
    pub tree: [u8; 32],
}

pub fn shown(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '"' | '\'' | '\\' => c.into(),
            _ => c.escape_debug().to_string(),
        })
        .collect()
}

pub fn turns(c: char) -> bool {
    matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

fn walk(
    root: &Path,
    skip: &dyn Fn(&str) -> bool,
    visit: &mut dyn FnMut(String, u64) -> Result<(), Wrong>,
) -> Result<(), Wrong> {
    let mut open = vec![String::new()];
    while let Some(folder) = open.pop() {
        let place = root.join(&folder);
        let say = |e: std::io::Error| Wrong::all(format!("{}: {e}", place.display()));
        for entry in fs::read_dir(&place).map_err(say)? {
            let entry = entry.map_err(say)?;
            let name = entry
                .file_name()
                .into_string()
                .map_err(|n| Wrong::all(format!("{n:?}: the name is not plain text")))?;
            let name = if folder.is_empty() {
                name
            } else {
                format!("{folder}/{name}")
            };
            if skip(&name) {
                continue;
            }
            let about = entry.metadata().map_err(|e| Wrong::of(&name, e))?;
            if about.is_dir() {
                open.push(name);
            } else if about.is_file() {
                visit(name, about.len())?;
            } else {
                return Err(Wrong::of(
                    &name,
                    "a link or a special file, only plain files can be in a mod",
                ));
            }
        }
    }
    Ok(())
}

fn refusal(id: &str, name: &str) -> Option<String> {
    let low = name.to_ascii_lowercase();
    if PAPERS.contains(&low.as_str()) {
        return None;
    }
    match vfs::mod_file(id, name) {
        Ok(path) if path == low => None,
        Ok(_) => Some("a backslash or an empty folder name".into()),
        Err(why) => Some(why.into()),
    }
}

fn accept(file: &File, files: &[File]) -> Result<Vec<String>, String> {
    let low = file.name.to_ascii_lowercase();
    if PAPERS.contains(&low.as_str()) {
        let text = std::str::from_utf8(&file.data).is_ok_and(|t| !t.contains('\0'));
        return if text {
            Ok(Vec::new())
        } else {
            Err("not a text saved as UTF-8".into())
        };
    }
    let beside = low
        .rsplit_once('/')
        .map(|(folder, _)| format!("{folder}/moverdata.mdv4"));
    let movers = files
        .iter()
        .find(|f| beside.as_deref() == Some(&f.name.to_ascii_lowercase()));
    let movers = movers.map_or(&[][..], |f| &f.data);
    let dropped = content::accept(&low, &file.data, movers)?;
    Ok(dropped
        .into_iter()
        .map(|(line, why)| format!("{}:{line}: the game leaves this line out: {why}", file.name))
        .collect())
}

pub fn read(folder: &Path) -> Result<Mod, Vec<Wrong>> {
    let id = folder
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    if !vfs::mod_id_ok(id) {
        return Err(vec![Wrong::all(format!(
            "{}: the folder has to carry the id of the mod",
            folder.display()
        ))]);
    }
    let (mut files, mut left_out, mut total) = (Vec::new(), Vec::new(), 0);
    walk(folder, &|_| false, &mut |name, size| {
        let low = name.to_ascii_lowercase();
        if matches!(low.as_str(), "log.txt" | "store.dat") || low.starts_with("save/") {
            left_out.push(name);
            return Ok(());
        }
        total += size;
        if files.len() == get::FILES_MAX || size > FILE_MAX.into() || total > get::UNPACKED_MAX {
            return Err(Wrong::of(&name, too_much()));
        }
        let data = fs::read(folder.join(&name)).map_err(|e| Wrong::of(&name, e))?;
        files.push(File { name, data });
        Ok(())
    })
    .map_err(|wrong| vec![wrong])?;
    files.sort_by_key(|f| f.name.to_ascii_lowercase());
    left_out.sort();
    let mut wrong = Vec::new();
    let mut warnings = Vec::new();
    for (one, two) in files.iter().zip(files.iter().skip(1)) {
        if one.name.eq_ignore_ascii_case(&two.name) {
            wrong.push(Wrong::all(format!(
                "{} and {}: one name for Windows",
                one.name, two.name
            )));
        }
    }
    for file in &files {
        match refusal(id, &file.name).map_or_else(|| accept(file, &files), Err) {
            Ok(lines) => warnings.extend(lines),
            Err(why) => wrong.push(Wrong::of(&file.name, why)),
        }
    }
    let Some(manifest) = files.iter().find(|f| f.name == "mod.txt") else {
        wrong.push(Wrong::all("mod.txt is missing"));
        return Err(wrong);
    };
    if String::from_utf8_lossy(&manifest.data).contains(turns) {
        wrong.push(Wrong::of(
            "mod.txt",
            "a hidden character in it turns the direction of the text",
        ));
    }
    match mods::summary(id, &manifest.data) {
        Ok(summary) if wrong.is_empty() => Ok(Mod {
            files,
            summary,
            left_out,
            warnings,
        }),
        Ok(_) => Err(wrong),
        Err(why) => {
            wrong.push(Wrong::all(why));
            Err(wrong)
        }
    }
}

pub fn too_much() -> String {
    format!(
        "too much, a mod holds {} files, {FILE_MAX} bytes in one file and {} bytes in all",
        get::FILES_MAX,
        get::UNPACKED_MAX
    )
}

pub fn game(folder: &Path, files: &[File]) -> Result<usize, Vec<Wrong>> {
    let sizes: HashSet<_> = files.iter().map(|f| f.data.len() as u64).collect();
    let (mut known, mut count) = (HashSet::new(), 0);
    let mut archives = 0;
    let skip = |name: &str| OURS.iter().any(|o| name.eq_ignore_ascii_case(o));
    walk(folder, &skip, &mut |name, size| {
        let place = folder.join(&name);
        count += 1;
        if !name.contains('/') && name.starts_with("data") && name.ends_with(".dat") {
            let archive = nxmap::Archive::open(&place).map_err(Wrong::all)?;
            archives += 1;
            for row in archive.sums() {
                count += 1;
                known.insert(row);
            }
        } else if sizes.contains(&size) {
            let data = fs::read(&place).map_err(|e| Wrong::of(&name, e))?;
            known.insert((size, crc32(&data)));
        }
        Ok(())
    })
    .map_err(|wrong| {
        let why = "The files of the game cannot be read, so nothing can be compared with them";
        vec![Wrong::all(format!("{why}: {wrong}"))]
    })?;
    if archives == 0 {
        return Err(vec![Wrong::all(format!(
            "{}: this is not the folder of the game, it has no data*.dat",
            folder.display()
        ))]);
    }
    let taken: Vec<_> = files
        .iter()
        .filter(|f| f.data.len() >= SMALL && known.contains(&(f.data.len() as u64, crc32(&f.data))))
        .map(|f| {
            Wrong::of(
                &f.name,
                "this is a file of the game, it must not be in a mod",
            )
        })
        .collect();
    if taken.is_empty() {
        Ok(count)
    } else {
        Err(taken)
    }
}

fn number(out: &mut Vec<u8>, bytes: usize, values: &[u32]) {
    for value in values {
        out.extend(value.to_le_bytes().iter().take(bytes));
    }
}

fn small(n: usize) -> Result<u32, String> {
    u32::try_from(n).map_err(|_| "the mod is too large".into())
}

pub fn zip(
    id: &str,
    files: &[File],
    deflate: impl Fn(&[u8]) -> Vec<u8> + Sync,
) -> Result<Vec<u8>, String> {
    let (mut out, mut directory) = (Vec::new(), Vec::new());
    for (File { name, data }, tight) in files.iter().zip(each(files, |f| deflate(&f.data))) {
        let (method, body) = if tight.len() < data.len() {
            (8, &tight)
        } else {
            (0, data)
        };
        let label = format!("{id}/{name}");
        let at = small(out.len())?;
        let mut shared = Vec::new();
        number(&mut shared, 2, &[20, 0, method, 0, 0x21]);
        number(
            &mut shared,
            4,
            &[crc32(data), small(body.len())?, small(data.len())?],
        );
        number(&mut shared, 2, &[small(label.len())?, 0]);
        number(&mut out, 4, &[0x0403_4b50]);
        out.extend_from_slice(&shared);
        out.extend_from_slice(label.as_bytes());
        out.extend_from_slice(body);
        number(&mut directory, 4, &[0x0201_4b50]);
        number(&mut directory, 2, &[20]);
        directory.extend_from_slice(&shared);
        number(&mut directory, 2, &[0, 0, 0]);
        number(&mut directory, 4, &[0, at]);
        directory.extend_from_slice(label.as_bytes());
    }
    let (at, count) = (small(out.len())?, small(files.len())?);
    out.extend_from_slice(&directory);
    number(&mut out, 4, &[0x0605_4b50]);
    number(&mut out, 2, &[0, 0, count, count]);
    number(&mut out, 4, &[small(directory.len())?, at]);
    number(&mut out, 2, &[0]);
    Ok(out)
}

pub fn pack(
    id: &str,
    files: &[File],
    deflate: impl Fn(&[u8]) -> Vec<u8> + Sync,
) -> Result<Packed, String> {
    let (mut tree, mut unpacked) = (Sha256::new(), 0);
    for File { name, data } in files {
        unpacked += data.len();
        tree.update(name.to_ascii_lowercase().as_bytes());
        tree.update(b"\0");
        tree.update(&hex(&sha256(data)));
        tree.update(b"\n");
    }
    let manifest = files
        .iter()
        .find(|f| f.name == "mod.txt")
        .ok_or("mod.txt is missing")?
        .data
        .clone();
    let packed = Packed {
        archive: zip(id, files, deflate)?,
        manifest,
        unpacked: small(unpacked)?,
        files: small(files.len())?,
        tree: tree.finish(),
    };
    let read = get::check_archive(id, &packed.archive)
        .map_err(|e| format!("The game would refuse this archive: {e:?}"))?;
    let same = (read.unpacked, read.files, read.tree)
        == (packed.unpacked, packed.files, packed.tree)
        && read.manifest == packed.manifest;
    if same {
        Ok(packed)
    } else {
        Err("The game reads something else from this archive than what went in".into())
    }
}

pub(crate) fn each<T: Sync, R: Send>(all: &[T], act: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let hand = || {
        let mut done = Vec::new();
        loop {
            let n = next.fetch_add(1, Ordering::Relaxed);
            let Some(one) = all.get(n) else {
                return done;
            };
            done.push((n, act(one)));
        }
    };
    let mut done: Vec<(usize, R)> = std::thread::scope(|scope| {
        let hands: Vec<_> = (0..HANDS).map(|_| scope.spawn(hand)).collect();
        let done = hands.into_iter().map(|h| h.join());
        done.flat_map(|d| d.unwrap_or_else(|e| resume_unwind(e)))
            .collect()
    });
    done.sort_by_key(|(n, _)| *n);
    done.into_iter().map(|(_, one)| one).collect()
}
