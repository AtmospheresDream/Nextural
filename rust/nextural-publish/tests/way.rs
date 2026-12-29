#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use nextural_publish::folder;
use nxparse::crypto::{hex, sha256};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const ID: &str = "abcdefgh12345678";
const THEIRS: &[u8] =
    b"format = 1\nid = theirs\ntitle = Theirs\nversion = 1.0.0\nscript = scripts/a.luau\n";

fn sum(data: &[u8]) -> String {
    hex(&sha256(data)).iter().map(|b| char::from(*b)).collect()
}

static ALONE: Mutex<()> = Mutex::new(());

fn alone() -> MutexGuard<'static, ()> {
    ALONE.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Bench(PathBuf);

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Bench {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("nx-publish-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for dir in ["home", "work", "game/mods", "bin", "mods/tiny/scripts"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        let bench = Self(root);
        bench.file("mods/tiny/mod.txt", b"format = 1\nid = tiny\ntitle = Tiny\nauthor = Me\nversion = 1.0.0\nscript = scripts/main.luau\n");
        bench.file("mods/tiny/scripts/main.luau", b"log.info(\"hello\")\n");
        bench.file("game/Zortch.exe", b"MZ");
        let theirs = [folder::File {
            name: "mod.txt".into(),
            data: THEIRS.to_vec(),
        }];
        let packed = folder::pack("theirs", &theirs, |_| vec![0; 1 << 12]).unwrap();
        bench.file("game/data.dat", &packed.archive);
        let writing = alone();
        fs::copy(
            env!("CARGO_BIN_EXE_nextural-publish"),
            bench.at("bin/publish"),
        )
        .unwrap();
        bench.program("bin/nextural-check", "#!/bin/sh\nexit 0\n");
        let told = bench.at("address");
        bench.program(
            "bin/browser",
            &format!(
                "#!/bin/sh\nprintf %s \"$1\" > {0}.new\nmv {0}.new {0}\n",
                told.display()
            ),
        );
        drop(writing);
        bench
    }

    fn at(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn file(&self, name: &str, data: &[u8]) {
        fs::write(self.at(name), data).unwrap();
    }

    fn program(&self, name: &str, text: &str) {
        self.file(name, text.as_bytes());
        fs::set_permissions(self.at(name), fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn start(&self, port: u16, words: &[&str]) -> Child {
        let mut command = Command::new(self.at("bin/publish"));
        command
            .args(words)
            .arg("--json")
            .arg("--game")
            .arg(self.at("game"))
            .arg("--work")
            .arg(self.at("work"))
            .arg("--site")
            .arg(format!("http://127.0.0.1:{port}"))
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", self.at("home"))
            .env("BROWSER", self.at("bin/browser"))
            .stdin(Stdio::null())
            .stdout(Stdio::piped());
        let _writing = alone();
        command.spawn().unwrap()
    }

    fn run(&self, port: u16, words: &[&str]) -> (bool, Vec<Value>) {
        let done = self.start(port, words).wait_with_output().unwrap();
        let lines = String::from_utf8(done.stdout).unwrap();
        let lines = lines.lines().map(|l| serde_json::from_str(l).unwrap());
        (done.status.success(), lines.collect())
    }

    fn folder(&self) -> String {
        self.at("mods/tiny").display().to_string()
    }

    fn send(&self, service: &Service, more: &[&str], person: impl Fn(&str)) -> (bool, Vec<Value>) {
        let _ = fs::remove_file(self.at("address"));
        let folder = self.folder();
        let mut words = vec!["send", &folder];
        words.extend(more);
        let mut child = self.start(service.port, &words);
        let out = child.stdout.take().unwrap();
        let started = Instant::now();
        let mut lines = Vec::new();
        for line in BufReader::new(out).lines() {
            let line: Value = serde_json::from_str(&line.unwrap()).unwrap();
            if line["event"] == "browser" {
                while !self.at("address").exists() {
                    assert!(started.elapsed() < Duration::from_secs(20), "no browser");
                    std::thread::sleep(Duration::from_millis(20));
                }
                let address = fs::read_to_string(self.at("address")).unwrap();
                assert_eq!(line["address"], *address);
                let sum = part(&address, "sum").to_uppercase();
                assert_eq!(
                    (part(&address, "id"), part(&address, "version")),
                    ("tiny", "1.0.0")
                );
                assert_eq!(line["number"], format!("{} {}", &sum[..4], &sum[4..8]));
                person(&address);
            }
            lines.push(line);
        }
        (child.wait().unwrap().success(), lines)
    }
}

fn part<'a>(address: &'a str, key: &str) -> &'a str {
    let rest = address.split(&format!("{key}=")).nth(1).unwrap();
    rest.split('&').next().unwrap()
}

fn go_back(address: &str, code: &str, state: &str) -> String {
    let port = part(address, "port");
    let mut to = TcpStream::connect(format!("127.0.0.1:{port}")).unwrap();
    write!(to, "GET /link?code={code}&state={state} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAccept: */*\r\n\r\n").unwrap();
    let mut answer = String::new();
    let _ = to.read_to_string(&mut answer);
    answer
}

#[derive(Default)]
struct Known {
    shut: bool,
    codes: BTreeMap<String, String>,
    note: Value,
    ticket: String,
    files: BTreeMap<String, Vec<u8>>,
    calls: Vec<String>,
    cut: Vec<String>,
    early: bool,
    damaged: usize,
    ended: Vec<Value>,
    public: Vec<String>,
    owner: Vec<String>,
}

struct Service {
    port: u16,
    known: Arc<Mutex<Known>>,
}

impl Service {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let known = Arc::new(Mutex::new(Known::default()));
        let inside = Arc::clone(&known);
        std::thread::spawn(move || {
            for visitor in listener.incoming() {
                serve(visitor.unwrap(), &inside);
            }
        });
        Self { port, known }
    }

    fn allow(&self, address: &str, code: &str) {
        let sum = part(address, "sum").to_owned();
        self.known.lock().unwrap().codes.insert(code.into(), sum);
        let answer = go_back(address, code, part(address, "state"));
        assert!(answer.starts_with("HTTP/1.1 303 "), "{answer}");
    }
}

fn serve(visitor: TcpStream, known: &Mutex<Known>) {
    let mut read = BufReader::new(visitor.try_clone().unwrap());
    let (mut line, mut heads) = (String::new(), BTreeMap::new());
    read.read_line(&mut line).unwrap();
    let mut words = line.split(' ').map(str::to_owned);
    let (method, path) = (words.next().unwrap(), words.next().unwrap());
    loop {
        let mut head = String::new();
        read.read_line(&mut head).unwrap();
        let Some((key, value)) = head.trim().split_once(": ") else {
            break;
        };
        heads.insert(key.to_ascii_lowercase(), value.to_owned());
    }
    let size = heads
        .get("content-length")
        .map_or(0, |n| n.parse().unwrap());
    let mut body = vec![0; size];
    let mut known = known.lock().unwrap();
    let call = format!("{method} {}", path.trim_start_matches("/api/send/v1/"));
    known.calls.push(call.clone());
    if let Some(at) = known.cut.iter().position(|c| *c == call) {
        known.cut.remove(at);
        let _ = read.read_exact(&mut body[..size / 2]);
        return;
    }
    if known.early && size > 0 && call.starts_with("PUT ") {
        known.ticket.clear();
        return;
    }
    read.read_exact(&mut body).unwrap();
    let (status, answer) = known.answer(&call, &heads, body);
    let answer = if answer.is_null() {
        String::new()
    } else {
        answer.to_string()
    };
    let mut to = visitor;
    write!(
        to,
        "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
        answer.len()
    )
    .unwrap();
}

impl Known {
    fn answer(
        &mut self,
        call: &str,
        heads: &BTreeMap<String, String>,
        body: Vec<u8>,
    ) -> (u16, Value) {
        let wrong = |status, word: &str| (status, json!({"error": word}));
        if self.shut {
            return wrong(404, "not_found");
        }
        if call == "GET open" {
            return (200, json!({"open": "owner"}));
        }
        let lists = [("open/mods", &self.public), ("mods", &self.owner)];
        let list = lists
            .iter()
            .find(|(list, _)| call == format!("GET /api/v1/{list}/tiny"));
        if let Some((_, versions)) = list {
            let all: Vec<_> = versions.iter().map(|v| json!({"version": v})).collect();
            return if all.is_empty() {
                wrong(404, "not_found")
            } else {
                (200, json!({"mod": {"releases": all}}))
            };
        }
        if call == "POST begin" {
            assert_eq!(heads["content-type"], "application/json");
            let ask: Value = serde_json::from_slice(&body).unwrap();
            let (note, ticket) = (
                ask["note"].as_str().unwrap(),
                ask["ticket"].as_str().unwrap(),
            );
            if self.ticket == ticket {
                return (200, json!({"id": ID}));
            }
            if self.codes.remove(ask["code"].as_str().unwrap()) != Some(sum(note.as_bytes())) {
                return wrong(404, "code");
            }
            self.note = serde_json::from_str(note).unwrap();
            assert_eq!(self.note.to_string(), note);
            self.ticket = ticket.into();
            return (200, json!({"id": ID}));
        }
        let ticket = heads
            .get("authorization")
            .and_then(|a| a.strip_prefix("Nextural "));
        let raw: Vec<u8> = ticket.map_or(Vec::new(), |t| {
            (0..t.len() / 2)
                .map(|n| u8::from_str_radix(&t[2 * n..2 * n + 2], 16).unwrap())
                .collect()
        });
        if self.ticket != sum(&raw) {
            return wrong(410, "ended");
        }
        match call {
            "PUT mod" | "PUT film" => {
                assert_eq!(heads["content-type"], "application/octet-stream");
                let kind = &call[4..];
                if body.is_empty() {
                    return wrong(413, "size");
                }
                if self.damaged > 0 || self.note[kind]["sha256"] != sum(&body) {
                    self.damaged = self.damaged.saturating_sub(1);
                    return wrong(422, "sum");
                }
                assert_eq!(self.note[kind]["size"], body.len());
                self.files.insert(kind.into(), body);
                (204, Value::Null)
            }
            "POST end" if self.ended.is_empty() => wrong(410, "ended"),
            "POST end" => (200, self.ended.remove(0)),
            "POST stop" => {
                self.files.clear();
                (204, Value::Null)
            }
            _ => wrong(404, "not_found"),
        }
    }
}

fn names(lines: &[Value]) -> Vec<&str> {
    let mut names: Vec<_> = lines.iter().map(|l| l["event"].as_str().unwrap()).collect();
    names.dedup();
    names
}

#[test]
fn a_mod_goes_to_the_service_after_the_press_in_the_browser() {
    let (bench, service) = (Bench::new("whole"), Service::new());
    let (good, told) = bench.run(service.port, &["check", &bench.folder()]);
    assert!(
        good && told[0]["title"] == "Tiny" && told[0]["open"] == "owner",
        "{told:?}"
    );
    let (good, told) = bench.run(service.port, &["send", &bench.folder()]);
    assert!(!good && told[0]["code"] == "film", "{told:?}");

    let public = json!({"state": "public", "page": "/mods/tiny"});
    {
        let mut known = service.known.lock().unwrap();
        known.cut = vec!["POST begin".into(), "PUT mod".into(), "POST end".into()];
        known.ended = vec![public];
    }
    let (good, told) = bench.send(
        &service,
        &["--no-film", "--say", "A \"small\" one: ä\\n"],
        |address| {
            let answer = go_back(address, "ABCD2345", &"0".repeat(32));
            assert!(answer.starts_with("HTTP/1.1 404 "));
            service.allow(address, "ABCD2345");
        },
    );
    assert!(good, "{told:?}");
    assert_eq!(
        names(&told),
        ["browser", "allowed", "progress", "checking", "published"]
    );
    assert_eq!(
        *told.last().unwrap(),
        json!({"event": "published", "id": "tiny", "address": format!("http://127.0.0.1:{}/mods/tiny", service.port)})
    );
    let known = service.known.lock().unwrap();
    assert_eq!(known.note["say"], "A \"small\" one: ä\\n");
    assert_eq!(
        (&known.note["film"], &known.note["run"]),
        (&Value::Null, &Value::Null)
    );
    assert!(nxparse::get::check_open_archive("tiny", &known.files["mod"]).is_ok());
    assert_eq!(known.calls.iter().filter(|c| *c == "POST begin").count(), 2);
    drop(known);
    let own = bench.at("work/.publish/tiny");
    assert_eq!(fs::read_dir(own).unwrap().count(), 1);
    let (_, told) = bench.run(service.port, &["state", &bench.folder()]);
    assert_eq!(
        (&told[0]["state"], &told[0]["id"]),
        (&json!("sent"), &json!(ID))
    );
    service.known.lock().unwrap().owner.push("1.0.0".into());
    let (_, told) = bench.run(service.port, &["state", &bench.folder()]);
    assert_eq!(told[0]["state"], "public");
    {
        let mut known = service.known.lock().unwrap();
        known.public = std::mem::replace(&mut known.owner, vec!["0.9.0".into()]);
    }
    let (_, told) = bench.run(service.port, &["state", &bench.folder()]);
    assert_eq!(told[0]["state"], "public");
}

#[test]
fn a_site_without_uploads_gets_nothing_and_opens_no_browser() {
    let (bench, service) = (Bench::new("shut"), Service::new());
    service.known.lock().unwrap().shut = true;
    let (good, told) = bench.run(service.port, &["check", &bench.folder()]);
    assert!(good && told[0]["open"] == "none", "{told:?}");
    let (good, told) = bench.run(service.port, &["send", &bench.folder(), "--no-film"]);
    assert!(!good && told[0]["code"] == "closed", "{told:?}");
    assert!(!bench.at("address").exists());
    let known = service.known.lock().unwrap();
    assert!(
        known.calls.iter().all(|c| c.starts_with("GET ")),
        "{:?}",
        known.calls
    );
}

#[test]
fn what_the_site_would_refuse_is_said_before() {
    let (bench, service) = (Bench::new("before"), Service::new());
    let about = fs::read_to_string(bench.at("mods/tiny/mod.txt")).unwrap();
    let look = |manifest: &str| {
        bench.file("mods/tiny/mod.txt", manifest.as_bytes());
        let (good, told) = bench.run(service.port, &["check", &bench.folder()]);
        (
            good,
            told[0]["text"].as_str().unwrap_or_default().to_owned(),
        )
    };
    assert!(look(&about).0);
    let with = |line: &str| format!("{about}description = {line}\n");
    assert!(look(&with("Two rooms. Online play works too.")).0);
    let family = "A family \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    for (manifest, part) in [
        (with(family), "U+200D"),
        (with("Two rooms.Online play works too."), "rooms.Online"),
        (
            about.replace("title = Tiny", "title = Nextural Hut"),
            "kept for Nextural",
        ),
        (
            about.replace("scripts/main", "scripts/yard"),
            "it names scripts/yard.luau",
        ),
        (
            format!("{about}[map one]\ntitle = One\n"),
            "The level one cannot be played",
        ),
    ] {
        let (good, why) = look(&manifest);
        assert!(!good && why.contains(part), "{part}: {why}");
    }
}

#[test]
fn a_long_check_is_asked_again_and_a_mod_that_comes_back_keeps_its_film() {
    let (bench, service) = (Bench::new("back"), Service::new());
    film(&bench, &bench.at("mods/tiny"));
    let why = "The title is too close to Tiny by Rosa.\u{202e}\n";
    {
        let mut known = service.known.lock().unwrap();
        known.ended = vec![
            json!({"state": "sent"}),
            json!({"state": "sent"}),
            json!({"state": "back", "why": why}),
        ];
    }
    let begun = Instant::now();
    let (good, told) = bench.send(&service, &[], |address| {
        service.allow(address, "ABCD2345");
        service.known.lock().unwrap().cut.push("POST begin".into());
    });
    assert!(
        !good && begun.elapsed() > Duration::from_secs(9),
        "{told:?}"
    );
    assert_eq!(
        names(&told),
        ["browser", "allowed", "progress", "checking", "back"]
    );
    let said = told.last().unwrap()["why"].as_str().unwrap().to_owned();
    assert!(
        said.starts_with("The title is too close to Tiny by Rosa.")
            && !said.contains(['\u{202e}', '\n']),
        "{said}"
    );
    let known = service.known.lock().unwrap();
    assert!(known.calls.iter().all(|c| c != "POST stop"));
    drop(known);
    assert!(bench.at("work/.publish/tiny/run.nxf").exists());

    service.known.lock().unwrap().ended = vec![json!({"state": "sent"})];
    let (good, told) = bench.send(&service, &[], |address| service.allow(address, "ABCD2345"));
    assert!(!good && told.last().unwrap()["code"] == "waits", "{told:?}");
    let (_, told) = bench.run(service.port, &["state", &bench.folder()]);
    assert_eq!(told[0]["state"], "sent");
}

fn film(bench: &Bench, mod_folder: &Path) {
    let found = folder::read(mod_folder).ok().unwrap();
    let packed = folder::pack("tiny", &found.files, |data| data.to_vec()).unwrap();
    let tree: String = packed.tree.iter().map(|b| format!("{b:02x}")).collect();
    let run = json!({"map": "tiny__yard", "skill": 2, "by": "pilot", "steps": 2872, "finished": true,
        "secrets": [], "needed": [], "seconds": 50, "part": [0, 50], "tree": tree});
    fs::create_dir_all(bench.at("work/.publish/tiny")).unwrap();
    bench.file("work/.publish/tiny/run.json", run.to_string().as_bytes());
    bench.file("work/.publish/tiny/run.nxf", &[7; 300_000]);
}

#[test]
fn a_film_goes_along_only_with_the_mod_it_shows() {
    let (bench, service) = (Bench::new("film"), Service::new());
    film(&bench, &bench.at("mods/tiny"));
    {
        let mut known = service.known.lock().unwrap();
        known.damaged = 1;
        known.ended = vec![json!({"state": "public", "page": "/mods/tiny"})];
    }
    let (good, told) = bench.send(&service, &[], |address| service.allow(address, "ABCD2345"));
    assert!(good, "{told:?}");
    let known = service.known.lock().unwrap();
    assert_eq!(known.files["film"].len(), 300_000);
    assert_eq!(known.note["film"]["seconds"], 50);
    assert_eq!(
        known.note["run"],
        json!({"map": "tiny__yard", "skill": 2, "by": "pilot", "steps": 2872, "finished": true, "whole": true})
    );
    drop(known);
    film(&bench, &bench.at("mods/tiny"));
    bench.file("mods/tiny/scripts/main.luau", b"log.info(\"other\")\n");
    let (good, told) = bench.run(service.port, &["send", &bench.folder()]);
    assert!(!good && told[0]["code"] == "film", "{told:?}");
}

#[test]
fn what_goes_wrong_is_said_and_the_film_stays() {
    let (bench, service) = (Bench::new("wrong"), Service::new());
    film(&bench, &bench.at("mods/tiny"));
    let (good, told) = bench.send(&service, &[], |address| {
        let answer = go_back(address, "ABCD2345", part(address, "state"));
        assert!(answer.starts_with("HTTP/1.1 303 "));
    });
    assert!(!good && told.last().unwrap()["code"] == "code", "{told:?}");
    service.known.lock().unwrap().damaged = 2;
    let (good, told) = bench.send(&service, &[], |address| service.allow(address, "ABCD2345"));
    assert!(!good && told.last().unwrap()["code"] == "sum", "{told:?}");
    assert_eq!(
        service.known.lock().unwrap().calls.last().unwrap(),
        "POST stop"
    );
    let (good, told) = bench.send(&service, &[], |address| {
        for _ in 0..20 {
            go_back(address, "ABCD2345", "00");
        }
    });
    assert!(
        !good && told.last().unwrap()["code"] == "refused",
        "{told:?}"
    );
    service.known.lock().unwrap().early = true;
    let (good, told) = bench.send(&service, &[], |address| service.allow(address, "ABCD2345"));
    assert!(!good && told.last().unwrap()["code"] == "ended", "{told:?}");
    service.known.lock().unwrap().early = false;
    service.known.lock().unwrap().cut = vec!["PUT mod".into(); 6];
    let (good, told) = bench.send(&service, &[], |address| service.allow(address, "ABCD2345"));
    assert!(
        !good && told.last().unwrap()["code"] == "offline",
        "{told:?}"
    );
    assert!(bench.at("work/.publish/tiny/run.nxf").exists());
    bench.file("mods/tiny/scripts/tool.exe", b"MZ");
    let (good, told) = bench.run(service.port, &["check", &bench.folder()]);
    assert!(!good && told[0]["file"] == "scripts/tool.exe", "{told:?}");
    fs::remove_file(bench.at("mods/tiny/scripts/tool.exe")).unwrap();
    bench.file("mods/tiny/large.txt", &vec![b' '; (32 << 20) + 1]);
    let (good, told) = bench.run(service.port, &["check", &bench.folder()]);
    assert!(!good && told[0]["file"] == "large.txt", "{told:?}");
    fs::remove_file(bench.at("mods/tiny/large.txt")).unwrap();
    bench.file("mods/tiny/readme.txt", THEIRS);
    let (good, told) = bench.run(service.port, &["check", &bench.folder()]);
    assert!(!good && told[0]["file"] == "readme.txt", "{told:?}");
}
