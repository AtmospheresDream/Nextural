#![allow(unsafe_code)]

use super::NXP_ABI_VERSION;
use core::slice;

fn valid_span<T>(ptr: *const T, len: usize) -> bool {
    !ptr.is_null()
        && ptr.is_aligned()
        && len.checked_mul(size_of::<T>()).is_some_and(|bytes| {
            bytes <= isize::MAX as usize && ptr.addr().checked_add(bytes).is_some()
        })
}

pub(crate) unsafe fn array<'a, T>(ptr: *const T, len: usize) -> Option<&'a [T]> {
    if len == 0 {
        return Some(&[]);
    }
    if !valid_span(ptr, len) {
        return None;
    }
    Some(unsafe { slice::from_raw_parts(ptr, len) })
}

pub(crate) unsafe fn array_mut<'a, T>(ptr: *mut T, len: usize) -> Option<&'a mut [T]> {
    if len == 0 {
        return Some(&mut []);
    }
    if !valid_span(ptr, len) {
        return None;
    }
    Some(unsafe { slice::from_raw_parts_mut(ptr, len) })
}

pub(crate) unsafe fn bytes<'a>(ptr: *const u8, len: usize) -> Option<&'a [u8]> {
    unsafe { array(ptr, len) }
}

pub(crate) unsafe fn bytes_mut<'a>(ptr: *mut u8, len: usize) -> Option<&'a mut [u8]> {
    unsafe { array_mut(ptr, len) }
}

#[unsafe(no_mangle)]
pub extern "C" fn nxp_abi_version() -> u32 {
    NXP_ABI_VERSION
}

#[cfg(test)]
mod tests {
    use super::super::write_cstr;
    use super::*;

    #[test]
    fn write_cstr_truncates_and_terminates() {
        let mut buf = [0xffu8; 4];
        assert_eq!(write_cstr(&mut buf, b"abcdef"), 3);
        assert_eq!(&buf, b"abc\0");
        let mut empty: [u8; 0] = [];
        assert_eq!(write_cstr(&mut empty, b"x"), 0);
    }

    #[test]
    fn unrepresentable_spans_are_rejected() {
        let byte = 1u8;
        assert!(!valid_span(&byte, usize::MAX));
        assert!(!valid_span(usize::MAX as *const u8, 2));
        assert!(!valid_span(&1u32, usize::MAX / 4 + 1));
        assert!(!valid_span(core::ptr::without_provenance::<u32>(1), 1));
    }

    #[test]
    fn null_with_length_is_rejected() {
        assert!(unsafe { bytes(core::ptr::null(), 4) }.is_none());
        assert_eq!(unsafe { bytes(core::ptr::null(), 0) }, Some(&[][..]));
    }
}
