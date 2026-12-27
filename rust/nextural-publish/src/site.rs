use crate::Fault;
use serde_json::Value;
use std::fmt::Write as _;
use std::io::{Read, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread::{sleep, spawn};
use std::time::Duration;

const ANSWER_MAX: u64 = 65_536;
const SHORT: u32 = 60;
const LONG: u32 = 1_260;
const BEAT: Duration = Duration::from_millis(50);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site(String);

impl Default for Site {
    fn default() -> Self {
        Self("https://nextural.dev".into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    Owner,
    All,
    None,
}

impl Site {
    pub fn local(address: &str) -> Result<Self, Fault> {
        address
            .strip_prefix("http://127.0.0.1:")
            .filter(|port| port.parse::<u16>().is_ok_and(|n| n.to_string() == **port))
            .map(|_| Self(address.into()))
            .ok_or_else(|| {
                Fault::new(
                    "site",
                    "Only http://127.0.0.1:PORT can stand in for nextural.dev.",
                )
            })
    }

    pub fn page(&self, path: &str) -> String {
        format!("{}{path}", self.0)
    }
}

pub(crate) enum Body<'a> {
    None,
    Json(&'a str),
    File(&'a Path),
}

pub(crate) struct Ask<'a> {
    pub method: &'a str,
    pub path: &'a str,
    pub ticket: Option<&'a str>,
    pub body: Body<'a>,
}

pub(crate) enum Answer {
    Good(u16, Vec<u8>),
    Lost,
    Stopped,
}

fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '\\' | '"' => out.extend(['\\', c]),
            '\n' => out += "\\n",
            '\r' => out += "\\r",
            _ => out.push(c),
        }
    }
    out + "\""
}

fn curl() -> PathBuf {
    if cfg!(windows) {
        let system = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        Path::new(&system).join(r"System32\curl.exe")
    } else {
        "/usr/bin/curl".into()
    }
}

fn percent(told: &[u8]) -> Option<f32> {
    let text = String::from_utf8_lossy(told);
    let before = text.rsplit_once('%')?.0;
    let number = before.rsplit(|c: char| !c.is_ascii_digit() && c != '.');
    number.into_iter().next()?.parse().ok()
}

impl Site {
    fn orders(&self, ask: &Ask) -> String {
        let mut text = String::from("proto = \"");
        text += if self.0.starts_with("https:") {
            "=https\"\ntlsv1.2\n"
        } else {
            "=http\"\nnoproxy = \"*\"\n"
        };
        let mut line = |key: &str, value: &str| {
            let _ = writeln!(text, "{key} = {}", quoted(value));
        };
        line("url", &self.page(ask.path));
        line("request", ask.method);
        line("write-out", "\\n%{http_code}");
        line("connect-timeout", "15");
        line("speed-limit", "1");
        line("speed-time", "60");
        line(
            "user-agent",
            concat!("nextural-publish/", env!("CARGO_PKG_VERSION")),
        );
        if let Some(ticket) = ask.ticket {
            line("header", &format!("Authorization: Nextural {ticket}"));
        }
        let most = match ask.body {
            Body::File(path) => {
                line("header", "Content-Type: application/octet-stream");
                line("header", "Expect:");
                line("upload-file", &path.to_string_lossy());
                LONG
            }
            Body::Json(body) => {
                line("header", "Content-Type: application/json");
                line("data-raw", body);
                SHORT
            }
            Body::None if ask.method == "POST" => {
                line("header", "Content-Type:");
                line("data-raw", "");
                SHORT
            }
            Body::None => SHORT,
        };
        line("max-time", &most.to_string());
        text + "globoff\n"
    }

    pub(crate) fn ask(&self, ask: &Ask, told: &mut dyn FnMut(f32) -> bool) -> Answer {
        self.asked(ask, told).unwrap_or(Answer::Lost)
    }

    fn asked(&self, ask: &Ask, told: &mut dyn FnMut(f32) -> bool) -> Option<Answer> {
        let look = if matches!(ask.body, Body::File(_)) {
            "--progress-bar"
        } else {
            "--silent"
        };
        let mut child = nxrun::system::unseen(&mut Command::new(curl()))
            .args(["--disable", look, "--config", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .ok()?;
        let written = child
            .stdin
            .take()
            .map(|mut to| to.write_all(self.orders(ask).as_bytes()));
        let (out, said) = (child.stdout.take()?, child.stderr.take()?);
        let answer = spawn(move || {
            let mut data = Vec::new();
            let whole = out.take(ANSWER_MAX + 1).read_to_end(&mut data).is_ok();
            data = if whole { data } else { Vec::new() };
            data
        });
        let done = Arc::new(AtomicU32::new(0));
        let far = Arc::clone(&done);
        spawn(move || {
            let (mut said, mut part) = (said, [0; 512]);
            while let Ok(n @ 1..) = said.read(&mut part) {
                if let Some(now) = part.get(..n).and_then(percent) {
                    far.store((now * 10.0) as u32, Ordering::Relaxed);
                }
            }
        });
        let status = loop {
            if let Some(status) = child.try_wait().ok()? {
                break status;
            }
            if !told(done.load(Ordering::Relaxed) as f32 / 1000.0) {
                let _ = child.kill();
                let _ = child.wait();
                return Some(Answer::Stopped);
            }
            sleep(BEAT);
        };
        let data = answer.join().ok()?;
        written?.ok()?;
        if !status.success() || data.len() as u64 > ANSWER_MAX {
            return None;
        }
        let end = data.iter().rposition(|b| *b == b'\n')?;
        let (body, code) = data.split_at(end);
        let code = std::str::from_utf8(code).ok()?.trim().parse().ok()?;
        Some(Answer::Good(code, body.to_vec()))
    }

    pub(crate) fn get(&self, path: &str) -> Option<(u16, Value)> {
        let ask = Ask {
            method: "GET",
            path,
            ticket: None,
            body: Body::None,
        };
        match self.ask(&ask, &mut |_| true) {
            Answer::Good(status, body) => Some((status, serde_json::from_slice(&body).ok()?)),
            _ => None,
        }
    }
}

pub fn open(site: &Site) -> Result<Open, Fault> {
    let answer = site.get("/api/send/v1/open");
    let word = answer.as_ref().filter(|(status, _)| *status == 200);
    let word = word.and_then(|(_, body)| body.get("open")?.as_str());
    match word {
        Some("owner") => Ok(Open::Owner),
        Some("all") => Ok(Open::All),
        Some("none") => Ok(Open::None),
        _ if answer.as_ref().is_some_and(|(status, _)| *status == 404) => Ok(Open::None),
        _ => Err(Fault::offline()),
    }
}

pub fn public(site: &Site, id: &str, version: &str) -> Result<bool, Fault> {
    for list in ["open/mods", "mods"] {
        match site.get(&format!("/api/v1/{list}/{id}")) {
            Some((200, body)) => {
                let releases = body.pointer("/mod/releases").and_then(Value::as_array);
                let mut releases = releases.ok_or_else(Fault::offline)?.iter();
                if releases.any(|r| r.get("version").and_then(Value::as_str) == Some(version)) {
                    return Ok(true);
                }
            }
            Some((404, _)) => {}
            _ => return Err(Fault::offline()),
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_computer_stands_in_for_the_site() {
        assert!(Site::local("http://127.0.0.1:8787").is_ok());
        for wrong in [
            "https://127.0.0.1:8787",
            "http://127.0.0.1",
            "http://127.0.0.1:",
            "http://127.0.0.1:0x10",
            "http://127.0.0.1:80@example.com",
            "http://127.0.0.1:8787/",
            "http://localhost:8787",
        ] {
            assert!(Site::local(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn orders_for_curl_keep_foreign_words_inside_their_quotes() {
        let ask = Ask {
            method: "POST",
            path: "/x",
            ticket: Some("ab"),
            body: Body::Json("{\"a\":\"\\\"\nurl = b\"}"),
        };
        let text = Site::default().orders(&ask);
        assert!(text.contains("proto = \"=https\"\ntlsv1.2\n"));
        assert!(
            text.contains("data-raw = \"{\\\"a\\\":\\\"\\\\\\\""),
            "{text}"
        );
        assert_eq!(percent(b"\r####      7.1%\r#####   12.5%"), Some(12.5));
        assert_eq!(percent(b"curl: (7) no"), None);
    }
}
