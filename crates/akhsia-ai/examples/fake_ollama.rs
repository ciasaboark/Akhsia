//! A stand-in for Ollama, for trying the assistant by hand without a model or a service.
//!
//! `cargo run -p akhsia-ai --example fake_ollama -- [port]` listens on 127.0.0.1, port 11500 unless given.
//!
//! What it answers depends on the user's last message:
//! * `call <tool> <json arguments>` asks for that tool, and reports the result it gets back;
//! * `slow` thinks for a few seconds before answering;
//! * `fail` answers with an error;
//! * anything else is answered with a little formatted text.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

fn main() -> std::io::Result<()> {
    let port: u16 = std::env::args().nth(1).and_then(|port| port.parse().ok()).unwrap_or(11500);
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    println!("Fake Ollama on http://127.0.0.1:{port}");
    for stream in listener.incoming().flatten() {
        thread::spawn(move || {
            let _ = serve(stream);
        });
    }
    Ok(())
}

fn serve(stream: TcpStream) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let path = line.split_whitespace().nth(1).unwrap_or_default().to_owned();
    let mut length = 0;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 || header.trim().is_empty() {
            break;
        }
        if let Some(value) = header.to_ascii_lowercase().strip_prefix("content-length:") {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let body: Value = serde_json::from_slice(&body).unwrap_or_default();
    let mut out = stream;
    out.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: application/x-ndjson\r\nconnection: close\r\n\r\n")?;
    match path.as_str() {
        "/api/tags" => writeln!(out, "{}", json!({"models": [{"name": "fake-small"}, {"name": "fake-no-tools"}]})),
        "/api/show" => {
            let capabilities = if body["model"] == "fake-no-tools" {
                json!(["completion"])
            } else {
                json!(["completion", "tools", "thinking", "vision"])
            };
            writeln!(out, "{}", json!({"capabilities": capabilities, "model_info": {"fake.context_length": 32768}}))
        }
        "/api/chat" => chat(&mut out, &body),
        _ => writeln!(out, "{{}}"),
    }
}

fn send(out: &mut TcpStream, message: Value) -> std::io::Result<()> {
    writeln!(out, "{}", json!({"message": message, "done": false}))?;
    out.flush()?;
    thread::sleep(Duration::from_millis(60));
    Ok(())
}

fn chat(out: &mut TcpStream, body: &Value) -> std::io::Result<()> {
    let messages = body["messages"].as_array().cloned().unwrap_or_default();
    let last = messages.last().cloned().unwrap_or_default();
    // The application puts what it knows in front of the user's words.
    let said = last["content"].as_str().unwrap_or_default();
    let asked = said.rsplit("</app_context>").next().unwrap_or(said).trim().to_owned();
    let mut calls = Value::Null;
    let answer = if last["role"] == "tool" {
        let result: String = said.chars().take(600).collect();
        format!("The tool **{}** answered:\n\n```\n{result}\n```", last["tool_name"].as_str().unwrap_or("?"))
    } else if let Some(rest) = asked.strip_prefix("call ") {
        let (name, arguments) = rest.split_once(' ').unwrap_or((rest, "{}"));
        let arguments: Value = serde_json::from_str(arguments).unwrap_or_else(|_| json!({}));
        calls = json!([{"function": {"name": name, "arguments": arguments}}]);
        "I'll do that.".to_owned()
    } else if asked == "fail" {
        return writeln!(out, "{}", json!({"error": "the model ran out of memory while loading, as asked"}));
    } else {
        if asked == "slow" {
            send(out, json!({"role": "assistant", "content": "", "thinking": "Considering the question."}))?;
            thread::sleep(Duration::from_secs(6));
        }
        format!(
            "Here is **formatted** text about `{asked}`.\n\n- one point\n- another point\n\n```sql\nSELECT name, total\nFROM sales\nORDER BY total DESC;\n```\n\nSee [the date format](akhsia:setting:formats.dates), [the run tool](akhsia:ai-tools:list_jobs) or [a web page](https://example.com)."
        )
    };
    if body["think"] == true {
        send(out, json!({"role": "assistant", "content": "", "thinking": "Thinking it over."}))?;
    }
    for piece in answer.split_inclusive(' ') {
        send(out, json!({"role": "assistant", "content": piece}))?;
    }
    if !calls.is_null() {
        send(out, json!({"role": "assistant", "content": "", "tool_calls": calls}))?;
    }
    let prompt = body.to_string().len() / 4;
    writeln!(out, "{}", json!({"message": {"role": "assistant", "content": ""}, "done": true, "done_reason": "stop", "prompt_eval_count": prompt, "eval_count": answer.len() / 4}))
}
