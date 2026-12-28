use super::super::makers::Makers;
use super::super::place::*;
use super::*;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Node {
    File(Vec<u8>),
    Folder,
    Link,
}

#[derive(Default)]
pub(super) struct Memory {
    pub(super) tree: RefCell<BTreeMap<String, Node>>,
    pub(super) left: Cell<Option<u32>>,
    pub(super) full: Cell<Option<u32>>,
    pub(super) room: Cell<u64>,
    busy: Cell<bool>,
    open: RefCell<String>,
    held: Cell<Option<Hold>>,
    failures: Failures,
    pub(super) steps: Cell<u32>,
}

impl Memory {
    pub(super) fn new() -> Self {
        let disk = Self::default();
        disk.room.set(1 << 40);
        disk
    }
    pub(super) fn after(tree: &BTreeMap<String, Node>) -> Self {
        let disk = Self::new();
        *disk.tree.borrow_mut() = tree.clone();
        disk
    }
    fn alive(&self) -> Result<(), Error> {
        self.steps.set(self.steps.get() + 1);
        match self.left.get() {
            Some(0) => Err(Error::Disk),
            Some(n) => {
                self.left.set(Some(n - 1));
                Ok(())
            }
            None => Ok(()),
        }
    }
    fn inside(path: &str) -> String {
        let top = path.split('/').next().unwrap();
        assert!(
            ["mods", "modsget", "nextural", "versions"].contains(&top),
            "{path}"
        );
        assert!(
            !path.contains("..") && !path.contains('\\') && !path.ends_with('/'),
            "{path}"
        );
        path.to_owned()
    }
    pub(super) fn get(&self, path: &str) -> Option<Node> {
        self.tree.borrow().get(path).cloned()
    }
    pub(super) fn put(&self, path: &str, node: Node) {
        for (at, _) in path.match_indices('/') {
            self.tree
                .borrow_mut()
                .entry(path[..at].to_owned())
                .or_insert(Node::Folder);
        }
        self.tree.borrow_mut().insert(path.to_owned(), node);
    }
    fn unpack(&self, folder: &str, files: &[Raw]) {
        for file in files {
            let path = String::from_utf8(file.name[6..].to_vec()).unwrap();
            let data = if file.method == 8 {
                crate::content::inflated(&file.packed, file.size as usize).unwrap()
            } else {
                file.packed.clone()
            };
            self.put(&format!("{folder}/{path}"), Node::File(data));
        }
    }
    pub(super) fn below(&self, folder: &str) -> BTreeMap<String, Node> {
        let start = format!("{folder}/");
        let tree = self.tree.borrow();
        tree.iter()
            .filter_map(|(path, node)| Some((path.strip_prefix(&start)?.to_owned(), node.clone())))
            .collect()
    }
    pub(super) fn has(&self, start: &str) -> bool {
        self.tree
            .borrow()
            .keys()
            .any(|path| path.starts_with(start))
    }
}

impl Disk for Memory {
    fn failures(&self) -> &Failures {
        &self.failures
    }
    fn kind(&self, path: &str) -> Result<Kind, Error> {
        Ok(match self.get(&Self::inside(path)) {
            None => Kind::Absent,
            Some(Node::File(_)) => Kind::File,
            Some(Node::Folder) => Kind::Folder,
            Some(Node::Link) => Kind::Odd,
        })
    }
    fn list(&self, folder: &str) -> Result<Vec<Found>, Error> {
        if !matches!(
            self.get(&Self::inside(folder)),
            Some(Node::Folder | Node::Link)
        ) {
            return Err(Error::Disk);
        }
        let found = |(name, node): (String, Node)| {
            (!name.contains('/')).then_some(Found {
                size: if let Node::File(data) = &node {
                    data.len() as u64
                } else {
                    0
                },
                kind: match node {
                    Node::File(_) => Kind::File,
                    Node::Folder => Kind::Folder,
                    Node::Link => Kind::Odd,
                },
                name,
            })
        };
        Ok(self
            .below(folder)
            .into_iter()
            .rev()
            .filter_map(found)
            .collect())
    }
    fn read(&self, path: &str, max: usize) -> Result<Vec<u8>, Error> {
        match self.get(&Self::inside(path)) {
            Some(Node::File(data)) if data.len() <= max => Ok(data),
            _ => Err(Error::Disk),
        }
    }
    fn create(&self, path: &str, data: &[u8]) -> Result<(), Error> {
        let path = Self::inside(path);
        let parent = path.rsplit_once('/').unwrap().0;
        assert_eq!(self.get(parent), Some(Node::Folder), "{path}");
        if self.get(&path).is_some() {
            return Err(Error::Changed);
        }
        if self.alive().is_err() {
            if self.steps.get().is_multiple_of(2) {
                self.put(&path, Node::File(data[..data.len() / 2].to_vec()));
            }
            return Err(Error::Disk);
        }
        if let Some(left) = self.full.get() {
            if left == 0 {
                return Err(Error::DiskFull);
            }
            self.full.set(Some(left - 1));
        }
        self.put(&path, Node::File(data.to_vec()));
        Ok(())
    }
    fn folder(&self, path: &str) -> Result<bool, Error> {
        let path = Self::inside(path);
        if self.get(&path).is_some() {
            return Ok(false);
        }
        self.alive()?;
        self.put(&path, Node::Folder);
        Ok(true)
    }
    fn rename(&self, from: &str, to: &str, replace: bool) -> Result<(), Error> {
        let (from, to) = (Self::inside(from), Self::inside(to));
        let Some(node) = self.get(&from) else {
            return Err(Error::Disk);
        };
        assert_eq!(
            self.get(to.rsplit_once('/').unwrap().0),
            Some(Node::Folder),
            "{to}"
        );
        if self.get(&to).is_some() && !replace {
            return Err(Error::Changed);
        }
        let open = self.open.borrow().clone();
        if from == open {
            return Err(Error::Disk);
        }
        self.alive()?;
        let below = self.below(&from);
        let mut tree = self.tree.borrow_mut();
        tree.remove(&from);
        tree.insert(to.clone(), node);
        for (path, node) in below {
            tree.remove(&format!("{from}/{path}"));
            tree.insert(format!("{to}/{path}"), node);
        }
        Ok(())
    }
    fn remove(&self, path: &str, folder: bool) -> Result<(), Error> {
        let path = Self::inside(path);
        let right = match self.get(&path) {
            Some(Node::Folder) => folder && self.below(&path).is_empty(),
            Some(Node::File(_)) => !folder,
            _ => false,
        };
        if !right {
            return Err(Error::Disk);
        }
        self.alive()?;
        self.tree.borrow_mut().remove(&path);
        Ok(())
    }
    fn room(&self) -> Result<u64, Error> {
        Ok(self.room.get())
    }
    fn lock(&self, how: Hold) -> bool {
        if how == Hold::Alone && self.busy.get() {
            return false;
        }
        self.held.set(Some(how));
        true
    }
}

struct Case {
    data: Vec<u8>,
    release: Release,
    known: Vec<[u8; 32]>,
    maker: Option<[u8; 32]>,
}

impl Case {
    pub(super) fn new(version: &str, older: &[&str]) -> Self {
        let data = zip(&sample(version));
        let release = release_of(version, &data);
        let mut known = vec![release.tree];
        known.extend(older.iter().map(|v| release_of(v, &zip(&sample(v))).tree));
        Self {
            data,
            release,
            known,
            maker: None,
        }
    }
    fn by(version: &str, maker: u8) -> Self {
        Self {
            maker: Some([maker; 32]),
            ..Self::new(version, &[])
        }
    }
    fn want(&self) -> Wanted<'_> {
        Wanted {
            unsigned: false,
            id: "ember",
            release: &self.release,
            known: &self.known,
            maker: self.maker,
        }
    }
    fn look(&self, disk: &Memory) -> Local {
        look(disk, &self.want()).unwrap()
    }
    fn install(&self, disk: &Memory, wish: Wish) -> Result<bool, Error> {
        let seen = look(disk, &self.want()).map(|l| l.tree).unwrap_or_default();
        install(disk, &self.want(), &seen, &self.data, wish, &mut |_, _| {
            false
        })
    }
    fn files(&self, version: &str) -> BTreeMap<String, Node> {
        let disk = Memory::new();
        disk.unpack("mods/ember", &sample(version));
        disk.below("mods/ember")
    }
}

const PLAIN: Wish = Wish {
    replace: false,
    loaded: false,
    keep: false,
    maker: false,
};

const YES: Wish = Wish {
    maker: true,
    ..PLAIN
};

const MAKERS: &str = "modsget/makers.txt";

#[test]
fn a_new_mod_is_put_in_place_whole() {
    let (disk, case) = (Memory::new(), Case::new("1.0.0", &[]));
    assert_eq!(case.look(&disk).state, State::Absent);
    let calls = RefCell::new(Vec::new());
    let mut step = |done, total| {
        calls.borrow_mut().push((done, total));
        false
    };
    let done = install(&disk, &case.want(), &[0; 32], &case.data, PLAIN, &mut step);
    assert_eq!(done, Ok(false));
    assert_eq!(disk.below("mods/ember"), case.files("1.0.0"));
    let found = case.look(&disk);
    assert_eq!(
        (found.state, found.tree, found.saves_lost),
        (State::Same, case.release.tree, false)
    );
    assert_eq!(found.version, case.release.version);
    assert!(
        !disk.has("modsget/new-")
            && !disk.has("modsget/ready/ember")
            && !disk.has("modsget/old/ember")
    );
    let calls = calls.into_inner();
    assert!(calls.is_sorted() && calls.last().is_some_and(|(done, total)| done == total));
    assert_eq!(disk.held.get(), Some(Hold::Free));
    assert_eq!(case.install(&disk, PLAIN), Ok(false));
}

#[test]
fn the_state_of_a_folder_is_told_from_its_files() {
    let (disk, mut case) = (Memory::new(), Case::new("1.1.0", &["1.0.0"]));
    disk.unpack("mods/ember", &sample("1.0.0"));
    let found = case.look(&disk);
    assert_eq!((found.state, found.saves_lost), (State::Update, true));
    case.release.saves_from = vec!["1.0.0".parse().unwrap()];
    assert!(!case.look(&disk).saves_lost);
    for path in ["log.txt", "store.dat", "save/slot0.txt"] {
        disk.put(&format!("mods/ember/{path}"), Node::File(b"mine".to_vec()));
        assert_eq!(case.look(&disk).state, State::Update, "{path}");
    }
    let update = disk.tree.borrow().clone();
    for (path, node) in [
        ("notes.txt", Node::File(Vec::new())),
        ("scripts/log.txt", Node::File(Vec::new())),
        ("mod.txt", Node::File(b"x".to_vec())),
        ("scripts/link.luau", Node::Link),
        ("log.txt", Node::Link),
        ("save", Node::Link),
        ("maps/map_one/\u{1}.png", Node::Link),
        (&"deep/".repeat(30), Node::Folder),
    ] {
        let disk = Memory::after(&update);
        disk.put(&format!("mods/ember/{}", path.trim_end_matches('/')), node);
        assert_eq!(case.look(&disk).state, State::Mine, "{path}");
    }
    let newer = Memory::new();
    newer.unpack("mods/ember", &sample("1.2.0"));
    assert_eq!(case.look(&newer).state, State::Newer);
    let link = Memory::new();
    link.put("mods/ember", Node::Link);
    assert_eq!(case.look(&link).state, State::Link);
    let all = Memory::after(&link.tree.borrow());
    all.put("mods", Node::Link);
    assert_eq!(case.look(&all).state, State::ModsLink);
    let file = Memory::new();
    file.put("mods/ember", Node::File(Vec::new()));
    assert_eq!(look(&file, &case.want()), Err(Error::Disk));
    assert_eq!(
        case.install(
            &link,
            Wish {
                replace: true,
                ..PLAIN
            }
        ),
        Err(Error::Linked)
    );
    assert_eq!(link.get("mods/ember"), Some(Node::Link));
    let many = Memory::new();
    for n in 0..FILES_MAX + 1 {
        many.put(&format!("mods/ember/{n}"), Node::File(Vec::new()));
    }
    assert_eq!(case.look(&many).state, State::Mine);
}

#[test]
fn a_linked_folder_of_the_loader_is_told_from_a_linked_mod() {
    let case = Case::new("1.1.0", &["1.0.0"]);
    for (path, state) in [
        ("mods", State::Absent),
        ("modsget", State::Update),
        ("modsget/ready", State::Update),
        ("modsget/old", State::Update),
    ] {
        let disk = Memory::new();
        if state != State::Absent {
            disk.unpack("mods/ember", &sample("1.0.0"));
        }
        disk.put(path, Node::Link);
        let before = disk.tree.borrow().clone();
        for loaded in [false, true] {
            let wish = Wish { loaded, ..PLAIN };
            assert_eq!(case.install(&disk, wish), Err(Error::Linked), "{path}");
        }
        assert_eq!(case.look(&disk).state, state, "{path}");
        assert_eq!(*disk.tree.borrow(), before, "{path}");
    }
}

#[test]
fn a_start_never_touches_what_lies_behind_a_link() {
    let case = Case::new("1.1.0", &["1.0.0"]);
    for linked in ["mods", "modsget", "modsget/ready", "modsget/old"] {
        for ready in [false, true] {
            let disk = Memory::new();
            disk.put("mods/use.lock", Node::File(Vec::new()));
            if ready {
                disk.unpack("mods/ember", &sample("1.0.0"));
                let wish = Wish {
                    loaded: true,
                    ..PLAIN
                };
                assert_eq!(case.install(&disk, wish), Ok(true));
            }
            for folder in ["modsget/ready", "modsget/old"] {
                disk.put(
                    &format!("{folder}/holiday/deep/a.txt"),
                    Node::File(Vec::new()),
                );
                disk.put(&format!("{folder}/work"), Node::Folder);
                disk.put(&format!("{folder}/notes.txt"), Node::File(Vec::new()));
            }
            disk.put(linked, Node::Link);
            let before = disk.tree.borrow().clone();
            begin(&disk, true);
            assert_eq!(*disk.tree.borrow(), before, "{linked} {ready}");
        }
    }
}

#[test]
fn an_update_replaces_known_files_and_keeps_changed_ones() {
    let case = Case::new("1.1.0", &["1.0.0"]);
    let disk = Memory::new();
    disk.unpack("mods/ember", &sample("1.0.0"));
    disk.put("mods/ember/log.txt", Node::File(b"log".to_vec()));
    assert_eq!(case.install(&disk, PLAIN), Ok(false));
    assert_eq!(disk.below("mods/ember"), case.files("1.1.0"));
    assert!(!disk.has("modsget/kept/ember") && !disk.has("modsget/old/ember"));

    for (path, needs) in [
        ("notes.txt", true),
        ("store.dat", false),
        ("save/slot0.txt", false),
    ] {
        let disk = Memory::new();
        disk.unpack("mods/ember", &sample("1.0.0"));
        disk.put(&format!("mods/ember/{path}"), Node::File(b"mine".to_vec()));
        let before = disk.below("mods/ember");
        if needs {
            assert_eq!(case.install(&disk, PLAIN), Err(Error::Changed));
            assert_eq!(disk.below("mods/ember"), before);
            assert!(!disk.has("modsget/"));
        }
        assert_eq!(
            case.install(
                &disk,
                Wish {
                    replace: needs,
                    ..PLAIN
                }
            ),
            Ok(false)
        );
        assert_eq!(disk.below("mods/ember"), case.files("1.1.0"));
        assert_eq!(disk.below("modsget/kept/ember-1"), before, "{path}");
    }

    let disk = Memory::new();
    disk.unpack("mods/ember", &sample("1.0.0"));
    let seen = case.look(&disk);
    disk.put("mods/ember/notes.txt", Node::File(Vec::new()));
    let wish = Wish {
        replace: true,
        ..PLAIN
    };
    let late = install(
        &disk,
        &case.want(),
        &seen.tree,
        &case.data,
        wish,
        &mut |_, _| false,
    );
    assert_eq!(late, Err(Error::Changed));
}

#[test]
fn a_mod_in_use_waits_for_the_next_start() {
    let case = Case::new("1.1.0", &["1.0.0"]);
    for loaded in [true, false] {
        let disk = Memory::new();
        disk.unpack("mods/ember", &sample("1.0.0"));
        disk.busy.set(!loaded);
        let wish = Wish {
            loaded,
            keep: true,
            ..PLAIN
        };
        assert_eq!(case.install(&disk, wish), Ok(true));
        assert_eq!(disk.held.get(), Some(Hold::Shared));
        assert_eq!(disk.below("mods/ember"), case.files("1.0.0"));
        assert_eq!(case.look(&disk).state, State::Waiting);
        assert_eq!(case.look(&disk).version, case.release.version);
        assert_eq!(case.install(&disk, wish), Ok(true));
        disk.busy.set(true);
        begin(&disk, true);
        assert_eq!(case.look(&disk).state, State::Waiting);
        disk.busy.set(false);
        begin(&disk, true);
        assert_eq!(disk.held.get(), Some(Hold::Shared));
        assert_eq!(disk.below("mods/ember"), case.files("1.1.0"));
        assert_eq!(case.look(&disk).state, State::Same);
        assert!(!disk.has("modsget/ready/") && !disk.has("modsget/old/"));
    }
    let disk = Memory::new();
    disk.unpack("mods/ember", &sample("1.0.0"));
    *disk.open.borrow_mut() = "mods/ember".to_owned();
    assert_eq!(case.install(&disk, PLAIN), Err(Error::Disk));
    assert_eq!(case.look(&disk).state, State::Blocked);
    assert_eq!(disk.below("mods/ember"), case.files("1.0.0"));
    disk.open.borrow_mut().clear();
    begin(&disk, false);
    assert_eq!(disk.held.get(), Some(Hold::Free));
    assert_eq!(disk.below("mods/ember"), case.files("1.1.0"));
}

#[test]
fn a_failed_second_move_puts_the_old_folder_back() {
    let case = Case::new("1.1.0", &["1.0.0"]);
    let disk = Memory::new();
    disk.unpack("mods/ember", &sample("1.0.0"));
    *disk.open.borrow_mut() = "modsget/ready/ember".to_owned();
    assert_eq!(case.install(&disk, PLAIN), Err(Error::Disk));
    assert_eq!(disk.below("mods/ember"), case.files("1.0.0"));
    assert_eq!(case.look(&disk).state, State::BlockedReady);

    let disk = Memory::new();
    disk.unpack("modsget/old/ember", &sample("1.0.0"));
    disk.put("modsget/ready/ember/mod.txt", Node::File(b"half".to_vec()));
    disk.put("mods/use.lock", Node::File(Vec::new()));
    begin(&disk, true);
    assert_eq!(disk.below("mods/ember"), case.files("1.0.0"));
    assert!(!disk.has("modsget/old/") && !disk.has("modsget/ready/"));
}

#[test]
fn a_waiting_folder_is_checked_again() {
    let case = Case::new("1.1.0", &["1.0.0"]);
    for (path, node) in [
        (
            "modsget/ready/ember/scripts/main.luau",
            Node::File(b"other".to_vec()),
        ),
        (
            "modsget/ready/ember/scripts/more.luau",
            Node::File(b"other".to_vec()),
        ),
        ("modsget/ready/ember/scripts/link.luau", Node::Link),
        (
            "modsget/ready/ember.txt",
            Node::File(b"tree = 12\n".to_vec()),
        ),
    ] {
        let disk = Memory::new();
        disk.unpack("mods/ember", &sample("1.0.0"));
        assert_eq!(
            case.install(
                &disk,
                Wish {
                    loaded: true,
                    ..PLAIN
                }
            ),
            Ok(true)
        );
        disk.put(path, node);
        begin(&disk, true);
        assert_eq!(disk.below("mods/ember"), case.files("1.0.0"), "{path}");
        assert!(!disk.has("modsget/ready/ember/"));
        assert_eq!(case.install(&disk, PLAIN), Ok(false));
    }
    let disk = Memory::new();
    disk.put("modsget/ready/con/mod.txt", Node::File(Vec::new()));
    disk.put("modsget/ready/Ember/mod.txt", Node::File(Vec::new()));
    begin(&disk, true);
    assert!(!disk.has("mods/"));
}

#[test]
fn refusals_leave_nothing_behind() {
    let case = Case::new("1.0.0", &[]);
    let fails = |disk: &Memory, data: &[u8], stop: u32| {
        let calls = Cell::new(0);
        let mut step = |_, _| {
            calls.set(calls.get() + 1);
            calls.get() == stop
        };
        let result = install(disk, &case.want(), &[0; 32], data, PLAIN, &mut step);
        assert!(!disk.has("mods/") && !disk.has("modsget/new-") && !disk.has("modsget/ready/"));
        assert_eq!(disk.held.get(), Some(Hold::Free));
        result
    };
    let disk = Memory::new();
    disk.room
        .set(u64::from(case.release.unpacked) + (16 << 20) - 1);
    assert_eq!(fails(&disk, &case.data, 0), Err(Error::DiskFull));
    disk.room.set(u64::from(case.release.unpacked) + (16 << 20));
    assert_eq!(fails(&disk, &case.data[1..], 0), Err(Error::Size));
    let mut other = case.data.clone();
    other[50] ^= 1;
    assert_eq!(fails(&disk, &other, 0), Err(Error::Hash));
    assert!(!disk.has("modsget"));
    for stop in 1..=15 {
        assert_eq!(
            fails(&disk, &case.data, stop),
            Err(Error::Stopped),
            "{stop}"
        );
    }
    for writes in 0..7 {
        disk.full.set(Some(writes));
        assert_eq!(
            fails(&disk, &case.data, 0),
            Err(Error::DiskFull),
            "{writes}"
        );
    }
    disk.full.set(None);
    assert_eq!(case.install(&disk, PLAIN), Ok(false));
}

#[test]
fn a_cut_at_any_moment_leaves_a_whole_mod() {
    for (before, extra, wish) in [
        (None, None, PLAIN),
        (Some("1.0.0"), None, PLAIN),
        (Some("1.0.0"), Some("save/slot0.txt"), PLAIN),
        (
            Some("1.0.0"),
            Some("notes.txt"),
            Wish {
                replace: true,
                ..PLAIN
            },
        ),
        (
            Some("1.0.0"),
            None,
            Wish {
                loaded: true,
                ..PLAIN
            },
        ),
    ] {
        let case = Case::new("1.1.0", &["1.0.0"]);
        let start = Memory::new();
        start.put("mods/other/mod.txt", Node::File(b"other".to_vec()));
        if let Some(version) = before {
            start.unpack("mods/ember", &sample(version));
        }
        if let Some(extra) = extra {
            start.put(&format!("mods/ember/{extra}"), Node::File(b"mine".to_vec()));
        }
        let old = start.below("mods/ember");
        let new = case.files("1.1.0");
        let start = start.tree.borrow().clone();
        let (mut whole, mut cuts) = (0, 0);
        for cut in 0..200 {
            let first = Memory::after(&start);
            first.left.set(Some(cut));
            let done = case.install(&first, wish);
            if first.left.get() != Some(0) {
                break;
            }
            cuts += 1;
            for again in 0..60 {
                let second = Memory::after(&first.tree.borrow());
                second.left.set(Some(again));
                begin(&second, true);
                let ended = second.left.get() != Some(0);
                let last = Memory::after(&second.tree.borrow());
                begin(&last, true);
                let now = last.below("mods/ember");
                assert!(
                    now == old || now == new,
                    "{before:?} {cut} {again} {done:?} {now:#?}"
                );
                assert!(last.has("mods/other/mod.txt"));
                assert!(
                    !last.has("modsget/new-")
                        && !last.has("modsget/ready/")
                        && !last.has("modsget/old/"),
                    "{cut} {again}"
                );
                if now == new {
                    whole += 1;
                    if extra.is_some() {
                        assert_eq!(last.below("modsget/kept/ember-1"), old, "{cut} {again}");
                    }
                }
                if extra.is_none() {
                    assert!(!last.has("modsget/kept/"), "{cut} {again}");
                }
                let update = case.install(
                    &last,
                    Wish {
                        loaded: false,
                        ..wish
                    },
                );
                assert_eq!(update, Ok(false));
                assert_eq!(last.below("mods/ember"), new);
                if ended {
                    break;
                }
            }
        }
        assert!(cuts > 15 && whole > 0, "{cuts} {whole}");
    }
}

#[test]
fn the_highest_serial_is_remembered() {
    let disk = Memory::new();
    assert_eq!(serial(&disk, STATE), 0);
    remember(&disk, 41).unwrap();
    remember(&disk, 42).unwrap();
    assert_eq!(serial(&disk, STATE), 42);
    for cut in 0..4 {
        let cutting = Memory::after(&disk.tree.borrow());
        cutting.left.set(Some(cut));
        let _ = remember(&cutting, 43);
        assert!([42, 43].contains(&serial(&cutting, STATE)), "{cut}");
        let next = Memory::after(&cutting.tree.borrow());
        remember(&next, 44).unwrap();
        assert_eq!(serial(&next, STATE), 44);
    }
    disk.put("modsget/state.txt", Node::File(b"serial = many\n".to_vec()));
    assert_eq!(serial(&disk, STATE), 0);
}

fn makers(disk: &Memory) -> String {
    match disk.get(MAKERS) {
        Some(Node::File(data)) => String::from_utf8(data).unwrap(),
        _ => String::new(),
    }
}

#[test]
fn an_unsigned_replacement_respects_saves_and_a_waiting_update() {
    let disk = Memory::new();
    let first = Case::by("1.0.0", 1);
    let next = Case::by("1.1.0", 1);
    first.install(&disk, YES).unwrap();
    let mut other = Case::new("1.0.1", &[]);
    let unsigned = |case: &Case| {
        look(
            &disk,
            &Wanted {
                unsigned: true,
                ..case.want()
            },
        )
        .unwrap()
    };
    let seen = unsigned(&other);
    assert_eq!(seen.state, State::Mine);
    assert!(seen.saves_lost);
    other.release.saves_from.push(first.release.version);
    assert!(!unsigned(&other).saves_lost);
    assert!(
        next.install(
            &disk,
            Wish {
                loaded: true,
                ..YES
            }
        )
        .unwrap()
    );
    let recorded = makers(&disk);
    let want = Wanted {
        unsigned: true,
        ..other.want()
    };
    assert_eq!(
        install(
            &disk,
            &want,
            &seen.tree,
            &other.data,
            Wish {
                loaded: true,
                replace: true,
                ..PLAIN
            },
            &mut |_, _| false
        ),
        Err(Error::Changed)
    );
    assert_eq!(makers(&disk), recorded);
    assert_eq!(unsigned(&other).state, State::Pending);
    assert_eq!(unsigned(&other).version, next.release.version);
    begin(&disk, true);
    assert_eq!(next.look(&disk).state, State::Same);
}

#[test]
fn an_unsigned_copy_never_inherits_the_maker() {
    let disk = Memory::new();
    let first = Case::by("1.0.0", 1);
    assert_eq!(first.install(&disk, YES), Ok(false));
    let before = disk.below("mods/ember");
    let recorded = makers(&disk);
    let next = Case::new("1.1.0", &[]);
    let want = Wanted {
        unsigned: true,
        known: &[],
        ..next.want()
    };
    let seen = look(&disk, &want).unwrap();
    assert_eq!(seen.state, State::Mine);
    let put = |replace| {
        install(
            &disk,
            &want,
            &seen.tree,
            &next.data,
            Wish { replace, ..PLAIN },
            &mut |_, _| false,
        )
    };
    assert_eq!(put(false), Err(Error::Changed));
    disk.full.set(Some(2));
    assert_eq!(put(true), Err(Error::DiskFull));
    assert_eq!(disk.below("mods/ember"), before);
    disk.full.set(None);
    assert_eq!(put(true), Ok(false));
    assert_eq!(disk.below("modsget/kept/ember-1"), before);
    assert_eq!(makers(&disk), recorded);
    assert_eq!(Case::by("1.2.0", 1).look(&disk).state, State::Mine);
}

#[test]
fn an_author_is_asked_about_once() {
    let (disk, first) = (Memory::new(), Case::by("1.0.0", 1));
    let found = first.look(&disk);
    assert_eq!((found.state, found.new_maker), (State::Absent, true));
    assert_eq!(first.install(&disk, PLAIN), Err(Error::Changed));
    assert!(!disk.has("mods/") && !disk.has("modsget"));
    assert_eq!(first.install(&disk, YES), Ok(false));
    let (key, tree) = (text(&[1; 32]), text(&first.release.tree));
    assert_eq!(
        makers(&disk),
        format!("known = {key}\nmod = ember {key} {tree}\n")
    );
    let found = first.look(&disk);
    assert_eq!((found.state, found.new_maker), (State::Same, false));

    let mut next = Case::by("1.1.0", 1);
    next.release.saves_from = vec!["1.0.0".parse().unwrap()];
    let found = next.look(&disk);
    assert_eq!(
        (found.state, found.new_maker, found.saves_lost),
        (State::Update, false, false)
    );
    assert_eq!(next.install(&disk, PLAIN), Ok(false));
    assert_eq!(disk.below("mods/ember"), next.files("1.1.0"));
    assert!(!disk.has("modsget/kept"));
    assert_eq!(first.look(&disk).state, State::Newer);
}

#[test]
fn an_update_comes_only_from_the_same_maker() {
    let start = Memory::new();
    assert_eq!(Case::by("1.0.0", 1).install(&start, YES), Ok(false));
    let other = Case::by("1.1.0", 2);
    let owner = Case::new("1.1.0", &["1.0.0"]);
    for case in [&other, &owner] {
        for changed in [false, true] {
            let disk = Memory::after(&start.tree.borrow());
            if changed {
                disk.put("mods/ember/notes.txt", Node::File(b"mine".to_vec()));
            }
            let old = disk.below("mods/ember");
            assert_eq!(case.look(&disk).state, State::OtherMaker);
            let replace = Wish {
                replace: true,
                ..PLAIN
            };
            for wish in [PLAIN, replace] {
                assert_eq!(case.install(&disk, wish), Err(Error::Changed));
            }
            assert_eq!(disk.below("mods/ember"), old);
            assert_eq!(case.install(&disk, YES), Ok(false));
            assert_eq!(case.look(&disk).state, State::Same);
            assert_eq!(disk.below("modsget/kept/ember-1"), old);
            assert_eq!(
                Case::by("1.2.0", 1).look(&disk).state,
                State::OtherMaker,
                "the way back asks too"
            );
        }
    }
    let disk = Memory::new();
    assert_eq!(owner.install(&disk, PLAIN), Ok(false));
    assert!(makers(&disk).starts_with("mod = ember owner "));
    assert_eq!(Case::by("1.2.0", 1).look(&disk).state, State::OtherMaker);
    assert_eq!(Case::new("1.2.0", &[]).look(&disk).state, State::Update);
}

#[test]
fn a_changed_or_unknown_folder_is_the_players() {
    let disk = Memory::new();
    assert_eq!(Case::by("1.0.0", 1).install(&disk, YES), Ok(false));
    let next = Case::by("1.1.0", 1);
    let same_number = Case {
        release: Release {
            tree: [9; 32],
            ..Case::by("1.0.0", 1).release
        },
        known: vec![[9; 32]],
        ..Case::by("1.0.0", 1)
    };
    assert_eq!(same_number.look(&disk).state, State::Mine);
    let changed = Memory::after(&disk.tree.borrow());
    changed.put("mods/ember/notes.txt", Node::File(b"mine".to_vec()));
    assert_eq!(next.look(&changed).state, State::Mine);
    assert_eq!(next.install(&changed, PLAIN), Err(Error::Changed));
    let replace = Wish {
        replace: true,
        ..PLAIN
    };
    assert_eq!(next.install(&changed, replace), Ok(false));
    assert!(changed.has("modsget/kept/ember-1/notes.txt"));

    disk.remove(MAKERS, false).unwrap();
    let found = next.look(&disk);
    assert_eq!((found.state, found.new_maker), (State::Mine, true));
    assert_eq!(next.install(&disk, replace), Err(Error::Changed));
    let both = Wish {
        replace: true,
        ..YES
    };
    assert_eq!(next.install(&disk, both), Ok(false));
    disk.put(
        MAKERS,
        Node::File(b"known = 12\nmod = ember x\n\0".to_vec()),
    );
    assert_eq!(Case::by("1.2.0", 1).look(&disk).state, State::Mine);
}

#[test]
fn a_cut_never_makes_an_update_of_the_same_author_look_strange() {
    for loaded in [false, true] {
        let start = Memory::new();
        assert_eq!(Case::by("1.0.0", 1).install(&start, YES), Ok(false));
        let case = Case::by("1.1.0", 1);
        let wish = Wish { loaded, ..PLAIN };
        for cut in 0..200 {
            let first = Memory::after(&start.tree.borrow());
            first.left.set(Some(cut));
            let _ = case.install(&first, wish);
            if first.left.get() != Some(0) {
                assert!(cut > 10);
                break;
            }
            let last = Memory::after(&first.tree.borrow());
            begin(&last, true);
            let found = case.look(&last);
            assert!(
                matches!(found.state, State::Same | State::Update) && !found.new_maker,
                "{cut} {found:?}"
            );
            assert!(!last.has("modsget/kept"), "{cut}");
        }
    }
}

#[test]
fn a_program_in_an_open_archive_is_refused_when_installing() {
    let mut files = sample("1.0.0");
    files.insert(4, Raw::stored("ember/scripts/a.dll", b"MZ"));
    let data = zip(&files);
    let mut case = Case::by("1.0.0", 1);
    (case.release.size, case.release.sha256) = (data.len() as u32, sha256(&data));
    (case.release.files, case.data) = (files.len() as u32, data);
    let disk = Memory::new();
    assert_eq!(case.install(&disk, YES), Err(Error::Archive));
    assert!(!disk.has("mods/") && !disk.has(MAKERS));
}

#[test]
fn a_serial_is_kept_for_each_of_the_last_four_site_keys() {
    let disk = Memory::new();
    for key in 1..=6 {
        Makers::read(&disk)
            .saw(&disk, &[[key; 32]], u32::from(key))
            .unwrap();
    }
    Makers::read(&disk).saw(&disk, &[[3; 32]], 9).unwrap();
    let found = Makers::read(&disk).serials().to_vec();
    assert_eq!(
        found,
        [([4; 32], 4), ([5; 32], 5), ([6; 32], 6), ([3; 32], 9)]
    );
    assert!(!Makers::read(&disk).any_open(&disk));
    assert_eq!(Case::by("1.0.0", 1).install(&disk, YES), Ok(false));
    assert_eq!(Makers::read(&disk).serials(), found);
    assert!(Makers::read(&disk).any_open(&disk));
}
