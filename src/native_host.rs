//! Native-messaging host mode.
//!
//! Browsers start the app itself as the host (the installed executable is
//! registered in the host manifest) and talk to it over stdin/stdout using
//! 4-byte length-prefixed JSON. Each message is forwarded to the running app
//! over its localhost IPC socket; the app is started if it isn't running.

use crate::{engine, integration, ipc};
use std::io::{Read, Write};
use std::time::{Duration, Instant};

/// True when a browser launched us as a native-messaging host.
/// Chrome passes the caller origin (`chrome-extension://…/`), Firefox passes
/// the manifest path and the extension id.
pub fn is_host_invocation(args: &[String]) -> bool {
    args.iter().any(|a| a.starts_with("chrome-extension://") || a == integration::FIREFOX_EXTENSION_ID)
}

enum Frame {
    Msg(serde_json::Value),
    Bad,
}

fn read_frame() -> Option<Frame> {
    let mut len = [0u8; 4];
    std::io::stdin().read_exact(&mut len).ok()?;
    let n = u32::from_ne_bytes(len) as usize;
    if n > 8 * 1024 * 1024 {
        return None; // can't resynchronise after a bogus length
    }
    let mut buf = vec![0u8; n];
    std::io::stdin().read_exact(&mut buf).ok()?;
    Some(serde_json::from_slice(&buf).map(Frame::Msg).unwrap_or(Frame::Bad))
}

fn write_frame(v: &serde_json::Value) {
    let bytes = serde_json::to_vec(v).unwrap_or_default();
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(&(bytes.len() as u32).to_ne_bytes());
    let _ = out.write_all(&bytes);
    let _ = out.flush();
}

fn launch_app() {
    let exe = std::env::current_exe().unwrap_or_default();
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("--background")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
        // Browsers run hosts inside a job object that is killed with the host;
        // break away so the app keeps running.
        if cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_BREAKAWAY_FROM_JOB).spawn().is_ok() {
            return;
        }
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let _ = cmd.spawn();
}

fn forward(msg: serde_json::Value) -> serde_json::Value {
    let dir = engine::data_dir();
    if let Some(r) = ipc::request(&dir, msg.clone(), Duration::from_secs(5)) {
        return r;
    }
    if msg["type"] == "ping" {
        return serde_json::json!({"ok": false, "error": "Fast Download Manager is not running"});
    }
    launch_app();
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(250));
        if let Some(r) = ipc::request(&dir, msg.clone(), Duration::from_secs(5)) {
            return r;
        }
    }
    serde_json::json!({"ok": false, "error": "Fast Download Manager could not be started"})
}

pub fn run() {
    while let Some(frame) = read_frame() {
        let reply = match frame {
            Frame::Msg(m) => forward(m),
            Frame::Bad => serde_json::json!({"ok": false, "error": "bad message"}),
        };
        write_frame(&reply);
    }
}
