use super::Body;
use crate::settings;
use crate::window::Waker;
use std::collections::BTreeMap;
use std::fs::{self, File, Metadata};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const LOOK: Duration = Duration::from_secs(1);
const SOON: Duration = Duration::from_millis(250);
const ABOUT: &str = "about.txt";
const LOCK: &str = "lock";

pub struct Unsaved {
    pub file: String,
    pub base: Option<Arc<str>>,
    pub body: Option<Body>,
    pub comes: Option<PathBuf>,
}

pub struct Work {
    pub folder: PathBuf,
    pub map: String,
    pub files: Vec<Unsaved>,
}

enum Note {
    Watch(Vec<(String, PathBuf)>),
    Keep(Work),
    Done,
}

type Stamp = Option<(SystemTime, u64)>;

fn stamp(path: &Path) -> Stamp {
    let of = |meta: Metadata| (meta.modified().unwrap_or(UNIX_EPOCH), meta.len());
    fs::metadata(path).ok().map(of)
}

#[derive(Default)]
pub struct Keeper {
    notes: Option<Sender<Note>>,
    changed: Arc<Mutex<Vec<String>>>,
    fault: Arc<Mutex<Option<String>>>,
    thread: Option<JoinHandle<()>>,
}

impl Keeper {
    pub fn new(rescue: PathBuf) -> Keeper {
        let (notes, inbox) = channel();
        let changed = Arc::new(Mutex::new(vec![]));
        let fault = Arc::new(Mutex::new(None));
        let own = (changed.clone(), fault.clone());
        let run = move || run(&rescue, &inbox, &own.0, &own.1);
        Keeper {
            notes: Some(notes),
            changed,
            fault,
            thread: std::thread::Builder::new()
                .name("keeper".into())
                .spawn(run)
                .ok(),
        }
    }

    pub fn runs(&self) -> bool {
        self.notes.is_some()
    }

    fn send(&self, note: Note) {
        if let Some(notes) = &self.notes {
            let _ = notes.send(note);
        }
    }

    pub fn watch(&self, files: Vec<(String, PathBuf)>) {
        self.send(Note::Watch(files));
    }

    pub fn keep(&self, work: Work) {
        self.send(Note::Keep(work));
    }

    pub fn done(&self) {
        self.send(Note::Done);
    }

    pub fn changed(&self) -> Vec<String> {
        self.changed
            .lock()
            .map(|mut all| std::mem::take(&mut *all))
            .unwrap_or_default()
    }

    pub fn fault(&self) -> Option<String> {
        self.fault.lock().ok()?.take()
    }

    pub fn end(&mut self) {
        self.notes = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Keeper {
    fn drop(&mut self) {
        self.end();
    }
}

struct Room {
    dir: PathBuf,
    next: usize,
    used: Vec<String>,
    bases: BTreeMap<String, (String, Arc<str>)>,
    _lock: File,
}

impl Room {
    fn new(rescue: &Path, folder: &Path) -> std::io::Result<Room> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        let name = format!("{name}-{}-{:013}", std::process::id(), now.as_millis());
        let dir = rescue.join(name);
        fs::create_dir_all(&dir)?;
        let lock = File::create(dir.join(LOCK))?;
        lock.try_lock()?;
        Ok(Room {
            dir,
            next: 0,
            used: vec![],
            bases: BTreeMap::new(),
            _lock: lock,
        })
    }

    fn put(&mut self, text: &str) -> std::io::Result<String> {
        let name = format!("{}.txt", self.next);
        self.next += 1;
        settings::replace(&self.dir.join(&name), text.as_bytes())?;
        Ok(name)
    }

    fn put_base(&mut self, file: &str, base: &Arc<str>) -> std::io::Result<String> {
        if let Some((name, known)) = self.bases.get(file)
            && Arc::ptr_eq(known, base)
        {
            return Ok(name.clone());
        }
        let name = self.put(base)?;
        self.bases.insert(file.into(), (name.clone(), base.clone()));
        Ok(name)
    }

    fn write(&mut self, work: &Work) -> std::io::Result<()> {
        let done = self.write_all(work);
        if let Ok(used) = &done {
            self.used.clone_from(used);
        }
        let used = &self.used;
        self.bases.retain(|_, base| used.contains(&base.0));
        for file in fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let name = file.file_name();
            let name = name.to_string_lossy();
            if name != LOCK && name != ABOUT && !used.iter().any(|u| *u == name) {
                let _ = fs::remove_file(file.path());
            }
        }
        done.map(|_| ())
    }

    fn write_all(&mut self, work: &Work) -> std::io::Result<Vec<String>> {
        let mut about = format!("folder {}\nmap {}\n", work.folder.display(), work.map);
        let mut used = vec![];
        let mut add = |kind: &str, name: String, file: &str| {
            about += &format!("{kind} {name} {file}\n");
            used.push(name);
        };
        for unsaved in &work.files {
            let file = unsaved.file.as_str();
            if let Some(base) = &unsaved.base {
                add("was", self.put_base(file, base)?, file);
            }
            if let Some(from) = &unsaved.comes {
                add("comes", self.put(&from.to_string_lossy())?, file);
            } else if let Some(body) = &unsaved.body {
                let text = body.text(unsaved.base.as_deref());
                let text = text.map_err(std::io::Error::other)?;
                add("file", self.put(&text)?, file);
            } else {
                add("gone", "-".into(), file);
            }
        }
        settings::replace(&self.dir.join(ABOUT), about.as_bytes())?;
        Ok(used)
    }
}

fn clear(room: &mut Option<Room>) {
    if let Some(Room {
        dir, _lock: lock, ..
    }) = room.take()
    {
        drop(lock);
        let _ = fs::remove_dir_all(dir);
    }
}

fn run(
    rescue: &Path,
    inbox: &Receiver<Note>,
    changed: &Mutex<Vec<String>>,
    fault: &Mutex<Option<String>>,
) {
    let mut files: BTreeMap<String, (PathBuf, Option<Stamp>)> = BTreeMap::new();
    let mut mine: Option<Room> = None;
    let mut work: Option<(Work, Instant)> = None;
    let mut look = Instant::now() + LOOK;
    loop {
        let next = work.as_ref().map_or(look, |w| w.1.min(look));
        let mut end = false;
        match inbox.recv_timeout(next.saturating_duration_since(Instant::now())) {
            Ok(Note::Watch(all)) => {
                let old = std::mem::take(&mut files);
                for (file, path) in all {
                    let known = old.get(&file).filter(|o| o.0 == path).and_then(|o| o.1);
                    files.insert(file, (path, known));
                }
            }
            Ok(Note::Keep(new)) if new.files.is_empty() => {
                work = None;
                clear(&mut mine);
            }
            Ok(Note::Keep(new)) => {
                let due = work.map_or_else(|| Instant::now() + SOON, |w| w.1);
                work = Some((new, due));
            }
            Ok(Note::Done) => {
                work = None;
                clear(&mut mine);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => end = true,
        }
        if let Some((job, due)) = &work
            && (end || *due <= Instant::now())
        {
            let done = match &mut mine {
                Some(room) => room.write(job),
                None => {
                    Room::new(rescue, &job.folder).and_then(|room| mine.insert(room).write(job))
                }
            };
            if let Err(why) = done
                && let Ok(mut fault) = fault.lock()
            {
                *fault = Some(format!("No safety file could be written: {why}"));
                Waker.wake();
            }
            work = None;
        }
        if end {
            return;
        }
        if look <= Instant::now() {
            look = Instant::now() + LOOK;
            let mut news = vec![];
            for (file, (path, known)) in &mut files {
                let now = Some(stamp(path));
                if now != *known {
                    *known = now;
                    news.push(file.clone());
                }
            }
            if !news.is_empty()
                && let Ok(mut changed) = changed.lock()
            {
                changed.extend(news);
                Waker.wake();
            }
        }
    }
}

pub struct Rescued {
    pub file: String,
    pub text: Option<String>,
    pub base: Option<String>,
    pub comes: Option<PathBuf>,
}

pub struct Left {
    dir: PathBuf,
    lock: File,
    pub folder: PathBuf,
    pub map: String,
    pub files: Vec<Rescued>,
}

fn left_in(dir: PathBuf) -> Option<Left> {
    let lock = File::options().write(true).open(dir.join(LOCK)).ok()?;
    lock.try_lock().ok()?;
    let about = fs::read_to_string(dir.join(ABOUT)).ok()?;
    let (mut folder, mut map, mut files) = (PathBuf::new(), String::new(), vec![]);
    let read = |rest: &str| {
        let (name, file) = rest.split_once(' ')?;
        Some((file.to_owned(), fs::read_to_string(dir.join(name)).ok()?))
    };
    let mut bases = BTreeMap::new();
    for line in about.lines() {
        match line.split_once(' ')? {
            ("folder", path) => folder = path.into(),
            ("map", file) => map = file.into(),
            ("was", rest) => bases.extend(read(rest)),
            ("gone", rest) => files.push((rest.strip_prefix("- ")?.to_owned(), None, None)),
            ("comes", rest) => {
                let (file, from) = read(rest)?;
                let from = PathBuf::from(from);
                if from.is_file() {
                    files.push((file, None, Some(from)));
                }
            }
            ("file", rest) => {
                let (file, text) = read(rest)?;
                files.push((file, Some(text), None));
            }
            _ => {}
        }
    }
    let files = files.into_iter().map(|(file, text, comes)| Rescued {
        base: bases.remove(&file),
        file,
        text,
        comes,
    });
    let files: Vec<Rescued> = files.collect();
    (!files.is_empty()).then_some(Left {
        dir,
        lock,
        folder,
        map,
        files,
    })
}

pub fn left(rescue: &Path) -> Vec<Left> {
    let dirs = fs::read_dir(rescue).into_iter().flatten();
    let mut dirs: Vec<PathBuf> = dirs.filter_map(|d| Some(d.ok()?.path())).collect();
    let time = |dir: &PathBuf| {
        fs::metadata(dir.join(ABOUT))
            .and_then(|m| m.modified())
            .ok()
    };
    dirs.sort_by_key(|d| std::cmp::Reverse(time(d)));
    dirs.into_iter().filter_map(left_in).collect()
}

impl Left {
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn put_away(self, copies: &Path) {
        let Left { dir, lock, .. } = self;
        drop(lock);
        let name = dir.file_name().unwrap_or_default().to_string_lossy();
        let to = copies.join(format!("rescued-{name}"));
        let _ = fs::create_dir_all(copies);
        let _ = fs::rename(&dir, to);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_safety_file_that_is_cut_short_still_holds_the_one_before() {
        let root = std::env::temp_dir().join(format!("quarry-room-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let one = |file: &str, text: &str| Unsaved {
            file: file.into(),
            base: Some("before".into()),
            body: Some(Body::Text(text.into())),
            comes: None,
        };
        let work = |files| Work {
            folder: root.clone(),
            map: "plan.txt".into(),
            files,
        };
        let mut room = Room::new(&root, &root).unwrap();
        let dir = room.dir.clone();
        let there = || {
            let held = fs::read_dir(&dir).unwrap().flatten();
            let mut all: Vec<String> = held
                .map(|f| f.file_name().to_string_lossy().into_owned())
                .collect();
            all.sort();
            all
        };
        let read = || {
            let copy = root.join("copy");
            let _ = fs::remove_dir_all(&copy);
            fs::create_dir_all(&copy).unwrap();
            for name in there() {
                fs::copy(dir.join(&name), copy.join(&name)).unwrap();
            }
            let left = left_in(copy).unwrap().files.into_iter();
            left.map(|f| {
                (
                    f.file,
                    f.text.unwrap_or_default(),
                    f.base.unwrap_or_default(),
                )
            })
            .collect::<Vec<_>>()
        };
        let row = |file: &str, text: &str| (file.into(), text.into(), "before".into());
        room.write(&work(vec![one("s.luau", "typed")])).unwrap();
        assert_eq!(read(), [row("s.luau", "typed")]);
        let two = || work(vec![one("plan.txt", "{}"), one("s.luau", "typed")]);
        for i in 0..3 {
            let about = dir.join(ABOUT);
            let held = fs::read(&about).unwrap();
            let blocked = if i < 2 {
                dir.join(format!("{}.txt", room.next + i))
            } else {
                fs::remove_file(&about).unwrap();
                about.clone()
            };
            fs::create_dir_all(blocked.join("full")).unwrap();
            assert!(room.write_all(&two()).is_err());
            fs::remove_dir_all(blocked).unwrap();
            fs::write(&about, held).unwrap();
            assert_eq!(read(), [row("s.luau", "typed")]);
        }
        room.write(&two()).unwrap();
        assert_eq!(read(), [row("plan.txt", "{}"), row("s.luau", "typed")]);
        assert_eq!(there().len(), 6, "nothing else is left: {:?}", there());
        drop(room);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_change_just_before_the_watch_begins_is_not_missed() {
        let dir = std::env::temp_dir().join(format!("quarry-keeper-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("plan.txt");
        fs::write(&path, "changed after it was read").unwrap();
        let keeper = Keeper::new(dir.join("rescue"));
        keeper.watch(vec![("plan.txt".into(), path)]);
        let end = Instant::now() + 10 * LOOK;
        while keeper.changed() != ["plan.txt"] {
            assert!(Instant::now() < end, "it was missed");
            std::thread::sleep(SOON / 10);
        }
        drop(keeper);
        fs::remove_dir_all(dir).unwrap();
    }
}
