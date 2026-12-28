#![allow(unsafe_code)]

use super::{Act, Beat, End, Entry, Head, Hit, Meet, Put, Touch, read};
use crate::ffi::{array_mut, bytes, bytes_mut};

unsafe fn put<T: Entry>(room: *mut u8, cap: usize, used: usize, entry: *const T) -> usize {
    if entry.is_null() || !entry.is_aligned() {
        return 0;
    }
    let (Some(room), entry) = (unsafe { bytes_mut(room, cap) }, unsafe { entry.read() }) else {
        return 0;
    };
    let mut p = Put::new(room, used);
    entry.put(&mut p);
    p.used().unwrap_or(0)
}

unsafe fn take<T: Entry>(
    data: *const u8,
    len: usize,
    head: *mut Head,
    out: *mut T,
    cap: usize,
) -> i32 {
    if head.is_null() || !head.is_aligned() {
        return -1;
    }
    let (Some(data), Some(out)) = (unsafe { bytes(data, len) }, unsafe { array_mut(out, cap) })
    else {
        return -1;
    };
    let Some((found, n)) = read(data, out) else {
        return -1;
    };
    unsafe { head.write(found) };
    i32::try_from(n).unwrap_or(-1)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn nxc_put_head(room: *mut u8, cap: usize, head: *const Head) -> usize {
    unsafe { put(room, cap, 0, head) }
}

macro_rules! entry {
    ($t:ty, $put:ident, $take:ident) => {
        #[unsafe(no_mangle)]
        unsafe extern "C" fn $put(
            room: *mut u8,
            cap: usize,
            used: usize,
            entry: *const $t,
        ) -> usize {
            unsafe { put(room, cap, used, entry) }
        }

        #[unsafe(no_mangle)]
        unsafe extern "C" fn $take(
            data: *const u8,
            len: usize,
            head: *mut Head,
            out: *mut $t,
            cap: usize,
        ) -> i32 {
            unsafe { take(data, len, head, out, cap) }
        }
    };
}

entry!(Beat, nxc_put_beat, nxc_take_beats);
entry!(Meet, nxc_put_meet, nxc_take_meets);
entry!(End, nxc_put_end, nxc_take_ends);
entry!(Hit, nxc_put_hit, nxc_take_hits);
entry!(Touch, nxc_put_touch, nxc_take_touches);
entry!(Act, nxc_put_act, nxc_take_acts);

#[unsafe(no_mangle)]
extern "C" fn nxc_sizes(which: usize) -> usize {
    [
        size_of::<Head>(),
        size_of::<Beat>(),
        size_of::<Meet>(),
        size_of::<End>(),
        size_of::<Hit>(),
        size_of::<Touch>(),
        size_of::<Act>(),
    ]
    .get(which)
    .copied()
    .unwrap_or(0)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn nxc_map(
    data: *const u8,
    len: usize,
    page: *mut super::world::Page,
    out: *mut super::world::Change,
    cap: usize,
) -> i32 {
    if page.is_null() || !page.is_aligned() {
        return -1;
    }
    let (Some(data), Some(out)) = (unsafe { bytes(data, len) }, unsafe { array_mut(out, cap) })
    else {
        return -1;
    };
    super::world::decode(data, unsafe { &mut *page }, out).unwrap_or(-1)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn nxc_use(data: *const u8, len: usize, round: u32, load: u32, host: i32) -> i32 {
    let Some(data) = (unsafe { bytes(data, len) }) else {
        return 0;
    };
    let mut r = super::Take::new(data);
    i32::from(
        r.u32() == Some(round)
            && r.u32() == Some(load)
            && r.u16().is_some_and(|id| id < 4095)
            && r.u8()
                .is_some_and(|op| matches!(op, 1..=3) || (host == 0 && matches!(op, 129..=131)))
            && r.u16().is_some()
            && r.done(),
    )
}
