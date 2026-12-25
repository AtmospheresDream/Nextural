use super::super::place::remove_all;
use super::super::versions::*;
use super::place::{Memory, Node};
use super::*;

const FOEHNS: Shelf<'static> = Shelf {
    base: "versions",
    file: "foehn",
};
const DAY: i64 = 86_400;

fn line(name: &str, program: &[u8]) -> String {
    let sum = hex(&sha256(program));
    format!("{name} {}\n", String::from_utf8_lossy(&sum))
}

fn file(text: impl AsRef<[u8]>) -> Node {
    Node::File(text.as_ref().to_vec())
}

fn game() -> Memory {
    let disk = Memory::new();
    disk.put("nextural/nextural-mcp.exe", file("a tool"));
    disk.put("nextural/1.0.9/nextural.dll", file("MZ 9"));
    disk.put("nextural/1.1.0/nextural.dll", file("MZ 0"));
    disk.put("nextural/source/nextural.dll", file("MZ s"));
    disk.put("nextural/current.txt", file(line("1.1.0", b"MZ 0")));
    disk.put("nextural/tries.txt", file("1.1.0 ok\n"));
    disk
}

fn put(disk: &Memory, name: &str, program: &[u8]) -> Result<(), Error> {
    let lines = LOADERS.lines(disk);
    let keep = lines.iter().find(|line| line.name == "1.1.0");
    LOADERS.put(disk, keep, name, program)
}

fn whole(disk: &Memory) -> usize {
    let lines = LOADERS.lines(disk);
    for line in &lines {
        let Some(Node::File(data)) = disk.get(&format!("nextural/{}/nextural.dll", line.name))
        else {
            panic!("{} is missing", line.name);
        };
        assert_eq!(sha256(&data), line.sha256);
    }
    lines.len()
}

#[test]
fn a_new_loader_is_put_in_and_the_running_one_stays() {
    let disk = game();
    assert_eq!(put(&disk, "1.1.1", b"MZ 1"), Ok(()));
    let both = [line("1.1.1", b"MZ 1"), line("1.1.0", b"MZ 0")].concat();
    assert_eq!(disk.get("nextural/current.txt"), Some(file(both)));
    assert_eq!(whole(&disk), 2);
    assert!(!disk.has("nextural/1.0.9") && !disk.has("nextural/new-"));
    for kept in [
        "nextural-mcp.exe",
        "source/nextural.dll",
        "1.1.0/nextural.dll",
    ] {
        assert!(disk.has(&format!("nextural/{kept}")), "{kept}");
    }
    disk.put("nextural/tries.txt", file("1.1.1 2\n"));
    disk.put("nextural/1.1.1/nextural.dll", file("damaged"));
    assert_eq!(put(&disk, "1.1.1", b"MZ 1"), Ok(()));
    assert_eq!((whole(&disk), LOADERS.tried(&disk)), (2, None));
    assert_eq!(put(&disk, "1.1.0", b"MZ x"), Err(Error::Changed));
    disk.room.set(1000);
    assert_eq!(put(&disk, "1.1.2", b"MZ 2"), Err(Error::DiskFull));
    assert_eq!(whole(&disk), 2);
}

#[test]
fn a_cut_at_any_call_leaves_whole_loaders() {
    let start = game();
    start.put("nextural/1.1.1/nextural.dll", file("damaged"));
    let start = start.tree.borrow().clone();
    let disk = Memory::after(&start);
    put(&disk, "1.1.1", b"MZ 1").unwrap();
    for cut in 0..disk.steps.get() {
        let disk = Memory::after(&start);
        disk.left.set(Some(cut));
        let done = put(&disk, "1.1.1", b"MZ 1");
        let lines = whole(&disk);
        assert!(lines == 2 || lines == 1 && done.is_err(), "{cut}");
        disk.left.set(None);
        assert_eq!(put(&disk, "1.1.1", b"MZ 1"), Ok(()), "{cut}");
        assert!(whole(&disk) == 2 && !disk.has("nextural/new-"), "{cut}");
    }
}

#[test]
fn a_menu_that_was_reached_ends_the_tries() {
    let disk = game();
    disk.put("nextural/tries.txt", file("1.1.1 2\n"));
    assert_eq!(LOADERS.works(&disk, "1.1.0"), Ok(()));
    assert_eq!(disk.get("nextural/tries.txt"), Some(file("1.1.1 2\n")));
    assert_eq!(LOADERS.works(&disk, "1.1.1"), Ok(()));
    assert_eq!(disk.get("nextural/tries.txt"), Some(file("1.1.1 ok\n")));
}

struct Handed {
    version: &'static str,
    serial: u32,
    until: i64,
    signer: u8,
    program: Vec<u8>,
}

impl Handed {
    fn new(version: &'static str, serial: u32) -> Self {
        Self {
            version,
            serial,
            until: 300 * DAY,
            signer: 1,
            program: format!("\x7fELF {version}").into_bytes(),
        }
    }
    fn parts(&self) -> (Vec<u8>, Vec<u8>) {
        let archive = zip(&[Raw::stored("nextural/foehn", &self.program)]);
        let sum = String::from_utf8(hex(&sha256(&archive)).to_vec()).unwrap();
        let body = format!(
            "format = 1\nserial = {}\nmade = {DAY}\nuntil = {}\n[nextural {}]\n\
             loader = 5 {sum}\nfoehn = {} {sum}\n",
            self.serial,
            self.until,
            self.version,
            archive.len()
        );
        (signed(&pair(self.signer).0, body.as_bytes()), archive)
    }
    fn there(&self, game: &Memory) -> bool {
        let (list, archive) = self.parts();
        handed(game, &list, &sha256(&archive))
    }
    fn lay(&self, game: &Memory) {
        let (list, archive) = self.parts();
        hand(game, &list, &archive).unwrap();
        assert!(self.there(game) && !handed(game, &list, &[0; 32]));
    }
}

fn start(disk: &Memory, game: &Memory) -> (Result<(), Error>, Option<String>) {
    let given = "1.1.0".parse().unwrap();
    let taken = FOEHNS.take(disk, game, given, &[pair(1).1], 9 * DAY, 3);
    (taken, FOEHNS.choose(disk, given))
}

fn shelf() -> Memory {
    let disk = Memory::new();
    disk.put("versions", Node::Folder);
    disk
}

#[test]
fn a_signed_foehn_is_used_and_given_up_after_two_failed_starts() {
    let (disk, box_) = (shelf(), game());
    let new = |name: &str| Some(name.to_owned());
    assert_eq!(start(&disk, &box_), (Ok(()), None));
    Handed::new("1.1.1", 5).lay(&box_);
    assert_eq!(start(&disk, &box_), (Ok(()), new("1.1.1")));
    FOEHNS.works(&disk, "1.1.1").unwrap();
    Handed::new("1.1.2", 6).lay(&box_);
    for _ in 0..2 {
        assert_eq!(start(&disk, &box_), (Ok(()), new("1.1.2")));
    }
    assert_eq!(start(&disk, &box_), (Ok(()), new("1.1.1")));
    Handed::new("1.1.3", 7).lay(&box_);
    assert_eq!(start(&disk, &box_), (Ok(()), new("1.1.3")));
    assert!(disk.has("versions/1.1.1/foehn") && !disk.has("versions/1.1.2"));
    box_.put("nextural/for-foehn/list", file("damaged"));
    disk.put("versions/1.1.3/foehn", file("changed"));
    assert_eq!(start(&disk, &box_), (Err(Error::NotSigned), new("1.1.1")));
    disk.put("versions/1.1.1/foehn", file("changed"));
    assert_eq!(start(&disk, &box_), (Err(Error::NotSigned), None));
}

#[test]
fn a_lost_or_damaged_foehn_is_put_back() {
    let (disk, box_) = (shelf(), game());
    let lose = |version: &str, whole: bool| {
        if whole {
            remove_all(&disk, &format!("versions/{version}")).unwrap();
        } else {
            disk.put(&format!("versions/{version}/foehn"), file("\x7fEL"));
        }
    };
    for (version, serial) in [("1.1.1", 5), ("1.1.2", 6)] {
        let new = Handed::new(version, serial);
        new.lay(&box_);
        let used = (Ok(()), Some(version.to_owned()));
        assert_eq!(start(&disk, &box_), used);
        let lines = FOEHNS.lines(&disk);
        for whole in [true, false] {
            FOEHNS.works(&disk, version).unwrap();
            lose(version, whole);
            assert_eq!(start(&disk, &box_), used, "{version} {whole}");
            let path = format!("versions/{version}/foehn");
            assert_eq!(disk.get(&path), Some(file(&new.program)));
            assert_eq!(FOEHNS.lines(&disk), lines);
        }
        FOEHNS.works(&disk, version).unwrap();
    }
    disk.put("versions/tries.txt", file("1.1.2 2\n"));
    lose("1.1.2", true);
    assert_eq!(start(&disk, &box_), (Ok(()), Some("1.1.1".to_owned())));
    assert!(!disk.has("versions/1.1.2"));
}

#[test]
fn a_list_that_has_expired_is_handed_over_anew() {
    let (disk, box_) = (shelf(), game());
    let old = Handed {
        until: 8 * DAY,
        ..Handed::new("1.1.1", 5)
    };
    old.lay(&box_);
    assert_eq!(start(&disk, &box_), (Err(Error::Stale), None));
    let new = Handed::new("1.1.1", 6);
    assert!(!new.there(&box_));
    new.lay(&box_);
    assert_eq!(start(&disk, &box_), (Ok(()), Some("1.1.1".to_owned())));
}

#[test]
fn nothing_the_owner_did_not_sign_is_ever_started() {
    let refused = |of: Handed, why: Error| {
        let (disk, box_) = (shelf(), game());
        of.lay(&box_);
        assert_eq!(start(&disk, &box_), (Err(why), None), "{why:?}");
        assert!(!disk.has("versions/"));
    };
    let of = |version, serial| Handed::new(version, serial);
    refused(
        Handed {
            signer: 2,
            ..of("1.1.1", 5)
        },
        Error::NotSigned,
    );
    refused(of("1.1.1", 2), Error::OldList);
    refused(
        Handed {
            until: 8 * DAY,
            ..of("1.1.1", 5)
        },
        Error::Stale,
    );
    refused(
        Handed {
            program: b"#!/bin/sh\n".to_vec(),
            ..of("1.1.1", 5)
        },
        Error::Archive,
    );
    let (disk, box_) = (shelf(), game());
    of("1.1.0", 5).lay(&box_);
    assert_eq!(start(&disk, &box_), (Ok(()), None));
    of("1.1.1", 6).lay(&box_);
    box_.put("nextural/for-foehn/foehn.zip", file("something else"));
    assert_eq!(start(&disk, &box_), (Err(Error::Size), None));
    of("1.1.1", 6).lay(&box_);
    for path in ["nextural/for-foehn/foehn.zip", "nextural/for-foehn/list"] {
        let kept = box_.get(path).unwrap();
        box_.put(path, Node::Link);
        assert_eq!(start(&disk, &box_), (Err(Error::Disk), None), "{path}");
        box_.put(path, kept);
    }
    box_.put("nextural/for-foehn", Node::Link);
    assert_eq!(start(&disk, &box_), (Err(Error::Linked), None));
    assert!(!disk.has("versions/"));
    box_.put("nextural/for-foehn", Node::Folder);
    assert_eq!(start(&disk, &box_).1.as_deref(), Some("1.1.1"));
    of("1.1.2", 5).lay(&box_);
    assert_eq!(
        start(&disk, &box_),
        (Err(Error::OldList), Some("1.1.1".to_owned()))
    );
}
