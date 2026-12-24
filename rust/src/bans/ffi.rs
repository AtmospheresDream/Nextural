#![allow(unsafe_code)]

use super::{Ban, FILE_MAX, Line, next_line};
use crate::ffi::bytes;

#[unsafe(no_mangle)]
extern "C" fn nxn_ban_line(ptr: *const u8, len: usize, used: *mut usize, out: *mut Ban) -> i32 {
    if len > FILE_MAX || used.is_null() || out.is_null() {
        return -1;
    }
    let Some((n, line)) = (unsafe { bytes(ptr, len) }).and_then(next_line) else {
        return -1;
    };
    unsafe { used.write(n) };
    match line {
        Line::Keep => 0,
        Line::Malformed => -1,
        Line::Ban(ban) => {
            unsafe { out.write(ban) };
            1
        }
    }
}
