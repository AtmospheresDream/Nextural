use std::ffi::{OsStr, c_void};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use std::process::{Child, ChildStderr, Command};
use std::ptr::{null, null_mut};
use std::time::Duration;

#[repr(C)]
#[derive(Default)]
struct Startup {
    size: u32,
    reserved: *mut u16,
    desktop: *mut u16,
    title: *mut u16,
    position: [u32; 2],
    size_pixels: [u32; 2],
    size_chars: [u32; 2],
    fill: u32,
    flags: u32,
    show: u16,
    extra_size: u16,
    extra: *mut u8,
    streams: [RawHandle; 3],
}

#[repr(C)]
#[derive(Default)]
struct Info {
    process: RawHandle,
    thread: RawHandle,
    pid: u32,
    tid: u32,
}

unsafe extern "system" {
    fn CreateProcessW(
        app: *const u16,
        args: *mut u16,
        process: *const c_void,
        thread: *const c_void,
        inherit: i32,
        flags: u32,
        environment: *const u16,
        cwd: *const u16,
        startup: *const Startup,
        info: *mut Info,
    ) -> i32;
    fn WaitForSingleObject(handle: RawHandle, timeout: u32) -> u32;
    fn TerminateProcess(handle: RawHandle, code: u32) -> i32;
    fn EnumThreadWindows(
        thread: u32,
        visit: unsafe extern "system" fn(RawHandle, isize) -> i32,
        data: isize,
    ) -> i32;
    fn GetClassNameA(window: RawHandle, name: *mut u8, size: i32) -> i32;
    fn SetParent(window: RawHandle, parent: RawHandle) -> RawHandle;
}

unsafe extern "system" fn attach(window: RawHandle, pane: isize) -> i32 {
    let mut name = [0; 11];
    unsafe {
        if GetClassNameA(window, name.as_mut_ptr(), 11) == 10 && &name == b"xwinWindow\0" {
            SetParent(window, pane as RawHandle);
        }
    }
    1
}

fn loading(thread: u32, handle: OwnedHandle, folder: std::path::PathBuf, pane: isize) {
    let ready = folder.join("mods/test_view.txt");
    for _ in 0..1500 {
        if ready.exists() || unsafe { WaitForSingleObject(handle.as_raw_handle(), 0) } != 258 {
            break;
        }
        unsafe { EnumThreadWindows(thread, attach, pane) };
        std::thread::sleep(Duration::from_millis(8));
    }
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

fn environment(command: &Command) -> Vec<u16> {
    let mut vars: Vec<_> = std::env::vars_os().collect();
    for (name, value) in command.get_envs() {
        vars.retain(|(key, _)| !key.eq_ignore_ascii_case(name));
        if let Some(value) = value {
            vars.push((name.into(), value.into()));
        }
    }
    vars.sort_by_cached_key(|(name, _)| name.to_ascii_uppercase());
    let mut block = vec![];
    for (key, value) in vars {
        block.extend(key.encode_wide());
        block.push(u16::from(b'='));
        block.extend(wide(&value));
    }
    block.push(0);
    block
}

pub enum Game {
    Normal(Child),
    Hidden(OwnedHandle),
}

impl Game {
    pub fn start(command: &mut Command) -> io::Result<(Self, Option<ChildStderr>)> {
        let pane = command
            .get_envs()
            .find(|(key, _)| *key == "QUARRY_WIN32")
            .and_then(|(_, value)| value?.to_str()?.parse::<isize>().ok());
        let Some(pane) = pane.filter(|_| command.get_args().next().is_none()) else {
            let mut child = command.spawn()?;
            let errors = child.stderr.take();
            return Ok((Self::Normal(child), errors));
        };
        let program = wide(command.get_program());
        let folder = command
            .get_current_dir()
            .ok_or(io::ErrorKind::InvalidInput)?;
        let cwd = wide(folder.as_os_str());
        let block = environment(command);
        let startup = Startup {
            size: size_of::<Startup>() as u32,
            flags: 1,
            show: 0,
            ..Startup::default()
        };
        let mut info = Info::default();
        let launched = unsafe {
            CreateProcessW(
                program.as_ptr(),
                null_mut(),
                null(),
                null(),
                0,
                0x400 | 0x200,
                block.as_ptr(),
                cwd.as_ptr(),
                &startup,
                &mut info,
            )
        };
        if launched == 0 {
            return Err(io::Error::last_os_error());
        }
        let thread = unsafe { OwnedHandle::from_raw_handle(info.thread) };
        let path = folder.to_owned();
        let _ = std::thread::Builder::new().spawn(move || loading(info.tid, thread, path, pane));
        Ok((
            Self::Hidden(unsafe { OwnedHandle::from_raw_handle(info.process) }),
            None,
        ))
    }

    pub fn try_wait(&mut self) -> io::Result<Option<()>> {
        match unsafe { WaitForSingleObject(self.as_raw_handle(), 0) } {
            0 => Ok(Some(())),
            258 => Ok(None),
            _ => Err(io::Error::last_os_error()),
        }
    }

    pub fn kill(&mut self) -> io::Result<()> {
        if unsafe { TerminateProcess(self.as_raw_handle(), 1) } == 0 {
            return Err(io::Error::last_os_error());
        }
        self.wait()
    }

    pub fn wait(&mut self) -> io::Result<()> {
        if unsafe { WaitForSingleObject(self.as_raw_handle(), u32::MAX) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

impl AsRawHandle for Game {
    fn as_raw_handle(&self) -> RawHandle {
        match self {
            Game::Normal(child) => child.as_raw_handle(),
            Game::Hidden(handle) => handle.as_raw_handle(),
        }
    }
}
