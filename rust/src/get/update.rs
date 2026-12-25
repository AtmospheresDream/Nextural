#![allow(unsafe_code)]

use super::ffi::{Game, KEYS_MAX, code};
use super::place::{self, Disk};
use super::versions::{LOADERS, Shelf, hand, handed, name_ok};
use super::{Error, LIST_MAX, Nextural, PROGRAM_MAX, Program, Version, check_program};
use crate::ffi::{array, bytes, write_cstr};
use core::ffi::{CStr, c_char, c_int, c_void};
use std::ffi::CString;

const NAME_MAX: usize = 32;
const NOTES: &str = "nextural/update.txt";
const CHOICES: [&str; 3] = ["itself", "tell", "no"];

#[repr(C)]
pub struct RawNotes {
    choice: c_int,
    asked: i64,
    out: Version,
    ran: [u8; NAME_MAX + 1],
    next: [u8; NAME_MAX + 1],
    failed: [u8; NAME_MAX + 1],
}

fn text<'a>(at: *const c_char) -> Result<&'a str, Error> {
    if at.is_null() {
        return Err(Error::Disk);
    }
    unsafe { CStr::from_ptr(at) }
        .to_str()
        .map_err(|_| Error::Disk)
}

fn span<'a>(data: *const c_void, len: usize, max: usize) -> Result<&'a [u8], Error> {
    if len > max {
        return Err(Error::Size);
    }
    unsafe { bytes(data.cast(), len) }.ok_or(Error::Memory)
}

fn own<'a>(at: *const Nextural) -> Result<&'a Nextural, Error> {
    unsafe { at.as_ref() }.ok_or(Error::Damaged)
}

impl RawNotes {
    fn fill(&mut self, disk: &impl Disk) {
        for (key, value) in place::small(disk, NOTES).into_iter().flatten() {
            match key.as_str() {
                "choice" => {
                    let at = CHOICES.iter().zip(1..).find(|(name, _)| **name == value);
                    self.choice = at.map_or(0, |(_, n)| n);
                }
                "asked" => self.asked = value.parse().unwrap_or_default(),
                "out" => self.out = value.parse().unwrap_or_default(),
                "ran" if name_ok(&value) => _ = write_cstr(&mut self.ran, value.as_bytes()),
                _ => {}
            }
        }
        if let Some(line) = LOADERS.lines(disk).first() {
            write_cstr(&mut self.next, line.name.as_bytes());
        }
        if let Some((name, how)) = LOADERS.tried(disk)
            && how == "2"
        {
            write_cstr(&mut self.failed, name.as_bytes());
        }
    }

    fn write(&self, disk: &impl Disk) -> Result<(), Error> {
        let mut text = format!("asked = {}\n", self.asked);
        let choice = usize::try_from(self.choice).ok();
        if let Some(name) = choice.and_then(|n| CHOICES.get(n.checked_sub(1)?)) {
            text.push_str(&format!("choice = {name}\n"));
        }
        if self.out != Version::default() {
            text.push_str(&format!("out = {}\n", self.out));
        }
        let ran = CStr::from_bytes_until_nul(&self.ran).map(CStr::to_str);
        if let Ok(Ok(ran)) = ran
            && name_ok(ran)
        {
            text.push_str(&format!("ran = {ran}\n"));
        }
        place::own(disk, LOADERS.base)?;
        LOADERS.swap(disk, "update.txt", &text)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_update_read(out: *mut RawNotes, game: *const c_char) -> c_int {
    if out.is_null() || !out.is_aligned() {
        return Error::Memory as c_int;
    }
    unsafe { core::ptr::write_bytes(out, 0, 1) };
    let Some(out) = (unsafe { out.as_mut() }) else {
        return Error::Memory as c_int;
    };
    code(Game::open(game).map(|game| out.fill(&game)))
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_update_write(game: *const c_char, notes: *const RawNotes) -> c_int {
    code(Game::open(game).and_then(|game| {
        let notes = unsafe { notes.as_ref() }.ok_or(Error::Memory)?;
        notes.write(&game)
    }))
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_update_works(game: *const c_char, running: *const c_char) -> c_int {
    code(Game::open(game).and_then(|game| LOADERS.works(&game, text(running)?)))
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_update_put(
    game: *const c_char,
    running: *const c_char,
    of: *const Nextural,
    archive: *const c_void,
    len: usize,
) -> c_int {
    code(Game::open(game).and_then(|game| {
        let (of, running) = (own(of)?, text(running)?);
        let program = check_program(
            Program::Loader,
            &of.loader,
            span(archive, len, PROGRAM_MAX)?,
        )?;
        let lines = LOADERS.lines(&game);
        let keep = lines.iter().find(|line| line.name == running);
        LOADERS.put(
            &game,
            Some(keep.ok_or(Error::Changed)?),
            &of.version.to_string(),
            &program,
        )
    }))
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_update_handed(
    game: *const c_char,
    of: *const Nextural,
    list: *const c_void,
    list_len: usize,
) -> c_int {
    let handed = Game::open(game).and_then(|game| {
        let list = span(list, list_len, LIST_MAX)?;
        Ok(handed(&game, list, &own(of)?.foehn.sha256))
    });
    handed.is_ok_and(|yes| yes).into()
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_update_hand(
    game: *const c_char,
    of: *const Nextural,
    list: *const c_void,
    list_len: usize,
    archive: *const c_void,
    len: usize,
) -> c_int {
    code(Game::open(game).and_then(|game| {
        let archive = span(archive, len, PROGRAM_MAX)?;
        check_program(Program::Foehn, &own(of)?.foehn, archive)?;
        hand(&game, span(list, list_len, LIST_MAX)?, archive)
    }))
}

fn split(path: &str) -> Result<(CString, &str), Error> {
    let (parent, name) = path.rsplit_once('/').ok_or(Error::Disk)?;
    if parent.is_empty() || !name_ok(name) {
        return Err(Error::Disk);
    }
    Ok((CString::new(parent).map_err(|_| Error::Disk)?, name))
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_update_outside(
    out: *mut c_char,
    cap: usize,
    game: *const c_char,
    versions: *const c_char,
    given: *const c_char,
    version: Version,
    keys: *const [u8; 32],
    key_count: usize,
    now: i64,
    serial_min: u32,
) -> c_int {
    if out.is_null() {
        return Error::Memory as c_int;
    }
    let out = unsafe { core::slice::from_raw_parts_mut(out.cast::<u8>(), cap) };
    let given = match text(given) {
        Ok(given) if given.len() < cap => given,
        _ => {
            write_cstr(out, b"");
            return Error::Disk as c_int;
        }
    };
    write_cstr(out, given.as_bytes());
    code((|| {
        let versions = text(versions)?;
        let (parent, base) = split(versions)?;
        let disk = Game::open(parent.as_ptr())?;
        if !place::is(&disk, base, place::Kind::Folder) || key_count > KEYS_MAX {
            return Err(Error::Linked);
        }
        let shelf = Shelf {
            base,
            file: "foehn",
        };
        let keys = unsafe { array(keys, key_count) }.ok_or(Error::NotSigned)?;
        let taken = Game::open(game)
            .and_then(|game| shelf.take(&disk, &game, version, keys, now, serial_min));
        if let Some(name) = shelf.choose(&disk, version) {
            let path = format!("{versions}/{name}/{}", shelf.file);
            if path.len() < cap {
                write_cstr(out, path.as_bytes());
            }
        }
        taken
    })())
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_update_ended(versions: *const c_char, program: *const c_char) -> c_int {
    code((|| {
        let versions = text(versions)?;
        let name = text(program)?
            .strip_prefix(versions)
            .and_then(|rest| rest.strip_prefix('/')?.strip_suffix("/foehn"));
        let Some(name) = name else {
            return Ok(());
        };
        let (parent, base) = split(versions)?;
        let shelf = Shelf {
            base,
            file: "foehn",
        };
        shelf.works(&Game::open(parent.as_ptr())?, name)
    })())
}

const _: () = assert!(size_of::<RawNotes>() == 128);
