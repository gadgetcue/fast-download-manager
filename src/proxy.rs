//! A tiny private proxy on 127.0.0.1 that video downloads go through, so that the app's speed
//! limit covers them too: one shared allowance with ordinary downloads, and changes apply at once.
//! (yt-dlp's own `--limit-rate` is per process and fixed when it starts.)

use crate::engine::{Limiter, random_token};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// Stops listening, and ends every connection, when dropped.
pub struct Proxy {
    /// `http://fdm:<secret>@127.0.0.1:<port>`
    pub url: String,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Proxy {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// `limits` are applied, in order, to everything received. `upstream` is the person's own proxy.
pub async fn start(limits: Vec<Arc<Limiter>>, upstream: Option<String>) -> std::io::Result<Proxy> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let port = listener.local_addr()?.port();
    let secret = random_token();
    let url = format!("http://fdm:{secret}@127.0.0.1:{port}");
    let auth: Arc<str> = format!("Basic {}", base64(format!("fdm:{secret}").as_bytes())).into();
    let task = tokio::spawn(async move {
        // Owned by this task, so aborting it ends the connections too.
        let mut conns = tokio::task::JoinSet::new();
        loop {
            tokio::select! {
                c = listener.accept() => match c {
                    Ok((s, _)) => {
                        conns.spawn(serve(s, auth.clone(), limits.clone(), upstream.clone()));
                    }
                    Err(_) => tokio::time::sleep(std::time::Duration::from_millis(50)).await,
                },
                Some(_) = conns.join_next() => {}
            }
        }
    });
    Ok(Proxy { url, task })
}

async fn serve(mut client: TcpStream, auth: Arc<str>, limits: Vec<Arc<Limiter>>, upstream: Option<String>) -> std::io::Result<()> {
    // Read the request head.
    let mut head = Vec::with_capacity(2048);
    let end = loop {
        let mut chunk = [0u8; 2048];
        let n = client.read(&mut chunk).await?;
        if n == 0 || head.len() > 64 << 10 {
            return Ok(());
        }
        head.extend_from_slice(&chunk[..n]);
        if let Some(i) = head.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
    };
    let text = String::from_utf8_lossy(&head[..end]).into_owned();
    let mut lines = text.split("\r\n");
    let first = lines.next().unwrap_or_default();
    let header = |name: &str| {
        text.split("\r\n").skip(1).find_map(|l| l.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.trim()))
    };
    if header("proxy-authorization") != Some(&*auth) {
        let no = "HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic realm=\"fdm\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        return client.write_all(no.as_bytes()).await;
    }
    let mut parts = first.split_whitespace();
    let (method, target, version) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or("HTTP/1.1"));
    let body = head.split_off(end);

    let server = if let Some(up) = &upstream {
        // The person's proxy does the rest: pass the request on as it came, without our secret.
        let mut s = TcpStream::connect(up.as_str()).await?;
        s.write_all(forwarded(first, lines, false).as_bytes()).await?;
        s.write_all(&body).await?;
        s
    } else if method.eq_ignore_ascii_case("CONNECT") {
        let mut s = TcpStream::connect(target).await?;
        client.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n").await?;
        s.write_all(&body).await?;
        s
    } else {
        let Ok(u) = url::Url::parse(target) else { return Ok(()) };
        let Some(host) = u.host_str() else { return Ok(()) };
        let mut s = TcpStream::connect((host.trim_matches(['[', ']']), u.port_or_known_default().unwrap_or(80))).await?;
        let path = &u[url::Position::BeforePath..url::Position::AfterQuery];
        let line = format!("{method} {path} {version}");
        s.write_all(forwarded(&line, lines, true).as_bytes()).await?;
        s.write_all(&body).await?;
        s
    };

    let (mut cr, mut cw) = client.into_split();
    let (mut sr, mut sw) = server.into_split();
    let up = async {
        let r = tokio::io::copy(&mut cr, &mut sw).await;
        let _ = sw.shutdown().await;
        r
    };
    let down = async {
        let mut buf = vec![0u8; 16 << 10];
        loop {
            let n = sr.read(&mut buf).await?;
            if n == 0 {
                break;
            }
            // the last limit is this download's own; the ones before it are shared by all downloads
            if let Some((own, shared)) = limits.split_last() {
                for l in shared {
                    l.acquire_for(own, n).await;
                }
                own.acquire(n).await;
            }
            cw.write_all(&buf[..n]).await?;
        }
        cw.shutdown().await
    };
    let _ = tokio::join!(up, down);
    Ok(())
}

/// The request head to send on: our own credentials removed and, when talking to the server
/// directly, one request per connection (the next one must be rewritten the same way).
fn forwarded<'a>(first: &str, rest: impl Iterator<Item = &'a str>, close: bool) -> String {
    let mut out = format!("{first}\r\n");
    for l in rest.filter(|l| !l.is_empty()) {
        let name = l.split_once(':').map_or(l, |x| x.0).to_ascii_lowercase();
        if name == "proxy-authorization" || (close && matches!(name.as_str(), "connection" | "proxy-connection" | "keep-alive")) {
            continue;
        }
        out.push_str(l);
        out.push_str("\r\n");
    }
    if close {
        out.push_str("Connection: close\r\n");
    }
    out.push_str("\r\n");
    out
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(T[(n >> (18 - 6 * i)) as usize & 63] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    /// A server that sends `size` bytes to whoever connects.
    async fn source(size: usize) -> u16 {
        let l = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                tokio::spawn(async move {
                    let mut b = [0u8; 4096];
                    let _ = s.read(&mut b).await;
                    let _ = s.write_all(&vec![7u8; size]).await;
                });
            }
        });
        port
    }

    async fn through(proxy: &Proxy, port: u16, auth: bool) -> (String, usize) {
        let u = url::Url::parse(&proxy.url).unwrap();
        let mut s = TcpStream::connect(("127.0.0.1", u.port().unwrap())).await.unwrap();
        let cred = base64(format!("fdm:{}", u.password().unwrap()).as_bytes());
        let extra = if auth { format!("Proxy-Authorization: Basic {cred}\r\n") } else { String::new() };
        s.write_all(format!("CONNECT 127.0.0.1:{port} HTTP/1.1\r\n{extra}\r\n").as_bytes()).await.unwrap();
        let mut head = vec![0u8; 12];
        s.read_exact(&mut head).await.unwrap();
        let status = String::from_utf8_lossy(&head).to_string();
        if !status.ends_with("200") {
            return (status, 0);
        }
        // the rest of the 200 line
        let mut rest = [0u8; 27];
        s.read_exact(&mut rest).await.unwrap();
        s.write_all(b"go").await.unwrap();
        let mut got = Vec::new();
        s.read_to_end(&mut got).await.unwrap();
        (status, got.len())
    }

    #[test]
    fn encodes_like_the_standard() {
        assert_eq!(base64(b"fdm:x"), "ZmRtOng=");
        assert_eq!(base64(b"ab"), "YWI=");
        assert_eq!(base64(b"abc"), "YWJj");
    }

    #[tokio::test]
    async fn one_connection_gets_the_same_share_as_eight() {
        let shared = Arc::new(Limiter::new(1 << 20));
        let (file, video) = (Arc::new(Limiter::new(0)), Arc::new(Limiter::new(0)));
        let (got_file, got_video) = (Arc::new(std::sync::atomic::AtomicUsize::new(0)), Arc::new(std::sync::atomic::AtomicUsize::new(0)));
        let mut tasks = tokio::task::JoinSet::new();
        let mut pull = |job: Arc<Limiter>, got: Arc<std::sync::atomic::AtomicUsize>, chunk: usize| {
            let shared = shared.clone();
            tasks.spawn(async move {
                loop {
                    shared.acquire_for(&job, chunk).await;
                    got.fetch_add(chunk, std::sync::atomic::Ordering::Relaxed);
                }
            });
        };
        for _ in 0..8 {
            pull(file.clone(), got_file.clone(), 128 << 10);
        }
        pull(video.clone(), got_video.clone(), 16 << 10);
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        tasks.abort_all();
        let (f, v) = (got_file.load(std::sync::atomic::Ordering::Relaxed), got_video.load(std::sync::atomic::Ordering::Relaxed));
        assert!(v * 3 > f, "video starved: file {f}, video {v}");
        assert!(f + v > 2 << 20, "limit not used: {}", f + v);
    }

    #[tokio::test]
    async fn one_limit_is_shared_and_follows_changes() {
        let size = 400 << 10;
        let port = source(size).await;
        let shared = Arc::new(Limiter::new(800 << 10));
        // two video downloads, one allowance: 800 KiB at 800 KiB/s takes about a second
        let a = start(vec![shared.clone()], None).await.unwrap();
        let b = start(vec![shared.clone()], None).await.unwrap();
        let t = Instant::now();
        let (x, y) = tokio::join!(through(&a, port, true), through(&b, port, true));
        assert_eq!((x.1, y.1), (size, size));
        assert!(t.elapsed().as_secs_f64() > 0.7, "not limited together: {:?}", t.elapsed());
        // lifting the limit applies to the same proxy at once
        shared.set_rate(0);
        let t = Instant::now();
        assert_eq!(through(&a, port, true).await.1, size);
        assert!(t.elapsed().as_secs_f64() < 0.5);
        // and strangers are turned away
        assert!(through(&a, port, false).await.0.ends_with("407"));
    }
}
