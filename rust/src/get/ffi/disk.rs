use super::*;
use crate::crypto::sha256;
use crate::get::{ARCHIVE_MAX, LIST_MAX, archive};
use std::collections::BTreeMap;

const FOLDER: &str = "mods/from_disk";
const INDEX: &str = "mods/from_disk/index";
const OPEN: &str = "mods/from_disk/open";

#[repr(C)]
pub struct Source {
    pub(super) keys: *const [u8; 32],
    pub(super) key_count: usize,
    pub(super) now: i64,
    pub(super) serial_min: u32,
    pub(super) nextural: Build,
}

#[repr(C)]
pub struct File {
    name: [u8; 260],
    detail: [u8; 261],
    error: c_int,
    duplicate: c_int,
    script: c_int,
    net: c_int,
    campaign: c_int,
    gameplay: c_int,
    index: [u8; 32],
    open: [u8; 32],
}

struct Catalogue {
    list: List,
    index: [u8; 32],
    open: [u8; 32],
}

fn optional(game: &Game, path: &str, limit: usize) -> Result<Option<Vec<u8>>, Error> {
    match game.kind(path)? {
        Kind::Absent => Ok(None),
        Kind::File => game.read(path, limit).map(Some),
        _ => Err(Error::Linked),
    }
}

fn list_file(game: &Game, path: &str, limit: usize) -> Result<Option<Vec<u8>>, Error> {
    match optional(game, &format!("{path}.txt"), limit)? {
        None => optional(game, path, limit),
        found => Ok(found),
    }
}

fn catalogue(game: &Game, source: &Source) -> Result<Catalogue, Error> {
    if !place::is(game, "mods", Kind::Folder) || !place::is(game, FOLDER, Kind::Folder) {
        return Err(Error::Linked);
    }
    let index = list_file(game, INDEX, LIST_MAX)?;
    let open = list_file(game, OPEN, OPEN_LIST_MAX)?;
    let mut result = Catalogue {
        list: List {
            until: i64::MAX,
            ..List::default()
        },
        index: [0; 32],
        open: [0; 32],
    };
    let Some(data) = index else {
        return if open.is_some() {
            Err(Error::NotSigned)
        } else {
            Ok(result)
        };
    };
    if source.key_count > KEYS_MAX {
        return Err(Error::NotSigned);
    }
    let keys =
        unsafe { crate::ffi::array(source.keys, source.key_count) }.ok_or(Error::NotSigned)?;
    let now = source.now;
    let mut list = take_list(game, &data, keys, now, source.serial_min)?;
    if now >= list.until {
        return Err(Error::Stale);
    }
    result.index = sha256(&data);
    if let Some(data) = open {
        let other = take_open(game, &data, &list, now)?;
        let until = list
            .open
            .iter()
            .filter(|k| other.keys.contains(&k.key))
            .map(|k| k.until)
            .max()
            .ok_or(Error::NotSigned)?;
        list.until = list.until.min(other.list.until).min(until);
        list.mods.extend(other.list.mods);
        result.open = sha256(&data);
    }
    result.list = list;
    Ok(result)
}

fn zip_name(name: &[u8]) -> bool {
    name.last_chunk::<4>()
        .is_some_and(|end| end.eq_ignore_ascii_case(b".zip"))
}

extern "C" fn collect_zip(ctx: *mut c_void, name: *const c_char, kind: c_int, size: u64) {
    let Some(files) = (unsafe { ctx.cast::<Vec<Found>>().as_mut() }) else {
        return;
    };
    if files.len() <= ALL_MODS_MAX
        && !name.is_null()
        && zip_name(unsafe { CStr::from_ptr(name) }.to_bytes())
    {
        collect(ctx, name, kind, size);
    }
}

fn valid_name(name: &str) -> bool {
    zip_name(name.as_bytes())
        && !name.contains(['/', '\\'])
        && vfs::normalize(name.as_bytes(), 0).is_ok()
}

fn read_zip(game: &Game, name: &str, max: usize) -> Result<Vec<u8>, Error> {
    if !valid_name(name) {
        return Err(Error::BadName);
    }
    let path = format!("{FOLDER}/{name}");
    optional(game, &path, max)?.ok_or(Error::Changed)
}

fn inspect(
    slot: &mut RawMod,
    file: &mut File,
    catalogue: &Catalogue,
    data: &[u8],
    version: Build,
    step: Step,
    ctx: *mut c_void,
) -> Result<(), Error> {
    let listed = |id: &str| catalogue.list.mods.iter().find(|of| of.id == id);
    let hash = sha256(data);
    let signed = archive::folder(data).and_then(listed).and_then(|of| {
        of.releases
            .iter()
            .find(|r| r.sha256 == hash)
            .map(|r| (of, r))
    });
    let check = |_| {
        if step.is_some_and(|f| f(ctx, 0, 0) != 0) {
            Err(Error::Stopped)
        } else {
            Ok(())
        }
    };
    let archive = if let Some((of, release)) = signed {
        let limits = if of.key.is_some() {
            &archive::OPEN_LIMITS
        } else {
            &archive::LIMITS
        };
        let archive = archive::open_release(
            &of.id,
            release,
            data,
            archive::Source::Signed(limits),
            check,
        )?;
        slot.fill_release(of, release, version, false)
            .ok_or(Error::Manifest)?;
        archive
    } else {
        let mut detail = String::new();
        let archive = archive::unlisted(data, &mut detail, check).inspect_err(|_| {
            write_cstr(&mut file.detail, detail.as_bytes());
        })?;
        let about = &archive.about;
        let id = about.id.as_str();
        if listed(id).is_some_and(|of| of.releases.iter().any(|r| r.version == about.version)) {
            return Err(Error::Hash);
        }
        if about.needs.len() > NEEDS_MAX {
            return Err(Error::ManyNeeds);
        }
        let of = Mod {
            id: id.to_owned(),
            title: about.title.clone(),
            author: about.author.clone(),
            about: about.description.clone(),
            key: None,
            releases: Vec::new(),
        };
        let release = Release {
            version: about.version,
            nextural: Build::default(),
            made: 0,
            size: data.len() as u32,
            unpacked: archive.contents.unpacked,
            files: archive.contents.files,
            sha256: hash,
            tree: archive.contents.tree,
            manifest: sha256(&archive.contents.manifest),
            saves_from: about.saves_from.clone(),
            requires: about.needs.clone(),
            page: None,
            sign: None,
        };
        slot.fill_release(&of, &release, version, false)
            .ok_or(Error::Manifest)?;
        archive
    };
    if archive.about.id == "from_disk" {
        return Err(Error::Manifest);
    }
    if let Some(missing) = crate::mods::missing_path(
        &archive.about.id,
        &archive.contents.manifest,
        archive.entries.iter().map(|e| e.path),
    ) {
        write_cstr(&mut file.detail, missing.as_bytes());
        return Err(Error::Missing);
    }
    file.script = archive.about.script.into();
    file.net = archive.about.net.into();
    file.campaign = archive.about.campaign.into();
    file.gameplay = archive
        .entries
        .iter()
        .any(|entry| {
            entry
                .path
                .get(..9)
                .is_some_and(|p| p.eq_ignore_ascii_case("gamedata/"))
        })
        .into();
    file.index = catalogue.index;
    file.open = catalogue.open;
    Ok(())
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_get_disk_read(
    out: *mut RawList,
    files: *mut File,
    game: *const c_char,
    source: *const Source,
    step: Step,
    ctx: *mut c_void,
) -> c_int {
    if out.is_null() || !out.is_aligned() || files.is_null() || !files.is_aligned() {
        return Error::Memory as c_int;
    }
    unsafe {
        ptr::write_bytes(out, 0, 1);
        ptr::write_bytes(files, 0, ALL_MODS_MAX);
    }
    let out = unsafe { &mut *out };
    code(Game::open(game).and_then(|game| {
        let source = unsafe { source.as_ref() }.ok_or(Error::Damaged)?;
        let files = unsafe { crate::ffi::array_mut(files, ALL_MODS_MAX) }.ok_or(Error::Memory)?;
        place::own(&game, "mods")?;
        place::own(&game, FOLDER)?;
        let catalogue = catalogue(&game, source)?;
        out.made = catalogue.list.made;
        out.until = catalogue.list.until;
        out.serial = catalogue.list.serial;
        let mut found: Vec<Found> = Vec::new();
        let path = cpath(FOLDER)?;
        result(unsafe {
            (game.io.list)(
                game.root,
                path.as_ptr(),
                collect_zip,
                ptr::from_mut(&mut found).cast(),
            )
        })?;
        if found.len() > ALL_MODS_MAX {
            return Err(Error::Size);
        }
        found.sort_by_cached_key(|f| (f.name.to_ascii_lowercase(), f.name.clone()));
        let mut counts = BTreeMap::new();
        for ((slot, file), entry) in out.mods.iter_mut().zip(files.iter_mut()).zip(&found) {
            if step.is_some_and(|f| f(ctx, 0, 0) != 0) {
                return Err(Error::Stopped);
            }
            write_cstr(&mut file.name, entry.name.as_bytes());
            let checked = if !valid_name(&entry.name) || entry.name.len() >= file.name.len() {
                Err(Error::BadName)
            } else if entry.kind != Kind::File {
                Err(Error::Linked)
            } else if entry.size > ARCHIVE_MAX as u64 {
                Err(Error::Size)
            } else {
                read_zip(&game, &entry.name, ARCHIVE_MAX).and_then(|data| {
                    inspect(slot, file, &catalogue, &data, source.nextural, step, ctx)
                })
            };
            if checked == Err(Error::Stopped) {
                return checked;
            }
            if checked.is_ok() {
                counts
                    .entry(slot.id)
                    .and_modify(|duplicate| *duplicate = true)
                    .or_insert(false);
            }
            file.error = code(checked);
        }
        for (slot, file) in out.mods.iter().zip(files.iter_mut()).take(found.len()) {
            file.duplicate = (counts.get(&slot.id) == Some(&true)).into();
        }
        out.count = found.len();
        Ok(())
    }))
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_get_disk_install(
    game: *const c_char,
    source: *const Source,
    file: *const File,
    of: *const RawMod,
    seen: *const RawLocal,
    flags: u32,
    step: Step,
    ctx: *mut c_void,
    waiting: *mut c_int,
) -> c_int {
    if let Some(waiting) = unsafe { waiting.as_mut() } {
        *waiting = 0;
    }
    let data = with_mod(of, |of, want| {
        let file = unsafe { file.as_ref() }.ok_or(Error::Changed)?;
        let source = unsafe { source.as_ref() }.ok_or(Error::Damaged)?;
        let seen = unsafe { seen.as_ref() }.ok_or(Error::Changed)?;
        if file.error != 0
            || file.duplicate != 0
            || want.id == "from_disk"
            || seen.version > of.version
            || of.size as usize > ARCHIVE_MAX
        {
            return Err(Error::Changed);
        }
        if want.unsigned && flags & UNSIGNED == 0 {
            return Err(Error::NotSigned);
        }
        let disk = Game::open(game)?;
        let lists = catalogue(&disk, source)?;
        if file.index != lists.index || file.open != lists.open {
            return Err(Error::Changed);
        }
        let name = CStr::from_bytes_until_nul(&file.name)
            .ok()
            .and_then(|s| s.to_str().ok())
            .ok_or(Error::Archive)?;
        read_zip(&disk, name, of.size as usize)
    });
    match data {
        Ok(data) => nx_get_install(
            game,
            of,
            seen,
            data.as_ptr().cast(),
            data.len(),
            flags,
            step,
            ctx,
            waiting,
        ),
        Err(e) => e as c_int,
    }
}
