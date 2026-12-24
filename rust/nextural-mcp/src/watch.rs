use crate::pilot;
use crate::system;
#[cfg(windows)]
pub use crate::system::game_open;
#[cfg(windows)]
use crate::system::{marked, stop};
use crate::workspace::{read_plain, write_atomic};
use serde_json::{Value, json};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

const MARK: &str = "NEXTURAL_RUN";
const SILENT: Duration = Duration::from_secs(90);
#[cfg(unix)]
const TERM: i32 = 15;
#[cfg(unix)]
const KILL: i32 = 9;
pub const SHOTS_MAX: u64 = 64;

pub fn shot_path(mods: &Path, n: u64) -> PathBuf {
    mods.join(format!("test_shot_{n}.bmp"))
}

struct Lock {
    file: File,
    path: PathBuf,
}

impl Lock {
    fn take(mods: &Path) -> Result<Self, String> {
        let path = mods.join("test_run.lock");
        for _ in 0..20 {
            let mut options = OpenOptions::new();
            options.read(true).write(true).create(true).truncate(false);
            let file = system::no_follow(&mut options)
                .open(&path)
                .map_err(|e| format!("Cannot use the mods folder: {e}"))?;
            if file.try_lock().is_err() {
                return Err("Another test run is using this game folder.".into());
            }
            let there = system::look(&path).map(|(_, known)| known);
            if there.is_some() && there == system::known(&file) {
                let mut lock = Self { file, path };
                lock.recover(mods)?;
                return Ok(lock);
            }
        }
        Err("Cannot lock the mods folder.".into())
    }

    fn recover(&mut self, mods: &Path) -> Result<(), String> {
        let mut text = String::new();
        let read = (&self.file).take(1 << 20).read_to_string(&mut text);
        read.map_err(|e| format!("Cannot read test_run.lock: {e}"))?;
        if let Ok(state) = serde_json::from_str::<Value>(&text) {
            if let Some(nonce) = state.get("run").and_then(Value::as_str) {
                stop(nonce, None);
            }
            restore(mods, &state)?;
            clear(mods);
        }
        self.keep("")
    }

    fn keep(&mut self, text: &str) -> Result<(), String> {
        self.file
            .set_len(0)
            .and_then(|()| self.file.rewind())
            .and_then(|()| self.file.write_all(text.as_bytes()))
            .and_then(|()| self.file.sync_all())
            .map_err(|e| format!("Cannot write test_run.lock: {e}"))
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn restore(mods: &Path, state: &Value) -> Result<(), String> {
    let put_back = |name: &str| match state.get(name).and_then(Value::as_str) {
        Some(text) => write_atomic(&mods.join(name), text.as_bytes()),
        None => match fs::remove_file(mods.join(name)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        },
    };
    let _ = fs::remove_file(mods.join("test_run.txt"));
    pilot::clear(mods);
    put_back("startup.lock")
        .and_then(|()| put_back("active.txt"))
        .map_err(|e| format!("Cannot put the player's active.txt back: {e}"))
}

fn clear(mods: &Path) {
    pilot::clear(mods);
    for n in 1..=SHOTS_MAX {
        let _ = fs::remove_file(shot_path(mods, n));
    }
}

pub fn recover(mods: &Path) {
    if mods.join("test_run.lock").exists()
        && let Err(e) = Lock::take(mods)
    {
        eprintln!("nextural-mcp: {e}");
    }
}

#[cfg(unix)]
fn processes() -> impl Iterator<Item = (i32, PathBuf)> {
    fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some((e.file_name().to_str()?.parse().ok()?, e.path())))
}

#[cfg(unix)]
fn has(path: &Path, text: &[u8]) -> bool {
    fs::read(path).is_ok_and(|d| d.windows(text.len()).any(|w| w == text))
}

#[cfg(unix)]
fn command_has(proc: &Path, end: &[u8]) -> bool {
    fs::read(proc.join("cmdline"))
        .is_ok_and(|d| d.split(|b| *b == 0).any(|word| word.ends_with(end)))
}

#[cfg(unix)]
fn is_game(proc: &Path) -> bool {
    command_has(proc, b"Zortch.exe")
}

#[cfg(unix)]
fn marked(nonce: &str) -> Vec<i32> {
    let mark = format!("{MARK}={nonce}\0");
    processes()
        .filter(|(_, p)| is_game(p) && has(&p.join("environ"), mark.as_bytes()))
        .map(|(pid, _)| pid)
        .collect()
}

#[cfg(unix)]
pub fn game_open(game: &Path) -> bool {
    let exe = game.join("Zortch.exe").display().to_string();
    processes().any(|(_, p)| {
        is_game(&p) && (has(&p.join("maps"), exe.as_bytes()) || command_has(&p, exe.as_bytes()))
    })
}

#[cfg(unix)]
#[allow(unsafe_code)]
fn signal(pid: i32, number: i32) {
    unsafe extern "C" {
        fn kill(pid: i32, signal: i32) -> i32;
    }
    if pid > 1 {
        unsafe { kill(pid, number) };
    }
}

#[cfg(unix)]
fn stop(nonce: &str, mut child: Option<&mut std::process::Child>) {
    for (number, tries) in [(TERM, 30), (KILL, 30)] {
        for pid in marked(nonce) {
            signal(pid, number);
        }
        for _ in 0..tries {
            let _ = child.as_mut().map(|c| c.try_wait());
            if marked(nonce).is_empty() {
                return;
            }
            sleep(Duration::from_millis(100));
        }
    }
}

fn text<'a>(job: &'a Value, name: &str) -> Result<&'a str, String> {
    job.get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("The run order has no {name}."))
}

fn list<'a>(job: &'a Value, name: &str) -> impl Iterator<Item = &'a str> {
    job.get(name)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

fn play(job: &Value, over: &AtomicBool, lock: &mut Lock) -> Result<Value, String> {
    let game = Path::new(text(job, "game")?);
    let mods = game.join("mods");
    let nonce = text(job, "run")?;
    let limit = Duration::from_secs(job.get("limit").and_then(Value::as_u64).unwrap_or(60));
    if game_open(game) {
        return Err("The game is already open from this folder. Close it, then run again.".into());
    }
    let keep = |name: &str| {
        read_plain(&mods.join(name), 1 << 20).map(|d| String::from_utf8_lossy(&d).into_owned())
    };
    let state = json!({
        "run": nonce,
        "active.txt": keep("active.txt"),
        "startup.lock": keep("startup.lock"),
    });
    lock.keep(&state.to_string())?;
    let result = launch(job, over, &mods, nonce, limit);
    restore(&mods, &state)?;
    lock.keep("")?;
    result
}

fn launch(
    job: &Value,
    over: &AtomicBool,
    mods: &Path,
    nonce: &str,
    limit: Duration,
) -> Result<Value, String> {
    let say = |e: std::io::Error| format!("Cannot prepare the run: {e}");
    let _ = fs::remove_file(mods.join("startup.lock"));
    let _ = fs::remove_file(mods.join("loader.log"));
    for id in list(job, "mods") {
        let _ = fs::remove_file(mods.join(id).join("log.txt"));
    }
    write_atomic(&mods.join("active.txt"), text(job, "active")?.as_bytes()).map_err(say)?;
    write_atomic(&mods.join("test_run.txt"), text(job, "plan")?.as_bytes()).map_err(say)?;
    let mut words = list(job, "command");
    let program = words.next().ok_or("The run order has no command.")?;
    let mut command = Command::new(program);
    command
        .args(words)
        .current_dir(text(job, "game")?)
        .env(MARK, nonce)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    system::own_group(&mut command);
    for name in list(job, "unset") {
        command.env_remove(name);
    }
    for pair in list(job, "set") {
        if let Some((name, value)) = pair.split_once('=') {
            command.env(name, value);
        }
    }
    let started = Instant::now();
    let mut child = command
        .spawn()
        .map_err(|e| format!("Cannot start {program}: {e}"))?;
    #[cfg(windows)]
    let _leash = system::leash(&child);
    let tail = Arc::new(Mutex::new(Vec::new()));
    if let Some(mut errors) = child.stderr.take() {
        let tail = Arc::clone(&tail);
        std::thread::spawn(move || {
            let mut part = [0; 4096];
            while let Ok(n @ 1..) = errors.read(&mut part) {
                if let Ok(mut tail) = tail.lock() {
                    tail.extend(part.iter().take(n));
                    let extra = tail.len().saturating_sub(8192);
                    tail.drain(..extra);
                }
            }
        });
    }
    let mut seen = cfg!(windows);
    let mut left = None;
    let ended = loop {
        if over.load(Ordering::Relaxed) {
            break "stopped";
        }
        let silent = started.elapsed() > SILENT && !mods.join("loader.log").exists();
        if silent || started.elapsed() > limit {
            break "time limit";
        }
        let playing = !marked(nonce).is_empty();
        seen |= playing;
        let gone = !matches!(child.try_wait(), Ok(None));
        if gone && !playing {
            let since: Instant = *left.get_or_insert_with(Instant::now);
            if since.elapsed() > Duration::from_secs(if seen { 1 } else { 5 }) {
                break "closed";
            }
        } else {
            left = None;
        }
        sleep(Duration::from_millis(200));
    };
    stop(nonce, Some(&mut child));
    if matches!(child.try_wait(), Ok(None)) {
        let _ = child.kill();
        let _ = child.wait();
    }
    let output = tail
        .lock()
        .map(|t| String::from_utf8_lossy(&t).into_owned())
        .unwrap_or_default();
    Ok(json!({
        "ended": ended,
        "seconds": started.elapsed().as_secs(),
        "output": output,
    }))
}

pub fn main() {
    let mut order = String::new();
    let _ = std::io::stdin().read_line(&mut order);
    let Ok(job) = serde_json::from_str::<Value>(&order) else {
        return;
    };
    let over = Arc::new(AtomicBool::new(false));
    let read = Arc::new(AtomicBool::new(false));
    {
        let (over, read) = (Arc::clone(&over), Arc::clone(&read));
        std::thread::spawn(move || {
            for _ in std::io::stdin().lines().map_while(Result::ok) {
                over.store(true, Ordering::Relaxed);
            }
            over.store(true, Ordering::Relaxed);
            read.store(true, Ordering::Relaxed);
        });
    }
    let mods = Path::new(text(&job, "game").unwrap_or_default()).join("mods");
    let mut lock = match Lock::take(&mods) {
        Ok(lock) => lock,
        Err(e) => {
            let _ = writeln!(std::io::stdout(), "{}", json!({"error": e}));
            return;
        }
    };
    clear(&mods);
    let answer = play(&job, &over, &mut lock).unwrap_or_else(|e| json!({"error": e}));
    if writeln!(std::io::stdout(), "{answer}").is_ok() {
        for _ in 0..150 {
            if read.load(Ordering::Relaxed) {
                break;
            }
            sleep(Duration::from_millis(100));
        }
    }
    clear(&mods);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_interrupted_run_is_put_right() {
        let mods = Path::new(env!("OUT_DIR")).join("recover");
        let _ = fs::remove_dir_all(&mods);
        assert!(fs::create_dir_all(&mods).is_ok());
        let put = |name: &str, text: &str| assert!(fs::write(mods.join(name), text).is_ok());
        let state = json!({"run": "none", "active.txt": "format = 1\n", "startup.lock": null});
        put("test_run.lock", &state.to_string());
        put("active.txt", "changed");
        put("startup.lock", "left");
        put("test_run.txt", "map = x");
        put("test_steps.txt", "wait 60");
        put("test_steps.log", "ready 1");
        {
            let Ok(_held) = Lock::take(&mods) else {
                unreachable!("lock")
            };
            assert!(Lock::take(&mods).is_err());
        }
        let left: Vec<_> = fs::read_dir(&mods)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(left, ["active.txt"]);
        assert_eq!(
            fs::read_to_string(mods.join("active.txt")).ok().as_deref(),
            Some("format = 1\n")
        );
    }
}
