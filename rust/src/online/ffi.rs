#![allow(unsafe_code)]

use super::{MESSAGE_MAX, public, shared, sign, signed};
use crate::ffi::{array, array_mut, bytes};

#[unsafe(no_mangle)]
extern "C" fn nxo_signed(
    message: *const u8,
    len: usize,
    signature: *const [u8; 64],
    keys: *const [u8; 32],
    count: usize,
) -> i32 {
    if len > MESSAGE_MAX || count > 2 {
        return 0;
    }
    let (Some(message), Some([signature]), Some(keys)) =
        (unsafe { (bytes(message, len), array(signature, 1), array(keys, count)) })
    else {
        return 0;
    };
    i32::from(signed(message, signature, keys))
}

fn give<const N: usize>(out: *mut [u8; N], value: Option<[u8; N]>) -> i32 {
    match (unsafe { array_mut(out, 1) }, value) {
        (Some([out]), Some(value)) => {
            *out = value;
            1
        }
        _ => 0,
    }
}

#[unsafe(no_mangle)]
extern "C" fn nxo_public(seed: *const [u8; 32], out: *mut [u8; 32]) -> i32 {
    let Some([seed]) = (unsafe { array(seed, 1) }) else {
        return 0;
    };
    give(out, public(seed))
}

#[unsafe(no_mangle)]
extern "C" fn nxo_sign(
    seed: *const [u8; 32],
    message: *const u8,
    len: usize,
    out: *mut [u8; 64],
) -> i32 {
    if len > MESSAGE_MAX {
        return 0;
    }
    let (Some([seed]), Some(message)) = (unsafe { (array(seed, 1), bytes(message, len)) }) else {
        return 0;
    };
    give(out, sign(seed, message))
}

#[unsafe(no_mangle)]
extern "C" fn nxo_shared(seed: *const [u8; 32], other: *const [u8; 32], out: *mut [u8; 32]) -> i32 {
    let (Some([seed]), Some([other])) = (unsafe { (array(seed, 1), array(other, 1)) }) else {
        return 0;
    };
    give(out, shared(seed, other))
}
