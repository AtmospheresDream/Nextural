use super::*;
use crate::get::{LIST_MAX, archive};
use crate::mods;

fn folder(number: u32) -> String {
    format!("modsget/visit-{number:08x}")
}

fn check_root(game: &Game, root: &str) -> Result<(), Error> {
    if place::is(game, "modsget", Kind::Folder)
        && place::is(game, root, Kind::Folder)
        && game.read(&format!("{root}/visit.txt"), 32)? == b"Nextural session 1"
    {
        Ok(())
    } else {
        Err(Error::Linked)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_visit_local(game: *const c_char, out: *mut RawMod, number: u32) -> c_int {
    code((|| {
        let game = Game::open(game)?;
        let out = unsafe { out.as_mut() }.ok_or(Error::Memory)?;
        let id = out.id().ok_or(Error::BadName)?;
        let root = if number == 0 {
            if !place::is(&game, "mods", Kind::Folder) {
                return Err(Error::Linked);
            }
            "mods".to_owned()
        } else {
            let root = folder(number);
            check_root(&game, &root)?;
            root
        };
        let path = format!("{root}/{id}");
        if !place::is(&game, &path, Kind::Folder) {
            return Err(Error::Missing);
        }
        let info = mods::summary(id, &game.read(&format!("{path}/mod.txt"), place::SMALL)?)
            .map_err(|_| Error::Manifest)?;
        let (tree, size) = place::visit_tree(&game, &path, id, None, |_| Ok(()))?;
        out.version = info.version;
        out.tree = tree;
        out.unpacked = size;
        write_cstr(&mut out.title, info.title.as_bytes());
        write_cstr(&mut out.author, info.author.as_bytes());
        Ok(())
    })())
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_visit_exact(
    out: *mut RawMod,
    owner: *const u8,
    len: usize,
    source: *const disk::Source,
) -> c_int {
    code((|| {
        let out = unsafe { out.as_mut() }.ok_or(Error::Memory)?;
        let src = unsafe { source.as_ref() }.ok_or(Error::Memory)?;
        if len > LIST_MAX || src.key_count > KEYS_MAX {
            return Err(Error::Size);
        }
        let keys = unsafe { crate::ffi::array(src.keys, src.key_count) }.ok_or(Error::NotSigned)?;
        let data = unsafe { crate::ffi::bytes(owner, len) }.ok_or(Error::NotSigned)?;
        let list = read_list(data, keys)?;
        in_time(&list, src.serial_min, src.now)?;
        if src.now >= list.until {
            return Err(Error::Stale);
        }
        let id = out.id().ok_or(Error::BadName)?;
        let of = list
            .mods
            .iter()
            .find(|m| m.id == id)
            .ok_or(Error::Missing)?;
        let release = of
            .releases
            .iter()
            .find(|r| r.version == out.version && r.tree == out.tree)
            .ok_or(Error::Changed)?;
        out.fill_release(of, release, src.nextural, false)
            .ok_or(Error::Damaged)
    })())
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_visit_folder(
    game: *const c_char,
    number: u32,
    mods: *const RawMod,
    count: usize,
    create: c_int,
) -> c_int {
    code((|| {
        let game = Game::open(game)?;
        if count > 13 || number == 0 {
            return Err(Error::Size);
        }
        let mods = unsafe { crate::ffi::array(mods, count) }.ok_or(Error::Memory)?;
        let mut ids = Vec::new();
        let mut size = 0u64;
        for m in mods {
            let id = m.id().ok_or(Error::BadName)?;
            if ids.contains(&id) {
                return Err(Error::Damaged);
            }
            ids.push(id);
            size = size.saturating_add(u64::from(m.unpacked));
        }
        let root = folder(number);
        let active = format!("format = 1\nenabled = {}\n", ids.join(","));
        let order = ids.join("\n");
        let first = format!("{root}/active.txt");
        let second = format!("{root}/loadorder.txt");
        if create != 0 {
            if size > 512 << 20 {
                return Err(Error::Size);
            }
            if game.room()? < size.saturating_add(place::SPARE) {
                return Err(Error::DiskFull);
            }
            place::own(&game, "modsget")?;
            if !game.folder(&root)? {
                return Err(Error::Changed);
            }
            game.create(&format!("{root}/visit.txt"), b"Nextural session 1")?;
            game.create(&first, active.as_bytes())?;
            game.create(&second, order.as_bytes())?;
        } else {
            if !game.lock(Hold::Shared) {
                return Err(Error::Disk);
            }
            check_root(&game, &root)?;
            if game.read(&first, place::SMALL)? != active.as_bytes()
                || game.read(&second, place::SMALL)? != order.as_bytes()
            {
                return Err(Error::Changed);
            }
            for m in mods {
                let id = m.id().ok_or(Error::BadName)?;
                let path = format!("{root}/{id}");
                if place::visit_tree(&game, &path, id, None, |_| Ok(()))?.0 != m.tree {
                    return Err(Error::Changed);
                }
            }
        }
        Ok(())
    })())
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_visit_put(
    game: *const c_char,
    number: u32,
    of: *const RawMod,
    data: *const u8,
    len: usize,
    step: Step,
) -> c_int {
    code(with_mod(of, |of, want| {
        let game = Game::open(game)?;
        let root = folder(number);
        check_root(&game, &root)?;
        let path = format!("{root}/{}", want.id);
        if !game.folder(&path)? {
            return Err(Error::Changed);
        }
        let mut check = |_: u32| {
            if step.is_some_and(|s| s(ptr::null_mut(), 0, 0) != 0) {
                Err(Error::Stopped)
            } else {
                Ok(())
            }
        };
        if data.is_null() {
            if !place::is(&game, "mods", Kind::Folder) {
                return Err(Error::Linked);
            }
            let local = format!("mods/{}", want.id);
            let (tree, _) = place::visit_tree(&game, &local, want.id, Some(&path), check)?;
            if tree != of.tree {
                return Err(Error::Changed);
            }
            return Ok(());
        }
        if want.unsigned || of.stale != 0 || of.fits == 0 || len != of.size as usize {
            return Err(Error::NotSigned);
        }
        let data = unsafe { crate::ffi::bytes(data, len) }.ok_or(Error::Memory)?;
        let limits = if want.maker.is_some() {
            &archive::OPEN_LIMITS
        } else {
            &archive::LIMITS
        };
        let archive = archive::open_release(
            want.id,
            want.release,
            data,
            archive::Source::Signed(limits),
            &mut check,
        )?;
        place::write(&game, &path, &archive, check)
    }))
}
