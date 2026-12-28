#![allow(unsafe_code)]

use super::*;
use core::ffi::{c_char, c_int, c_void};
use core::ptr;

unsafe extern "C" {
    fn fwrite(data: *const c_void, size: usize, count: usize, file: *mut c_void) -> usize;
    fn ferror(file: *mut c_void) -> c_int;
}

fn emit(file: *mut c_void, text: &str) -> bool {
    unsafe { fwrite(text.as_ptr().cast(), 1, text.len(), file) == text.len() }
}
fn string<'a>(p: *const c_char) -> Option<&'a str> {
    if p.is_null() {
        return None;
    }
    unsafe { CStr::from_ptr(p) }.to_str().ok()
}
fn array<'a, T>(p: *const T, n: usize, max: usize) -> Option<&'a [T]> {
    if n > max {
        return None;
    }
    unsafe { crate::ffi::array(p, n) }
}
#[repr(C)]
pub struct RawRow {
    section: *const c_char,
    key: *const c_char,
    kind: c_int,
    min: f64,
    max: f64,
    vanilla: Value,
    hook: u32,
}
fn rows<'a>(raw: *const RawRow, n: usize) -> Option<Vec<Row<'a>>> {
    array(raw, n, ROWS_MAX)?
        .iter()
        .map(|r| {
            Some(Row {
                section: string(r.section)?,
                key: string(r.key)?,
                kind: Kind::from_raw(r.kind)?,
                min: r.min,
                max: r.max,
                vanilla: r.vanilla,
                hook: r.hook,
            })
        })
        .collect()
}
#[repr(C)]
pub struct File {
    bytes: *const u8,
    len: usize,
}
#[repr(C)]
pub struct RawMod {
    id: *const c_char,
    campaign: c_int,
    files: *const File,
    count: usize,
}
fn read_mods<'a>(
    raw_mods: &'a [RawMod],
    active: Option<&str>,
    empty: bool,
) -> Option<Vec<Mod<'a>>> {
    let mut mods = Vec::with_capacity(raw_mods.len());
    for m in raw_mods {
        let id = string(m.id)?;
        let files = if empty || (m.campaign != 0 && active != Some(id)) {
            None
        } else {
            array(m.files, m.count, FILES_MAX).map(|files| {
                files
                    .iter()
                    .map(|f| {
                        if f.len > FILE_MAX {
                            None
                        } else {
                            unsafe { crate::ffi::bytes(f.bytes, f.len) }
                        }
                    })
                    .collect()
            })
        };
        mods.push(Mod {
            id,
            campaign: m.campaign != 0,
            files,
        });
    }
    Some(mods)
}
type Read = extern "C" fn(*mut c_void, u32, c_int, *mut Value) -> c_int;
type Write = extern "C" fn(*mut c_void, u32, c_int, *const Value) -> c_int;
type Warn = extern "C" fn(*mut c_void, *const c_char, usize, usize, *const c_char);
type Item = extern "C" fn(*mut c_void, *const c_char) -> c_int;
fn warning(
    raw_mods: &[RawMod],
    warn: Option<Warn>,
    ctx: *mut c_void,
) -> impl FnMut(Option<usize>, usize, usize, &CStr) + '_ {
    move |i: Option<usize>, file: usize, line: usize, msg: &CStr| {
        if let Some(cb) = warn {
            let id = i
                .and_then(|i| raw_mods.get(i))
                .map_or(ptr::null(), |m| m.id);
            cb(ctx, id, file, line, msg.as_ptr());
        }
    }
}
#[repr(C)]
pub struct Hooks {
    ctx: *mut c_void,
    read: Option<Read>,
    write: Option<Write>,
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_gd_schema_write(file: *mut c_void, raw: *const RawRow, n: usize) -> c_int {
    if file.is_null() {
        return 0;
    }
    let Some(rows) = rows(raw, n) else {
        return 0;
    };
    (write_schema(
        &rows,
        |n| Some(n.to_string()),
        |line| emit(file, line).then_some(()),
    )
    .is_some()
        && unsafe { ferror(file) } == 0)
        .into()
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_gd_capture(raw: *mut RawRow, n: usize, h: *const Hooks) -> c_int {
    (|| {
        let h = unsafe { h.as_ref() }?;
        let read = h.read?;
        let mut rows = rows(raw, n)?;
        capture(
            &mut rows,
            |r| {
                let mut value = Value::default();
                (read(h.ctx, r.hook, r.kind as c_int, &mut value) != 0).then_some(value)
            },
            |i, v| unsafe { ptr::addr_of_mut!((*raw.add(i)).vanilla).write(v) },
        )
    })()
    .is_some()
    .into()
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_gd_resolve(
    raw: *const RawRow,
    n: usize,
    mods: *const RawMod,
    nm: usize,
    owner: *const c_char,
    item: Option<Item>,
    warn: Option<Warn>,
    ctx: *mut c_void,
    log: *mut c_void,
    plan: *mut Entry,
) -> c_int {
    (|| {
        if n != 0 && plan.is_null() {
            return None;
        }
        let rows = rows(raw, n)?;
        let raw_mods = array(mods, nm, MODS_MAX)?;
        let active = string(owner);
        let mods = read_mods(raw_mods, active, n == 0)?;
        let mut item = |name: &str| {
            item.is_some_and(|cb| CString::new(name).is_ok_and(|s| cb(ctx, s.as_ptr()) != 0))
        };
        let mut warn = warning(raw_mods, warn, ctx);
        let mut write = |line: &str| emit(log, line);
        let log = if log.is_null() {
            None
        } else {
            Some(&mut write as &mut dyn FnMut(&str) -> bool)
        };
        let result = resolve(&rows, &mods, active, &mut item, &mut warn, log)?;
        if n != 0 {
            unsafe { ptr::copy_nonoverlapping(result.as_ptr(), plan, n) };
        }
        Some(())
    })()
    .is_some()
    .into()
}
#[unsafe(no_mangle)]
pub extern "C" fn nx_gd_apply(
    raw: *const RawRow,
    n: usize,
    plan: *const Entry,
    ever: *mut u8,
    tainted: c_int,
    h: *const Hooks,
) -> c_int {
    if tainted == 0 {
        return 1;
    }
    (|| {
        let h = unsafe { h.as_ref() }?;
        let write = h.write?;
        let rows = rows(raw, n)?;
        apply(
            &rows,
            array(plan, n, ROWS_MAX)?,
            unsafe { crate::ffi::bytes_mut(ever, n) }?,
            |r, v| (write(h.ctx, r.hook, r.kind as c_int, v) != 0).then_some(()),
        )
    })()
    .is_some()
    .into()
}

#[repr(C)]
pub struct Binding {
    storage: *const c_char,
    class: *const c_char,
    preset: c_int,
    field: usize,
    places: usize,
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_gd_v1_key(i: u32, raw: *mut RawRow, binding: *mut Binding) -> c_int {
    let Some(key) = v1::key(i as usize) else {
        return 0;
    };
    let (Some(row), Some(binding)) = (unsafe { raw.as_mut() }, unsafe { binding.as_mut() }) else {
        return 0;
    };
    *row = RawRow {
        section: key.section.as_ptr(),
        key: key.name.as_ptr(),
        kind: key.kind as c_int,
        min: key.min,
        max: key.max,
        vanilla: Value {
            number: key.default,
            ..Value::default()
        },
        hook: i,
    };
    *binding = Binding {
        storage: key.storage.map_or(ptr::null(), CStr::as_ptr),
        places: key.places,
        class: key.class.map_or(ptr::null(), CStr::as_ptr),
        preset: key.preset,
        field: key.field,
    };
    1
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_gd_compile(
    raw: *const RawRow,
    n: usize,
    mods: *const RawMod,
    nm: usize,
    owner: *const c_char,
    warn: Option<Warn>,
    ctx: *mut c_void,
) -> *mut Program {
    (|| {
        let rows = rows(raw, n)?;
        let raw_mods = array(mods, nm, MODS_MAX)?;
        let active = string(owner);
        let mods = read_mods(raw_mods, active, n == 0)?;
        compile(&rows, &mods, active, &mut warning(raw_mods, warn, ctx))
    })()
    .map_or(ptr::null_mut(), |p| Box::into_raw(Box::new(p)))
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_gd_configured_by_mod(
    raw: *const RawRow,
    n: usize,
    mods: *const RawMod,
    nm: usize,
    out: *mut c_int,
) -> c_int {
    (|| {
        let rows = rows(raw, n)?;
        check_scalar_rows(&rows)?;
        let mods = read_mods(array(mods, nm, MODS_MAX)?, None, n == 0)?;
        let flags = unsafe { crate::ffi::array_mut(out, n.checked_mul(nm)?) }?;
        flags.fill(0);
        parse_files(
            &rows,
            &mods,
            None,
            &mut |_, _, _, _| {},
            &mut |row, slot, _, mult, text| {
                ScalarOp::parse(rows.get(row).ok_or(LINE)?.kind, mult, text)?;
                let at = row
                    .checked_mul(nm)
                    .and_then(|i| i.checked_add(slot))
                    .ok_or(LINE)?;
                *flags.get_mut(at).ok_or(LINE)? = 1;
                Ok(())
            },
        )
    })()
    .is_some()
    .into()
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_gd_program_free(program: *mut Program) {
    if !program.is_null() {
        drop(unsafe { Box::from_raw(program) });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_gd_configured(program: *const Program, i: usize) -> c_int {
    unsafe { program.as_ref() }
        .and_then(|p| p.0.get(i))
        .is_some_and(|p| !p.ops.is_empty())
        .into()
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_gd_origin(
    program: *const Program,
    i: usize,
    file: *mut usize,
    line: *mut usize,
) -> usize {
    let (Some(plan), Some(file), Some(line)) = (
        unsafe { program.as_ref() }.and_then(|p| p.0.get(i)),
        unsafe { file.as_mut() },
        unsafe { line.as_mut() },
    ) else {
        return 0;
    };
    let (owner, at) = plan.last;
    (*file, *line) = at;
    owner
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_gd_evaluate(
    program: *const Program,
    i: usize,
    baseline: f64,
    out: *mut f64,
) -> c_int {
    let (Some(plan), Some(out)) = (
        unsafe { program.as_ref() }.and_then(|p| p.0.get(i)),
        unsafe { out.as_mut() },
    ) else {
        return 0;
    };
    let Some((value, clamped, overflow)) = plan.evaluate(baseline) else {
        return if !plan.ops.is_empty() && baseline.is_finite() {
            4
        } else {
            0
        };
    };
    *out = value;
    1 | (c_int::from(clamped) << 1) | (c_int::from(overflow) << 2)
}
