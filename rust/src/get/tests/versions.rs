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
    beside: &'static str,
    from: Option<Build>,
}

impl Handed {
    fn new(version: &'static str, serial: u32) -> Self {
        Self {
            version,
            serial,
            until: 300 * DAY,
            signer: 1,
            program: format!("\x7fELF {version}").into_bytes(),
            beside: "",
            from: None,
        }
    }
    fn parts(&self) -> (Vec<u8>, Vec<u8>) {
        let archive = zip(&[Raw::stored("nextural/foehn", &self.program)]);
        let sum = String::from_utf8(hex(&sha256(&archive)).to_vec()).unwrap();
        let mut body = format!(
            "format = 1\nserial = {}\nmade = {DAY}\nuntil = {}\n",
            self.serial, self.until
        );
        for (version, sum) in [(self.version, &*sum), (self.beside, &"0".repeat(64))] {
            if !version.is_empty() {
                let kind = if version.contains('-') {
                    "beta"
                } else {
                    "nextural"
                };
                let size = archive.len();
                body.push_str(&format!(
                    "[{kind} {version}]\nloader = 5 {sum}\nfoehn = {size} {sum}\n"
                ));
            }
        }
        (signed(&pair(self.signer).0, body.as_bytes()), archive)
    }
    fn there(&self, game: &Memory) -> bool {
        let (list, archive) = self.parts();
        handed(game, &list, &sha256(&archive))
    }
    fn lay(&self, game: &Memory) {
        let (list, archive) = self.parts();
        hand(game, &list, &archive, self.from).unwrap();
        assert!(self.there(game) && !handed(game, &list, &[0; 32]));
    }
    fn put_in(&self, game: &Memory) {
        self.lay(game);
        loader(game, self.version);
    }
}

fn loader(game: &Memory, name: &str) {
    game.put("nextural/current.txt", file(line(name, b"MZ new")));
}

fn start(disk: &Memory, game: &Memory) -> (Result<(), Error>, Option<String>) {
    start_of(disk, game, "1.1.0")
}

fn start_of(disk: &Memory, game: &Memory, given: &str) -> (Result<(), Error>, Option<String>) {
    let given = given.parse().unwrap();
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
    Handed::new("1.1.1", 5).put_in(&box_);
    assert_eq!(start(&disk, &box_), (Ok(()), new("1.1.1")));
    FOEHNS.works(&disk, "1.1.1").unwrap();
    Handed::new("1.1.2", 6).put_in(&box_);
    for _ in 0..2 {
        assert_eq!(start(&disk, &box_), (Ok(()), new("1.1.2")));
    }
    assert_eq!(start(&disk, &box_), (Ok(()), new("1.1.1")));
    Handed::new("1.1.3", 7).put_in(&box_);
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
        new.put_in(&box_);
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
    old.put_in(&box_);
    assert_eq!(start(&disk, &box_), (Err(Error::Stale), None));
    let new = Handed::new("1.1.1", 6);
    assert!(!new.there(&box_));
    new.put_in(&box_);
    assert_eq!(start(&disk, &box_), (Ok(()), Some("1.1.1".to_owned())));
}

#[test]
fn nothing_the_owner_did_not_sign_is_ever_started() {
    let refused = |of: Handed, why: Error| {
        let (disk, box_) = (shelf(), game());
        of.put_in(&box_);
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
    of("1.1.0", 5).put_in(&box_);
    assert_eq!(start(&disk, &box_), (Ok(()), None));
    of("1.1.1", 6).put_in(&box_);
    box_.put("nextural/for-foehn/foehn.zip", file("something else"));
    assert_eq!(start(&disk, &box_), (Err(Error::Size), None));
    of("1.1.1", 6).put_in(&box_);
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
    of("1.1.2", 5).put_in(&box_);
    assert_eq!(
        start(&disk, &box_),
        (Err(Error::OldList), Some("1.1.1".to_owned()))
    );
}

#[test]
fn a_beta_is_used_like_any_other_version_and_the_finished_one_after_it() {
    let (disk, box_) = (shelf(), game());
    let new = |name: &str| (Ok(()), Some(name.to_owned()));
    let steps = [
        ("1.1.1-beta.2", 5, "1.1.0"),
        ("1.1.1-beta.10", 6, "1.1.0"),
        ("1.1.1", 7, ""),
    ];
    for (version, serial, beside) in steps {
        Handed {
            beside,
            ..Handed::new(version, serial)
        }
        .put_in(&box_);
        assert_eq!(start(&disk, &box_), new(version));
        FOEHNS.works(&disk, version).unwrap();
    }
    assert!(disk.has("versions/1.1.1-beta.10/") && !disk.has("versions/1.1.1-beta.2/"));
    disk.put("versions/tries.txt", file("1.1.1 2\n"));
    assert_eq!(start(&disk, &box_), new("1.1.1-beta.10"));
}

#[test]
fn only_the_note_of_the_player_goes_back_from_a_beta() {
    let given = "1.2.0-beta.1";
    for on_the_shelf in [false, true] {
        let (disk, box_) = (shelf(), game());
        let new = |name: &str| (Ok(()), Some(name.to_owned()));
        let runs = if on_the_shelf { "1.2.0-beta.2" } else { given };
        if on_the_shelf {
            Handed::new(runs, 5).put_in(&box_);
            assert_eq!(start_of(&disk, &box_, given), new(runs));
            FOEHNS.works(&disk, runs).unwrap();
        }
        let before = (Ok(()), on_the_shelf.then(|| runs.to_owned()));
        let of = |version, beside, from: Option<&str>| Handed {
            beside,
            from: from.map(|from| from.parse().unwrap()),
            ..Handed::new(version, 6)
        };
        of("1.1.1", runs, None).put_in(&box_);
        assert_eq!(start_of(&disk, &box_, given), before);
        of("1.1.1", runs, Some("1.2.0-beta.7")).put_in(&box_);
        assert_eq!(start_of(&disk, &box_, given), before);
        of("1.1.1", runs, Some(runs)).put_in(&box_);
        assert_eq!(start_of(&disk, &box_, given), new("1.1.1"));
        FOEHNS.works(&disk, "1.1.1").unwrap();
        disk.put("versions/1.1.1/foehn", file("damaged"));
        for _ in 0..3 {
            assert_eq!(start_of(&disk, &box_, given), new("1.1.1"));
            FOEHNS.works(&disk, "1.1.1").unwrap();
        }
        assert_eq!(start_of(&disk, &box_, "1.2.0"), (Ok(()), None));
        Handed::new("1.2.0-beta.3", 7).put_in(&box_);
        for _ in 0..2 {
            assert_eq!(start_of(&disk, &box_, given), new("1.2.0-beta.3"));
        }
        assert_eq!(start_of(&disk, &box_, given), new("1.1.1"));
        assert_eq!(start_of(&disk, &box_, given), new("1.1.1"));
    }
}

#[test]
fn a_step_back_that_fails_twice_ends_at_the_beta() {
    let (disk, box_) = (shelf(), game());
    let given = "1.2.0-beta.1";
    Handed {
        beside: given,
        from: Some(given.parse().unwrap()),
        ..Handed::new("1.1.1", 6)
    }
    .put_in(&box_);
    for _ in 0..2 {
        let used = start_of(&disk, &box_, given);
        assert_eq!(used, (Ok(()), Some("1.1.1".to_owned())));
    }
    for _ in 0..3 {
        assert_eq!(start_of(&disk, &box_, given), (Ok(()), None));
    }
}

#[test]
fn half_an_update_changes_no_foehn() {
    for loader_of_the_game in ["1.1.0", "source"] {
        let (disk, box_) = (shelf(), game());
        let beta = Handed::new("1.1.1-beta.1", 5);
        let used = (Ok(()), Some("1.1.1-beta.1".to_owned()));
        beta.lay(&box_);
        loader(&box_, loader_of_the_game);
        if loader_of_the_game == "source" {
            assert_eq!(start(&disk, &box_), used);
            continue;
        }
        assert_eq!(start(&disk, &box_), (Ok(()), None));
        assert!(!disk.has("versions/"));
        beta.put_in(&box_);
        assert_eq!(start(&disk, &box_), used);
        FOEHNS.works(&disk, "1.1.1-beta.1").unwrap();
        let back = Handed {
            beside: "1.1.1-beta.1",
            from: "1.1.1-beta.1".parse().ok(),
            ..Handed::new("1.1.0", 5)
        };
        back.lay(&box_);
        for _ in 0..2 {
            assert_eq!(start(&disk, &box_), used);
        }
        back.put_in(&box_);
        assert_eq!(start(&disk, &box_).1.as_deref(), None);
    }
}

#[test]
fn the_same_beta_can_be_left_and_taken_again() {
    let beta = "1.1.1-beta.1";
    for given in ["1.1.0", "1.1.0-beta.3", beta] {
        for serial in [5, 6] {
            let (disk, box_) = (shelf(), game());
            let finished = (given != "1.1.0").then(|| "1.1.0".to_owned());
            let new = |name: &str| (name != given).then(|| name.to_owned());
            let runs = |wanted: Option<String>, times: usize| {
                for n in 0..times {
                    let used = start_of(&disk, &box_, given);
                    assert_eq!(used, (Ok(()), wanted.clone()), "{given} {serial} {n}");
                    if let Some(name) = &wanted {
                        FOEHNS.works(&disk, name).unwrap();
                    }
                }
            };
            let of = |version, beside, serial| Handed {
                beside,
                ..Handed::new(version, serial)
            };
            of(beta, "1.1.0", 5).put_in(&box_);
            runs(new(beta), 3);
            for _ in 0..2 {
                Handed {
                    from: beta.parse().ok(),
                    ..of("1.1.0", beta, serial)
                }
                .put_in(&box_);
                runs(finished.clone(), 3);
                of(beta, "1.1.0", serial).put_in(&box_);
                runs(Some(beta.to_owned()), 3);
            }
            disk.put("versions/tries.txt", file(format!("{beta} 2\n")));
            assert_eq!(start_of(&disk, &box_, given), (Ok(()), finished), "{given}");
        }
    }
}

#[test]
fn a_beta_that_was_left_is_no_way_out_for_the_next_one() {
    let (disk, box_) = (shelf(), game());
    let of = |version, beside, from: &str| Handed {
        beside,
        from: from.parse().ok(),
        ..Handed::new(version, 5)
    };
    of("1.1.1-beta.1", "1.1.0", "").put_in(&box_);
    assert_eq!(start(&disk, &box_).1.as_deref(), Some("1.1.1-beta.1"));
    FOEHNS.works(&disk, "1.1.1-beta.1").unwrap();
    of("1.1.0", "1.1.1-beta.1", "1.1.1-beta.1").put_in(&box_);
    assert_eq!(start(&disk, &box_), (Ok(()), None));
    of("1.1.1-beta.2", "1.1.0", "").put_in(&box_);
    for _ in 0..2 {
        assert_eq!(start(&disk, &box_).1.as_deref(), Some("1.1.1-beta.2"));
    }
    assert_eq!(start(&disk, &box_), (Ok(()), None));
}

#[test]
fn a_finished_version_below_a_beta_that_does_not_run_is_taken() {
    let beta = "1.2.0-beta.1";
    for given in ["1.1.0", "1.1.0-beta.3"] {
        for left in [true, false] {
            let (disk, box_) = (shelf(), game());
            let runs = |name: &str, times: usize| {
                let wanted = (name != given).then(|| name.to_owned());
                for n in 0..times {
                    let used = start_of(&disk, &box_, given);
                    assert_eq!(used, (Ok(()), wanted.clone()), "{given} {left} {n}");
                    FOEHNS.works(&disk, name).unwrap();
                }
            };
            let of = |version, beside, serial| Handed {
                beside,
                ..Handed::new(version, serial)
            };
            of("1.1.0", "", 5).put_in(&box_);
            runs("1.1.0", 2);
            of(beta, "1.1.0", 6).put_in(&box_);
            if left {
                runs(beta, 2);
                Handed {
                    from: beta.parse().ok(),
                    ..of("1.1.0", beta, 6)
                }
                .put_in(&box_);
            } else {
                for _ in 0..2 {
                    assert_eq!(start_of(&disk, &box_, given).1.as_deref(), Some(beta));
                }
            }
            runs("1.1.0", 2);
            of("1.1.1", beta, 7).put_in(&box_);
            for _ in 0..2 {
                assert_eq!(start_of(&disk, &box_, given).1.as_deref(), Some("1.1.1"));
            }
            runs("1.1.0", 2);
            FOEHNS.swap(&disk, "tries.txt", "1.1.1 ok\n").unwrap();
            runs("1.1.1", 2);
            assert!(!disk.has(&format!("versions/{beta}")));
        }
    }
}

#[test]
fn the_last_list_is_kept_as_it_came() {
    let disk = game();
    assert_eq!(kept(&disk), None);
    keep(&disk, b"one").unwrap();
    keep(&disk, b"two").unwrap();
    assert_eq!(kept(&disk), Some(b"two".to_vec()));
}
