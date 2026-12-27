use crate::maps;
use nxrun::{pilot, system};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const MEMORY: usize = 1 << 30;
const ANSWER_MAX: u64 = 16 * 1024 * 1024;
const GRACE: Duration = Duration::from_secs(3);
const NO_LIMIT: &str = "The map was not touched, because this system does not let nextural-mcp limit the memory of its map reader. On Windows Vista and 7 that happens when the program that started nextural-mcp keeps it in a job. Start nextural-mcp from another program, or use nxmap in a terminal.";

pub fn main() -> Result<ExitCode, String> {
    if !system::limit_memory(MEMORY) {
        println!("{}", json!({"error": NO_LIMIT}));
        return Ok(ExitCode::SUCCESS);
    }
    let mut job = String::new();
    std::io::stdin()
        .read_line(&mut job)
        .map_err(|e| e.to_string())?;
    std::thread::spawn(|| {
        let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
        if pilot::WALKING.load(Ordering::Relaxed) {
            pilot::OVER.store(true, Ordering::Relaxed);
            std::thread::sleep(GRACE);
        }
        std::process::exit(3);
    });
    let job = serde_json::from_str(&job).map_err(|e| e.to_string())?;
    let answer = match maps::job(&job) {
        Ok(done) => json!({"done": done}),
        Err(why) => json!({"error": why}),
    };
    println!("{answer}");
    Ok(ExitCode::SUCCESS)
}

pub fn run(job: &Value, seconds: u64, cancel: &AtomicBool) -> Result<Value, String> {
    let me = std::env::current_exe().map_err(|e| format!("Cannot find this program: {e}"))?;
    let mut child = Command::new(me)
        .arg("--apart")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Cannot start the map reader: {e}"))?;
    let out = child.stdout.take();
    let reader = std::thread::spawn(move || {
        let mut text = Vec::new();
        let read = out.map(|out| out.take(ANSWER_MAX).read_to_end(&mut text));
        read.and_then(Result::ok).map(|_| text).unwrap_or_default()
    });
    let started = Instant::now();
    let lifeline = child.stdin.take().map(|mut order| {
        let _ = writeln!(order, "{job}");
        order
    });
    let ended = loop {
        match child.try_wait() {
            Ok(Some(_)) => break Ok(()),
            Ok(None) if cancel.load(Ordering::Relaxed) => break Err("Cancelled.".to_owned()),
            Ok(None) if started.elapsed() < Duration::from_secs(seconds) => {
                std::thread::sleep(Duration::from_millis(10));
            }
            _ => {
                break Err(format!(
                    "The map took more than {seconds} seconds, so the work was stopped. Use fewer lights with a smaller radius, fewer blocks, or a smaller lightmap."
                ));
            }
        }
    };
    drop(lifeline);
    let told = Instant::now();
    while ended.is_err() && matches!(child.try_wait(), Ok(None)) && told.elapsed() < GRACE {
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = child.kill();
    let _ = child.wait();
    let text = reader.join().unwrap_or_default();
    if text.is_empty() {
        ended?;
    }
    let answer: Value = serde_json::from_slice(&text).map_err(
        |_| "The map needs more memory than a map may take here (1 GiB), or it is badly broken.",
    )?;
    match answer.get("error").and_then(Value::as_str) {
        Some(why) => Err(why.to_owned()),
        None => Ok(answer.get("done").cloned().unwrap_or_default()),
    }
}
