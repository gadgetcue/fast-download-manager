//! Local IPC: a tiny line-delimited JSON protocol on 127.0.0.1.
//! Used for single-instance handoff (`fast-download-manager <url>`), by the
//! native-messaging host that bridges the browser extension, and by the
//! installer to close a running copy before upgrading.
//!
//! Every message must carry the secret token written next to the port in
//! `ipc.port` (readable only by the current user), so web pages can't drive
//! the app through the socket.

use crate::engine::Engine;
use crate::model::AddRequest;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

#[derive(serde::Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Msg {
    Ping,
    Show,
    Quit,
    /// Current options the browser extension mirrors.
    Settings,
    /// The extension changed the "video pop-up" option.
    Setpopup { on: bool },
    Add(AddRequest),
}

pub fn port_file(data_dir: &Path) -> std::path::PathBuf {
    data_dir.join("ipc.port")
}

/// (port, token) of the running instance, if any.
pub fn read_port_file(data_dir: &Path) -> Option<(u16, String)> {
    let s = std::fs::read_to_string(port_file(data_dir)).ok()?;
    let mut it = s.split_whitespace();
    let port = it.next()?.parse().ok()?;
    Some((port, it.next().unwrap_or_default().to_string()))
}

/// Send one message to the running instance and return its reply.
pub fn request(data_dir: &Path, mut msg: serde_json::Value, timeout: Duration) -> Option<serde_json::Value> {
    let (port, token) = read_port_file(data_dir)?;
    let mut s = TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(500)).ok()?;
    s.set_read_timeout(Some(timeout)).ok()?;
    msg["token"] = serde_json::Value::String(token);
    writeln!(s, "{msg}").ok()?;
    let mut line = String::new();
    BufReader::new(s).read_line(&mut line).ok()?;
    serde_json::from_str(&line).ok()
}

/// Try to hand a message to an already running instance. Returns true if it answered.
pub fn send_to_running(data_dir: &Path, msg: &serde_json::Value) -> bool {
    request(data_dir, msg.clone(), Duration::from_secs(2)).is_some_and(|r| r["ok"] == true)
}

static CONNECTIONS: AtomicUsize = AtomicUsize::new(0);

pub fn start_server(engine: Engine) {
    let Ok(listener) = TcpListener::bind(("127.0.0.1", 0)) else { return };
    if let Ok(addr) = listener.local_addr() {
        let _ = std::fs::write(port_file(engine.data_dir()), format!("{} {}", addr.port(), engine.inner.ipc_token));
    }
    std::thread::Builder::new()
        .name("fdm-ipc".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                if CONNECTIONS.load(Ordering::SeqCst) >= 32 {
                    continue; // drop it
                }
                CONNECTIONS.fetch_add(1, Ordering::SeqCst);
                let e = engine.clone();
                std::thread::spawn(move || {
                    handle(e, stream);
                    CONNECTIONS.fetch_sub(1, Ordering::SeqCst);
                });
            }
        })
        .ok();
}

fn looks_like_http(line: &str) -> bool {
    line.contains(" HTTP/")
        || ["GET ", "POST ", "PUT ", "HEAD ", "OPTIONS ", "DELETE ", "PATCH ", "CONNECT "].iter().any(|m| line.starts_with(m))
}

fn handle(engine: Engine, stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let Ok(mut out) = stream.try_clone() else { return };
    // Cap what one connection may send (1 MiB).
    let mut reader = BufReader::new(stream.take(1 << 20));
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        if looks_like_http(&line) {
            break; // a browser page poking at the port
        }
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else {
            let _ = writeln!(out, "{}", serde_json::json!({"ok": false, "error": "bad json"}));
            continue;
        };
        if v.get("token").and_then(|t| t.as_str()) != Some(engine.inner.ipc_token.as_str()) {
            let _ = writeln!(out, "{}", serde_json::json!({"ok": false, "error": "unauthorized"}));
            break;
        }
        let reply = match serde_json::from_value::<Msg>(v) {
            Ok(Msg::Ping) => serde_json::json!({"ok": true, "version": env!("CARGO_PKG_VERSION")}),
            Ok(Msg::Show) => {
                engine.inner.state.lock().focus_request = true;
                engine.request_repaint();
                serde_json::json!({"ok": true})
            }
            Ok(Msg::Settings) => {
                let on = engine.inner.state.lock().settings.video_popup;
                serde_json::json!({"ok": true, "videoPopup": on})
            }
            Ok(Msg::Setpopup { on }) => {
                engine.inner.state.lock().settings.video_popup = on;
                engine.save_now();
                engine.request_repaint();
                serde_json::json!({"ok": true})
            }
            Ok(Msg::Quit) => {
                engine.inner.state.lock().quit_request = true;
                engine.request_repaint();
                // A minimized window never redraws, so it would never see the request;
                // make sure the app really exits (state is saved first).
                let e2 = engine.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(2500));
                    e2.save_now();
                    std::process::exit(0);
                });
                serde_json::json!({"ok": true})
            }
            Ok(Msg::Add(mut req)) => {
                if req.url.starts_with("http://") || req.url.starts_with("https://") {
                    req.source = if req.from.as_deref() == Some("cli") { "manual" } else { "browser" };
                    engine.submit_request(req);
                    serde_json::json!({"ok": true})
                } else {
                    serde_json::json!({"ok": false, "error": "unsupported URL"})
                }
            }
            Err(e) => serde_json::json!({"ok": false, "error": e.to_string()}),
        };
        if writeln!(out, "{reply}").is_err() {
            break;
        }
    }
}
