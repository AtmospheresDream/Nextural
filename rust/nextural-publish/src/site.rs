use crate::Fault;
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

pub(crate) const ANSWER_MAX: u64 = 65_536;
pub(crate) const SHORT: u32 = 60;
pub(crate) const LONG: u32 = 1_260;
pub(crate) const BEAT: Duration = Duration::from_millis(50);
pub(crate) const AGENT: &str = concat!("nextural-publish/", env!("CARGO_PKG_VERSION"));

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
    Empty,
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

impl Site {
    pub(crate) fn ask(&self, ask: &Ask, told: &mut dyn FnMut(f32) -> bool) -> Answer {
        #[cfg(unix)]
        use crate::curl::asked;
        #[cfg(windows)]
        use crate::winhttp::asked;
        asked(&self.0, ask, told).unwrap_or(Answer::Lost)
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
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc::{Receiver, channel};
    use std::thread::{sleep, spawn};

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

    fn serve() -> (Site, Receiver<(String, Vec<u8>)>) {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let site = Site::local(&format!("http://{}", door.local_addr().unwrap())).unwrap();
        let (tell, told) = channel();
        spawn(move || {
            while let Ok((visitor, _)) = door.accept() {
                let mut from = BufReader::new(visitor);
                let (mut head, mut size) = (String::new(), 0);
                while !head.ends_with("\r\n\r\n") && from.read_line(&mut head).unwrap() > 0 {}
                for line in head.lines() {
                    if let Some((name, value)) = line.split_once(": ")
                        && name.eq_ignore_ascii_case("content-length")
                    {
                        size = value.parse().unwrap();
                    }
                }
                let mut body = vec![0; size];
                if from.read_exact(&mut body).is_err() {
                    let _ = tell.send(("cut".into(), Vec::new()));
                    continue;
                }
                let (state, answer) = match head.split(' ').nth(1).unwrap() {
                    "/moved" => ("302 Found\r\nLocation: /echo", Vec::new()),
                    "/most" => ("200 OK", vec![b'a'; 60_000]),
                    "/more" => ("200 OK", vec![b'a'; ANSWER_MAX as usize + 1]),
                    "/slow" => {
                        sleep(Duration::from_secs(3));
                        ("200 OK", Vec::new())
                    }
                    _ => ("201 Created", body.clone()),
                };
                let _ = tell.send((head, body));
                let head = format!(
                    "HTTP/1.1 {state}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    answer.len()
                );
                let _ = from
                    .get_mut()
                    .write_all(&[head.as_bytes(), &answer].concat());
            }
        });
        (site, told)
    }

    fn ask<'a>(method: &'a str, path: &'a str, body: Body<'a>) -> Ask<'a> {
        Ask {
            method,
            path,
            ticket: Some("0123abcd"),
            body,
        }
    }

    #[test]
    fn what_goes_out_and_comes_back_is_the_same_on_every_system() {
        let (site, told) = serve();
        let words = "{\"a\":\"\\\"\\n\u{e4}\"}";
        let answer = site.ask(&ask("POST", "/echo", Body::Json(words)), &mut |_| true);
        assert!(matches!(answer, Answer::Good(201, body) if body == words.as_bytes()));
        let head = told.recv().unwrap().0;
        assert!(head.starts_with("POST /echo HTTP/1.1\r\n"), "{head}");
        assert!(head.contains("\r\nAuthorization: Nextural 0123abcd\r\n"));
        assert!(head.contains("\r\nContent-Type: application/json\r\n"));
        assert!(head.contains(&format!("\r\nUser-Agent: {AGENT}\r\n")));

        let answer = site.ask(&ask("POST", "/echo", Body::None), &mut |_| true);
        assert!(matches!(answer, Answer::Good(201, body) if body.is_empty()));
        let head = told.recv().unwrap().0;
        assert!(head.contains("\r\nContent-Length: 0\r\n") && !head.contains("Content-Type"));

        let get = |path| site.ask(&ask("GET", path, Body::None), &mut |_| true);
        assert!(matches!(get("/moved"), Answer::Good(302, _)));
        assert!(matches!(get("/most"), Answer::Good(200, body) if body.len() == 60_000));
        assert!(matches!(get("/more"), Answer::Lost));
        assert_eq!(site.get("/none"), None);
        let head = told.iter().nth(3).unwrap().0;
        assert!(head.starts_with("GET /none ") && !head.contains("Authorization"));
        let nobody = Site::local("http://127.0.0.1:1").unwrap();
        let answer = nobody.ask(&ask("GET", "/", Body::None), &mut |_| true);
        assert!(matches!(answer, Answer::Lost));
    }

    #[test]
    fn a_file_goes_out_whole_and_can_be_stopped() {
        let (site, told) = serve();
        let path = std::env::temp_dir().join(format!("nx-site-{}", std::process::id()));
        let data: Vec<u8> = (0..3_000_000u32).map(|n| (n * 7 % 251) as u8).collect();
        std::fs::write(&path, &data).unwrap();
        let put = ask("PUT", "/slow", Body::File(&path));
        let mut far = 0.0;
        let answer = site.ask(&put, &mut |part| {
            far = part;
            true
        });
        assert!(matches!(answer, Answer::Good(200, _)) && far > 0.9, "{far}");
        let (head, body) = told.recv().unwrap();
        assert!(body == data && head.contains("\r\nContent-Type: application/octet-stream\r\n"));

        let answer = site.ask(&ask("PUT", "/echo", Body::Empty), &mut |_| true);
        assert!(matches!(answer, Answer::Good(201, body) if body.is_empty()));
        let head = told.recv().unwrap().0;
        assert!(head.contains("\r\nContent-Type: application/octet-stream\r\n"));
        assert!(head.contains("\r\nContent-Length: 0\r\n"));

        let began = std::time::Instant::now();
        let answer = site.ask(&put, &mut |_| false);
        assert!(matches!(answer, Answer::Stopped) && began.elapsed().as_secs() < 2);
        let _ = std::fs::remove_file(&path);
    }
}
