#![allow(unsafe_code)]

use super::{abi::*, *};
use std::{
    collections::BTreeSet,
    ffi::{CString, c_char, c_void},
    mem, ptr,
};

type Log = Option<extern "C" fn(*mut c_void, *const c_char)>;
type Vlog = Option<extern "C" fn(*mut c_void, i32, *const c_char, i32)>;
type Opaque = *mut c_void;

unsafe extern "C" {
    fn malloc(size: usize) -> Opaque;
    fn realloc(p: Opaque, size: usize) -> Opaque;
    fn free(p: Opaque);
}

fn cbytes<'a>(s: *const c_char) -> &'a [u8] {
    if s.is_null() {
        &[]
    } else {
        unsafe { CStr::from_ptr(s) }.to_bytes()
    }
}
fn ctext<'a>(s: *const c_char) -> &'a str {
    std::str::from_utf8(cbytes(s)).unwrap_or_default()
}
fn array<'a, T>(p: *const T, n: usize, max: usize) -> Result<&'a [T]> {
    if n > max {
        return Err(E::Value);
    }
    unsafe { crate::ffi::array(p, n) }.ok_or(E::Value)
}
fn array_mut<'a, T>(p: *mut T, n: usize, max: usize) -> Result<&'a mut [T]> {
    if n > max {
        return Err(E::Value);
    }
    unsafe { crate::ffi::array_mut(p, n) }.ok_or(E::Value)
}
fn entrance(m: &Manifest, map: &Name) -> bool {
    let names = |p, n| array::<Name>(p, n, LINES).unwrap_or_default();
    let episodes = array(m.episodes, m.episode_count, LINES).unwrap_or_default();
    let campaigns = array(m.campaigns, m.campaign_count, LINES).unwrap_or_default();
    super::entrance(
        map,
        episodes.iter().map(|e| (&e.id, names(e.maps, e.map_count))),
        campaigns
            .iter()
            .filter(|c| c.endless != 0)
            .map(|c| names(c.episodes, c.episode_count)),
    )
}
fn export<T>(values: Vec<T>, dst: &mut *mut T, count: &mut usize) -> Result<()> {
    if values.is_empty() {
        return Ok(());
    }
    let n = values.len();
    let p = unsafe { malloc(n.checked_mul(size_of::<T>()).ok_or(E::Memory)?) }.cast::<T>();
    if p.is_null() {
        return Err(E::Memory);
    }
    for (slot, value) in (0..n).zip(values) {
        unsafe { p.add(slot).write(value) }
    }
    *dst = p;
    *count = n;
    Ok(())
}
fn release<T>(p: &mut *mut T) {
    unsafe { free(mem::take(p).cast()) }
}
fn send(log: Log, ctx: Opaque, msg: &str) {
    if let Some(log) = log
        && let Ok(s) = CString::new(msg)
    {
        log(ctx, s.as_ptr())
    }
}
fn report(
    out: *mut Issue,
    file: &str,
    line: u32,
    code: i32,
    reason: &str,
    log: Log,
    ctx: Opaque,
) -> i32 {
    let level = if code == 0 { "warning" } else { "error" };
    let printable = |s: &str| -> String {
        s.chars()
            .take(255)
            .map(|c| if (' '..='~').contains(&c) { c } else { '?' })
            .collect()
    };
    let text = Field::new(&format!(
        "{}:{line}: {level}: {}",
        printable(file),
        printable(reason)
    ));
    if !out.is_null() && code != 0 {
        unsafe { out.write(Issue { code, line, text }) }
    }
    if let Some(log) = log {
        log(ctx, text.0.as_ptr().cast())
    }
    code
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_issue_set(
    out: *mut Issue,
    file: *const c_char,
    line: u32,
    code: i32,
    reason: *const c_char,
    log: Log,
    ctx: Opaque,
) -> i32 {
    report(out, ctext(file), line, code, ctext(reason), log, ctx)
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_id_valid(p: *const c_char) -> i32 {
    i32::from(mod_id(ctext(p)).is_ok())
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_local_valid(p: *const c_char) -> i32 {
    i32::from(local(ctext(p)).is_ok())
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_last_valid(p: *const c_char) -> i32 {
    i32::from(config::last_valid(ctext(p)))
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_version_cmp(a: Version, b: Version) -> i32 {
    a.cmp(&b) as i32
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_text_ascii(out: *mut u8, text: *const u8) {
    if out.is_null() {
        return;
    }
    let mut result = [0; 513];
    let mut i = 0usize;
    let mut n = 0usize;
    while !text.is_null() && i < 512 {
        let b = unsafe { *text.add(i) };
        if b == 0 {
            break;
        }
        if let Some(dst) = result.get_mut(n) {
            *dst = if (32..127).contains(&b) { b } else { b'?' }
        }
        n = n.saturating_add(1);
        i = i.saturating_add(1);
        if b >= 128 {
            while i < 512 && unsafe { *text.add(i) } & 192 == 128 {
                i = i.saturating_add(1)
            }
        }
    }
    unsafe { ptr::copy_nonoverlapping(result.as_ptr(), out, n.saturating_add(1)) }
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_append(
    array_ptr: *mut Opaque,
    count: *mut usize,
    size: usize,
    limit: usize,
) -> Opaque {
    let (Some(array), Some(n)) = (unsafe { array_ptr.as_mut() }, unsafe { count.as_mut() }) else {
        return ptr::null_mut();
    };
    if *n >= limit || size == 0 {
        return ptr::null_mut();
    }
    if *n == 0 || n.is_power_of_two() {
        let cap = n.saturating_mul(2).max(1).min(limit);
        let Some(len) = cap.checked_mul(size).filter(|&n| n <= isize::MAX as usize) else {
            return ptr::null_mut();
        };
        let p = unsafe { realloc(*array, len) };
        if p.is_null() {
            return p;
        }
        *array = p
    }
    let Some(at) = n.checked_mul(size) else {
        return ptr::null_mut();
    };
    if array.is_null() {
        return ptr::null_mut();
    }
    let p = unsafe { array.cast::<u8>().add(at) };
    unsafe { p.write_bytes(0, size) }
    *n = n.saturating_add(1);
    p.cast()
}

fn trim_manifest(m: &mut Manifest) {
    if let Ok(camps) = array_mut(m.campaigns, m.campaign_count, LINES) {
        for c in camps {
            release(&mut c.episodes)
        }
    }
    if let Ok(eps) = array_mut(m.episodes, m.episode_count, LINES) {
        for e in eps {
            release(&mut e.maps)
        }
    }
    release(&mut m.campaigns);
    release(&mut m.episodes);
    release(&mut m.maps);
    m.campaign_count = 0;
    m.episode_count = 0;
    m.map_count = 0
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_manifest_trim(m: *mut Manifest) {
    if let Some(m) = unsafe { m.as_mut() } {
        trim_manifest(m)
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_manifest_free(m: *mut Manifest) {
    if let Some(m) = unsafe { m.as_mut() } {
        trim_manifest(m);
        release(&mut m.requires);
        release(&mut m.load_after);
        release(&mut m.conflicts);
        *m = Manifest::default()
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_active_free(a: *mut Active) {
    if let Some(a) = unsafe { a.as_mut() } {
        release(&mut a.enabled);
        *a = Active::default()
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_order_free(o: *mut Order) {
    if let Some(o) = unsafe { o.as_mut() } {
        release(&mut o.ids);
        *o = Order::default()
    }
}

fn export_manifest(model: manifest::Model, m: &mut Manifest) -> Result<()> {
    *m = model.header;
    export(model.requires, &mut m.requires, &mut m.requires_count)?;
    export(model.after, &mut m.load_after, &mut m.load_after_count)?;
    export(model.conflicts, &mut m.conflicts, &mut m.conflict_count)?;
    export(model.maps, &mut m.maps, &mut m.map_count)?;
    let (rows, lists): (Vec<_>, Vec<_>) = model.campaigns.into_iter().unzip();
    export(rows, &mut m.campaigns, &mut m.campaign_count)?;
    for (r, list) in array_mut(m.campaigns, m.campaign_count, LINES)?
        .iter_mut()
        .zip(lists)
    {
        export(list, &mut r.episodes, &mut r.episode_count)?
    }
    let (rows, lists): (Vec<_>, Vec<_>) = model.episodes.into_iter().unzip();
    export(rows, &mut m.episodes, &mut m.episode_count)?;
    for (r, list) in array_mut(m.episodes, m.episode_count, LINES)?
        .iter_mut()
        .zip(lists)
    {
        export(list, &mut r.maps, &mut r.map_count)?
    }
    Ok(())
}

fn read_lines<'a>(p: *const u8, len: usize, issue: *mut Issue) -> Parsed<Lines<'a>> {
    if !issue.is_null() {
        unsafe { issue.write(Issue::default()) }
    }
    if len > FILE_MAX {
        return Err(Diagnostic::new(E::Limit, 0, "file exceeds 64 KiB"));
    }
    Lines::new(
        unsafe { crate::ffi::bytes(p, len) }
            .ok_or_else(|| Diagnostic::new(E::Syntax, 0, "missing text buffer"))?,
    )
}
fn outcome(result: Parsed<()>, issue: *mut Issue, file: &str, log: Log, ctx: Opaque) -> i32 {
    match result {
        Ok(()) => 0,
        Err(d) => report(issue, file, d.line, d.code as i32, &d.reason, log, ctx),
    }
}
fn oom(_: E) -> Diagnostic {
    Diagnostic::new(E::Memory, 0, "out of memory")
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_manifest_parse(
    out: *mut Manifest,
    folder: *const c_char,
    data: *const u8,
    len: usize,
    issue: *mut Issue,
    log: Log,
    ctx: Opaque,
) -> i32 {
    if out.is_null() {
        return E::Value as i32;
    }
    unsafe {
        out.write(Manifest {
            memory_mb: 32,
            ..Default::default()
        })
    }
    let id = ctext(folder);
    let file = format!("{}/mod.txt", if mod_id(id).is_ok() { id } else { "?" });
    let result = read_lines(data, len, issue).and_then(|lines| {
        if mod_id(id).is_ok() {
            unsafe { (*out).memory_mb = 0 }
        }
        let m = manifest::parse(&lines, id, |n, s| {
            report(ptr::null_mut(), &file, n, 0, s, log, ctx);
        })?;
        export_manifest(m, unsafe { &mut *out })
            .inspect_err(|_| nx_mod_manifest_free(out))
            .map_err(oom)
    });
    outcome(result, issue, &file, log, ctx)
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_active_parse(
    out: *mut Active,
    data: *const u8,
    len: usize,
    issue: *mut Issue,
    log: Log,
    ctx: Opaque,
) -> i32 {
    parse_active(out, data, len, issue, log, ctx, None)
}
fn parse_active(
    out: *mut Active,
    data: *const u8,
    len: usize,
    issue: *mut Issue,
    log: Log,
    ctx: Opaque,
    trace: Option<&mut i32>,
) -> i32 {
    if out.is_null() {
        return E::Value as i32;
    }
    unsafe { out.write(Active::default()) }
    let file = "active.txt";
    let text = config::readable(
        unsafe { crate::ffi::bytes(data, len.min(FILE_MAX.saturating_add(1))) }.unwrap_or_default(),
    );
    let result = read_lines(text.as_ptr(), text.len(), issue).and_then(|lines| {
        let sel = config::active(&lines, |n, s| {
            report(ptr::null_mut(), file, n, 0, s, log, ctx);
        })?;
        let a = unsafe { &mut *out };
        export(sel.ids, &mut a.enabled, &mut a.enabled_count).map_err(oom)?;
        a.last_campaign = sel.last;
        a.allow_hash_mismatch = sel.mismatch;
        a.lighting = sel.lighting;
        if let Some(value) = trace {
            *value = i32::from(sel.trace_vfs);
        }
        Ok(())
    });
    outcome(result, issue, file, log, ctx)
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_order_parse(
    out: *mut Order,
    data: *const u8,
    len: usize,
    issue: *mut Issue,
    log: Log,
    ctx: Opaque,
) -> i32 {
    if out.is_null() {
        return E::Value as i32;
    }
    unsafe { out.write(Order::default()) }
    let file = "loadorder.txt";
    let result = read_lines(data, len, issue).and_then(|lines| {
        let ids = config::order(&lines, |n, s| {
            report(ptr::null_mut(), file, n, 0, s, log, ctx);
        });
        let o = unsafe { &mut *out };
        export(ids, &mut o.ids, &mut o.count).map_err(oom)
    });
    outcome(result, issue, file, log, ctx)
}
fn record_issue(record: &mut Record, line: u32, code: E, reason: &str, log: Log, ctx: Opaque) {
    record.enabled = 0;
    report(
        &mut record.issue,
        &format!("{}/mod.txt", record.folder.text()),
        line,
        code as i32,
        reason,
        log,
        ctx,
    );
}
fn resolve_set(s: &mut Set, log: Log, ctx: Opaque) -> Result<()> {
    if s.count > MOD_MAX {
        return Err(E::Limit);
    }
    release(&mut s.order);
    s.enabled_count = 0;
    let mods = array_mut(s.mods, s.count, MOD_MAX)?;
    mods.sort_unstable_by_key(|m| m.folder);
    let active = array(s.active.enabled, s.active.enabled_count, FILE_MAX)?;
    let priority = array(s.priority.ids, s.priority.count, LINES)?;
    let mut nodes = Vec::with_capacity(mods.len());
    for m in mods.iter_mut() {
        m.requested = i32::from(active.contains(&m.folder));
        if m.issue.code >= E::Dependency as i32 && m.issue.code != E::Runtime as i32 {
            m.issue = Issue::default()
        }
        m.enabled = i32::from(m.requested != 0 && m.issue.code == 0);
        m.slot = -1;
        if m.enabled != 0 && m.trimmed != 0 {
            record_issue(
                m,
                0,
                E::Io,
                "manifest not kept: selected after discovery; discover again",
                log,
                ctx,
            )
        }
        let mf = &m.manifest;
        nodes.push(resolve::Node {
            id: m.folder,
            version: mf.version,
            enabled: m.enabled != 0,
            rank: priority
                .iter()
                .position(|id| *id == m.folder)
                .unwrap_or(usize::MAX),
            requires: array(mf.requires, mf.requires_count, FILE_MAX)?,
            after: array(mf.load_after, mf.load_after_count, FILE_MAX)?,
            conflicts: array(mf.conflicts, mf.conflict_count, FILE_MAX)?,
        });
    }
    let mut order = resolve::resolve(&mut nodes, |at, e, reason| {
        if let Some(m) = mods.get_mut(at) {
            record_issue(m, 0, e, &reason, log, ctx)
        }
    })?;
    let enabled = order.len();
    order.resize(s.count, 0);
    export(order, &mut s.order, &mut s.enabled_count)?;
    s.enabled_count = enabled;
    Ok(())
}
fn status(result: Result<()>) -> i32 {
    result.err().unwrap_or(E::Ok) as i32
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_resolve(s: *mut Set, log: Log, ctx: Opaque) -> i32 {
    status(
        unsafe { s.as_mut() }
            .ok_or(E::Value)
            .and_then(|s| resolve_set(s, log, ctx)),
    )
}

#[repr(C)]
struct Entry {
    vpath: *const c_char,
    src: *const c_char,
    size: u64,
    slot: i32,
    loader_only: i32,
}
#[repr(C)]
struct MapDir {
    dir: *const c_char,
    name: *const c_char,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Io {
    write_bytes: unsafe extern "C" fn(
        dir: *const c_char,
        name: *const c_char,
        data: *const u8,
        len: usize,
    ) -> i32,
    list_folders: unsafe extern "C" fn(
        dir: *const c_char,
        cb: extern "C" fn(Opaque, *const c_char, i32) -> i32,
        ctx: Opaque,
    ) -> i32,
    directory: unsafe extern "C" fn(base: *const c_char, rel: *const c_char) -> i32,
    small_read: unsafe extern "C" fn(
        base: *const c_char,
        root: Opaque,
        rel: *const c_char,
        data: *mut *mut u8,
        len: *mut usize,
    ) -> i32,
    root_open: unsafe extern "C" fn(path: *const c_char, out: *mut Opaque) -> i32,
    root_close: unsafe extern "C" fn(root: Opaque),
    read: unsafe extern "C" fn(
        root: Opaque,
        path: *const c_char,
        size: u64,
        out: *mut *mut u8,
        len: *mut usize,
    ) -> i32,
    index_new: unsafe extern "C" fn() -> Opaque,
    index_free: unsafe extern "C" fn(index: Opaque),
    index_add_mod: unsafe extern "C" fn(
        index: Opaque,
        id: *const c_char,
        dirs: *const MapDir,
        count: usize,
        slot: *mut i32,
    ) -> i32,
    index_scan:
        unsafe extern "C" fn(index: Opaque, slot: i32, root: Opaque, log: Vlog, ctx: Opaque) -> i32,
    index_finish: unsafe extern "C" fn(index: Opaque, log: Vlog, ctx: Opaque),
    index_count: unsafe extern "C" fn(index: Opaque) -> usize,
    index_at: unsafe extern "C" fn(index: Opaque, i: usize) -> *const Entry,
}
static IO: std::sync::OnceLock<Io> = std::sync::OnceLock::new();
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_register_io(io: *const Io) {
    if let Some(io) = unsafe { io.as_ref() } {
        let _ = IO.set(*io);
    }
}
fn write_config(dir: *const c_char, name: &CStr, data: Result<String>) -> i32 {
    match (data, IO.get()) {
        (Err(e), _) => e as i32,
        (Ok(s), Some(io)) if !dir.is_null() => unsafe {
            (io.write_bytes)(dir, name.as_ptr(), s.as_ptr(), s.len())
        },
        _ => E::Io as i32,
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_active_write(dir: *const c_char, a: *const Active) -> i32 {
    nx_mod_active_write_trace(dir, a, 0)
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_active_write_trace(
    dir: *const c_char,
    a: *const Active,
    trace: i32,
) -> i32 {
    let data = unsafe { a.as_ref() }.ok_or(E::Value).and_then(|a| {
        config::write_active(
            array(a.enabled, a.enabled_count, FILE_MAX)?,
            a.last_campaign.cstr()?.to_str().map_err(|_| E::Value)?,
            a.allow_hash_mismatch,
            trace != 0,
            a.lighting,
        )
    });
    write_config(dir, c"active.txt", data)
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_order_write(dir: *const c_char, o: *const Order) -> i32 {
    let data = unsafe { o.as_ref() }
        .ok_or(E::Value)
        .and_then(|o| config::write_order(array(o.ids, o.count, LINES).map_err(|_| E::Limit)?));
    write_config(dir, c"loadorder.txt", data)
}

struct Buffer {
    p: *mut u8,
    len: usize,
}
impl Buffer {
    fn read(
        max: usize,
        read: impl FnOnce(*mut *mut u8, *mut usize) -> i32,
    ) -> std::result::Result<Self, i32> {
        let mut b = Self {
            p: ptr::null_mut(),
            len: 0,
        };
        let e = read(&mut b.p, &mut b.len);
        if e != 0 {
            return Err(e);
        }
        if b.len > max || (b.len != 0 && b.p.is_null()) {
            return Err(vfs::Error::Io as i32);
        }
        Ok(b)
    }
    fn bytes(&self) -> &[u8] {
        unsafe { crate::ffi::bytes(self.p, self.len) }.unwrap_or_default()
    }
}
impl Drop for Buffer {
    fn drop(&mut self) {
        release(&mut self.p)
    }
}
fn read_small(io: &Io, base: &CStr, root: Opaque, name: &CStr) -> std::result::Result<Buffer, i32> {
    Buffer::read(FILE_MAX, |p, n| unsafe {
        (io.small_read)(base.as_ptr(), root, name.as_ptr(), p, n)
    })
}
fn small_file_error(code: i32) -> E {
    if code == vfs::Error::Nomem as i32 {
        E::Memory
    } else if code == vfs::Error::Size as i32 {
        E::Limit
    } else {
        E::Io
    }
}
fn verror(code: i32) -> &'static str {
    crate::vfs::error_text(code)
        .to_str()
        .unwrap_or("unknown error")
}
fn free_record(m: &mut Record) {
    nx_mod_manifest_free(&mut m.manifest);
    if let Some(io) = IO.get() {
        unsafe { (io.root_close)(mem::take(&mut m.root)) }
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_set_free(s: *mut Set) {
    if let Some(s) = unsafe { s.as_mut() } {
        if let Ok(mods) = array_mut(s.mods, s.count, MOD_MAX) {
            for m in mods {
                free_record(m)
            }
        }
        release(&mut s.mods);
        release(&mut s.order);
        nx_mod_active_free(&mut s.active);
        nx_mod_order_free(&mut s.priority);
        *s = Set::default()
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_skins(surf: *const u8, len: usize, each: Log, ctx: Opaque) {
    let (Some(data), Some(each)) = (unsafe { crate::ffi::bytes(surf, len) }, each) else {
        return;
    };
    const KEPT_ROWS: u32 = 8191;
    let mut skins = BTreeSet::new();
    let mut rows = 0u32;
    let _ = crate::content::elements(data, |element, attributes| {
        if element != b"mesh" || rows >= KEPT_ROWS {
            return;
        }
        rows = rows.saturating_add(1);
        for (_, name) in attributes.iter().filter(|(key, _)| *key == b"skin") {
            skins.extend(CString::new(name.to_ascii_lowercase()));
        }
    });
    for name in skins {
        each(ctx, name.as_ptr())
    }
}
const PARTS: [&[u8]; 8] = [
    b"assets",
    b"gamedata",
    b"maps",
    b"mapskin",
    b"music",
    b"scripts",
    b"sky",
    b"ui",
];
struct Scan<'a> {
    loose: bool,
    io: &'a Io,
    s: &'a mut Set,
    dir: &'a CStr,
    build: i32,
    log: Log,
    ctx: Opaque,
    error: Option<E>,
}
impl Scan<'_> {
    fn log_folder(&self, name: &[u8], reason: &str) {
        let safe: String = name
            .iter()
            .take(64)
            .map(|&c| {
                if (32..127).contains(&c) {
                    char::from(c)
                } else {
                    '?'
                }
            })
            .collect();
        send(self.log, self.ctx, &format!("mods/{safe}: {reason}"))
    }
    fn has_manifest(&self, root: Opaque, base: &CStr, rel: &CStr) -> bool {
        match read_small(self.io, base, root, rel) {
            Ok(_) => true,
            Err(e) => e != vfs::Error::Notfound as i32,
        }
    }
    fn skipped(&self, name: &CStr, root: Opaque, base: &CStr) {
        let mut inner = Inner::default();
        let part = PARTS.contains(&name.to_bytes().to_ascii_lowercase().as_slice());
        let own = read_small(self.io, base, root, c"mod.txt");
        let id = own.ok().and_then(|b| own_id(b.bytes()));
        let why = if let Some(id) = id {
            format!("rename the folder to {}; skipped", id.text())
        } else if self.has_manifest(root, base, c"mod.txt") {
            format!("{FOLDER_NAME}; skipped")
        } else if self.has_manifest(root, base, c"mod.txt.txt") {
            "rename its file mod.txt.txt to mod.txt; skipped".to_owned()
        } else if part && self.loose {
            return;
        } else if part {
            "a part of a mod, move it into the folder of that mod; skipped".to_owned()
        } else {
            unsafe {
                (self.io.list_folders)(base.as_ptr(), on_inner, ptr::from_mut(&mut inner).cast())
            };
            let nested = inner.names.iter().find(|n| {
                CString::new(format!("{}/mod.txt", n.text()))
                    .is_ok_and(|rel| self.has_manifest(root, base, &rel))
            });
            nested.map_or_else(
                || "no mod.txt in this folder; skipped".to_owned(),
                |n| format!("move its folder {} straight into mods; skipped", n.text()),
            )
        };
        self.log_folder(name.to_bytes(), &why)
    }
    fn folder(&mut self, name: &CStr, kind: i32) -> Result<()> {
        let io = self.io;
        let bytes = name.to_bytes();
        if kind < 0 {
            let lower = bytes.to_ascii_lowercase();
            if [&b".zip"[..], b".7z", b".rar"]
                .iter()
                .any(|end| lower.ends_with(end))
            {
                self.log_folder(
                    bytes,
                    "an archive has to be unpacked into a folder; skipped",
                )
            }
            return Ok(());
        }
        if bytes == b"_tainted" {
            return Ok(());
        }
        if kind == 0 {
            self.log_folder(bytes, "a link is not followed, use a real folder; skipped");
            return Ok(());
        }
        let id = name.to_str().ok().and_then(|s| mod_id(s).ok());
        let base = self.dir.to_bytes();
        if base
            .len()
            .saturating_add(name.to_bytes().len())
            .saturating_add(2)
            > 32768
        {
            return Err(E::Memory);
        }
        let mut path = base.to_vec();
        path.push(b'/');
        path.extend_from_slice(name.to_bytes());
        let path = CString::new(path).map_err(|_| E::Io)?;
        let Some(id) = id else {
            let mut root = ptr::null_mut();
            if unsafe { (io.root_open)(path.as_ptr(), &mut root) } == 0 {
                self.skipped(name, root, &path);
                unsafe { (io.root_close)(root) }
            } else {
                self.log_folder(bytes, &format!("{FOLDER_NAME}; skipped"))
            }
            return Ok(());
        };
        let requested =
            array(self.s.active.enabled, self.s.active.enabled_count, FILE_MAX)?.contains(&id);
        let mut r = Record {
            folder: id,
            slot: -1,
            requested: i32::from(requested),
            ..Default::default()
        };
        let open = if unsafe { (io.directory)(self.dir.as_ptr(), name.as_ptr()) } == 0 {
            vfs::Error::Reparse as i32
        } else {
            unsafe { (io.root_open)(path.as_ptr(), &mut r.root) }
        };
        let result = if open == 0 {
            read_small(io, &path, r.root, c"mod.txt")
        } else {
            Err(open)
        };
        match result {
            Err(e) if e == vfs::Error::Notfound as i32 => {
                if bytes != b"from_disk" {
                    self.skipped(name, r.root, &path);
                }
                free_record(&mut r);
                return Ok(());
            }
            Err(e) if small_file_error(e) == E::Memory => {
                free_record(&mut r);
                return Err(E::Memory);
            }
            Err(e) => record_issue(
                &mut r,
                0,
                small_file_error(e),
                &format!("cannot read manifest: {}", verror(e)),
                self.log,
                self.ctx,
            ),
            Ok(b) => {
                let bytes = b.bytes();
                let err = nx_mod_manifest_parse(
                    &mut r.manifest,
                    name.as_ptr(),
                    bytes.as_ptr(),
                    bytes.len(),
                    &mut r.issue,
                    self.log,
                    self.ctx,
                );
                if err == E::Memory as i32 {
                    free_record(&mut r);
                    return Err(E::Memory);
                }
                r.manifest_hash = crate::crypto::sha256(bytes);
                r.manifest_size = bytes.len();
                if err == 0 {
                    if r.manifest.has_game_build != 0 && r.manifest.game_build != self.build {
                        r.build_warning = 1;
                        self.log_folder(name.to_bytes(), "game_build differs from running build")
                    }
                    let maps = array(r.manifest.maps, r.manifest.map_count, 1024)?;
                    for m in maps {
                        if entrance(&r.manifest, &m.id) {
                            continue;
                        }
                        if unsafe { (io.directory)(path.as_ptr(), m.dir.0.as_ptr().cast()) } == 0 {
                            record_issue(
                                &mut r,
                                m.line,
                                E::Reference,
                                &format!("map {} has no folder {}", m.id.text(), m.dir.text()),
                                self.log,
                                self.ctx,
                            );
                            break;
                        }
                    }
                }
            }
        }
        if !requested || r.issue.code != 0 {
            r.trimmed = if r.manifest.campaign_count == 0 { 1 } else { 2 };
            trim_manifest(&mut r.manifest)
        }
        if self.s.count == MOD_MAX {
            let mods = array_mut(self.s.mods, self.s.count, MOD_MAX)?;
            let worst = mods
                .iter_mut()
                .max_by_key(|m| discovery::rank(m))
                .ok_or(E::Value)?;
            if discovery::rank(&r) < discovery::rank(worst) {
                mem::swap(worst, &mut r)
            }
            self.log_folder(r.folder.bytes(), "over the 256 mod folder limit; skipped");
            self.s.over_limit = self.s.over_limit.saturating_add(1);
            free_record(&mut r)
        } else {
            let dst = nx_mod_append(
                ptr::from_mut(&mut self.s.mods).cast(),
                &mut self.s.count,
                size_of::<Record>(),
                MOD_MAX,
            )
            .cast::<Record>();
            if dst.is_null() {
                free_record(&mut r);
                return Err(E::Memory);
            }
            unsafe { dst.write(r) }
        }
        Ok(())
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_preview_ready(
    set: *mut Set,
    game: *const c_char,
    id: *const c_char,
    build: i32,
    manifest: *const u8,
) -> i32 {
    let (Some(s), Some(io), Some(digest)) = (unsafe { set.as_mut() }, IO.get(), unsafe {
        crate::ffi::bytes(manifest, 32)
    }) else {
        return E::Value as i32;
    };
    let Ok(folder) = mod_id(ctext(id)) else {
        return E::Value as i32;
    };
    let Ok(ready) = CString::new(format!("{}modsget/ready", ctext(game))) else {
        return E::Value as i32;
    };
    if game.is_null() || unsafe { (io.directory)(game, c"modsget/ready".as_ptr()) } == 0 {
        return E::Io as i32;
    }
    let mut scan = Scan {
        loose: false,
        io,
        s,
        dir: &ready,
        build,
        log: None,
        ctx: ptr::null_mut(),
        error: None,
    };
    status((|| {
        let mods = array_mut(scan.s.mods, scan.s.count, MOD_MAX)?;
        if let Some(at) = mods.iter().position(|m| m.folder == folder) {
            mods.swap(at, mods.len().saturating_sub(1));
            free_record(mods.last_mut().ok_or(E::Value)?);
            scan.s.count = scan.s.count.saturating_sub(1);
        }
        scan.folder(unsafe { CStr::from_ptr(id) }, 1)?;
        let mods = array(scan.s.mods, scan.s.count, MOD_MAX)?;
        if !mods
            .iter()
            .any(|m| m.folder == folder && m.manifest_hash == digest)
        {
            return Err(E::Io);
        }
        Ok(())
    })())
}

#[derive(Default)]
struct Inner {
    names: Vec<Id>,
}
extern "C" fn on_inner(ctx: Opaque, name: *const c_char, kind: i32) -> i32 {
    let Some(inner) = (unsafe { ctx.cast::<Inner>().as_mut() }) else {
        return 0;
    };
    if kind > 0
        && !name.is_null()
        && let Ok(id) = mod_id(ctext(name))
    {
        inner.names.push(id)
    }
    i32::from(inner.names.len() < 16)
}
extern "C" fn on_folder(ctx: Opaque, name: *const c_char, kind: i32) -> i32 {
    let Some(scan) = (unsafe { ctx.cast::<Scan<'_>>().as_mut() }) else {
        return 0;
    };
    if name.is_null() {
        return 1;
    }
    match scan.folder(unsafe { CStr::from_ptr(name) }, kind) {
        Ok(()) => 1,
        Err(e) => {
            scan.error = Some(e);
            0
        }
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_discover(
    s: *mut Set,
    dir: *const c_char,
    build: i32,
    log: Log,
    ctx: Opaque,
) -> i32 {
    nx_mod_discover_trace(s, dir, build, log, ctx, ptr::null_mut())
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_discover_trace(
    s: *mut Set,
    dir: *const c_char,
    build: i32,
    log: Log,
    ctx: Opaque,
    trace: *mut i32,
) -> i32 {
    let mut trace = unsafe { trace.as_mut() };
    if let Some(value) = trace.as_deref_mut() {
        *value = 0;
    }
    if s.is_null() {
        return E::Value as i32;
    }
    unsafe { s.write(Set::default()) }
    let s = unsafe { &mut *s };
    let Some(io) = IO.get() else {
        return E::Io as i32;
    };
    let mut root = ptr::null_mut();
    if dir.is_null() || unsafe { (io.directory)(dir, c"".as_ptr()) } == 0 {
        return E::Io as i32;
    }
    let status = unsafe { (io.root_open)(dir, &mut root) };
    if status != 0 {
        return small_file_error(status) as i32;
    }
    let path = unsafe { CStr::from_ptr(dir) };
    for name in [c"active.txt", c"loadorder.txt"] {
        let status = match read_small(io, path, root, name) {
            Ok(b) => {
                if name == c"active.txt" {
                    parse_active(
                        &mut s.active,
                        b.p,
                        b.len,
                        ptr::null_mut(),
                        log,
                        ctx,
                        trace.as_deref_mut(),
                    )
                } else {
                    nx_mod_order_parse(&mut s.priority, b.p, b.len, ptr::null_mut(), log, ctx)
                }
            }
            Err(e) if e == vfs::Error::Notfound as i32 => 0,
            Err(e) => report(
                ptr::null_mut(),
                name.to_str().unwrap_or_default(),
                0,
                small_file_error(e) as i32,
                verror(e),
                log,
                ctx,
            ),
        };
        if status == E::Memory as i32 {
            unsafe { (io.root_close)(root) };
            nx_mod_set_free(s);
            return status;
        }
    }
    let loose = read_small(io, path, root, c"mod.txt");
    unsafe { (io.root_close)(root) }
    let mut scan = Scan {
        loose: loose.is_ok(),
        io,
        s,
        dir: path,
        build,
        log,
        ctx,
        error: None,
    };
    if let Ok(manifest) = loose {
        let name = own_id(manifest.bytes());
        let folder = name.map_or("of its own".to_owned(), |id| format!("named {}", id.text()));
        scan.log_folder(
            b"mod.txt",
            &format!("this mod needs a folder {folder}, move mod.txt and all that came with it there; skipped"),
        )
    }
    let list = unsafe { (io.list_folders)(dir, on_folder, ptr::from_mut(&mut scan).cast()) };
    let mut code = scan.error.map_or(list, |e| e as i32);
    if code == 0 {
        code = nx_mod_resolve(s, log, ctx)
    }
    if code != 0 {
        report(
            ptr::null_mut(),
            "mods",
            0,
            code,
            if code == E::Memory as i32 {
                "out of memory discovering mods"
            } else {
                "cannot discover mods"
            },
            log,
            ctx,
        );
        nx_mod_set_free(s)
    }
    code
}
impl AsRef<[u8]> for Buffer {
    fn as_ref(&self) -> &[u8] {
        self.bytes()
    }
}

struct Index(Opaque, &'static Io);
impl Drop for Index {
    fn drop(&mut self) {
        unsafe { (self.1.index_free)(self.0) }
    }
}
fn entries(io: &Io, index: Opaque) -> impl Iterator<Item = Result<&Entry>> {
    (0..unsafe { (io.index_count)(index) })
        .map(move |i| unsafe { (io.index_at)(index, i).as_ref() }.ok_or(E::Value))
}
fn build_index(s: &mut Set, log: Vlog, ctx: Opaque) -> Result<Opaque> {
    let io = IO.get().ok_or(E::Io)?;
    loop {
        let mods = array_mut(s.mods, s.count, MOD_MAX)?;
        let order = array(s.order, s.enabled_count, MOD_MAX)?;
        if order
            .iter()
            .any(|&i| mods.get(i).is_none_or(|m| m.enabled == 0))
        {
            resolve_set(s, None, ptr::null_mut())?;
            continue;
        }
        for m in mods.iter_mut() {
            m.slot = -1
        }
        let index = Index(unsafe { (io.index_new)() }, io);
        if index.0.is_null() {
            return Err(E::Memory);
        }
        let mut failed = false;
        for &i in order {
            let m = mods.get_mut(i).ok_or(E::Value)?;
            let dirs: Vec<_> = array(m.manifest.maps, m.manifest.map_count, 1024)?
                .iter()
                .filter(|m| m.explicit_dir != 0)
                .map(|m| MapDir {
                    dir: m.dir.0.as_ptr().cast(),
                    name: m.id.0.as_ptr().cast(),
                })
                .collect();
            let mut e = unsafe {
                (io.index_add_mod)(
                    index.0,
                    m.folder.0.as_ptr().cast(),
                    dirs.as_ptr(),
                    dirs.len(),
                    &mut m.slot,
                )
            };
            if e == 0 {
                e = unsafe { (io.index_scan)(index.0, m.slot, m.root, log, ctx) }
            }
            if e == vfs::Error::Nomem as i32 {
                return Err(E::Memory);
            }
            if e != 0 {
                record_issue(
                    m,
                    0,
                    if e == vfs::Error::Count as i32 || e == vfs::Error::ModSize as i32 {
                        E::Limit
                    } else {
                        E::Io
                    },
                    &format!("cannot index mod files: {}", verror(e)),
                    None,
                    ptr::null_mut(),
                );
                failed = true
            }
        }
        if failed {
            continue;
        }
        unsafe { (io.index_finish)(index.0, log, ctx) }
        let mut found = [0u32; MOD_MAX];
        for entry in entries(io, index.0) {
            let entry = entry?;
            if entry.loader_only == 0 {
                continue;
            }
            let i = *order
                .get(usize::try_from(entry.slot).map_err(|_| E::Value)?)
                .ok_or(E::Value)?;
            let m = mods.get_mut(i).ok_or(E::Value)?;
            *found.get_mut(i).ok_or(E::Value)? |=
                discovery::match_files(&mut m.manifest, ctext(entry.src))
        }
        for &i in order {
            let m = mods.get_mut(i).ok_or(E::Value)?;
            if let Some(path) = discovery::missing_file(&m.manifest, *found.get(i).ok_or(E::Value)?)
            {
                if let Some(log) = log {
                    log(
                        ctx,
                        m.slot,
                        path.0.as_ptr().cast(),
                        vfs::Error::Notfound as i32,
                    )
                }
                let reason = format!(
                    "{}, which mod.txt names, is missing or has another name. Install the mod again.",
                    path.text()
                );
                record_issue(m, 0, E::Reference, &reason, None, ptr::null_mut());
                failed = true
            }
        }
        if !failed {
            let idx = index.0;
            mem::forget(index);
            return Ok(idx);
        }
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_build_index(s: *mut Set, out: *mut Opaque, log: Vlog, ctx: Opaque) -> i32 {
    if out.is_null() {
        return E::Value as i32;
    }
    unsafe { out.write(ptr::null_mut()) }
    let Some(s) = (unsafe { s.as_mut() }) else {
        return E::Value as i32;
    };
    match build_index(s, log, ctx) {
        Ok(idx) => {
            unsafe { out.write(idx) };
            0
        }
        Err(e) => {
            if let Ok(mods) = array_mut(s.mods, s.count, MOD_MAX) {
                for m in mods {
                    m.slot = -1
                }
            }
            e as i32
        }
    }
}
fn set_hash(s: &mut Set, index: Opaque) -> Result<[u8; 64]> {
    if index.is_null() {
        return Err(E::Value);
    }
    let io = IO.get().ok_or(E::Io)?;
    discovery::hash_set(
        array_mut(s.mods, s.count, MOD_MAX)?,
        unsafe { (io.index_count)(index) },
        |i| {
            let entry = unsafe { (io.index_at)(index, i).as_ref() }.ok_or(E::Value)?;
            if entry.src.is_null() {
                return Err(E::Value);
            }
            Ok((
                entry.slot,
                discovery::IndexedFile {
                    path: unsafe { CStr::from_ptr(entry.src) },
                    size: entry.size,
                },
            ))
        },
        |m, path, size| {
            Buffer::read(128 << 20, |p, n| unsafe {
                (io.read)(m.root, path.as_ptr(), size, p, n)
            })
            .map_err(|e| {
                (
                    if e == vfs::Error::Nomem as i32 {
                        E::Memory
                    } else {
                        E::Io
                    },
                    verror(e).to_owned(),
                )
            })
        },
        |m, e, why| record_issue(m, 0, e, why, None, ptr::null_mut()),
    )
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_mod_set_hash(s: *mut Set, idx: Opaque, out: *mut u8) -> i32 {
    if out.is_null() {
        return E::Value as i32;
    }
    unsafe { out.write(0) }
    let Some(s) = (unsafe { s.as_mut() }) else {
        return E::Value as i32;
    };
    match set_hash(s, idx) {
        Ok(digest) => {
            unsafe {
                ptr::copy_nonoverlapping(digest.as_ptr(), out, digest.len());
                out.add(digest.len()).write(0);
            }
            0
        }
        Err(e) => e as i32,
    }
}

#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
core::arch::global_asm!(
    ".text",
    ".globl nx_mod_scale_native",
    ".hidden nx_mod_scale_native",
    ".type nx_mod_scale_native,@function",
    "nx_mod_scale_native:",
    ".cfi_startproc",
    "sub rsp, 56",
    ".cfi_adjust_cfa_offset 56",
    "mov qword ptr [rsp+32], rdi",
    "mov dword ptr [rsp+40], esi",
    "mov dword ptr [rsp+44], 10",
    "fild dword ptr [rsp+44]",
    "fstp tbyte ptr [rsp]",
    "fild dword ptr [rsp+40]",
    "fstp tbyte ptr [rsp+16]",
    "call powl@PLT",
    "fild qword ptr [rsp+32]",
    "fmulp st(1), st(0)",
    "fstp qword ptr [rsp+32]",
    "movsd xmm0, qword ptr [rsp+32]",
    "add rsp, 56",
    ".cfi_adjust_cfa_offset -56",
    "ret",
    ".cfi_endproc",
    ".size nx_mod_scale_native, .-nx_mod_scale_native",
);

#[cfg(all(target_arch = "x86", target_os = "windows", target_env = "gnu"))]
core::arch::global_asm!(
    ".text",
    ".globl _nx_mod_scale_native",
    "_nx_mod_scale_native:",
    "push ebp",
    "mov ebp, esp",
    "and esp, -16",
    "sub esp, 32",
    "mov dword ptr [esp+24], 10",
    "fild dword ptr [esp+24]",
    "fstp tbyte ptr [esp]",
    "fild dword ptr [ebp+16]",
    "fstp tbyte ptr [esp+12]",
    "call _powl",
    "fild qword ptr [ebp+8]",
    "fmulp st(1), st(0)",
    "fstp qword ptr [esp+24]",
    "fld qword ptr [esp+24]",
    "mov esp, ebp",
    "pop ebp",
    "ret",
);

#[cfg(any(
    all(target_arch = "x86_64", target_os = "linux"),
    all(target_arch = "x86", target_os = "windows", target_env = "gnu")
))]
pub(super) fn scale_decimal(mantissa: u64, scale: i32) -> Result<f64> {
    #[link(name = "m")]
    unsafe extern "C" {
        fn nx_mod_scale_native(mantissa: u64, scale: i32) -> f64;
    }
    Ok(unsafe { nx_mod_scale_native(mantissa, scale) })
}

#[cfg(not(any(
    all(target_arch = "x86_64", target_os = "linux"),
    all(target_arch = "x86", target_os = "windows", target_env = "gnu")
)))]
pub(super) fn scale_decimal(mantissa: u64, scale: i32) -> Result<f64> {
    format!("{mantissa}e{scale}").parse().map_err(|_| E::Value)
}

#[cfg(test)]
mod diagnostic_tests {
    use super::*;

    #[test]
    fn discovery_preserves_small_read_errors() {
        assert_eq!(small_file_error(vfs::Error::Nomem as i32), E::Memory);
        assert_eq!(small_file_error(vfs::Error::Size as i32), E::Limit);
        assert_eq!(small_file_error(vfs::Error::Io as i32), E::Io);
    }

    #[test]
    fn issue_text_is_bounded_printable_ascii() {
        let mut issue = Issue::default();
        nx_mod_issue_set(
            &mut issue,
            c"tést".as_ptr(),
            1,
            E::Value as i32,
            c"bad\nkey".as_ptr(),
            None,
            ptr::null_mut(),
        );
        assert_eq!(issue.text.text(), "t?st:1: error: bad?key");
    }
}
