use crate::window::Waker;
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_uint};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{Builder, JoinHandle};

const STACK: usize = 64 << 20;
const TYPES: &str = include_str!("../../../sdk/nextural.d.luau");
pub const HELPER: &str = "map";

#[repr(C)]
struct Host {
    _own: [u8; 0],
}

unsafe extern "C" {
    fn quarry_luau_decode(bytes: *mut c_char, size: usize) -> usize;
    fn quarry_luau_new(words: *const c_char, size: usize) -> *mut Host;
    fn quarry_luau_free(host: *mut Host);
    fn quarry_luau_put(host: *mut Host, name: *const c_char, words: *const c_char, size: usize);
    fn quarry_luau_check(host: *mut Host, name: *const c_char) -> *mut c_char;
    fn quarry_luau_complete(
        host: *mut Host,
        name: *const c_char,
        line: c_uint,
        column: c_uint,
    ) -> *mut c_char;
    fn quarry_luau_drop(words: *mut c_char);
}

pub fn decode(body: &str) -> Option<String> {
    let mut bytes = body.as_bytes().to_vec();
    if bytes.contains(&b'\\') {
        let len = unsafe { quarry_luau_decode(bytes.as_mut_ptr().cast(), bytes.len()) };
        if len > bytes.len() {
            return None;
        }
        bytes.truncate(len);
    }
    String::from_utf8(bytes).ok()
}

pub type Spot = (usize, usize);

#[derive(Clone, Debug, PartialEq)]
pub struct Raw {
    pub kind: String,
    pub from: Spot,
    pub to: Spot,
    pub words: Vec<String>,
}

impl Raw {
    pub fn word(&self, i: usize) -> &str {
        self.words.get(i).map_or("", String::as_str)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum After {
    #[default]
    Nothing,
    Inside,
    Behind,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Offer {
    pub label: String,
    pub kind: String,
    pub fits: bool,
    pub after: After,
    pub about: String,
}

pub struct Checker(*mut Host);

fn plain(name: &str) -> CString {
    CString::new(name.replace('\0', "")).unwrap_or_default()
}

fn types() -> &'static str {
    TYPES
        .split_once("export type ModModules")
        .map_or(TYPES, |t| t.0)
}

impl Checker {
    pub fn new() -> Option<Checker> {
        let words = types();
        let host = unsafe { quarry_luau_new(words.as_ptr().cast(), words.len()) };
        if host.is_null() {
            return None;
        }
        let out = Checker(host);
        for name in [
            "world", "player", "light", "game", "ghost", "ui", "store", "assets", "log", "net",
        ] {
            out.put(&format!("zt/{name}"), Some(&format!("return {name}\n")));
        }
        out.put("zt/sync", Some("return (nil :: any) :: Sync\n"));
        Some(out)
    }

    pub fn put(&self, name: &str, words: Option<&str>) {
        let name = plain(name);
        let (at, size) = words.map_or((std::ptr::null(), 0), |w| (w.as_ptr(), w.len()));
        unsafe { quarry_luau_put(self.0, name.as_ptr(), at.cast(), size) };
    }

    fn take(words: *mut c_char) -> String {
        if words.is_null() {
            return String::new();
        }
        unsafe {
            let out = CStr::from_ptr(words).to_string_lossy().into_owned();
            quarry_luau_drop(words);
            out
        }
    }

    pub fn check(&self, name: &str) -> Vec<Raw> {
        let all = Checker::take(unsafe { quarry_luau_check(self.0, plain(name).as_ptr()) });
        let read = |line: &str| {
            let mut words = line.split('\t');
            let kind = words.next()?.to_owned();
            let mut number = || words.next()?.parse::<usize>().ok();
            let (from, to) = ((number()?, number()?), (number()?, number()?));
            Some(Raw {
                kind,
                from,
                to,
                words: words.map(str::to_owned).collect(),
            })
        };
        all.lines().filter_map(read).collect()
    }

    pub fn complete(&self, name: &str, at: Spot) -> Vec<Offer> {
        let (line, column) = (at.0 as c_uint, at.1 as c_uint);
        let all = Checker::take(unsafe {
            quarry_luau_complete(self.0, plain(name).as_ptr(), line, column)
        });
        let read = |line: &str| {
            let mut words = line.split('\t');
            Some(Offer {
                label: words.next()?.into(),
                kind: words.next()?.into(),
                fits: words.next()? == "1",
                after: match words.next()? {
                    "inside" => After::Inside,
                    "after" => After::Behind,
                    _ => After::Nothing,
                },
                about: words.next()?.into(),
            })
        };
        all.lines().filter_map(read).collect()
    }
}

impl Drop for Checker {
    fn drop(&mut self) {
        unsafe { quarry_luau_free(self.0) };
    }
}

pub fn module(file: &str) -> Option<&str> {
    file.strip_prefix("scripts/")?.strip_suffix(".luau")
}

pub type Texts = Vec<(String, Arc<str>)>;

#[derive(Clone, Default)]
pub struct Ask {
    pub file: String,
    pub at: Spot,
    pub stamp: u64,
}

#[derive(Default)]
pub struct Found {
    pub stamp: u64,
    pub text: Arc<str>,
    pub rows: Vec<Raw>,
}

#[derive(Default)]
struct Mail {
    texts: Option<(u64, Texts, String)>,
    ask: Option<Ask>,
    found: HashMap<String, Found>,
    fresh: bool,
    offers: Option<(u64, Vec<Offer>)>,
    end: bool,
}

type Shared = Arc<(Mutex<Mail>, Condvar)>;

pub type News = HashMap<String, (Arc<str>, Vec<Raw>)>;

#[derive(Default)]
pub struct Luau {
    mail: Shared,
    stamp: u64,
    thread: Option<JoinHandle<()>>,
}

fn open(mail: &Shared) -> MutexGuard<'_, Mail> {
    mail.0.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Luau {
    fn start(&mut self) {
        if self.thread.is_none() {
            let mail = self.mail.clone();
            let thread = Builder::new().name("luau".into()).stack_size(STACK);
            self.thread = thread.spawn(move || work(&mail)).ok();
        }
    }

    pub fn send(&mut self, texts: Texts, first: &str) {
        self.start();
        self.stamp += 1;
        open(&self.mail).texts = Some((self.stamp, texts, first.into()));
        self.mail.1.notify_one();
    }

    pub fn ask(&mut self, ask: Ask) {
        self.start();
        open(&self.mail).ask = Some(ask);
        self.mail.1.notify_one();
    }

    pub fn is_busy(&self) -> bool {
        let mail = open(&self.mail);
        let all = |f: &Found| f.stamp == self.stamp;
        self.thread.is_some()
            && (mail.texts.is_some() || mail.ask.is_some() || !mail.found.values().all(all))
    }

    pub fn news(&self) -> Option<News> {
        let mut mail = open(&self.mail);
        if !std::mem::take(&mut mail.fresh) {
            return None;
        }
        let one = |(file, f): (&String, &Found)| (file.clone(), (f.text.clone(), f.rows.clone()));
        Some(mail.found.iter().map(one).collect())
    }

    pub fn offers(&self) -> Option<(u64, Vec<Offer>)> {
        open(&self.mail).offers.take()
    }
}

impl Drop for Luau {
    fn drop(&mut self) {
        open(&self.mail).end = true;
        self.mail.1.notify_one();
    }
}

fn work(mail: &Shared) {
    let Some(checker) = Checker::new() else {
        return;
    };
    let mut known: HashMap<String, Arc<str>> = HashMap::new();
    let mut due: Vec<String> = vec![];
    let mut stamp = 0;
    loop {
        let (texts, ask) = {
            let mut mail_ = open(mail);
            while mail_.texts.is_none() && mail_.ask.is_none() && due.is_empty() && !mail_.end {
                mail_ = mail.1.wait(mail_).unwrap_or_else(PoisonError::into_inner);
            }
            if mail_.end {
                return;
            }
            (mail_.texts.take(), mail_.ask.take())
        };
        if let Some((new, texts, first)) = texts {
            stamp = new;
            let gone = |file: &&String| !texts.iter().any(|t| t.0 == **file);
            let gone: Vec<String> = known.keys().filter(gone).cloned().collect();
            for file in gone {
                known.remove(&file);
                if let Some(name) = module(&file) {
                    checker.put(name, None);
                }
            }
            for (file, text) in &texts {
                if known.get(file).is_none_or(|t| t != text)
                    && let Some(name) = module(file)
                {
                    checker.put(name, Some(text));
                    known.insert(file.clone(), text.clone());
                }
            }
            due = texts.into_iter().map(|t| t.0).collect();
            due.sort_by_key(|file| *file == first);
            open(mail).found.retain(|file, _| known.contains_key(file));
        }
        if let Some(ask) = ask {
            let offers = module(&ask.file).map(|name| checker.complete(name, ask.at));
            open(mail).offers = Some((ask.stamp, offers.unwrap_or_default()));
            Waker.wake();
            continue;
        }
        if let Some(file) = due.pop() {
            let rows = module(&file).map(|name| checker.check(name));
            let mut mail = open(mail);
            mail.fresh = true;
            mail.found.insert(
                file.clone(),
                Found {
                    stamp,
                    text: known.get(&file).cloned().unwrap_or_default(),
                    rows: rows.unwrap_or_default(),
                },
            );
            Waker.wake();
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn kinds(checker: &Checker, text: &str) -> Vec<String> {
        checker.put("main", Some(text));
        let all = checker.check("main").into_iter();
        all.map(|r| r.kind).collect()
    }

    #[test]
    fn what_nextural_offers_is_known() {
        let checker = Checker::new().unwrap();
        let clean: Vec<String> = vec![];
        assert_eq!(
            kinds(
                &checker,
                "on(\"tick\", function(dt)\n    ui.message(tostring(dt))\nend)\n"
            ),
            clean
        );
        assert_eq!(kinds(&checker, "ui.mesage(\"a\")\n"), ["part"]);
        assert_eq!(kinds(&checker, "ui.message(\"a\"\n"), ["syntax"]);
        assert_eq!(kinds(&checker, "player.give(5)\n"), ["wrong"]);
        assert_eq!(
            kinds(
                &checker,
                "local s = require(\"zt/sync\")\ns.var(\"a\", 1)\n"
            ),
            clean
        );
    }

    #[test]
    fn light_accepts_whole_colours_only() {
        let checker = Checker::new().unwrap();
        for source in ["light", r#"require("zt/light")"#] {
            let check = |args: &str| {
                let script = format!("local lamp = {source}\nlamp.set('bay', 50{args})\n");
                kinds(&checker, &script)
            };
            for args in ["", ", 255, 140, 50", ", 255, 140, 50, 12"] {
                assert!(check(args).is_empty());
            }
            for args in [", 255", ", 255, 140", ", 255, nil, 50"] {
                assert!(!check(args).is_empty());
            }
        }
    }

    #[test]
    fn a_dot_offers_the_functions_behind_it() {
        let checker = Checker::new().unwrap();
        checker.put("main", Some("ui.\n"));
        let all = checker.complete("main", (0, 3));
        let message = all.iter().find(|o| o.label == "message").unwrap();
        assert_eq!(message.after, After::Inside);
        assert!(all.iter().any(|o| o.label == "rect"));
        assert!(!all.iter().any(|o| o.label == "world"));
    }

    #[test]
    fn a_very_deep_script_is_no_danger() {
        let test = || {
            let checker = Checker::new().unwrap();
            for part in ["(", "{", "a.b(", "if a then ", "function() ", "-"] {
                kinds(&checker, &format!("return {}", part.repeat(20000)));
            }
            let sums = format!("return 1{}", " + 1".repeat(20000));
            kinds(&checker, &sums);
            kinds(&checker, &format!("local a = b{}\n", ".c".repeat(20000)));
        };
        let thread = Builder::new().stack_size(STACK).spawn(test).unwrap();
        thread.join().unwrap();
    }
}
