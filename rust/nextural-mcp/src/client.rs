use crate::image::from_base64;
use crate::rpc::MODERN;
use serde_json::{Value, json};
use std::env;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};

fn written(text: &str) -> Result<String, String> {
    match (text, text.strip_prefix('@')) {
        ("-" | "@-", _) => std::io::read_to_string(std::io::stdin()).map_err(|e| e.to_string()),
        (_, Some(file)) => {
            std::fs::read_to_string(file).map_err(|e| format!("Cannot read {file}: {e}"))
        }
        _ => Ok(text.to_owned()),
    }
}

pub fn main(server: &[OsString], words: &[OsString]) -> Result<ExitCode, String> {
    let mut words = words.iter().peekable();
    let mut images = PathBuf::from(".");
    if words.next_if(|w| *w == "--images").is_some() {
        images = PathBuf::from(words.next().ok_or("--images needs a folder.")?);
        std::fs::create_dir_all(&images)
            .map_err(|e| format!("Cannot make {}: {e}", images.display()))?;
    }
    let name = words.next().and_then(|w| w.to_str());
    let arguments = match words.next() {
        None => json!({}),
        Some(text) => serde_json::from_str(&written(&text.to_string_lossy())?)
            .map_err(|e| format!("The arguments are not valid JSON: {e}"))?,
    };
    if words.next().is_some() {
        return Err("Give one tool and one JSON object.".into());
    }
    let meta = json!({
        "io.modelcontextprotocol/protocolVersion": MODERN,
        "io.modelcontextprotocol/clientInfo": {"name": "mcp-call", "version": crate::VERSION},
        "io.modelcontextprotocol/clientCapabilities": {},
        "progressToken": 1,
    });
    let request = match name {
        None => {
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {"_meta": meta}})
        }
        Some(name) => {
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": arguments, "_meta": meta}})
        }
    };
    let answer = exchange(server, &request)?;
    if let Some(error) = answer.pointer("/error/message").and_then(Value::as_str) {
        return Err(error.to_owned());
    }
    if name.is_none() {
        for tool in list(&answer, "/result/tools") {
            let word = |f: &str| tool.get(f).and_then(Value::as_str).unwrap_or_default();
            let _ = writeln!(
                std::io::stdout(),
                "{}\n    {}{}",
                word("name"),
                word("description"),
                tool.get("inputSchema")
                    .map_or(String::new(), |s| arguments_of(s, 6))
            );
        }
        return Ok(ExitCode::SUCCESS);
    }
    let mut free = (1..).map(|n| images.join(format!("screenshot-{n}.png")));
    for part in list(&answer, "/result/content") {
        if let Some(text) = part.get("text").and_then(Value::as_str) {
            let _ = writeln!(std::io::stdout(), "{text}");
        }
        if let Some(data) = part.get("data").and_then(Value::as_str) {
            let data = from_base64(data).ok_or("The server sent a broken picture.")?;
            let path = free.find(|p| !p.exists()).ok_or("No name is free.")?;
            std::fs::write(&path, data)
                .map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
            eprintln!("saved {}", path.display());
        }
    }
    Ok(
        if answer.pointer("/result/isError") == Some(&Value::Bool(true)) {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        },
    )
}

fn arguments_of(schema: &Value, indent: usize) -> String {
    let needed = list(schema, "/required");
    let fields = schema.get("properties").and_then(Value::as_object);
    fields
        .into_iter()
        .flatten()
        .map(|(name, schema)| {
            let word = |f: &str| schema.get(f).and_then(Value::as_str).unwrap_or_default();
            let must = if needed.iter().any(|n| n == name) {
                ", needed"
            } else {
                ""
            };
            let choices: Vec<&str> = list(schema, "/enum")
                .iter()
                .filter_map(Value::as_str)
                .collect();
            let choices = match choices.as_slice() {
                [] => String::new(),
                some => format!(" One of {}.", some.join(", ")),
            };
            format!(
                "\n{:indent$}{name} ({}{must}): {}{choices}{}",
                "",
                word("type"),
                word("description"),
                schema
                    .get("items")
                    .map_or(String::new(), |items| arguments_of(items, indent + 4))
            )
        })
        .collect()
}

fn list<'a>(answer: &'a Value, at: &str) -> &'a [Value] {
    answer
        .pointer(at)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn exchange(server: &[OsString], request: &Value) -> Result<Value, String> {
    let me = env::current_exe().map_err(|e| e.to_string())?;
    let mut child = Command::new(me)
        .args(server)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Cannot start the server: {e}"))?;
    let mut input = child.stdin.take().ok_or("The server has no input.")?;
    let output = child.stdout.take().ok_or("The server has no output.")?;
    writeln!(input, "{request}").map_err(|e| format!("The server stopped: {e}"))?;
    let mut answer = Err("The server ended without an answer.".to_owned());
    let mut said = String::new();
    for line in BufReader::new(output).lines() {
        let line = line.map_err(|e| e.to_string())?;
        let message: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        if let Some(what) = message.pointer("/params/message").and_then(Value::as_str)
            && what != said
        {
            eprintln!("{what}");
            what.clone_into(&mut said);
        }
        if message.get("id").is_some() {
            answer = Ok(message);
            break;
        }
    }
    drop(input);
    let _ = child.wait();
    answer
}
