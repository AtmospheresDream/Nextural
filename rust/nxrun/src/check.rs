use crate::system::unseen;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const LIMIT: Duration = Duration::from_secs(60);
const OUTPUT_MAX: u64 = 64 * 1024;

pub fn checker(given: Option<&PathBuf>) -> Option<PathBuf> {
    let beside = || {
        Some(
            std::env::current_exe()
                .ok()?
                .parent()?
                .join(format!("nextural-check{}", std::env::consts::EXE_SUFFIX)),
        )
    };
    given.cloned().or_else(beside).filter(|p| p.is_file())
}

pub fn look(checker: &Path, folder: &Path) -> Result<(bool, Vec<String>), String> {
    let mut child = unseen(&mut Command::new(checker))
        .arg(folder)
        .env_clear()
        .envs(std::env::var_os("SystemRoot").map(|v| ("SystemRoot", v)))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Cannot start the checker: {e}"))?;
    let errors = child.stderr.take();
    let reader = std::thread::spawn(move || {
        let mut text = Vec::new();
        if let Some(errors) = errors {
            let mut errors = errors.take(OUTPUT_MAX);
            let _ = errors.read_to_end(&mut text);
            let _ = std::io::copy(&mut errors.into_inner(), &mut std::io::sink());
        }
        text
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if started.elapsed() < LIMIT => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let text = reader.join().unwrap_or_default();
    let text = String::from_utf8_lossy(&text)
        .replace(&format!("{}/", folder.display()), "")
        .replace(
            &format!("{}/", folder.parent().unwrap_or(folder).display()),
            "",
        );
    let lines = text
        .lines()
        .map(|l| l.chars().filter(|c| !c.is_control()).collect())
        .take(200)
        .collect();
    let status = status.ok_or("The checker took more than a minute and was stopped.")?;
    match status.code() {
        Some(0) => Ok((true, lines)),
        Some(1) => Ok((false, lines)),
        _ => Err("The checker crashed on this mod.".into()),
    }
}
