use crate::browser::{Door, random, show};
use crate::folder::shown;
use crate::site::{Answer, Ask, Body, Open, Site, open};
use crate::{Event, Fault};
use nxparse::crypto::{hex, sha256};
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{sleep, spawn};
use std::time::{Duration, Instant};

const ALLOW: Duration = Duration::from_secs(600);
const CHECK: Duration = Duration::from_secs(600);
const AGAIN: Duration = Duration::from_secs(5);
const WHY_MAX: usize = 500;
const TRIES: u32 = 3;

pub(crate) fn text(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn sum(data: &[u8]) -> String {
    hex(&sha256(data)).iter().map(|b| char::from(*b)).collect()
}

pub struct Sending {
    events: Receiver<Event>,
    stop: Arc<AtomicBool>,
}

impl Sending {
    pub fn events(&mut self) -> Vec<Event> {
        self.events.try_iter().collect()
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Drop for Sending {
    fn drop(&mut self) {
        self.stop();
    }
}

pub(crate) struct Parcel {
    pub site: Site,
    pub id: String,
    pub version: String,
    pub note: String,
    pub files: Vec<(&'static str, PathBuf, u64)>,
    pub sent: PathBuf,
    pub gone: Vec<PathBuf>,
}

impl Parcel {
    pub(crate) fn send(self) -> Sending {
        let (tell, events) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let work = Work {
            parcel: self,
            tell,
            stop: Arc::clone(&stop),
        };
        spawn(move || {
            let end = work.all().unwrap_or_else(Event::Failed);
            let _ = work.tell.send(end);
        });
        Sending { events, stop }
    }
}

struct Work {
    parcel: Parcel,
    tell: Sender<Event>,
    stop: Arc<AtomicBool>,
}

impl Work {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn all(&self) -> Result<Event, Fault> {
        let site = &self.parcel.site;
        match open(site) {
            Ok(Open::None) => return Err(Fault::new("closed", CLOSED)),
            Err(fault) if fault.is_final() => return Err(fault),
            _ => {}
        }
        let (mut ticket, mut state) = ([0; 32], [0; 16]);
        let own = |e: std::io::Error| Fault::new("offline", format!("Cannot ask the browser: {e}"));
        random(&mut ticket).map_err(own)?;
        random(&mut state).map_err(own)?;
        let state = text(&state);
        let sum = sum(self.parcel.note.as_bytes());
        let code = {
            let door = Door::open(site, &state).map_err(own)?;
            let port = door.number();
            let address = site.page(&format!(
                "/account/send?port={port}&state={state}&sum={sum}&id={}&version={}",
                self.parcel.id, self.parcel.version
            ));
            show(&address);
            let number = sum.to_uppercase();
            let number = number.split_at_checked(4).map(|(a, b)| (a, b.get(..4)));
            let (one, two) = number.unwrap_or_default();
            let _ = self.tell.send(Event::Browser {
                address,
                number: format!("{one} {}", two.unwrap_or_default()),
            });
            door.wait(ALLOW, || !self.stopped())
        };
        let code = code.ok_or_else(|| {
            if self.stopped() {
                Fault::stopped()
            } else {
                Fault::refused()
            }
        })?;
        let _ = self.tell.send(Event::Allowed);
        let done = self.deliver(&code, &ticket);
        if done.is_err() {
            let _ = self.post("stop", Some(&text(&ticket)), Body::None, 204, false);
        }
        let (id, answer) = done?;
        let note = format!("{id} {} {}\n", self.parcel.version, now());
        let _ = fs::write(&self.parcel.sent, note);
        let end = self.checked(&text(&ticket), answer)?;
        if matches!(end, Event::Published { .. }) {
            for path in &self.parcel.gone {
                let _ = fs::remove_file(path);
            }
        }
        Ok(end)
    }

    fn checked(&self, ticket: &str, mut answer: Value) -> Result<Event, Fault> {
        let started = Instant::now();
        loop {
            let word = |key: &str| answer.get(key).and_then(Value::as_str);
            match word("state") {
                Some("public") => {
                    let id = self.parcel.id.clone();
                    let address = self.parcel.site.page(&format!("/mods/{id}"));
                    return Ok(Event::Published { id, address });
                }
                Some("back") => {
                    let why = word("why").unwrap_or_default().chars();
                    let why = shown(&why.take(WHY_MAX).collect::<String>());
                    return Ok(Event::Back { why });
                }
                _ => self.nap(AGAIN),
            }
            if self.stopped() || started.elapsed() > CHECK {
                return Err(Fault::waits());
            }
            answer = match self.post("end", Some(ticket), Body::None, 200, false) {
                Err(fault) if fault.code == "ended" => return Err(Fault::waits()),
                other => other.unwrap_or_default(),
            };
        }
    }

    fn deliver(&self, code: &str, ticket: &[u8]) -> Result<(String, Value), Fault> {
        let begin = json!({"code": code, "ticket": sum(ticket), "note": self.parcel.note});
        let ticket = &text(ticket);
        let begun = self.post("begin", None, Body::Json(&begin.to_string()), 200, true)?;
        let id = begun.get("id").and_then(Value::as_str).unwrap_or_default();
        if id.len() != 16 || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err(Fault::offline());
        }
        let all = self.parcel.files.iter().map(|f| f.2).sum();
        let mut before = 0;
        for (kind, path, size) in &self.parcel.files {
            self.file(kind, path, ticket, &|part| {
                let done = before + (f64::from(part) * *size as f64) as u64;
                let _ = self.tell.send(Event::Progress { done, all });
            })?;
            before += size;
            let _ = self.tell.send(Event::Progress { done: before, all });
        }
        let _ = self.tell.send(Event::Checking);
        let end = self.post("end", Some(ticket), Body::None, 200, true)?;
        Ok((id.into(), end))
    }

    fn file(
        &self,
        kind: &str,
        path: &std::path::Path,
        ticket: &str,
        far: &dyn Fn(f32),
    ) -> Result<(), Fault> {
        let mut damaged = false;
        for n in 1.. {
            let mut last = 0.0;
            let put = |body, told: &mut dyn FnMut(f32) -> bool| {
                let ask = Ask {
                    method: "PUT",
                    path: &format!("/api/send/v1/{kind}"),
                    ticket: Some(ticket),
                    body,
                };
                self.judge(self.parcel.site.ask(&ask, told), 204)
            };
            let mut answer = put(Body::File(path), &mut |part| {
                if part > last {
                    last = part;
                    far(part);
                }
                !self.stopped()
            });
            if answer.as_ref().is_err_and(|fault| fault.code == "offline")
                && let Err(why) = put(Body::Empty, &mut |_| !self.stopped())
                && why.code != "size"
            {
                answer = Err(why);
            }
            match answer {
                Err(fault) if fault.code == "sum" && !damaged => damaged = true,
                Err(fault) if fault.code == "offline" && n < TRIES => self.pause(n),
                answer => return answer.map(|_| ()),
            }
        }
        Err(Fault::offline())
    }

    fn post(
        &self,
        call: &str,
        ticket: Option<&str>,
        body: Body,
        good: u16,
        patient: bool,
    ) -> Result<Value, Fault> {
        let ask = Ask {
            method: "POST",
            path: &format!("/api/send/v1/{call}"),
            ticket,
            body,
        };
        for n in 1.. {
            let answer = self
                .parcel
                .site
                .ask(&ask, &mut |_| !patient || !self.stopped());
            match self.judge(answer, good) {
                Err(fault) if fault.code == "offline" && patient && n < TRIES => self.pause(n),
                answer => return answer,
            }
        }
        Err(Fault::offline())
    }

    fn pause(&self, n: u32) {
        self.nap(Duration::from_secs(2) * n);
    }

    fn nap(&self, time: Duration) {
        let until = Instant::now() + time;
        while !self.stopped() && Instant::now() < until {
            sleep(Duration::from_millis(100));
        }
    }

    fn judge(&self, answer: Answer, good: u16) -> Result<Value, Fault> {
        let (status, body) = match answer {
            Answer::Good(status, body) => (status, body),
            Answer::Lost => return Err(Fault::offline()),
            Answer::Stopped => return Err(Fault::stopped()),
        };
        let body = serde_json::from_slice(&body).unwrap_or(Value::Null);
        if status == good {
            return Ok(body);
        }
        let word = body.get("error").and_then(Value::as_str);
        Err(word
            .and_then(|word| refusal(word, &self.parcel.id, &self.parcel.version))
            .unwrap_or_else(Fault::offline))
    }
}

pub(crate) fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn refusal(word: &str, id: &str, version: &str) -> Option<Fault> {
    let lost =
        "Something went wrong between this program and nextural.dev. Look for a newer Nextural.";
    let rows: [(&'static str, String); 22] = [
        ("bad", lost.into()),
        ("not_found", lost.into()),
        ("method", lost.into()),
        ("length", lost.into()),
        ("size", lost.into()),
        ("type", lost.into()),
        (
            "code",
            "The permission is used up or too old. Press Publish again.".into(),
        ),
        ("ended", "This sending is over. Press Publish again.".into()),
        ("closed", CLOSED.into()),
        ("blocked", "This account cannot publish mods.".into()),
        (
            "taken",
            format!("The id {id} belongs to another mod. Choose another one."),
        ),
        (
            "hidden",
            "The owner of nextural.dev has hidden this mod. My mods says why.".into(),
        ),
        (
            "version",
            format!("Version {version} is on nextural.dev already. Give this one a higher number."),
        ),
        (
            "waiting",
            "This mod is being checked already. Wait a minute.".into(),
        ),
        (
            "many",
            "You have ten mods here, and one account cannot have more.".into(),
        ),
        (
            "week",
            "In the week after your first mod you can have two mods here. After that you can have ten. New versions of these two do not count.".into(),
        ),
        (
            "bytes",
            "With this one, your mods would have more than 256 MiB together. One account cannot have more.".into(),
        ),
        (
            "today",
            "That is enough for today. Try again tomorrow.".into(),
        ),
        ("sum", "The file arrived damaged.".into()),
        ("slow", "Too many requests. Try again later.".into()),
        (
            "full",
            "nextural.dev has no room for more mods today.".into(),
        ),
        (
            "unavailable",
            "The service has a problem. Try again later.".into(),
        ),
    ];
    rows.into_iter()
        .find(|(known, _)| *known == word)
        .map(|(code, text)| Fault::new(code, text))
}

pub const CLOSED: &str = "Uploading to nextural.dev is not open yet.";

#[cfg(test)]
mod tests {
    use super::refusal;

    #[test]
    fn the_limit_of_the_first_week_is_not_told_as_the_last_word() {
        let text = |word| refusal(word, "yard", "1.0.0").map(|fault| fault.text);
        assert!(text("week").is_some_and(|t| t.contains("two") && t.contains("After that")));
        assert!(text("bytes").is_some_and(|t| t.contains("256 MiB")));
        assert!(text("many").is_some_and(|t| t.contains("ten")));
        assert_eq!(text("nothing"), None);
    }
}
