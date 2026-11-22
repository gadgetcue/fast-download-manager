//! Clipboard monitor: offers to download when a link to a downloadable file
//! is copied anywhere on the system.

use crate::engine::Engine;
use crate::model::{AddRequest, Category, file_name_from_url};
use std::time::Duration;

pub fn start(engine: Engine) {
    std::thread::Builder::new()
        .name("fdm-clipboard".into())
        .spawn(move || {
            let mut cb = None;
            let mut last = String::new();
            let mut first = true;
            loop {
                std::thread::sleep(Duration::from_millis(900));
                if !engine.inner.state.lock().settings.clipboard_monitor {
                    first = true;
                    continue;
                }
                if cb.is_none() {
                    cb = arboard::Clipboard::new().ok();
                }
                let Some(c) = cb.as_mut() else { continue };
                let Ok(text) = c.get_text() else { continue };
                if text == last {
                    continue;
                }
                last = text.clone();
                // Don't react to whatever was on the clipboard when the app started.
                if std::mem::take(&mut first) {
                    continue;
                }
                if let Some(url) = downloadable_url(&text) {
                    engine.submit_request(AddRequest { url, source: "clipboard", ..Default::default() });
                }
            }
        })
        .ok();
}

/// Returns the URL if the text is a single http(s) link that looks like a file.
pub fn downloadable_url(text: &str) -> Option<String> {
    let t = text.trim();
    if t.len() > 4096 || t.contains(char::is_whitespace) {
        return None;
    }
    let u = url::Url::parse(t).ok()?;
    if !matches!(u.scheme(), "http" | "https") {
        return None;
    }
    let name = file_name_from_url(t);
    (Category::from_file_name(&name) != Category::Other || name.ends_with(".torrent") || crate::media::is_media_url(t))
        .then(|| t.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn detects_files() {
        assert!(super::downloadable_url("https://ex.com/a/b.zip").is_some());
        assert!(super::downloadable_url("https://ex.com/page").is_none());
        assert!(super::downloadable_url("https://www.youtube.com/watch?v=abc").is_some());
        assert!(super::downloadable_url("hello https://ex.com/a.zip").is_none());
    }
}
