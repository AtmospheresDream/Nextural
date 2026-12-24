#![allow(unsafe_code)]

use super::*;
use core::ffi::{c_char, c_int, c_uint, c_void};
use core::ptr;

#[repr(C)]
pub struct MapDir {
    dir: *const c_char,
    name: *const c_char,
}

type LogFn = extern "C" fn(*mut c_void, c_int, *const c_char, c_int);

#[unsafe(no_mangle)]
pub extern "C" fn nx_vfs_trace_first(path: *const c_char, len: usize, hook: u8) -> c_int {
    c_int::from(
        matches!(hook, 1 | 2 | 4) && input_bytes(path, len).is_some_and(|p| trace::first(p, hook)),
    )
}

fn input_bytes<'a>(p: *const c_char, len: usize) -> Option<&'a [u8]> {
    if len > isize::MAX as usize {
        return None;
    }
    unsafe { crate::ffi::bytes(p.cast(), len) }
}

fn cstr_bytes<'a>(p: *const c_char) -> Option<&'a [u8]> {
    if p.is_null() {
        return None;
    }
    Some(unsafe { CStr::from_ptr(p) }.to_bytes())
}

fn write_path(out: *mut c_char, path: &Path) {
    let bytes = path.as_bytes();
    unsafe {
        ptr::copy_nonoverlapping(bytes.as_ptr(), out.cast(), bytes.len());
        out.add(bytes.len()).write(0);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_vfs_strerror(err: c_int) -> *const c_char {
    error_text(err).as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_vfs_ext_allowed(ext: *const c_char, len: usize) -> c_int {
    if !(1..8).contains(&len) {
        return 0;
    }
    c_int::from(input_bytes(ext, len).is_some_and(ext_allowed))
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_vfs_valid_mod_id(name: *const c_char, len: usize) -> c_int {
    if !(2..=MOD_ID_MAX).contains(&len) {
        return 0;
    }
    c_int::from(input_bytes(name, len).is_some_and(valid_mod_id))
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_vfs_valid_local_name(name: *const c_char, len: usize) -> c_int {
    if !(1..=LOCAL_NAME_MAX).contains(&len) {
        return 0;
    }
    c_int::from(input_bytes(name, len).is_some_and(valid_local_name))
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_vfs_path_normalize(
    input: *const c_char,
    len: usize,
    flags: c_uint,
    out: *mut c_char,
) -> Error {
    if out.is_null() {
        return Error::Arg;
    }
    let result = if input.is_null() {
        Err(Error::Empty)
    } else {
        input_bytes(input, len)
            .ok_or(Error::Arg)
            .and_then(|p| normalize(p, flags))
    };
    match result {
        Ok(path) => {
            write_path(out, &path);
            Error::Ok
        }
        Err(err) => {
            unsafe { out.write(0) };
            err
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_vfs_map_path(
    mod_id: *const c_char,
    dirs: *const MapDir,
    ndirs: usize,
    path: *const c_char,
    out: *mut c_char,
    loader_only: *mut c_int,
) -> Error {
    if out.is_null() || loader_only.is_null() {
        return Error::Arg;
    }
    let result = (|| {
        if mod_id.is_null() || path.is_null() || (ndirs != 0 && dirs.is_null()) {
            return Err(Error::Arg);
        }
        let Some(id) = cstr_bytes(mod_id) else {
            return Err(Error::Arg);
        };
        if !valid_mod_id(id) {
            return Err(Error::Name);
        }
        let Some(path) = cstr_bytes(path) else {
            return Err(Error::Arg);
        };
        let dirs = unsafe { crate::ffi::array(dirs, ndirs) }.ok_or(Error::Arg)?;
        let dirs = dirs.iter().map(|dir| {
            if dir.dir.is_null() || dir.name.is_null() {
                return None;
            }
            let name = cstr_bytes(dir.name)?;
            if !map_name_ok(name) {
                return None;
            }
            Some((cstr_bytes(dir.dir)?, name))
        });
        map_path(id, dirs, path)
    })();
    match result {
        Ok((path, loader)) => {
            write_path(out, &path);
            unsafe { loader_only.write(c_int::from(loader)) };
            Error::Ok
        }
        Err(err) => {
            unsafe {
                out.write(0);
                loader_only.write(0);
            }
            err
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_vfs__report(
    log: Option<LogFn>,
    ctx: *mut c_void,
    slot: c_int,
    path: *const c_char,
    len: usize,
    err: c_int,
) {
    let Some(log) = log else {
        return;
    };
    let Some(path) = input_bytes(path, len.min(PATH_MAX)) else {
        return;
    };
    if err == Error::Ext as c_int && editor_only(path) {
        return;
    }
    let text = report_text(path, len > PATH_MAX);
    log(ctx, slot, text.as_ptr().cast(), err);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn null_and_output_contracts() {
        let mut out = [0xffu8; PATH_MAX + 1];
        let output = out.as_mut_ptr().cast();
        assert_eq!(
            nx_vfs_path_normalize(ptr::null(), 3, FILE, output),
            Error::Empty
        );
        assert_eq!(out.first(), Some(&0));
        assert_eq!(
            nx_vfs_path_normalize(c"x.png".as_ptr(), 5, FILE, ptr::null_mut()),
            Error::Arg
        );
        assert_eq!(nx_vfs_ext_allowed(ptr::null(), 3), 0);
        assert_eq!(nx_vfs_valid_mod_id(ptr::null(), 2), 0);
        assert_eq!(nx_vfs_valid_local_name(ptr::null(), 2), 0);
        assert_eq!(
            nx_vfs_path_normalize(c"A.PNG".as_ptr(), 5, FILE, output),
            Error::Ok
        );
        assert_eq!(out.get(..6), Some(b"a.png\0".as_slice()));
        assert_eq!(
            nx_vfs_path_normalize(c"x.exe".as_ptr(), 5, FILE, output),
            Error::Ext
        );
        assert_eq!(out.first(), Some(&0));
        let mut loader = -1;
        assert_eq!(
            nx_vfs_map_path(
                c"ember".as_ptr(),
                ptr::null(),
                1,
                c"scripts/x.luau".as_ptr(),
                output,
                &mut loader
            ),
            Error::Arg
        );
        assert_eq!(loader, 0);
        assert_eq!(out.first(), Some(&0));
        assert_eq!(
            nx_vfs_map_path(
                c"ember".as_ptr(),
                ptr::null(),
                0,
                c"scripts/x.luau".as_ptr(),
                output,
                &mut loader
            ),
            Error::Ok
        );
        assert_eq!(loader, 1);
        assert_eq!(out.get(..15), Some(b"scripts/x.luau\0".as_slice()));
        let dirs = [MapDir {
            dir: c"levels".as_ptr(),
            name: ptr::null(),
        }];
        assert_eq!(
            nx_vfs_map_path(
                c"ember".as_ptr(),
                dirs.as_ptr(),
                dirs.len(),
                c"levels/x.png".as_ptr(),
                output,
                &mut loader
            ),
            Error::Name
        );
        assert_eq!(loader, 0);
        assert_eq!(out.first(), Some(&0));
    }

    #[test]
    fn in_place_paths() {
        let mut path = [0u8; PATH_MAX + 1];
        crate::ffi::write_cstr(&mut path, b"Assets/Data/A.PNG");
        let p = path.as_mut_ptr().cast();
        assert_eq!(nx_vfs_path_normalize(p, 17, FILE, p), Error::Ok);
        let mut loader = 0;
        assert_eq!(
            nx_vfs_map_path(c"aa".as_ptr(), ptr::null(), 0, p, p, &mut loader),
            Error::Ok
        );
        assert_eq!(CStr::from_bytes_until_nul(&path), Ok(c"data/a.png"));
    }

    #[test]
    fn error_strings() {
        for (code, (error, expected)) in ERROR_TEXT.iter().enumerate() {
            assert_eq!(usize::try_from(*error as c_int), Ok(code));
            assert_eq!(
                unsafe { CStr::from_ptr(nx_vfs_strerror(*error as c_int)) },
                *expected
            );
        }
        for code in [-1, 31, c_int::MAX, c_int::MIN] {
            assert_eq!(
                unsafe { CStr::from_ptr(nx_vfs_strerror(code)) },
                c"unknown error"
            );
        }
    }
}
