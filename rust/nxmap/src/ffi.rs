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
    #[cfg(target_os = "linux")]
    {
        unsafe extern "C" {
            fn nice(inc: c_int) -> c_int;
        }
        unsafe { nice(8) };
    }
    #[cfg(windows)]
    {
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

use crate::reflection::{Corner, Reflections};

pub(crate) struct Mirrors {
    frame: crate::rays::Frame,
    rays: Vec<crate::rays::RayCorner>,
    pub(crate) map: Reflections,
    scratch: Vec<Corner>,
    highlights: Vec<crate::moving::Corner>,
}

#[unsafe(no_mangle)]
extern "C" fn nx_reflections(
    data: *const u8,
    bytes: usize,
    level: u8,
    info: &mut [u32; 3],
) -> *mut Mirrors {
    if data.is_null() || bytes > nxparse::content::reflection::MAX_BYTES || level > 3 {
        return std::ptr::null_mut();
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, bytes) };
    let Some(map) = Reflections::read(bytes, level) else {
        return std::ptr::null_mut();
    };
    let mut scratch = Vec::new();
    if scratch
        .try_reserve_exact(nxparse::content::reflection::TRIANGLES * 3)
        .is_err()
    {
        return std::ptr::null_mut();
    }
    *info = [map.quality.into(), map.rooms.len() as u32, map.side as u32];
    Box::into_raw(Box::new(Mirrors {
        map,
        scratch,
        highlights: Vec::new(),
        frame: crate::rays::Frame::default(),
        rays: Vec::with_capacity(4096),
    }))
}

#[unsafe(no_mangle)]
extern "C" fn nx_reflection_pixels(m: &Mirrors, index: usize) -> *const u8 {
    m.map
        .rooms
        .get(index)
        .map_or(std::ptr::null(), |room| room.pixels.as_ptr().cast())
}

#[unsafe(no_mangle)]
extern "C" fn nx_reflection_vertices(
    m: &mut Mirrors,
    index: usize,
    eye: &[f32; 3],
    grid: &[f32; 16],
    clear: c_int,
    count: &mut usize,
) -> *const Corner {
    *count = 0;
    let Some(room) = m.map.rooms.get(index) else {
        return std::ptr::null();
    };
    room.vertices(*eye, grid, clear != 0, &mut m.scratch);
    *count = m.scratch.len();
    m.scratch.as_ptr()
}

#[unsafe(no_mangle)]
extern "C" fn nx_reflection_free(m: *mut Mirrors) {
    if !m.is_null() {
        unsafe { drop(Box::from_raw(m)) }
    }
}

#[unsafe(no_mangle)]
extern "C" fn nx_highlights(
    m: &mut Mirrors,
    eye: &[f32; 3],
    grid: &[f32; 16],
    count: &mut usize,
) -> *const crate::moving::Corner {
    m.map.highlights(*eye, grid, &mut m.highlights);
    *count = m.highlights.len();
    m.highlights.as_ptr()
}

#[unsafe(no_mangle)]
extern "C" fn nx_highlight_masks(m: &Mirrors, height: &mut u32) -> *const u8 {
    let masks = &m.map.field.masks;
    *height = (masks.len() / nxparse::content::reflection::MASK_WIDTH) as u32;
    masks.as_ptr().cast()
}

#[unsafe(no_mangle)]
extern "C" fn nx_light_next_frame(m: &mut Mirrors) {
    m.frame.next_frame();
}

#[unsafe(no_mangle)]
extern "C" fn nx_light_rays(
    m: &mut Mirrors,
    data: *const crate::Vertex,
    count: usize,
    eye: &[f32; 3],
    forward: &[f32; 3],
    screen: &[[f32; 3]; 2],
    time: f32,
    quality: u8,
    n: &mut usize,
) -> *const crate::rays::RayCorner {
    *n = 0;
    if data.is_null() || !data.is_aligned() || count > 160 {
        return std::ptr::null();
    }
    let vertices = unsafe { std::slice::from_raw_parts(data, count) };
    m.frame.screen = *screen;
    m.frame
        .project(vertices, *eye, *forward, time, quality, &mut m.rays);
    *n = m.rays.len();
    m.rays.as_ptr()
}
