#[path = "ffi.rs"]
mod boundary;

pub use boundary::nxp_abi_version;
pub(crate) use boundary::{array, array_mut, bytes, bytes_mut};

pub const NXP_ABI_VERSION: u32 = 1;

pub(crate) fn write_cstr(dst: &mut [u8], src: &[u8]) -> usize {
    let Some(cap) = dst.len().checked_sub(1) else {
        return 0;
    };
    let n = src.len().min(cap);
    if let (Some(d), Some(s)) = (dst.get_mut(..n), src.get(..n)) {
        d.copy_from_slice(s);
    }
    if let Some(z) = dst.get_mut(n) {
        *z = 0;
    }
    n
}
