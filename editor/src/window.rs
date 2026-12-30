pub mod viewport;
use crate::keys::{ALT_GR, Mods};
use std::cell::Cell;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::PathBuf;
use std::ptr::null_mut;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Button {
    Left,
    Middle,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Quit,
    Key(u32, Mods),
    Let(u32, Mods),
    Text(String),
    Motion([f32; 2], [f32; 2]),
    Press([f32; 2], Button, u8),
    Release([f32; 2], Button),
    Wheel(f32),
    Gone,
    Asleep,
    File(PathBuf),
    Title,
    Look,
}

#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u32)]
pub enum Shape {
    Arrow = 0,
    Text = 1,
    Cross = 3,
    Slant = 5,
    Rise = 6,
    Across = 7,
    Down = 8,
    Move = 9,
    Hand = 11,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Want {
    Open,
    Many,
    Save,
    Folder,
}

#[derive(Debug)]
pub enum Answer {
    More(PathBuf),
    Chosen(PathBuf),
    Dropped,
    Failed(String),
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Head {
    kind: u32,
    _gap: u32,
    time: [u32; 2],
    _window: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Key {
    _head: Head,
    _which: u32,
    scan: u32,
    key: u32,
    mods: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Text {
    _head: Head,
    text: *const c_char,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Motion {
    _head: Head,
    _which: u32,
    _held: u32,
    at: [f32; 2],
    by: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Press {
    _head: Head,
    _which: u32,
    button: u8,
    _down: bool,
    clicks: u8,
    _gap: u8,
    at: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Wheel {
    _head: Head,
    _which: u32,
    by: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Change {
    _head: Head,
    live: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Drop_ {
    _head: Head,
    _at: [f32; 2],
    _source: *const c_char,
    path: *const c_char,
}

#[repr(C)]
union Raw {
    head: Head,
    change: Change,
    key: Key,
    text: Text,
    motion: Motion,
    press: Press,
    wheel: Wheel,
    drop: Drop_,
    room: [u64; 16],
}

#[repr(C)]
struct Filter {
    name: *const c_char,
    pattern: *const c_char,
}

type Reply = extern "C" fn(*mut c_void, *const *const c_char, c_int);
type Watch = extern "C" fn(*mut c_void, *const Raw) -> bool;
type Test = extern "C" fn(*mut c_void, *const [c_int; 2], *mut c_void) -> c_int;
pub type Paint<'a> = &'a mut dyn FnMut(&mut Window);

struct Live<'a> {
    window: *mut Window,
    paint: Option<Paint<'a>>,
}

unsafe extern "C" {
    fn SDL_SetHint(name: *const c_char, value: *const c_char) -> bool;
    fn SDL_LoadObject(file: *const c_char) -> *mut c_void;
    fn SDL_UnloadObject(library: *mut c_void);
    fn SDL_LoadFunction(library: *mut c_void, name: *const c_char) -> *const c_void;
    fn SDL_SetAppMetadata(name: *const c_char, version: *const c_char, id: *const c_char) -> bool;
    fn SDL_Init(flags: u32) -> bool;
    fn SDL_Quit();
    fn SDL_GetError() -> *const c_char;
    fn SDL_GetKeyFromScancode(scan: u32, mods: u16, event: bool) -> u32;
    fn SDL_free(p: *mut c_void);
    fn SDL_GetPrimaryDisplay() -> u32;
    fn SDL_GetDisplayForWindow(w: *mut c_void) -> u32;
    fn SDL_GetDisplayContentScale(display: u32) -> f32;
    fn SDL_GetDisplayUsableBounds(display: u32, area: *mut [c_int; 4]) -> bool;
    fn SDL_CreateWindow(title: *const c_char, w: c_int, h: c_int, flags: u64) -> *mut c_void;
    fn SDL_SetWindowTitle(w: *mut c_void, title: *const c_char) -> bool;
    fn SDL_SetWindowIcon(w: *mut c_void, picture: *mut c_void) -> bool;
    fn SDL_CreateSurfaceFrom(
        w: c_int,
        h: c_int,
        kind: u32,
        dots: *mut c_void,
        row: c_int,
    ) -> *mut c_void;
    fn SDL_DestroySurface(picture: *mut c_void);
    fn SDL_SetWindowMinimumSize(w: *mut c_void, x: c_int, y: c_int) -> bool;
    fn SDL_SetWindowSize(w: *mut c_void, x: c_int, y: c_int) -> bool;
    fn SDL_SetWindowPosition(w: *mut c_void, x: c_int, y: c_int) -> bool;
    fn SDL_GetWindowPosition(w: *mut c_void, x: *mut c_int, y: *mut c_int) -> bool;
    fn SDL_SyncWindow(w: *mut c_void) -> bool;
    fn SDL_GetWindowSize(w: *mut c_void, x: *mut c_int, y: *mut c_int) -> bool;
    fn SDL_GetWindowSizeInPixels(w: *mut c_void, x: *mut c_int, y: *mut c_int) -> bool;
    fn SDL_GetWindowDisplayScale(w: *mut c_void) -> f32;
    fn SDL_GetWindowFlags(w: *mut c_void) -> u64;
    fn SDL_MinimizeWindow(w: *mut c_void) -> bool;
    fn SDL_MaximizeWindow(w: *mut c_void) -> bool;
    fn SDL_RestoreWindow(w: *mut c_void) -> bool;
    fn SDL_SetWindowHitTest(w: *mut c_void, test: Test, user: *mut c_void) -> bool;
    fn SDL_SetWindowRelativeMouseMode(w: *mut c_void, on: bool) -> bool;
    fn SDL_GetCurrentVideoDriver() -> *const c_char;
    fn SDL_GL_SetAttribute(what: c_int, value: c_int) -> bool;
    fn SDL_GL_ResetAttributes();
    fn SDL_GL_CreateContext(w: *mut c_void) -> *mut c_void;
    fn SDL_GL_DestroyContext(context: *mut c_void) -> bool;
    fn SDL_GL_SetSwapInterval(n: c_int) -> bool;
    fn SDL_GL_GetProcAddress(name: *const c_char) -> *const c_void;
    fn SDL_GL_SwapWindow(w: *mut c_void) -> bool;
    fn SDL_PollEvent(e: *mut Raw) -> bool;
    fn SDL_WaitEventTimeout(e: *mut Raw, ms: c_int) -> bool;
    fn SDL_PushEvent(e: *mut Raw) -> bool;
    fn SDL_AddEventWatch(w: Watch, user: *mut c_void) -> bool;
    fn SDL_RemoveEventWatch(w: Watch, user: *mut c_void);
    fn SDL_ShowSimpleMessageBox(
        kind: u32,
        title: *const c_char,
        text: *const c_char,
        w: *mut c_void,
    ) -> bool;
    fn SDL_StartTextInput(w: *mut c_void) -> bool;
    fn SDL_StopTextInput(w: *mut c_void) -> bool;
    fn SDL_SetTextInputArea(w: *mut c_void, area: *const [c_int; 4], caret: c_int) -> bool;
    fn SDL_GetClipboardText() -> *mut c_char;
    fn SDL_SetClipboardText(s: *const c_char) -> bool;
    fn SDL_CreateSystemCursor(shape: u32) -> *mut c_void;
    fn SDL_SetCursor(c: *mut c_void) -> bool;
    fn SDL_OpenURL(url: *const c_char) -> bool;
    fn SDL_GetCurrentTime(time: *mut i64) -> bool;
    fn SDL_TimeToDateTime(time: i64, parts: *mut [c_int; 9], local: bool) -> bool;
    fn SDL_GetWindowProperties(w: *mut c_void) -> u32;
    fn SDL_GetPointerProperty(all: u32, name: *const c_char, other: *mut c_void) -> *mut c_void;
    fn SDL_ShowOpenFileDialog(
        done: Reply,
        user: *mut c_void,
        w: *mut c_void,
        filters: *const Filter,
        count: c_int,
        at: *const c_char,
        many: bool,
    );
    fn SDL_ShowSaveFileDialog(
        done: Reply,
        user: *mut c_void,
        w: *mut c_void,
        filters: *const Filter,
        count: c_int,
        at: *const c_char,
    );
    fn SDL_ShowOpenFolderDialog(
        done: Reply,
        user: *mut c_void,
        w: *mut c_void,
        at: *const c_char,
        many: bool,
    );
}

pub const LEAST: [f32; 2] = [860.0, 560.0];
const MAXIMISED: u64 = 0x80;
const TWICE: Duration = Duration::from_millis(400);
const SAME: Duration = Duration::from_millis(40);

const ECHO: [u64; 2] = [40_000_000, 120_000_000];

thread_local! {
    static PRESSED: Cell<(Option<Button>, u64, u64)> = const { Cell::new((None, 0, 0)) };
    static ROUND: Cell<u64> = const { Cell::new(0) };
}

static ANSWERS: Mutex<Vec<(usize, Answer)>> = Mutex::new(vec![]);
static OPEN: Mutex<bool> = Mutex::new(false);
static HOLD: Mutex<Hold> = Mutex::new(Hold {
    high: 0,
    holes: vec![],
    edge: 0,
    size: [0; 2],
    last: None,
});

struct Hold {
    high: i32,
    holes: Vec<[i32; 4]>,
    edge: i32,
    size: [i32; 2],
    last: Option<Instant>,
}

pub struct Window {
    raw: *mut c_void,
    context: *mut c_void,
    wine: bool,
    before: Cell<Option<[c_int; 4]>>,
    cursors: [*mut c_void; 12],
    shape: Shape,
    typing: Option<[i32; 4]>,
    held: bool,
    title: String,
    kept: Vec<CString>,
    filters: Vec<Filter>,
}

#[derive(Clone)]
pub struct Waker;

impl Waker {
    pub fn wake(&self) {
        let mut e = Raw { room: [0; 16] };
        e.head.kind = 0x8000;
        if let Ok(open) = OPEN.lock()
            && *open
        {
            unsafe { SDL_PushEvent(&mut e) };
        }
    }
}

fn c(words: &str) -> CString {
    CString::new(words.replace('\0', "")).unwrap_or_default()
}

fn error() -> String {
    unsafe {
        CStr::from_ptr(SDL_GetError())
            .to_string_lossy()
            .into_owned()
    }
}

fn address(name: &CStr) -> *const c_void {
    let p = unsafe { SDL_GL_GetProcAddress(name.as_ptr()) };
    if (p as usize).wrapping_add(1) <= 4 {
        std::ptr::null()
    } else {
        p
    }
}

pub(crate) fn require(names: &str) -> Result<(), String> {
    for name in names.split_ascii_whitespace() {
        if address(&c(name)).is_null() {
            return Err(format!("The OpenGL driver is missing {name}."));
        }
    }
    Ok(())
}

fn version() -> Result<String, String> {
    type GetString = unsafe extern "system" fn(u32) -> *const c_char;
    unsafe {
        let call = address(c"glGetString");
        if call.is_null() {
            return Err("The OpenGL driver is missing glGetString.".into());
        }
        let told = std::mem::transmute::<*const c_void, GetString>(call)(0x1F02);
        if told.is_null() {
            return Err("glGetString did not return an OpenGL version.".into());
        }
        let told = CStr::from_ptr(told).to_string_lossy();
        Ok(told.split_whitespace().next().unwrap_or_default().into())
    }
}

fn is_enough(version: &str, old: bool) -> bool {
    let mut parts = version.split('.').map(|part| part.parse().unwrap_or(0));
    [0, 1].map(|_| parts.next().unwrap_or(0)) >= if old { [2, 1] } else { [3, 3] }
}

fn drivers() -> &'static CStr {
    let library = unsafe { SDL_LoadObject(c"libdecor-0.so.0".as_ptr()) };
    if !library.is_null() {
        unsafe { SDL_UnloadObject(library) };
    }
    let gnome = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.contains("GNOME"));
    if library.is_null() && gnome {
        c"x11,wayland"
    } else {
        c"wayland,x11"
    }
}

fn is_wine() -> bool {
    cfg!(windows)
        && unsafe {
            let library = SDL_LoadObject(c"ntdll.dll".as_ptr());
            !library.is_null() && !SDL_LoadFunction(library, c"wine_get_version".as_ptr()).is_null()
        }
}

pub fn tell(title: &str, words: &str) {
    eprintln!("{title}: {words}");
    unsafe { SDL_ShowSimpleMessageBox(0x10, c(title).as_ptr(), c(words).as_ptr(), null_mut()) };
}

fn date(time: i64) -> [c_int; 9] {
    let mut parts = [0; 9];
    unsafe { SDL_TimeToDateTime(time, &raw mut parts, true) };
    parts
}

fn now() -> i64 {
    let mut time = 0;
    unsafe { SDL_GetCurrentTime(&raw mut time) };
    time
}

pub fn clock() -> String {
    let parts = date(now());
    format!("{:02}:{:02}", parts[3], parts[4])
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

fn day_words(then: [c_int; 9], now: [c_int; 9], before: [c_int; 9]) -> String {
    let [year, month, day, hour, minute, ..] = then;
    if then[..3] == now[..3] {
        return format!("today, {hour:02}:{minute:02}");
    }
    if then[..3] == before[..3] {
        return "yesterday".into();
    }
    let month = usize::try_from(month - 1).ok().and_then(|m| MONTHS.get(m));
    let month = month.copied().unwrap_or_default();
    if year == now[0] {
        format!("{day} {month}")
    } else {
        format!("{day} {month} {year}")
    }
}

pub fn day(time: std::time::SystemTime) -> String {
    const DAY: i64 = 86_400_000_000_000;
    let since = time.duration_since(std::time::UNIX_EPOCH);
    let time = since.map_or(0, |t| i64::try_from(t.as_nanos()).unwrap_or(0));
    let now = now();
    day_words(date(time), date(now), date(now - DAY))
}

pub fn open_link(link: &str) -> bool {
    unsafe { SDL_OpenURL(c(link).as_ptr()) }
}

pub fn open_file(path: &std::path::Path) -> bool {
    let words = path.to_string_lossy().replace('\\', "/");
    let mut link = String::from("file://");
    if !words.starts_with('/') {
        link.push('/');
    }
    for b in words.bytes() {
        if b.is_ascii_alphanumeric() || b"/:._-~".contains(&b) {
            link.push(char::from(b));
        } else {
            link.push_str(&format!("%{b:02X}"));
        }
    }
    open_link(&link)
}

extern "C" fn watched(user: *mut c_void, e: *const Raw) -> bool {
    unsafe {
        if (*e).head.kind == 0x204 && (*e).change.live == 1 {
            let live = user.cast::<Live>();
            if let Some(paint) = (*live).paint.take() {
                paint(&mut *(*live).window);
                (*live).paint = Some(paint);
            }
        }
    }
    true
}

extern "C" fn tested(_: *mut c_void, at: *const [c_int; 2], _: *mut c_void) -> c_int {
    let [x, y] = unsafe { *at };
    let Ok(hold) = HOLD.lock() else {
        return 0;
    };
    let n = hold.edge;
    let corner = n * 3;
    let [w, h] = hold.size;
    if n > 0 {
        let (left, right) = (x < n, x >= w - n);
        let (top, low) = (y < n, y >= h - n);
        let (wide_left, wide_right) = (x < corner, x >= w - corner);
        let (wide_top, wide_low) = (y < corner, y >= h - corner);
        if top && wide_left || left && wide_top {
            return 2;
        }
        if top && wide_right || right && wide_top {
            return 4;
        }
        if low && wide_right || right && wide_low {
            return 6;
        }
        if low && wide_left || left && wide_low {
            return 8;
        }
        for (on, code) in [(top, 3), (right, 5), (low, 7), (left, 9)] {
            if on {
                return code;
            }
        }
    }
    let hole = hold
        .holes
        .iter()
        .any(|[a, b, c, d]| x >= *a && y >= *b && x < a + c && y < b + d);
    let again = !cfg!(windows) && hold.last.is_some_and(|t| t.elapsed() < TWICE);
    if y < hold.high && !hole && !again {
        1
    } else {
        0
    }
}

#[cfg(unix)]
fn path(raw: &CStr) -> PathBuf {
    use std::os::unix::ffi::OsStrExt;
    std::ffi::OsStr::from_bytes(raw.to_bytes()).into()
}

#[cfg(windows)]
fn path(raw: &CStr) -> PathBuf {
    raw.to_string_lossy().into_owned().into()
}

#[cfg(unix)]
fn raw_path(path: &std::path::Path) -> CString {
    use std::os::unix::ffi::OsStrExt;
    CString::new(path.as_os_str().as_bytes()).unwrap_or_default()
}

#[cfg(windows)]
fn raw_path(path: &std::path::Path) -> CString {
    c(&path.to_string_lossy())
}

extern "C" fn answered(user: *mut c_void, files: *const *const c_char, _: c_int) {
    let answer = unsafe {
        if files.is_null() {
            Answer::Failed(error())
        } else if (*files).is_null() {
            Answer::Dropped
        } else {
            Answer::Chosen(path(CStr::from_ptr(*files)))
        }
    };
    if let Ok(mut all) = ANSWERS.lock() {
        if matches!(answer, Answer::Chosen(_)) {
            for i in 1.. {
                let file = unsafe { *files.add(i) };
                if file.is_null() {
                    break;
                }
                let more = Answer::More(path(unsafe { CStr::from_ptr(file) }));
                all.push((user as usize, more));
            }
        }
        all.push((user as usize, answer));
    }
    Waker.wake();
}

pub fn answers() -> Vec<(usize, Answer)> {
    ANSWERS
        .lock()
        .map(|mut all| std::mem::take(&mut *all))
        .unwrap_or_default()
}

pub fn take_zenity() {
    unsafe { SDL_SetHint(c"SDL_FILE_DIALOG_DRIVER".as_ptr(), c"zenity".as_ptr()) };
}

impl Window {
    pub fn new(title: &str, size: [f32; 2], full: bool, old: bool) -> Result<Window, String> {
        let must = |ok: bool| if ok { Ok(()) } else { Err(error()) };
        unsafe {
            if cfg!(target_os = "linux") {
                SDL_SetHint(c"SDL_VIDEO_DRIVER".as_ptr(), drivers().as_ptr());
            }
            SDL_SetHint(c"SDL_MOUSE_FOCUS_CLICKTHROUGH".as_ptr(), c"1".as_ptr());
            SDL_SetAppMetadata(
                c(title).as_ptr(),
                c(env!("CARGO_PKG_VERSION")).as_ptr(),
                c"nextural.quarry".as_ptr(),
            );
            must(SDL_Init(0x20))?;
            if let Ok(mut open) = OPEN.lock() {
                *open = true;
            }
            SDL_GL_ResetAttributes();
            let (major, minor, profile) = if old { (2, 1, 0) } else { (3, 3, 1) };
            for (name, value) in [(17, major), (18, minor), (20, profile), (6, 24), (5, 1)] {
                must(SDL_GL_SetAttribute(name, value))?;
            }
            let display = SDL_GetPrimaryDisplay();
            let big = SDL_GetDisplayContentScale(display).max(1.0);
            let mut room = [0; 4];
            if !SDL_GetDisplayUsableBounds(display, &mut room) {
                room = [c_int::MAX; 4];
            }
            let [w, h] = size.map(|v| (v * big) as c_int);
            let full = full || w > room[2] || h > room[3];
            let wine = is_wine();
            let at_once = if full && !wine { MAXIMISED } else { 0 };
            let flags = 0x2 | 0x10 | 0x20 | 0x2000 | at_once;
            let raw = SDL_CreateWindow(c(title).as_ptr(), w.min(room[2]), h.min(room[3]), flags);
            must(!raw.is_null())?;
            let least = [0, 1].map(|i| ((LEAST[i] * big) as c_int).min(room[i + 2]));
            SDL_SetWindowMinimumSize(raw, least[0], least[1]);
            let window = Window {
                raw,
                context: SDL_GL_CreateContext(raw),
                wine,
                before: Cell::new(None),
                cursors: [null_mut(); 12],
                shape: Shape::Arrow,
                typing: None,
                held: false,
                title: title.into(),
                kept: vec![],
                filters: vec![],
            };
            let has = if window.context.is_null() {
                String::new()
            } else {
                version()?
            };
            if !is_enough(&has, old) {
                let why = if has.is_empty() {
                    error()
                } else {
                    format!("This driver has OpenGL {has}.")
                };
                return Err(format!(
                    "Quarry needs OpenGL 2.1. {why} A newer driver from the maker of the graphics card can help."
                ));
            }
            require("glActiveTexture glAttachShader glBindBuffer glBindTexture glBlendFunc glBufferData
                glClear glClearColor glCompileShader glCreateProgram glCreateShader glDeleteBuffers
                glDeleteShader glDeleteTextures glDepthFunc glDepthMask glDisable glDrawArrays glEnable
                glEnableVertexAttribArray glFinish glGenBuffers glGenTextures glGetError glGetIntegerv
                glGetProgramInfoLog glGetProgramiv glGetShaderInfoLog glGetShaderiv glGetUniformLocation
                glLinkProgram glPixelStorei glReadPixels glScissor glShaderSource glTexImage2D
                glTexParameteri glUniform1f glUniform1i glUniform2f glUniform3f glUniform4f glUniformMatrix4fv
                glUseProgram glVertexAttribPointer glViewport")?;
            if !has.starts_with("2.") {
                require("glGetStringi")?;
            }
            if old {
                require("glBindAttribLocation glColorMask glDisableVertexAttribArray")?;
            } else {
                require(
                    "glGenVertexArrays glBindVertexArray glDeleteVertexArrays glVertexAttribDivisor
                    glDrawArraysInstanced glGenerateMipmap",
                )?;
            }
            if !SDL_GL_SetSwapInterval(-1) {
                SDL_GL_SetSwapInterval(1);
            }
            SDL_SetWindowHitTest(raw, tested, null_mut());
            if full && wine {
                window.spread();
            }
            Ok(window)
        }
    }

    pub fn driver(&self) -> String {
        unsafe {
            let name = SDL_GetCurrentVideoDriver();
            if name.is_null() {
                String::new()
            } else {
                CStr::from_ptr(name).to_string_lossy().into_owned()
            }
        }
    }

    pub fn gl(&self) -> glow::Context {
        unsafe { glow::Context::from_loader_function_cstr(address) }
    }

    pub fn wait(&self, time: Duration) {
        unsafe { SDL_WaitEventTimeout(null_mut(), time.as_millis().min(60_000) as c_int) };
    }

    pub fn poll(&mut self, paint: Paint) -> Vec<Event> {
        let mut e = Raw { room: [0; 16] };
        let mut all = vec![];
        let round = ROUND.get() + 1;
        ROUND.set(round);
        let mut live = Live {
            window: self,
            paint: Some(paint),
        };
        let live = (&raw mut live).cast();
        unsafe {
            SDL_AddEventWatch(watched, live);
            while SDL_PollEvent(&mut e) {
                let event = read(&e);
                if let Event::Press(_, which, _) = event {
                    let [low, high] = e.head.time.map(u64::from);
                    let now = low | high << 32;
                    let (last, before, then) = PRESSED.replace((Some(which), now, round));
                    let echo = ECHO[usize::from(round <= then + 1)];
                    if last == Some(which) && now.saturating_sub(before) < echo {
                        continue;
                    }
                }
                all.push(event);
            }
            SDL_RemoveEventWatch(watched, live);
        }
        all
    }

    pub fn swap(&self) -> Result<(), String> {
        if unsafe { SDL_GL_SwapWindow(self.raw) } {
            Ok(())
        } else {
            Err(format!("The display has stopped updating. {}", error()))
        }
    }

    pub fn size(&self) -> ([i32; 2], [i32; 2]) {
        let (mut a, mut b) = ([0; 2], [0; 2]);
        unsafe {
            SDL_GetWindowSize(self.raw, &mut a[0], &mut a[1]);
            SDL_GetWindowSizeInPixels(self.raw, &mut b[0], &mut b[1]);
        }
        (a, b)
    }

    pub fn resize(&self, size: [i32; 2]) {
        unsafe {
            if self.full() {
                self.toggle_full();
                SDL_SyncWindow(self.raw);
            }
            SDL_SetWindowSize(self.raw, size[0], size[1]);
            SDL_SyncWindow(self.raw);
        }
    }

    pub fn scale(&self) -> f32 {
        let scale = unsafe { SDL_GetWindowDisplayScale(self.raw) };
        if scale > 0.0 { scale } else { 1.0 }
    }

    fn is_maximised(&self) -> bool {
        unsafe { SDL_GetWindowFlags(self.raw) & MAXIMISED != 0 }
    }

    pub fn is_spread(&self) -> bool {
        self.before.get().is_some()
    }

    pub fn full(&self) -> bool {
        self.is_spread() || self.is_maximised()
    }

    fn put(&self, [x, y, w, h]: [c_int; 4]) {
        unsafe {
            SDL_SetWindowPosition(self.raw, x, y);
            SDL_SetWindowSize(self.raw, w, h);
        }
    }

    fn spread(&self) {
        let (mut room, mut was) = ([0; 4], [0; 4]);
        let [x, y, w, h] = &mut was;
        unsafe {
            SDL_GetWindowPosition(self.raw, x, y);
            SDL_GetWindowSize(self.raw, w, h);
            if SDL_GetDisplayUsableBounds(SDL_GetDisplayForWindow(self.raw), &mut room) {
                self.before.set(Some(was));
                self.put(room);
            }
        }
    }

    pub fn toggle_full(&self) {
        let before = self.before.take();
        if self.is_maximised() {
            unsafe { SDL_RestoreWindow(self.raw) };
        } else if let Some(was) = before {
            self.put(was);
        } else if self.wine {
            self.spread();
        } else {
            unsafe { SDL_MaximizeWindow(self.raw) };
        }
        if let Ok(mut hold) = HOLD.lock() {
            hold.last = None;
        }
    }

    pub fn minimise(&self) {
        unsafe { SDL_MinimizeWindow(self.raw) };
    }

    pub fn hold(&self, high: f32, holes: &[[f32; 4]], per: f32, edge: f32) {
        if let Ok(mut hold) = HOLD.lock() {
            hold.high = if self.is_spread() {
                0
            } else {
                (high / per) as i32
            };
            hold.holes = holes.iter().map(|h| h.map(|v| (v / per) as i32)).collect();
            hold.edge = if self.full() { 0 } else { (edge / per) as i32 };
            hold.size = self.size().0;
        }
    }

    pub fn title(&mut self, title: &str) {
        if title != self.title {
            unsafe { SDL_SetWindowTitle(self.raw, c(title).as_ptr()) };
            self.title = title.into();
        }
    }

    pub fn icon(&self, size: usize, dots: &mut [[u8; 4]]) {
        let n = size as c_int;
        unsafe {
            let picture = SDL_CreateSurfaceFrom(n, n, 0x1676_2004, dots.as_mut_ptr().cast(), n * 4);
            if !picture.is_null() {
                SDL_SetWindowIcon(self.raw, picture);
                SDL_DestroySurface(picture);
            }
        }
    }

    pub fn cursor(&mut self, shape: Shape) {
        if shape != self.shape {
            let slot = &mut self.cursors[shape as usize];
            unsafe {
                if slot.is_null() {
                    *slot = SDL_CreateSystemCursor(shape as u32);
                }
                SDL_SetCursor(*slot);
            }
            self.shape = shape;
        }
    }

    pub fn grab(&mut self, on: bool) {
        if on != self.held {
            unsafe { SDL_SetWindowRelativeMouseMode(self.raw, on) };
            self.held = on;
        }
    }

    pub fn typing(&mut self, at: Option<[i32; 4]>) {
        if at != self.typing {
            unsafe {
                if let Some(area) = &at {
                    SDL_SetTextInputArea(self.raw, area, 0);
                }
                match (self.typing, at) {
                    (None, Some(_)) => SDL_StartTextInput(self.raw),
                    (Some(_), None) => SDL_StopTextInput(self.raw),
                    _ => true,
                };
            }
            self.typing = at;
        }
    }

    pub fn ask(
        &mut self,
        want: Want,
        kinds: &[(&str, &str)],
        at: Option<&std::path::Path>,
        ticket: usize,
    ) {
        #[cfg(windows)]
        {
            let name = c"SDL.window.win32.hwnd".as_ptr();
            let owner = unsafe {
                SDL_GetPointerProperty(SDL_GetWindowProperties(self.raw), name, null_mut())
            };
            if let Some(found) = crate::dialog::ask(owner, want, kinds, at) {
                if let Ok(mut all) = ANSWERS.lock() {
                    all.extend(found.into_iter().map(|answer| (ticket, answer)));
                }
                Waker.wake();
                return;
            }
        }
        self.kept.clear();
        self.filters.clear();
        for (name, pattern) in kinds {
            self.kept.extend([c(name), c(pattern)]);
        }
        for pair in self.kept.chunks(2) {
            self.filters.push(Filter {
                name: pair[0].as_ptr(),
                pattern: pair[1].as_ptr(),
            });
        }
        let place = at.map(raw_path);
        let at = place.as_ref().map_or(std::ptr::null(), |p| p.as_ptr());
        let user = ticket as *mut c_void;
        let (filters, count) = (self.filters.as_ptr(), self.filters.len() as c_int);
        unsafe {
            match want {
                Want::Open | Want::Many => {
                    let many = want == Want::Many;
                    SDL_ShowOpenFileDialog(answered, user, self.raw, filters, count, at, many)
                }
                Want::Save => SDL_ShowSaveFileDialog(answered, user, self.raw, filters, count, at),
                Want::Folder => SDL_ShowOpenFolderDialog(answered, user, self.raw, at, false),
            }
        }
        self.kept.extend(place);
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        if let Ok(mut open) = OPEN.lock() {
            *open = false;
        }
        unsafe {
            if !self.context.is_null() {
                SDL_GL_DestroyContext(self.context);
            }
            SDL_Quit();
        }
    }
}

fn button(code: u8) -> Option<Button> {
    match code {
        1 => Some(Button::Left),
        2 => Some(Button::Middle),
        3 => Some(Button::Right),
        _ => None,
    }
}

fn read(e: &Raw) -> Event {
    unsafe {
        match e.head.kind {
            0x100 => Event::Quit,
            0x20D => Event::Gone,
            0x20F => Event::Asleep,
            0x211 if !cfg!(windows) => {
                let Ok(mut hold) = HOLD.lock() else {
                    return Event::Look;
                };
                let since = hold.last.map_or(TWICE, |t| t.elapsed());
                if since > SAME {
                    hold.last = Some(Instant::now());
                }
                if since > SAME && since < TWICE {
                    Event::Title
                } else {
                    Event::Look
                }
            }
            0x300 => {
                let Key {
                    scan, key, mods, ..
                } = e.key;
                let typed = if mods & ALT_GR != 0 {
                    SDL_GetKeyFromScancode(scan, mods, false)
                } else {
                    key
                };
                Event::Key(typed, mods)
            }
            0x301 => Event::Let(e.key.key, e.key.mods),
            0x303 => Event::Text(CStr::from_ptr(e.text.text).to_string_lossy().into_owned()),
            0x400 => Event::Motion(e.motion.at, e.motion.by),
            0x401 => match button(e.press.button) {
                Some(which) => Event::Press(e.press.at, which, e.press.clicks),
                None => Event::Look,
            },
            0x402 => match button(e.press.button) {
                Some(which) => Event::Release(e.press.at, which),
                None => Event::Look,
            },
            0x403 => Event::Wheel(e.wheel.by[1]),
            0x1000 => Event::File(path(CStr::from_ptr(e.drop.path))),
            _ => Event::Look,
        }
    }
}

pub fn paste() -> String {
    unsafe {
        let p = SDL_GetClipboardText();
        let words = if p.is_null() {
            String::new()
        } else {
            CStr::from_ptr(p).to_string_lossy().into_owned()
        };
        SDL_free(p.cast());
        words
    }
}

pub fn copy(words: &str) {
    unsafe { SDL_SetClipboardText(c(words).as_ptr()) };
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "needs a display of its own, run it through tests/stage"]
    fn threads_may_wake_a_window_that_closes() -> Result<(), String> {
        for _ in 0..60 {
            let window = super::Window::new("wake", [200.0, 100.0], false, false)?;
            let end = std::time::Instant::now() + std::time::Duration::from_millis(60);
            let wakers = [(); 8].map(|()| {
                std::thread::spawn(move || {
                    while std::time::Instant::now() < end {
                        super::Waker.wake();
                    }
                })
            });
            std::thread::sleep(std::time::Duration::from_millis(5));
            drop(window);
            for one in wakers {
                assert!(one.join().is_ok());
            }
        }
        Ok(())
    }

    #[test]
    fn quarry_tries_opengl_3_3_then_2_1() {
        for (version, modern, old) in [
            ("4.6.0", true, true),
            ("3.3.11672", true, true),
            ("3.3", true, true),
            ("3.1.0", false, true),
            ("3.0", false, true),
            ("2.1.8787", false, true),
            ("2.0", false, false),
            ("1.1.0", false, false),
            ("", false, false),
        ] {
            assert_eq!(super::is_enough(version, false), modern, "{version}");
            assert_eq!(super::is_enough(version, true), old, "{version}");
        }
    }
}
