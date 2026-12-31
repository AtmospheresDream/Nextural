#![allow(unsafe_code)]

mod disk;
mod visit;

use super::makers::Makers;
use super::place::{self, Disk, Found, Hold, Kind, Local, State, Wanted, Wish};
use super::versions::in_time;
use super::{
    Build, Error, List, MODS_MAX, Mod, Nextural, OPEN_LIST_MAX, OPEN_MODS_MAX, RELEASES_MAX,
    Release, Version, check_open, open_keys, read_list,
};
use crate::ffi::write_cstr;
use crate::mods::{Dependency, manifest};
use crate::vfs;
use core::ffi::{CStr, c_char, c_int, c_void};
use core::ptr;
use std::ffi::CString;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

pub(super) const KEYS_MAX: usize = 16;
const SAVES_MAX: usize = 16;
const NEEDS_MAX: usize = 16;
const REPLACE: u32 = 1;
const LOADED: u32 = 2;
const MAKER: u32 = 4;
const UNSIGNED: u32 = 8;
const ALL_MODS_MAX: usize = MODS_MAX.saturating_add(OPEN_MODS_MAX);

type Root = *mut c_void;
type Each = extern "C" fn(ctx: *mut c_void, name: *const c_char, kind: c_int, size: u64);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Io {
    open: unsafe extern "C" fn(game: *const c_char) -> Root,
    close: unsafe extern "C" fn(root: Root),
    kind: unsafe extern "C" fn(root: Root, path: *const c_char, kind: *mut c_int) -> c_int,
    list: unsafe extern "C" fn(
        root: Root,
        path: *const c_char,
        each: Each,
        ctx: *mut c_void,
    ) -> c_int,
    read: unsafe extern "C" fn(
        root: Root,
        path: *const c_char,
        out: *mut u8,
        cap: usize,
        len: *mut usize,
    ) -> c_int,
    create:
        unsafe extern "C" fn(root: Root, path: *const c_char, data: *const u8, len: usize) -> c_int,
    folder: unsafe extern "C" fn(root: Root, path: *const c_char) -> c_int,
    rename: unsafe extern "C" fn(
        root: Root,
        from: *const c_char,
        to: *const c_char,
        replace: c_int,
    ) -> c_int,
    remove: unsafe extern "C" fn(root: Root, path: *const c_char, folder: c_int) -> c_int,
    room: unsafe extern "C" fn(root: Root, bytes: *mut u64) -> c_int,
    lock: unsafe extern "C" fn(root: Root, how: c_int) -> c_int,
}

static IO: OnceLock<Io> = OnceLock::new();
static SHARED: AtomicBool = AtomicBool::new(false);

#[unsafe(no_mangle)]
pub extern "C" fn nx_get_register_io(io: *const Io) {
    if let Some(io) = unsafe { io.as_ref() } {
        let _ = IO.set(*io);
    }
}

fn result(code: c_int) -> Result<(), Error> {
    const ALL: [Error; 15] = [
        Error::Damaged,
        Error::NotSigned,
        Error::OldList,
        Error::Early,
        Error::Stale,
        Error::Size,
        Error::Hash,
        Error::Archive,
        Error::Manifest,
        Error::Changed,
        Error::Linked,
        Error::DiskFull,
        Error::Disk,
        Error::Memory,
        Error::Stopped,
    ];
    if code == 0 {
        return Ok(());
    }
    Err(ALL
        .into_iter()
        .find(|e| *e as c_int == code)
        .unwrap_or(Error::Disk))
}

pub(super) struct Game {
    io: &'static Io,
    root: Root,
}

impl Game {
    pub(super) fn open(game: *const c_char) -> Result<Self, Error> {
        let io = IO.get().ok_or(Error::Disk)?;
        if game.is_null() {
            return Err(Error::Disk);
        }
        let root = unsafe { (io.open)(game) };
        if root.is_null() {
            return Err(Error::Disk);
        }
        Ok(Self { io, root })
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        unsafe { (self.io.close)(self.root) }
    }
}

fn cpath(path: &str) -> Result<CString, Error> {
    CString::new(path).map_err(|_| Error::Disk)
}

fn kind_of(raw: c_int) -> Kind {
    match raw {
        0 => Kind::Absent,
        1 => Kind::File,
        2 => Kind::Folder,
        _ => Kind::Odd,
    }
}

extern "C" fn collect(ctx: *mut c_void, name: *const c_char, kind: c_int, size: u64) {
    let Some(list) = (unsafe { ctx.cast::<Vec<Found>>().as_mut() }) else {
        return;
    };
    if name.is_null() {
        return;
    }
    let name = unsafe { CStr::from_ptr(name) }.to_bytes();
    let plain = name.iter().all(|c| (32..127).contains(c) && *c != b'\\');
    list.push(Found {
        name: String::from_utf8_lossy(name).into_owned(),
        kind: if plain { kind_of(kind) } else { Kind::Odd },
        size,
    });
}

impl Disk for Game {
    fn failures(&self) -> &place::Failures {
        static FAILURES: OnceLock<place::Failures> = OnceLock::new();
        FAILURES.get_or_init(Default::default)
    }
    fn kind(&self, path: &str) -> Result<Kind, Error> {
        let (path, mut kind) = (cpath(path)?, 3);
        result(unsafe { (self.io.kind)(self.root, path.as_ptr(), &mut kind) })?;
        Ok(kind_of(kind))
    }
    fn list(&self, folder: &str) -> Result<Vec<Found>, Error> {
        let path = cpath(folder)?;
        let mut list: Vec<Found> = Vec::new();
        let ctx = ptr::from_mut(&mut list).cast();
        result(unsafe { (self.io.list)(self.root, path.as_ptr(), collect, ctx) })?;
        Ok(list)
    }
    fn read(&self, path: &str, max: usize) -> Result<Vec<u8>, Error> {
        let (path, mut len) = (cpath(path)?, 0);
        let size = |data: &mut Vec<u8>, len: &mut usize| {
            let cap = data.capacity();
            let out = data.as_mut_ptr();
            result(unsafe { (self.io.read)(self.root, path.as_ptr(), out, cap, len) })
        };
        let mut data = Vec::new();
        match size(&mut data, &mut len) {
            Err(Error::Size) if len <= max => {}
            Ok(()) if len == 0 => return Ok(data),
            Err(e) if e != Error::Size => return Err(e),
            _ => return Err(Error::Disk),
        }
        data.try_reserve_exact(len).map_err(|_| Error::Memory)?;
        size(&mut data, &mut len).map_err(|e| if e == Error::Size { Error::Disk } else { e })?;
        if len > data.capacity() {
            return Err(Error::Disk);
        }
        unsafe { data.set_len(len) };
        Ok(data)
    }
    fn create(&self, path: &str, data: &[u8]) -> Result<(), Error> {
        let path = cpath(path)?;
        result(unsafe { (self.io.create)(self.root, path.as_ptr(), data.as_ptr(), data.len()) })
    }
    fn folder(&self, path: &str) -> Result<bool, Error> {
        let path = cpath(path)?;
        match result(unsafe { (self.io.folder)(self.root, path.as_ptr()) }) {
            Ok(()) => Ok(true),
            Err(Error::Changed) => Ok(false),
            Err(e) => Err(e),
        }
    }
    fn rename(&self, from: &str, to: &str, replace: bool) -> Result<(), Error> {
        let (from, to) = (cpath(from)?, cpath(to)?);
        result(unsafe { (self.io.rename)(self.root, from.as_ptr(), to.as_ptr(), replace.into()) })
    }
    fn remove(&self, path: &str, folder: bool) -> Result<(), Error> {
        let path = cpath(path)?;
        result(unsafe { (self.io.remove)(self.root, path.as_ptr(), folder.into()) })
    }
    fn room(&self) -> Result<u64, Error> {
        let mut bytes = 0;
        result(unsafe { (self.io.room)(self.root, &mut bytes) })?;
        Ok(bytes)
    }
    fn lock(&self, how: Hold) -> bool {
        unsafe { (self.io.lock)(self.root, how as c_int) != 0 }
    }
}

#[repr(C)]
pub struct RawMod {
    id: [u8; 33],
    title: [u8; 49],
    author: [u8; 513],
    about: [u8; 513],
    fits: c_int,
    releases: c_int,
    version: Version,
    nextural: Build,
    size: u32,
    unpacked: u32,
    files: u32,
    sha256: [u8; 32],
    tree: [u8; 32],
    manifest: [u8; 32],
    known: [[u8; 32]; RELEASES_MAX],
    saves_from_count: usize,
    saves_from: [Version; SAVES_MAX],
    stale: c_int,
    needs_count: usize,
    needs: [Dependency; NEEDS_MAX],
    open: c_int,
    key: [u8; 32],
}

#[repr(C)]
pub struct RawList {
    serial: u32,
    made: i64,
    until: i64,
    stale: c_int,
    count: usize,
    own: usize,
    sites: c_int,
    mods: [RawMod; ALL_MODS_MAX],
    nextural: Nextural,
    beta: Nextural,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawLocal {
    state: c_int,
    version: Version,
    saves_lost: c_int,
    new_maker: c_int,
    tree: [u8; 32],
}

impl RawLocal {
    fn new(local: &Local) -> Self {
        Self {
            state: local.state as c_int,
            version: local.version,
            saves_lost: local.saves_lost.into(),
            new_maker: local.new_maker.into(),
            tree: local.tree,
        }
    }
}

impl RawMod {
    fn fill(&mut self, of: &Mod, nextural: Build, stale: bool) -> Option<()> {
        let fits = of.fitting(nextural);
        let release = fits.or(of.releases.first())?;
        self.fill_release(of, release, nextural, stale)
    }

    fn fill_release(
        &mut self,
        of: &Mod,
        release: &Release,
        nextural: Build,
        stale: bool,
    ) -> Option<()> {
        write_cstr(&mut self.id, of.id.as_bytes());
        write_cstr(&mut self.title, of.title.as_bytes());
        write_cstr(&mut self.author, of.author.as_bytes());
        write_cstr(&mut self.about, of.about.as_bytes());
        self.fits = (nextural.supports(release.nextural)).into();
        self.releases = of.releases.len() as c_int;
        self.version = release.version;
        self.nextural = release.nextural;
        self.size = release.size;
        self.unpacked = release.unpacked;
        self.files = release.files;
        self.sha256 = release.sha256;
        self.tree = release.tree;
        self.manifest = release.manifest;
        for (slot, release) in self.known.iter_mut().zip(&of.releases) {
            *slot = release.tree;
        }
        self.saves_from_count = release.saves_from.len().min(SAVES_MAX);
        for (slot, version) in self.saves_from.iter_mut().zip(&release.saves_from) {
            *slot = *version;
        }
        self.stale = stale.into();
        self.needs_count = release.requires.len().min(NEEDS_MAX);
        for (slot, text) in self.needs.iter_mut().zip(&release.requires) {
            *slot = manifest::dependency(text).ok()?;
        }
        self.open = of.key.is_some().into();
        self.key = of.key.unwrap_or_default();
        Some(())
    }

    fn id(&self) -> Option<&str> {
        let id = CStr::from_bytes_until_nul(&self.id).ok()?.to_str().ok()?;
        vfs::mod_id_ok(id).then_some(id)
    }

    fn release(&self) -> Option<Release> {
        Some(Release {
            version: self.version,
            nextural: self.nextural,
            made: 0,
            size: self.size,
            unpacked: self.unpacked,
            files: self.files,
            sha256: self.sha256,
            tree: self.tree,
            manifest: self.manifest,
            saves_from: self.saves_from.get(..self.saves_from_count)?.to_vec(),
            requires: Vec::new(),
            page: None,
            sign: None,
        })
    }

    fn known(&self) -> Option<&[[u8; 32]]> {
        self.known.get(..usize::try_from(self.releases).ok()?)
    }
}

fn with_mod<T>(
    of: *const RawMod,
    then: impl FnOnce(&RawMod, &Wanted<'_>) -> Result<T, Error>,
) -> Result<T, Error> {
    let of = unsafe { of.as_ref() }.ok_or(Error::Damaged)?;
    let release = of.release().ok_or(Error::Damaged)?;
    let want = Wanted {
        id: of.id().ok_or(Error::Damaged)?,
        release: &release,
        known: of.known().ok_or(Error::Damaged)?,
        maker: (of.open != 0).then_some(of.key),
        unsigned: of.releases == 0,
    };
    then(of, &want)
}

pub(super) fn code<T>(result: Result<T, Error>) -> c_int {
    result.err().map_or(0, |e| e as c_int)
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_get_begin(game: *const c_char, modded: c_int) {
    if let Ok(game) = Game::open(game) {
        if modded == 2 {
            game.lock(Hold::Shared);
        } else {
            place::begin(&game, modded != 0);
        }
        SHARED.store(modded != 0, Ordering::SeqCst);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_get_end() {
    SHARED.store(false, Ordering::SeqCst);
    if let Some(io) = IO.get() {
        unsafe { (io.lock)(ptr::null_mut(), Hold::Free as c_int) };
    }
}

fn take_list(
    game: &Game,
    data: &[u8],
    keys: &[[u8; 32]],
    now: i64,
    serial_min: u32,
) -> Result<List, Error> {
    let list = read_list(data, keys)?;
    let highest = place::serial(game, place::STATE);
    in_time(&list, highest.max(serial_min), now)?;
    if list.serial > highest {
        let _ = place::remember(game, list.serial);
    }
    Ok(list)
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_get_list_read(
    out: *mut RawList,
    game: *const c_char,
    data: *const c_void,
    len: usize,
    keys: *const [u8; 32],
    key_count: usize,
    nextural: Build,
    now: i64,
    serial_min: u32,
) -> c_int {
    if out.is_null() || !out.is_aligned() {
        return Error::Memory as c_int;
    }
    unsafe { ptr::write_bytes(out, 0, 1) };
    let Some(out) = (unsafe { out.as_mut() }) else {
        return Error::Memory as c_int;
    };
    if len > super::LIST_MAX || key_count > KEYS_MAX {
        return Error::NotSigned as c_int;
    }
    let spans = unsafe {
        (
            crate::ffi::bytes(data.cast(), len),
            crate::ffi::array(keys, key_count),
        )
    };
    let (Some(data), Some(keys)) = spans else {
        return Error::NotSigned as c_int;
    };
    code(Game::open(game).and_then(|game| {
        let list = take_list(&game, data, keys, now, serial_min)?;
        let stale = now >= list.until;
        for (slot, of) in out.mods.iter_mut().zip(&list.mods) {
            slot.fill(of, nextural, stale).ok_or(Error::Damaged)?;
        }
        out.own = list.mods.len();
        out.sites = open_keys(&list, now).len() as c_int;
        out.serial = list.serial;
        out.made = list.made;
        out.until = list.until;
        out.stale = stale.into();
        out.count = list.mods.len();
        out.nextural = list.nextural.unwrap_or_default();
        out.beta = list.beta.unwrap_or_default();
        Ok(())
    }))
}

fn take_open(game: &Game, data: &[u8], owner: &List, now: i64) -> Result<super::Open, Error> {
    place::own(game, "mods")?;
    if !game.lock(Hold::Shared) {
        return Err(Error::Disk);
    }
    let result = if game.lock(Hold::Writer) {
        let makers = Makers::read(game);
        check_open(data, owner, now, makers.serials()).inspect(|open| {
            let _ = makers.saw(game, &open.keys, open.list.serial);
        })
    } else {
        Err(Error::Changed)
    };
    game.lock(if SHARED.load(Ordering::SeqCst) {
        Hold::Shared
    } else {
        Hold::Free
    });
    result
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_get_open_read(
    out: *mut RawList,
    game: *const c_char,
    owner: *const c_void,
    owner_len: usize,
    data: *const c_void,
    len: usize,
    keys: *const [u8; 32],
    key_count: usize,
    nextural: Build,
    now: i64,
) -> c_int {
    let Some(out) = (unsafe { out.as_mut() }) else {
        return Error::Memory as c_int;
    };
    if owner_len > super::LIST_MAX || len > OPEN_LIST_MAX || key_count > KEYS_MAX {
        return Error::NotSigned as c_int;
    }
    let spans = unsafe {
        (
            crate::ffi::bytes(owner.cast(), owner_len),
            crate::ffi::bytes(data.cast(), len),
            crate::ffi::array(keys, key_count),
        )
    };
    let (Some(owner), Some(data), Some(keys)) = spans else {
        return Error::NotSigned as c_int;
    };
    code(Game::open(game).and_then(|game| {
        let owner = read_list(owner, keys)?;
        let open = take_open(&game, data, &owner, now)?;
        let authorised = owner
            .open
            .iter()
            .filter(|k| open.keys.contains(&k.key))
            .map(|k| k.until)
            .max()
            .ok_or(Error::NotSigned)?;
        out.until = out.until.min(open.list.until).min(authorised);
        let own = owner.mods.len();
        let slots = out.mods.get_mut(own..).ok_or(Error::Damaged)?;
        for (slot, of) in slots.iter_mut().zip(&open.list.mods) {
            slot.fill(of, nextural, false).ok_or(Error::Damaged)?;
        }
        out.count = own.saturating_add(open.list.mods.len());
        Ok(())
    }))
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_get_open_used(game: *const c_char) -> c_int {
    Game::open(game)
        .is_ok_and(|game| Makers::read(&game).any_open(&game))
        .into()
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_get_look(out: *mut RawLocal, game: *const c_char, of: *const RawMod) -> c_int {
    if out.is_null() || !out.is_aligned() {
        return Error::Memory as c_int;
    }
    let found = with_mod(of, |_, want| place::look(&Game::open(game)?, want));
    let local = found.unwrap_or(Local {
        state: State::Unreadable,
        ..place::ABSENT
    });
    unsafe { out.write(RawLocal::new(&local)) };
    code(found)
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_get_local_needs(
    game: *const c_char,
    of: *const RawMod,
    out: *mut Dependency,
) -> usize {
    with_mod(of, |_, want| {
        let needs = place::needs(&Game::open(game)?, want.id)?;
        let slots = unsafe { crate::ffi::array_mut(out, NEEDS_MAX) }.ok_or(Error::Memory)?;
        for (slot, text) in slots.iter_mut().zip(&needs) {
            *slot = manifest::dependency(text).map_err(|_| Error::Manifest)?;
        }
        Ok(needs.len().min(NEEDS_MAX))
    })
    .unwrap_or_default()
}

type Step = Option<extern "C" fn(ctx: *mut c_void, done: u32, total: u32) -> c_int>;

#[unsafe(no_mangle)]
pub extern "C" fn nx_get_install(
    game: *const c_char,
    of: *const RawMod,
    seen: *const RawLocal,
    archive: *const c_void,
    len: usize,
    flags: u32,
    step: Step,
    ctx: *mut c_void,
    waiting: *mut c_int,
) -> c_int {
    if let Some(waiting) = unsafe { waiting.as_mut() } {
        *waiting = 0;
    }
    let done = with_mod(of, |of, want| {
        if want.unsigned && flags & UNSIGNED == 0 {
            return Err(Error::NotSigned);
        }
        if of.stale != 0 {
            return Err(Error::Stale);
        }
        if of.fits == 0 {
            return Err(Error::Damaged);
        }
        if len != of.size as usize {
            return Err(Error::Size);
        }
        let seen = unsafe { seen.as_ref() }.ok_or(Error::Changed)?;
        let data = unsafe { crate::ffi::bytes(archive.cast(), len) }.ok_or(Error::Memory)?;
        let wish = Wish {
            replace: flags & REPLACE != 0,
            loaded: flags & LOADED != 0,
            maker: flags & MAKER != 0,
            keep: SHARED.load(Ordering::SeqCst),
        };
        let mut step = |done, total| step.is_some_and(|step| step(ctx, done, total) != 0);
        place::install(&Game::open(game)?, want, &seen.tree, data, wish, &mut step)
    });
    if let (Ok(true), Some(waiting)) = (done, unsafe { waiting.as_mut() }) {
        *waiting = 1;
    }
    code(done)
}

const _: () = assert!(
    size_of::<RawLocal>() == 52
        && size_of::<Nextural>() == 172
        && core::mem::offset_of!(RawMod, known) == 1240
        && size_of::<RawMod>() == if size_of::<usize>() == 8 { 2424 } else { 2408 }
);
