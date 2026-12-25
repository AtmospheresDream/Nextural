#![allow(unsafe_code)]

use super::{Error, FILE_SIZE_MAX, Result, binary, check, map, script, text, xml};
use core::ffi::{CStr, c_char, c_int, c_void};
use core::ptr;
use std::time::{Duration, Instant};

#[repr(C)]
pub struct Script {
    data: *mut u8,
    len: usize,
}

impl Script {
    const EMPTY: Self = Self {
        data: ptr::null_mut(),
        len: 0,
    };
}

type Log = Option<extern "C" fn(*mut c_void, u64, Error)>;

unsafe extern "C" {
    fn malloc(len: usize) -> *mut c_void;
    fn free(allocation: *mut c_void);
}

fn status(result: Result) -> Error {
    result.err().unwrap_or(Error::Ok)
}

fn input<'a>(data: *const c_void, len: usize, limit: usize) -> Result<&'a [u8]> {
    if data.is_null() && len != 0 {
        return Err(Error::Arg);
    }
    if len > limit {
        return Err(Error::Size);
    }
    unsafe { crate::ffi::bytes(data.cast(), len) }.ok_or(Error::Arg)
}

fn owner<'a>(mod_id: *const c_char) -> Result<&'a [u8]> {
    if mod_id.is_null() {
        return Err(Error::Arg);
    }
    for len in 0..=32 {
        if unsafe { mod_id.add(len).read() } == 0 {
            return unsafe { crate::ffi::bytes(mod_id.cast(), len) }.ok_or(Error::Arg);
        }
    }
    Err(Error::Arg)
}

fn filter(
    checked: script::Checked<'_>,
    meshes: Option<&mut [binary::Mesh<'_>]>,
    out: *mut Script,
    log: Log,
    ctx: *mut c_void,
) -> Result {
    let capacity = checked.capacity()?;
    let buffer = unsafe { malloc(capacity) }.cast::<u8>();
    if buffer.is_null() {
        return Err(Error::Nomem);
    }
    let mut dst = unsafe {
        core::slice::from_raw_parts_mut(buffer.cast::<core::mem::MaybeUninit<u8>>(), capacity)
    };
    let result = checked
        .emit(
            meshes,
            |value| {
                let part = dst.split_off_mut(..value.len()).ok_or(Error::Size)?;
                part.write_copy_of_slice(value);
                Ok(())
            },
            |line, reason| {
                if let Some(log) = log {
                    log(ctx, line, reason);
                }
            },
        )
        .and_then(|()| {
            capacity
                .checked_sub(dst.len())
                .and_then(|n| n.checked_sub(1))
                .ok_or(Error::Size)
        });
    match result {
        Ok(len) => {
            unsafe { out.write(Script { data: buffer, len }) };
            Ok(())
        }
        Err(e) => {
            unsafe { free(buffer.cast()) };
            Err(e)
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_content_check(
    path: *const c_char,
    path_len: usize,
    data: *const c_void,
    len: usize,
    mod_id: *const c_char,
    out: *mut Script,
    log: Log,
    ctx: *mut c_void,
) -> Error {
    if !out.is_null() {
        unsafe { out.write(Script::EMPTY) };
    }
    status(input(data, len, FILE_SIZE_MAX).and_then(|bytes| {
        if path_len > isize::MAX as usize {
            return Err(Error::Path);
        }
        let path = unsafe { crate::ffi::bytes(path.cast(), path_len) }.ok_or(Error::Path)?;
        check(path, bytes, |script, mover| {
            if out.is_null() {
                return Err(Error::Arg);
            }
            let checked = script::Checked::new(script, owner(mod_id)?, mover)?;
            filter(checked, None, out, log, ctx)
        })
    }))
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_content_time_left(us: u64) {
    if let Ok(mut until) = super::UNTIL.lock() {
        *until = Instant::now().checked_add(Duration::from_micros(us));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_content_filter(
    data: *const c_void,
    len: usize,
    mod_id: *const c_char,
    out: *mut Script,
    log: Log,
    ctx: *mut c_void,
) -> Error {
    if out.is_null() {
        return Error::Arg;
    }
    unsafe { out.write(Script::EMPTY) };
    status((|| {
        if data.is_null() && len != 0 {
            return Err(Error::Arg);
        }
        let id = owner(mod_id)?;
        if !crate::vfs::valid_mod_id(id) {
            return Err(Error::Arg);
        }
        let checked = script::Checked::new(input(data, len, script::SIZE_MAX)?, id, false)?;
        filter(checked, None, out, log, ctx)
    })())
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_content_mover(
    data: *const c_void,
    len: usize,
    meshes: *const c_void,
    meshes_len: usize,
    mod_id: *const c_char,
    out: *mut Script,
    log: Log,
    ctx: *mut c_void,
) -> Error {
    if out.is_null() {
        return Error::Arg;
    }
    unsafe { out.write(Script::EMPTY) };
    status((|| {
        let mut table = match input(meshes, meshes_len, FILE_SIZE_MAX)? {
            [] => Vec::new(),
            bytes => binary::meshes(bytes)?,
        };
        let data = input(data, len, script::SIZE_MAX)?;
        let checked = script::Checked::new(data, owner(mod_id)?, true)?;
        filter(checked, Some(&mut table), out, log, ctx)
    })())
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_content_zone(
    data: *mut c_void,
    len: usize,
    meshes: *const c_void,
    meshes_len: usize,
    log: Log,
    ctx: *mut c_void,
) -> Error {
    status((|| {
        let table = match input(meshes, meshes_len, FILE_SIZE_MAX)? {
            [] => Vec::new(),
            bytes => binary::meshes(bytes)?,
        };
        for (line, words, why) in map::unsafe_rows(input(data, len, FILE_SIZE_MAX)?, &table)? {
            for word in words {
                unsafe {
                    data.cast::<u8>()
                        .add(word.start)
                        .write_bytes(b'_', word.len())
                };
            }
            if let Some(log) = log {
                log(ctx, line, why);
            }
        }
        Ok(())
    })())
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_content_bones(
    skeleton: *const c_void,
    skeleton_len: usize,
    animation: *const c_void,
    animation_len: usize,
) -> Error {
    status((|| {
        binary::bones_fit(
            input(skeleton, skeleton_len, FILE_SIZE_MAX)?,
            input(animation, animation_len, FILE_SIZE_MAX)?,
        )
    })())
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_content_sound(data: *const c_void, len: usize) -> u64 {
    let decoded = input(data, len, FILE_SIZE_MAX).and_then(|sound| {
        binary::wav(sound).or_else(|e| match e {
            Error::Magic => binary::ogg(sound),
            _ => Err(e),
        })
    });
    decoded.unwrap_or(0).max(len as u64)
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_content_script_free(out: *mut Script) {
    if !out.is_null() {
        unsafe {
            let old = out.replace(Script::EMPTY);
            free(old.data.cast());
        }
    }
}

fn standalone(data: *const u8, len: u64, validate: fn(&[u8]) -> Result) -> Error {
    let Ok(len) = usize::try_from(len) else {
        return Error::Size;
    };
    status(input(data.cast(), len, FILE_SIZE_MAX).and_then(validate))
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_content_text(data: *const u8, len: u64) -> Error {
    standalone(data, len, text)
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_content_xml(data: *const u8, len: u64) -> Error {
    standalone(data, len, |xml| xml::check(xml, false))
}

pub(super) const REASONS: &[&CStr] = &[
    c"ok",
    c"invalid argument",
    c"invalid virtual path",
    c"file too large",
    c"the contents are of another kind than the ending says: save it again in that format",
    c"the file is damaged or cut short",
    c"the file has a header that the game does not read: save it again with common settings",
    c"dimensions or coordinates out of range",
    c"a sound needs 1 or 2 channels, 8000 to 192000 Hz and, as wav, whole numbers of 8, 16 or 24 bits",
    c"invalid or excessive count",
    c"unconfirmed format or command",
    c"embedded NUL",
    c"the text is not saved as UTF-8",
    c"malformed XML",
    c"forbidden XML declaration",
    c"XML depth limit",
    c"invalid script byte",
    c"too many script lines",
    c"script line too long",
    c"unclosed quote",
    c"malformed function block",
    c"out of memory",
    c"command not allowed",
    c"invalid command arguments",
    c"map not in the mod namespace",
    c"mesh, triangle range or slot not in the mover mesh file",
    c"16 bits per channel, which the game shows as white: save it with 8",
    c"a surface starts below triangle 0, ends too high or shares triangles with another one",
    c"over 512 vis boxes, or sandbox boxes that cover more than 16384 x 16384 units",
    c"a name leads out of its folder with '..'",
    c"the animation moves more bones than the skeleton has",
    c"zonedebris boxes whose values are not plain numbers of together at most 1000",
    c"the time for the check is used up",
];

#[unsafe(no_mangle)]
pub extern "C" fn nx_content_strerror(code: c_int) -> *const c_char {
    REASONS
        .get(code as usize)
        .copied()
        .unwrap_or(c"unknown content error")
        .as_ptr()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argument_and_output_contracts() {
        let null = ptr::null();
        let ctx = ptr::null_mut();
        let mut out = Script {
            data: ptr::dangling_mut(),
            len: 99,
        };
        assert_eq!(
            nx_content_check(
                c"a.txt".as_ptr(),
                5,
                null,
                1,
                null.cast(),
                &mut out,
                None,
                ctx
            ),
            Error::Arg
        );
        assert!(out.data.is_null() && out.len == 0);
        assert_eq!(
            nx_content_check(
                c"a.script".as_ptr(),
                8,
                null,
                0,
                c"demo".as_ptr(),
                ptr::null_mut(),
                None,
                ctx
            ),
            Error::Arg
        );
        assert_eq!(
            nx_content_check(null.cast(), 1, null, 0, null.cast(), &mut out, None, ctx),
            Error::Path
        );
        assert_eq!(
            nx_content_filter(null, 0, c"_bad".as_ptr(), &mut out, None, ctx),
            Error::Arg
        );
        assert_eq!(
            nx_content_filter(null, 0, null.cast(), &mut out, None, ctx),
            Error::Arg
        );
        assert_eq!(
            nx_content_filter(null, 0, c"demo".as_ptr(), &mut out, None, ctx),
            Error::Ok
        );
        assert!(!out.data.is_null() && out.len == 0);
        assert_eq!(unsafe { out.data.read() }, 0);
        nx_content_script_free(&mut out);
        assert!(out.data.is_null() && out.len == 0);
        nx_content_script_free(&mut out);
        nx_content_script_free(ptr::null_mut());
        assert_eq!(nx_content_text(null.cast(), 0), Error::Ok);
        assert_eq!(nx_content_xml(null.cast(), 0), Error::Xml);
        for (code, expected) in (0..).zip(REASONS) {
            assert_eq!(
                unsafe { CStr::from_ptr(nx_content_strerror(code)) },
                *expected
            );
        }
        for code in [-1, 33, c_int::MAX, c_int::MIN] {
            assert_eq!(
                unsafe { CStr::from_ptr(nx_content_strerror(code)) },
                c"unknown content error"
            );
        }
    }
}
