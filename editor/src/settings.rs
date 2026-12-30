use crate::commands;
use crate::desk::Desk;
use crate::keys;
use crate::look::Theme;
use crate::tools::magnet::Snap;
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

pub fn kept(file: &Path) -> String {
    let Ok(bytes) = fs::read(file) else {
        return String::new();
    };
    String::from_utf8(bytes).unwrap_or_else(|odd| {
        let _ = fs::rename(file, file.with_extension("old.txt"));
        String::from_utf8_lossy(odd.as_bytes()).into_owned()
    })
}

pub fn start(words: &str, desk: &mut Desk) -> Settings {
    desk.first.asks = true;
    desk.first.old = !words.is_empty();
    if words.is_empty() {
        desk.theme = Theme::Sandstone;
    }
    read(words, desk)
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
            ("separate", _) => desk.play.separate = yes,
            ("look", _) => {
                if let Some(theme) = Theme::named(value) {
                    desk.theme = theme;
                    desk.first.asks = false;
                }
            }
            ("tour", _) => desk.tour.done = value == "done",
            ("tour_at", _) => desk.tour.read(value),
            ("full", _) => out.full = yes,
            ("grey_letters", _) => out.grey_letters = yes,
            ("grid", _) => desk.grid.on = yes,
            ("snap", _) if !yes => desk.snap_to(Snap::Off),
            ("magnet", _) => {
                if let Some(to) = Snap::ALL.into_iter().find(|s| s.word() == value) {
                    desk.snap_to(to);
                }
            }
            ("lock", _) => desk.lock = yes,
            ("grid_3d", _) => desk.grid3 = yes,
            ("arrows", _) => desk.arrows = yes,
            ("letters", Some(v)) => desk.letters = v.clamp(0.5, 4.0),
            ("wide", Some(v)) => out.size[0] = v.clamp(400.0, 16000.0),
            ("high", Some(v)) => out.size[1] = v.clamp(300.0, 16000.0),
            ("split_across", Some(v)) => desk.split[0] = v.clamp(0.1, 0.9),
            ("split_down", Some(v)) => desk.split[1] = v.clamp(0.1, 0.9),
            ("toolbox", _) => desk.windows.toolbox = yes,
            ("explorer", _) => desk.windows.explorer = yes,
            ("properties", _) => desk.windows.properties = yes,
            ("dock", _) => desk.windows.dock = Some(yes),
            ("toolbox_wide", Some(v)) => desk.windows.wide[0] = Some(v.clamp(150.0, 460.0)),
            ("side_wide", Some(v)) => desk.windows.wide[1] = Some(v.clamp(150.0, 520.0)),
            ("split_views", Some(v)) => desk.windows.split = v.clamp(0.15, 0.85),
            ("split_side", Some(v)) => desk.windows.part = v.clamp(0.15, 0.8),
            ("play_from_start", _) => desk.windows.from_start = yes,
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
        "dark {}\nfull {}\ngrey_letters {}\ngrid {}\nmagnet {}\nlock {}\ngrid_3d {}\narrows {}\n",
        yes(desk.dark),
        yes(set.full),
        yes(set.grey_letters),
        yes(desk.grid.on),
        desk.snaps().word(),
        yes(desk.lock),
        yes(desk.grid3),
        yes(desk.arrows),
    );
    out += &format!(
        "letters {}\nwide {}\nhigh {}\nsplit_across {}\nsplit_down {}\ngrid_size {}\n",
        desk.letters, set.size[0], set.size[1], desk.split[0], desk.split[1], desk.grid.size
    );
    if desk.play.separate {
        out += "separate yes\n";
    }
    let windows = &desk.windows;
    out += &format!(
        "toolbox {}\nexplorer {}\nproperties {}\nplay_from_start {}\nsplit_views {}\nsplit_side {}\n",
        yes(windows.toolbox),
        yes(windows.explorer),
        yes(windows.properties),
        yes(windows.from_start),
        windows.split,
        windows.part,
    );
    if let Some(open) = windows.dock {
        out += &format!("dock {}\n", yes(open));
    }
    for (name, wide) in ["toolbox_wide", "side_wide"].iter().zip(windows.wide) {
        if let Some(wide) = wide {
            out += &format!("{name} {wide}\n");
        }
    }
    if !desk.first.asks || desk.first.taken {
        out += &format!("look {}\n", desk.theme.word());
    }
    if desk.tour.done {
        out += "tour done\n";
    }
    if let Some(words) = desk.tour.write() {
        out += &format!("tour_at {words}\n");
    }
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

#[cfg(unix)]
pub fn identity(file: &fs::File) -> io::Result<[u64; 2]> {
    use std::os::unix::fs::MetadataExt;
    let info = file.metadata()?;
    Ok([info.dev(), info.ino()])
}

#[cfg(windows)]
pub fn identity(file: &fs::File) -> io::Result<[u64; 2]> {
    use std::os::windows::io::{AsRawHandle, RawHandle};
    #[repr(C)]
    #[derive(Default)]
    struct Info {
        attributes: u32,
        times: [u32; 6],
        volume: u32,
        size: [u32; 2],
        links: u32,
        high: u32,
        low: u32,
    }
    unsafe extern "system" {
        fn GetFileInformationByHandle(file: RawHandle, info: *mut Info) -> i32;
    }
    let mut info = Info::default();
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &raw mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok([
        u64::from(info.volume),
        u64::from(info.high) << 32 | u64::from(info.low),
    ])
}

fn record(rescue: &Path, part: &Path, file: &fs::File) -> io::Result<PathBuf> {
    let value = (part, identity(file)?, file.metadata()?.created()?);
    let path = rescue.join(format!("saving-{}", std::process::id()));
    fs::create_dir_all(rescue)?;
    let mut note = fs::File::create_new(&path)?;
    serde_json::to_writer(&mut note, &value)?;
    Ok(path)
}

pub fn clean_part(note: &Path) {
    let Some(pid) = note
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.strip_prefix("saving-"))
        .and_then(|s| s.parse::<u32>().ok())
    else {
        return;
    };
    let Ok(data) = fs::read(note) else { return };
    let Ok((part, saved, created)) =
        serde_json::from_slice::<(PathBuf, [u64; 2], SystemTime)>(&data)
    else {
        return;
    };
    let suffix = format!(".{pid}.part");
    if !part.is_absolute()
        || !part
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.starts_with('.') && s.ends_with(&suffix))
    {
        return;
    }
    if part.symlink_metadata().is_ok_and(|m| m.is_file()) {
        let Ok(file) = fs::File::options().read(true).write(true).open(&part) else {
            return;
        };
        if file.try_lock().is_err() {
            return;
        }
        if identity(&file).ok() == Some(saved)
            && file.metadata().and_then(|m| m.created()).ok() == Some(created)
        {
            let _ = fs::remove_file(part);
        }
    }
    let _ = fs::remove_file(note);
}

pub fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_part(path, bytes, None)
}

pub fn create(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use io::Write;
    let mut file = fs::File::create_new(path)?;
    if let Err(why) = file.write_all(bytes).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(why);
    }
    Ok(())
}

fn write_part(path: &Path, bytes: &[u8], rescue: Option<&Path>) -> io::Result<()> {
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
    let mut file = fs::File::create_new(&part)?;
    let mut note = None;
    let done = (|| {
        file.try_lock()?;
        note = rescue.and_then(|dir| record(dir, &part, &file).ok());
        file.write_all(bytes)?;
        file.sync_all()?;
        if let Ok(old) = fs::metadata(path) {
            fs::set_permissions(&part, old.permissions())?;
        }
        fs::rename(&part, path)
    })();
    if let Some(note) = note {
        let _ = fs::remove_file(note);
    }
    if done.is_err() {
        let _ = fs::remove_file(&part);
    }
    done
}

pub fn save(path: &Path, bytes: &[u8], copies: &Path) -> io::Result<()> {
    store(path, Some(bytes), copies, None, |_| Ok(None))
}

pub fn remove(path: &Path, copies: &Path) -> io::Result<()> {
    store(path, None, copies, None, |_| Ok(None))
}

pub fn store(
    path: &Path,
    bytes: Option<&[u8]>,
    copies: &Path,
    rescue: Option<&Path>,
    fallback: impl FnOnce(&io::Error) -> io::Result<Option<PathBuf>>,
) -> io::Result<()> {
    match fs::read(path) {
        Ok(old) if Some(old.as_slice()) == bytes => return Ok(()),
        Ok(old) => {
            if let Err(why) = keep(path, &old, copies) {
                let Some(other) = fallback(&why)? else {
                    return Err(io::Error::new(
                        why.kind(),
                        format!("cannot keep a copy in {}: {why}", copies.display()),
                    ));
                };
                keep(path, &old, &other)?;
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            if bytes.is_none() {
                return Ok(());
            }
        }
        Err(e) => return Err(e),
    }
    match bytes {
        Some(data) => write_part(path, data, rescue),
        None => fs::remove_file(path),
    }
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

    #[test]
    fn settings_that_cannot_be_read_are_set_aside_and_used_as_far_as_they_go() {
        let folder = std::env::temp_dir().join(format!("quarry-kept-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("settings.txt");
        assert_eq!(kept(&file), "");
        fs::write(&file, b"look inside\nauthor \xff\xfe\n").unwrap();
        assert!(kept(&file).starts_with("look inside\n"));
        assert!(!file.exists() && folder.join("settings.old.txt").is_file());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn cleanup_follows_the_recorded_part_even_after_the_link_changes() {
        use std::os::unix::fs::symlink;
        let pid = std::process::id();
        let root = std::env::temp_dir().join(format!("quarry-saving-{pid}"));
        let rescue = root.join("rescue");
        let link = root.join("plan.json");
        let real = root.join("real");
        fs::create_dir_all(&real).unwrap();
        let target = real.join("p.json");
        fs::write(&target, "{}").unwrap();
        symlink(&target, &link).unwrap();
        let part = link
            .canonicalize()
            .unwrap()
            .with_file_name(format!(".p.json.{pid}.part"));
        let other = root.join(format!(".plan.json.{pid}.part"));
        fs::write(&other, "{").unwrap();
        let writer = fs::File::create_new(&part).unwrap();
        writer.try_lock().unwrap();
        let note = record(&rescue, &part, &writer).unwrap();
        fs::remove_file(&link).unwrap();
        symlink("another.json", &link).unwrap();
        clean_part(&note);
        assert!(part.exists() && other.exists() && note.exists());
        drop(writer);
        clean_part(&note);
        assert!(!part.exists() && other.exists());
        let file = fs::File::create_new(&part).unwrap();
        let note = record(&rescue, &part, &file).unwrap();
        fs::rename(&part, real.join("moved")).unwrap();
        fs::write(&part, "").unwrap();
        clean_part(&note);
        assert!(part.exists() && other.exists());
        fs::remove_dir_all(root).unwrap();
    }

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
    fn the_choice_of_a_look_comes_once_and_old_settings_stay() {
        let mut new = Desk::default();
        let set = start("", &mut new);
        assert!(new.first.asks && !new.first.old);
        assert_eq!(new.theme, Theme::Sandstone);
        assert!(!write(&new, &set).contains("look "));

        let mut old = Desk::default();
        let set = start("dark yes\ngrid_size 16\nkey map.play F5\n", &mut old);
        assert!(old.first.asks && old.first.old && old.dark);
        assert_eq!((old.theme, old.grid.size), (Theme::Classic, 16));
        old.theme = Theme::Sandstone;
        old.first.asks = false;
        old.tour.done = true;
        let words = write(&old, &set);
        assert!(words.contains("look sandstone\n") && words.contains("dark yes\n"));

        let mut again = Desk::default();
        start(&words, &mut again);
        assert!(!again.first.asks && again.dark && again.tour.done);
        assert_eq!(again.theme, Theme::Sandstone);
        assert_eq!(again.key(commands::Do::Play), "F5");

        let mut odd = Desk::default();
        start("look purple\n", &mut odd);
        assert!(odd.first.asks && odd.theme == Theme::Classic);
        assert!(!Desk::default().first.asks);
    }

    #[test]
    fn a_closed_window_stays_closed_and_its_widths_come_back() {
        let set = read("", &mut Desk::default());
        let mut desk = Desk::default();
        assert!(!write(&desk, &set).contains("dock "));
        desk.windows.explorer = false;
        desk.windows.dock = Some(false);
        desk.windows.wide = [Some(260.0), None];
        desk.windows.from_start = false;
        let mut back = Desk::default();
        read(&write(&desk, &set), &mut back);
        let new = &back.windows;
        assert!(new.toolbox && !new.explorer && new.properties && !new.from_start);
        assert_eq!((new.dock, new.wide), (Some(false), [Some(260.0), None]));
    }

    #[test]
    fn the_magnet_comes_back_and_the_old_word_still_counts() {
        let set = read("", &mut Desk::default());
        for to in Snap::ALL {
            let mut desk = Desk::default();
            desk.snap_to(to);
            let mut back = Desk::default();
            read(&write(&desk, &set), &mut back);
            assert_eq!(back.snaps(), to);
        }
        for (words, to) in [
            ("", Snap::Parts),
            ("snap yes\n", Snap::Parts),
            ("snap no\n", Snap::Off),
            ("magnet nonsense\n", Snap::Parts),
        ] {
            let mut desk = Desk::default();
            read(words, &mut desk);
            assert_eq!(desk.snaps(), to, "{words}");
        }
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
