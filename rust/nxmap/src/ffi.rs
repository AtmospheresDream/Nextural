use crate::endless::{Files, floor_files, mood};
use std::cell::Cell;
use std::ffi::{c_int, c_void};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::{Builder, JoinHandle};

type Each = extern "C" fn(*mut c_void, *const u8, usize, *const u8, usize) -> c_int;

struct Ahead {
    floor: (u32, u32),
    work: JoinHandle<Result<Files, String>>,
}

static AHEAD: Mutex<Option<Ahead>> = Mutex::new(None);
thread_local!(static ASIDE: Cell<bool> = const { Cell::new(false) });

fn ahead() -> MutexGuard<'static, Option<Ahead>> {
    AHEAD.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn aside() -> bool {
    ASIDE.get()
}

pub(crate) fn step_aside() {
    ASIDE.set(true);
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentThread() -> *mut c_void;
            fn SetThreadPriority(thread: *mut c_void, priority: c_int) -> c_int;
        }
        unsafe { SetThreadPriority(GetCurrentThread(), -2) };
    }
}

#[unsafe(no_mangle)]
extern "C" fn nx_floor_ahead(seed: u32, floor: u32) {
    let mut ahead = ahead();
    let keep = |a: &Ahead| a.floor == (seed, floor) || !a.work.is_finished();
    if !ahead.as_ref().is_some_and(keep) {
        let work = Builder::new().spawn(move || {
            step_aside();
            floor_files(seed, floor)
        });
        *ahead = work.ok().map(|work| Ahead {
            floor: (seed, floor),
            work,
        });
    }
}

#[unsafe(no_mangle)]
extern "C" fn nx_floor_ready(seed: u32, floor: u32) -> c_int {
    let done = |a: &Ahead| a.floor == (seed, floor) && a.work.is_finished();
    ahead().as_ref().is_some_and(done).into()
}

#[unsafe(no_mangle)]
extern "C" fn nx_floor_build(
    seed: u32,
    floor: u32,
    each: Each,
    ctx: *mut c_void,
    error: *mut u8,
    cap: usize,
) -> c_int {
    let begun = ahead().take_if(|a| a.floor == (seed, floor));
    let made = match begun {
        Some(a) => a
            .work
            .join()
            .unwrap_or_else(|_| Err("the work stopped".to_owned())),
        None => floor_files(seed, floor),
    };
    let given = made.and_then(|files| {
        files
            .iter()
            .all(|(name, data)| {
                each(ctx, name.as_ptr(), name.len(), data.as_ptr(), data.len()) != 0
            })
            .then_some(())
            .ok_or_else(|| "a file was refused".to_owned())
    });
    let Err(why) = given else {
        return 1;
    };
    if !error.is_null() && cap > 0 {
        let n = why.len().min(cap - 1);
        unsafe {
            error.copy_from_nonoverlapping(why.as_ptr(), n);
            error.add(n).write(0);
        }
    }
    0
}

#[unsafe(no_mangle)]
extern "C" fn nx_floor_mood(seed: u32, floor: u32, each: Each, ctx: *mut c_void) -> c_int {
    let (music, sky) = mood(seed, floor);
    each(ctx, music.as_ptr(), music.len(), sky.as_ptr(), sky.len())
}
