use crate::system::real_path;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const GAME: &str = "steamapps/common/Zortch";
const LIBRARIES: &str = "steamapps/libraryfolders.vdf";
const PROGRAM: &str = "Zortch.exe";

fn libraries(list: &str) -> Vec<PathBuf> {
    list.lines()
        .filter_map(|line| {
            let mut words = line.trim().strip_prefix("\"path\"")?.trim().chars();
            (words.next()? == '"' && words.next_back()? == '"').then_some(words.as_str())
        })
        .map(|path| PathBuf::from(path.replace("\\\\", "\\")))
        .collect()
}

#[cfg(windows)]
fn local(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    use std::path::{Component, Prefix};

    unsafe extern "system" {
        fn GetDriveTypeW(root: *const u16) -> u32;
    }
    const FIXED: u32 = 3;
    const REPARSE_POINT: u32 = 0x400;
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return false;
    };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
        return false;
    };
    let root = [u16::from(letter), b':' as u16, b'\\' as u16, 0];
    if !path.has_root() || unsafe { GetDriveTypeW(root.as_ptr()) } != FIXED {
        return false;
    }
    let mut at = PathBuf::from(prefix.as_os_str());
    for part in parts {
        at.push(part);
        if !fs::symlink_metadata(&at).is_ok_and(|m| m.file_attributes() & REPARSE_POINT == 0) {
            return false;
        }
    }
    true
}

#[cfg(unix)]
fn local(path: &Path) -> bool {
    path.is_absolute() && !path.as_os_str().as_encoded_bytes().starts_with(b"//")
}

fn steam_games(steam: &[PathBuf], mut visit: impl FnMut(&Path)) {
    for steam in steam {
        visit(&steam.join(GAME));
        let list = steam.join(LIBRARIES);
        if local(&list)
            && list.is_file()
            && let Ok(more) = fs::read_to_string(list)
        {
            for library in libraries(&more) {
                visit(&library.join(GAME));
            }
        }
    }
}

#[cfg(unix)]
fn search(visit: impl FnMut(&Path)) {
    const PLACES: [&str; 4] = [
        ".local/share/Steam",
        ".steam/steam",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam",
        "snap/steam/common/.local/share/Steam",
    ];
    let home = env::home_dir().unwrap_or_default();
    steam_games(&PLACES.map(|place| home.join(place)), visit);
}

#[cfg(any(windows, test))]
fn steam_path(value: &[u16], bytes: u32) -> Option<PathBuf> {
    if !bytes.is_multiple_of(2) {
        return None;
    }
    let value = value.get(..bytes as usize / 2)?.strip_suffix(&[0])?;
    if value.is_empty() || value.contains(&0) {
        return None;
    }
    Some(String::from_utf16(value).ok()?.into())
}

#[cfg(windows)]
fn registered() -> Option<PathBuf> {
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(
            key: isize,
            path: *const u16,
            name: *const u16,
            flags: u32,
            kind: *mut u32,
            data: *mut u16,
            bytes: *mut u32,
        ) -> i32;
    }
    const CURRENT_USER: isize = 0x80000001u32 as i32 as isize;
    const REG_SZ: u32 = 2;
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let mut value = vec![0u16; 32768];
    let mut bytes = (value.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            CURRENT_USER,
            wide(r"Software\Valve\Steam").as_ptr(),
            wide("SteamPath").as_ptr(),
            REG_SZ,
            std::ptr::null_mut(),
            value.as_mut_ptr(),
            &raw mut bytes,
        )
    };
    (status == 0).then(|| steam_path(&value, bytes)).flatten()
}

#[cfg(any(windows, test))]
fn windows_games(
    here: Option<&Path>,
    registered: Option<PathBuf>,
    dir: impl Fn(&str) -> Option<PathBuf>,
    mut visit: impl FnMut(&Path),
) {
    let above = here.and_then(Path::parent);
    if let Some(here) = here {
        visit(here);
        if let Some(parent) = above {
            visit(parent);
        }
        let last = here.join("folder.txt");
        if local(&last)
            && fs::metadata(&last).is_ok_and(|m| m.is_file() && m.len() <= 65536)
            && let Ok(text) = fs::read_to_string(last)
            && let Some(line) = text.lines().next()
        {
            visit(Path::new(line.trim().trim_matches('"')));
        }
    }
    let programs: Vec<_> = ["ProgramFiles", "ProgramFiles(x86)"]
        .into_iter()
        .filter_map(&dir)
        .collect();
    let steam: Vec<_> = registered
        .into_iter()
        .chain(programs.iter().map(|base| base.join("Steam")))
        .collect();
    steam_games(&steam, &mut visit);
    if let Some(parent) = above {
        visit(&parent.join("Zortch"));
    }
    if let Some(user) = dir("USERPROFILE") {
        visit(&user.join("Desktop/Zortch"));
    }
    if let Some(mut drive) = dir("SystemDrive") {
        if !drive.has_root() {
            drive.push(std::path::MAIN_SEPARATOR_STR);
        }
        visit(&drive.join("Zortch"));
        visit(&drive.join("Games/Zortch"));
    }
    for base in programs {
        visit(&base.join("Zortch"));
    }
}

#[cfg(windows)]
fn search(visit: impl FnMut(&Path)) {
    let exe = env::current_exe().ok();
    windows_games(
        exe.as_deref().and_then(Path::parent),
        registered(),
        |key| {
            env::var_os(key)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        },
        visit,
    );
}

fn collect(search: impl FnOnce(&mut dyn FnMut(&Path)) + Send + 'static) -> Vec<PathBuf> {
    let (send, receive) = mpsc::channel();
    let until = Instant::now() + Duration::from_millis(250);
    let _ = std::thread::Builder::new().spawn(move || {
        search(&mut |path| {
            if Instant::now() < until
                && local(&path.join(PROGRAM))
                && let Ok(game) = folder(path)
            {
                let _ = send.send(game);
            }
        });
    });
    let mut found = Vec::new();
    while let Ok(game) = receive.recv_timeout(until.saturating_duration_since(Instant::now())) {
        if !found.contains(&game) {
            found.push(game);
        }
    }
    found
}

pub fn games() -> Vec<PathBuf> {
    collect(|visit| search(visit))
}

pub fn folder(path: &Path) -> Result<PathBuf, String> {
    if !path.join(PROGRAM).is_file() {
        return Err(format!("There is no {PROGRAM} in {}.", path.display()));
    }
    real_path(path).map_err(|e| e.to_string())
}

pub fn near(path: &Path) -> Result<PathBuf, String> {
    let below = ["", "Zortch", "common/Zortch", GAME];
    let found = below.iter().find_map(|b| folder(&path.join(b)).ok());
    let above = || {
        path.ancestors()
            .skip(1)
            .take(3)
            .find_map(|p| folder(p).ok())
    };
    found.or_else(above).ok_or_else(|| {
        format!(
            "Zortch is not in {}. Choose the folder that has {PROGRAM} in it.",
            path.display()
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_beside_the_game_is_good_enough() {
        let root = crate::files::bench("near-game");
        let game = root.0.join("steamapps/common/Zortch");
        assert!(fs::create_dir_all(game.join("maps")).is_ok());
        assert!(near(&root.0).is_err_and(|why| why.contains(PROGRAM)));
        assert!(fs::write(game.join(PROGRAM), "x").is_ok());
        let real = real_path(&game).unwrap_or_default();
        for place in ["", "steamapps", "steamapps/common"] {
            assert_eq!(near(&root.0.join(place)).as_ref(), Ok(&real), "{place}");
        }
        for place in [game.clone(), game.join("maps")] {
            assert_eq!(near(&place).as_ref(), Ok(&real));
        }
    }

    #[test]
    fn the_registry_gives_the_path_in_wide_letters() {
        let value = [
            67, 58, 92, 83, 116, 233, 97, 109, 32, 252, 92, 26481, 20140, 0, 55,
        ];
        assert_eq!(steam_path(&value, 28), Some(r"C:\Stéam ü\東京".into()));
        for bytes in [0, 25, 26, 30, 32] {
            assert_eq!(steam_path(&value, bytes), None);
        }
    }

    #[test]
    fn a_stalled_library_does_not_hold_up_the_others_already_found() {
        let root = crate::files::bench("slow-library");
        assert!(fs::write(root.0.join(PROGRAM), "x").is_ok());
        let game = root.0.clone();
        let (resume, wait) = mpsc::channel();
        let found = collect(move |visit| {
            visit(&game);
            let _ = wait.recv_timeout(Duration::from_secs(5));
        });
        assert!(resume.send(()).is_ok());
        assert_eq!(found, [real_path(&root.0).unwrap_or_default()]);
    }

    #[test]
    fn windows_looks_in_the_installers_order() {
        let root = crate::files::bench("windows-games");
        let at = |name: &str| root.0.join(name);
        let here = at("Tools/Quarry");
        let registry = at("Steam");
        let places = [
            here.clone(),
            at("Tools"),
            at("Last choice"),
            registry.join(GAME),
            at("Library").join(GAME),
            at("ProgramFiles/Steam").join(GAME),
            at("ProgramFiles(x86)/Steam").join(GAME),
            at("Tools/Zortch"),
            at("USERPROFILE/Desktop/Zortch"),
            at("SystemDrive/Zortch"),
            at("SystemDrive/Games/Zortch"),
            at("ProgramFiles/Zortch"),
            at("ProgramFiles(x86)/Zortch"),
        ];
        for place in &places {
            assert!(fs::create_dir_all(place).is_ok());
        }
        let find = || {
            let here = here.clone();
            let registry = registry.clone();
            let base = root.0.clone();
            collect(move |visit| {
                windows_games(
                    Some(&here),
                    Some(registry),
                    |key| Some(base.join(key)),
                    visit,
                )
            })
        };
        assert!(find().is_empty());
        for place in &places {
            assert!(fs::write(place.join(PROGRAM), "x").is_ok());
        }
        let last = format!("\"{}\"\r\n", at("Last choice").display());
        assert!(fs::write(here.join("folder.txt"), last).is_ok());
        let extra = format!("\"path\" \"{}\"", at("Library").display());
        assert!(fs::write(registry.join(LIBRARIES), extra).is_ok());
        assert_eq!(find(), places.map(|p| real_path(&p).unwrap_or_default()));
    }

    #[test]
    fn program_files_alone_is_enough_on_32_bit_windows() {
        let root = crate::files::bench("one-program-files");
        let game = root.0.join("Steam").join(GAME);
        assert!(fs::create_dir_all(&game).is_ok());
        assert!(fs::write(game.join(PROGRAM), "x").is_ok());
        assert!(fs::create_dir_all(root.0.join("Zortch").join(PROGRAM)).is_ok());
        let base = root.0.clone();
        let found = collect(move |visit| {
            windows_games(
                None,
                None,
                |key| (key == "ProgramFiles").then(|| base.clone()),
                visit,
            )
        });
        assert_eq!(found, [real_path(&game).unwrap_or_default()]);
        for remote in [r"\\server\games", r"\\?\UNC\server\games", "//server/games"] {
            assert!(!local(Path::new(remote)));
        }
    }

    #[test]
    fn the_game_is_found_in_every_library() {
        let games_of = |steam: &[PathBuf]| {
            let steam = steam.to_vec();
            collect(move |visit| steam_games(&steam, visit))
        };
        let root = crate::files::bench("games");
        let (first, second) = (root.0.join("Steam"), root.0.join("Big Disk"));
        for library in [&first, &second] {
            assert!(fs::create_dir_all(library.join(GAME)).is_ok());
        }
        assert!(games_of(std::slice::from_ref(&first)).is_empty());
        let list = format!(
            "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t\t\"label\"\t\t\"\"\n\t}}\n}}\n",
            first.display(),
            second.display()
        );
        assert!(fs::write(first.join(LIBRARIES), list).is_ok());
        assert!(fs::write(second.join(GAME).join(PROGRAM), "x").is_ok());
        let found = games_of(&[first.clone(), first.clone()]);
        assert_eq!(found, [real_path(&second.join(GAME)).unwrap_or_default()]);
        assert!(fs::write(first.join(GAME).join(PROGRAM), "x").is_ok());
        assert_eq!(games_of(&[first]).len(), 2);
        assert_eq!(
            libraries("\"path\"\t\t\"D:\\\\Spiele\\\\Steam\"\n\"path\"\n\"label\" \"path\"\n"),
            [PathBuf::from("D:\\Spiele\\Steam")]
        );
    }
}
