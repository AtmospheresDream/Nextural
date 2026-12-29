use super::manifest;
use super::starts::{self, Start};
use crate::settings;
use nxmap::letters;
use nxparse::vfs;
use nxrun::files::read_plain;
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

pub const MANIFEST: &str = "mod.txt";
pub const PLAN: &str = "plan.txt";
const MOST: u64 = 64 << 20;

pub fn is_plan(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    name == PLAN || name.ends_with(".json")
}

pub fn is_plain(file: &str) -> bool {
    let mut parts = Path::new(file).components();
    !file.is_empty()
        && !file.contains(['\\', ':'])
        && parts.all(|part| matches!(part, Component::Normal(_)))
}

pub fn inside(folder: &Path, file: &str) -> Result<PathBuf, String> {
    let no = || format!("{file} is not a file inside the mod.");
    if !is_plain(file) {
        return Err(no());
    }
    let path = folder.join(file);
    let there = path.ancestors().find_map(|p| p.canonicalize().ok());
    let own = folder.canonicalize().ok().zip(there);
    if own.is_some_and(|(folder, there)| there.starts_with(folder)) {
        Ok(path)
    } else {
        Err(no())
    }
}

pub fn picture(folder: &Path, name: &str) -> Option<Vec<u8>> {
    let file = format!("{name}.png");
    let plain = is_plain(&file) && !name.contains('/');
    if !plain || vfs::mod_file("pictures", &format!("mapskin/{file}")).is_err() {
        return None;
    }
    read_plain(&folder.join(file), MOST)
}

pub fn read(path: &Path) -> Result<Option<String>, String> {
    let words = |why: &dyn std::fmt::Display| format!("{} cannot be read: {why}", path.display());
    match std::fs::metadata(path) {
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(why) => return Err(words(&why)),
        Ok(meta) if meta.is_dir() => return Err(words(&"it is a folder")),
        Ok(meta) if !meta.is_file() => return Err(words(&"it is not a file")),
        Ok(meta) if meta.len() > MOST => return Err(words(&"it is larger than 64 MB")),
        Ok(_) => {}
    }
    let mut bytes = vec![];
    File::open(path)
        .and_then(|file| file.take(MOST).read_to_end(&mut bytes))
        .map_err(|why| words(&why))?;
    let text = String::from_utf8(bytes).map_err(|_| words(&"it is not a text in UTF-8"))?;
    Ok(Some(text))
}

pub struct Found {
    pub folder: PathBuf,
    pub plan: Option<String>,
}

pub fn find(asked: &Path) -> Result<Found, String> {
    let path = std::path::absolute(asked).unwrap_or(asked.into());
    if path.is_dir() {
        if path.join(MANIFEST).is_file() {
            return Ok(Found {
                folder: path,
                plan: None,
            });
        }
        return Err(format!("There is no mod.txt in {}.", asked.display()));
    }
    if !path.exists() {
        return Err(format!(
            "{} cannot be read: it is not there",
            asked.display()
        ));
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let parent = path.parent().unwrap_or(Path::new("."));
    if name == MANIFEST {
        return Ok(Found {
            folder: parent.into(),
            plan: None,
        });
    }
    if !is_plan(&name) {
        return Err("That is no mod and no map. Choose a mod.txt or a plan.txt.".into());
    }
    let mut up = parent.ancestors().take(4);
    let folder = up
        .find(|f| f.join(MANIFEST).is_file())
        .unwrap_or(parent)
        .to_path_buf();
    let inside = path.strip_prefix(&folder).unwrap_or(&path);
    let parts = inside.components().map(|c| c.as_os_str().to_string_lossy());
    Ok(Found {
        plan: Some(parts.collect::<Vec<_>>().join("/")),
        folder,
    })
}

pub fn id_of(name: &str) -> String {
    let plain = letters::plain(name.trim()).to_lowercase();
    let letters = plain.chars().map(|c| match c {
        'a'..='z' | '0'..='9' => c,
        _ => '_',
    });
    let mut id: String = letters.collect();
    while id.contains("__") {
        id = id.replace("__", "_");
    }
    let id = id
        .trim_matches('_')
        .trim_start_matches(|c: char| c.is_ascii_digit());
    let id: String = id.trim_start_matches('_').chars().take(32).collect();
    if vfs::mod_id_ok(&id) {
        id
    } else {
        format!("my_{id}")
            .trim_end_matches('_')
            .chars()
            .take(32)
            .collect()
    }
}

pub fn create(folder: &Path, name: &str, start: &Start, author: &str) -> Result<PathBuf, String> {
    let id = id_of(name);
    let folder = folder.join(&id);
    let used = |mut all: std::fs::ReadDir| all.next().is_some();
    if folder.join(MANIFEST).exists() {
        return Err(format!("There is a mod in {} already.", folder.display()));
    } else if std::fs::read_dir(&folder).is_ok_and(used) {
        return Err(format!("{} has other files in it.", folder.display()));
    }
    let title = starts::title_ok(name);
    let title = if title.is_empty() { id.clone() } else { title };
    let text = format!(
        "format = 1\nid = {id}\ntitle = {title}\nversion = 1.0.0\nscope = campaign\n\n[campaign main]\ntitle = {title}\nepisode = one\n\n[episode one]\ntitle = {title}\nmaps = first ending\n"
    );
    let text = manifest::set(&text, "", "author", &letters::plain(author));
    let text = starts::section(&text, "first", "First map", start.sky);
    let plan = format!("maps/map_first/{PLAN}");
    let fresh = starts::fresh(start.plan, true)?;
    let there = folder.exists();
    for (file, text) in [(plan.as_str(), fresh.as_str()), (MANIFEST, text.as_str())] {
        if let Err(why) = settings::replace(&folder.join(file), text.as_bytes()) {
            if !there {
                let _ = std::fs::remove_dir_all(&folder);
            }
            return Err(format!("{file} cannot be written: {why}"));
        }
    }
    Ok(folder)
}

pub fn scripts(folder: &Path) -> Vec<String> {
    let mut out = vec![];
    let mut due = vec![String::from("scripts")];
    while let Some(inner) = due.pop() {
        for entry in std::fs::read_dir(folder.join(&inner))
            .into_iter()
            .flatten()
            .flatten()
        {
            let Some(name) = entry.file_name().to_str().map(|n| format!("{inner}/{n}")) else {
                continue;
            };
            match entry.file_type() {
                Ok(kind) if kind.is_dir() && inner.split('/').count() < 4 => due.push(name),
                Ok(kind) if kind.is_file() && name.ends_with(".luau") => out.push(name),
                _ => {}
            }
        }
        if out.len() > 500 {
            break;
        }
    }
    out.sort();
    out
}

pub fn copy(from: &Path, to: &Path) -> Result<(), String> {
    if to.starts_with(from) {
        return Err("The copy cannot lie inside the mod itself.".into());
    }
    let mut files = vec![];
    nxrun::files::walk(from, "", 0, &mut files)?;
    for (name, _) in files {
        let target = to.join(&name);
        target
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::copy(from.join(&name), &target))
            .map_err(|why| format!("{name} cannot be copied: {why}"))?;
    }
    Ok(())
}

pub fn places(map: &manifest::MapRow) -> [String; 4] {
    [
        format!("{}/{PLAN}", map.dir),
        format!("plans/{}.json", map.id),
        format!("{}.json", map.id),
        "plan.json".into(),
    ]
}

type Known<'a> = dyn Fn(&manifest::MapRow) -> Option<String> + 'a;

pub fn maps(
    text: &str,
    known: &Known,
    there: &dyn Fn(&str) -> bool,
) -> (manifest::Manifest, Vec<String>) {
    let read = manifest::read(text);
    let mut files: Vec<Option<String>> = read.maps.iter().map(known).collect();
    for (i, map) in read.maps.iter().enumerate() {
        let all = places(map);
        let free = |f: &&String| there(f) && !files.iter().flatten().any(|o| o == *f);
        if files[i].is_none() {
            files[i] = Some(all.iter().find(free).unwrap_or(&all[0]).clone());
        }
    }
    (read, files.into_iter().flatten().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_becomes_an_id_the_game_takes() {
        for (name, id) in [
            ("My Mod", "my_mod"),
            ("  Größe -- 7 ", "groesse_7"),
            ("42", "my"),
            ("3 rooms", "rooms"),
            ("con", "my_con"),
            ("x", "my_x"),
        ] {
            assert_eq!(id_of(name), id);
            assert!(vfs::mod_id_ok(&id_of(name)), "{name}");
        }
    }

    #[test]
    fn a_picture_is_only_read_from_its_own_folder() -> std::io::Result<()> {
        let root = std::env::temp_dir().join(format!("quarry-picture-{}", std::process::id()));
        let skins = root.join("mod/mapskin");
        std::fs::create_dir_all(&skins)?;
        std::fs::write(root.join("secret.png"), "secret")?;
        std::fs::write(skins.join("wall.png"), "wall")?;
        assert_eq!(picture(&skins, "wall").as_deref(), Some(&b"wall"[..]));
        let whole = root.join("secret").display().to_string();
        for name in [
            "../../secret",
            whole.as_str(),
            "\\\\server\\share\\wall",
            "//server/share/wall",
            "C:wall",
            "con",
            "",
        ] {
            assert_eq!(picture(&skins, name), None, "{name}");
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/dev/zero", skins.join("endless.png"))?;
            assert_eq!(picture(&skins, "endless"), None);
            assert!(read(&skins.join("endless.png")).is_err());
            std::os::unix::fs::symlink(&root, root.join("mod/sky"))?;
            assert!(inside(&root.join("mod"), "sky").is_err());
        }
        std::fs::remove_dir_all(root)
    }
}
