use crate::site::Site;
use nxparse::crypto::ct_equal;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::thread::sleep;
use std::time::{Duration, Instant};

const HEAD_MAX: usize = 8_192;
const WRONG_MAX: u32 = 20;
const SLOW: Duration = Duration::from_secs(2);
const LETTERS: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

#[cfg(unix)]
pub(crate) fn random(out: &mut [u8]) -> std::io::Result<()> {
    std::fs::File::open("/dev/urandom")?.read_exact(out)
}

#[cfg(windows)]
#[allow(unsafe_code)]
pub(crate) fn random(out: &mut [u8]) -> std::io::Result<()> {
    #[link(name = "bcrypt")]
    unsafe extern "system" {
        fn BCryptGenRandom(kind: *const u8, out: *mut u8, size: u32, flags: u32) -> i32;
    }
    let size = u32::try_from(out.len()).map_err(|_| std::io::ErrorKind::InvalidInput)?;
    match unsafe { BCryptGenRandom(std::ptr::null(), out.as_mut_ptr(), size, 2) } {
        0 => Ok(()),
        _ => Err(std::io::ErrorKind::Other.into()),
    }
}

#[cfg(unix)]
pub(crate) fn show(address: &str) {
    use std::process::{Command, Stdio};
    let started = Command::new("/usr/bin/xdg-open")
        .arg(address)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    if let Ok(mut child) = started {
        std::thread::spawn(move || child.wait());
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
pub(crate) fn show(address: &str) {
    use std::ffi::c_void;
    use std::ptr::null;
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            window: *const c_void,
            verb: *const u16,
            file: *const u16,
            words: *const u16,
            folder: *const u16,
            show: i32,
        ) -> *mut c_void;
    }
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<_>>();
    let (verb, address) = (wide("open"), wide(address));
    unsafe { ShellExecuteW(null(), verb.as_ptr(), address.as_ptr(), null(), null(), 1) };
}

pub(crate) struct Door {
    port: TcpListener,
    host: String,
    state: String,
    done: String,
}

impl Door {
    pub(crate) fn open(site: &Site, state: &str) -> std::io::Result<Self> {
        let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        port.set_nonblocking(true)?;
        Ok(Self {
            host: format!("127.0.0.1:{}", port.local_addr()?.port()),
            port,
            state: state.into(),
            done: site.page("/account/send/done"),
        })
    }

    pub(crate) fn number(&self) -> &str {
        self.host.rsplit(':').next().unwrap_or_default()
    }

    pub(crate) fn wait(&self, time: Duration, go_on: impl Fn() -> bool) -> Option<String> {
        let until = Instant::now() + time;
        let mut wrong = 0;
        while wrong < WRONG_MAX && Instant::now() < until && go_on() {
            match self.port.accept() {
                Ok((visitor, _)) => match self.answer(visitor) {
                    Some(code) => return Some(code),
                    None => wrong += 1,
                },
                Err(_) => sleep(Duration::from_millis(50)),
            }
        }
        None
    }

    fn answer(&self, mut visitor: TcpStream) -> Option<String> {
        visitor.set_nonblocking(false).ok()?;
        visitor.set_read_timeout(Some(SLOW)).ok()?;
        visitor.set_write_timeout(Some(SLOW)).ok()?;
        let code = head(&mut visitor).and_then(|head| self.code(&head));
        let answer = match code {
            Some(_) => format!(
                "HTTP/1.1 303 See Other\r\nLocation: {}\r\nCache-Control: no-store\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                self.done
            ),
            None => {
                "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into()
            }
        };
        let _ = visitor.write_all(answer.as_bytes());
        code
    }

    fn code(&self, head: &str) -> Option<String> {
        let mut lines = head.split("\r\n");
        let asked = lines.next()?.strip_prefix("GET /link?code=")?;
        let (code, rest) = asked.split_once("&state=")?;
        let state = rest.strip_suffix(" HTTP/1.1")?;
        let mut hosts = lines.filter_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.eq_ignore_ascii_case("host").then_some(value.trim())
        });
        let right = hosts.next() == Some(&self.host)
            && hosts.next().is_none()
            && ct_equal(state.as_bytes(), self.state.as_bytes())
            && code.len() == 8
            && code.bytes().all(|b| LETTERS.contains(&b));
        right.then(|| code.into())
    }
}

fn head(visitor: &mut TcpStream) -> Option<String> {
    let until = Instant::now() + SLOW;
    let (mut data, mut part) = (Vec::new(), [0; 1_024]);
    while !data.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = visitor.read(&mut part).ok().filter(|n| *n > 0)?;
        data.extend(part.iter().take(n));
        if data.len() > HEAD_MAX || Instant::now() > until {
            return None;
        }
    }
    String::from_utf8(data).ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn say(door: &Door, text: &str) -> String {
        let mut visitor = TcpStream::connect(&door.host).unwrap();
        visitor.write_all(text.as_bytes()).unwrap();
        let mut answer = String::new();
        let _ = visitor.read_to_string(&mut answer);
        answer
    }

    #[test]
    fn only_the_right_state_opens_the_door() {
        let site = Site::local("http://127.0.0.1:8787").unwrap();
        let door = Door::open(&site, "00ff").unwrap();
        let host = format!("Host: {}\r\n", door.host);
        let good = format!("GET /link?code=ABCD2345&state=00ff HTTP/1.1\r\n{host}\r\n");
        std::thread::scope(|scope| {
            let waiting = scope.spawn(|| door.wait(Duration::from_secs(20), || true));
            for wrong in [
                good.replace("00ff", "00fe"),
                good.replace("ABCD2345", "ABCD234"),
                good.replace("ABCD2345", "ABCDU345"),
                good.replace("GET", "POST"),
                good.replace("/link", "/other"),
                good.replace(&host, "Host: example.com\r\n"),
                good.replace(&host, &host.repeat(2)),
                good.replace(&host, ""),
                good.replace("&state", "&x=1&state"),
                "\u{0}\r\n\r\n".into(),
            ] {
                assert!(say(&door, &wrong).starts_with("HTTP/1.1 404 "), "{wrong}");
            }
            let answer = say(&door, &good);
            assert!(answer.contains("Location: http://127.0.0.1:8787/account/send/done\r\n"));
            assert_eq!(waiting.join().unwrap().as_deref(), Some("ABCD2345"));
        });
        std::thread::scope(|scope| {
            let waiting = scope.spawn(|| door.wait(Duration::from_secs(20), || true));
            for _ in 0..WRONG_MAX {
                say(&door, "GET / HTTP/1.1\r\n\r\n");
            }
            assert_eq!(waiting.join().unwrap(), None);
        });
    }
}
