use crate::system::real_path;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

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

fn games_of(steam: &[PathBuf]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for steam in steam {
        let more = fs::read_to_string(steam.join(LIBRARIES)).unwrap_or_default();
        for library in [steam.clone()].into_iter().chain(libraries(&more)) {
            if let Ok(game) = folder(&library.join(GAME))
                && !found.contains(&game)
            {
                found.push(game);
            }
        }
    }
    found
}

#[cfg(unix)]
fn steam() -> Vec<PathBuf> {
    const PLACES: [&str; 4] = [
        ".local/share/Steam",
        ".steam/steam",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam",
        "snap/steam/common/.local/share/Steam",
    ];
    let home = env::home_dir().unwrap_or_default();
    PLACES.iter().map(|place| home.join(place)).collect()
}

#[cfg(windows)]
fn steam() -> Vec<PathBuf> {
    let system = env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_owned());
    let mut ask = std::process::Command::new(Path::new(&system).join(r"System32\reg.exe"));
    let told = crate::system::unseen(&mut ask)
        .args(["query", r"HKCU\Software\Valve\Steam", "/v", "SteamPath"])
        .output();
    let told = told.map_or_else(
        |_| String::new(),
        |out| String::from_utf8_lossy(&out.stdout).into_owned(),
    );
    let chosen = told
        .lines()
        .filter_map(|line| line.split_once("REG_SZ"))
        .map(|(_, path)| PathBuf::from(path.trim()));
    let usual = ["ProgramFiles(x86)", "ProgramFiles"]
        .into_iter()
        .filter_map(env::var_os)
        .map(|dir| PathBuf::from(dir).join("Steam"));
    chosen.chain(usual).collect()
}

pub fn games() -> Vec<PathBuf> {
    games_of(&steam())
}

pub fn folder(path: &Path) -> Result<PathBuf, String> {
    if !path.join(PROGRAM).is_file() {
        return Err(format!("There is no {PROGRAM} in {}.", path.display()));
    }
    real_path(path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_is_found_in_every_library() {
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
