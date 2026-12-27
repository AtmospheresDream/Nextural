use crate::system;
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

pub const FILES_MAX: usize = 10_000;
pub const MOD_MAX: u64 = 1024 * 1024 * 1024;
pub const COPY_FILE_MAX: u64 = 128 * 1024 * 1024;
const LOADER_FILES: [&str; 3] = ["save", "store.dat", "log.txt"];

pub fn say(what: &str, path: &str, e: &std::io::Error) -> String {
    format!("{what} {path}: {e}")
}

pub fn loader_file(name: &str) -> bool {
    LOADER_FILES.contains(&name.split('/').next().unwrap_or_default())
}

pub fn real_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

fn seen(path: &Path) -> Option<(fs::Metadata, system::Known)> {
    system::look(path).filter(|(meta, known)| meta.is_file() && known.links == 1)
}

pub fn plain_file(path: &Path) -> Option<fs::Metadata> {
    seen(path).map(|(meta, _)| meta)
}

pub fn open_plain(path: &Path) -> Option<File> {
    let (_, seen) = seen(path)?;
    let file = system::no_follow(File::options().read(true))
        .open(path)
        .ok()?;
    (system::known(&file)? == seen).then_some(file)
}

pub fn read_plain(path: &Path, max: u64) -> Option<Vec<u8>> {
    let file = open_plain(path)?;
    if file.metadata().ok()?.len() > max {
        return None;
    }
    let mut data = Vec::new();
    file.take(max).read_to_end(&mut data).ok()?;
    Some(data)
}

pub fn unused() -> String {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    format!(
        ".nextural-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

pub struct Scratch(pub PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let parent = path.parent().ok_or(ErrorKind::InvalidInput)?;
    let temp = parent.join(unused());
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let done = file.write_all(data).and_then(|()| fs::rename(&temp, path));
    if done.is_err() {
        let _ = fs::remove_file(&temp);
    }
    done
}

pub fn walk(
    dir: &Path,
    prefix: &str,
    depth: usize,
    found: &mut Vec<(String, u64)>,
) -> Result<(), String> {
    if depth > 16 {
        return Err(format!("{prefix}: folders are too deep"));
    }
    let entries = fs::read_dir(dir).map_err(|e| say("Cannot read", prefix, &e))?;
    for entry in entries {
        let entry = entry.map_err(|e| say("Cannot read", prefix, &e))?;
        let name = entry.file_name();
        let name = name
            .to_str()
            .ok_or_else(|| format!("{prefix}: a file name is not valid text"))?;
        let path = format!("{prefix}{name}");
        let meta = fs::symlink_metadata(entry.path()).map_err(|e| say("Cannot read", &path, &e))?;
        if meta.is_dir() {
            walk(&entry.path(), &format!("{path}/"), depth + 1, found)?;
        } else if plain_file(&entry.path()).is_some() {
            found.push((path, meta.len()));
        } else {
            return Err(format!("{path}: links and special files are not allowed"));
        }
        if found.len() > FILES_MAX {
            return Err(format!("More than {FILES_MAX} files"));
        }
    }
    Ok(())
}

pub fn prune(dir: &Path) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if real_dir(&entry.path()) {
            prune(&entry.path());
            let _ = fs::remove_dir(entry.path());
        }
    }
}

#[cfg(test)]
pub fn bench(name: &str) -> Scratch {
    let root = std::env::temp_dir().join(format!("nxrun-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    assert!(fs::create_dir_all(&root).is_ok());
    Scratch(root)
}
