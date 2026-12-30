use crate::files::{read_plain, write_atomic};
use crate::system;
#[cfg(windows)]
pub use crate::system::game_open;
#[cfg(windows)]
use crate::system::{marked, stop};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

const MARK: &str = "NEXTURAL_RUN";
const SILENT: Duration = Duration::from_secs(90);
const FAREWELL: Duration = Duration::from_secs(4);
#[cfg(unix)]
const TERM: i32 = 15;
#[cfg(unix)]
const KILL: i32 = 9;
pub const SHOTS_MAX: u64 = 64;
pub const LOG: &str = "loader.log";
pub const ORDERS: &str = "test_steps.txt";
pub const ANSWERS: &str = "test_steps.log";
pub const KEYS: &str = "test_keys.log";
pub const AGAIN: &str = "test_again.log";
const FILM: &str = "test_film_";
const SETTINGS: &str = "test_film_settings.conf";
const PLAYERS: [&str; 2] = ["active.txt", "startup.lock"];
const STRANGE_LOCK: &str = "mods/test_run.lock was not written by this version of Nextural's tools. \
    It came with a mod, or a test run of an older version left it. If the player's mods are not \
    switched on as before, look into it: it can hold his own active.txt. Then delete it and try again.";

const LOGS: [&str; 4] = [LOG, "loader-2.log", "loader-3.log", "loader-4.log"];

type Stamp = (system::Known, i64, i64);

pub(crate) struct LoaderLogs([Option<Stamp>; LOGS.len()]);

impl LoaderLogs {
    fn stamp(path: &Path) -> Option<Stamp> {
        let (meta, id) = system::look(path)?;
        if !meta.is_file() || id.links != 1 {
            return None;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            Some((id, meta.ctime(), meta.ctime_nsec()))
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            Some((
                id,
                meta.creation_time() as i64,
                meta.last_write_time() as i64,
            ))
        }
    }

    pub(crate) fn before(mods: &Path) -> Self {
        Self(LOGS.map(|name| Self::stamp(&mods.join(name))))
    }

    pub(crate) fn current(&self, mods: &Path) -> Option<&'static str> {
        LOGS.into_iter().zip(self.0).find_map(|(name, old)| {
            let now = Self::stamp(&mods.join(name))?;
            (Some(now) != old).then_some(name)
        })
    }
}

pub fn shot_path(mods: &Path, n: u64) -> PathBuf {
    mods.join(format!("test_shot_{n}.bmp"))
}

struct Lock {
    _file: File,
    path: PathBuf,
}

impl Lock {
    fn take(mods: &Path, note: &Path) -> Result<(Self, Option<String>), String> {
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
            if file.metadata().map_or(true, |m| m.len() > 0) {
                return Err(STRANGE_LOCK.into());
            }
            let there = system::look(&path).map(|(_, known)| known);
            if there.is_some() && there == system::known(&file) {
                let lock = Self { _file: file, path };
                let mut told = None;
                if let Some(state) = read_plain(note, 1 << 20) {
                    let state = serde_json::from_slice::<Value>(&state)
                        .map_err(|e| format!("Cannot read {}: {e}", note.display()))?;
                    stop(text(&state, "run")?, None);
                    told = restore(mods, &state, note, true)?;
                    clear(mods);
                }
                return Ok((lock, told));
            }
        }
        Err("Cannot lock the mods folder.".into())
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

pub fn note(work: &Path, mods: &Path) -> Result<PathBuf, String> {
    let (_, known) = system::look(mods).ok_or("Cannot read the mods folder.")?;
    Ok(work.join(format!(".test_run-{}", known.name())))
}

fn there(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn put_aside(mods: &Path, run: &str, active: &str, note: &Path) -> Result<Value, String> {
    let say = |e: std::io::Error| format!("Cannot prepare the run: {e}");
    let [list, lock] = PLAYERS.map(|name| there(&mods.join(name)));
    let state = json!({"run": run, "active.txt": list, "startup.lock": lock, "written": active});
    if let Some(work) = note.parent() {
        fs::create_dir_all(work).map_err(say)?;
    }
    write_atomic(note, state.to_string().as_bytes()).map_err(say)?;
    for name in PLAYERS {
        if state.get(name) == Some(&json!(true))
            && let Err(e) = fs::rename(mods.join(name), mods.join(format!("{name}.{run}")))
        {
            restore(mods, &state, note, false)?;
            return Err(say(e));
        }
    }
    Ok(state)
}

fn switched_on(list: &str) -> Option<BTreeSet<&str>> {
    let lines = || {
        list.lines()
            .filter_map(|line| line.split_once('='))
            .map(|(key, value)| (key.trim(), value.trim()))
    };
    lines().any(|(key, _)| key == "format").then(|| {
        lines()
            .filter(|(key, _)| *key == "enabled")
            .flat_map(|(_, ids)| ids.split(',').map(str::trim))
            .filter(|id| !id.is_empty())
            .collect()
    })
}

fn chosen_since(mods: &Path, state: &Value) -> bool {
    let now = read_plain(&mods.join("active.txt"), 1 << 16)
        .and_then(|list| String::from_utf8(list).ok())
        .unwrap_or_default();
    let now = switched_on(&now);
    now.is_some() && text(state, "written").is_ok_and(|run| now != switched_on(run))
}

fn restore(mods: &Path, state: &Value, note: &Path, late: bool) -> Result<Option<String>, String> {
    let run = text(state, "run")?;
    let _ = fs::remove_file(mods.join("test_run.txt"));
    clear_steps(mods);
    let mut wrong = String::new();
    let mut told = None;
    for name in PLAYERS {
        let place = mods.join(name);
        let own = format!("{name}.{run}");
        let kept = mods.join(&own);
        let done = if late && name == "active.txt" && chosen_since(mods, state) {
            told = there(&kept).then(|| {
                format!(
                    "A test run was cut off. Other mods were switched on after that, \
                     so this list stays. The one from before the run is kept as mods/{own}."
                )
            });
            Ok(())
        } else if there(&kept) {
            fs::rename(&kept, &place)
                .or_else(|_| fs::remove_file(&place).and_then(|()| fs::rename(&kept, &place)))
        } else if state.get(name) == Some(&json!(false))
            && fs::symlink_metadata(&place).is_ok_and(|m| !m.is_dir())
        {
            fs::remove_file(&place)
        } else {
            Ok(())
        };
        if let Err(e) = done {
            wrong += &format!("Cannot put the player's {name} back: {e}. ");
            if there(&kept) {
                wrong += &format!("It is kept as mods/{own}. ");
            }
        }
    }
    if wrong.is_empty() {
        fs::remove_file(note).map_err(|e| format!("Cannot remove {}: {e}", note.display()))?;
        return Ok(told);
    }
    Err(wrong + "The next test run tries it again.")
}

pub fn clear_steps(mods: &Path) {
    for name in [ORDERS, ANSWERS, KEYS, AGAIN] {
        let _ = fs::remove_file(mods.join(name));
    }
}

fn clear(mods: &Path) {
    clear_steps(mods);
    for n in 1..=SHOTS_MAX {
        let _ = fs::remove_file(shot_path(mods, n));
    }
    let _ = fs::remove_file(mods.join(SETTINGS));
}

fn clear_films(mods: &Path) {
    let left = fs::read_dir(mods).into_iter().flatten().flatten();
    let left = left.filter(|e| e.file_name().to_string_lossy().starts_with(FILM));
    left.for_each(|e| drop(fs::remove_file(e.path())));
}

pub fn recover(mods: &Path, note: &Path) -> Result<Option<String>, String> {
    if !note.exists() {
        return Ok(None);
    }
    Lock::take(mods, note).map(|(_, told)| told)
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

fn play(job: &Value, over: &AtomicBool, note: &Path) -> Result<Value, String> {
    let game = Path::new(text(job, "game")?);
    let mods = game.join("mods");
    let nonce = text(job, "run")?;
    let limit = job
        .get("limit")
        .and_then(Value::as_u64)
        .map_or(Duration::MAX, Duration::from_secs);
    if game_open(game) {
        return Err("The game is already open from this folder. Close it, then run again.".into());
    }
    let state = put_aside(&mods, nonce, text(job, "active")?, note)?;
    let reports = list(job, "set").any(|v| v == "QUARRY_PLAY=1");
    if reports {
        let _ = fs::remove_file(mods.join("test_view.txt"));
    }
    let result = launch(job, over, &mods, nonce, limit);
    if reports {
        let _ = fs::remove_file(mods.join("test_view.txt"));
    }
    restore(&mods, &state, note, false)?;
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
    let logs = LoaderLogs::before(mods);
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
    #[cfg(unix)]
    let mut child = command
        .spawn()
        .map_err(|e| format!("Cannot start {program}: {e}"))?;
    #[cfg(unix)]
    let errors = child.stderr.take();
    #[cfg(windows)]
    let (mut child, errors) =
        system::Game::start(&mut command).map_err(|e| format!("Cannot start {program}: {e}"))?;
    #[cfg(windows)]
    let _leash = system::leash(&child);
    let tail = Arc::new(Mutex::new(Vec::new()));
    if let Some(mut errors) = errors {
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
        let silent = started.elapsed() > SILENT && logs.current(mods).is_none();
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
    let asked = Instant::now();
    if ended == "stopped"
        && job.get("ask") == Some(&json!(true))
        && write_atomic(&mods.join(ORDERS), b"end\n").is_ok()
    {
        while asked.elapsed() < FAREWELL
            && (matches!(child.try_wait(), Ok(None)) || !marked(nonce).is_empty())
        {
            sleep(Duration::from_millis(50));
        }
    }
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
    let note = Path::new(text(&job, "note").unwrap_or_default());
    let _lock = match Lock::take(&mods, note) {
        Ok((lock, told)) => {
            if let Some(told) = told {
                eprintln!("nextural: {told}");
            }
            lock
        }
        Err(e) => {
            let _ = writeln!(std::io::stdout(), "{}", json!({"error": e}));
            return;
        }
    };
    clear(&mods);
    clear_films(&mods);
    let answer = play(&job, &over, note).unwrap_or_else(|e| json!({"error": e}));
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
    use crate::files::{Scratch, bench};

    const LIST: &str = "format = 1\nenabled = mine\n";
    const RUN: &str = "none-1";
    const THEIRS: &str = "format = 1\nenabled = demo\n";

    fn folder(name: &str) -> (Scratch, PathBuf, PathBuf) {
        let root = bench(name);
        let mods = root.0.join("mods");
        assert!(fs::create_dir_all(&mods).is_ok());
        let note = note(&root.0.join("work"), &mods);
        (root, mods, note.unwrap_or_default())
    }

    fn put(path: &Path, text: &str) {
        assert!(fs::write(path, text).is_ok());
    }

    fn names(mods: &Path) -> Vec<String> {
        let entries = fs::read_dir(mods).into_iter().flatten().flatten();
        let mut names: Vec<_> = entries
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn list(mods: &Path) -> Option<String> {
        fs::read_to_string(mods.join("active.txt")).ok()
    }

    #[test]
    fn an_interrupted_run_is_put_right() {
        let (_root, mods, note) = folder("recover");
        put(&mods.join("active.txt"), LIST);
        assert!(put_aside(&mods, RUN, THEIRS, &note).is_ok());
        for name in [
            "startup.lock",
            "test_run.txt",
            "test_steps.txt",
            "test_steps.log",
        ] {
            put(&mods.join(name), "left");
        }
        put(&mods.join("active.txt"), THEIRS);
        {
            let held = Lock::take(&mods, &note);
            assert!(held.is_ok());
            assert!(Lock::take(&mods, &note).is_err());
        }
        assert_eq!(names(&mods), ["active.txt"]);
        assert_eq!(list(&mods).as_deref(), Some(LIST));
        assert!(!note.exists());
    }

    #[test]
    fn an_old_film_goes_before_a_new_run() {
        let (_root, mods, _) = folder("films");
        for name in [
            "test_film_1.yuv",
            "test_film_12.yuv",
            "test_films",
            "active.txt",
        ] {
            put(&mods.join(name), "left");
        }
        clear_films(&mods);
        assert_eq!(names(&mods), ["active.txt", "test_films"]);
    }

    #[test]
    fn a_list_chosen_after_the_cut_stays() {
        let theirs = format!("{THEIRS}last_campaign = demo:one\nallow_hash_mismatch = 0\n");
        for (now, stays) in [
            ("format = 1\nenabled = demo, newer\n", true),
            ("format = 1\nallow_hash_mismatch = 0\n", true),
            (theirs.as_str(), false),
            ("touched by the run\n", false),
        ] {
            for had in [true, false] {
                let (_root, mods, note) = folder(if had { "newer" } else { "first" });
                if had {
                    put(&mods.join("active.txt"), LIST);
                }
                assert!(put_aside(&mods, RUN, THEIRS, &note).is_ok());
                put(&mods.join("active.txt"), now);
                let told = recover(&mods, &note);
                assert_eq!(told.is_ok_and(|t| t.is_some()), had && stays);
                let before = had.then_some(LIST);
                assert_eq!(
                    list(&mods).as_deref(),
                    if stays { Some(now) } else { before }
                );
                let kept = fs::read_to_string(mods.join(format!("active.txt.{RUN}"))).ok();
                assert_eq!(kept.as_deref(), before.filter(|_| stays));
                assert!(!there(&note));
            }
        }
    }

    #[test]
    fn the_players_files_come_back_whatever_they_are() {
        let (_root, mods, note) = folder("whatever");
        let run = || {
            let state = put_aside(&mods, RUN, THEIRS, &note).unwrap_or_default();
            assert!(!there(&mods.join("active.txt")) && !there(&mods.join("startup.lock")));
            put(&mods.join("active.txt"), "changed");
            put(&mods.join("startup.lock"), "left");
            assert_eq!(restore(&mods, &state, &note, false), Ok(None));
        };
        run();
        assert!(names(&mods).is_empty());
        let odd = b"# caf\xe9\nformat = 1\n";
        assert!(fs::write(mods.join("active.txt"), odd).is_ok());
        assert!(fs::hard_link(mods.join("active.txt"), mods.join("twin")).is_ok());
        assert!(fs::create_dir_all(mods.join("startup.lock/sub")).is_ok());
        run();
        assert_eq!(names(&mods), ["active.txt", "startup.lock", "twin"]);
        assert_eq!(fs::read(mods.join("active.txt")).unwrap_or_default(), odd);
        assert!(mods.join("startup.lock/sub").is_dir());
        #[cfg(unix)]
        {
            assert!(fs::remove_file(mods.join("active.txt")).is_ok());
            assert!(std::os::unix::fs::symlink("twin", mods.join("active.txt")).is_ok());
            run();
            assert!(mods.join("active.txt").is_symlink());
        }
    }

    #[test]
    fn a_list_that_cannot_go_back_is_kept_for_the_next_time() {
        let (_root, mods, note) = folder("kept");
        put(&mods.join("active.txt"), LIST);
        let state = put_aside(&mods, RUN, THEIRS, &note).unwrap_or_default();
        let (place, kept) = (mods.join("active.txt"), format!("active.txt.{RUN}"));
        assert!(fs::create_dir_all(place.join("sub")).is_ok());
        let told = restore(&mods, &state, &note, false)
            .err()
            .unwrap_or_default();
        assert!(told.contains(&kept), "{told}");
        assert!(Lock::take(&mods, &note).is_err());
        assert_eq!(names(&mods), ["active.txt", kept.as_str()]);
        assert!(fs::remove_dir_all(place).is_ok());
        assert!(fs::create_dir(mods.join("startup.lock")).is_ok());
        assert_eq!(recover(&mods, &note), Ok(None));
        assert_eq!(names(&mods), ["active.txt", "startup.lock"]);
        assert_eq!(list(&mods).as_deref(), Some(LIST));
        assert!(!there(&note));
    }

    #[test]
    fn a_lock_that_came_with_a_mod_is_not_believed() {
        let (_root, mods, note) = folder("brought");
        put(&mods.join("active.txt"), LIST);
        let brought = json!({"run": "x", "active.txt": "enabled = evil\n"}).to_string();
        put(&mods.join("test_run.lock"), &brought);
        assert_eq!(recover(&mods, &note), Ok(None));
        assert!(Lock::take(&mods, &note).is_err_and(|e| e == STRANGE_LOCK));
        assert_eq!(list(&mods).as_deref(), Some(LIST));
        assert_eq!(names(&mods), ["active.txt", "test_run.lock"]);
    }
}
