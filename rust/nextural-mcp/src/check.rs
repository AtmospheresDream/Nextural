use crate::maps;
use crate::workspace::Workspace;
use serde_json::{Value, json};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;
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

fn loader_check(checker: &Path, w: &Workspace, id: &str) -> Result<(bool, Vec<String>), String> {
    let mut child = Command::new(checker)
        .arg(w.dir(id)?)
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
        .replace(&format!("{}/", w.work.join(id).display()), "")
        .replace(&format!("{}/", w.work.display()), "");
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

pub fn check(
    w: &Workspace,
    given: Option<&PathBuf>,
    id: &str,
    cancel: &AtomicBool,
) -> Result<Value, String> {
    let checker = checker(given).ok_or(
        "The checker program nextural-check is not beside this server. Run the installer of Nextural again, it puts both there.",
    )?;
    let files = w.files(id)?;
    let (mut good, mut problems) = loader_check(&checker, w, id)?;
    let mut warnings = Vec::new();
    if let Ok(summary) = w.summary(id) {
        let made_in_play = |map: &String| {
            let mut endless = summary.campaigns.iter().filter(|c| c.endless);
            endless.any(|c| c.episodes.iter().any(|(_, maps)| maps.contains(map)))
        };
        for (map, dir) in summary.maps.iter().filter(|(map, _)| !made_in_play(map)) {
            let wanted = format!("{dir}/map.mdx4");
            if !files.iter().any(|(f, _)| f.eq_ignore_ascii_case(&wanted)) {
                problems.retain(|l| !l.ends_with(&format!(", {wanted} is missing")));
                problems.push(format!(
                    "{wanted}: the campaign lists the map {map}, but it has no map file. Make it with build_map."
                ));
                good = false;
                continue;
            }
            let found = maps::check(w, id, dir, cancel)
                .unwrap_or_else(|e| json!({"problems": [format!("{dir}: {e}")]}));
            let lines = |name: &str| {
                let all = found.get(name).and_then(Value::as_array);
                all.into_iter()
                    .flatten()
                    .filter_map(|l| Some(l.as_str()?.to_owned()))
            };
            good &= lines("problems").next().is_none();
            problems.extend(lines("problems"));
            warnings.extend(lines("warnings"));
        }
    }
    Ok(
        json!({"mod": id, "passed": good, "problems": problems, "warnings": warnings, "files": files.len()}),
    )
}
