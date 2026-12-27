use crate::site::{AGENT, ANSWER_MAX, Answer, Ask, BEAT, Body, LONG, SHORT};
use std::ffi::c_void;
use std::fs::File;
use std::io::Read;
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread::{sleep, spawn};
use std::time::{Duration, Instant};

const DEFAULT_PROXY: u32 = 0;
const NO_PROXY: u32 = 1;
const AUTOMATIC_PROXY: u32 = 4;
const SECURE: u32 = 0x0080_0000;
const DISABLE_FEATURE: u32 = 63;
const NO_COOKIES_REDIRECTS_OR_LOGINS: u32 = 7;
const SECURE_PROTOCOLS: u32 = 84;
const TLS_1_2: u32 = 0x800;
const TLS_1_3: u32 = 0x2000;
const STATUS_AS_NUMBER: u32 = 0x2000_0013;
const SECURE_CHANNEL_ERROR: i32 = 12_157;
const SECURE_FAILURE: i32 = 12_175;
const WINDOWS_7: (u32, u32) = (6, 1);
const CONNECT_MS: i32 = 15_000;
const SILENT_MS: i32 = 60_000;
const PIECE: usize = 65_536;

static TOO_OLD: AtomicBool = AtomicBool::new(false);

#[repr(C)]
struct Version {
    size: u32,
    major: u32,
    minor: u32,
    build: u32,
    platform: u32,
    pack: [u16; 128],
}

#[allow(unsafe_code)]
#[link(name = "winhttp")]
unsafe extern "system" {
    fn WinHttpOpen(
        agent: *const u16,
        access: u32,
        proxy: *const u16,
        bypass: *const u16,
        flags: u32,
    ) -> *mut c_void;
    fn WinHttpSetTimeouts(
        session: *mut c_void,
        resolve: i32,
        connect: i32,
        send: i32,
        receive: i32,
    ) -> i32;
    fn WinHttpSetOption(handle: *mut c_void, option: u32, value: *const u32, size: u32) -> i32;
    fn WinHttpConnect(
        session: *mut c_void,
        host: *const u16,
        port: u16,
        reserved: u32,
    ) -> *mut c_void;
    fn WinHttpOpenRequest(
        connection: *mut c_void,
        verb: *const u16,
        path: *const u16,
        version: *const u16,
        referrer: *const u16,
        types: *const *const u16,
        flags: u32,
    ) -> *mut c_void;
    fn WinHttpSendRequest(
        request: *mut c_void,
        headers: *const u16,
        headers_size: u32,
        body: *const u8,
        body_size: u32,
        total: u32,
        context: usize,
    ) -> i32;
    fn WinHttpWriteData(request: *mut c_void, data: *const u8, size: u32, done: *mut u32) -> i32;
    fn WinHttpReceiveResponse(request: *mut c_void, reserved: *mut c_void) -> i32;
    fn WinHttpQueryHeaders(
        request: *mut c_void,
        what: u32,
        name: *const u16,
        out: *mut u32,
        size: *mut u32,
        index: *mut u32,
    ) -> i32;
    fn WinHttpReadData(request: *mut c_void, out: *mut u8, size: u32, done: *mut u32) -> i32;
    fn WinHttpCloseHandle(handle: *mut c_void) -> i32;
}

#[allow(unsafe_code)]
unsafe extern "system" {
    fn RtlGetVersion(out: *mut Version) -> i32;
}

struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Option<Self> {
        (!raw.is_null()).then_some(Self(raw))
    }

    #[allow(unsafe_code)]
    fn set(&self, option: u32, value: u32) -> Option<()> {
        good(unsafe { WinHttpSetOption(self.0, option, &raw const value, 4) })
    }
}

impl Drop for Handle {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn good(done: i32) -> Option<()> {
    (done != 0).then_some(())
}

fn start<T>(list: &[T]) -> *const T {
    if list.is_empty() {
        null()
    } else {
        list.as_ptr()
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub(crate) fn too_old() -> bool {
    TOO_OLD.load(Ordering::Relaxed)
}

#[allow(unsafe_code)]
fn is_vista() -> bool {
    let mut version = Version {
        size: size_of::<Version>() as u32,
        major: 0,
        minor: 0,
        build: 0,
        platform: 0,
        pack: [0; 128],
    };
    let told = unsafe { RtlGetVersion(&raw mut version) } == 0;
    told && (version.major, version.minor) < WINDOWS_7
}

enum Load {
    Words(Vec<u8>),
    File(File, u32),
}

struct Order {
    secure: bool,
    host: Vec<u16>,
    port: u16,
    verb: Vec<u16>,
    path: Vec<u16>,
    headers: Vec<u16>,
    load: Load,
}

impl Order {
    fn new(base: &str, ask: &Ask) -> Option<Self> {
        let (secure, host, port) = match base.strip_prefix("https://") {
            Some(host) => (true, host, 443),
            None => {
                let (host, port) = base.strip_prefix("http://")?.split_once(':')?;
                (false, host, port.parse().ok()?)
            }
        };
        let mut headers = String::new();
        if let Some(ticket) = ask.ticket {
            if !ticket.bytes().all(|b| b.is_ascii_alphanumeric()) {
                return None;
            }
            headers = format!("Authorization: Nextural {ticket}\r\n");
        }
        let load = match ask.body {
            Body::None => Load::Words(Vec::new()),
            Body::Empty => {
                headers += "Content-Type: application/octet-stream\r\n";
                Load::Words(Vec::new())
            }
            Body::Json(text) => {
                headers += "Content-Type: application/json\r\n";
                Load::Words(text.into())
            }
            Body::File(path) => {
                headers += "Content-Type: application/octet-stream\r\n";
                let file = File::open(path).ok()?;
                let size = file.metadata().ok()?.len().try_into().ok()?;
                Load::File(file, size)
            }
        };
        Some(Self {
            secure,
            host: wide(host),
            port,
            verb: wide(ask.method),
            path: wide(ask.path),
            headers: headers.encode_utf16().collect(),
            load,
        })
    }

    #[allow(unsafe_code)]
    fn go(mut self, far: &AtomicU32, stop: &AtomicBool) -> Option<Answer> {
        let agent = wide(AGENT);
        let open =
            |access| Handle::new(unsafe { WinHttpOpen(agent.as_ptr(), access, null(), null(), 0) });
        let session = if self.secure {
            open(AUTOMATIC_PROXY).or_else(|| open(DEFAULT_PROXY))?
        } else {
            open(NO_PROXY)?
        };
        if self.secure {
            let protocols = session
                .set(SECURE_PROTOCOLS, TLS_1_2 | TLS_1_3)
                .or_else(|| session.set(SECURE_PROTOCOLS, TLS_1_2));
            if protocols.is_none() {
                TOO_OLD.store(true, Ordering::Relaxed);
                return None;
            }
        }
        good(unsafe {
            WinHttpSetTimeouts(session.0, CONNECT_MS, CONNECT_MS, SILENT_MS, SILENT_MS)
        })?;
        let connection = unsafe { WinHttpConnect(session.0, self.host.as_ptr(), self.port, 0) };
        let connection = Handle::new(connection)?;
        let request = Handle::new(unsafe {
            WinHttpOpenRequest(
                connection.0,
                self.verb.as_ptr(),
                self.path.as_ptr(),
                null(),
                null(),
                null(),
                if self.secure { SECURE } else { 0 },
            )
        })?;
        request.set(DISABLE_FEATURE, NO_COOKIES_REDIRECTS_OR_LOGINS)?;
        let (words, total) = match &self.load {
            Load::Words(words) => (words.as_slice(), u32::try_from(words.len()).ok()?),
            Load::File(_, size) => (&[][..], *size),
        };
        let sent = unsafe {
            WinHttpSendRequest(
                request.0,
                start(&self.headers),
                self.headers.len() as u32,
                start(words),
                words.len() as u32,
                total,
                0,
            )
        };
        if sent == 0 {
            let why = std::io::Error::last_os_error().raw_os_error();
            if matches!(why, Some(SECURE_FAILURE | SECURE_CHANNEL_ERROR)) && is_vista() {
                TOO_OLD.store(true, Ordering::Relaxed);
            }
            return None;
        }
        if let Load::File(file, size) = &mut self.load {
            write(&request, file, *size, far, stop)?;
        }
        good(unsafe { WinHttpReceiveResponse(request.0, null_mut()) })?;
        let (mut status, mut size) = (0, 4);
        good(unsafe {
            WinHttpQueryHeaders(
                request.0,
                STATUS_AS_NUMBER,
                null(),
                &raw mut status,
                &raw mut size,
                null_mut(),
            )
        })?;
        let mut data = Vec::new();
        let mut piece = [0; 4_096];
        loop {
            let mut n = 0;
            good(unsafe {
                WinHttpReadData(
                    request.0,
                    piece.as_mut_ptr(),
                    piece.len() as u32,
                    &raw mut n,
                )
            })?;
            if n == 0 {
                return Some(Answer::Good(status.try_into().ok()?, data));
            }
            data.extend_from_slice(piece.get(..n as usize)?);
            if data.len() as u64 > ANSWER_MAX {
                return None;
            }
        }
    }
}

#[allow(unsafe_code)]
fn write(
    request: &Handle,
    file: &mut File,
    size: u32,
    far: &AtomicU32,
    stop: &AtomicBool,
) -> Option<()> {
    let (mut left, mut piece) = (size, vec![0; PIECE]);
    while left > 0 {
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        let part = piece.get_mut(..PIECE.min(left as usize))?;
        file.read_exact(part).ok()?;
        let mut at = 0;
        while at < part.len() {
            let (rest, mut n) = (part.get(at..)?, 0);
            good(unsafe {
                WinHttpWriteData(request.0, rest.as_ptr(), rest.len() as u32, &raw mut n)
            })?;
            at += n as usize;
            if n == 0 {
                return None;
            }
        }
        left -= part.len() as u32;
        let done = u64::from(size - left) * 1_000 / u64::from(size);
        far.store(done as u32, Ordering::Relaxed);
    }
    Some(())
}

pub(crate) fn asked(base: &str, ask: &Ask, told: &mut dyn FnMut(f32) -> bool) -> Option<Answer> {
    let order = Order::new(base, ask)?;
    let most = if matches!(ask.body, Body::File(_)) {
        LONG
    } else {
        SHORT
    };
    let far = Arc::new(AtomicU32::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let (seen, end) = (Arc::clone(&far), Arc::clone(&stop));
    let began = Instant::now();
    let work = spawn(move || order.go(&seen, &end));
    while !work.is_finished() {
        let wanted = told(far.load(Ordering::Relaxed) as f32 / 1000.0);
        if !wanted || began.elapsed() > Duration::from_secs(most.into()) {
            stop.store(true, Ordering::Relaxed);
            return (!wanted).then_some(Answer::Stopped);
        }
        sleep(BEAT);
    }
    work.join().ok()?
}
