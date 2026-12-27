use crate::commands;
use crate::desk::Desk;
use crate::keys;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{fs, io};

const RECENT: usize = 10;
const COPIES: usize = 20;

fn home(name: &str, under_home: &str, windows: &str) -> PathBuf {
    let of = |key: &str| {
        std::env::var_os(key)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    if cfg!(windows) {
        return of(windows).unwrap_or_default().join("Quarry");
    }
    let base = of(name).or_else(|| of("HOME").map(|h| h.join(under_home)));
    base.unwrap_or_default().join("quarry")
}

pub fn config() -> PathBuf {
    home("XDG_CONFIG_HOME", ".config", "APPDATA")
}

pub fn data() -> PathBuf {
    home("XDG_DATA_HOME", ".local/share", "LOCALAPPDATA")
}

pub struct Settings {
    pub size: [f32; 2],
    pub full: bool,
    pub grey_letters: bool,
}

pub fn read(words: &str, desk: &mut Desk) -> Settings {
    let mut out = Settings {
        size: [1600.0, 960.0],
        full: false,
        grey_letters: false,
    };
    for row in words.lines() {
        let Some((key, value)) = row.split_once(' ') else {
            continue;
        };
        let yes = value == "yes";
        let number = value.parse::<f32>().ok().filter(|v| v.is_finite());
        match (key, number) {
            ("dark", _) => desk.dark = yes,
            ("full", _) => out.full = yes,
            ("grey_letters", _) => out.grey_letters = yes,
            ("grid", _) => desk.grid.on = yes,
            ("snap", _) => desk.grid.snap = yes,
            ("lock", _) => desk.lock = yes,
            ("grid_3d", _) => desk.grid3 = yes,
            ("arrows", _) => desk.arrows = yes,
            ("letters", Some(v)) => desk.letters = v.clamp(0.5, 4.0),
            ("wide", Some(v)) => out.size[0] = v.clamp(400.0, 16000.0),
            ("high", Some(v)) => out.size[1] = v.clamp(300.0, 16000.0),
            ("split_across", Some(v)) => desk.split[0] = v.clamp(0.1, 0.9),
            ("split_down", Some(v)) => desk.split[1] = v.clamp(0.1, 0.9),
            ("grid_size", Some(v)) if crate::desk::GRIDS.contains(&(v as u32)) => {
                desk.grid.size = v as u32;
            }
            ("key", _) => {
                let (word, key) = value.split_once(' ').unwrap_or((value, ""));
                if let Some(command) = commands::named(word)
                    && (key.is_empty() || keys::read(key).is_some())
                {
                    desk.keys.insert(command.id, key.into());
                }
            }
            ("author", _) => desk.campaign.author = value.into(),
            ("game", _) => desk.play.game = nxrun::games::folder(Path::new(value)).ok(),
            ("favourite", _) => desk.browser.favourites.push(value.into()),
            ("recent", _) if desk.recent.len() < RECENT => desk.recent.push(value.into()),
            _ => {}
        }
    }
    out
}

pub fn write(desk: &Desk, set: &Settings) -> String {
    let yes = |on: bool| if on { "yes" } else { "no" };
    let mut out = format!(
        "dark {}\nfull {}\ngrey_letters {}\ngrid {}\nsnap {}\nlock {}\ngrid_3d {}\narrows {}\n",
        yes(desk.dark),
        yes(set.full),
        yes(set.grey_letters),
        yes(desk.grid.on),
        yes(desk.grid.snap),
        yes(desk.lock),
        yes(desk.grid3),
        yes(desk.arrows),
    );
    out += &format!(
        "letters {}\nwide {}\nhigh {}\nsplit_across {}\nsplit_down {}\ngrid_size {}\n",
        desk.letters, set.size[0], set.size[1], desk.split[0], desk.split[1], desk.grid.size
    );
    for command in commands::ALL {
        if let Some(key) = desk.keys.get(&command.id) {
            out += &format!("key {} {key}\n", command.word);
        }
    }
    if !desk.campaign.author.is_empty() {
        out += &format!("author {}\n", desk.campaign.author);
    }
    if let Some(words) = desk.play.game.as_ref().and_then(|g| g.to_str()) {
        out += &format!("game {words}\n");
    }
    for name in &desk.browser.favourites {
        out += &format!("favourite {name}\n");
    }
    for path in &desk.recent {
        if let Some(words) = path.to_str().filter(|w| !w.contains('\n')) {
            out += &format!("recent {words}\n");
        }
    }
    out
}

pub fn remember(desk: &mut Desk, path: &Path) {
    desk.recent.retain(|p| p != path);
    desk.recent.insert(0, path.into());
    desk.recent.truncate(RECENT);
}

pub fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use io::Write;
    let folder = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(folder)?;
    let name = path.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    let mut part = std::ffi::OsString::from(".");
    part.push(name);
    part.push(format!(".{}.part", std::process::id()));
    let part = folder.join(part);
    let done = (|| {
        let mut file = fs::File::create(&part)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        if let Ok(old) = fs::metadata(path) {
            fs::set_permissions(&part, old.permissions())?;
        }
        fs::rename(&part, path)
    })();
    if done.is_err() {
        let _ = fs::remove_file(&part);
    }
    done
}

pub fn save(path: &Path, bytes: &[u8], copies: &Path) -> io::Result<()> {
    match fs::read(path) {
        Ok(old) if old == bytes => return Ok(()),
        Ok(old) => keep(path, &old, copies)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    replace(path, bytes)
}

pub fn remove(path: &Path, copies: &Path) -> io::Result<()> {
    match fs::read(path) {
        Ok(old) => keep(path, &old, copies)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    }
    fs::remove_file(path)
}

pub fn shift(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to.parent().unwrap_or(to))?;
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    fs::copy(from, to)?;
    fs::remove_file(from)
}

fn keep(path: &Path, old: &[u8], copies: &Path) -> io::Result<()> {
    let name = path.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    let name = name.to_string_lossy();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    replace(&copies.join(format!("{name}.{:013}", now.as_millis())), old)?;
    let mut mine: Vec<PathBuf> = fs::read_dir(copies)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            let file = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let rest = file.strip_prefix(&*name).and_then(|r| r.strip_prefix('.'));
            rest.is_some_and(|r| r.len() == 13 && r.bytes().all(|b| b.is_ascii_digit()))
        })
        .collect();
    mine.sort();
    for old in mine.iter().rev().skip(COPIES) {
        let _ = fs::remove_file(old);
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("quarry-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn settings_come_back_and_nonsense_is_left_out() {
        let mut desk = Desk {
            dark: true,
            letters: 1.5,
            ..Desk::default()
        };
        desk.grid.size = 16;
        desk.recent = vec!["/a b/Größe".into(), "/c".into()];
        desk.browser.favourites = vec!["tile514".into()];
        desk.keys.insert(commands::Do::Play, "F5".into());
        desk.keys.insert(commands::Do::Hide, String::new());
        let set = Settings {
            size: [1280.0, 720.0],
            full: true,
            grey_letters: false,
        };
        let words = write(&desk, &set);
        let mut back = Desk::default();
        let got = read(
            &(words + "letters NaN\ngrid_size 7\nsplit_down 9\nnonsense\n"),
            &mut back,
        );
        assert!(back.dark && got.full && got.size == [1280.0, 720.0]);
        assert_eq!(
            (back.letters, back.grid.size, back.split[1]),
            (1.5, 16, 0.9)
        );
        assert_eq!(back.recent, desk.recent);
        assert_eq!(back.browser.favourites, desk.browser.favourites);
        assert_eq!(
            (back.key(commands::Do::Play), back.key(commands::Do::Hide)),
            ("F5", "")
        );
    }

    #[test]
    fn saving_keeps_what_was_there() {
        let folder = folder("save");
        let (file, copies) = (folder.join("plan.txt"), folder.join("copies"));
        save(&file, b"one", &copies).unwrap();
        assert!(!copies.exists(), "nothing to keep yet");
        save(&file, b"two", &copies).unwrap();
        save(&file, b"two", &copies).unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"two");
        let kept: Vec<_> = fs::read_dir(&copies)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(fs::read(&kept[0]).unwrap(), b"one");
        assert_eq!(
            fs::read_dir(&folder).unwrap().count(),
            2,
            "no half file stays"
        );
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_save_that_cannot_be_written_leaves_the_old_file() {
        let folder = folder("fail");
        let file = folder.join("plan.txt");
        fs::write(&file, b"one").unwrap();
        let blocked = folder.join("blocked");
        fs::write(&blocked, b"").unwrap();
        assert!(save(&file, b"two", &blocked).is_err());
        assert_eq!(fs::read(&file).unwrap(), b"one");
        fs::remove_dir_all(folder).unwrap();
    }
}
