use std::env;
use std::path::{Path, PathBuf};

pub const NONE: &str = "Neither Foehn nor Wine was found, so the game cannot be started here.";

#[derive(Default)]
pub struct Host {
    pub foehn: Option<PathBuf>,
    pub wine: Option<PathBuf>,
    pub prefix: Option<PathBuf>,
}

#[derive(Clone)]
pub struct Start {
    pub name: &'static str,
    pub command: Vec<String>,
    pub set: Vec<String>,
}

fn on_path(name: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

fn beside() -> Option<PathBuf> {
    let own = env::current_exe().ok()?.parent()?.join("foehn");
    own.is_file().then_some(own)
}

impl Host {
    pub fn starts(&self, game: &Path, work: &Path, silent: bool) -> Result<Vec<Start>, String> {
        let exe = game.join("Zortch.exe").display().to_string();
        let chosen = self.foehn.is_some() || self.wine.is_some();
        let found = |name: &str| (!chosen).then(|| on_path(name)).flatten();
        let sound = |driver: &str| {
            let drivers = env::var("ALSOFT_DRIVERS").unwrap_or_else(|_| driver.to_owned());
            silent.then(|| format!("ALSOFT_DRIVERS={drivers}"))
        };
        if cfg!(windows) {
            return Ok(vec![Start {
                name: "Windows",
                command: vec![exe],
                set: sound("wave").into_iter().collect(),
            }]);
        }
        let mut out = Vec::new();
        let foehn = self.foehn.clone();
        if let Some(foehn) =
            foehn.or_else(|| if chosen { None } else { beside() }.or(found("foehn")))
        {
            out.push(Start {
                name: "Foehn",
                command: vec![foehn.display().to_string(), exe.clone()],
                set: sound("null").into_iter().collect(),
            });
        }
        if let Some(wine) = self.wine.clone().or_else(|| found("wine")) {
            let prefix = self
                .prefix
                .clone()
                .or_else(|| env::var_os("WINEPREFIX").map(PathBuf::from))
                .unwrap_or_else(|| work.join(".wine"));
            std::fs::create_dir_all(&prefix)
                .map_err(|e| format!("Cannot create the Wine folder: {e}"))?;
            let mut set: Vec<String> = sound("wave").into_iter().collect();
            set.extend([
                format!("WINEPREFIX={}", prefix.display()),
                "WINEDLLOVERRIDES=mscoree,mshtml=;winemenubuilder.exe,winedbg.exe=d".to_owned(),
                "WINEDEBUG=err+all,fixme-all".to_owned(),
            ]);
            out.push(Start {
                name: "Wine",
                command: vec![wine.display().to_string(), exe],
                set,
            });
        }
        if out.is_empty() {
            return Err(NONE.into());
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_is_silent_and_an_author_hears_the_game() {
        let host = Host {
            foehn: Some("foehn".into()),
            wine: Some("wine".into()),
            prefix: Some(env::temp_dir()),
        };
        let sound = |silent| -> Vec<(&str, Option<String>)> {
            let starts = host.starts(Path::new("game"), &env::temp_dir(), silent);
            starts
                .unwrap_or_default()
                .into_iter()
                .map(|s| {
                    let own = s.set.into_iter().find(|v| v.starts_with("ALSOFT_DRIVERS="));
                    (s.name, own)
                })
                .collect()
        };
        assert_eq!(sound(false), [("Foehn", None), ("Wine", None)]);
        if env::var_os("ALSOFT_DRIVERS").is_none() {
            let own = |driver: &str| Some(format!("ALSOFT_DRIVERS={driver}"));
            assert_eq!(sound(true), [("Foehn", own("null")), ("Wine", own("wave"))]);
        }
    }
}
