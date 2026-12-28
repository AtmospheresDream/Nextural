#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod archive;
mod fixtures;
mod inside;
mod list;
mod open;
mod place;
mod versions;

#[allow(unsafe_code)]
mod short {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    thread_local!(pub static MOST: Cell<usize> = const { Cell::new(usize::MAX) });

    struct Short;

    #[global_allocator]
    static SHORT: Short = Short;

    unsafe impl GlobalAlloc for Short {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            if layout.size() > MOST.get() {
                return std::ptr::null_mut();
            }
            unsafe { System.alloc(layout) }
        }
        unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
            unsafe { System.dealloc(at, layout) }
        }
    }
}

use super::*;
use crate::crypto::{hex, sha256};
use ed25519_compact::{KeyPair, Seed};

struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

fn damage(dice: &mut Dice, data: &mut Vec<u8>) {
    for _ in 0..=dice.below(4) {
        let at = dice.below(data.len());
        match dice.below(8) {
            0 => data.truncate(at),
            1 => data.insert(at, dice.next() as u8),
            2 => {
                let end = (at + dice.below(40)).min(data.len());
                let part = data[at..end].to_vec();
                let to = dice.below(data.len());
                data.splice(to..to, part);
            }
            3 => {
                let end = (at + dice.below(40)).min(data.len());
                data.drain(at..end);
            }
            4 => {
                for byte in data.iter_mut().skip(at).take(4) {
                    *byte = 0xff;
                }
            }
            5 if !data.is_empty() => data[at] ^= 1 << dice.below(8),
            _ if !data.is_empty() => data[at] = dice.next() as u8,
            _ => {}
        }
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(hex_of(bytes)).unwrap()
}

fn hex_of(bytes: &[u8]) -> Vec<u8> {
    bytes
        .iter()
        .flat_map(|b| format!("{b:02x}").into_bytes())
        .collect()
}

fn pair(seed: u8) -> (KeyPair, [u8; 32]) {
    let pair = KeyPair::from_seed(Seed::new([seed; 32]));
    let key = *pair.pk;
    (pair, key)
}

fn sign_line(pair: &KeyPair, body: &[u8]) -> String {
    sign_line_for(DOMAIN, pair, body)
}

fn sign_line_for(domain: &[u8], pair: &KeyPair, body: &[u8]) -> String {
    let signature = pair.sk.sign([domain, body].concat(), None);
    format!(
        "sign = {} {}\n",
        text(&key_id(&pair.pk)),
        text(signature.as_ref())
    )
}

fn signed(pair: &KeyPair, body: &[u8]) -> Vec<u8> {
    [b"NXLIST1\n", sign_line(pair, body).as_bytes(), b"\n", body].concat()
}

#[derive(Clone)]
struct Raw {
    name: Vec<u8>,
    method: u16,
    packed: Vec<u8>,
    crc: u32,
    size: u32,
}

impl Raw {
    fn stored(name: &str, data: &[u8]) -> Self {
        Self {
            name: name.as_bytes().to_vec(),
            method: 0,
            packed: data.to_vec(),
            crc: crc32(data),
            size: data.len() as u32,
        }
    }
    fn deflated(name: &str, data: &[u8]) -> Self {
        let mut packed = Vec::new();
        for (n, part) in data.chunks(60_000).enumerate() {
            let last = (n + 1) * 60_000 >= data.len();
            let length = part.len() as u16;
            packed.push(last.into());
            packed.extend(length.to_le_bytes());
            packed.extend((!length).to_le_bytes());
            packed.extend(part);
        }
        Self {
            method: 8,
            packed,
            ..Self::stored(name, data)
        }
    }
    fn shared(&self) -> Vec<u8> {
        [
            &[20, 0, 0, 0][..],
            &self.method.to_le_bytes(),
            &[0, 0, 0x21, 0],
            &self.crc.to_le_bytes(),
            &(self.packed.len() as u32).to_le_bytes(),
            &self.size.to_le_bytes(),
            &(self.name.len() as u16).to_le_bytes(),
            &[0, 0],
        ]
        .concat()
    }
}

fn zip(files: &[Raw]) -> Vec<u8> {
    let (mut out, mut directory) = (Vec::new(), Vec::new());
    for file in files {
        directory.extend(b"PK\x01\x02\x14\x00");
        directory.extend(file.shared());
        directory.extend([0; 10]);
        directory.extend((out.len() as u32).to_le_bytes());
        directory.extend(&file.name);
        out.extend(b"PK\x03\x04");
        out.extend(file.shared());
        out.extend(&file.name);
        out.extend(&file.packed);
    }
    let start = out.len() as u32;
    out.extend(&directory);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((directory.len() as u32).to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend([0, 0]);
    out
}

fn on_disk(folder: &str, files: &[(String, Vec<u8>)]) {
    let folder = format!("{}/../tests/get/data/{folder}", env!("CARGO_MANIFEST_DIR"));
    for (name, data) in files {
        let path = format!("{folder}{name}");
        if std::env::var_os("NX_GET_WRITE").is_some() {
            std::fs::create_dir_all(std::path::Path::new(&path).parent().unwrap()).unwrap();
            std::fs::write(&path, data).unwrap();
        }
        assert!(
            std::fs::read(&path).is_ok_and(|found| found == *data),
            "{path}"
        );
    }
}

const WORDS: &[u8] = include_bytes!("testdata/words.deflate");

fn words() -> Vec<u8> {
    let line = |i: usize| format!("line {} of {i} words, some are the same\n", i * i % 97);
    (0..400).map(line).collect::<String>().into_bytes()
}

fn manifest(version: &str) -> Vec<u8> {
    format!(
        "format = 1\nid = ember\ntitle = Ember\nversion = {version}\nscript = scripts/main.luau\n"
    )
    .into_bytes()
}

fn sample(version: &str) -> Vec<Raw> {
    vec![
        Raw::stored("ember/maps/map_one/a.png", b"a picture"),
        Raw::deflated("ember/maps/map_one/b.png", b"another picture"),
        Raw::stored("ember/mod.txt", &manifest(version)),
        Raw::stored("ember/README.md", b"read me\n"),
        Raw {
            method: 8,
            packed: WORDS.to_vec(),
            ..Raw::stored("ember/scripts/main.luau", &words())
        },
        Raw::stored("ember/scripts/part.luau", b""),
    ]
}

fn release_of(version: &str, data: &[u8]) -> Release {
    release_from("ember", version, data)
}

fn release_from(id: &str, version: &str, data: &[u8]) -> Release {
    let found = check_archive(id, data).unwrap();
    Release {
        version: version.parse().unwrap(),
        nextural: "1.0.0".parse().unwrap(),
        made: 0,
        size: data.len() as u32,
        unpacked: found.unpacked,
        files: found.files,
        sha256: sha256(data),
        tree: found.tree,
        manifest: sha256(&found.manifest),
        saves_from: Vec::new(),
        requires: Vec::new(),
        page: None,
        sign: None,
    }
}
