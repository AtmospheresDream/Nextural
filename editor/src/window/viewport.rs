use super::{SDL_GetPointerProperty, SDL_GetWindowProperties, Window, c_void, null_mut};

pub struct Viewport {
    native: platform::Pane,
    rect: Option<[i32; 4]>,
}

impl Viewport {
    pub fn open(window: &Window) -> Option<Self> {
        let properties = unsafe { SDL_GetWindowProperties(window.raw) };
        let native = platform::Pane::new(properties)?;
        Some(Self { native, rect: None })
    }

    pub fn setting(&self) -> String {
        self.native.setting()
    }

    pub fn show(&mut self, area: Option<[i32; 4]>) {
        let rect = area.filter(|r| r[2] > 0 && r[3] > 0);
        if self.rect != rect {
            self.native.show(rect);
            self.rect = rect;
        }
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    type Handle = *mut c_void;

    unsafe extern "system" {
        fn CreateWindowExW(
            ex: u32,
            class: *const u16,
            title: *const u16,
            style: u32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            parent: Handle,
            menu: Handle,
            instance: Handle,
            data: Handle,
        ) -> Handle;
        fn SetWindowPos(
            window: Handle,
            after: Handle,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            flags: u32,
        ) -> i32;
    }

    pub struct Pane(Handle);

    impl Pane {
        pub fn new(properties: u32) -> Option<Self> {
            let class = [83, 84, 65, 84, 73, 67, 0];
            let parent = unsafe {
                SDL_GetPointerProperty(properties, c"SDL.window.win32.hwnd".as_ptr(), null_mut())
            };
            if parent.is_null() {
                return None;
            }
            let window = unsafe {
                CreateWindowExW(
                    4,
                    class.as_ptr(),
                    std::ptr::null(),
                    0x46000000,
                    0,
                    0,
                    640,
                    480,
                    parent,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                )
            };
            (!window.is_null()).then_some(Self(window))
        }

        pub fn setting(&self) -> String {
            format!("QUARRY_WIN32={}", self.0 as usize)
        }

        pub fn show(&self, rect: Option<[i32; 4]>) {
            let [x, y, w, h] = rect.unwrap_or_default();
            let flags = if rect.is_some() { 0x50 } else { 0x97 };
            unsafe { SetWindowPos(self.0, null_mut(), x, y, w, h, flags) };
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::super::{SDL_LoadFunction, SDL_LoadObject, SDL_UnloadObject};
    use super::*;
    use std::ffi::{c_char, c_ulong};

    struct Library(*mut c_void);
    impl Drop for Library {
        fn drop(&mut self) {
            unsafe { SDL_UnloadObject(self.0) }
        }
    }
    type Display = *mut c_void;
    type Id = c_ulong;
    type Create =
        unsafe extern "C" fn(Display, Id, i32, i32, u32, u32, u32, c_ulong, c_ulong) -> Id;
    type Resize = unsafe extern "C" fn(Display, Id, i32, i32, u32, u32) -> i32;
    type Map = unsafe extern "C" fn(Display, Id) -> i32;
    type Flush = unsafe extern "C" fn(Display) -> i32;

    unsafe extern "C" {
        fn SDL_GetNumberProperty(properties: u32, name: *const c_char, default: i64) -> i64;
    }

    pub struct Pane {
        display: Display,
        _library: Library,
        editor: Id,
        id: Id,
        resize: Resize,
        map: Map,
        hide: Map,
        flush: Flush,
    }

    impl Pane {
        pub fn new(properties: u32) -> Option<Self> {
            unsafe {
                let display = SDL_GetPointerProperty(
                    properties,
                    c"SDL.window.x11.display".as_ptr(),
                    null_mut(),
                );
                let editor =
                    SDL_GetNumberProperty(properties, c"SDL.window.x11.window".as_ptr(), 0) as Id;
                if display.is_null() || editor == 0 {
                    return None;
                }
                let lib = SDL_LoadObject(c"libX11.so.6".as_ptr());
                if lib.is_null() {
                    return None;
                }
                let library = Library(lib);
                macro_rules! entry {
                    ($name:expr,$ty:ty) => {{
                        let p = SDL_LoadFunction(library.0, $name.as_ptr());
                        if p.is_null() {
                            return None;
                        }
                        std::mem::transmute::<*const c_void, $ty>(p)
                    }};
                }
                let create = entry!(c"XCreateSimpleWindow", Create);
                let resize = entry!(c"XMoveResizeWindow", Resize);
                let map = entry!(c"XMapWindow", Map);
                let hide = entry!(c"XUnmapWindow", Map);
                let flush = entry!(c"XFlush", Flush);
                let id = create(display, editor, 0, 0, 640, 480, 0, 0, 0);
                flush(display);
                (id != 0).then_some(Self {
                    _library: library,
                    display,
                    editor,
                    id,
                    resize,
                    map,
                    hide,
                    flush,
                })
            }
        }

        pub fn setting(&self) -> String {
            format!("QUARRY_X11={} {}", self.id, self.editor)
        }

        pub fn show(&self, rect: Option<[i32; 4]>) {
            unsafe {
                if let Some([x, y, w, h]) = rect {
                    (self.resize)(self.display, self.id, x, y, w as u32, h as u32);
                    (self.map)(self.display, self.id);
                } else {
                    (self.hide)(self.display, self.id);
                }
                (self.flush)(self.display);
            }
        }
    }
}
