#![allow(unsafe_code)]

use super::*;
use core::ffi::{CStr, c_char, c_int, c_void};
use core::{mem::MaybeUninit, ptr};
use std::ffi::CString;

fn input<'a>(p: *const u8, n: usize, max: usize) -> Option<&'a [u8]> {
    if n > max || n > isize::MAX as usize {
        return None;
    }
    unsafe { crate::ffi::bytes(p, n) }
}

fn array<'a, T>(p: *const T, n: usize, max: usize) -> Option<&'a [T]> {
    if n > max {
        return None;
    }
    unsafe { crate::ffi::array(p, n) }
}

fn text<'a>(p: *const c_char) -> Option<&'a str> {
    if p.is_null() {
        return None;
    }
    unsafe { CStr::from_ptr(p) }.to_str().ok()
}

fn optional_text<'a>(p: *const c_char) -> Option<Option<&'a str>> {
    if p.is_null() {
        Some(None)
    } else {
        Some(Some(text(p)?))
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Bytes {
    data: *const u8,
    len: usize,
}
impl Bytes {
    fn view(&self, max: usize) -> Option<&[u8]> {
        input(self.data, self.len, max)
    }
    fn from(data: &[u8]) -> Self {
        Self {
            data: data.as_ptr(),
            len: data.len(),
        }
    }
    fn null() -> Self {
        Self {
            data: ptr::null(),
            len: 0,
        }
    }
}

#[repr(C)]
pub struct RawScalar {
    tag: c_int,
    number: f64,
    string: Bytes,
}
impl RawScalar {
    fn scalar(&self) -> Option<Scalar<'_>> {
        match Tag::from_raw(self.tag)? {
            Tag::False => Some(Scalar::False),
            Tag::True => Some(Scalar::True),
            Tag::Number => Some(Scalar::Number(self.number)),
            Tag::String => Some(Scalar::String(self.string.view(VALUE_MAX)?)),
            Tag::Table => None,
        }
    }
    fn new(value: Option<Scalar<'_>>) -> Self {
        let (tag, number, string) = match value {
            Some(Scalar::False) => (Tag::False, 0.0, Bytes::null()),
            Some(Scalar::True) => (Tag::True, 0.0, Bytes::null()),
            Some(Scalar::Number(n)) => (Tag::Number, n, Bytes::null()),
            Some(Scalar::String(s)) => (Tag::String, 0.0, Bytes::from(s)),
            None => (Tag::Table, 0.0, Bytes::null()),
        };
        Self {
            tag: tag as c_int,
            number,
            string,
        }
    }
}
#[repr(C)]
pub struct Pair {
    key: RawScalar,
    value: RawScalar,
}
#[repr(C)]
pub struct RawEntry {
    key: Bytes,
    value: RawScalar,
    pairs: *const Pair,
    pair_count: usize,
}
impl RawEntry {
    fn entry(&self) -> Option<Entry<'_>> {
        let value = if self.value.tag == Tag::Table as c_int {
            let pairs = array(self.pairs, self.pair_count, PAIRS_MAX)?
                .iter()
                .map(|p| Some((p.key.scalar()?, p.value.scalar()?)))
                .collect::<Option<Vec<_>>>()?;
            Value::Table(pairs)
        } else {
            Value::Scalar(self.value.scalar()?)
        };
        Some((self.key.view(64)?, value))
    }
}
#[repr(C)]
pub struct Block {
    id: *const c_char,
    body: Bytes,
}

fn write_binary(
    out: *mut u8,
    cap: usize,
    len: *mut usize,
    write: impl FnOnce(&mut [MaybeUninit<u8>]) -> Option<usize>,
) -> c_int {
    if len.is_null() {
        return 0;
    }
    unsafe { len.write(0) };
    if out.is_null() {
        return 0;
    }
    let Some(buf) = (unsafe { crate::ffi::array_mut(out.cast(), cap) }) else {
        return 0;
    };
    let Some(n) = write(buf) else {
        return 0;
    };
    unsafe { len.write(n) };
    1
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_store_encode(
    entries: *const RawEntry,
    n: usize,
    out: *mut u8,
    cap: usize,
    len: *mut usize,
) -> c_int {
    write_binary(out, cap.min(STORE_MAX), len, |buf| {
        encode(
            array(entries, n, ENTRIES_MAX)?.iter().map(RawEntry::entry),
            buf,
        )
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_store_validate(data: *const c_void, n: usize) -> c_int {
    input(data.cast(), n, STORE_MAX).is_some_and(valid).into()
}

type Visit = extern "C" fn(*mut c_void, *const RawEntry);

#[unsafe(no_mangle)]
pub extern "C" fn nx_store_read(
    data: *const c_void,
    n: usize,
    visit: Option<Visit>,
    ctx: *mut c_void,
) -> c_int {
    let Some(data) = input(data.cast(), n, STORE_MAX).filter(|b| valid(b)) else {
        return 0;
    };
    let Some(visit) = visit else {
        return 1;
    };
    decode(data, |(key, val)| {
        let mut pairs = Vec::new();
        let (value, ptr) = match val {
            Value::Table(items) => {
                pairs.extend(items.into_iter().map(|(k, v)| Pair {
                    key: RawScalar::new(Some(k)),
                    value: RawScalar::new(Some(v)),
                }));
                (RawScalar::new(None), pairs.as_ptr())
            }
            Value::Scalar(s) => (RawScalar::new(Some(s)), ptr::null()),
        };
        visit(
            ctx,
            &RawEntry {
                key: Bytes::from(key),
                value,
                pairs: ptr,
                pair_count: pairs.len(),
            },
        );
    })
    .is_some()
    .into()
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_snapshot_encode(
    blocks: *const Block,
    n: usize,
    out: *mut u8,
    cap: usize,
    len: *mut usize,
) -> c_int {
    write_binary(out, cap.min(snapshot_limit(n).unwrap_or(0)), len, |buf| {
        encode_snapshot(
            array(blocks, n, BLOCKS_MAX)?
                .iter()
                .map(|b| Some((text(b.id)?, b.body.view(STORE_MAX)?))),
            buf,
        )
    })
}

fn snap_input<'a>(p: *const c_void, n: usize, max: usize) -> Option<&'a [u8]> {
    input(p.cast(), n, snapshot_limit(max)?)
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_snapshot_validate(p: *const c_void, n: usize, max: usize) -> c_int {
    snap_input(p, n, max)
        .is_some_and(|b| snapshot(b, max, None).is_ok())
        .into()
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_snapshot_find(
    p: *const c_void,
    n: usize,
    max: usize,
    id: *const c_char,
    found: *mut Bytes,
) -> c_int {
    if found.is_null() {
        return 0;
    }
    unsafe { found.write(Bytes::null()) };
    let Some(id) = text(id).filter(|s| mod_id(s)) else {
        return 0;
    };
    let Some(data) = snap_input(p, n, max) else {
        return 0;
    };
    match snapshot(data, max, Some(id)) {
        Ok(None) => 1,
        Ok(Some(bytes)) => {
            unsafe { found.write(Bytes::from(bytes)) };
            1
        }
        Err(()) => 0,
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawContext {
    owner: *const c_char,
    campaign: *const c_char,
}
impl RawContext {
    fn context(&self) -> Option<save::Context<'_>> {
        save::Context::new(optional_text(self.owner)?, optional_text(self.campaign)?)
    }
}
fn path_out(out: *mut c_char, make_path: impl FnOnce() -> Option<String>) -> c_int {
    if out.is_null() {
        return 0;
    }
    let Some(path) = make_path().filter(|p| p.len() <= 240) else {
        unsafe { out.write(0) };
        return 0;
    };
    unsafe {
        ptr::copy_nonoverlapping(path.as_ptr(), out.cast(), path.len());
        out.add(path.len()).write(0);
    }
    1
}
#[repr(C)]
pub enum SaveResult {
    Refused = -1,
    Unchanged = 0,
    Redirected = 1,
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_save_redirect(
    tainted: c_int,
    ctx: RawContext,
    kind: c_int,
    path: *const c_char,
    out: *mut c_char,
) -> SaveResult {
    if out.is_null() {
        return SaveResult::Refused;
    }
    if tainted == 0 {
        if !ptr::eq(path, out) {
            unsafe { out.write(0) };
        }
        return SaveResult::Unchanged;
    }
    if path_out(out, || {
        ctx.context()?.redirect(kind, text(path)?.as_bytes())
    }) == 1
    {
        SaveResult::Redirected
    } else {
        SaveResult::Refused
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_save_sidecar_path(
    ctx: RawContext,
    slot: i64,
    mst: c_int,
    out: *mut c_char,
) -> c_int {
    path_out(out, || ctx.context()?.sidecar(slot, mst != 0))
}
fn store_name(id: *const c_char, c: *const c_char) -> Option<String> {
    save::store_path(text(id)?, optional_text(c)?)
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_store_path(id: *const c_char, c: *const c_char, out: *mut c_char) -> c_int {
    path_out(out, || store_name(id, c))
}
#[repr(C)]
pub struct Mod {
    id: *const c_char,
    version: *const c_char,
}
#[repr(C)]
pub struct Meta {
    context: RawContext,
    hash: *const c_char,
    build: u32,
    mods: *const Mod,
    count: usize,
    floor: *const c_char,
}
impl Meta {
    fn render(&self) -> Option<String> {
        save::metadata(
            self.context.context()?,
            text(self.hash)?,
            self.build,
            if self.floor.is_null() {
                None
            } else {
                Some(text(self.floor)?)
            },
            array(self.mods, self.count, BLOCKS_MAX)?
                .iter()
                .map(|m| Some((text(m.id)?, text(m.version)?))),
        )
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_save_metadata_write(
    m: *const Meta,
    out: *mut c_char,
    cap: usize,
    len: *mut usize,
) -> c_int {
    if !len.is_null() {
        unsafe { len.write(0) };
    }
    if cap == 0 || out.is_null() {
        return 0;
    }
    unsafe { out.write(0) };
    if len.is_null() {
        return 0;
    }
    let Some(s) = unsafe { m.as_ref() }
        .and_then(Meta::render)
        .filter(|s| s.len() < cap)
    else {
        return 0;
    };
    unsafe {
        ptr::copy_nonoverlapping(s.as_ptr(), out.cast(), s.len());
        out.add(s.len()).write(0);
        len.write(s.len());
    }
    1
}
#[repr(C)]
pub enum SidecarResult {
    Match,
    Warn,
    Refuse,
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_save_metadata_check(
    data: *const c_void,
    n: usize,
    hash: *const c_char,
    allow: c_int,
) -> SidecarResult {
    if input(data.cast(), n, save::META_MAX)
        .zip(text(hash))
        .and_then(|(d, h)| save::matches_metadata(d, h))
        .is_some()
    {
        SidecarResult::Match
    } else if allow != 0 {
        SidecarResult::Warn
    } else {
        SidecarResult::Refuse
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_save_metadata_floor(
    data: *const c_void,
    n: usize,
    floor: *const c_char,
) -> c_int {
    input(data.cast(), n, save::META_MAX)
        .zip(text(floor))
        .is_some_and(|(d, f)| save::same_floor(d, f))
        .into()
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_save_metadata_version(
    data: *const c_void,
    n: usize,
    id: *const c_char,
    out: *mut c_char,
    cap: usize,
) -> c_int {
    let found = input(data.cast(), n, save::META_MAX)
        .zip(text(id))
        .and_then(|(d, id)| save::version_of(d, id));
    let Some(out) = (unsafe { crate::ffi::array_mut(out.cast::<u8>(), cap) }) else {
        return 0;
    };
    crate::ffi::write_cstr(out, found.unwrap_or_default().as_bytes());
    c_int::from(found.is_some())
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_save_metadata_difference(
    data: *const c_void,
    n: usize,
    mods: *const Mod,
    count: usize,
    out: *mut c_char,
    cap: usize,
) -> c_int {
    let now = array(mods, count, BLOCKS_MAX).and_then(|mods| {
        mods.iter()
            .map(|m| Some((text(m.id)?, text(m.version)?)))
            .collect::<Option<_>>()
    });
    let found = input(data.cast(), n, save::META_MAX)
        .zip(now)
        .and_then(|(d, now)| save::difference(d, &now));
    let Some(out) = (unsafe { crate::ffi::array_mut(out.cast::<u8>(), cap) }) else {
        return 0;
    };
    crate::ffi::write_cstr(out, found.as_deref().unwrap_or_default().as_bytes());
    c_int::from(found.is_some())
}

type Remove = extern "C" fn(*mut c_void, *const c_char) -> c_int;
type Write = extern "C" fn(*mut c_void, *const c_char, *const c_void, usize) -> c_int;
type Replace = extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int;
#[repr(C)]
pub struct Io {
    ctx: *mut c_void,
    remove: Option<Remove>,
    write: Option<Write>,
    replace: Option<Replace>,
}
struct Files {
    ctx: *mut c_void,
    remove: Remove,
    write: Write,
    replace: Replace,
}
impl Files {
    fn new(io: *const Io) -> Option<Self> {
        let io = unsafe { io.as_ref() }?;
        Some(Self {
            ctx: io.ctx,
            remove: io.remove?,
            write: io.write?,
            replace: io.replace?,
        })
    }
    fn publish(&self, path: &str, data: *const c_void, n: usize) -> Option<()> {
        let temp = CString::new(format!("{path}.tmp")).ok()?;
        let path = CString::new(path).ok()?;
        if (self.remove)(self.ctx, temp.as_ptr()) == 0 {
            return None;
        }
        if (self.write)(self.ctx, temp.as_ptr(), data, n) != 0
            && (self.replace)(self.ctx, temp.as_ptr(), path.as_ptr()) != 0
        {
            return Some(());
        }
        (self.remove)(self.ctx, temp.as_ptr());
        None
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_store_publish(
    io: *const Io,
    id: *const c_char,
    c: *const c_char,
    data: *const c_void,
    n: usize,
) -> c_int {
    (|| {
        let io = Files::new(io)?;
        let path = store_name(id, c)?;
        input(data.cast(), n, STORE_MAX).filter(|b| valid(b))?;
        io.publish(&path, data, n)
    })()
    .is_some()
    .into()
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_store_quarantine(io: *const Io, id: *const c_char, c: *const c_char) -> c_int {
    (|| {
        let io = Files::new(io)?;
        let path = store_name(id, c)?;
        let bad = CString::new(format!("{path}.bad")).ok()?;
        let path = CString::new(path).ok()?;
        Some((io.replace)(io.ctx, path.as_ptr(), bad.as_ptr()))
    })()
    .unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_save_publish(
    io: *const Io,
    m: *const Meta,
    slot: i64,
    data: *const c_void,
    n: usize,
) -> c_int {
    (|| {
        let io = Files::new(io)?;
        let m = unsafe { m.as_ref() }?;
        let ctx = m.context.context()?;
        let meta = ctx.sidecar(slot, false)?;
        let mst = ctx.sidecar(slot, true)?;
        let path = CString::new(meta.as_str()).ok()?;
        if (io.remove)(io.ctx, path.as_ptr()) == 0 {
            return None;
        }
        snapshot(snap_input(data, n, BLOCKS_MAX)?, BLOCKS_MAX, None).ok()?;
        let s = m.render()?;
        io.publish(&mst, data, n)?;
        io.publish(&meta, s.as_ptr().cast(), s.len())
    })()
    .is_some()
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Trace {
        paths: Vec<String>,
        fail_metadata: bool,
    }

    extern "C" fn remove(ctx: *mut c_void, path: *const c_char) -> i32 {
        let trace = unsafe { &mut *ctx.cast::<Trace>() };
        trace.paths.push(text(path).unwrap_or_default().to_owned());
        1
    }

    extern "C" fn write(
        ctx: *mut c_void,
        path: *const c_char,
        data: *const c_void,
        n: usize,
    ) -> i32 {
        let trace = unsafe { &mut *ctx.cast::<Trace>() };
        let name = text(path).unwrap_or_default();
        if name.ends_with(".mod.tmp") && (data.is_null() || n == 0 || trace.fail_metadata) {
            return 0;
        }
        trace.paths.push(name.to_owned());
        1
    }

    extern "C" fn replace(ctx: *mut c_void, from: *const c_char, to: *const c_char) -> i32 {
        let trace = unsafe { &mut *ctx.cast::<Trace>() };
        trace.paths.push(format!(
            "{} -> {}",
            text(from).unwrap_or_default(),
            text(to).unwrap_or_default()
        ));
        1
    }

    #[test]
    fn redirect_in_place() {
        let mut path = [0u8; 241];
        crate::ffi::write_cstr(&mut path, b"save/slot1.sav");
        let p = path.as_mut_ptr().cast();
        let ctx = RawContext {
            owner: ptr::null(),
            campaign: ptr::null(),
        };
        assert!(matches!(
            nx_save_redirect(0, ctx, 0, p, p),
            SaveResult::Unchanged
        ));
        assert_eq!(CStr::from_bytes_until_nul(&path), Ok(c"save/slot1.sav"));
        assert!(matches!(
            nx_save_redirect(1, ctx, 0, p, p),
            SaveResult::Redirected
        ));
        assert_eq!(
            CStr::from_bytes_until_nul(&path),
            Ok(c"modsaves/_tainted/slot1.sav")
        );
    }

    #[test]
    fn publish_order_and_quarantine() {
        let mut trace = Trace::default();
        let io = Io {
            ctx: ptr::from_mut(&mut trace).cast(),
            remove: Some(remove),
            write: Some(write),
            replace: Some(replace),
        };
        let meta = Meta {
            context: RawContext {
                owner: c"alpha".as_ptr(),
                campaign: c"story".as_ptr(),
            },
            hash: c"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".as_ptr(),
            build: 2008,
            mods: ptr::null(),
            count: 0,
            floor: ptr::null(),
        };
        let empty = b"NXS1\0\0\0\0";
        assert_eq!(
            nx_store_publish(
                &io,
                meta.context.owner,
                meta.context.campaign,
                empty.as_ptr().cast(),
                empty.len()
            ),
            1
        );
        assert_eq!(trace.paths.len(), 3);
        assert_eq!(
            trace.paths.last().map(String::as_str),
            Some("modsaves/alpha/story/store.dat.tmp -> modsaves/alpha/story/store.dat")
        );
        trace.paths.clear();
        assert_eq!(
            nx_store_quarantine(&io, meta.context.owner, meta.context.campaign),
            1
        );
        assert_eq!(
            trace.paths,
            ["modsaves/alpha/story/store.dat -> modsaves/alpha/story/store.dat.bad"]
        );
        trace.paths.clear();
        assert_eq!(nx_save_publish(&io, &meta, 2, ptr::null(), 0), 1);
        assert_eq!(trace.paths.len(), 7);
        assert_eq!(
            trace.paths.first().map(String::as_str),
            Some("modsaves/alpha/story/slot2.mod")
        );
        assert!(
            trace
                .paths
                .get(3)
                .is_some_and(|p| p.ends_with(" -> modsaves/alpha/story/slot2.mst"))
        );
        assert!(
            trace
                .paths
                .last()
                .is_some_and(|p| p.ends_with(" -> modsaves/alpha/story/slot2.mod"))
        );
        trace.paths.clear();
        trace.fail_metadata = true;
        assert_eq!(nx_save_publish(&io, &meta, 2, ptr::null(), 0), 0);
        assert_eq!(trace.paths.len(), 6);
        assert_eq!(
            trace.paths.last().map(String::as_str),
            Some("modsaves/alpha/story/slot2.mod.tmp")
        );
    }
}
