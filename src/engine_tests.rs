//! Download engine against a local test server: awkward servers, dropped
//! connections and failing networks. Self-contained: `cargo test`.

use super::*;
use crate::net::{NetAdapter, TEST_ADAPTERS};
use std::io::{BufRead, BufReader, Write};
use std::net::{IpAddr, TcpListener, TcpStream};

// ----------------------------------------------------------------- server

struct Req {
    path: String,
    /// "bytes=a-b" as (a, b inclusive).
    range: Option<(usize, Option<usize>)>,
    if_range: Option<String>,
    peer: String,
    /// 0 for the first request the server gets.
    n: usize,
}

#[derive(Default)]
struct Reply {
    status: u16,
    headers: Vec<(&'static str, String)>,
    body: Vec<u8>,
    /// Close the connection after this many body bytes.
    cut: Option<usize>,
    /// Go silent (connection open) after this many body bytes.
    stall: Option<usize>,
    /// Pause between 32 KiB pieces.
    slow: Option<Duration>,
    /// Close without answering at all.
    drop: bool,
}

/// An ordinary well-behaved file with range support.
fn file(req: &Req, data: &[u8]) -> Reply {
    match req.range {
        Some((a, b)) if a < data.len() => {
            let b = b.unwrap_or(data.len() - 1).min(data.len() - 1);
            Reply {
                status: 206,
                headers: vec![("Content-Range", format!("bytes {a}-{b}/{}", data.len()))],
                body: data[a..=b].to_vec(),
                ..Default::default()
            }
        }
        Some(_) => Reply { status: 416, ..Default::default() },
        None => Reply { status: 200, body: data.to_vec(), ..Default::default() },
    }
}

fn status(code: u16, headers: Vec<(&'static str, String)>) -> Reply {
    Reply { status: code, headers, ..Default::default() }
}

fn serve(handler: impl Fn(&Req) -> Reply + Send + Sync + 'static) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let handler = Arc::new(handler);
    let count = Arc::new(AtomicUsize::new(0));
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (h, c) = (handler.clone(), count.clone());
            std::thread::spawn(move || answer(stream, &*h, &c));
        }
    });
    base
}

fn answer(mut s: TcpStream, handler: &(dyn Fn(&Req) -> Reply + Send + Sync), count: &AtomicUsize) {
    let peer = s.peer_addr().map(|a| a.ip().to_string()).unwrap_or_default();
    let mut lines = BufReader::new(s.try_clone().unwrap()).lines();
    let Some(Ok(first)) = lines.next() else { return };
    let path = first.split(' ').nth(1).unwrap_or("/").to_string();
    let (mut range, mut if_range) = (None, None);
    for l in lines {
        let Ok(l) = l else { return };
        if l.is_empty() {
            break;
        }
        let Some((k, v)) = l.split_once(':') else { continue };
        match k.to_ascii_lowercase().as_str() {
            "range" => {
                let r = v.trim().trim_start_matches("bytes=").split_once('-').unwrap();
                range = Some((r.0.parse().unwrap(), r.1.parse().ok()));
            }
            "if-range" => if_range = Some(v.trim().to_string()),
            _ => {}
        }
    }
    let req = Req { path, range, if_range, peer, n: count.fetch_add(1, Ordering::SeqCst) };
    let r = handler(&req);
    if r.drop {
        return;
    }
    let mut head = format!("HTTP/1.1 {} X\r\nConnection: close\r\nContent-Length: {}\r\n", r.status, r.body.len());
    for (k, v) in &r.headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    if s.write_all(head.as_bytes()).is_err() {
        return;
    }
    let end = r.cut.or(r.stall).unwrap_or(usize::MAX).min(r.body.len());
    for piece in r.body[..end].chunks(32 << 10) {
        if s.write_all(piece).is_err() {
            return;
        }
        if let Some(d) = r.slow {
            std::thread::sleep(d);
        }
    }
    if r.stall.is_some() {
        std::thread::sleep(Duration::from_secs(60));
    }
}

fn data(size: usize) -> Arc<Vec<u8>> {
    Arc::new((0..size).map(|i| (i as u64).wrapping_mul(2654435761).rotate_right(13) as u8).collect())
}

// ----------------------------------------------------------------- harness

/// The tests share environment variables and the fake adapter list.
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

struct Bench {
    e: Engine,
    dir: PathBuf,
    _serial: std::sync::MutexGuard<'static, ()>,
}

impl Drop for Bench {
    fn drop(&mut self) {
        self.e.pause_all();
        *TEST_ADAPTERS.lock() = None;
    }
}

fn bench(tag: &str) -> Bench {
    let serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("test-data").join(tag);
    let _ = std::fs::remove_dir_all(&base);
    // SAFETY: only the tests holding SERIAL create engines.
    unsafe { std::env::set_var("FDM_DATA_DIR", base.join("data")) };
    Bench { e: Engine::new(), dir: base.join("dl"), _serial: serial }
}

impl Bench {
    fn add(&self, url: String, conns: u8) -> DownloadId {
        self.e.add(NewDownload {
            url,
            file_name: None,
            dir: self.dir.clone(),
            category: None,
            connections: conns,
            start_now: true,
            referrer: None,
            cookies: None,
            user_agent: None,
            media: None,
        })
    }

    fn get(&self, id: DownloadId) -> Download {
        self.e.inner.state.lock().get(id).cloned().unwrap()
    }

    fn until(&self, id: DownloadId, what: &str, ok: impl Fn(&Download) -> bool) -> Download {
        let t = Instant::now();
        loop {
            let d = self.get(id);
            if ok(&d) {
                return d;
            }
            assert!(t.elapsed() < Duration::from_secs(40), "timed out waiting for {what}: {:?} {:?} {}", d.status, d.error, d.downloaded);
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn finish(&self, id: DownloadId) -> Download {
        self.until(id, "the end", |d| matches!(d.status, Status::Completed | Status::Failed))
    }

    fn check(&self, id: DownloadId, want: &[u8]) -> Download {
        let d = self.finish(id);
        assert_eq!(d.status, Status::Completed, "error: {:?}", d.error);
        let got = std::fs::read(d.final_path()).unwrap();
        assert_eq!(got.len(), want.len());
        assert!(got == want, "content mismatch");
        assert!(!d.part_path().exists());
        assert_eq!(d.downloaded, want.len() as u64, "progress accounting");
        d
    }

    fn fail(&self, id: DownloadId) -> String {
        let d = self.finish(id);
        assert_eq!(d.status, Status::Failed);
        d.error.unwrap_or_default()
    }

    /// Combine these fake networks (name, local address).
    fn combine(&self, list: &[(&str, &str)]) {
        networks(list);
        let mut st = self.e.inner.state.lock();
        st.settings.bond_networks = true;
        st.settings.networks = list.iter().map(|(n, _)| n.to_string()).collect();
    }

    fn received_by(&self, net: &str) -> u64 {
        self.e.inner.net_rx.lock().get(net).map_or(0, |c| c.load(Ordering::Relaxed))
    }
}

fn networks(list: &[(&str, &str)]) {
    let list = list.iter().map(|(n, ip)| NetAdapter { name: n.to_string(), ip: ip.parse::<IpAddr>().unwrap() }).collect();
    *TEST_ADAPTERS.lock() = Some(list);
}

const A: (&str, &str) = ("Link A", "127.0.0.1");
const B: (&str, &str) = ("Link B", "127.0.0.2");

// ----------------------------------------------------------------- servers

#[test]
fn ranges_use_several_connections() {
    let b = bench("ranges");
    let f = data(8 << 20);
    let f2 = f.clone();
    let url = serve(move |r| file(r, &f2));
    let id = b.add(format!("{url}/a.bin"), 4);
    assert!(b.check(id, &f).resumable);
}

#[test]
fn server_without_ranges() {
    let b = bench("norange");
    let f = data(2 << 20);
    let f2 = f.clone();
    let url = serve(move |_| Reply { status: 200, body: f2.to_vec(), ..Default::default() });
    let id = b.add(format!("{url}/a.bin"), 8);
    assert!(!b.check(id, &f).resumable);
}

#[test]
fn server_that_refuses_range_requests() {
    let b = bench("refuses");
    let f = data(1 << 20);
    for code in [400, 403, 416, 501] {
        let f2 = f.clone();
        let url = serve(move |r| if r.range.is_some() { status(code, vec![]) } else { file(r, &f2) });
        let id = b.add(format!("{url}/{code}.bin"), 4);
        b.check(id, &f);
    }
}

#[test]
fn empty_and_tiny_files() {
    let b = bench("tiny");
    for size in [0, 1, 17] {
        let f = data(size);
        let f2 = f.clone();
        // A range request for an empty file is answered 416.
        let url = serve(move |r| file(r, &f2));
        let id = b.add(format!("{url}/{size}.bin"), 8);
        b.check(id, &f);
    }
}

#[test]
fn redirect_and_server_file_name() {
    let b = bench("redirect");
    let f = data(3 << 20);
    let f2 = f.clone();
    let url = serve(move |r| {
        if r.path == "/get" {
            return status(302, vec![("Location", "/signed/real?sig=1".into())]);
        }
        let mut reply = file(r, &f2);
        reply.headers.push(("Content-Disposition", "attachment; filename=\"report final. \"".into()));
        reply
    });
    let id = b.add(format!("{url}/get"), 4);
    assert_eq!(b.check(id, &f).file_name, "report final");
}

#[test]
fn server_sends_only_small_pieces() {
    let b = bench("pieces");
    let f = data(3 << 20);
    let f2 = f.clone();
    // Never more than 100 KiB per request, far more requests than max_retries.
    let url = serve(move |r| match r.range {
        Some((a, e)) => file(&Req { range: Some((a, Some(e.unwrap_or(usize::MAX).min(a + 100_000)))), path: String::new(), peer: String::new(), if_range: None, n: 0 }, &f2),
        None => file(r, &f2),
    });
    let id = b.add(format!("{url}/a.bin"), 2);
    b.check(id, &f);
}

#[test]
fn connections_dropped_midway() {
    let b = bench("flaky");
    let f = data(6 << 20);
    let f2 = f.clone();
    let url = serve(move |r| {
        let mut reply = file(r, &f2);
        if r.n % 2 == 0 {
            reply.cut = Some(reply.body.len() / 3);
        }
        reply
    });
    let id = b.add(format!("{url}/a.bin"), 4);
    b.check(id, &f);
}

#[test]
fn busy_server_with_retry_after() {
    let b = bench("busy");
    let f = data(1 << 20);
    for code in [429, 503] {
        let f2 = f.clone();
        let url = serve(move |r| if r.n == 0 { status(code, vec![("Retry-After", "1".into())]) } else { file(r, &f2) });
        let t = Instant::now();
        let id = b.add(format!("{url}/{code}.bin"), 2);
        b.check(id, &f);
        assert!(t.elapsed() >= Duration::from_secs(1), "Retry-After ignored");
    }
}

#[test]
fn connection_limit_per_host() {
    let b = bench("limit");
    let f = data(8 << 20);
    let f2 = f.clone();
    let active = Arc::new(AtomicUsize::new(0));
    let url = serve(move |r| {
        // Only the first request and every fourth one is let in.
        if r.n > 0 && active.fetch_add(1, Ordering::SeqCst) % 4 != 0 {
            return status(503, vec![]);
        }
        file(r, &f2)
    });
    let id = b.add(format!("{url}/a.bin"), 8);
    b.check(id, &f);
}

#[test]
fn outage_longer_than_one_connections_retries() {
    let b = bench("outage");
    let f = data(4 << 20);
    let f2 = f.clone();
    let down = Arc::new(Mutex::new(None::<Instant>));
    let url = serve(move |r| {
        let mut down = down.lock();
        match *down {
            // The first answer breaks off and the server stays away for 4 s
            // (one connection gives up after about 3 s in tests).
            None => {
                *down = Some(Instant::now());
                Reply { cut: Some(1 << 20), ..file(r, &f2) }
            }
            Some(t) if t.elapsed() < Duration::from_secs(4) => Reply { drop: true, ..Default::default() },
            Some(_) => file(r, &f2),
        }
    });
    let id = b.add(format!("{url}/a.bin"), 1);
    b.check(id, &f);
}

#[test]
fn ranges_stop_working_after_the_first() {
    let b = bench("rangesgone");
    let f = data(4 << 20);
    let f2 = f.clone();
    // Only the open-ended probe gets a 206; everything later gets the whole file.
    let url = serve(move |r| {
        if r.n == 0 {
            Reply { cut: Some(1 << 20), ..file(r, &f2) }
        } else {
            Reply { status: 200, body: f2.to_vec(), ..Default::default() }
        }
    });
    let id = b.add(format!("{url}/a.bin"), 4);
    assert!(!b.check(id, &f).resumable);
}

#[test]
fn resume_checks_the_file_is_unchanged() {
    let b = bench("changed");
    let f = data(4 << 20);
    let version = Arc::new(AtomicUsize::new(1));
    let sent = Arc::new(Mutex::new(None));
    let (f2, v2, s2) = (f.clone(), version.clone(), sent.clone());
    let url = serve(move |r| {
        if r.if_range.is_some() {
            *s2.lock() = r.if_range.clone();
        }
        let mut reply = file(r, &f2);
        reply.headers.push(("Last-Modified", format!("Thu, 0{} Jan 2026 00:00:00 GMT", v2.load(Ordering::SeqCst))));
        reply.slow = Some(Duration::from_millis(30));
        reply
    });
    let id = b.add(format!("{url}/a.bin"), 2);
    b.until(id, "some data", |d| d.downloaded > 0);
    b.e.pause(id);
    // Same file: resumes, sending the validator.
    b.e.start(id);
    b.until(id, "resume", |d| d.status == Status::Downloading);
    b.e.pause(id);
    assert_eq!(sent.lock().as_deref(), Some("Thu, 01 Jan 2026 00:00:00 GMT"));
    // Same size, new content: must not be glued together.
    version.store(2, Ordering::SeqCst);
    b.e.start(id);
    assert!(b.fail(id).contains("changed"));
    b.e.restart(id);
    b.until(id, "restart", |d| d.status == Status::Completed);
}

#[test]
fn clear_errors_instead_of_hanging() {
    let b = bench("errors");
    let url = serve(|_| status(404, vec![]));
    let id = b.add(format!("{url}/gone.zip"), 4);
    assert!(b.fail(id).contains("no longer there"));
    let id = b.add("blob:https://example.com/123".into(), 4);
    assert!(b.fail(id).contains("can't be downloaded"));
    b.e.inner.state.lock().settings.max_retries = 1;
    let id = b.add("http://127.0.0.1:1/a.zip".into(), 4);
    let why = b.fail(id);
    assert!(why.contains("connect") || why.contains("respond"), "{why}");
}

#[test]
fn same_name_never_clobbers_another_download() {
    let b = bench("names");
    let f = data(3 << 20);
    let f2 = f.clone();
    let url = serve(move |r| Reply { slow: Some(Duration::from_millis(40)), ..file(r, &f2) });
    let first = b.add(format!("{url}/one/setup.exe"), 2);
    b.until(first, "some data", |d| d.downloaded > 0);
    // A second one with the same name, removed before it ever starts.
    b.e.inner.state.lock().queue_paused = true;
    let queued = b.e.add(NewDownload {
        url: format!("{url}/two/setup.exe"),
        file_name: None,
        dir: b.dir.clone(),
        category: None,
        connections: 2,
        start_now: false,
        referrer: None,
        cookies: None,
        user_agent: None,
        media: None,
    });
    b.e.remove(queued, true);
    let second = b.add(format!("{url}/two/setup.exe"), 2);
    b.check(first, &f);
    assert_eq!(b.check(second, &f).file_name, "setup (1).exe");
}

#[test]
fn resumes_after_an_app_restart() {
    let b = bench("apprestart");
    let f = data(4 << 20);
    let f2 = f.clone();
    let url = serve(move |r| Reply { slow: Some(Duration::from_millis(20)), ..file(r, &f2) });
    let id = b.add(format!("{url}/a.bin"), 2);
    b.until(id, "some data", |d| d.downloaded > 0);
    b.e.pause(id);
    b.e.inner.state.lock().get_mut(id).unwrap().status = Status::Downloading; // as if it was killed
    b.e.save_now();
    let again = Engine::new();
    assert!(again.inner.state.lock().get(id).unwrap().downloaded > 0);
    // The queue picks it up by itself.
    let b = Bench { e: again, dir: b.dir.clone(), _serial: take_serial(b) };
    b.check(id, &f);
}

/// Keep holding the test lock while swapping engines.
fn take_serial(b: Bench) -> std::sync::MutexGuard<'static, ()> {
    let b = std::mem::ManuallyDrop::new(b);
    // SAFETY: `b` is never dropped, so each field is moved out exactly once.
    let (e, dir, serial) = unsafe { (std::ptr::read(&b.e), std::ptr::read(&b.dir), std::ptr::read(&b._serial)) };
    drop((e, dir));
    serial
}

// ----------------------------------------------------------------- networks

#[test]
fn combined_networks_both_carry_data() {
    let b = bench("bond");
    let f = data(8 << 20);
    let f2 = f.clone();
    let url = serve(move |r| file(r, &f2));
    b.combine(&[A, B]);
    let id = b.add(format!("{url}/a.bin"), 8);
    b.check(id, &f);
    assert!(b.received_by("Link A") > 0 && b.received_by("Link B") > 0);
    assert_eq!(b.e.network_health(), vec![("Link A".to_string(), true), ("Link B".to_string(), true)]);
}

#[test]
fn unusable_networks_are_left_out() {
    let b = bench("nointernet");
    let f = data(6 << 20);
    let f2 = f.clone();
    // 127.0.0.3 is "a network without internet"; 10.255.255.254 isn't an address of this PC.
    let url = serve(move |r| if r.peer == "127.0.0.3" { Reply { drop: true, ..Default::default() } } else { file(r, &f2) });
    b.combine(&[("Dead", "10.255.255.254"), B, ("No internet", "127.0.0.3")]);
    let t = Instant::now();
    let id = b.add(format!("{url}/a.bin"), 8);
    b.check(id, &f);
    assert!(t.elapsed() < Duration::from_secs(5), "took {:?}", t.elapsed());
    assert_eq!(b.received_by("No internet") + b.received_by("Dead"), 0);
    assert_eq!(b.e.network_health().iter().filter(|x| x.1).count(), 1);
}

#[test]
fn every_network_failing_falls_back_to_the_default_connection() {
    let b = bench("allfail");
    let f = data(2 << 20);
    let f2 = f.clone();
    let url = serve(move |r| file(r, &f2));
    b.combine(&[("Dead", "10.255.255.254")]);
    let id = b.add(format!("{url}/a.bin"), 4);
    b.check(id, &f);
}

/// Network B starts failing mid-download in the given way.
fn link_fails_midway(tag: &str, how: fn(Reply) -> Reply) {
    let b = bench(tag);
    let f = data(8 << 20);
    let f2 = f.clone();
    let broken = Arc::new(AtomicBool::new(false));
    let br = broken.clone();
    let url = serve(move |r| {
        let reply = Reply { slow: Some(Duration::from_millis(10)), ..file(r, &f2) };
        if r.peer != "127.0.0.2" {
            return reply;
        }
        if br.load(Ordering::SeqCst) {
            return Reply { drop: true, ..Default::default() };
        }
        // B's pieces go bad part of the way through.
        if r.range.is_some_and(|(_, e)| e != Some(0)) {
            br.store(true, Ordering::SeqCst);
            return how(reply);
        }
        reply
    });
    b.combine(&[A, B]);
    let t = Instant::now();
    let id = b.add(format!("{url}/a.bin"), 6);
    b.check(id, &f);
    assert!(broken.load(Ordering::SeqCst), "network B was never used");
    assert!(t.elapsed() < Duration::from_secs(10), "took {:?}", t.elapsed());
}

#[test]
fn network_dropping_midway_is_replaced() {
    link_fails_midway("linkdrop", |r| Reply { cut: Some(1000), ..r });
}

#[test]
fn network_stalling_midway_is_replaced() {
    link_fails_midway("linkstall", |r| Reply { stall: Some(1000), ..r });
}

#[test]
fn adapter_removed_midway() {
    let b = bench("unplug");
    let f = data(8 << 20);
    let f2 = f.clone();
    // B hangs without ever failing: only noticing that it's gone helps.
    let url = serve(move |r| {
        let reply = Reply { slow: Some(Duration::from_millis(20)), ..file(r, &f2) };
        match r.peer == "127.0.0.2" && r.range.is_some_and(|(_, e)| e != Some(0)) {
            true => Reply { stall: Some(100_000), ..reply },
            false => reply,
        }
    });
    b.combine(&[A, B]);
    let id = b.add(format!("{url}/a.bin"), 6);
    b.until(id, "data", |d| d.downloaded > 0);
    networks(&[A]);
    b.check(id, &f);
    assert_eq!(b.e.network_health(), vec![("Link A".to_string(), true)]);
}

#[test]
fn slow_network_does_not_hold_up_the_end() {
    let b = bench("slowlink");
    let f = data(6 << 20);
    let f2 = f.clone();
    let url = serve(move |r| {
        let pace = if r.peer == "127.0.0.2" { 600 } else { 2 };
        Reply { slow: Some(Duration::from_millis(pace)), ..file(r, &f2) }
    });
    b.combine(&[A, B]);
    let t = Instant::now();
    let id = b.add(format!("{url}/a.bin"), 4);
    b.check(id, &f);
    // At 32 KiB per 600 ms, B alone would need tens of seconds for its pieces.
    assert!(t.elapsed() < Duration::from_secs(8), "took {:?}", t.elapsed());
}

#[test]
fn combine_switch_works_during_a_download() {
    let b = bench("switch");
    let f = data(8 << 20);
    let f2 = f.clone();
    let url = serve(move |r| Reply { slow: Some(Duration::from_millis(30)), ..file(r, &f2) });
    networks(&[A, B]);
    let id = b.add(format!("{url}/a.bin"), 4);
    b.until(id, "data", |d| d.downloaded > 0);
    assert_eq!(b.received_by("Link B"), 0);
    b.combine(&[B]);
    b.until(id, "data over B", |_| b.received_by("Link B") > 0);
    let before = b.get(id).downloaded;
    b.e.inner.state.lock().settings.bond_networks = false;
    let d = b.until(id, "switch off", |_| b.e.network_health().is_empty());
    assert!(d.downloaded >= before, "progress was lost");
    b.check(id, &f);
}

#[test]
fn sign_in_portal_on_one_network_is_not_saved_into_the_file() {
    let b = bench("portal");
    let f = data(4 << 20);
    let f2 = f.clone();
    let url = serve(move |r| match r.peer == "127.0.0.2" {
        true => Reply { status: 200, body: b"<html>Please sign in</html>".to_vec(), ..Default::default() },
        false => file(r, &f2),
    });
    b.combine(&[B, A]);
    let id = b.add(format!("{url}/a.bin"), 4);
    b.check(id, &f);
    assert_eq!(b.received_by("Link B"), 0);
}

#[test]
fn removing_an_unfinished_download_takes_its_part_file() {
    let body = data(4 << 20);
    let url = serve(move |q| {
        let mut r = file(q, &body);
        r.slow = Some(Duration::from_millis(100));
        r
    });
    let b = bench("remove-partial");
    let id = b.add(format!("{url}/big.bin"), 2);
    let d = b.until(id, "some data", |d| d.downloaded > 0 && !d.segments.is_empty());
    assert!(d.has_partial());
    b.e.pause(id);
    let part = b.until(id, "the pause", |d| d.status == Status::Paused).part_path();
    assert!(part.exists());
    b.e.remove(id, false);
    let t = Instant::now();
    while part.exists() {
        assert!(t.elapsed() < Duration::from_secs(5), "the part file is still there");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn cookies_are_dropped_and_finished_files_stay() {
    let body = data(100_000);
    let served = body.clone();
    let url = serve(move |q| file(q, &served));
    let b = bench("cookies");
    let id = b.e.add(NewDownload {
        url: format!("{url}/a.bin"),
        file_name: None,
        dir: b.dir.clone(),
        category: None,
        connections: 1,
        start_now: true,
        referrer: None,
        cookies: Some("session=secret".into()),
        user_agent: None,
        media: None,
    });
    let d = b.check(id, &body);
    assert_eq!(d.cookies, None);
    assert!(!d.has_partial());
    b.e.remove(id, false);
    assert!(d.final_path().exists(), "removing a finished download keeps its file");
}
