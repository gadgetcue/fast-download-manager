//! Data model shared by the engine and the UI. Everything here is plain data
//! and (de)serialisable so the whole app state can be persisted as JSON.

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub type DownloadId = u64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    /// Waiting for a free slot in the queue.
    Queued,
    /// Connecting / probing the server.
    Connecting,
    Downloading,
    Paused,
    Completed,
    Failed,
}

impl Status {
    pub fn is_active(self) -> bool {
        matches!(self, Status::Connecting | Status::Downloading)
    }
    pub fn label(self) -> &'static str {
        match self {
            Status::Queued => "Queued",
            Status::Connecting => "Connecting…",
            Status::Downloading => "Downloading",
            Status::Paused => "Paused",
            Status::Completed => "Completed",
            Status::Failed => "Failed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Category {
    Video,
    Music,
    Documents,
    Compressed,
    Programs,
    Images,
    Other,
}

impl Category {
    pub const ALL: [Category; 7] = [
        Category::Video,
        Category::Music,
        Category::Documents,
        Category::Compressed,
        Category::Programs,
        Category::Images,
        Category::Other,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Category::Video => "Video",
            Category::Music => "Music",
            Category::Documents => "Documents",
            Category::Compressed => "Compressed",
            Category::Programs => "Programs",
            Category::Images => "Images",
            Category::Other => "Other",
        }
    }

    pub fn from_file_name(name: &str) -> Category {
        let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
        match ext.as_str() {
            "mp4" | "mkv" | "avi" | "mov" | "wmv" | "flv" | "webm" | "m4v" | "mpg" | "mpeg" | "3gp" | "ts" => {
                Category::Video
            }
            "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" | "wma" | "opus" | "aiff" => Category::Music,
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "rtf" | "odt" | "ods" | "epub"
            | "csv" | "md" => Category::Documents,
            "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "tgz" | "zst" | "iso" | "dmg" | "img" => {
                Category::Compressed
            }
            "exe" | "msi" | "msix" | "apk" | "deb" | "rpm" | "appimage" | "pkg" | "bin" | "run" | "jar" => {
                Category::Programs
            }
            "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "svg" | "tif" | "tiff" | "heic" | "avif" => {
                Category::Images
            }
            _ => Category::Other,
        }
    }
}

/// A byte range of the file fetched by one connection.
/// `end` is exclusive; `u64::MAX` means "until the server closes the stream".
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Segment {
    pub start: u64,
    pub end: u64,
    /// Next byte to be written.
    pub pos: u64,
}

impl Segment {
    pub fn remaining(&self) -> u64 {
        self.end.saturating_sub(self.pos)
    }
    pub fn done(&self) -> bool {
        self.pos >= self.end
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Download {
    pub id: DownloadId,
    pub url: String,
    #[serde(default)]
    pub referrer: Option<String>,
    #[serde(default)]
    pub cookies: Option<String>,
    #[serde(default)]
    pub user_agent: Option<String>,
    pub file_name: String,
    /// True when the user typed the name (don't override from Content-Disposition).
    #[serde(default)]
    pub name_locked: bool,
    pub dir: PathBuf,
    pub category: Category,
    pub total: Option<u64>,
    pub downloaded: u64,
    #[serde(default)]
    pub segments: Vec<Segment>,
    pub resumable: bool,
    pub connections: u8,
    /// Per-download speed limit in bytes/second (0 = unlimited).
    #[serde(default)]
    pub speed_limit: u64,
    pub status: Status,
    pub error: Option<String>,
    pub added: DateTime<Local>,
    pub finished: Option<DateTime<Local>>,

    // ---- runtime only ----
    #[serde(skip)]
    pub speed: f64,
    #[serde(skip)]
    pub last_sample: u64,
    /// Bytes received but still buffered in memory (not yet written), so the shown
    /// progress follows the wire instead of lagging by whole write buffers.
    #[serde(skip)]
    pub pending: u64,
    /// Milliseconds this download has spent actively downloading (saved, so the
    /// "Finished in 2m 14s" figure survives pauses and restarts).
    #[serde(default)]
    pub active_ms: u64,
    #[serde(skip)]
    pub active_connections: u8,
    /// Bytes received through each network while bonding (this run).
    #[serde(skip)]
    pub net_share: Vec<(String, u64)>,
    /// Last-Modified (or ETag) of the file, to check it is unchanged when resuming.
    #[serde(default)]
    pub validator: Option<String>,
    /// Set for video/audio pages handled by the media engine (yt-dlp).
    #[serde(default)]
    pub media: Option<crate::media::MediaSpec>,
    /// Transient status shown instead of progress ("Merging video and audio…").
    #[serde(skip)]
    pub note: Option<String>,
    /// Paused by the scheduler's stop time (so its start time resumes only these).
    #[serde(default)]
    pub sched_paused: bool,
    /// Video downloads: the folder, inside `dir`, that holds this job's unfinished pieces.
    #[serde(default)]
    pub job_dir: Option<String>,
}

impl Download {
    pub fn final_path(&self) -> PathBuf {
        self.dir.join(&self.file_name)
    }
    pub fn work_path(&self) -> Option<PathBuf> {
        self.job_dir.as_ref().filter(|n| !n.is_empty()).map(|n| self.dir.join(n))
    }
    /// Is there a partly downloaded file that removing this item would delete?
    pub fn has_partial(&self) -> bool {
        self.status != Status::Completed && (!self.segments.is_empty() || (self.media.is_some() && self.job_dir.is_some()))
    }
    pub fn part_path(&self) -> PathBuf {
        self.dir.join(format!("{}.fdmpart", self.file_name))
    }
    /// Bytes downloaded so far, including data still buffered in memory.
    pub fn shown(&self) -> u64 {
        let n = self.downloaded + self.pending;
        match self.total {
            Some(t) if t > 0 => n.min(t),
            _ => n,
        }
    }
    pub fn progress(&self) -> Option<f32> {
        match self.total {
            Some(t) if t > 0 => Some((self.shown() as f64 / t as f64).clamp(0.0, 1.0) as f32),
            Some(_) if self.status == Status::Completed => Some(1.0),
            _ => None,
        }
    }
    pub fn eta_secs(&self) -> Option<u64> {
        let t = self.total?;
        if self.speed < 1.0 {
            return None;
        }
        Some((t.saturating_sub(self.shown()) as f64 / self.speed) as u64)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Schedule {
    pub enabled: bool,
    pub start_hour: u8,
    pub start_minute: u8,
    pub stop_enabled: bool,
    pub stop_hour: u8,
    pub stop_minute: u8,
}

impl Default for Schedule {
    fn default() -> Self {
        Self { enabled: false, start_hour: 2, start_minute: 0, stop_enabled: false, stop_hour: 7, stop_minute: 0 }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub download_dir: PathBuf,
    pub category_folders: bool,
    pub max_concurrent: usize,
    pub connections: u8,
    /// Global speed limit in KiB/s (0 = unlimited).
    pub speed_limit_kib: u64,
    pub max_retries: u32,
    pub clipboard_monitor: bool,
    pub confirm_browser_downloads: bool,
    /// Show the "New Download" confirmation for links picked up from the clipboard (off: they just start).
    pub confirm_clipboard_downloads: bool,
    /// A small rename / save-location window for downloads that come from the browser.
    pub quick_popup: bool,
    /// A small "Download complete" popup (Open / Show in folder / Share / Delete) with a 10 second
    /// countdown, shown when a download finishes while the app sits in the tray.
    pub finish_popup: bool,
    /// Show the floating "Download video" pop-up on videos in the browser extension.
    pub video_popup: bool,
    pub schedule: Schedule,
    pub vibrancy: bool,
    /// Windows: blurred, see-through sidebar.
    pub sidebar_blur: bool,
    /// Windows: 0 = macOS traffic lights, 1 = Windows caption buttons.
    pub window_buttons: u8,
    /// 0 = follow the system, 1 = light, 2 = dark.
    pub theme: u8,
    /// Look of dark mode: 0 Graphite, 1 Midnight, 2 OLED black, 3 Mocha, 4 Plum.
    pub dark_style: u8,
    /// Accent colour: index into the accent list (0 = blue).
    pub accent: u8,
    /// Reduce motion: fades stay, movement and scaling are switched off.
    pub reduce_motion: bool,
    /// Extra interface scale on top of the display's DPI scale.
    pub ui_scale: f32,
    /// Browser whose cookies yt-dlp may use for sites that need a login ("" = none).
    pub media_cookies_browser: String,
    /// Spread each download's connections over several network adapters.
    pub bond_networks: bool,
    /// Adapter names used when bonding.
    pub networks: Vec<String>,
    pub user_agent: String,
    /// Start hidden in the notification area when signing in to Windows.
    pub start_with_windows: bool,
    /// Don't let the computer sleep while something is downloading.
    pub keep_awake: bool,
    /// List order: 0 date added, 1 name, 2 size.
    pub sort: u8,
    pub sort_reverse: bool,
}

impl Default for Settings {
    fn default() -> Self {
        let dir = directories::UserDirs::new()
            .and_then(|u| u.download_dir().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        Self {
            download_dir: dir,
            category_folders: false,
            max_concurrent: 3,
            connections: 8,
            speed_limit_kib: 0,
            max_retries: 5,
            clipboard_monitor: true,
            confirm_browser_downloads: true,
            confirm_clipboard_downloads: false,
            quick_popup: true,
            finish_popup: true,
            video_popup: true,
            schedule: Schedule::default(),
            vibrancy: true,
            sidebar_blur: true,
            window_buttons: 0,
            theme: 0,
            dark_style: 0,
            accent: 0,
            reduce_motion: false,
            ui_scale: 1.0,
            media_cookies_browser: String::new(),
            bond_networks: false,
            networks: vec![],
            user_agent: format!("FastDownloadManager/{}", env!("CARGO_PKG_VERSION")),
            start_with_windows: false,
            keep_awake: true,
            sort: 0,
            sort_reverse: false,
        }
    }
}

/// A download request coming from the browser, the clipboard or the command line,
/// waiting for the user to confirm it in the "New Download" sheet.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AddRequest {
    pub url: String,
    #[serde(default)]
    pub filename: Option<String>,
    #[serde(default)]
    pub referrer: Option<String>,
    #[serde(default)]
    pub cookies: Option<String>,
    #[serde(default, rename = "userAgent")]
    pub user_agent: Option<String>,
    /// The browser asked for the page's video/audio (media engine).
    #[serde(default)]
    pub media: bool,
    /// Who sent it ("cli" for the command line; browser otherwise).
    #[serde(default)]
    pub from: Option<String>,
    /// Skip the confirmation sheet.
    #[serde(default)]
    pub silent: bool,
    #[serde(skip)]
    pub source: &'static str,
}

/// Best-effort file name from a URL path.
pub fn file_name_from_url(url: &str) -> String {
    let parsed = url::Url::parse(url).ok();
    let seg = parsed
        .as_ref()
        .and_then(|u| u.path_segments())
        .and_then(|s| s.filter(|x| !x.is_empty()).next_back().map(|s| s.to_string()))
        .unwrap_or_default();
    let decoded = percent_encoding::percent_decode_str(&seg).decode_utf8_lossy().to_string();
    let clean = sanitize_file_name(&decoded);
    if clean.is_empty() {
        parsed.and_then(|u| u.host_str().map(|h| format!("{h}.html"))).unwrap_or_else(|| "download".into())
    } else {
        clean
    }
}

pub fn sanitize_file_name(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '_' } else { c })
        .collect();
    // Windows silently drops trailing dots and spaces, so remove any mix of them.
    let s = s.trim_matches(|c: char| c == '.' || c.is_whitespace()).to_string();
    // Windows device names can't be used as file names on any drive.
    let stem = s.split('.').next().unwrap_or("").trim().to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit());
    let s = if reserved { format!("_{s}") } else { s };
    // Keep names within common file-system limits (255 bytes), preserving the extension.
    if s.len() > 200 {
        let (stem, ext) = s.rsplit_once('.').filter(|(_, e)| e.len() <= 12).unwrap_or((&s, ""));
        let mut cut = 190.min(stem.len());
        while !stem.is_char_boundary(cut) {
            cut -= 1;
        }
        return if ext.is_empty() { stem[..cut].to_string() } else { format!("{}.{ext}", &stem[..cut]) };
    }
    s
}

pub fn fmt_bytes(b: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = b as f64;
    let mut i = 0;
    // Same convention as Windows Explorer: 1 MB = 1024 KB, so sizes match what Explorer shows.
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 { format!("{b} B") } else if v >= 100.0 { format!("{v:.0} {}", U[i]) } else { format!("{v:.1} {}", U[i]) }
}

/// "2m 14s", "1h 4m", "14s": how long something took.
pub fn fmt_took(secs: u64) -> String {
    if secs >= 3600 {
        format!("{}h {}m", secs / 3600, (secs % 3600) / 60)
    } else if secs >= 60 {
        format!("{}m {}s", secs / 60, secs % 60)
    } else {
        format!("{}s", secs.max(1))
    }
}

pub fn fmt_eta(secs: u64) -> String {
    if secs >= 3600 {
        format!("{}h {}m left", secs / 3600, (secs % 3600) / 60)
    } else if secs >= 60 {
        format!("{}m {}s left", secs / 60, secs % 60)
    } else {
        format!("{secs}s left")
    }
}
