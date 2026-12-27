use crate::window::{Answer, Want};
use std::ffi::{OsStr, OsString, c_void};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

type Raw = *mut c_void;

#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);

const OPENER: Guid = Guid(
    0xdc1c_5a9c,
    0xe88a,
    0x4dde,
    [0xa5, 0xa1, 0x60, 0xf8, 0x2a, 0x20, 0xae, 0xf7],
);
const OPENS: Guid = Guid(
    0xd57c_7288,
    0xd4ad,
    0x4768,
    [0xbe, 0x02, 0x9d, 0x96, 0x95, 0x32, 0xd9, 0x60],
);
const SAVER: Guid = Guid(
    0xc0b4_e2f3,
    0xba21,
    0x4773,
    [0x8d, 0xba, 0x33, 0x5e, 0xc9, 0x46, 0xeb, 0x8b],
);
const SAVES: Guid = Guid(
    0x84bc_cd23,
    0x5fde,
    0x4cdb,
    [0xae, 0xa4, 0xaf, 0x64, 0xb8, 0x3d, 0x78, 0xab],
);
const ITEM: Guid = Guid(
    0x4382_6d1e,
    0xe718,
    0x42ee,
    [0xbc, 0x55, 0xa1, 0xe2, 0x61, 0xc3, 0x7b, 0xfe],
);

const ONE_THREAD: u32 = 2;
const IN_PROCESS: u32 = 1;
const CANCELLED: u32 = 0x8007_04c7;

const KEEP_FOLDER: u32 = 0x8;
const FOLDERS: u32 = 0x20;
const REAL_FILES: u32 = 0x40;
const MANY: u32 = 0x200;
const WHOLE_PATH: u32 = 0x8005_8000;

const RELEASE: usize = 2;
const SHOW: usize = 3;
const SET_KINDS: usize = 4;
const SET_OPTIONS: usize = 9;
const GET_OPTIONS: usize = 10;
const SET_FOLDER: usize = 12;
const SET_NAME: usize = 15;
const GET_RESULT: usize = 20;
const GET_RESULTS: usize = 27;
const ITEM_NAME: usize = 5;
const LIST_COUNT: usize = 7;
const LIST_ITEM: usize = 8;

unsafe extern "system" {
    fn CoInitializeEx(none: Raw, how: u32) -> i32;
    fn CoUninitialize();
    fn CoCreateInstance(
        class: *const Guid,
        outer: Raw,
        how: u32,
        kind: *const Guid,
        out: *mut Raw,
    ) -> i32;
    fn CoTaskMemFree(p: Raw);
    fn SHCreateItemFromParsingName(
        path: *const u16,
        context: Raw,
        kind: *const Guid,
        out: *mut Raw,
    ) -> i32;
}

struct Com(Raw);

impl Com {
    fn of(make: impl FnOnce(*mut Raw) -> i32) -> Option<Com> {
        let mut raw = null_mut();
        (make(&mut raw) >= 0 && !raw.is_null()).then_some(Com(raw))
    }

    unsafe fn slot(&self, at: usize) -> *const c_void {
        unsafe { *(*self.0.cast::<*const *const c_void>()).add(at) }
    }

    unsafe fn one<A>(&self, at: usize, a: A) -> i32 {
        type Call<A> = unsafe extern "system" fn(Raw, A) -> i32;
        unsafe {
            let call: Call<A> = std::mem::transmute(self.slot(at));
            call(self.0, a)
        }
    }

    unsafe fn two<A, B>(&self, at: usize, a: A, b: B) -> i32 {
        type Call<A, B> = unsafe extern "system" fn(Raw, A, B) -> i32;
        unsafe {
            let call: Call<A, B> = std::mem::transmute(self.slot(at));
            call(self.0, a, b)
        }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        unsafe {
            let call: unsafe extern "system" fn(Raw) -> u32 =
                std::mem::transmute(self.slot(RELEASE));
            call(self.0);
        }
    }
}

fn wide(words: &OsStr) -> Vec<u16> {
    words.encode_wide().chain([0]).collect()
}

fn pattern(kinds: &str) -> String {
    let one = |kind: &str| match kind {
        "*" => "*.*".to_owned(),
        kind => format!("*.{kind}"),
    };
    kinds.split(';').map(one).collect::<Vec<_>>().join(";")
}

unsafe fn path(item: &Com) -> Option<PathBuf> {
    let mut name: *mut u16 = null_mut();
    unsafe {
        if item.two(ITEM_NAME, WHOLE_PATH, &raw mut name) < 0 || name.is_null() {
            return None;
        }
        let long = (0..).take_while(|i| *name.add(*i) != 0).count();
        let path = OsString::from_wide(std::slice::from_raw_parts(name, long));
        CoTaskMemFree(name.cast());
        Some(path.into())
    }
}

unsafe fn show(
    owner: Raw,
    want: Want,
    kinds: &[(&str, &str)],
    at: Option<&Path>,
) -> Option<Vec<Answer>> {
    let save = want == Want::Save;
    let (class, kind) = if save {
        (&SAVER, &SAVES)
    } else {
        (&OPENER, &OPENS)
    };
    let kinds: Vec<[Vec<u16>; 2]> = kinds
        .iter()
        .map(|(name, kinds)| [wide(name.as_ref()), wide(pattern(kinds).as_ref())])
        .collect();
    let filters: Vec<[*const u16; 2]> = kinds
        .iter()
        .map(|pair| pair.each_ref().map(|v| v.as_ptr()))
        .collect();
    let (folder, file) = match at {
        Some(path) if save => (path.parent(), path.file_name()),
        folder => (folder, None),
    };
    unsafe {
        let dialog = Com::of(|out| CoCreateInstance(class, null_mut(), IN_PROCESS, kind, out))?;
        let mut options = 0u32;
        dialog.one(GET_OPTIONS, &raw mut options);
        options |= REAL_FILES | KEEP_FOLDER;
        options |= match want {
            Want::Folder => FOLDERS,
            Want::Many => MANY,
            Want::Open | Want::Save => 0,
        };
        dialog.one(SET_OPTIONS, options);
        if want != Want::Folder && !filters.is_empty() {
            dialog.two(SET_KINDS, filters.len() as u32, filters.as_ptr());
        }
        let folder = folder.and_then(|folder| {
            let name = wide(folder.as_os_str());
            Com::of(|out| SHCreateItemFromParsingName(name.as_ptr(), null_mut(), &ITEM, out))
        });
        if let Some(folder) = &folder {
            dialog.one(SET_FOLDER, folder.0);
        }
        if let Some(file) = file {
            dialog.one(SET_NAME, wide(file).as_ptr());
        }
        let end = dialog.one(SHOW, owner);
        if end as u32 == CANCELLED {
            return Some(vec![Answer::Dropped]);
        }
        if end < 0 {
            return None;
        }
        let items: Vec<Com> = if save {
            Com::of(|out| dialog.one(GET_RESULT, out))
                .into_iter()
                .collect()
        } else {
            let list = Com::of(|out| dialog.one(GET_RESULTS, out))?;
            let mut count = 0u32;
            list.one(LIST_COUNT, &raw mut count);
            (0..count)
                .filter_map(|i| Com::of(|out| list.two(LIST_ITEM, i, out)))
                .collect()
        };
        let mut paths = items.iter().filter_map(|item| path(item));
        let first = paths.next().map_or(Answer::Dropped, Answer::Chosen);
        Some(paths.map(Answer::More).chain([first]).collect())
    }
}

pub fn ask(
    owner: *mut c_void,
    want: Want,
    kinds: &[(&str, &str)],
    at: Option<&Path>,
) -> Option<Vec<Answer>> {
    unsafe {
        let ready = CoInitializeEx(null_mut(), ONE_THREAD) >= 0;
        let found = show(owner, want, kinds, at);
        if ready {
            CoUninitialize();
        }
        found
    }
}
