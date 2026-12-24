use crate::system;
use nxparse::{mods, vfs};
use serde_json::{Value, json};
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

pub const FILE_MAX: usize = 8 * 1024 * 1024;
const FILES_MAX: usize = 10_000;
const MOD_MAX: u64 = 1024 * 1024 * 1024;
const COPY_FILE_MAX: u64 = 128 * 1024 * 1024;
const MODS_MAX: usize = 256;
const LOADER_FILES: [&str; 3] = ["save", "store.dat", "log.txt"];

pub struct Workspace {
    pub work: PathBuf,
    pub game: Option<PathBuf>,
}

fn say(what: &str, path: &str, e: &std::io::Error) -> String {
    format!("{what} {path}: {e}")
}

fn loader_file(name: &str) -> bool {
    LOADER_FILES.contains(&name.split('/').next().unwrap_or_default())
}

fn real_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

fn seen(path: &Path) -> Option<(fs::Metadata, system::Known)> {
    system::look(path).filter(|(meta, known)| meta.is_file() && known.links == 1)
}

pub fn plain_file(path: &Path) -> Option<fs::Metadata> {
    seen(path).map(|(meta, _)| meta)
}

pub fn read_plain(path: &Path, max: u64) -> Option<Vec<u8>> {
    let (_, seen) = seen(path)?;
    let file = File::open(path).ok()?;
    if system::known(&file)? != seen || file.metadata().ok()?.len() > max {
        return None;
    }
    let mut data = Vec::new();
    file.take(max).read_to_end(&mut data).ok()?;
    Some(data)
}

fn unused() -> String {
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

fn walk(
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

fn prune(dir: &Path) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if real_dir(&entry.path()) {
            prune(&entry.path());
            let _ = fs::remove_dir(entry.path());
        }
    }
}

pub struct NewMod<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub description: &'a str,
    pub maps: Option<Vec<&'a str>>,
}

impl Workspace {
    pub fn game(&self) -> Result<&Path, String> {
        self.game.as_deref().ok_or_else(|| {
            "The game folder is not known. Start the server from the game's nextural folder, or with --game and the folder that holds Zortch.exe.".to_owned()
        })
    }

    pub fn mods(&self) -> Result<PathBuf, String> {
        let mods = self.game()?.join("mods");
        if real_dir(&mods) {
            Ok(mods)
        } else {
            Err("The game has no mods folder. Install Nextural first, its installer makes the folder.".into())
        }
    }

    pub fn dir(&self, id: &str) -> Result<PathBuf, String> {
        if !vfs::mod_id_ok(id) {
            return Err("A mod id is 2 to 32 characters: a letter, then lower case letters, digits and single underscores.".into());
        }
        let dir = self.work.join(id);
        if real_dir(&dir) {
            Ok(dir)
        } else {
            Err(format!(
                "There is no mod called {id} here. Call create_mod first."
            ))
        }
    }

    pub fn list(&self) -> Vec<String> {
        let mut ids: Vec<String> = fs::read_dir(&self.work)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| real_dir(&e.path()))
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| vfs::mod_id_ok(n))
            .collect();
        ids.sort();
        ids.truncate(MODS_MAX);
        ids
    }

    pub fn files(&self, id: &str) -> Result<Vec<(String, u64)>, String> {
        let mut found = Vec::new();
        walk(&self.dir(id)?, "", 0, &mut found)?;
        found.sort();
        Ok(found)
    }

    fn inside(&self, id: &str, path: &str, create: bool) -> Result<(PathBuf, String), String> {
        let mut at = self.dir(id)?;
        let name = vfs::mod_file(id, path).map_err(|why| {
            format!("{path:.80}: {why}. A mod holds mod.txt and files under scripts/, gamedata/, maps/map_<name>/, assets/data/, assets/data3/, assets/data5/, music/, sky/<name>/, mapskin/ and ui/ (PNG and TXT for scripts).")
        })?;
        let mut parts: Vec<&str> = name.split('/').collect();
        let file = parts.pop().unwrap_or_default();
        for part in parts {
            at.push(part);
            if create
                && let Err(e) = fs::create_dir(&at)
                && e.kind() != ErrorKind::AlreadyExists
            {
                return Err(say("Cannot create", part, &e));
            }
            if !real_dir(&at) {
                return Err(format!("{name}: {part} is not a plain folder in this mod."));
            }
        }
        at.push(file);
        if fs::symlink_metadata(&at).is_ok() && plain_file(&at).is_none() {
            return Err(format!("{name} is a link or not a plain file."));
        }
        Ok((at, name))
    }

    pub fn read(&self, id: &str, path: &str) -> Result<Vec<u8>, String> {
        let (at, name) = self.inside(id, path, false)?;
        read_plain(&at, FILE_MAX as u64)
            .ok_or_else(|| format!("{name} does not exist or is too large to read here."))
    }

    pub fn write(&self, id: &str, path: &str, data: &[u8]) -> Result<String, String> {
        if data.len() > FILE_MAX {
            return Err(format!(
                "A file written here can be {FILE_MAX} bytes at most."
            ));
        }
        let files = self.files(id)?;
        let (at, name) = self.inside(id, path, true)?;
        let total: u64 = files.iter().map(|f| f.1).sum();
        if files.len() >= FILES_MAX || total + data.len() as u64 > MOD_MAX {
            return Err("The mod is full.".into());
        }
        write_atomic(&at, data).map_err(|e| say("Cannot write", &name, &e))?;
        Ok(name)
    }

    pub fn scratch(&self) -> Result<Scratch, String> {
        let dir = self.work.join(".build");
        let _ = fs::create_dir(&dir);
        if !real_dir(&dir) {
            return Err("The work folder has a .build that is not a folder.".into());
        }
        for old in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let idle = old
                .metadata()
                .and_then(|m| m.modified())
                .is_ok_and(|t| t.elapsed().is_ok_and(|age| age.as_secs() > 3600));
            if idle && real_dir(&old.path()) {
                let _ = fs::remove_dir_all(old.path());
            }
        }
        let bench = dir.join(unused());
        fs::create_dir(&bench).map_err(|e| say("Cannot create", ".build", &e))?;
        Ok(Scratch(bench))
    }

    pub fn adopt(
        &self,
        id: &str,
        folder: &str,
        made: &Path,
        files: &[String],
        replaced: &[&str],
    ) -> Result<(), String> {
        let mut ready = Vec::new();
        for file in files {
            let path = format!("{folder}/{file}");
            let data = read_plain(&made.join(file), COPY_FILE_MAX)
                .ok_or_else(|| format!("{file} was not made, or is too large."))?;
            ready.push((self.inside(id, &path, true)?.0, path, data));
        }
        let Some(target) = ready.first().and_then(|r| r.0.parent()) else {
            return Err("The map has no files.".into());
        };
        for old in fs::read_dir(target).into_iter().flatten().flatten() {
            let name = old.file_name().to_string_lossy().into_owned();
            let ours = replaced.iter().any(|r| r.eq_ignore_ascii_case(&name));
            if ours && !files.contains(&name) && plain_file(&old.path()).is_some() {
                fs::remove_file(old.path()).map_err(|e| say("Cannot replace", &name, &e))?;
            }
        }
        for (at, path, data) in &ready {
            write_atomic(at, data).map_err(|e| say("Cannot write", path, &e))?;
        }
        Ok(())
    }

    pub fn create(&self, new: &NewMod) -> Result<Vec<(String, u64)>, String> {
        let manifest = manifest(new);
        if !vfs::mod_id_ok(new.id) {
            return Err("A mod id is 2 to 32 characters: a letter, then lower case letters, digits and single underscores.".into());
        }
        if let Some(bad) = new.maps.iter().flatten().find(|m| !vfs::map_id_ok(m)) {
            return Err(format!(
                "{bad:.40} is not a map name. Use up to 24 lower case letters, digits and single underscores."
            ));
        }
        if [new.title, new.description]
            .iter()
            .any(|t| t.contains(char::is_control))
        {
            return Err("A title or description is one line of plain text.".into());
        }
        mods::summary(new.id, manifest.as_bytes())?;
        if self.list().len() >= MODS_MAX {
            return Err("There are too many mods in the work folder.".into());
        }
        fs::create_dir_all(&self.work).map_err(|e| say("Cannot create", "the work folder", &e))?;
        fs::create_dir(self.work.join(new.id)).map_err(|e| {
            if e.kind() == ErrorKind::AlreadyExists {
                format!("There is already a mod called {}. Use write_file to change it, or pick another id.", new.id)
            } else {
                say("Cannot create", new.id, &e)
            }
        })?;
        self.write(new.id, "mod.txt", manifest.as_bytes())?;
        self.write(new.id, "scripts/main.luau", script(new).as_bytes())?;
        self.files(new.id)
    }

    pub fn summary(&self, id: &str) -> Result<mods::Summary, String> {
        mods::summary(id, &self.read(id, "mod.txt")?)
    }

    pub fn install(&self, id: &str) -> Result<PathBuf, String> {
        let from = self.dir(id)?;
        let mods = self.mods()?;
        let target = mods.join(id);
        let ours = self.work.join(".installed").join(id);
        let mark = mods.display().to_string();
        if fs::symlink_metadata(&target).is_ok()
            && (!real_dir(&target) || read_plain(&ours, 4096).as_deref() != Some(mark.as_bytes()))
        {
            return Err(format!(
                "The game's mods folder already has a mod called {id} that this server did not install. It was left alone. Give your mod another id."
            ));
        }
        let files = self.files(id)?;
        if files.iter().map(|f| f.1).sum::<u64>() > MOD_MAX {
            return Err("The mod is larger than 1 GiB.".into());
        }
        for (name, _) in files.iter().filter(|f| !loader_file(&f.0)) {
            vfs::mod_file(id, name).map_err(|why| format!("{name}: {why}"))?;
        }
        ours.parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| write_atomic(&ours, mark.as_bytes()))
            .map_err(|e| say("Cannot write", "the install record", &e))?;
        let mut stale = Vec::new();
        if real_dir(&target) {
            walk(&target, "", 0, &mut stale)?;
        }
        for (name, _) in stale {
            if !loader_file(&name) && !files.iter().any(|f| f.0 == name) {
                fs::remove_file(target.join(&name))
                    .map_err(|e| say("Cannot replace", &name, &e))?;
            }
        }
        prune(&target);
        for (name, _) in files.iter().filter(|f| !loader_file(&f.0)) {
            let data = read_plain(&from.join(name), COPY_FILE_MAX)
                .ok_or_else(|| format!("{name}: cannot be read, or larger than 128 MiB"))?;
            let at = target.join(name);
            at.parent()
                .map_or(Ok(()), fs::create_dir_all)
                .and_then(|()| write_atomic(&at, &data))
                .map_err(|e| say("Cannot copy", name, &e))?;
        }
        Ok(target)
    }

    pub fn delete(&self, id: &str, path: &str) -> Result<Vec<String>, String> {
        let path = path.trim_end_matches('/');
        let inside = format!("{path}/");
        let gone: Vec<String> = self
            .files(id)?
            .into_iter()
            .map(|f| f.0)
            .filter(|f| !path.is_empty() && (f == path || f.starts_with(&inside)))
            .collect();
        if gone.is_empty() {
            return Err(format!("There is no {path:.80} in {id}."));
        }
        let dir = self.dir(id)?;
        for name in &gone {
            fs::remove_file(dir.join(name)).map_err(|e| say("Cannot delete", name, &e))?;
        }
        prune(&dir);
        Ok(gone)
    }

    pub fn uninstall(&self, id: &str, source: bool) -> Result<Value, String> {
        if !vfs::mod_id_ok(id) {
            return Err("This is not the id of a mod.".into());
        }
        let mods = self.mods()?;
        let target = mods.join(id);
        let ours = self.work.join(".installed").join(id);
        let known = read_plain(&ours, 4096);
        let there = fs::symlink_metadata(&target).is_ok();
        if there && known.as_deref() != Some(mods.display().to_string().as_bytes()) {
            return Err(format!(
                "This server did not install {id}, so it was left alone. The player can remove it by hand."
            ));
        }
        let mut kept = 0;
        if there && real_dir(&target) {
            let mut files = Vec::new();
            walk(&target, "", 0, &mut files)?;
            for (name, _) in files {
                if loader_file(&name) && name != "log.txt" {
                    kept += 1;
                } else {
                    fs::remove_file(target.join(&name))
                        .map_err(|e| say("Cannot remove", &name, &e))?;
                }
            }
            prune(&target);
            let _ = fs::remove_dir(&target);
        }
        if kept == 0 {
            let _ = fs::remove_file(&ours);
        }
        let known = self.dir(id).ok();
        if !there && !(source && known.is_some()) {
            return Err(format!("{id} is not installed."));
        }
        if let Some(dir) = known.filter(|_| source) {
            fs::remove_dir_all(dir).map_err(|e| say("Cannot delete", id, &e))?;
        }
        Ok(json!({
            "removed": id,
            "from_the_game": there,
            "from_the_work_folder": source,
            "save_files_kept": kept,
        }))
    }

    pub fn installed(&self, id: &str) -> Result<mods::Summary, String> {
        let text = read_plain(&self.mods()?.join(id).join("mod.txt"), 65536)
            .ok_or_else(|| format!("{id} is not installed. Call install_mod first."))?;
        mods::summary(id, &text)
    }
}

fn manifest(new: &NewMod) -> String {
    let mut text = format!(
        "format = 1\nid = {}\ntitle = {}\nversion = 0.1.0\n",
        new.id, new.title
    );
    if !new.description.is_empty() {
        text.push_str(&format!("description = {}\n", new.description));
    }
    text.push_str("script = scripts/main.luau\n");
    if let Some(maps) = &new.maps {
        text.push_str(&format!(
            "scope = campaign\n\n[campaign main]\ntitle = {0}\nepisode = one\n\n[episode one]\ntitle = {0}\nmaps = {1} ending\n",
            new.title,
            maps.join(" ")
        ));
    }
    text
}

fn script(new: &NewMod) -> String {
    let title: String = new.title.chars().filter(|c| !"\"\\".contains(*c)).collect();
    format!(
        "log.info(\"{title} loaded\")\n\non(\"map_start\", function(map)\n    log.info(\"Entered\", map)\nend)\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn bench(name: &str) -> Workspace {
        let root = Path::new(env!("OUT_DIR")).join(name);
        let _ = fs::remove_dir_all(&root);
        let game = root.join("game");
        assert!(fs::create_dir_all(game.join("mods")).is_ok());
        Workspace {
            work: root.join("work"),
            game: Some(game),
        }
    }

    #[test]
    fn writes_stay_inside_the_mod() {
        let w = bench("inside");
        let new = NewMod {
            id: "demo",
            title: "Demo",
            description: "",
            maps: Some(vec!["one", "two"]),
        };
        assert!(w.create(&new).is_ok());
        assert!(w.create(&new).is_err());
        let outside = w.work.join("outside.txt");
        assert!(fs::write(&outside, "keep").is_ok());
        assert!(fs::create_dir_all(w.work.join("elsewhere")).is_ok());
        let dir = w.work.join("demo");
        assert!(symlink(w.work.join("elsewhere"), dir.join("maps")).is_ok());
        assert!(symlink(&outside, dir.join("scripts/link.luau")).is_ok());
        assert!(fs::hard_link(&outside, dir.join("scripts/hard.luau")).is_ok());
        for path in [
            "../outside.txt",
            "/etc/x.txt",
            "maps/map_one/map.zone",
            "scripts/link.luau",
            "scripts/hard.luau",
            "store.dat",
            "scripts/a.exe",
            "",
        ] {
            assert!(w.inside("demo", path, true).is_err(), "{path}");
            assert!(w.write("demo", path, b"x").is_err(), "{path}");
        }
        assert_eq!(fs::read(&outside).ok().as_deref(), Some(&b"keep"[..]));
        assert!(w.dir("../demo").is_err() && w.dir("nothere").is_err());
        assert!(w.install("demo").is_err());
    }

    #[test]
    fn install_keeps_saves_and_leaves_other_mods_alone() {
        let w = bench("install");
        let new = NewMod {
            id: "demo",
            title: "Demo",
            description: "A test",
            maps: None,
        };
        assert!(w.create(&new).is_ok());
        let Ok(target) = w.install("demo") else {
            unreachable!("install")
        };
        assert!(fs::create_dir(target.join("save")).is_ok());
        assert!(fs::write(target.join("save/slot0.sav"), "s").is_ok());
        assert!(w.write("demo", "scripts/main.luau", b"print(1)").is_ok());
        assert!(w.write("demo", "maps/map_one/map.zone", b"x").is_ok());
        assert!(w.install("demo").is_ok());
        assert!(w.delete("demo", "../demo").is_err() && w.delete("demo", "").is_err());
        assert_eq!(
            w.delete("demo", "maps/map_one"),
            Ok(vec!["maps/map_one/map.zone".to_owned()])
        );
        assert!(!w.work.join("demo/maps").exists() && target.join("maps").exists());
        assert!(w.install("demo").is_ok());
        assert!(!target.join("maps").exists());
        assert!(target.join("save/slot0.sav").exists());
        assert_eq!(
            fs::read(target.join("scripts/main.luau")).ok().as_deref(),
            Some(&b"print(1)"[..])
        );
        let theirs = target.with_file_name("other");
        assert!(fs::create_dir(&theirs).is_ok());
        let other = NewMod { id: "other", ..new };
        assert!(w.create(&other).is_ok());
        assert!(w.install("other").is_err() && theirs.exists());
        assert!(w.uninstall("other", true).is_err() && theirs.exists());
        assert!(w.uninstall("demo", true).is_ok() && w.dir("demo").is_err());
        assert!(target.join("save/slot0.sav").exists());
        assert!(!target.join("mod.txt").exists() && !target.join("scripts").exists());
    }
}
