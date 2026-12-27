use super::archive::{self, Tree};
use super::list::unhex;
use super::makers::{Key, Makers};
use super::{DEPTH_MAX, Error, FILE_MAX, FILES_MAX, Release, UNPACKED_MAX, Version};
use crate::crypto::hex;
use crate::{mods, vfs};
use std::collections::BTreeSet;

const BASE: &str = "modsget";
const NEW: &str = "modsget/new-";
pub(super) const STATE: &str = "modsget/state.txt";
pub(super) const SPARE: u64 = 16 << 20;
pub(super) const SMALL: usize = 65_536;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Kind {
    Absent,
    File,
    Folder,
    Odd,
}

pub(super) struct Found {
    pub name: String,
    pub kind: Kind,
    pub size: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(i32)]
pub(super) enum Hold {
    Free,
    Shared,
    Alone,
}

pub(super) trait Disk {
    fn kind(&self, path: &str) -> Result<Kind, Error>;
    fn list(&self, folder: &str) -> Result<Vec<Found>, Error>;
    fn read(&self, path: &str, max: usize) -> Result<Vec<u8>, Error>;
    fn create(&self, path: &str, data: &[u8]) -> Result<(), Error>;
    fn folder(&self, path: &str) -> Result<bool, Error>;
    fn rename(&self, from: &str, to: &str, replace: bool) -> Result<(), Error>;
    fn remove(&self, path: &str, folder: bool) -> Result<(), Error>;
    fn room(&self) -> Result<u64, Error>;
    fn lock(&self, how: Hold) -> bool;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(i32)]
pub(super) enum State {
    Absent,
    Same,
    Update,
    Newer,
    Mine,
    OtherMaker,
    Waiting,
    Unreadable,
    Link,
    ModsLink,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Local {
    pub state: State,
    pub version: Version,
    pub saves_lost: bool,
    pub new_maker: bool,
    pub ours: bool,
    pub tree: [u8; 32],
}

pub(super) struct Wanted<'a> {
    pub id: &'a str,
    pub release: &'a Release,
    pub known: &'a [[u8; 32]],
    pub maker: Option<Key>,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Wish {
    pub replace: bool,
    pub loaded: bool,
    pub keep: bool,
    pub maker: bool,
}

struct Scan {
    tree: [u8; 32],
    saves: bool,
}

#[derive(Default)]
struct Note {
    tree: Option<[u8; 32]>,
    old: Option<[u8; 32]>,
}

pub(super) fn small(disk: &impl Disk, path: &str) -> Option<Vec<(String, String)>> {
    let text = disk.read(path, SMALL).ok()?;
    let lines = mods::Lines::new(&text).ok()?;
    Some(
        lines
            .iter()
            .filter_map(|(_, line)| mods::pair(line))
            .map(|(key, value)| (key.to_owned(), value.to_owned()))
            .collect(),
    )
}

pub(super) fn serial(disk: &impl Disk, path: &str) -> u32 {
    small(disk, path)
        .into_iter()
        .flatten()
        .filter(|(key, _)| key == "serial")
        .find_map(|(_, value)| value.parse().ok())
        .unwrap_or_default()
}

pub(super) fn swap(disk: &impl Disk, base: &str, name: &str, text: &str) -> Result<(), Error> {
    for n in 1..10_000u32 {
        let new = format!("{base}/new-{n}-{name}");
        match disk.create(&new, text.as_bytes()) {
            Err(Error::Changed) => continue,
            done => done?,
        }
        let done = disk.rename(&new, &format!("{base}/{name}"), true);
        if done.is_err() {
            let _ = disk.remove(&new, false);
        }
        return done;
    }
    Err(Error::Disk)
}

pub(super) fn keep(disk: &impl Disk, name: &str, text: &str) -> Result<(), Error> {
    own(disk, BASE)?;
    swap(disk, BASE, name, text)
}

pub(super) fn remember(disk: &impl Disk, serial: u32) -> Result<(), Error> {
    keep(disk, "state.txt", &format!("serial = {serial}\n"))
}

fn ready(id: &str) -> String {
    format!("modsget/ready/{id}")
}

fn old(id: &str) -> String {
    format!("modsget/old/{id}")
}

fn here(id: &str) -> String {
    format!("mods/{id}")
}

fn note_path(id: &str) -> String {
    format!("modsget/ready/{id}.txt")
}

fn note(disk: &impl Disk, id: &str) -> Note {
    let mut note = Note::default();
    for (key, value) in small(disk, &note_path(id)).into_iter().flatten() {
        match key.as_str() {
            "tree" => note.tree = unhex(value.as_bytes()),
            "old" => note.old = unhex(value.as_bytes()),
            _ => {}
        }
    }
    note
}

pub(super) fn is(disk: &impl Disk, path: &str, kind: Kind) -> bool {
    disk.kind(path) == Ok(kind)
}

pub(super) fn own(disk: &impl Disk, path: &str) -> Result<(), Error> {
    if disk.folder(path)? || disk.kind(path)? == Kind::Folder {
        Ok(())
    } else {
        Err(Error::Linked)
    }
}

fn scan(disk: &impl Disk, root: &str) -> Result<Scan, Error> {
    let mut todo = vec![String::new()];
    let mut files = Vec::new();
    let (mut saves, mut total) = (false, 0u64);
    while let Some(folder) = todo.pop() {
        let (at, before) = if folder.is_empty() {
            (root.to_owned(), folder)
        } else {
            (format!("{root}/{folder}"), format!("{folder}/"))
        };
        for found in disk.list(&at)? {
            let path = format!("{before}{}", found.name);
            match (path.to_ascii_lowercase().as_str(), found.kind) {
                ("log.txt", Kind::File) => continue,
                ("store.dat", Kind::File) | ("save", Kind::Folder) => {
                    saves = true;
                    continue;
                }
                _ => {}
            }
            if found.kind == Kind::Folder && path.matches('/').count() < DEPTH_MAX {
                todo.push(path);
            } else {
                total = total.saturating_add(found.size);
                files.push((path, found.kind, found.size));
            }
            if files.len().saturating_add(todo.len()) > FILES_MAX || total > UNPACKED_MAX {
                let mut tree = Tree::default();
                tree.add("", b"large");
                return Ok(Scan {
                    tree: tree.finish(),
                    saves: true,
                });
            }
        }
    }
    files.sort_by_cached_key(|(path, ..)| (path.to_ascii_lowercase(), path.clone()));
    let mut tree = Tree::default();
    for (path, kind, size) in files {
        if kind != Kind::File {
            tree.add(&path, b"link");
        } else if size > FILE_MAX.into() {
            tree.add(&path, b"large");
        } else {
            tree.file(
                &path,
                &disk.read(&format!("{root}/{path}"), FILE_MAX as usize)?,
            );
        }
    }
    Ok(Scan {
        tree: tree.finish(),
        saves,
    })
}

fn version(disk: &impl Disk, folder: &str, id: &str) -> Option<Version> {
    let text = disk.read(&format!("{folder}/mod.txt"), SMALL).ok()?;
    mods::summary(id, &text).ok().map(|about| about.version)
}

pub(super) const ABSENT: Local = Local {
    state: State::Absent,
    version: Version {
        major: 0,
        minor: 0,
        patch: 0,
    },
    saves_lost: false,
    new_maker: false,
    ours: false,
    tree: [0; 32],
};

fn installed(disk: &impl Disk, want: &Wanted<'_>, makers: &Makers) -> Result<Local, Error> {
    let path = here(want.id);
    let new_maker = want.maker.is_some_and(|key| !makers.knows(&key));
    match disk.kind(&path)? {
        Kind::Absent => {
            return Ok(Local {
                new_maker,
                ..ABSENT
            });
        }
        Kind::Folder => {}
        Kind::File => return Err(Error::Disk),
        Kind::Odd => return Err(Error::Linked),
    }
    let tree = scan(disk, &path)?.tree;
    let release = want.release;
    let found = version(disk, &path, want.id);
    let (maker, exact) = makers.of(want.id, &tree).unwrap_or((want.maker, false));
    let other = maker != want.maker;
    let listed = want.known.contains(&tree);
    let state = if tree == release.tree {
        State::Same
    } else if other {
        State::OtherMaker
    } else if found.is_some_and(|v| v > release.version) {
        State::Newer
    } else if listed || exact && found.is_some_and(|v| v < release.version) {
        State::Update
    } else {
        State::Mine
    };
    Ok(Local {
        state,
        version: found.unwrap_or_default(),
        saves_lost: found.is_some_and(|v| v != release.version && !release.saves_from.contains(&v)),
        new_maker,
        ours: !other && (listed || exact),
        tree,
    })
}

pub(super) fn look(disk: &impl Disk, want: &Wanted<'_>) -> Result<Local, Error> {
    let linked = |state| Ok(Local { state, ..ABSENT });
    let mut local = match installed(disk, want, &Makers::read(disk)) {
        Err(_) if is(disk, "mods", Kind::Odd) => return linked(State::ModsLink),
        Err(Error::Linked) => return linked(State::Link),
        found => found?,
    };
    let waiting = ready(want.id);
    if is(disk, &waiting, Kind::Folder) {
        local.state = State::Waiting;
        local.version = version(disk, &waiting, want.id).unwrap_or_default();
        local.saves_lost = false;
    }
    Ok(local)
}

pub(super) fn remove_all(disk: &impl Disk, root: &str) -> Result<(), Error> {
    for found in disk.list(root)? {
        let path = format!("{root}/{}", found.name);
        match found.kind {
            Kind::File => disk.remove(&path, false)?,
            Kind::Folder => remove_all(disk, &path)?,
            _ => return Err(Error::Linked),
        }
    }
    disk.remove(root, true)
}

pub(super) fn aside(disk: &impl Disk, from: &str, to: &str) -> Result<String, Error> {
    for n in 1..10_000u32 {
        let path = format!("{to}{n}");
        if !is(disk, &path, Kind::Absent) {
            continue;
        }
        match disk.rename(from, &path, false) {
            Ok(()) => return Ok(path),
            Err(_) if !is(disk, &path, Kind::Absent) => {}
            Err(e) => return Err(e),
        }
    }
    Err(Error::Disk)
}

fn discard(disk: &impl Disk, path: &str) -> Result<(), Error> {
    let path = aside(disk, path, NEW)?;
    let _ = remove_all(disk, &path);
    Ok(())
}

fn dispose(disk: &impl Disk, id: &str, noted: Option<[u8; 32]>) -> Result<(), Error> {
    let path = old(id);
    let ours = scan(disk, &path).is_ok_and(|found| Some(found.tree) == noted && !found.saves);
    if ours {
        return discard(disk, &path);
    }
    own(disk, "modsget/kept")?;
    aside(disk, &path, &format!("modsget/kept/{id}-")).map(|_| ())
}

fn real(disk: &impl Disk) -> Result<(), Error> {
    for folder in ["mods", BASE, "modsget/ready", "modsget/old"] {
        if !matches!(disk.kind(folder)?, Kind::Absent | Kind::Folder) {
            return Err(Error::Linked);
        }
    }
    Ok(())
}

fn settle(disk: &impl Disk, id: &str) -> Result<(), Error> {
    real(disk)?;
    let (ready, old, here, note) = (ready(id), old(id), here(id), note(disk, id));
    let mut waits = is(disk, &ready, Kind::Folder);
    if waits && Some(scan(disk, &ready)?.tree) != note.tree {
        discard(disk, &ready)?;
        waits = false;
    }
    if waits {
        match disk.kind(&here)? {
            Kind::Absent => {}
            Kind::Folder => {
                own(disk, "modsget/old")?;
                if is(disk, &old, Kind::Folder) {
                    dispose(disk, id, note.old)?;
                }
                disk.rename(&here, &old, false)?;
            }
            _ => return Err(Error::Linked),
        }
        if let Err(e) = disk.rename(&ready, &here, false) {
            if is(disk, &old, Kind::Folder) {
                disk.rename(&old, &here, false)?;
            }
            return Err(e);
        }
    } else if is(disk, &here, Kind::Absent) && is(disk, &old, Kind::Folder) {
        disk.rename(&old, &here, false)?;
    }
    if !is(disk, &old, Kind::Folder) || dispose(disk, id, note.old).is_ok() {
        let _ = disk.remove(&note_path(id), false);
    }
    Ok(())
}

pub(super) fn begin(disk: &impl Disk, modded: bool) {
    let listed = |folder: &str| disk.list(folder).unwrap_or_default();
    if is(disk, BASE, Kind::Folder) {
        let left: Vec<_> = listed(BASE)
            .into_iter()
            .filter(|found| found.name.starts_with("new-"))
            .collect();
        let ids: BTreeSet<_> = listed("modsget/ready")
            .into_iter()
            .chain(listed("modsget/old"))
            .map(|found| match found.name.strip_suffix(".txt") {
                Some(id) => id.to_owned(),
                None => found.name,
            })
            .filter(|id| vfs::mod_id_ok(id))
            .collect();
        if (!left.is_empty() || !ids.is_empty()) && disk.lock(Hold::Alone) {
            for id in &ids {
                let _ = settle(disk, id);
            }
            for found in left {
                let path = format!("{BASE}/{}", found.name);
                let _ = match found.kind {
                    Kind::Folder => remove_all(disk, &path),
                    _ => disk.remove(&path, false),
                };
            }
        }
    }
    disk.lock(if modded { Hold::Shared } else { Hold::Free });
}

fn write(
    disk: &impl Disk,
    folder: &str,
    archive: &archive::Archive<'_>,
    mut step: impl FnMut(u32) -> Result<(), Error>,
) -> Result<(), Error> {
    let mut made = BTreeSet::new();
    for entry in &archive.entries {
        for (at, _) in entry.path.match_indices('/') {
            let part = entry.path.get(..at).ok_or(Error::Archive)?;
            if made.insert(part) && !disk.folder(&format!("{folder}/{part}"))? {
                return Err(Error::Disk);
            }
        }
        step(entry.size)?;
        disk.create(&format!("{folder}/{}", entry.path), &entry.data()?)?;
    }
    Ok(())
}

pub(super) fn fresh(disk: &impl Disk, start: &str) -> Result<String, Error> {
    for n in 1..10_000u32 {
        let path = format!("{start}{n}");
        if disk.folder(&path)? {
            return Ok(path);
        }
    }
    Err(Error::Disk)
}

fn queue(
    disk: &impl Disk,
    want: &Wanted<'_>,
    new: &str,
    old: Option<[u8; 32]>,
) -> Result<(), Error> {
    let (ready, id) = (ready(want.id), want.id);
    let line = |key: &str, value: &[u8; 32]| {
        let text = hex(value);
        format!("{key} = {}\n", String::from_utf8_lossy(&text))
    };
    let mut text = line("tree", &want.release.tree);
    if let Some(old) = old {
        text.push_str(&line("old", &old));
    }
    let draft = format!("{new}.txt");
    own(disk, "modsget/ready")?;
    if is(disk, &ready, Kind::Folder) {
        discard(disk, &ready)?;
    }
    disk.create(&draft, text.as_bytes())?;
    if let Err(e) = disk.rename(&draft, &note_path(id), true) {
        let _ = disk.remove(&draft, false);
        return Err(e);
    }
    match disk.rename(new, &ready, false) {
        Err(_) if is(disk, &ready, Kind::Folder) => {
            let _ = remove_all(disk, new);
            Ok(())
        }
        done => done,
    }
}

fn put(
    disk: &impl Disk,
    want: &Wanted<'_>,
    seen: &[u8; 32],
    data: &[u8],
    wish: Wish,
    step: &mut dyn FnMut(u32, u32) -> bool,
) -> Result<bool, Error> {
    let (id, release) = (want.id, want.release);
    let makers = Makers::read(disk);
    let now = installed(disk, want, &makers)?;
    if now.state == State::Same {
        return Ok(false);
    }
    let asks = now.state == State::OtherMaker || now.new_maker;
    if now.tree != *seen
        || matches!(now.state, State::Mine | State::Newer) && !wish.replace
        || asks && !wish.maker
    {
        return Err(Error::Changed);
    }
    let take = || makers.take(disk, id, want.maker, &release.tree, &now.tree);
    if is(disk, &ready(id), Kind::Folder) && note(disk, id).tree == Some(release.tree) {
        return take().map(|()| true);
    }
    if disk.room()? < SPARE.saturating_add(release.unpacked.into()) {
        return Err(Error::DiskFull);
    }
    let total = release
        .unpacked
        .saturating_mul(2)
        .saturating_add(release.size);
    let mut done = 0u32;
    let mut step = |n: u32| {
        done = done.saturating_add(n);
        if step(done.min(total), total) {
            Err(Error::Stopped)
        } else {
            Ok(())
        }
    };
    step(0)?;
    let limits = match want.maker {
        Some(_) => &archive::OPEN_LIMITS,
        None => &archive::LIMITS,
    };
    let archive = archive::open_release(id, release, data, limits, &mut step)?;
    own(disk, BASE)?;
    let new = fresh(disk, NEW)?;
    let known = now.ours.then_some(now.tree);
    let queued = write(disk, &new, &archive, &mut step)
        .and_then(|()| step(0))
        .and_then(|()| take())
        .and_then(|()| queue(disk, want, &new, known));
    if let Err(e) = queued {
        let _ = remove_all(disk, &new);
        return Err(e);
    }
    if wish.loaded || !disk.lock(Hold::Alone) {
        return Ok(true);
    }
    let settled = settle(disk, id);
    let waits = is(disk, &ready(id), Kind::Folder);
    match settled {
        Err(Error::Linked) => Err(Error::Linked),
        Err(_) if waits => Ok(true),
        Err(e) => Err(e),
        Ok(()) if is(disk, &here(id), Kind::Folder) => Ok(false),
        Ok(()) => Err(Error::Disk),
    }
}

pub(super) fn install(
    disk: &impl Disk,
    want: &Wanted<'_>,
    seen: &[u8; 32],
    data: &[u8],
    wish: Wish,
    step: &mut dyn FnMut(u32, u32) -> bool,
) -> Result<bool, Error> {
    own(disk, "mods")?;
    real(disk)?;
    if !disk.lock(Hold::Shared) {
        return Err(Error::Disk);
    }
    let result = put(disk, want, seen, data, wish, step);
    disk.lock(if wish.keep { Hold::Shared } else { Hold::Free });
    result
}
