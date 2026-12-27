use crate::site::{AGENT, ANSWER_MAX, Answer, Ask, BEAT, Body, LONG, SHORT};
use std::fmt::Write as _;
use std::io::{Read, Write as _};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread::{sleep, spawn};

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

fn percent(told: &[u8]) -> Option<f32> {
    let text = String::from_utf8_lossy(told);
    let before = text.rsplit_once('%')?.0;
    let number = before.rsplit(|c: char| !c.is_ascii_digit() && c != '.');
    number.into_iter().next()?.parse().ok()
}

fn orders(base: &str, ask: &Ask) -> String {
    let mut text = String::from("proto = \"");
    text += if base.starts_with("https:") {
        "=https\"\ntlsv1.2\n"
    } else {
        "=http\"\nnoproxy = \"*\"\n"
    };
    let mut line = |key: &str, value: &str| {
        let _ = writeln!(text, "{key} = {}", quoted(value));
    };
    line("url", &format!("{base}{}", ask.path));
    line("request", ask.method);
    line("write-out", "\\n%{http_code}");
    line("connect-timeout", "15");
    line("speed-limit", "1");
    line("speed-time", "60");
    line("user-agent", AGENT);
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
        Body::Empty => {
            line("header", "Content-Type: application/octet-stream");
            line("data-raw", "");
            SHORT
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

pub(crate) fn asked(base: &str, ask: &Ask, told: &mut dyn FnMut(f32) -> bool) -> Option<Answer> {
    let look = if matches!(ask.body, Body::File(_)) {
        "--progress-bar"
    } else {
        "--silent"
    };
    let mut child = Command::new("/usr/bin/curl")
        .args(["--disable", look, "--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let written = child
        .stdin
        .take()
        .map(|mut to| to.write_all(orders(base, ask).as_bytes()));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_for_curl_keep_foreign_words_inside_their_quotes() {
        let ask = Ask {
            method: "POST",
            path: "/x",
            ticket: Some("ab"),
            body: Body::Json("{\"a\":\"\\\"\nurl = b\"}"),
        };
        let text = orders("https://nextural.dev", &ask);
        assert!(text.contains("proto = \"=https\"\ntlsv1.2\n"));
        assert!(
            text.contains("data-raw = \"{\\\"a\\\":\\\"\\\\\\\""),
            "{text}"
        );
        assert_eq!(percent(b"\r####      7.1%\r#####   12.5%"), Some(12.5));
        assert_eq!(percent(b"curl: (7) no"), None);
    }
}
