//! Video and audio from YouTube (up to 8K, Shorts), Instagram (Reels), TikTok,
//! Facebook, X, Reddit, Vimeo and 1,000+ other sites.
//!
//! Site extraction is delegated to yt-dlp (the maintained open-source
//! extractor) and merging / MP3 conversion to ffmpeg. Both are fetched on first
//! use into the app's data folder, so the installer itself stays small. yt-dlp
//! keeps itself up to date (sites change often).

use crate::engine::{Inner, Limiter};
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaMode {
    /// Video with audio, merged into MP4.
    Video,
    /// Best audio stream as-is (M4A / Opus / WebM).
    Audio,
    /// Audio converted to MP3 320 kbps.
    Mp3,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MediaSpec {
    pub mode: MediaMode,
    /// Maximum height for video (None = best available).
    pub height: Option<u32>,
    pub title: String,
    /// MP3 bitrate in kbps (None = best, 320).
    #[serde(default)]
    pub kbps: Option<u32>,
    /// Vertical video (Shorts, Reels): the quality names the width, not the height.
    #[serde(default)]
    pub portrait: bool,
    /// File name chosen by the user (without extension); None = the video's own title.
    #[serde(default)]
    pub name: Option<String>,
    /// Expected size of the streams that get downloaded, so the total shown stays steady
    /// instead of growing when the audio stream starts after the video.
    #[serde(default)]
    pub est: Option<u64>,
}

impl MediaSpec {
    fn selector(&self) -> String {
        match (self.mode, self.height) {
            (MediaMode::Video, Some(h)) if self.portrait => format!("bv*[width<={h}]+ba/b[width<={h}]/bv*+ba/b"),
            (MediaMode::Video, Some(h)) => format!("bv*[height<={h}]+ba/b[height<={h}]/bv*+ba/b"),
            (MediaMode::Video, None) => "bv*+ba/b".into(),
            (MediaMode::Audio | MediaMode::Mp3, _) => "ba/b".into(),
        }
    }
}

pub fn quality_label(h: u32) -> String {
    match h {
        4320.. => format!("{h}p 8K"),
        2160.. => format!("{h}p 4K"),
        1440.. => format!("{h}p 2K"),
        1080.. => format!("{h}p HD"),
        _ => format!("{h}p"),
    }
}

/// One entry of the quality menu.
#[derive(Clone, Debug)]
pub struct MediaChoice {
    pub spec: MediaSpec,
    pub label: String,
    pub size: Option<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct MediaInfo {
    pub url: String,
    pub title: String,
    pub uploader: Option<String>,
    pub duration: Option<f64>,
    pub choices: Vec<MediaChoice>,
    pub error: Option<String>,
    /// Shown while yt-dlp is being set up.
    pub status: Option<String>,
}

const MEDIA_HOSTS: &[&str] = &[
    "youtube.com", "youtu.be", "youtube-nocookie.com", "instagram.com", "facebook.com", "fb.watch", "tiktok.com",
    "twitter.com", "x.com", "reddit.com", "redd.it", "vimeo.com", "dailymotion.com", "twitch.tv", "soundcloud.com",
    "pinterest.com", "linkedin.com", "threads.net", "snapchat.com", "bilibili.com", "streamable.com", "tumblr.com",
    "bandcamp.com", "mixcloud.com", "rumble.com", "ok.ru", "vk.com", "9gag.com", "imgur.com", "kick.com",
];

/// Does this look like a page whose video/audio should go through the media engine?
pub fn is_media_url(url: &str) -> bool {
    let Ok(u) = url::Url::parse(url) else { return false };
    let Some(host) = u.host_str() else { return false };
    let host = host.trim_start_matches("www.").trim_start_matches("m.");
    // A direct file link (…/video.mp4) is better served by the normal engine.
    let name = file_name_from_url(url);
    let direct = Category::from_file_name(&name) != Category::Other && name.contains('.');
    !direct && MEDIA_HOSTS.iter().any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

// ---------------------------------------------------------------------------
// Tools (yt-dlp, ffmpeg)
// ---------------------------------------------------------------------------

pub fn tools_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("tools")
}

fn ytdlp_path(data_dir: &Path) -> PathBuf {
    tools_dir(data_dir).join(if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" })
}

fn exe(name: &str) -> String {
    if cfg!(windows) { format!("{name}.exe") } else { name.to_string() }
}

fn command(program: &Path) -> tokio::process::Command {
    let mut c = tokio::process::Command::new(program);
    c.stdin(Stdio::null()).kill_on_drop(true).env("PYTHONIOENCODING", "utf-8").env("PYTHONUTF8", "1");
    #[cfg(windows)]
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    c
}

/// Download a file with progress callbacks (used for the tools).
async fn fetch_to(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    mut progress: impl FnMut(u64, Option<u64>),
) -> Result<(), String> {
    let mut attempt = 0;
    loop {
        attempt += 1;
        match fetch_once(client, url, dest, &mut progress).await {
            Err(_) if attempt < 4 => tokio::time::sleep(Duration::from_secs(2 * attempt)).await,
            r => return r,
        }
    }
}

async fn fetch_once(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    progress: &mut impl FnMut(u64, Option<u64>),
) -> Result<(), String> {
    use futures_util::StreamExt;
    let resp = client.get(url).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {} for {url}", resp.status()));
    }
    let total = resp.content_length();
    let tmp = dest.with_extension("download");
    let mut f = tokio::fs::File::create(&tmp).await.map_err(|e| e.to_string())?;
    let mut got = 0u64;
    let mut s = resp.bytes_stream();
    while let Some(chunk) = s.next().await {
        let chunk = chunk.map_err(|e| e.to_string())?;
        f.write_all(&chunk).await.map_err(|e| e.to_string())?;
        got += chunk.len() as u64;
        progress(got, total);
    }
    f.flush().await.map_err(|e| e.to_string())?;
    drop(f);
    tokio::fs::rename(&tmp, dest).await.map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dest, std::fs::Permissions::from_mode(0o755));
    }
    Ok(())
}

/// Two video downloads starting together must not both write the same tool file.
static SETUP: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Make sure yt-dlp is present (downloading it the first time) and reasonably fresh.
pub async fn ensure_ytdlp(inner: &Inner, mut status: impl FnMut(String)) -> Result<PathBuf, String> {
    let dir = tools_dir(inner.data_dir());
    let _ = std::fs::create_dir_all(&dir);
    let path = ytdlp_path(inner.data_dir());
    let _setup = SETUP.lock().await;
    if !path.exists() {
        let asset = if cfg!(windows) {
            "yt-dlp.exe"
        } else if cfg!(target_os = "macos") {
            "yt-dlp_macos"
        } else if cfg!(target_arch = "aarch64") {
            "yt-dlp_linux_aarch64"
        } else {
            "yt-dlp_linux"
        };
        let url = format!("https://github.com/yt-dlp/yt-dlp/releases/latest/download/{asset}");
        status("Setting up video downloads (one-time)…".into());
        fetch_to(inner.http(), &url, &path, |g, t| {
            if let Some(t) = t {
                status(format!("Setting up video downloads (one-time)… {}%", g * 100 / t.max(1)));
            }
        })
        .await
        .map_err(|e| format!("Couldn't get the video download tool: {e}"))?;
        let _ = std::fs::write(dir.join("yt-dlp.updated"), chrono::Local::now().to_rfc3339());
    } else {
        // Self-update at most once a week, in the background.
        let stamp = dir.join("yt-dlp.updated");
        let stale = std::fs::read_to_string(&stamp)
            .ok()
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s.trim()).ok())
            .is_none_or(|t| chrono::Local::now().signed_duration_since(t) > chrono::Duration::days(7));
        if stale {
            let _ = std::fs::write(&stamp, chrono::Local::now().to_rfc3339());
            let p = path.clone();
            tokio::spawn(async move {
                let _ = command(&p).arg("-U").stdout(Stdio::null()).stderr(Stdio::null()).status().await;
            });
        }
    }
    Ok(path)
}

/// Update yt-dlp now (Settings button). Returns its version.
pub async fn update_ytdlp(inner: &Inner) -> Result<String, String> {
    let path = ensure_ytdlp(inner, |_| {}).await?;
    let out = command(&path).arg("-U").output().await.map_err(|e| e.to_string())?;
    let _ = std::fs::write(tools_dir(inner.data_dir()).join("yt-dlp.updated"), chrono::Local::now().to_rfc3339());
    let v = command(&path).arg("--version").output().await.map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let version = String::from_utf8_lossy(&v.stdout).trim().to_string();
    Ok(if text.contains("Updated") { format!("Updated to {version}") } else { format!("Up to date ({version})") })
}

fn ffmpeg_on_path() -> Option<PathBuf> {
    let name = exe("ffmpeg");
    std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join(&name)).find(|c| c.is_file()))
}

/// The folder containing ffmpeg (and ffprobe), downloading it on Windows/macOS if needed.
pub async fn ensure_ffmpeg(inner: &Inner, mut status: impl FnMut(String)) -> Result<PathBuf, String> {
    let dir = tools_dir(inner.data_dir());
    let _setup = SETUP.lock().await;
    if dir.join(exe("ffmpeg")).exists() && dir.join(exe("ffprobe")).exists() {
        return Ok(dir);
    }
    if let Some(p) = ffmpeg_on_path() {
        return Ok(p.parent().map(Path::to_path_buf).unwrap_or_default());
    }
    let _ = std::fs::create_dir_all(&dir);
    let archives: Vec<(&str, Vec<&str>)> = if cfg!(windows) {
        vec![(
            "https://github.com/yt-dlp/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip",
            vec!["ffmpeg.exe", "ffprobe.exe"],
        )]
    } else if cfg!(target_os = "macos") {
        vec![
            ("https://evermeet.cx/ffmpeg/getrelease/zip", vec!["ffmpeg"]),
            ("https://evermeet.cx/ffmpeg/getrelease/ffprobe/zip", vec!["ffprobe"]),
        ]
    } else {
        return Err("ffmpeg is needed for 4K and MP3. Install it with your package manager (e.g. sudo apt install ffmpeg).".into());
    };
    for (url, wanted) in archives {
        let zip_path = dir.join("ffmpeg-download.zip");
        status("Setting up the video converter (one-time)…".into());
        fetch_to(inner.http(), url, &zip_path, |g, t| {
            if let Some(t) = t {
                status(format!("Setting up the video converter (one-time)… {}%", g * 100 / t.max(1)));
            }
        })
        .await
        .map_err(|e| format!("Couldn't get the video converter: {e}"))?;
        let d2 = dir.clone();
        let zp = zip_path.clone();
        tokio::task::spawn_blocking(move || extract(&zp, &d2, &wanted))
            .await
            .map_err(|e| e.to_string())??;
        let _ = std::fs::remove_file(&zip_path);
    }
    Ok(dir)
}

fn extract(zip_path: &Path, dir: &Path, wanted: &[&str]) -> Result<(), String> {
    let f = std::fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| format!("bad ffmpeg archive: {e}"))?;
    let mut found = 0;
    for i in 0..z.len() {
        let mut entry = z.by_index(i).map_err(|e| e.to_string())?;
        let full = entry.name().map(|n| n.to_string()).unwrap_or_default();
        let name = full.rsplit('/').next().unwrap_or("").to_string();
        if wanted.contains(&name.as_str()) {
            let mut out = std::fs::File::create(dir.join(&name)).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(dir.join(&name), std::fs::Permissions::from_mode(0o755));
            }
            found += 1;
        }
    }
    if found < wanted.len() { Err("ffmpeg archive didn't contain the expected files".into()) } else { Ok(()) }
}

// ---------------------------------------------------------------------------
// Info (quality menu)
// ---------------------------------------------------------------------------

fn cookie_args(browser: &str) -> Vec<String> {
    if browser.is_empty() { vec![] } else { vec!["--cookies-from-browser".into(), browser.into()] }
}

/// The shown message when a site wants a sign-in and nothing automatic worked.
pub const SIGNIN_MSG: &str = "This needs you to be signed in, and the automatic options didn't work. Pick the browser you're signed in with under Settings › Video & Audio › Sign-in cookies (Firefox works best on Windows).";

const UNREACHABLE_MSG: &str = "The site couldn't be reached (it may be blocked on this network).";

/// How to talk to a site: which browser's cookies to use and any extractor options
/// (for YouTube, which player mode to ask for).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Strategy {
    pub cookies: String,
    pub ext: Option<String>,
}

/// The first non-default way that worked, reused for later videos.
static STRATEGY: parking_lot::Mutex<Option<Strategy>> = parking_lot::Mutex::new(None);

fn remembered() -> Option<Strategy> {
    STRATEGY.lock().clone()
}

#[allow(dead_code)]
fn remember(s: &Strategy) {
    if *s != Strategy::default() {
        *STRATEGY.lock() = Some(s.clone());
    }
}

/// Does this yt-dlp error mean "sign in / prove you're not a bot"?
fn is_signin(line: &str) -> bool {
    let l = line.to_ascii_lowercase();
    l.contains("sign in") || l.contains("--cookies") || l.contains("login required") || l.contains("logged-in") || l.contains("confirm you")
}

/// `Command::output`, ending the whole process tree if it is abandoned (timed out or cancelled).
async fn output_of(mut cmd: tokio::process::Command) -> std::io::Result<std::process::Output> {
    let child = cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    #[cfg(windows)]
    let _tree = child.raw_handle().and_then(crate::platform::ProcessTree::adopt);
    child.wait_with_output().await
}

async fn try_json(ytdlp: &Path, url: &str, s: &Strategy) -> Result<serde_json::Value, String> {
    let mut cmd = command(ytdlp);
    cmd.args(["-J", "--no-playlist", "--no-warnings", "--encoding", "utf-8"]).args(cookie_args(&s.cookies));
    if let Some(e) = &s.ext {
        cmd.args(["--extractor-args", e]);
    }
    cmd.arg(url);
    let out = match tokio::time::timeout(Duration::from_secs(45), output_of(cmd)).await {
        Ok(Ok(o)) => o,
        Ok(Err(e)) => return Err(format!("Couldn't run the video download tool: {e}")),
        Err(_) => return Err("The site took too long to answer (timed out)".into()),
    };
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let line = err.lines().rev().find(|l| l.contains("ERROR")).unwrap_or(err.trim());
        return Err(line.to_string());
    }
    serde_json::from_slice(&out.stdout).map_err(|_| "The site gave an answer the app couldn't read".to_string())
}

/// Try the usual way first; if the site asks for a sign-in, try other YouTube player
/// modes, then the cookies of the browsers installed on this PC. The first way that
/// works is remembered. Returns the page info and what worked, or the last error line.
async fn discover(
    ytdlp: &Path,
    url: &str,
    base: &Strategy,
    status: &mut impl FnMut(String),
) -> Result<(serde_json::Value, Strategy), String> {
    let mut first = vec![];
    if base.cookies.is_empty() {
        if let Some(r) = remembered() {
            first.push(r);
        }
    }
    first.push(base.clone());
    let mut last = String::new();
    for s in first {
        match try_json(ytdlp, url, &s).await {
            Ok(v) => return Ok((v, s)),
            Err(e) => last = e,
        }
    }
    if !is_signin(&last) {
        return Err(last);
    }
    // YouTube's "prove you're not a bot" check comes and goes (it is stricter on phone
    // hotspots and busy networks), so a second plain try after a moment often just works.
    // Browser cookies are never read unless you pick a browser yourself in Settings.
    for attempt in 2..=5 {
        status(format!("YouTube asked for a check. Trying again ({attempt}/5)…"));
        tokio::time::sleep(Duration::from_secs(2 + attempt as u64)).await;
        match try_json(ytdlp, url, base).await {
            Ok(v) => return Ok((v, base.clone())),
            Err(e) => {
                last = e;
                if !is_signin(&last) {
                    break;
                }
            }
        }
    }
    Err(last)
}

pub async fn fetch_info(inner: Arc<Inner>, url: String, mut status: impl FnMut(String)) -> MediaInfo {
    let mut info = MediaInfo { url: url.clone(), ..Default::default() };
    let ytdlp = match ensure_ytdlp(&inner, &mut status).await {
        Ok(p) => p,
        Err(e) => {
            info.error = Some(e);
            return info;
        }
    };
    status("Reading available qualities…".into());
    let base = Strategy { cookies: inner.state.lock().settings.media_cookies_browser.clone(), ext: None };
    let v = match discover(&ytdlp, &url, &base, &mut status).await {
        Ok((v, _)) => v,
        Err(line) => {
            info.error = Some(if is_signin(&line) { SIGNIN_MSG.to_string() } else { clean_error(&line) });
            return info;
        }
    };
    info.title = v["title"].as_str().unwrap_or("Video").to_string();
    info.uploader = v["uploader"].as_str().or(v["channel"].as_str()).map(str::to_string);
    info.duration = v["duration"].as_f64();
    info.choices = build_choices(&v, &info.title);
    info
}

fn clean_error(line: &str) -> String {
    let low = line.to_ascii_lowercase();
    if low.contains("--cookies") || low.contains("login required") || low.contains("sign in to confirm") || low.contains("logged-in") {
        return SIGNIN_MSG.into();
    }
    if low.contains("timed out") || low.contains("unable to download webpage") {
        return UNREACHABLE_MSG.into();
    }
    let l = line.trim().trim_start_matches("ERROR:").trim();
    // "[youtube] abc: Sign in to confirm…" -> keep the human part
    let l = match l.split_once("]: ").or_else(|| l.split_once("] ")) {
        Some((_, rest)) => rest,
        None => l,
    };
    let l = l.split_once(": ").filter(|(id, _)| !id.contains(' ')).map(|(_, r)| r).unwrap_or(l);
    l.chars().take(220).collect()
}

fn fsize(f: &serde_json::Value) -> Option<u64> {
    f["filesize"].as_u64().or_else(|| f["filesize_approx"].as_u64())
}

/// The quality a stream is sold as. YouTube names widescreen video by its width
/// (a 3840x1608 cinema-crop is "4K") and vertical video by its short side
/// (a 1080x1920 Short is "1080p"), so the raw pixel height alone gets both wrong.
fn effective_height(f: &serde_json::Value) -> Option<u32> {
    let h = f["height"].as_u64()? as u32;
    let w = f["width"].as_u64().map(|w| w as u32).unwrap_or(0);
    if w == 0 {
        return Some(h);
    }
    Some(if w >= h { h.max(w * 9 / 16) } else { w.max(h * 9 / 16) })
}

fn build_choices(v: &serde_json::Value, title: &str) -> Vec<MediaChoice> {
    let formats = v["formats"].as_array().cloned().unwrap_or_default();
    // Plain video links (and some sites) don't say which codecs a stream has; judge by the
    // file type then, so the video itself is always offered, not just the MP3 options.
    let has_video = |f: &serde_json::Value| match f["vcodec"].as_str() {
        Some(c) => c != "none",
        None => f["video_ext"].as_str().is_some_and(|e| e != "none") || f["height"].is_number(),
    };
    let has_audio = |f: &serde_json::Value| match f["acodec"].as_str() {
        Some(c) => c != "none",
        None => f["audio_ext"].as_str().is_some_and(|e| e != "none") || has_video(f),
    };
    let best_audio = formats
        .iter()
        .filter(|f| has_audio(f) && !has_video(f))
        .max_by(|a, b| a["abr"].as_f64().unwrap_or(0.0).total_cmp(&b["abr"].as_f64().unwrap_or(0.0)));
    let audio_size = best_audio.and_then(fsize);
    let mut heights: Vec<u32> = formats
        .iter()
        .filter(|f| has_video(f))
        .filter_map(effective_height)
        .filter(|h| *h >= 144)
        .collect();
    heights.sort_unstable_by(|a, b| b.cmp(a));
    heights.dedup();
    // Collapse odd heights (e.g. 1012) onto the standard ladder.
    let ladder = [4320, 2160, 1440, 1080, 720, 480, 360, 240, 144];
    let mut shown: Vec<u32> = vec![];
    for h in heights {
        let step = ladder.iter().copied().find(|s| h >= *s).unwrap_or(h);
        if !shown.contains(&step) {
            shown.push(step);
        }
    }
    let mut out = vec![];
    for h in shown {
        let best = formats
            .iter()
            .filter(|f| has_video(f) && effective_height(f).is_some_and(|x| x <= h.max(1) + 40))
            .max_by(|a, b| {
                (effective_height(a), a["tbr"].as_f64().unwrap_or(0.0) as u64)
                    .cmp(&(effective_height(b), b["tbr"].as_f64().unwrap_or(0.0) as u64))
            });
        let fps60 = formats
            .iter()
            .any(|f| has_video(f) && effective_height(f).is_some_and(|x| x + 40 >= h && x <= h + 40) && f["fps"].as_f64().unwrap_or(0.0) >= 48.0);
        let portrait = best.is_some_and(|f| f["width"].as_u64().zip(f["height"].as_u64()).is_some_and(|(w, h)| h > w));
        let size = best.and_then(fsize).map(|s| s + if best.is_some_and(has_audio) { 0 } else { audio_size.unwrap_or(0) });
        let mut label = quality_label(h);
        if fps60 {
            label.push_str(" 60fps");
        }
        out.push(MediaChoice {
            spec: MediaSpec { mode: MediaMode::Video, height: Some(h), title: title.to_string(), kbps: None, portrait, name: None, est: None },
            label,
            size,
        });
    }
    if out.is_empty() && formats.iter().any(has_video) {
        out.push(MediaChoice {
            spec: MediaSpec { mode: MediaMode::Video, height: None, title: title.to_string(), kbps: None, portrait: false, name: None, est: None },
            label: "Original quality (video)".into(),
            size: None,
        });
    }
    if formats.iter().any(has_audio) || formats.is_empty() {
        let ext = best_audio.and_then(|a| a["ext"].as_str()).unwrap_or("m4a").to_uppercase();
        out.push(MediaChoice {
            spec: MediaSpec { mode: MediaMode::Audio, height: None, title: title.to_string(), kbps: None, portrait: false, name: None, est: None },
            label: format!("Audio only · original quality ({ext})"),
            size: audio_size,
        });
        // YouTube to MP3 at the bitrate you choose.
        for kbps in [320u32, 256, 192, 128] {
            let note = match kbps {
                320 => " (best)",
                128 => " (smallest)",
                _ => "",
            };
            out.push(MediaChoice {
                spec: MediaSpec { mode: MediaMode::Mp3, height: None, title: title.to_string(), kbps: Some(kbps), portrait: false, name: None, est: None },
                label: format!("MP3 · {kbps} kbps{note}"),
                size: v["duration"].as_f64().map(|d| (d * kbps as f64 * 1000.0 / 8.0) as u64),
            });
        }
    }
    for c in &mut out {
        // MP3 is converted after download: progress follows the source audio stream.
        c.spec.est = if c.spec.mode == MediaMode::Mp3 { audio_size } else { c.size };
    }
    out
}

// ---------------------------------------------------------------------------
// Download job
// ---------------------------------------------------------------------------

/// Runs one media download with yt-dlp, reporting progress into the download.
/// Returns Err(message) on failure. Cancellation = dropping the future (kills yt-dlp).
pub async fn run(
    inner: Arc<Inner>,
    id: DownloadId,
    received: Arc<std::sync::atomic::AtomicU64>,
    limits: Vec<Arc<Limiter>>,
) -> Result<(), String> {
    let (_url, base) = {
        let st = inner.state.lock();
        let d = st.get(id).ok_or("removed")?;
        (d.url.clone(), Strategy { cookies: st.settings.media_cookies_browser.clone(), ext: None })
    };
    let mut strat = base.clone();
    if base.cookies.is_empty() {
        if let Some(r) = remembered() {
            strat = r;
        }
    }
    let mut r = run_once(inner.clone(), id, received.clone(), strat.clone(), &limits).await;
    // The check is intermittent, and connections drop: try again a few times, with a pause.
    for attempt in 2..=4 {
        let why = match &r {
            Err(e) if e == SIGNIN_MSG => "YouTube asked for a check",
            Err(e) if e == UNREACHABLE_MSG => "Connection lost",
            _ => break,
        };
        if let Some(d) = inner.state.lock().get_mut(id) {
            d.note = Some(format!("{why}. Trying again ({attempt}/4)…"));
        }
        inner.repaint();
        tokio::time::sleep(Duration::from_secs(3 + 2 * attempt as u64)).await;
        r = run_once(inner.clone(), id, received.clone(), strat.clone(), &limits).await;
    }
    r
}

async fn run_once(
    inner: Arc<Inner>,
    id: DownloadId,
    received: Arc<std::sync::atomic::AtomicU64>,
    strat: Strategy,
    limits: &[Arc<Limiter>],
) -> Result<(), String> {
    use std::sync::atomic::Ordering;
    let (url, spec, dir, work, referrer, ua, retries) = {
        let mut st = inner.state.lock();
        let retries = st.settings.max_retries;
        let d = st.get_mut(id).ok_or("removed")?;
        let spec = d.media.clone().ok_or("not a media download")?;
        // Each job downloads into a folder of its own, so it can never mistake another
        // download's file (the same video at another quality) for its own, and removing it
        // takes exactly its own pieces. (One begun by an older version stays where it is.)
        if d.job_dir.is_none() && d.downloaded == 0 {
            d.job_dir = Some(format!(".fdm-{id}-{}", d.added.timestamp() % 100_000));
        }
        let r = (d.url.clone(), spec, d.dir.clone(), d.work_path(), d.referrer.clone(), d.user_agent.clone(), retries);
        st.mark_dirty();
        r
    };
    let set_note = |n: Option<String>| {
        if let Some(d) = inner.state.lock().get_mut(id) {
            d.note = n;
        }
        inner.repaint();
    };
    let ytdlp = ensure_ytdlp(&inner, |s| set_note(Some(s))).await?;
    let needs_ffmpeg = spec.mode != MediaMode::Audio;
    let ffmpeg = if needs_ffmpeg {
        match ensure_ffmpeg(&inner, |s| set_note(Some(s))).await {
            Ok(p) => Some(p),
            Err(e) if spec.mode == MediaMode::Mp3 => return Err(e),
            Err(_) => None, // video falls back to a single-file format
        }
    } else {
        None
    };
    set_note(Some("Starting…".into()));
    let into = work.clone().unwrap_or_else(|| dir.clone());
    std::fs::create_dir_all(&into).map_err(|e| e.to_string())?;
    // Video goes through the app's own private proxy, which applies the speed limits.
    let proxy = crate::proxy::start(limits.to_vec(), crate::platform::system_proxy()).await.map_err(|e| e.to_string())?;
    let result_file = inner.data_dir().join(format!("media-{id}.path"));
    let _ = std::fs::remove_file(&result_file);

    let mut cmd = command(&ytdlp);
    cmd.args(["--newline", "--no-colors", "--no-playlist", "--continue", "--no-mtime", "--encoding", "utf-8"])
        .args(["--socket-timeout", "30"])
        .args(["--concurrent-fragments", "8", "--retries", &retries.to_string(), "--fragment-retries", "10"])
        .args(["--progress-template", "download:FDMPROG %(progress.downloaded_bytes)s %(progress.total_bytes)s %(progress.total_bytes_estimate)s %(progress.speed)s"])
        .args(["--print-to-file", "after_move:filepath"])
        .arg(&result_file)
        .arg("-P")
        .arg(&into)
        .args(["--proxy", &proxy.url])
        .args(["-o", &match &spec.name {
            Some(n) if !sanitize_file_name(n).is_empty() => format!("{}.%(ext)s", sanitize_file_name(n).replace('%', "%%")),
            _ => "%(title).150B [%(id)s].%(ext)s".to_string(),
        }]);
    match (spec.mode, &ffmpeg) {
        (MediaMode::Video, Some(_)) => {
            cmd.args(["-f", &spec.selector(), "--merge-output-format", "mp4"]);
        }
        (MediaMode::Video, None) => {
            let h = spec.height.unwrap_or(10_000);
            cmd.args(["-f", &format!("b[height<={h}]/b")]);
        }
        (MediaMode::Audio, _) => {
            cmd.args(["-f", &spec.selector()]);
        }
        (MediaMode::Mp3, _) => {
            let q = spec.kbps.map(|k| format!("{k}K")).unwrap_or_else(|| "0".into());
            cmd.args(["-f", &spec.selector(), "-x", "--audio-format", "mp3", "--audio-quality", &q]);
        }
    }
    if let Some(f) = &ffmpeg {
        cmd.arg("--ffmpeg-location").arg(f);
    }
    if let Some(r) = &referrer {
        cmd.args(["--referer", r]);
    }
    if let Some(u) = &ua {
        cmd.args(["--user-agent", u]);
    }
    cmd.args(cookie_args(&strat.cookies));
    if let Some(e) = &strat.ext {
        cmd.args(["--extractor-args", e]);
    }
    cmd.arg(&url);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("Couldn't start the video download tool: {e}"))?;
    // Ends the helper processes too when this download is paused, removed or the app quits.
    #[cfg(windows)]
    let _tree = child.raw_handle().and_then(crate::platform::ProcessTree::adopt);
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();

    // stderr: keep the last error line
    let err_task = tokio::spawn(async move {
        let mut last = String::new();
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(l)) = lines.next_line().await {
            if l.contains("ERROR") {
                last = l;
            }
        }
        last
    });

    // stdout: progress and post-processing stages
    let mut lines = BufReader::new(stdout).lines();
    let mut base = 0u64; // bytes of streams already finished (video then audio)
    let mut cur_total = 0u64;
    let mut last_dl = 0u64;
    let mut last_reported = 0u64;
    while let Ok(Some(l)) = lines.next_line().await {
        if let Some(rest) = l.strip_prefix("FDMPROG ") {
            let p: Vec<&str> = rest.split_whitespace().collect();
            let num = |i: usize| p.get(i).and_then(|s| s.parse::<f64>().ok()).map(|f| f as u64);
            let dl = num(0).unwrap_or(0);
            let total = num(1).or(num(2)).unwrap_or(0);
            let expected = spec.est.unwrap_or(0);
            if dl + 1024 < last_dl && last_dl > 0 {
                // next stream (audio after video)
                base += cur_total.max(last_dl);
            }
            last_dl = dl;
            cur_total = total;
            let now = base + dl;
            if now > last_reported {
                received.fetch_add(now - last_reported, Ordering::Relaxed);
                last_reported = now;
            }
            let mut st = inner.state.lock();
            if let Some(d) = st.get_mut(id) {
                d.status = Status::Downloading;
                d.note = None;
                d.downloaded = now;
                let seen = if total > 0 { base + total.max(dl) } else { 0 };
                // Never let the total shrink or jump back while downloading.
                let t = seen.max(expected).max(now);
                d.total = if seen > 0 || expected > 0 { Some(t) } else { None };
                d.active_connections = 1;
            }
        } else if let Some(p) = l.strip_prefix("[download] Destination: ") {
            // Show the real title as soon as yt-dlp knows it.
            if let Some(n) = Path::new(p.trim()).file_name() {
                let n = n.to_string_lossy().to_string();
                let shown = strip_format_suffix(&n);
                if let Some(d) = inner.state.lock().get_mut(id) {
                    d.file_name = shown;
                }
            }
        } else if l.starts_with("[Merger]") {
            set_note(Some("Merging video and audio…".into()));
        } else if l.starts_with("[ExtractAudio]") {
            set_note(Some("Converting to MP3…".into()));
        } else if l.starts_with("[FixupM3u8]") || l.starts_with("[VideoConvertor]") || l.starts_with("[Fixup") {
            set_note(Some("Finishing…".into()));
        } else if l.contains("has already been downloaded") {
            set_note(Some("Already downloaded".into()));
        }
    }
    let status = child.wait().await.map_err(|e| e.to_string())?;
    let err = err_task.await.unwrap_or_default();
    if !status.success() {
        return Err(if err.is_empty() { format!("The video download tool stopped ({status})") } else { clean_error(&err) });
    }
    let final_path = std::fs::read_to_string(&result_file).ok().and_then(|s| s.lines().last().map(|l| l.trim().to_string()));
    let _ = std::fs::remove_file(&result_file);
    let mut path = final_path.map(PathBuf::from);
    if let Some(work) = &work {
        let from = path.take().filter(|p| p.is_file()).ok_or("The downloaded file couldn't be found")?;
        path = Some(move_out(&inner, &from, &dir).await?);
        // Only this job's leftovers are in there.
        let _ = std::fs::remove_dir_all(work);
    }
    let mut st = inner.state.lock();
    if let Some(d) = st.get_mut(id) {
        d.job_dir = None;
        if let Some(p) = path {
            if let Some(n) = p.file_name() {
                d.file_name = n.to_string_lossy().to_string();
            }
            if let Some(parent) = p.parent() {
                d.dir = parent.to_path_buf();
            }
            if let Ok(m) = std::fs::metadata(&p) {
                d.total = Some(m.len());
                d.downloaded = m.len();
            }
        }
        d.note = None;
    }
    Ok(())
}

/// Moves a finished file into `dir` under a name nothing else has.
async fn move_out(inner: &Inner, from: &Path, dir: &Path) -> Result<PathBuf, String> {
    let name = from.file_name().ok_or("The downloaded file has no name")?.to_string_lossy().to_string();
    let mut tries = 0;
    loop {
        let r = {
            // Under the state lock, so two downloads finishing together can't pick one name.
            let _st = inner.state.lock();
            let to = dir.join(crate::engine::unique_name(dir, &name));
            std::fs::rename(from, &to).map(|()| to)
        };
        match r {
            Ok(to) => return Ok(to),
            // Virus scanners often hold a fresh file open for a few seconds.
            Err(_) if tries < 100 => {
                tries += 1;
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            Err(e) => return Err(format!("Couldn't save the finished file: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_media_pages() {
        assert!(is_media_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ"));
        assert!(is_media_url("https://youtu.be/dQw4w9WgXcQ"));
        assert!(is_media_url("https://youtu.be/dQw4w9WgXcQ?si=Ab12Cd34"));
        assert!(crate::clipboard::downloadable_url("https://youtu.be/dQw4w9WgXcQ?si=Ab12Cd34").is_some());
        assert!(is_media_url("https://www.youtube.com/shorts/abc"));
        assert!(is_media_url("https://www.instagram.com/reel/xyz/"));
        assert!(is_media_url("https://vm.tiktok.com/abc/"));
        assert!(!is_media_url("https://example.com/file.zip"));
        assert!(!is_media_url("https://video.twimg.com/x/clip.mp4")); // direct file
    }

    #[test]
    fn widescreen_and_vertical_names() {
        let f = |w: u64, h: u64| serde_json::json!({"width": w, "height": h});
        assert_eq!(effective_height(&f(3840, 2160)), Some(2160));
        assert_eq!(effective_height(&f(3840, 1608)), Some(2160)); // cinema-crop 4K
        assert_eq!(effective_height(&f(1920, 1080)), Some(1080));
        assert_eq!(effective_height(&f(1080, 1920)), Some(1080)); // vertical Short
        assert_eq!(effective_height(&f(2160, 3840)), Some(2160));
        assert_eq!(effective_height(&f(1280, 720)), Some(720));
    }

    #[test]
    fn plain_video_links_offer_the_video_and_mp3() {
        // yt-dlp's answer for a direct .mp4 link: no codecs, no sizes.
        let v = serde_json::json!({"title": "clip", "duration": 10.0, "formats": [
            {"format_id": "mp4", "ext": "mp4", "video_ext": "mp4", "audio_ext": "none", "vcodec": null, "acodec": null}
        ]});
        let c = build_choices(&v, "clip");
        assert_eq!(c[0].spec.mode, MediaMode::Video, "the original video comes first");
        assert!(c.iter().any(|x| x.spec.mode == MediaMode::Mp3), "MP3 is still offered");
        assert!(c.len() >= 6);
    }

    #[test]
    fn errors_are_readable() {
        assert_eq!(
            clean_error("ERROR: [youtube] dQw4w9WgXcQ: Video unavailable. This video is private"),
            "Video unavailable. This video is private"
        );
        assert!(clean_error("ERROR: [Instagram] x: Instagram sent an empty media response. Check if this post is accessible in your browser without being logged-in. use --cookies-from-browser").contains("signed in"));
    }
}

/// "Title [id].f137.mp4" -> "Title [id].mp4" (yt-dlp names intermediate streams).
fn strip_format_suffix(name: &str) -> String {
    let parts: Vec<&str> = name.rsplitn(3, '.').collect();
    if parts.len() == 3 && parts[1].starts_with('f') && parts[1][1..].chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        format!("{}.{}", parts[2], parts[0])
    } else {
        name.to_string()
    }
}
