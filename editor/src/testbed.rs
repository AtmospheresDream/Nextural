use crate::settings;
use nxrun::Folder;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fs, io};

const LOADER: &str = "nextural.dll";
const PROGRAMS: [&str; 3] = ["Zortch.exe", "OpenAL32.dll", "steam_api.dll"];
const FOLDERS: [&str; 3] = ["chair", "custom", "help"];
const SETTINGS: &str = "settings.conf";
const WINDOW: &[u8] = b"SETSCREEN 1280 720 0\r\n";
const ALONE: &str = "Parts of Quarry are missing here, so Play will not work. Unpack the whole ZIP into a folder and start Quarry there.";
const CLOCKS: Duration = Duration::from_secs(2);

pub type Tell<'a> = &'a dyn Fn(f32);

pub fn lacks(game: Option<&Path>) -> Option<&'static str> {
    let own = std::env::current_exe().ok();
    let loader = own.and_then(|p| Some(p.parent()?.join(LOADER)));
    let here = loader.is_some_and(|p| p.is_file());
    let installed = game.is_some_and(|g| g.join("mods").is_dir());
    let checks = crate::parts::play::helper("nextural-check", game).is_some();
    (!checks || !here && !installed).then_some(ALONE)
}

pub fn ready(game: &Path, tell: Tell) -> Result<PathBuf, String> {
    let own = std::env::current_exe().ok();
    let loader = own.and_then(|p| Some(p.parent()?.join(LOADER)));
    match loader.filter(|p| p.is_file()) {
        Some(loader) => make(game, &loader, &settings::data().join("game"), tell),
        None if game.join("mods").is_dir() => Ok(game.into()),
        None => Err(ALONE.into()),
    }
}

fn walk(from: &Path, to: PathBuf, out: &mut Vec<(PathBuf, PathBuf)>) -> io::Result<()> {
    if !from.is_dir() {
        out.push((from.into(), to));
        return Ok(());
    }
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        walk(&entry.path(), to.join(entry.file_name()), out)?;
    }
    Ok(())
}

fn is_same(from: &Path, to: &Path) -> io::Result<bool> {
    let from = fs::metadata(from)?;
    let Ok(to) = fs::metadata(to) else {
        return Ok(false);
    };
    let (a, b) = (from.modified()?, to.modified()?);
    let apart = a.duration_since(b).unwrap_or_else(|e| e.duration());
    Ok(from.len() == to.len() && apart <= CLOCKS)
}

fn copy(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to.parent().unwrap_or(to))?;
    let part = to.with_extension(format!("{}.part", std::process::id()));
    let done = (|| {
        let mut file = fs::File::create(&part)?;
        io::copy(&mut fs::File::open(from)?, &mut file)?;
        file.set_modified(fs::metadata(from)?.modified()?)?;
        drop(file);
        fs::rename(&part, to)
    })();
    if done.is_err() {
        let _ = fs::remove_file(&part);
    }
    done
}

fn make(game: &Path, loader: &Path, to: &Path, tell: Tell) -> Result<PathBuf, String> {
    let fails = |at: &Path, why: io::Error| {
        format!(
            "The copy of Zortch for tests cannot be made: {}: {why}",
            at.display()
        )
    };
    let mut all = vec![];
    for entry in fs::read_dir(game).map_err(|e| fails(game, e))?.flatten() {
        let (from, name) = (entry.path(), entry.file_name());
        let name = name.to_string_lossy();
        let data = from.extension().is_some_and(|e| e == "dat");
        if data || PROGRAMS.contains(&&*name) || FOLDERS.contains(&&*name) {
            walk(&from, to.join(&*name), &mut all).map_err(|e| fails(&from, e))?;
        }
    }
    all.push((loader.into(), to.join("wsteam.dll")));
    let (own, chosen) = (game.join(SETTINGS), to.join(SETTINGS));
    if !chosen.exists() && own.is_file() {
        all.push((own, chosen));
    } else if !chosen.exists() {
        settings::replace(&chosen, WINDOW).map_err(|e| fails(&chosen, e))?;
    }
    let mut old = vec![];
    for (from, to) in all {
        if !is_same(&from, &to).map_err(|e| fails(&from, e))? {
            let size = fs::metadata(&from).map_or(0, |m| m.len());
            old.push((from, to, size));
        }
    }
    let whole = old.iter().map(|f| f.2).sum::<u64>().max(1);
    let mut done = 0;
    for (from, to, size) in &old {
        tell(done as f32 / whole as f32);
        copy(from, to).map_err(|e| fails(to, e))?;
        done += size;
    }
    let mods = to.join("mods");
    fs::create_dir_all(&mods).map_err(|e| fails(&mods, e))?;
    Ok(to.into())
}

pub fn bring(game: &Path, to: &Folder, from: &Path, id: &str) -> Result<(), String> {
    let needs = |dir: &Path, id: &str| -> Result<Vec<String>, String> {
        let at = dir.join("mod.txt");
        let text = fs::read(&at).map_err(|e| format!("{}: {e}", at.display()))?;
        Ok(nxparse::mods::summary(id, &text)?.requires)
    };
    let mods = game.join("mods");
    let mut open = needs(from, id)?;
    let mut seen: Vec<String> = vec![];
    while let Some(id) = open.pop() {
        if seen.contains(&id) || mods == to.mods {
            continue;
        }
        let its = mods.join(&id);
        if !its.is_dir() {
            return Err(format!(
                "This mod needs the mod {id}, and it is not in {}.",
                mods.display()
            ));
        }
        to.install(&its, &id)?;
        open.extend(needs(&its, &id)?);
        seen.push(id);
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn put(at: &Path, words: &str) {
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        fs::write(at, words).unwrap();
    }

    fn about(id: &str, more: &str) -> String {
        format!("format = 1\nid = {id}\ntitle = {id}\nversion = 1.0.0\n{more}")
    }

    #[test]
    fn the_folder_of_the_game_is_only_read() {
        let root = std::env::temp_dir().join(format!("quarry-testbed-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (game, own) = (root.join("Zortch"), root.join("game"));
        for name in [
            "Zortch.exe",
            "data.dat",
            "custom/map_a/map.mdx4",
            "wsteam.dll",
        ] {
            put(&game.join(name), name);
        }
        put(&game.join("save/one.save"), "his");
        put(&game.join("settings.conf"), "his");
        put(&game.join("mods/base/mod.txt"), &about("base", ""));
        let loader = root.join(LOADER);
        put(&loader, "loader");
        let before = |out: &mut Vec<_>| walk(&game, PathBuf::new(), out).unwrap();
        let (mut then, mut now) = (vec![], vec![]);
        before(&mut then);

        assert_eq!(make(&game, &loader, &own, &|_| {}).unwrap(), own);
        let has = |name: &str| fs::read_to_string(own.join(name)).ok();
        assert_eq!(has("wsteam.dll").as_deref(), Some("loader"));
        assert_eq!(has("data.dat").as_deref(), Some("data.dat"));
        assert!(has("custom/map_a/map.mdx4").is_some() && has("save/one.save").is_none());

        put(&own.join("settings.conf"), "mine");
        put(&game.join("data.dat"), "an update came");
        let copied = std::cell::Cell::new(0);
        let count = |_| copied.set(copied.get() + 1);
        make(&game, &loader, &own, &count).unwrap();
        assert_eq!(
            (copied.get(), has("data.dat")),
            (1, Some("an update came".into()))
        );
        assert_eq!(has("settings.conf").as_deref(), Some("mine"));

        let folder = Folder::open(&own, &root.join("work")).unwrap();
        let mine = root.join("mine");
        put(&mine.join("mod.txt"), &about("mine", "requires = base\n"));
        bring(&game, &folder, &mine, "mine").unwrap();
        assert!(has("mods/base/mod.txt").is_some());
        put(&mine.join("mod.txt"), &about("mine", "requires = other\n"));
        assert!(bring(&game, &folder, &mine, "mine").is_err_and(|e| e.contains("other")));

        before(&mut now);
        then.sort();
        now.sort();
        assert_eq!(then, now);
        let _ = fs::remove_dir_all(root);
    }
}
