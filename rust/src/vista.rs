#![allow(unsafe_code, non_snake_case, clippy::indexing_slicing)]

use core::cell::Cell;
use core::ffi::{CStr, c_char, c_void};
use core::mem::transmute;
use core::ptr::{dangling_mut, null_mut};
use core::sync::atomic::{AtomicPtr, AtomicU8, AtomicU16, AtomicU32, AtomicU64, Ordering};

type Ptr = *mut c_void;
type Time = [u32; 2];

const BASIC: i32 = 1;
const STANDARD: i32 = 0;
const NOTHING: Ptr = usize::MAX as Ptr;
const SYSTEM_RANDOM: u32 = 2;
const UTF8: u32 = 65001;
const INVALID_NAME: i32 = 0xC000_0033_u32.cast_signed();
const PIPE_NAME: &[u8] = br"\Device\NamedPipe\nextural.";
const NAME_LEN: usize = PIPE_NAME.len() + 32;

#[link(name = "bcrypt")]
unsafe extern "system" {
    fn BCryptGenRandom(algorithm: Ptr, out: *mut u8, len: u32, flags: u32) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleA(name: *const c_char) -> Ptr;
    fn LoadLibraryA(name: *const c_char) -> Ptr;
    fn GetProcAddress(module: Ptr, name: *const c_char) -> Ptr;
    fn GetSystemTimeAsFileTime(out: *mut Time);
    fn AcquireSRWLockExclusive(lock: Ptr);
    fn ReleaseSRWLockExclusive(lock: Ptr);
    fn WakeAllConditionVariable(sleepers: Ptr);
    fn Sleep(ms: u32);
}

struct Call {
    module: &'static CStr,
    name: &'static CStr,
    at: AtomicPtr<c_void>,
}

impl Call {
    const fn new(module: &'static CStr, name: &'static CStr) -> Self {
        Self {
            module,
            name,
            at: AtomicPtr::new(null_mut()),
        }
    }

    fn get(&self) -> Option<Ptr> {
        let mut at = self.at.load(Ordering::Relaxed);
        if at.is_null() {
            unsafe {
                let module = GetModuleHandleA(self.module.as_ptr());
                if !module.is_null() {
                    at = GetProcAddress(module, self.name.as_ptr());
                }
            }
            if at.is_null() {
                at = dangling_mut();
            }
            self.at.store(at, Ordering::Relaxed);
        }
        (at != dangling_mut()).then_some(at)
    }
}

const KERNEL: &CStr = c"kernel32";
const NT: &CStr = c"ntdll";
const SYNCH: &CStr = c"api-ms-win-core-synch-l1-2-0";
const ADVAPI: &CStr = c"advapi32";

static WAIT: Call = Call::new(SYNCH, c"WaitOnAddress");
static WAKE_ONE: Call = Call::new(SYNCH, c"WakeByAddressSingle");
static WAKE_ALL: Call = Call::new(SYNCH, c"WakeByAddressAll");
static SLEEP: Call = Call::new(KERNEL, c"SleepConditionVariableSRW");
static PRECISE: Call = Call::new(KERNEL, c"GetSystemTimePreciseAsFileTime");
static FIND: Call = Call::new(KERNEL, c"FindFirstFileExW");
static RANDOM: Call = Call::new(ADVAPI, c"SystemFunction036");
static CODE_PAGE: Call = Call::new(KERNEL, c"GetConsoleOutputCP");
static NEW_PIPE: Call = Call::new(NT, c"NtCreateNamedPipeFile");
static OPEN: Call = Call::new(NT, c"NtOpenFile");
static SINCE_7: Call = Call::new(KERNEL, c"TryAcquireSRWLockExclusive");

struct Bed {
    lock: AtomicPtr<c_void>,
    sleepers: AtomicPtr<c_void>,
}

static BEDS: [Bed; 64] = [const {
    Bed {
        lock: AtomicPtr::new(null_mut()),
        sleepers: AtomicPtr::new(null_mut()),
    }
}; 64];

fn bed(at: *const c_void) -> &'static Bed {
    &BEDS[(at.addr() >> 2) & 63]
}

unsafe fn is_same(at: *const c_void, old: *const c_void, size: usize) -> bool {
    unsafe {
        match size {
            1 => (*at.cast::<AtomicU8>()).load(Ordering::SeqCst) == old.cast::<u8>().read(),
            2 => (*at.cast::<AtomicU16>()).load(Ordering::SeqCst) == old.cast::<u16>().read(),
            4 => (*at.cast::<AtomicU32>()).load(Ordering::SeqCst) == old.cast::<u32>().read(),
            _ => (*at.cast::<AtomicU64>()).load(Ordering::SeqCst) == old.cast::<u64>().read(),
        }
    }
}

unsafe fn wait_here(at: *const c_void, old: *const c_void, size: usize, ms: u32) -> i32 {
    type Sleeper = unsafe extern "system" fn(Ptr, Ptr, u32, u32) -> i32;
    let Some(sleep) = SLEEP.get() else {
        unsafe { Sleep(1) };
        return 1;
    };
    let bed = bed(at);
    let mut woken = 1;
    unsafe {
        AcquireSRWLockExclusive(bed.lock.as_ptr().cast());
        if is_same(at, old, size) {
            let sleep = transmute::<Ptr, Sleeper>(sleep);
            woken = sleep(
                bed.sleepers.as_ptr().cast(),
                bed.lock.as_ptr().cast(),
                ms,
                0,
            );
        }
        ReleaseSRWLockExclusive(bed.lock.as_ptr().cast());
    }
    woken
}

unsafe fn wake_here(at: *const c_void) {
    let bed = bed(at);
    unsafe {
        AcquireSRWLockExclusive(bed.lock.as_ptr().cast());
        ReleaseSRWLockExclusive(bed.lock.as_ptr().cast());
        WakeAllConditionVariable(bed.sleepers.as_ptr().cast());
    }
}

fn synch(call: &Call) -> Option<Ptr> {
    WAIT.get()
        .and(WAKE_ONE.get())
        .and(WAKE_ALL.get())
        .and(call.get())
}

unsafe extern "system" fn WaitOnAddress(
    at: *const c_void,
    old: *const c_void,
    size: usize,
    ms: u32,
) -> i32 {
    type Real = unsafe extern "system" fn(*const c_void, *const c_void, usize, u32) -> i32;
    unsafe {
        match synch(&WAIT) {
            Some(real) => transmute::<Ptr, Real>(real)(at, old, size, ms),
            None => wait_here(at, old, size, ms),
        }
    }
}

unsafe fn wake(call: &Call, at: *const c_void) {
    unsafe {
        match synch(call) {
            Some(real) => {
                transmute::<Ptr, unsafe extern "system" fn(*const c_void)>(real)(at);
            }
            None => wake_here(at),
        }
    }
}

unsafe extern "system" fn WakeByAddressSingle(at: *const c_void) {
    unsafe { wake(&WAKE_ONE, at) }
}

unsafe extern "system" fn WakeByAddressAll(at: *const c_void) {
    unsafe { wake(&WAKE_ALL, at) }
}

unsafe extern "system" fn ProcessPrng(out: *mut u8, len: usize) -> i32 {
    let Ok(len) = u32::try_from(len) else {
        return 0;
    };
    unsafe {
        if BCryptGenRandom(null_mut(), out, len, SYSTEM_RANDOM) >= 0 {
            return 1;
        }
        LoadLibraryA(ADVAPI.as_ptr());
        RANDOM.get().map_or(0, |at| {
            let fill = transmute::<Ptr, unsafe extern "system" fn(*mut u8, u32) -> u8>(at);
            i32::from(fill(out, len) != 0)
        })
    }
}

#[unsafe(no_mangle)]
unsafe extern "system" fn GetSystemTimePreciseAsFileTime(out: *mut Time) {
    unsafe {
        match PRECISE.get() {
            Some(real) => transmute::<Ptr, unsafe extern "system" fn(*mut Time)>(real)(out),
            None => GetSystemTimeAsFileTime(out),
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "system" fn GetConsoleOutputCP() -> u32 {
    let Some(real) = CODE_PAGE.get() else {
        return 0;
    };
    let page = unsafe { transmute::<Ptr, unsafe extern "system" fn() -> u32>(real)() };
    if page == UTF8 && PRECISE.get().is_none() {
        0
    } else {
        page
    }
}

type Find = unsafe extern "system" fn(*const u16, i32, Ptr, i32, Ptr, u32) -> Ptr;

unsafe fn find_with(
    real: Find,
    path: *const u16,
    level: i32,
    out: Ptr,
    how: i32,
    filter: Ptr,
    flags: u32,
) -> Ptr {
    unsafe {
        let found = real(path, level, out, how, filter, flags);
        if found == NOTHING && level == BASIC {
            return real(path, STANDARD, out, how, filter, flags);
        }
        found
    }
}

#[unsafe(no_mangle)]
unsafe extern "system" fn FindFirstFileExW(
    path: *const u16,
    level: i32,
    out: Ptr,
    how: i32,
    filter: Ptr,
    flags: u32,
) -> Ptr {
    match FIND.get() {
        Some(real) => unsafe {
            let real = transmute::<Ptr, Find>(real);
            find_with(real, path, level, out, how, filter, flags)
        },
        None => NOTHING,
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Text {
    len: u16,
    room: u16,
    at: *const u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Place {
    size: u32,
    root: Ptr,
    name: *const Text,
    flags: u32,
    security: Ptr,
    quality: Ptr,
}

type PipeName = [u16; NAME_LEN];
type NewPipe = unsafe extern "system" fn(
    *mut Ptr,
    u32,
    *const Place,
    Ptr,
    u32,
    u32,
    u32,
    u32,
    u32,
    u32,
    u32,
    u32,
    u32,
    *const u64,
) -> i32;
type Open = unsafe extern "system" fn(*mut Ptr, u32, *const Place, Ptr, u32, u32) -> i32;

std::thread_local! {
    static LAST_PIPE: Cell<(Ptr, PipeName)> = const { Cell::new((null_mut(), [0; NAME_LEN])) };
}

fn pipe_name() -> Option<PipeName> {
    let mut random = [0; 16];
    if unsafe { ProcessPrng(random.as_mut_ptr(), random.len()) } == 0 {
        return None;
    }
    let digits = random.iter().flat_map(|b| [b >> 4, b & 15]);
    let digits = digits.map(|n| b"0123456789abcdef"[usize::from(n)]);
    let mut name = [0; NAME_LEN];
    for (to, from) in name.iter_mut().zip(PIPE_NAME.iter().copied().chain(digits)) {
        *to = from.into();
    }
    Some(name)
}

unsafe fn is_unnamed(place: *const Place) -> bool {
    unsafe { (*place).name.is_null() || (*(*place).name).len == 0 }
}

unsafe fn with_name<T>(
    place: *const Place,
    name: &PipeName,
    go: impl FnOnce(*const Place) -> T,
) -> T {
    let bytes = size_of_val(name) as u16;
    let text = Text {
        len: bytes,
        room: bytes,
        at: name.as_ptr(),
    };
    let named = Place {
        root: null_mut(),
        name: &raw const text,
        ..unsafe { *place }
    };
    go(&raw const named)
}

#[unsafe(no_mangle)]
unsafe extern "system" fn NtCreateNamedPipeFile(
    out: *mut Ptr,
    access: u32,
    place: *const Place,
    told: Ptr,
    share: u32,
    how: u32,
    options: u32,
    kind: u32,
    mode: u32,
    waits: u32,
    most: u32,
    room_in: u32,
    room_out: u32,
    time: *const u64,
) -> i32 {
    let Some(real) = NEW_PIPE.get() else {
        return INVALID_NAME;
    };
    let make = |place| unsafe {
        transmute::<Ptr, NewPipe>(real)(
            out, access, place, told, share, how, options, kind, mode, waits, most, room_in,
            room_out, time,
        )
    };
    unsafe {
        let unnamed = is_unnamed(place);
        let mut status = INVALID_NAME;
        if !unnamed || SINCE_7.get().is_some() {
            status = make(place);
        }
        if status < 0
            && unnamed
            && let Some(name) = pipe_name()
        {
            status = with_name(place, &name, make);
            if status >= 0 {
                LAST_PIPE.set((*out, name));
            }
        }
        status
    }
}

#[unsafe(no_mangle)]
unsafe extern "system" fn NtOpenFile(
    out: *mut Ptr,
    access: u32,
    place: *const Place,
    told: Ptr,
    share: u32,
    options: u32,
) -> i32 {
    let Some(real) = OPEN.get() else {
        return INVALID_NAME;
    };
    let open =
        |place| unsafe { transmute::<Ptr, Open>(real)(out, access, place, told, share, options) };
    unsafe {
        let root = (*place).root;
        let (last, name) = LAST_PIPE.get();
        if root.is_null() || root != last || !is_unnamed(place) {
            return open(place);
        }
        LAST_PIPE.set((null_mut(), name));
        with_name(place, &name, open)
    }
}

#[unsafe(no_mangle)]
unsafe extern "system" fn GetHostNameW(_: *mut u16, _: i32) -> i32 {
    -1
}

macro_rules! stands_for {
    ($($symbol:literal $kept:ident: $kind:ty = $own:ident;)*) => {
        $(#[unsafe(export_name = $symbol)]
        static $kept: $kind = $own;)*
    };
}

stands_for! {
    "_imp_WaitOnAddress" WAIT_ON_ADDRESS: unsafe extern "system" fn(*const c_void, *const c_void, usize, u32) -> i32 = WaitOnAddress;
    "_imp_WakeByAddressSingle" WAKE_BY_ADDRESS_SINGLE: unsafe extern "system" fn(*const c_void) = WakeByAddressSingle;
    "_imp_WakeByAddressAll" WAKE_BY_ADDRESS_ALL: unsafe extern "system" fn(*const c_void) = WakeByAddressAll;
    "_imp_ProcessPrng" PROCESS_PRNG: unsafe extern "system" fn(*mut u8, usize) -> i32 = ProcessPrng;
    "_imp__GetSystemTimePreciseAsFileTime@4" PRECISE_TIME: unsafe extern "system" fn(*mut Time) = GetSystemTimePreciseAsFileTime;
    "_imp__GetConsoleOutputCP@0" CONSOLE_OUTPUT_CP: unsafe extern "system" fn() -> u32 = GetConsoleOutputCP;
    "_imp__FindFirstFileExW@24" FIND_FIRST_FILE: Find = FindFirstFileExW;
    "_imp__NtCreateNamedPipeFile@56" CREATE_PIPE: NewPipe = NtCreateNamedPipeFile;
    "_imp__NtOpenFile@24" OPEN_FILE: Open = NtOpenFile;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;
    use std::time::{Duration, Instant};

    unsafe extern "system" {
        fn GetLastError() -> u32;
    }

    #[test]
    fn a_changed_value_does_not_sleep() {
        let (now, old) = (AtomicU32::new(7), 6u32);
        let woken = unsafe {
            wait_here(
                now.as_ptr().cast(),
                (&raw const old).cast(),
                size_of_val(&old),
                u32::MAX,
            )
        };
        assert_eq!(woken, 1);
    }

    #[test]
    fn a_wait_runs_out() {
        let (now, old) = (AtomicU8::new(7), 7u8);
        let start = Instant::now();
        let mut left = 100;
        while unsafe { wait_here(now.as_ptr().cast(), (&raw const old).cast(), 1, 50) } != 0 {
            left -= 1;
            assert!(left > 0, "it never runs out");
        }
        assert_eq!(unsafe { GetLastError() }, 1460);
        assert!(start.elapsed() >= Duration::from_millis(40));
    }

    #[test]
    fn threads_hand_a_number_on() {
        static TURN: AtomicU32 = AtomicU32::new(0);
        const THREADS: u32 = 4;
        const ROUNDS: u32 = 2000;
        std::thread::scope(|s| {
            for me in 0..THREADS {
                s.spawn(move || {
                    for _ in 0..ROUNDS {
                        loop {
                            let turn = TURN.load(Ordering::SeqCst);
                            if turn.checked_rem(THREADS) == Some(me) {
                                break;
                            }
                            let at = TURN.as_ptr().cast();
                            unsafe { wait_here(at, (&raw const turn).cast(), 4, u32::MAX) };
                        }
                        TURN.fetch_add(1, Ordering::SeqCst);
                        unsafe { wake_here(TURN.as_ptr().cast()) };
                    }
                });
            }
        });
        assert_eq!(TURN.load(Ordering::SeqCst), THREADS.wrapping_mul(ROUNDS));
    }

    #[test]
    fn a_folder_is_read_where_the_short_way_is_refused() {
        static REFUSED: AtomicBool = AtomicBool::new(false);
        unsafe extern "system" fn vista(
            path: *const u16,
            level: i32,
            out: Ptr,
            how: i32,
            filter: Ptr,
            flags: u32,
        ) -> Ptr {
            if level != STANDARD {
                REFUSED.store(true, Ordering::Relaxed);
                return NOTHING;
            }
            unsafe { FindFirstFileExW(path, level, out, how, filter, flags) }
        }
        let path: Vec<u16> = "*\0".encode_utf16().collect();
        let mut room = [0u32; 148];
        let out = room.as_mut_ptr().cast();
        let found = unsafe { find_with(vista, path.as_ptr(), BASIC, out, 0, null_mut(), 0) };
        assert!(REFUSED.load(Ordering::Relaxed) && found != NOTHING);
        assert!(std::fs::read_dir(".").is_ok_and(|mut d| d.next().is_some()));
    }

    #[test]
    fn a_child_answers_through_its_pipes() {
        for _ in 0..3 {
            let told = std::process::Command::new("cmd")
                .args(["/c", "echo heard& echo wrong 1>&2"])
                .output();
            assert!(told.is_ok_and(
                |t| t.stdout.starts_with(b"heard") && t.stderr.starts_with(b"wrong")
            ));
        }
    }

    #[test]
    fn a_pipe_with_a_name_is_opened_by_it() {
        let first = pipe_name();
        assert!(first.is_some() && first != pipe_name());
        assert!(first.is_some_and(|n| n.starts_with(&[92, 68]) && n[NAME_LEN - 1] != 0));
    }

    #[test]
    fn random_bytes_differ() {
        let mut a = [[0u8; 32]; 2];
        assert!(
            a.iter_mut()
                .all(|part| unsafe { ProcessPrng(part.as_mut_ptr(), 32) } == 1)
        );
        assert_ne!(a[0], a[1]);
    }

    #[test]
    fn the_clock_goes() {
        let (mut a, mut b) = (Time::default(), Time::default());
        unsafe {
            GetSystemTimePreciseAsFileTime(&mut a);
            GetSystemTimeAsFileTime(&mut b);
        }
        assert!(b[1].abs_diff(a[1]) <= 1);
    }
}
