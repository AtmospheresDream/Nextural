use std::fs::{File, Metadata, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Known {
    pub links: u64,
    volume: u64,
    file: u64,
}

impl Known {
    pub fn name(&self) -> String {
        format!("{:x}-{:x}", self.volume, self.file)
    }
}

pub fn real_path(path: &Path) -> io::Result<PathBuf> {
    let path = path.canonicalize()?;
    let plain = path
        .to_str()
        .and_then(|p| p.strip_prefix(r"\\?\"))
        .filter(|p| !p.starts_with("UNC"))
        .map(PathBuf::from);
    Ok(plain.unwrap_or(path))
}

#[cfg(unix)]
mod own {
    use super::{Command, File, Known, Metadata, OpenOptions, Path};
    use std::fs;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    use std::os::unix::process::CommandExt;

    const NO_FOLLOW: i32 = 0o400_000;
    const LIMIT_DATA: i32 = 2;
    const LIMIT_CORE: i32 = 4;

    #[repr(C)]
    struct Limit {
        now: u64,
        most: u64,
    }

    fn of(meta: &Metadata) -> Known {
        Known {
            links: meta.nlink(),
            volume: meta.dev(),
            file: meta.ino(),
        }
    }

    pub fn known(file: &File) -> Option<Known> {
        file.metadata().ok().map(|m| of(&m))
    }

    pub fn look(path: &Path) -> Option<(Metadata, Known)> {
        let meta = fs::symlink_metadata(path).ok()?;
        let known = of(&meta);
        Some((meta, known))
    }

    pub fn no_follow(options: &mut OpenOptions) -> &mut OpenOptions {
        options.custom_flags(NO_FOLLOW)
    }

    pub fn unseen(command: &mut Command) -> &mut Command {
        command
    }

    pub fn own_group(command: &mut Command) -> &mut Command {
        command.process_group(0)
    }

    #[allow(unsafe_code)]
    fn limit(kind: i32, most: u64) -> bool {
        unsafe extern "C" {
            fn setrlimit(kind: i32, limit: *const Limit) -> i32;
        }
        let wanted = Limit { now: most, most };
        unsafe { setrlimit(kind, &raw const wanted) == 0 }
    }

    pub fn limit_memory(most: usize) -> bool {
        limit(LIMIT_CORE, 0) && limit(LIMIT_DATA, most as u64)
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod hidden;
#[cfg(windows)]
pub use hidden::Game;

#[cfg(windows)]
mod own {
    use super::Game;
    use super::{Command, File, Known, Metadata, OpenOptions, Path};
    use std::ffi::c_void;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use std::os::windows::process::CommandExt;
    use std::ptr::null;

    const LOOK_ONLY: u32 = 0x80;
    const BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const NEW_PROCESS_GROUP: u32 = 0x200;
    const NO_WINDOW: u32 = 0x0800_0000;
    const SHARING_VIOLATION: i32 = 32;
    const EXTENDED_LIMITS: i32 = 9;
    const LIMIT_PROCESS_MEMORY: u32 = 0x100;
    const LIMIT_KILL_ON_CLOSE: u32 = 0x2000;

    #[repr(C)]
    #[derive(Default)]
    struct Limits {
        times: [i64; 2],
        flags: u32,
        working_set: [usize; 2],
        processes: u32,
        affinity: usize,
        classes: [u32; 2],
        counters: [u64; 6],
        process_memory: usize,
        job_memory: usize,
        peaks: [usize; 2],
    }

    #[allow(unsafe_code)]
    unsafe extern "system" {
        fn GetFileInformationByHandle(file: *mut c_void, info: *mut [u32; 13]) -> i32;
        fn CreateJobObjectW(security: *const c_void, name: *const u16) -> *mut c_void;
        fn SetInformationJobObject(
            job: *mut c_void,
            kind: i32,
            info: *const Limits,
            size: u32,
        ) -> i32;
        fn AssignProcessToJobObject(job: *mut c_void, process: *mut c_void) -> i32;
        fn GetCurrentProcess() -> *mut c_void;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    #[allow(unsafe_code)]
    pub fn known(file: &File) -> Option<Known> {
        let mut info = [0; 13];
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &raw mut info) } == 0 {
            return None;
        }
        let [.., volume, _, _, links, high, low] = info;
        Some(Known {
            links: links.into(),
            volume: volume.into(),
            file: u64::from(high) << 32 | u64::from(low),
        })
    }

    pub fn look(path: &Path) -> Option<(Metadata, Known)> {
        let file = OpenOptions::new()
            .access_mode(LOOK_ONLY)
            .custom_flags(BACKUP_SEMANTICS | OPEN_REPARSE_POINT)
            .open(path)
            .ok()?;
        Some((file.metadata().ok()?, known(&file)?))
    }

    pub fn no_follow(options: &mut OpenOptions) -> &mut OpenOptions {
        options.custom_flags(OPEN_REPARSE_POINT)
    }

    pub fn unseen(command: &mut Command) -> &mut Command {
        command.creation_flags(NO_WINDOW)
    }

    pub fn own_group(command: &mut Command) -> &mut Command {
        command.creation_flags(NEW_PROCESS_GROUP)
    }

    pub struct Leash(*mut c_void);

    impl Drop for Leash {
        #[allow(unsafe_code)]
        fn drop(&mut self) {
            unsafe { CloseHandle(self.0) };
        }
    }

    #[allow(unsafe_code)]
    fn job(limits: &Limits, process: *mut c_void) -> Option<Leash> {
        let size = u32::try_from(size_of::<Limits>()).ok()?;
        let job = unsafe { CreateJobObjectW(null(), null()) };
        if job.is_null() {
            return None;
        }
        let leash = Leash(job);
        let done = unsafe {
            SetInformationJobObject(job, EXTENDED_LIMITS, limits, size) != 0
                && AssignProcessToJobObject(job, process) != 0
        };
        done.then_some(leash)
    }

    pub fn leash(child: &Game) -> Option<Leash> {
        let limits = Limits {
            flags: LIMIT_KILL_ON_CLOSE,
            ..Limits::default()
        };
        job(&limits, child.as_raw_handle())
    }

    #[allow(unsafe_code)]
    pub fn limit_memory(most: usize) -> bool {
        let limits = Limits {
            flags: LIMIT_PROCESS_MEMORY,
            process_memory: most,
            ..Limits::default()
        };
        let leash = job(&limits, unsafe { GetCurrentProcess() });
        let limited = leash.is_some();
        std::mem::forget(leash);
        limited
    }

    pub fn game_open(game: &Path) -> bool {
        let opened = OpenOptions::new().write(true).open(game.join("Zortch.exe"));
        opened.is_err_and(|e| e.raw_os_error() == Some(SHARING_VIOLATION))
    }

    pub fn marked(_: &str) -> Vec<i32> {
        Vec::new()
    }

    pub fn stop(_: &str, child: Option<&mut Game>) {
        let _ = child.map(Game::kill);
    }
}

pub use own::*;
