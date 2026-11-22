//! The download engine: multi-connection segmented downloading with dynamic
//! segment splitting, pause/resume, retries, a token-bucket speed limiter,
//! the download queue, the scheduler and state persistence.
//!
//! Concurrency model: every running download is a "job" (one tokio task) that
//! owns a set of connection workers. Stopping a job sets its cancel flag and
//! aborts the task; every state mutation a worker makes re-checks the flag
//! under the state lock, so a worker that is still finishing a write can never
//! touch the segments of a newer job. A new job for the same download waits
//! until all tasks of the previous one have really stopped (`alive` == 0),
//! which also guarantees the old file handle is closed.

use crate::model::*;
use futures_util::StreamExt;
use parking_lot::Mutex;
use reqwest::header::{self, HeaderMap, HeaderValue};
use std::collections::{HashMap, VecDeque};
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tokio::task::{JoinHandle, JoinSet};

/// Don't split a segment unless each half would be at least this large.
const MIN_SPLIT: u64 = 1024 * 1024;
/// Near the end, an idle connection may take half of a slow connection's remaining
/// piece down to this size, so one slow network can't hold up the finish.
const ENDGAME_SPLIT: u64 = 384 * 1024;
/// Write buffer per connection.
const WRITE_BUF: usize = 256 * 1024;
/// A connection that delivers nothing for this long is considered dead.
const READ_TIMEOUT: Duration = if cfg!(test) { Duration::from_secs(2) } else { Duration::from_secs(30) };

// ---------------------------------------------------------------------------
// Speed limiter (token bucket shared by many connections)
// ---------------------------------------------------------------------------

pub struct Limiter {
    rate: AtomicU64,
    bucket: Mutex<(f64, Instant)>,
}

impl Limiter {
    pub fn new(rate: u64) -> Self {
        Self { rate: rate.into(), bucket: Mutex::new((0.0, Instant::now())) }
    }
    pub fn set_rate(&self, rate: u64) {
        self.rate.store(rate, Ordering::Relaxed);
    }
    pub async fn acquire(&self, n: usize) {
        let rate = self.rate.load(Ordering::Relaxed);
        if rate == 0 {
            return;
        }
        let wait = {
            let mut b = self.bucket.lock();
            let now = Instant::now();
            let rate = rate as f64;
            // Refill, allowing at most a quarter second of burst.
            b.0 = (b.0 + now.duration_since(b.1).as_secs_f64() * rate).min(rate / 4.0);
            b.1 = now;
            b.0 -= n as f64;
            if b.0 < 0.0 { Some(Duration::from_secs_f64(-b.0 / rate)) } else { None }
        };
        if let Some(w) = wait {
            tokio::time::sleep(w).await;
        }
    }
}

// ---------------------------------------------------------------------------
// Shared state
// ---------------------------------------------------------------------------

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Persisted {
    downloads: Vec<Download>,
    settings: Settings,
    next_id: DownloadId,
}

pub struct State {
    pub downloads: Vec<Download>,
    pub settings: Settings,
    /// Requests waiting for confirmation in the UI.
    pub pending: VecDeque<AddRequest>,
    /// When true the queue doesn't start new downloads automatically.
    pub queue_paused: bool,
    /// The UI should bring its window to the front.
    pub focus_request: bool,
    /// The UI should close (another instance asked us to quit, e.g. the installer).
    pub quit_request: bool,
    /// A problem the UI should show once (e.g. unreadable state file).
    pub notice: Option<String>,
    /// Live download speed per network adapter (when bonding).
    pub net_speeds: Vec<(String, f64)>,
    pub next_id: DownloadId,
    dirty: bool,
}

impl State {
    pub fn get(&self, id: DownloadId) -> Option<&Download> {
        self.downloads.iter().find(|d| d.id == id)
    }
    pub fn get_mut(&mut self, id: DownloadId) -> Option<&mut Download> {
        self.downloads.iter_mut().find(|d| d.id == id)
    }
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }
}

/// Tracks the tasks of one job so a successor can wait until they've stopped.
#[derive(Clone, Default)]
struct JobToken {
    cancel: Arc<AtomicBool>,
    alive: Arc<AtomicUsize>,
    /// Bytes received from the network (before buffering), for live speed.
    received: Arc<AtomicU64>,
    /// Bytes received but not yet written to disk (sum of the connections' buffers).
    unflushed: Arc<AtomicU64>,
    /// Bytes this job received through each network (bonding), for the details pane.
    per_net: Arc<Mutex<Vec<(String, u64)>>>,
}

impl JobToken {
    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }
    fn guard(&self) -> AliveGuard {
        self.alive.fetch_add(1, Ordering::SeqCst);
        AliveGuard(self.alive.clone())
    }
    async fn wait_stopped(&self) {
        let start = Instant::now();
        while self.alive.load(Ordering::SeqCst) > 0 && start.elapsed() < Duration::from_secs(10) {
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
    }
}

/// Decrements the alive counter when a task's future is dropped (finished or aborted).
struct AliveGuard(Arc<AtomicUsize>);
impl Drop for AliveGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

struct Job {
    job_gen: u64,
    handle: JoinHandle<()>,
    limiter: Arc<Limiter>,
    token: JobToken,
}

pub struct Inner {
    pub state: Mutex<State>,
    client: reqwest::Client,
    global_limiter: Arc<Limiter>,
    /// True while the window is visible and focused (the user is looking at it). When it is
    /// not, downloads sent by the browser or the clipboard start by themselves instead of
    /// asking, so the window never has to appear on its own.
    pub window_active: std::sync::atomic::AtomicBool,
    jobs: Mutex<HashMap<DownloadId, Job>>,
    /// Jobs that were stopped but may still be winding down.
    retired: Mutex<HashMap<DownloadId, JobToken>>,
    next_gen: AtomicU64,
    data_dir: PathBuf,
    /// Called when the UI should refresh (set by the UI layer).
    repaint: OnceLock<Box<dyn Fn() + Send + Sync>>,
    save_seq: AtomicU64,
    save_lock: Mutex<u64>,
    pub ipc_token: String,
    /// Clients bound to network adapters (network bonding), keyed by adapter name and IP.
    bonded: Mutex<Vec<(crate::net::NetAdapter, reqwest::Client)>>,
    /// Bytes received per network adapter, for the per-network speed display.
    net_rx: Mutex<HashMap<String, Arc<AtomicU64>>>,
}

impl Inner {
    pub fn http(&self) -> &reqwest::Client {
        &self.client
    }
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }
    pub fn repaint(&self) {
        if let Some(f) = self.repaint.get() {
            f();
        }
    }

    /// The clients a job should spread its connections over: one per selected
    /// network adapter when bonding is on, otherwise just the default client.
    fn job_clients(&self) -> Vec<(String, reqwest::Client)> {
        let (on, wanted) = {
            let st = self.state.lock();
            (st.settings.bond_networks, st.settings.networks.clone())
        };
        if on && !wanted.is_empty() {
            let adapters: Vec<_> = crate::net::adapters().into_iter().filter(|a| wanted.contains(&a.name)).collect();
            let mut cache = self.bonded.lock();
            cache.retain(|(a, _)| adapters.contains(a));
            let mut out = vec![];
            for a in adapters {
                if let Some((_, c)) = cache.iter().find(|(x, _)| *x == a) {
                    out.push((a.name.clone(), c.clone()));
                } else if let Some(c) = crate::net::client_for(&a) {
                    cache.push((a.clone(), c.clone()));
                    out.push((a.name.clone(), c));
                }
            }
            if !out.is_empty() {
                return out;
            }
        }
        vec![(String::new(), self.client.clone())]
    }

    fn net_counter(&self, name: &str) -> Arc<AtomicU64> {
        self.net_rx.lock().entry(name.to_string()).or_default().clone()
    }
}

#[derive(Clone)]
pub struct Engine {
    pub inner: Arc<Inner>,
    rt: Arc<tokio::runtime::Runtime>,
}

pub struct NewDownload {
    pub url: String,
    pub file_name: Option<String>,
    pub dir: PathBuf,
    pub category: Option<Category>,
    pub connections: u8,
    pub start_now: bool,
    pub referrer: Option<String>,
    pub cookies: Option<String>,
    pub user_agent: Option<String>,
    pub media: Option<crate::media::MediaSpec>,
}

pub fn data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("FDM_DATA_DIR") {
        return PathBuf::from(d);
    }
    directories::ProjectDirs::from("app", "FastDownloadManager", "Fast Download Manager")
        .map(|p| p.data_dir().to_path_buf())
        .unwrap_or_else(|| std::env::temp_dir().join("fast-download-manager"))
}

/// A random hex token (std's RandomState is seeded from the OS RNG).
pub fn random_token() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut out = String::new();
    for i in 0..2u64 {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u64(i ^ std::process::id() as u64);
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
        out.push_str(&format!("{:016x}", h.finish()));
    }
    out
}

fn load_state(dir: &Path) -> (Persisted, Option<String>) {
    let path = dir.join("state.json");
    match std::fs::read(&path) {
        Err(_) => (Persisted::default(), None),
        Ok(bytes) => match serde_json::from_slice::<Persisted>(&bytes) {
            Ok(p) => (p, None),
            Err(e) => {
                // Keep the unreadable file for recovery instead of overwriting it.
                let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
                let bad = dir.join(format!("state.json.bad-{stamp}"));
                let _ = std::fs::rename(&path, &bad);
                (
                    Persisted::default(),
                    Some(format!("Your download list couldn't be read ({e}). A copy was saved as {}.", bad.display())),
                )
            }
        },
    }
}

impl Engine {
    pub fn new() -> Self {
        let data_dir = data_dir();
        let _ = std::fs::create_dir_all(&data_dir);
        let (mut p, notice) = load_state(&data_dir);
        for d in &mut p.downloads {
            // Downloads that were running when the app closed continue via the queue.
            if d.status.is_active() {
                d.status = Status::Queued;
            }
            d.last_sample = d.downloaded;
        }
        if p.next_id == 0 {
            p.next_id = p.downloads.iter().map(|d| d.id).max().unwrap_or(0) + 1;
        }
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("fdm-net")
            .build()
            .expect("tokio runtime");
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(READ_TIMEOUT)
            .pool_max_idle_per_host(32)
            .tcp_nodelay(true)
            .redirect(reqwest::redirect::Policy::limited(15))
            .build()
            .expect("http client");
        let speed = p.settings.speed_limit_kib * 1024;
        let inner = Arc::new(Inner {
            state: Mutex::new(State {
                downloads: p.downloads,
                settings: p.settings,
                pending: VecDeque::new(),
                queue_paused: false,
                focus_request: false,
                quit_request: false,
                notice,
                net_speeds: vec![],
                next_id: p.next_id,
                dirty: false,
            }),
            client,
            global_limiter: Arc::new(Limiter::new(speed)),
            window_active: std::sync::atomic::AtomicBool::new(true),
            jobs: Mutex::new(HashMap::new()),
            retired: Mutex::new(HashMap::new()),
            next_gen: AtomicU64::new(1),
            data_dir,
            repaint: OnceLock::new(),
            save_seq: AtomicU64::new(0),
            save_lock: Mutex::new(0),
            ipc_token: random_token(),
            bonded: Mutex::new(vec![]),
            net_rx: Mutex::new(HashMap::new()),
        });
        let engine = Engine { inner, rt: Arc::new(rt) };
        let e2 = engine.clone();
        engine.rt.spawn(async move { e2.tick_loop().await });
        engine
    }

    pub fn set_repaint_ctx(&self, ctx: eframe::egui::Context) {
        self.set_notifier(move || ctx.request_repaint());
    }

    pub fn set_notifier(&self, f: impl Fn() + Send + Sync + 'static) {
        let _ = self.inner.repaint.set(Box::new(f));
    }

    pub fn request_repaint(&self) {
        self.inner.repaint();
    }

    pub fn data_dir(&self) -> &Path {
        &self.inner.data_dir
    }

    // ----------------------------------------------------------------- API

    pub fn add(&self, nd: NewDownload) -> DownloadId {
        let id;
        {
            let mut st = self.inner.state.lock();
            id = st.next_id;
            st.next_id += 1;
            let name_locked = nd.file_name.as_ref().is_some_and(|n| !sanitize_file_name(n).is_empty());
            let file_name = nd
                .file_name
                .map(|n| sanitize_file_name(&n))
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| file_name_from_url(&nd.url));
            let category = nd.category.unwrap_or_else(|| Category::from_file_name(&file_name));
            st.downloads.push(Download {
                id,
                url: nd.url,
                referrer: nd.referrer,
                cookies: nd.cookies,
                user_agent: nd.user_agent,
                file_name,
                name_locked,
                dir: nd.dir,
                category,
                total: None,
                downloaded: 0,
                segments: vec![],
                resumable: false,
                connections: nd.connections.clamp(1, 32),
                speed_limit: 0,
                status: Status::Queued,
                error: None,
                added: chrono::Local::now(),
                finished: None,
                speed: 0.0,
                last_sample: 0,
                pending: 0,
                active_ms: 0,
                active_connections: 0,
                sched_paused: false,
                media: nd.media,
                note: None,
                net_share: vec![],
            });
            st.mark_dirty();
        }
        if nd.start_now {
            self.start(id);
        }
        id
    }

    /// Start (or resume) a download immediately, bypassing the queue limit.
    pub fn start(&self, id: DownloadId) {
        self.start_inner(id, false);
    }

    /// Start only if the item is still waiting in the queue (used by the queue).
    fn start_if_queued(&self, id: DownloadId) {
        self.start_inner(id, true);
    }

    fn start_inner(&self, id: DownloadId, only_queued: bool) {
        // Hold the jobs lock across the status change so two starts can't race.
        let mut jobs = self.inner.jobs.lock();
        let limit = {
            let mut st = self.inner.state.lock();
            let Some(d) = st.get_mut(id) else { return };
            if d.status.is_active() || d.status == Status::Completed || (only_queued && d.status != Status::Queued) {
                return;
            }
            d.status = Status::Connecting;
            d.error = None;
            d.sched_paused = false;
            let l = d.speed_limit;
            st.mark_dirty();
            l
        };
        let job_gen = self.inner.next_gen.fetch_add(1, Ordering::SeqCst);
        let token = JobToken::default();
        let prev = self.inner.retired.lock().remove(&id);
        let limiter = Arc::new(Limiter::new(limit));
        let inner = self.inner.clone();
        let (lim2, tok2) = (limiter.clone(), token.clone());
        let handle = self.rt.spawn(async move {
            let _g = tok2.guard();
            if let Some(p) = prev {
                p.wait_stopped().await;
            }
            run_job(inner, id, job_gen, lim2, tok2.clone()).await
        });
        if let Some(old) = jobs.insert(id, Job { job_gen, handle, limiter, token }) {
            old.token.cancel.store(true, Ordering::SeqCst);
            old.handle.abort();
        }
        drop(jobs);
        self.request_repaint();
    }

    /// Stop the job of a download (if any). Returns its token so callers can
    /// wait until it has fully stopped.
    fn stop_job(&self, id: DownloadId) -> Option<JobToken> {
        let job = self.inner.jobs.lock().remove(&id)?;
        job.token.cancel.store(true, Ordering::SeqCst);
        job.handle.abort();
        self.inner.retired.lock().insert(id, job.token.clone());
        Some(job.token)
    }

    pub fn pause(&self, id: DownloadId) {
        self.stop_job(id);
        let mut st = self.inner.state.lock();
        if let Some(d) = st.get_mut(id) {
            if d.status.is_active() || d.status == Status::Queued {
                d.status = Status::Paused;
                d.speed = 0.0;
                d.active_connections = 0;
            }
        }
        st.mark_dirty();
    }

    /// Put a paused/failed download back into the queue.
    pub fn enqueue(&self, id: DownloadId) {
        let mut st = self.inner.state.lock();
        if let Some(d) = st.get_mut(id) {
            if matches!(d.status, Status::Paused | Status::Failed) {
                d.status = Status::Queued;
                d.error = None;
            }
        }
        st.mark_dirty();
    }

    /// Remove a download from the list. With `delete_file`, the finished file
    /// is deleted too, but only for completed downloads (an unfinished one may
    /// still carry a name that collides with an unrelated existing file).
    pub fn remove(&self, id: DownloadId, delete_file: bool) {
        let token = self.stop_job(id);
        let removed = {
            let mut st = self.inner.state.lock();
            let pos = st.downloads.iter().position(|d| d.id == id);
            st.mark_dirty();
            pos.map(|p| st.downloads.remove(p))
        };
        self.inner.retired.lock().remove(&id);
        let Some(d) = removed else { return };
        let mut files = vec![d.part_path()];
        if delete_file && d.status == Status::Completed {
            files.push(d.final_path());
        }
        self.rt.spawn(async move {
            if let Some(t) = token {
                t.wait_stopped().await;
            }
            for f in files {
                remove_file_retrying(&f).await;
            }
        });
    }

    pub fn restart(&self, id: DownloadId) {
        let token = self.stop_job(id);
        let part = {
            let mut st = self.inner.state.lock();
            let Some(d) = st.get_mut(id) else { return };
            d.segments.clear();
            d.downloaded = 0;
            d.last_sample = 0;
            d.total = None;
            d.status = Status::Paused;
            d.finished = None;
            d.error = None;
            d.speed = 0.0;
            d.active_connections = 0;
            st.mark_dirty();
            st.get(id).map(|d| d.part_path())
        };
        let engine = self.clone();
        self.rt.spawn(async move {
            if let Some(t) = token {
                t.wait_stopped().await;
            }
            if let Some(p) = part {
                remove_file_retrying(&p).await;
            }
            engine.start(id);
        });
    }

    pub fn set_download_limit(&self, id: DownloadId, bytes_per_sec: u64) {
        {
            let mut st = self.inner.state.lock();
            if let Some(d) = st.get_mut(id) {
                d.speed_limit = bytes_per_sec;
            }
            st.mark_dirty();
        }
        if let Some(j) = self.inner.jobs.lock().get(&id) {
            j.limiter.set_rate(bytes_per_sec);
        }
    }

    pub fn pause_all(&self) {
        let ids: Vec<_> = {
            let st = self.inner.state.lock();
            st.downloads.iter().filter(|d| d.status.is_active() || d.status == Status::Queued).map(|d| d.id).collect()
        };
        for id in ids {
            self.pause(id);
        }
    }

    pub fn resume_all(&self) {
        let mut st = self.inner.state.lock();
        st.queue_paused = false;
        for d in &mut st.downloads {
            if matches!(d.status, Status::Paused | Status::Failed) {
                d.status = Status::Queued;
                d.error = None;
            }
        }
        st.mark_dirty();
    }

    pub fn clear_completed(&self) {
        let mut st = self.inner.state.lock();
        st.downloads.retain(|d| d.status != Status::Completed);
        st.mark_dirty();
    }

    /// Queue a request coming from outside (browser, clipboard, CLI).
    pub fn submit_request(&self, req: AddRequest) {
        let (silent, dir, conns, duplicate, popup) = {
            let st = self.inner.state.lock();
            // The settings decide: confirmation switched off means the download just starts.
            // A browser download with the small rename/location window switched on always goes there.
            let popup = req.source == "browser" && st.settings.quick_popup && !req.silent;
            let silent = req.silent
                || (!popup && req.source == "browser" && !st.settings.confirm_browser_downloads)
                || (req.source == "clipboard" && !st.settings.confirm_clipboard_downloads);
            let name = req.filename.clone().unwrap_or_else(|| file_name_from_url(&req.url));
            let dir = target_dir(&st.settings, Category::from_file_name(&name));
            // The clipboard shouldn't nag about links that are already in the list.
            let duplicate = req.source == "clipboard"
                && (st.downloads.iter().any(|d| d.url == req.url && d.status != Status::Failed)
                    || st.pending.iter().any(|p| p.url == req.url));
            (silent, dir, st.settings.connections, duplicate, popup)
        };
        if duplicate {
            return;
        }
        if silent {
            let is_media = req.media || crate::media::is_media_url(&req.url);
            let file_name = if is_media {
                Some(format!("Video from {}", url::Url::parse(&req.url).ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string())).unwrap_or_default()))
            } else {
                req.filename
            };
            self.add(NewDownload {
                url: req.url,
                file_name,
                dir,
                category: None,
                connections: conns,
                start_now: false,
                referrer: req.referrer,
                cookies: req.cookies,
                media: is_media.then(|| crate::media::MediaSpec {
                    mode: crate::media::MediaMode::Video,
                    height: None,
                    title: String::new(),
                    kbps: None,
                    portrait: false,
                    name: None,
                    est: None,
                }),
                user_agent: req.user_agent,
            });
        } else {
            let mut st = self.inner.state.lock();
            if !st.pending.iter().any(|p| p.url == req.url) {
                st.pending.push_back(req);
            }
            // A request that needs confirmation (the user switched that on in Settings, or ran the
            // app with a link) brings the window up so the dialog can be seen. The small popup is
            // its own window and leaves the main window alone.
            if !popup {
                st.focus_request = true;
            }
        }
        self.request_repaint();
    }

    /// Read a video page's title and available qualities (media engine).
    pub fn media_probe(&self, url: String, out: Arc<Mutex<Option<crate::media::MediaInfo>>>) {
        let inner = self.inner.clone();
        self.rt.spawn(async move {
            let o2 = out.clone();
            let i2 = inner.clone();
            let u2 = url.clone();
            let info = crate::media::fetch_info(inner.clone(), url, move |s| {
                *o2.lock() = Some(crate::media::MediaInfo { url: u2.clone(), status: Some(s), ..Default::default() });
                i2.repaint();
            })
            .await;
            *out.lock() = Some(info);
            inner.repaint();
        });
    }

    /// Check every network adapter's own internet access (network guide).
    pub fn check_networks(&self, out: Arc<Mutex<Option<Vec<crate::net::NetCheck>>>>) {
        let inner = self.inner.clone();
        self.rt.spawn(async move {
            let r = crate::net::check_all().await;
            *out.lock() = Some(r);
            inner.repaint();
        });
    }

    /// Update yt-dlp now; the message goes to the UI as a notice.
    pub fn update_media_engine(&self) {
        let inner = self.inner.clone();
        self.rt.spawn(async move {
            let msg = match crate::media::update_ytdlp(&inner).await {
                Ok(m) => format!("Video engine: {m}"),
                Err(e) => format!("Couldn't update the video engine: {e}"),
            };
            inner.state.lock().notice = Some(msg);
            inner.repaint();
        });
    }

    /// Look up a URL's real file name and size (for the New Download sheet).
    pub fn probe(&self, url: String, referrer: Option<String>, cookies: Option<String>, ua: Option<String>, out: Arc<Mutex<Option<ProbeInfo>>>) {
        let inner = self.inner.clone();
        self.rt.spawn(async move {
            let info = probe_url(&inner, &url, referrer, cookies, ua).await;
            *out.lock() = Some(info);
            inner.repaint();
        });
    }

    fn snapshot(&self) -> (u64, Persisted) {
        let st = self.inner.state.lock();
        let seq = self.inner.save_seq.fetch_add(1, Ordering::SeqCst) + 1;
        (seq, Persisted { downloads: st.downloads.clone(), settings: st.settings.clone(), next_id: st.next_id })
    }

    pub fn save_now(&self) {
        let (seq, p) = self.snapshot();
        write_state(&self.inner, seq, &p);
    }

    // ----------------------------------------------------------- tick loop

    async fn tick_loop(&self) {
        let mut iv = tokio::time::interval(Duration::from_millis(500));
        let mut last = Instant::now();
        let mut last_save = Instant::now();
        let mut last_clock = chrono::Local::now();
        let mut last_received: HashMap<DownloadId, u64> = HashMap::new();
        let mut last_net: HashMap<String, u64> = HashMap::new();
        let mut last_bonding: Option<(bool, Vec<String>)> = None;
        loop {
            iv.tick().await;
            let dt = last.elapsed().as_secs_f64().max(0.001);
            last = Instant::now();
            let now_clock = chrono::Local::now();
            let mut to_start = vec![];
            let mut to_pause_all = false;
            let mut any_active = false;
            let mut save = false;
            let pending: HashMap<DownloadId, u64> =
                self.inner.jobs.lock().iter().map(|(id, j)| (*id, j.token.unflushed.load(Ordering::Relaxed))).collect();
            let received: HashMap<DownloadId, u64> = self
                .inner
                .jobs
                .lock()
                .iter()
                .map(|(id, j)| (*id, j.token.received.load(Ordering::Relaxed)))
                .collect();
            let shares: HashMap<DownloadId, Vec<(String, u64)>> =
                self.inner.jobs.lock().iter().map(|(id, j)| (*id, j.token.per_net.lock().clone())).collect();
            {
                let mut st = self.inner.state.lock();
                // Speeds (exponential moving average) from bytes received on the
                // wire, which is smoother than the buffered on-disk progress.
                for d in &mut st.downloads {
                    d.last_sample = d.downloaded;
                    d.pending = pending.get(&d.id).copied().unwrap_or(0);
                    if let Some(s) = shares.get(&d.id) {
                        d.net_share = s.clone();
                    }
                    let now = received.get(&d.id).copied();
                    let delta = match (now, last_received.get(&d.id)) {
                        (Some(n), Some(&p)) if n >= p => (n - p) as f64,
                        _ => 0.0,
                    };
                    if d.status.is_active() {
                        d.active_ms += (dt * 1000.0) as u64;
                        any_active = true;
                        let inst = delta / dt;
                        d.speed = if d.speed == 0.0 { inst } else { d.speed * 0.6 + inst * 0.4 };
                    } else {
                        d.speed = 0.0;
                    }
                }
                last_received = received;
                let net_now: Vec<(String, u64)> =
                    self.inner.net_rx.lock().iter().map(|(k, v)| (k.clone(), v.load(Ordering::Relaxed))).collect();
                let mut speeds = vec![];
                for (name, bytes) in &net_now {
                    let prev = last_net.get(name).copied().unwrap_or(*bytes);
                    let inst = bytes.saturating_sub(prev) as f64 / dt;
                    let old = st.net_speeds.iter().find(|(n, _)| n == name).map(|x| x.1).unwrap_or(0.0);
                    speeds.push((name.clone(), if any_active { old * 0.6 + inst * 0.4 } else { 0.0 }));
                }
                speeds.retain(|(n, _)| !n.is_empty());
                speeds.sort_by(|a, b| a.0.cmp(&b.0));
                st.net_speeds = speeds;
                last_net = net_now.into_iter().collect();
                self.inner.global_limiter.set_rate(st.settings.speed_limit_kib * 1024);

                // Scheduler: fires when the configured time falls between the
                // previous tick and this one, so a stalled tick or a short
                // sleep doesn't skip it.
                let sched = st.settings.schedule.clone();
                if sched.enabled || sched.stop_enabled {
                    let start_due = sched.enabled && time_crossed(&last_clock, &now_clock, sched.start_hour, sched.start_minute);
                    let stop_due =
                        sched.stop_enabled && time_crossed(&last_clock, &now_clock, sched.stop_hour, sched.stop_minute);
                    if start_due {
                        st.queue_paused = false;
                        for d in &mut st.downloads {
                            if d.status == Status::Paused && d.sched_paused {
                                d.status = Status::Queued;
                                d.sched_paused = false;
                            }
                        }
                        st.mark_dirty();
                    }
                    if stop_due {
                        st.queue_paused = true;
                        to_pause_all = true;
                    }
                }

                // Queue: fill free slots in order of addition.
                if !st.queue_paused && !to_pause_all {
                    let active = st.downloads.iter().filter(|d| d.status.is_active()).count();
                    let free = st.settings.max_concurrent.saturating_sub(active);
                    to_start = st
                        .downloads
                        .iter()
                        .filter(|d| d.status == Status::Queued)
                        .take(free)
                        .map(|d| d.id)
                        .collect();
                }

                if st.dirty || (any_active && last_save.elapsed() > Duration::from_secs(3)) {
                    st.dirty = false;
                    save = true;
                }
            }
            last_clock = now_clock;
            // Networks switched on or off while downloading: reconnect running downloads
            // so they use the new set right away (progress is kept).
            let bonding = {
                let st = self.inner.state.lock();
                (st.settings.bond_networks, st.settings.networks.clone())
            };
            if last_bonding.as_ref().is_some_and(|b| *b != bonding) {
                let ids: Vec<_> = {
                    let st = self.inner.state.lock();
                    st.downloads.iter().filter(|d| d.status.is_active() && d.media.is_none()).map(|d| d.id).collect()
                };
                for id in ids {
                    self.pause(id);
                    self.start(id);
                }
            }
            last_bonding = Some(bonding);
            if to_pause_all {
                let ids: Vec<_> = {
                    let st = self.inner.state.lock();
                    st.downloads.iter().filter(|d| d.status.is_active() || d.status == Status::Queued).map(|d| d.id).collect()
                };
                for id in ids {
                    self.pause(id);
                    if let Some(d) = self.inner.state.lock().get_mut(id) {
                        d.sched_paused = true;
                    }
                }
            }
            for id in to_start {
                self.start_if_queued(id);
            }
            if save {
                last_save = Instant::now();
                let (seq, p) = self.snapshot();
                let inner = self.inner.clone();
                tokio::task::spawn_blocking(move || write_state(&inner, seq, &p));
            }
            if any_active {
                self.request_repaint();
            }
        }
    }
}

/// True if hh:mm lies in (prev, now], handling midnight.
fn time_crossed(prev: &chrono::DateTime<chrono::Local>, now: &chrono::DateTime<chrono::Local>, h: u8, m: u8) -> bool {
    use chrono::Timelike;
    if now <= prev || now.signed_duration_since(*prev) > chrono::Duration::hours(2) {
        return false;
    }
    let target = |d: &chrono::DateTime<chrono::Local>| {
        d.with_hour(h as u32).and_then(|d| d.with_minute(m as u32)).and_then(|d| d.with_second(0)).and_then(|d| d.with_nanosecond(0))
    };
    [target(now), target(now).map(|t| t - chrono::Duration::days(1))]
        .into_iter()
        .flatten()
        .any(|t| t > *prev && t <= *now)
}

/// Serialised, ordered state writes: a snapshot older than the last one written is dropped.
fn write_state(inner: &Inner, seq: u64, p: &Persisted) {
    let mut last = inner.save_lock.lock();
    if seq <= *last {
        return;
    }
    if let Ok(bytes) = serde_json::to_vec(p) {
        let tmp = inner.data_dir.join("state.json.tmp");
        if std::fs::write(&tmp, bytes).is_ok() && std::fs::rename(&tmp, inner.data_dir.join("state.json")).is_ok() {
            *last = seq;
        }
    }
}

async fn remove_file_retrying(p: &Path) {
    for _ in 0..40 {
        match std::fs::remove_file(p) {
            Ok(()) => return,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
        }
    }
}

pub fn target_dir(settings: &Settings, cat: Category) -> PathBuf {
    if settings.category_folders {
        settings.download_dir.join(cat.name())
    } else {
        settings.download_dir.clone()
    }
}

// ---------------------------------------------------------------------------
// Job execution
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct JobError {
    msg: String,
    retryable: bool,
    /// Only this connection is affected (e.g. the server refused an extra connection).
    per_connection: bool,
    cancelled: bool,
}

impl JobError {
    fn fatal(msg: impl Into<String>) -> Self {
        Self { msg: msg.into(), retryable: false, per_connection: false, cancelled: false }
    }
    fn retry(msg: impl Into<String>) -> Self {
        Self { msg: msg.into(), retryable: true, per_connection: true, cancelled: false }
    }
    fn cancelled() -> Self {
        Self { msg: "cancelled".into(), retryable: false, per_connection: false, cancelled: true }
    }
}

impl From<reqwest::Error> for JobError {
    fn from(e: reqwest::Error) -> Self {
        let retryable = !e.is_builder() && !e.is_redirect();
        // Innermost cause, e.g. "connection reset" or a DNS error.
        let mut root = String::new();
        let mut src = std::error::Error::source(&e);
        while let Some(s) = src {
            root = s.to_string();
            src = s.source();
        }
        let msg = if e.is_timeout() {
            "The server stopped responding (timed out)".to_string()
        } else if e.is_connect() {
            format!("Couldn't connect to the server ({root})")
        } else if e.is_redirect() {
            "Too many redirects".to_string()
        } else if root.is_empty() {
            e.to_string()
        } else {
            format!("Network error: {root}")
        };
        Self { msg, retryable, per_connection: retryable, cancelled: false }
    }
}

impl From<std::io::Error> for JobError {
    fn from(e: std::io::Error) -> Self {
        Self::fatal(format!("Disk error: {e}"))
    }
}

struct JobCtx {
    inner: Arc<Inner>,
    id: DownloadId,
    file: File,
    limiter: Arc<Limiter>,
    token: JobToken,
    /// Which segments currently have a connection working on them.
    assigned: Mutex<Vec<bool>>,
    /// The probe response, reused by the connection that fetches byte 0.
    first: Mutex<Option<reqwest::Response>>,
    url: String,
    headers: HeaderMap,
    resumable: bool,
    total: Option<u64>,
    max_retries: u32,
    /// Workers still running.
    workers: AtomicUsize,
    /// One client per network adapter (or just the default one).
    clients: Vec<(String, reqwest::Client)>,
    net_counters: Vec<Arc<AtomicU64>>,
}

async fn run_job(inner: Arc<Inner>, id: DownloadId, job_gen: u64, limiter: Arc<Limiter>, token: JobToken) {
    let is_media = inner.state.lock().get(id).is_some_and(|d| d.media.is_some());
    let result = if token.cancelled() {
        Err(JobError::cancelled())
    } else if is_media {
        crate::media::run(inner.clone(), id, token.received.clone()).await.map_err(JobError::fatal)
    } else {
        execute(inner.clone(), id, limiter, token.clone()).await
    };
    // Only the current job may report its outcome.
    let mut jobs = inner.jobs.lock();
    let current = jobs.get(&id).is_some_and(|j| j.job_gen == job_gen);
    if !current || token.cancelled() || result.as_ref().is_err_and(|e| e.cancelled) {
        return;
    }
    jobs.remove(&id);
    let mut st = inner.state.lock();
    if let Some(d) = st.get_mut(id) {
        d.active_connections = 0;
        d.speed = 0.0;
        d.note = None;
        match result {
            Ok(()) => {
                d.status = Status::Completed;
                d.finished = Some(chrono::Local::now());
                d.segments.clear();
                if let Some(t) = d.total {
                    d.downloaded = t;
                }
            }
            Err(e) => {
                d.status = Status::Failed;
                d.error = Some(e.msg);
            }
        }
    }
    st.mark_dirty();
    drop(st);
    drop(jobs);
    inner.repaint();
}

fn build_headers(d: &Download, default_ua: &str) -> HeaderMap {
    let mut h = HeaderMap::new();
    let ua = d.user_agent.as_deref().unwrap_or(default_ua);
    if let Ok(v) = HeaderValue::from_str(ua) {
        h.insert(header::USER_AGENT, v);
    }
    h.insert(header::ACCEPT_ENCODING, HeaderValue::from_static("identity"));
    h.insert(header::ACCEPT, HeaderValue::from_static("*/*"));
    if let Some(r) = d.referrer.as_deref().and_then(|r| HeaderValue::from_str(r).ok()) {
        h.insert(header::REFERER, r);
    }
    if let Some(c) = d.cookies.as_deref().filter(|c| !c.is_empty()).and_then(|c| HeaderValue::from_str(c).ok()) {
        h.insert(header::COOKIE, c);
    }
    h
}

async fn request(
    client: &reqwest::Client,
    url: &str,
    headers: &HeaderMap,
    range: Option<(u64, u64)>,
) -> Result<reqwest::Response, JobError> {
    let mut rb = client.get(url).headers(headers.clone());
    if let Some((from, end)) = range {
        let v = if end == u64::MAX { format!("bytes={from}-") } else { format!("bytes={from}-{}", end - 1) };
        rb = rb.header(header::RANGE, v);
    }
    let resp = match tokio::time::timeout(READ_TIMEOUT, rb.send()).await {
        Ok(r) => r?,
        Err(_) => return Err(JobError::retry("The server didn't respond")),
    };
    let s = resp.status();
    if s.is_success() {
        Ok(resp)
    } else if s.as_u16() == 416 {
        Err(JobError::fatal("The server rejected the byte range (416). Try Restart."))
    } else if s.is_server_error() || matches!(s.as_u16(), 408 | 429) {
        Err(JobError::retry(format!("Server error {s}")))
    } else {
        // 403 etc. Extra connections are sometimes refused this way while the
        // first one works, so only the first connection treats it as fatal.
        Err(JobError { msg: format!("HTTP {s}"), retryable: false, per_connection: true, cancelled: false })
    }
}

/// "bytes 0-1023/4096" -> (start, total)
fn parse_content_range(v: &str) -> Option<(u64, Option<u64>)> {
    let v = v.trim().strip_prefix("bytes")?.trim();
    let (range, total) = v.split_once('/')?;
    let start = range.split_once('-')?.0.trim().parse().ok()?;
    Some((start, total.trim().parse().ok()))
}

fn parse_content_disposition(v: &str) -> Option<String> {
    // Split into parameters, respecting quotes.
    let mut params = vec![];
    let (mut cur, mut quoted, mut esc) = (String::new(), false, false);
    for c in v.chars() {
        if esc {
            cur.push(c);
            esc = false;
        } else if c == '\\' && quoted {
            esc = true;
        } else if c == '"' {
            quoted = !quoted;
            cur.push(c);
        } else if c == ';' && !quoted {
            params.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    params.push(cur);
    let mut plain = None;
    for p in params {
        let Some((k, val)) = p.split_once('=') else { continue };
        let key = k.trim().to_ascii_lowercase();
        let val = val.trim();
        if key == "filename*" {
            // RFC 5987: charset'lang'percent-encoded
            let val = val.trim_matches('"');
            let mut parts = val.splitn(3, '\'');
            let (charset, _lang, enc) = (parts.next().unwrap_or(""), parts.next(), parts.next());
            let (charset, enc) = match enc {
                Some(e) => (charset.to_ascii_lowercase(), e),
                None => ("utf-8".into(), val),
            };
            let bytes: Vec<u8> = percent_encoding::percent_decode_str(enc).collect();
            let dec = if charset == "iso-8859-1" || charset == "latin1" {
                bytes.iter().map(|&b| b as char).collect()
            } else {
                String::from_utf8_lossy(&bytes).to_string()
            };
            if !dec.is_empty() {
                return Some(dec);
            }
        } else if key == "filename" {
            let s = val.trim_matches('"').to_string();
            // Some servers percent-encode the plain form too.
            let s = if s.contains('%') {
                percent_encoding::percent_decode_str(&s).decode_utf8().map(|c| c.to_string()).unwrap_or(s)
            } else {
                s
            };
            plain = Some(s);
        }
    }
    plain.filter(|s| !s.is_empty())
}

/// Pick a name that neither exists as a finished file nor as a part file.
fn unique_name(dir: &Path, name: &str) -> String {
    let free = |n: &str| !dir.join(n).exists() && !dir.join(format!("{n}.fdmpart")).exists();
    if free(name) {
        return name.to_string();
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    for i in 1..10_000 {
        let n = format!("{stem} ({i}){ext}");
        if free(&n) {
            return n;
        }
    }
    name.to_string()
}

#[cfg(windows)]
fn write_at(f: &File, mut pos: u64, mut buf: &[u8]) -> std::io::Result<()> {
    use std::os::windows::fs::FileExt;
    while !buf.is_empty() {
        let n = f.seek_write(buf, pos)?;
        if n == 0 {
            return Err(std::io::Error::new(std::io::ErrorKind::WriteZero, "write returned 0"));
        }
        pos += n as u64;
        buf = &buf[n..];
    }
    Ok(())
}

#[cfg(unix)]
fn write_at(f: &File, pos: u64, buf: &[u8]) -> std::io::Result<()> {
    use std::os::unix::fs::FileExt;
    f.write_all_at(buf, pos)
}

fn open_part(path: &Path, truncate: bool) -> std::io::Result<File> {
    let mut o = OpenOptions::new();
    o.write(true);
    if truncate {
        o.create(true).truncate(true);
    }
    o.open(path)
}

async fn execute(inner: Arc<Inner>, id: DownloadId, limiter: Arc<Limiter>, token: JobToken) -> Result<(), JobError> {
    let (url, headers, dir, fresh, conns, max_retries) = {
        let st = inner.state.lock();
        let d = st.get(id).ok_or_else(JobError::cancelled)?;
        let headers = build_headers(d, &st.settings.user_agent);
        let fresh = d.segments.is_empty() || !d.resumable || !d.part_path().exists();
        (d.url.clone(), headers, d.dir.clone(), fresh, d.connections, st.settings.max_retries)
    };
    std::fs::create_dir_all(&dir)?;

    let mut first = None;
    let file;
    let resumable;
    let total;
    if fresh {
        // Probe with an open-ended range request. A 206 tells us the server
        // supports ranges and the total size; the body is reused by connection #1.
        let resp = with_retries(max_retries, &token, || request(&inner.client, &url, &headers, Some((0, u64::MAX))))
            .await
            .map_err(|mut e| {
                e.per_connection = false;
                e
            })?;
        let (t, ranged) = if resp.status().as_u16() == 206 {
            let t = resp
                .headers()
                .get(header::CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .and_then(parse_content_range)
                .and_then(|(_, t)| t);
            (t, t.is_some())
        } else {
            (resp.content_length(), false)
        };
        let cd_name = resp
            .headers()
            .get(header::CONTENT_DISPOSITION)
            .and_then(|v| v.to_str().ok())
            .and_then(parse_content_disposition)
            .map(|n| sanitize_file_name(&n))
            .filter(|n| !n.is_empty());
        let final_url_name = file_name_from_url(resp.url().as_str());
        let old_part = {
            let st = inner.state.lock();
            st.get(id).map(|d| d.part_path())
        };
        if let Some(p) = old_part {
            remove_file_retrying(&p).await;
        }
        {
            let mut st = inner.state.lock();
            if token.cancelled() {
                return Err(JobError::cancelled());
            }
            let d = st.get_mut(id).ok_or_else(JobError::cancelled)?;
            if !d.name_locked {
                let better = cd_name.or_else(|| {
                    // Prefer the post-redirect URL name if the original had no extension.
                    (!d.file_name.contains('.') && final_url_name.contains('.')).then_some(final_url_name)
                });
                if let Some(n) = better {
                    d.file_name = n;
                    d.category = Category::from_file_name(&d.file_name);
                }
            }
            d.file_name = unique_name(&d.dir, &d.file_name);
            d.total = t;
            d.resumable = ranged;
            d.downloaded = 0;
            d.last_sample = 0;
            d.segments = match t {
                Some(t) if ranged => plan_segments(t, conns),
                Some(t) => vec![Segment { start: 0, end: t, pos: 0 }],
                None => vec![Segment { start: 0, end: u64::MAX, pos: 0 }],
            };
            resumable = ranged;
            total = t;
            // Created while holding the lock, so a concurrent job can't pick the same name.
            let f = open_part(&d.part_path(), true)?;
            if let (Some(t), true) = (t, ranged) {
                f.set_len(t)?;
            }
            file = f;
            st.mark_dirty();
        }
        first = Some(resp);
    } else {
        let (path, r, t) = {
            let st = inner.state.lock();
            let d = st.get(id).ok_or_else(JobError::cancelled)?;
            (d.part_path(), d.resumable, d.total)
        };
        resumable = r;
        total = t;
        // The previous job's handle may take a moment to close on Windows.
        let mut tries = 0;
        file = loop {
            match open_part(&path, false) {
                Ok(f) => break f,
                Err(e) if tries < 20 => {
                    tries += 1;
                    let _ = e;
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
                Err(e) => return Err(e.into()),
            }
        };
    }

    let seg_count = {
        let mut st = inner.state.lock();
        if token.cancelled() {
            return Err(JobError::cancelled());
        }
        let d = st.get_mut(id).ok_or_else(JobError::cancelled)?;
        d.status = Status::Downloading;
        d.segments.len()
    };

    let clients = inner.job_clients();
    let workers = if resumable { (conns.max(1) as usize).max(clients.len()) } else { 1 };
    let ctx = Arc::new(JobCtx {
        inner: inner.clone(),
        id,
        file,
        limiter,
        token: token.clone(),
        assigned: Mutex::new(vec![false; seg_count]),
        first: Mutex::new(first),
        url,
        headers,
        resumable,
        total,
        max_retries,
        workers: AtomicUsize::new(workers),
        net_counters: clients.iter().map(|(n, _)| inner.net_counter(n)).collect(),
        clients,
    });

    let mut set = JoinSet::new();
    for slot in 0..workers {
        let c = ctx.clone();
        let g = token.guard();
        set.spawn(async move {
            let _g = g;
            worker(c, slot).await
        });
    }
    while let Some(r) = set.join_next().await {
        match r {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                set.abort_all();
                return Err(e);
            }
            Err(e) if e.is_cancelled() => return Err(JobError::cancelled()),
            Err(e) => return Err(JobError::fatal(format!("worker crashed: {e}"))),
        }
    }
    if token.cancelled() {
        return Err(JobError::cancelled());
    }

    // Verify and finalise.
    let (part, final_name, dir) = {
        let st = inner.state.lock();
        let d = st.get(id).ok_or_else(JobError::cancelled)?;
        if d.segments.iter().any(|s| !s.done() && s.end != u64::MAX) {
            return Err(JobError::fatal("Download ended with missing data"));
        }
        (d.part_path(), d.file_name.clone(), d.dir.clone())
    };
    ctx.file.sync_all().ok();
    drop(ctx);
    let mut name = final_name;
    if dir.join(&name).exists() {
        name = unique_name(&dir, &name);
    }
    let mut tries = 0;
    loop {
        match std::fs::rename(&part, dir.join(&name)) {
            Ok(()) => break,
            Err(_) if tries < 20 => {
                tries += 1;
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            Err(e) => return Err(e.into()),
        }
    }
    let mut st = inner.state.lock();
    if let Some(d) = st.get_mut(id) {
        d.file_name = name;
        if d.total.is_none() {
            d.total = Some(d.downloaded);
        }
    }
    Ok(())
}

fn plan_segments(total: u64, conns: u8) -> Vec<Segment> {
    if total == 0 {
        return vec![Segment { start: 0, end: 0, pos: 0 }];
    }
    let n = (conns.max(1) as u64).min((total / MIN_SPLIT).max(1));
    let size = total / n;
    (0..n)
        .map(|i| {
            let start = i * size;
            let end = if i == n - 1 { total } else { start + size };
            Segment { start, end, pos: start }
        })
        .collect()
}

async fn with_retries<F, Fut, T>(max: u32, token: &JobToken, mut f: F) -> Result<T, JobError>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, JobError>>,
{
    let mut attempt = 0;
    loop {
        if token.cancelled() {
            return Err(JobError::cancelled());
        }
        match f().await {
            Ok(v) => return Ok(v),
            Err(e) if e.retryable && attempt < max => {
                attempt += 1;
                tokio::time::sleep(backoff(attempt)).await;
            }
            Err(e) => return Err(e),
        }
    }
}

fn backoff(attempt: u32) -> Duration {
    Duration::from_millis((500u64 << attempt.min(6)).min(30_000))
}

impl JobCtx {
    /// Lock the state and get this job's download, unless the job was stopped.
    fn with_download<R>(&self, f: impl FnOnce(&mut Download) -> Result<R, JobError>) -> Result<R, JobError> {
        let mut st = self.inner.state.lock();
        if self.token.cancelled() {
            return Err(JobError::cancelled());
        }
        let d = st.get_mut(self.id).ok_or_else(JobError::cancelled)?;
        f(d)
    }

    /// Claim a segment to work on: an unassigned unfinished one, or split the
    /// largest in-progress segment in half (dynamic segmentation).
    fn claim(&self) -> Option<usize> {
        self.with_download(|d| {
            let mut assigned = self.assigned.lock();
            if assigned.len() < d.segments.len() {
                assigned.resize(d.segments.len(), false);
            }
            if let Some(i) = (0..d.segments.len()).find(|&i| !assigned[i] && !d.segments[i].done()) {
                assigned[i] = true;
                return Ok(Some(i));
            }
            if !self.resumable {
                return Ok(None);
            }
            let Some((i, rem)) = d
                .segments
                .iter()
                .enumerate()
                .filter(|(i, s)| assigned[*i] && s.end != u64::MAX)
                .map(|(i, s)| (i, s.remaining()))
                .max_by_key(|x| x.1)
            else {
                return Ok(None);
            };
            if rem < ENDGAME_SPLIT * 2 {
                return Ok(None);
            }
            let seg = &mut d.segments[i];
            let mid = seg.pos + rem / 2;
            let new = Segment { start: mid, end: seg.end, pos: mid };
            seg.end = mid;
            d.segments.push(new);
            assigned.push(true);
            Ok(Some(d.segments.len() - 1))
        })
        .ok()
        .flatten()
    }

    fn release(&self, idx: usize) {
        if let Some(a) = self.assigned.lock().get_mut(idx) {
            *a = false;
        }
    }

    fn conn_delta(&self, delta: i8) {
        let _ = self.with_download(|d| {
            d.active_connections = (d.active_connections as i16 + delta as i16).max(0) as u8;
            Ok(())
        });
    }

    fn segment(&self, idx: usize) -> Result<(u64, u64), JobError> {
        self.with_download(|d| d.segments.get(idx).map(|s| (s.pos, s.end)).ok_or_else(JobError::cancelled))
    }

    /// Write buffered bytes at the segment's position. Returns true when the
    /// segment is complete.
    fn flush(&self, idx: usize, buf: &mut Vec<u8>) -> Result<bool, JobError> {
        let (pos, end) = self.segment(idx)?;
        if buf.is_empty() {
            return Ok(pos >= end);
        }
        self.token.unflushed.fetch_sub((buf.len() as u64).min(self.token.unflushed.load(Ordering::Relaxed)), Ordering::Relaxed);
        let allowed = (buf.len() as u64).min(end.saturating_sub(pos)) as usize;
        write_at(&self.file, pos, &buf[..allowed])?;
        buf.clear();
        self.with_download(|d| {
            let seg = d.segments.get_mut(idx).ok_or_else(JobError::cancelled)?;
            if seg.pos != pos {
                // Shouldn't happen (only this worker moves pos), but never double count.
                return Err(JobError::cancelled());
            }
            // The segment may have been split while we were writing.
            let counted = (allowed as u64).min(seg.end.saturating_sub(seg.pos));
            seg.pos += allowed as u64;
            let done = seg.done();
            d.downloaded += counted;
            Ok(done)
        })
    }

    async fn fetch_segment(&self, idx: usize, slot: usize) -> Result<(), JobError> {
        let ci = slot % self.clients.len().max(1);
        let (pos, end) = self.with_download(|d| {
            let seg = d.segments.get_mut(idx).ok_or_else(JobError::cancelled)?;
            if !self.resumable && seg.pos > 0 {
                // Server can't resume: start over.
                seg.pos = 0;
                d.downloaded = 0;
                d.last_sample = 0;
            }
            let seg = &d.segments[idx];
            Ok((seg.pos, seg.end))
        })?;
        if pos >= end {
            return Ok(());
        }
        let reuse = if pos == 0 { self.first.lock().take() } else { None };
        let resp = match reuse {
            Some(r) => r,
            None => {
                let range = if self.resumable { Some((pos, end)) } else { None };
                let r = request(&self.clients[ci].1, &self.url, &self.headers, range).await?;
                if self.resumable {
                    if r.status().as_u16() != 206 {
                        return Err(JobError::fatal(
                            "The server no longer supports resuming this file. Use Restart to download it again.",
                        ));
                    }
                    let cr = r.headers().get(header::CONTENT_RANGE).and_then(|v| v.to_str().ok()).and_then(parse_content_range);
                    match cr {
                        Some((start, t)) => {
                            if t.is_some() && t != self.total {
                                return Err(JobError::fatal(
                                    "The file changed on the server. Use Restart to download it again.",
                                ));
                            }
                            if start != pos {
                                return Err(JobError::retry("Server returned the wrong range"));
                            }
                        }
                        None => return Err(JobError::retry("Server sent no Content-Range")),
                    }
                }
                r
            }
        };
        let _conn = ConnGuard::new(self);
        let mut stream = resp.bytes_stream();
        let mut buf: Vec<u8> = Vec::with_capacity(WRITE_BUF);
        loop {
            let next = match tokio::time::timeout(READ_TIMEOUT, stream.next()).await {
                Ok(n) => n,
                Err(_) => {
                    self.flush(idx, &mut buf)?;
                    return Err(JobError::retry("Connection timed out"));
                }
            };
            match next {
                Some(Ok(bytes)) => {
                    self.token.received.fetch_add(bytes.len() as u64, Ordering::Relaxed);
                    self.token.unflushed.fetch_add(bytes.len() as u64, Ordering::Relaxed);
                    self.net_counters[ci].fetch_add(bytes.len() as u64, Ordering::Relaxed);
                    if !self.clients[ci].0.is_empty() {
                        let mut pn = self.token.per_net.lock();
                        match pn.iter_mut().find(|(n, _)| *n == self.clients[ci].0) {
                            Some(e) => e.1 += bytes.len() as u64,
                            None => pn.push((self.clients[ci].0.clone(), bytes.len() as u64)),
                        }
                    }
                    self.inner.global_limiter.acquire(bytes.len()).await;
                    self.limiter.acquire(bytes.len()).await;
                    buf.extend_from_slice(&bytes);
                    if buf.len() >= WRITE_BUF && self.flush(idx, &mut buf)? {
                        return Ok(());
                    }
                }
                Some(Err(e)) => {
                    self.flush(idx, &mut buf)?;
                    return Err(e.into());
                }
                None => {
                    let done = self.flush(idx, &mut buf)?;
                    return self.with_download(|d| {
                        let seg = d.segments.get_mut(idx).ok_or_else(JobError::cancelled)?;
                        if seg.end == u64::MAX {
                            // Unknown length: the stream end is the file end.
                            seg.end = seg.pos;
                            d.total = Some(d.downloaded);
                            Ok(())
                        } else if done {
                            Ok(())
                        } else {
                            Err(JobError::retry("Connection closed early"))
                        }
                    });
                }
            }
        }
    }
}

/// Counts a connection as active only while it is actually receiving data.
struct ConnGuard<'a>(&'a JobCtx);
impl<'a> ConnGuard<'a> {
    fn new(ctx: &'a JobCtx) -> Self {
        ctx.conn_delta(1);
        Self(ctx)
    }
}
impl Drop for ConnGuard<'_> {
    fn drop(&mut self) {
        self.0.conn_delta(-1);
    }
}

async fn worker(ctx: Arc<JobCtx>, slot: usize) -> Result<(), JobError> {
    let mut first_connection = true;
    let res = loop {
        let Some(idx) = ctx.claim() else { break Ok(()) };
        let mut attempt = 0;
        let res = loop {
            match ctx.fetch_segment(idx, slot).await {
                Ok(()) => break Ok(()),
                Err(e) if e.retryable && attempt < ctx.max_retries => {
                    attempt += 1;
                    tokio::time::sleep(backoff(attempt)).await;
                }
                Err(e) => break Err(e),
            }
        };
        ctx.release(idx);
        if let Err(e) = res {
            // If other connections are still running, give the segment back to
            // them instead of failing the whole download (servers often refuse
            // extra connections).
            let others = ctx.workers.load(Ordering::SeqCst) > 1;
            if e.per_connection && others && !ctx.token.cancelled() {
                break Ok(());
            }
            // The first connection hitting HTTP 4xx on the very first try is a real failure.
            let _ = first_connection;
            break Err(e);
        }
        first_connection = false;
    };
    ctx.workers.fetch_sub(1, Ordering::SeqCst);
    // Last worker out: anything left unclaimed (released by failed peers) is
    // picked up here before giving up.
    if res.is_ok() && ctx.workers.load(Ordering::SeqCst) == 0 && !ctx.token.cancelled() {
        let leftover = ctx
            .with_download(|d| Ok(d.segments.iter().any(|s| !s.done() && s.end != u64::MAX)))
            .unwrap_or(false);
        if leftover {
            ctx.workers.fetch_add(1, Ordering::SeqCst);
            return Box::pin(worker(ctx, slot)).await;
        }
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_disposition() {
        assert_eq!(parse_content_disposition("attachment; filename=\"a b.zip\"").as_deref(), Some("a b.zip"));
        assert_eq!(
            parse_content_disposition("attachment; filename=x.bin; filename*=UTF-8''r%C3%A9sum%C3%A9.pdf").as_deref(),
            Some("résumé.pdf")
        );
        assert_eq!(parse_content_disposition("attachment; filename*=UTF-8'en'na%20me.pdf").as_deref(), Some("na me.pdf"));
        assert_eq!(parse_content_disposition("attachment; filename = \"semi;colon.txt\"").as_deref(), Some("semi;colon.txt"));
        assert_eq!(parse_content_disposition("attachment; filename*=iso-8859-1''caf%E9.txt").as_deref(), Some("café.txt"));
        assert_eq!(parse_content_disposition("inline").as_deref(), None);
    }

    #[test]
    fn content_range() {
        assert_eq!(parse_content_range("bytes 0-1023/4096"), Some((0, Some(4096))));
        assert_eq!(parse_content_range("bytes 100-200/*"), Some((100, None)));
        assert_eq!(parse_content_range("garbage"), None);
    }

    #[test]
    fn segments_cover_file() {
        let s = plan_segments(10_000_000, 8);
        assert_eq!(s.len(), 8);
        assert_eq!(s[0].start, 0);
        assert_eq!(s.last().unwrap().end, 10_000_000);
        for w in s.windows(2) {
            assert_eq!(w[0].end, w[1].start);
        }
        assert_eq!(plan_segments(100, 8).len(), 1);
        assert!(plan_segments(0, 8)[0].done());
    }

    #[test]
    fn reserved_names() {
        assert_eq!(sanitize_file_name("CON.txt"), "_CON.txt");
        assert_eq!(sanitize_file_name("com1"), "_com1");
        assert_eq!(sanitize_file_name("console.txt"), "console.txt");
        assert_eq!(sanitize_file_name("a/b:c?.zip"), "a_b_c_.zip");
        let long = format!("{}.zip", "x".repeat(400));
        let s = sanitize_file_name(&long);
        assert!(s.len() <= 200 && s.ends_with(".zip"));
    }

    #[test]
    fn schedule_crossing() {
        use chrono::TimeZone;
        let t = |h, m, s| chrono::Local.with_ymd_and_hms(2026, 1, 2, h, m, s).unwrap();
        assert!(time_crossed(&t(1, 59, 59), &t(2, 0, 0), 2, 0));
        assert!(time_crossed(&t(1, 59, 0), &t(2, 3, 0), 2, 0)); // stalled tick
        assert!(!time_crossed(&t(2, 0, 0), &t(2, 0, 1), 2, 0)); // already fired
        assert!(time_crossed(&t(23, 59, 59), &(t(0, 0, 0) + chrono::Duration::days(1)), 0, 0));
    }
}

/// End-to-end tests against `tools/test-server.js` (run it first, port 8765).
/// `cargo test -- --ignored --test-threads=1`
#[cfg(test)]
mod e2e {
    use super::*;

    fn engine(tag: &str) -> (Engine, PathBuf) {
        let base = std::env::temp_dir().join(format!("fdm-e2e-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("dl")).unwrap();
        // SAFETY: tests run single-threaded (--test-threads=1).
        unsafe { std::env::set_var("FDM_DATA_DIR", base.join("data")) };
        (Engine::new(), base.join("dl"))
    }

    fn add(e: &Engine, dir: &Path, path: &str, conns: u8) -> DownloadId {
        e.add(NewDownload {
            url: format!("http://127.0.0.1:8765{path}"),
            file_name: None,
            dir: dir.to_path_buf(),
            category: None,
            connections: conns,
            start_now: true,
            referrer: None,
            cookies: None,
            user_agent: None,
            media: None,
        })
    }

    fn get(e: &Engine, id: DownloadId) -> Download {
        e.inner.state.lock().get(id).cloned().unwrap()
    }

    fn wait(e: &Engine, id: DownloadId, secs: u64) -> Download {
        let t = Instant::now();
        loop {
            let d = get(e, id);
            if matches!(d.status, Status::Completed | Status::Failed) || t.elapsed().as_secs() > secs {
                return d;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
    }

    fn xorshift(size: usize, seed: u32) -> Vec<u8> {
        let mut b = vec![0u8; size];
        let mut x = seed;
        for i in (0..size).step_by(4) {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            b[i..i + 4].copy_from_slice(&x.to_le_bytes());
        }
        b
    }

    fn check(d: &Download, size: usize, seed: u32) {
        assert_eq!(d.status, Status::Completed, "error: {:?}", d.error);
        let got = std::fs::read(d.final_path()).unwrap();
        assert_eq!(got.len(), size);
        assert!(got == xorshift(size, seed), "content mismatch");
        assert!(!d.part_path().exists());
        assert_eq!(d.downloaded, size as u64, "progress accounting");
    }

    fn server(cmd: &str) {
        let _ = std::process::Command::new("curl").args(["-s", &format!("http://127.0.0.1:8765/{cmd}")]).output();
    }

    #[test]
    #[ignore]
    fn multi_segment() {
        let (e, dir) = engine("multi");
        let id = add(&e, &dir, "/big.bin", 8);
        let t = Instant::now();
        let d = wait(&e, id, 60);
        println!("48 MiB in {:?}", t.elapsed());
        check(&d, 48 << 20, 1);
        assert!(d.resumable);
    }

    #[test]
    #[ignore]
    fn no_range_and_names() {
        let (e, dir) = engine("norange");
        let a = add(&e, &dir, "/norange.bin", 8);
        let b = add(&e, &dir, "/named", 4);
        let da = wait(&e, a, 60);
        check(&da, 6 << 20, 2);
        assert!(!da.resumable);
        let db = wait(&e, b, 60);
        assert_eq!(db.file_name, "report final.pdf");
        assert_eq!(db.category, Category::Documents);
        check(&db, 3 << 20, 3);
    }

    #[test]
    #[ignore]
    fn pause_resume_and_limit() {
        let (e, dir) = engine("pause");
        let id = add(&e, &dir, "/slow.bin", 4);
        std::thread::sleep(Duration::from_millis(400));
        e.pause(id);
        let mid = get(&e, id);
        assert_eq!(mid.status, Status::Paused);
        assert!(mid.downloaded > 0 && mid.downloaded < (8 << 20), "downloaded {}", mid.downloaded);
        std::thread::sleep(Duration::from_millis(300));
        e.start(id);
        check(&wait(&e, id, 60), 8 << 20, 4);

        // global limiter: 3 MiB at 1 MiB/s should take ~3 s
        e.inner.state.lock().settings.speed_limit_kib = 1049;
        std::thread::sleep(Duration::from_millis(600));
        let t = Instant::now();
        let id = add(&e, &dir, "/named", 4);
        let d = wait(&e, id, 60);
        let secs = t.elapsed().as_secs_f64();
        println!("3 MiB limited to 1 MiB/s took {secs:.2}s");
        assert!(secs > 2.0, "limiter too loose: {secs}");
        check(&d, 3 << 20, 3);
    }

    /// Hammer pause/start/restart quickly: must never crash or corrupt.
    #[test]
    #[ignore]
    fn rapid_pause_restart_is_safe() {
        let (e, dir) = engine("rapid");
        let id = add(&e, &dir, "/big.bin", 8);
        for i in 0..25 {
            std::thread::sleep(Duration::from_millis(15 + (i % 5) * 7));
            match i % 3 {
                0 => {
                    e.pause(id);
                    e.start(id);
                }
                1 => e.restart(id),
                _ => {
                    e.pause(id);
                    std::thread::sleep(Duration::from_millis(5));
                    e.start(id);
                }
            }
        }
        e.start(id);
        check(&wait(&e, id, 90), 48 << 20, 1);
        let leftovers: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|f| f.file_name()).collect();
        assert_eq!(leftovers.len(), 1, "stray files: {leftovers:?}");
    }

    /// A connection that goes silent must be retried, not hang forever.
    #[test]
    #[ignore]
    fn recovers_from_stalled_connection() {
        let (e, dir) = engine("stall");
        let id = add(&e, &dir, "/stall-once.bin", 1);
        check(&wait(&e, id, 60), 6 << 20, 9);
    }

    /// A server that stops answering ends in Failed (with retries), never stuck in Downloading.
    #[test]
    #[ignore]
    fn unresponsive_server_fails_cleanly() {
        let (e, dir) = engine("hang");
        e.inner.state.lock().settings.max_retries = 1;
        let id = add(&e, &dir, "/hang.bin", 2);
        let d = wait(&e, id, 60);
        assert_eq!(d.status, Status::Failed, "status {:?}", d.status);
        println!("hang -> {:?}", d.error);
    }

    /// Network bonding: connections are spread over every selected adapter.
    #[test]
    #[ignore]
    fn bonding_uses_every_adapter() {
        let (e, dir) = engine("bond");
        unsafe { std::env::set_var("FDM_TEST_ADAPTERS", "Link A=127.0.0.1,Link B=127.0.0.2") };
        {
            let mut st = e.inner.state.lock();
            st.settings.bond_networks = true;
            st.settings.networks = vec!["Link A".into(), "Link B".into()];
        }
        server("peers-reset");
        let id = add(&e, &dir, "/big.bin", 8);
        let d = wait(&e, id, 60);
        unsafe { std::env::remove_var("FDM_TEST_ADAPTERS") };
        check(&d, 48 << 20, 1);
        let out = std::process::Command::new("curl").args(["-s", "http://127.0.0.1:8765/peers"]).output().unwrap();
        let peers = String::from_utf8_lossy(&out.stdout).to_string();
        println!("peers: {peers}");
        assert!(peers.contains("127.0.0.2") && peers.contains("127.0.0.1"), "only {peers}");
        let rx = e.inner.net_rx.lock();
        let a = rx.get("Link A").map(|c| c.load(Ordering::Relaxed)).unwrap_or(0);
        let b = rx.get("Link B").map(|c| c.load(Ordering::Relaxed)).unwrap_or(0);
        println!("Link A {a} bytes, Link B {b} bytes");
        assert!(b > 0);
    }

    #[test]
    #[ignore]
    fn reports_active_connections() {
        let (e, dir) = engine("conns");
        let id = add(&e, &dir, "/slow.bin", 4);
        std::thread::sleep(Duration::from_millis(500));
        let d = get(&e, id);
        assert!(d.active_connections >= 2, "active connections {}", d.active_connections);
        e.pause(id);
    }

    #[test]
    #[ignore]
    fn retries_flaky_server() {
        let (e, dir) = engine("flaky");
        let id = add(&e, &dir, "/flaky.bin", 6);
        check(&wait(&e, id, 90), 16 << 20, 5);
    }

    /// The server allows only 2 parallel connections and answers 503 to the rest.
    #[test]
    #[ignore]
    fn survives_connection_limit() {
        let (e, dir) = engine("limit");
        let id = add(&e, &dir, "/limited.bin", 8);
        check(&wait(&e, id, 120), 12 << 20, 6);
    }

    #[test]
    #[ignore]
    fn detects_changed_remote_file() {
        let (e, dir) = engine("changed");
        server("version?v=1");
        let id = add(&e, &dir, "/versioned.bin", 2);
        std::thread::sleep(Duration::from_millis(700));
        e.pause(id);
        server("version?v=2");
        e.start(id);
        let d = wait(&e, id, 30);
        server("version?v=1");
        assert_eq!(d.status, Status::Failed);
        assert!(d.error.unwrap_or_default().contains("changed"));
        // Restart fetches the new file cleanly.
        server("version?v=2");
        e.restart(id);
        let d = wait(&e, id, 60);
        server("version?v=1");
        assert_eq!(d.status, Status::Completed, "{:?}", d.error);
    }

    #[test]
    #[ignore]
    fn delete_never_touches_unrelated_files() {
        let (e, dir) = engine("delete");
        std::fs::write(dir.join("missing.zip"), b"precious").unwrap();
        let id = add(&e, &dir, "/missing.zip", 2);
        let d = wait(&e, id, 30);
        assert_eq!(d.status, Status::Failed);
        e.remove(id, true);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(std::fs::read(dir.join("missing.zip")).unwrap(), b"precious");
    }

    #[test]
    #[ignore]
    fn persisted_state_resumes() {
        let (e, dir) = engine("persist");
        let id = add(&e, &dir, "/slow.bin", 2);
        std::thread::sleep(Duration::from_millis(1000));
        e.pause(id);
        e.save_now();
        drop(e);
        // New engine instance reading the same state file.
        let e2 = Engine::new();
        let d = get(&e2, id);
        assert!(d.downloaded > 0 && d.status == Status::Paused);
        e2.start(id);
        check(&wait(&e2, id, 60), 8 << 20, 4);
    }

    #[test]
    #[ignore]
    fn corrupt_state_is_kept() {
        let base = std::env::temp_dir().join(format!("fdm-e2e-corrupt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        std::fs::write(base.join("state.json"), b"{ not json").unwrap();
        unsafe { std::env::set_var("FDM_DATA_DIR", &base) };
        let e = Engine::new();
        assert!(e.inner.state.lock().notice.is_some());
        let backups = std::fs::read_dir(&base).unwrap().flatten().filter(|f| f.file_name().to_string_lossy().contains(".bad-")).count();
        assert_eq!(backups, 1);
    }
}

/// What a quick look at a URL tells us before downloading.
#[derive(Clone, Debug, Default)]
pub struct ProbeInfo {
    pub url: String,
    pub file_name: Option<String>,
    pub size: Option<u64>,
    pub resumable: bool,
    pub error: Option<String>,
}

async fn probe_url(inner: &Inner, url: &str, referrer: Option<String>, cookies: Option<String>, ua: Option<String>) -> ProbeInfo {
    let headers = {
        let st = inner.state.lock();
        let tmp = Download {
            id: 0,
            url: url.to_string(),
            referrer,
            cookies,
            user_agent: ua,
            file_name: String::new(),
            name_locked: false,
            dir: PathBuf::new(),
            category: Category::Other,
            total: None,
            downloaded: 0,
            segments: vec![],
            resumable: false,
            connections: 1,
            speed_limit: 0,
            status: Status::Queued,
            error: None,
            added: chrono::Local::now(),
            finished: None,
            speed: 0.0,
            last_sample: 0,
            pending: 0,
            active_ms: 0,
            active_connections: 0,
            sched_paused: false,
            media: None,
            note: None,
            net_share: vec![],
        };
        build_headers(&tmp, &st.settings.user_agent)
    };
    let mut info = ProbeInfo { url: url.to_string(), ..Default::default() };
    // A one-byte range request: tells us the size, range support and name
    // without downloading the file.
    match tokio::time::timeout(Duration::from_secs(12), request(&inner.client, url, &headers, Some((0, 1)))).await {
        Ok(Ok(resp)) => {
            if resp.status().as_u16() == 206 {
                info.size = resp
                    .headers()
                    .get(header::CONTENT_RANGE)
                    .and_then(|v| v.to_str().ok())
                    .and_then(parse_content_range)
                    .and_then(|(_, t)| t);
                info.resumable = info.size.is_some();
            } else {
                info.size = resp.content_length();
            }
            let cd = resp
                .headers()
                .get(header::CONTENT_DISPOSITION)
                .and_then(|v| v.to_str().ok())
                .and_then(parse_content_disposition)
                .map(|n| sanitize_file_name(&n))
                .filter(|n| !n.is_empty());
            let from_url = file_name_from_url(resp.url().as_str());
            info.file_name = cd.or(Some(from_url));
        }
        Ok(Err(e)) => info.error = Some(e.msg),
        Err(_) => info.error = Some("The server didn't respond".into()),
    }
    info
}
