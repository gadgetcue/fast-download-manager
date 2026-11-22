//! Browser integration: registers the app as a native-messaging host with
//! Chrome, Edge, Brave, Chromium, Vivaldi, Opera and Firefox on Windows, macOS
//! and Linux, and writes the unpacked browser extension to disk.

use std::path::{Path, PathBuf};

pub const HOST_NAME: &str = "app.fastdownloadmanager.host";
/// Derived from the public key in `extension/manifest.json`.
pub const CHROME_EXTENSION_ID: &str = "elcbgmibmabhpckjanllpbbcfoigdckp";
pub const FIREFOX_EXTENSION_ID: &str = "fdm@fastdownloadmanager.app";

/// The extension, embedded so the single installer file can write it out.
pub const EXTENSION_FILES: &[(&str, &[u8])] = &[
    ("manifest.json", include_bytes!("../extension/manifest.json")),
    ("background.js", include_bytes!("../extension/background.js")),
    ("popup.html", include_bytes!("../extension/popup.html")),
    ("popup.js", include_bytes!("../extension/popup.js")),
    ("content.js", include_bytes!("../extension/content.js")),
    ("icons/16.png", include_bytes!("../extension/icons/16.png")),
    ("icons/32.png", include_bytes!("../extension/icons/32.png")),
    ("icons/48.png", include_bytes!("../extension/icons/48.png")),
    ("icons/128.png", include_bytes!("../extension/icons/128.png")),
];

/// The unpacked extension plus the store builds (once published).
fn allowed_origins() -> Vec<String> {
    [Some(CHROME_EXTENSION_ID), CHROME_STORE_ID, EDGE_STORE_ID]
        .into_iter()
        .flatten()
        .map(|id| format!("chrome-extension://{id}/"))
        .collect()
}

fn chromium_manifest(exe: &Path) -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "name": HOST_NAME,
        "description": "Fast Download Manager browser integration",
        "path": exe,
        "type": "stdio",
        "allowed_origins": allowed_origins()
    }))
    .unwrap()
}

fn firefox_manifest(exe: &Path) -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "name": HOST_NAME,
        "description": "Fast Download Manager browser integration",
        "path": exe,
        "type": "stdio",
        "allowed_extensions": [FIREFOX_EXTENSION_ID]
    }))
    .unwrap()
}

/// Windows' canonical paths start with the verbatim prefix (backslash backslash ? backslash),
/// which browsers' folder pickers and people can't use; use the ordinary form instead.
pub fn plain_path(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy().to_string();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    match s.strip_prefix(r"\\?\") {
        Some(rest) => PathBuf::from(rest),
        None => p,
    }
}

/// Where the unpacked extension lives: next to the executable when that's
/// writable (installed copy), otherwise in the data folder.
pub fn extension_dir(data_dir: &Path) -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    if let Some(dir) = exe.parent() {
        // Source checkout: use the real extension folder.
        for d in [dir.join("extension"), dir.join("../../extension")] {
            if d.join("manifest.json").exists() && d.join("background.js").exists() {
                return plain_path(d.canonicalize().unwrap_or(d));
            }
        }
    }
    data_dir.join("browser-extension")
}

/// Writes the extension files (if missing or outdated) and returns the folder.
pub fn write_extension(dir: &Path) -> std::io::Result<PathBuf> {
    for (name, bytes) in EXTENSION_FILES {
        let p = dir.join(name);
        if std::fs::read(&p).ok().as_deref() != Some(*bytes) {
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&p, bytes)?;
        }
    }
    Ok(plain_path(dir.to_path_buf()))
}

/// Registers `exe` as the native-messaging host. Returns a summary.
pub fn install(data_dir: &Path, exe: &Path) -> Result<String, String> {
    install_impl(data_dir, exe)
}

#[cfg(windows)]
const CHROMIUM_KEYS: &[&str] = &[
    r"Software\Google\Chrome\NativeMessagingHosts",
    r"Software\Microsoft\Edge\NativeMessagingHosts",
    r"Software\BraveSoftware\Brave-Browser\NativeMessagingHosts",
    r"Software\Chromium\NativeMessagingHosts",
    r"Software\Vivaldi\NativeMessagingHosts",
    r"Software\Opera Software\NativeMessagingHosts",
];

#[cfg(windows)]
fn install_impl(data_dir: &Path, exe: &Path) -> Result<String, String> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    let dir = data_dir.join("native-messaging");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let chrome = dir.join("chromium.json");
    let firefox = dir.join("firefox.json");
    std::fs::write(&chrome, chromium_manifest(exe)).map_err(|e| e.to_string())?;
    std::fs::write(&firefox, firefox_manifest(exe)).map_err(|e| e.to_string())?;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    for root in CHROMIUM_KEYS {
        let (k, _) = hkcu.create_subkey(format!(r"{root}\{HOST_NAME}")).map_err(|e| e.to_string())?;
        k.set_value("", &chrome.to_string_lossy().to_string()).map_err(|e| e.to_string())?;
    }
    let (k, _) = hkcu
        .create_subkey(format!(r"Software\Mozilla\NativeMessagingHosts\{HOST_NAME}"))
        .map_err(|e| e.to_string())?;
    k.set_value("", &firefox.to_string_lossy().to_string()).map_err(|e| e.to_string())?;
    Ok("Browser integration is set up for Chrome, Edge, Brave, Vivaldi, Opera and Firefox.".into())
}

#[cfg(windows)]
pub fn uninstall(data_dir: &Path) {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    for root in CHROMIUM_KEYS.iter().copied().chain([r"Software\Mozilla\NativeMessagingHosts"]) {
        let _ = hkcu.delete_subkey_all(format!(r"{root}\{HOST_NAME}"));
    }
    let _ = std::fs::remove_dir_all(data_dir.join("native-messaging"));
}

#[cfg(not(windows))]
fn manifest_dirs() -> Option<(Vec<PathBuf>, PathBuf)> {
    let home = directories::BaseDirs::new()?.home_dir().to_path_buf();
    Some(if cfg!(target_os = "macos") {
        let s = home.join("Library/Application Support");
        (
            vec![
                s.join("Google/Chrome/NativeMessagingHosts"),
                s.join("Microsoft Edge/NativeMessagingHosts"),
                s.join("BraveSoftware/Brave-Browser/NativeMessagingHosts"),
                s.join("Chromium/NativeMessagingHosts"),
                s.join("Vivaldi/NativeMessagingHosts"),
            ],
            s.join("Mozilla/NativeMessagingHosts"),
        )
    } else {
        let c = home.join(".config");
        (
            vec![
                c.join("google-chrome/NativeMessagingHosts"),
                c.join("microsoft-edge/NativeMessagingHosts"),
                c.join("BraveSoftware/Brave-Browser/NativeMessagingHosts"),
                c.join("chromium/NativeMessagingHosts"),
                c.join("vivaldi/NativeMessagingHosts"),
            ],
            home.join(".mozilla/native-messaging-hosts"),
        )
    })
}

#[cfg(not(windows))]
fn install_impl(_data_dir: &Path, exe: &Path) -> Result<String, String> {
    let (chromium_dirs, firefox_dir) = manifest_dirs().ok_or("no home directory")?;
    let file = format!("{HOST_NAME}.json");
    for d in chromium_dirs {
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        std::fs::write(d.join(&file), chromium_manifest(exe)).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(&firefox_dir).map_err(|e| e.to_string())?;
    std::fs::write(firefox_dir.join(&file), firefox_manifest(exe)).map_err(|e| e.to_string())?;
    Ok("Browser integration is set up for Chrome, Edge, Brave, Vivaldi and Firefox.".into())
}

#[cfg(not(windows))]
pub fn uninstall(_data_dir: &Path) {
    if let Some((dirs, ff)) = manifest_dirs() {
        let file = format!("{HOST_NAME}.json");
        for d in dirs.into_iter().chain([ff]) {
            let _ = std::fs::remove_file(d.join(&file));
        }
    }
}

// ---------------------------------------------------------------------------
// Adding the extension to a browser
// ---------------------------------------------------------------------------
//
// Browsers only install extensions silently from their own stores (Chrome Web
// Store, Edge Add-ons, Firefox Add-ons). On Windows, off-store extensions can
// otherwise only be force-installed on company-managed PCs. Until the
// extension is published, the app does everything up to the one click the
// browser insists on: it registers the native host, writes the extension
// folder, copies its path and opens the browser's extensions page.
//
// Once store IDs exist, set them below: the installer then registers the
// extension with each browser and the browser offers it automatically on its
// next start ("New extension added").

/// Chrome Web Store ID once published (also used by Brave and Vivaldi).
pub const CHROME_STORE_ID: Option<&str> = None;
/// Microsoft Edge Add-ons ID once published.
pub const EDGE_STORE_ID: Option<&str> = None;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Browser {
    Chrome,
    Edge,
    Brave,
    Vivaldi,
    Opera,
    Firefox,
}

impl Browser {
    pub const ALL: [Browser; 6] =
        [Browser::Chrome, Browser::Edge, Browser::Brave, Browser::Firefox, Browser::Vivaldi, Browser::Opera];

    pub fn name(self) -> &'static str {
        match self {
            Browser::Chrome => "Chrome",
            Browser::Edge => "Edge",
            Browser::Brave => "Brave",
            Browser::Vivaldi => "Vivaldi",
            Browser::Opera => "Opera",
            Browser::Firefox => "Firefox",
        }
    }

    /// The page where unpacked extensions are added.
    pub fn extensions_page(self) -> &'static str {
        match self {
            Browser::Chrome => "chrome://extensions/",
            Browser::Edge => "edge://extensions/",
            Browser::Brave => "brave://extensions/",
            Browser::Vivaldi => "vivaldi://extensions/",
            Browser::Opera => "opera://extensions/",
            Browser::Firefox => "about:debugging#/runtime/this-firefox",
        }
    }

    /// What the user still has to click.
    pub fn steps(self) -> &'static str {
        match self {
            Browser::Firefox => {
                "Firefox opened its debugging page. Click \u{201c}Load Temporary Add-on\u{2026}\u{201d}, open the folder \
                 (its path is on your clipboard) and choose manifest.json. Until the extension is published on \
                 Firefox Add-ons, Firefox removes it when Firefox restarts."
            }
            _ => {
                "The extensions page is open. Turn on \u{201c}Developer mode\u{201d}, click \u{201c}Load unpacked\u{201d} \
                 and paste the folder path (it is on your clipboard). That is the only step the browser requires."
            }
        }
    }

    fn candidates(self) -> Vec<std::path::PathBuf> {
        let mut v = vec![];
        #[cfg(windows)]
        {
            let env = |k: &str| std::env::var_os(k).map(std::path::PathBuf::from);
            let roots: Vec<_> = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"].iter().filter_map(|k| env(k)).collect();
            let rel: &[&str] = match self {
                Browser::Chrome => &[r"Google\Chrome\Application\chrome.exe"],
                Browser::Edge => &[r"Microsoft\Edge\Application\msedge.exe"],
                Browser::Brave => &[r"BraveSoftware\Brave-Browser\Application\brave.exe"],
                Browser::Vivaldi => &[r"Vivaldi\Application\vivaldi.exe"],
                Browser::Opera => &[r"Programs\Opera\opera.exe", r"Opera\opera.exe"],
                Browser::Firefox => &[r"Mozilla Firefox\firefox.exe"],
            };
            for r in &roots {
                for p in rel {
                    v.push(r.join(p));
                }
            }
        }
        #[cfg(target_os = "macos")]
        {
            let app = match self {
                Browser::Chrome => "Google Chrome.app/Contents/MacOS/Google Chrome",
                Browser::Edge => "Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
                Browser::Brave => "Brave Browser.app/Contents/MacOS/Brave Browser",
                Browser::Vivaldi => "Vivaldi.app/Contents/MacOS/Vivaldi",
                Browser::Opera => "Opera.app/Contents/MacOS/Opera",
                Browser::Firefox => "Firefox.app/Contents/MacOS/firefox",
            };
            v.push(std::path::PathBuf::from("/Applications").join(app));
            if let Some(h) = directories::BaseDirs::new() {
                v.push(h.home_dir().join("Applications").join(app));
            }
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let names: &[&str] = match self {
                Browser::Chrome => &["google-chrome", "google-chrome-stable", "chromium", "chromium-browser"],
                Browser::Edge => &["microsoft-edge", "microsoft-edge-stable"],
                Browser::Brave => &["brave-browser", "brave"],
                Browser::Vivaldi => &["vivaldi", "vivaldi-stable"],
                Browser::Opera => &["opera"],
                Browser::Firefox => &["firefox"],
            };
            for d in ["/usr/bin", "/usr/local/bin", "/snap/bin", "/opt/google/chrome"] {
                for n in names {
                    v.push(std::path::Path::new(d).join(n));
                }
            }
        }
        v
    }

    pub fn exe(self) -> Option<std::path::PathBuf> {
        self.candidates().into_iter().find(|p| p.is_file())
    }
}

/// Browsers found on this computer.
pub fn installed_browsers() -> Vec<(Browser, std::path::PathBuf)> {
    Browser::ALL.iter().filter_map(|b| b.exe().map(|p| (*b, p))).collect()
}

/// Does everything up to the browser's own confirmation click. Returns the extension folder.
pub fn add_to_browser(data_dir: &Path, browser: Browser, browser_exe: &Path) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    install(data_dir, &exe)?;
    let dir = write_extension(&extension_dir(data_dir)).map_err(|e| e.to_string())?;
    std::process::Command::new(browser_exe)
        .arg(browser.extensions_page())
        .spawn()
        .map_err(|e| format!("Couldn't open {}: {e}", browser.name()))?;
    Ok(dir)
}

/// When store IDs are set, ask each Chromium browser to offer the store
/// extension on its next start (per-user registry / external extension files).
pub fn register_store_extension() {
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        const CWS: &str = "https://clients2.google.com/service/update2/crx";
        if let Some(id) = CHROME_STORE_ID {
            for root in [r"Software\Google\Chrome", r"Software\BraveSoftware\Brave-Browser", r"Software\Vivaldi"] {
                if let Ok((k, _)) = hkcu.create_subkey(format!(r"{root}\Extensions\{id}")) {
                    let _ = k.set_value("update_url", &CWS.to_string());
                }
            }
        }
        if let Some(id) = EDGE_STORE_ID {
            if let Ok((k, _)) = hkcu.create_subkey(format!(r"Software\Microsoft\Edge\Extensions\{id}")) {
                let _ = k.set_value("update_url", &"https://edge.microsoft.com/extensionwebstorebase/v1/crx".to_string());
            }
        }
    }
    #[cfg(not(windows))]
    {
        let Some(home) = directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf()) else { return };
        let json = "{ \"external_update_url\": \"https://clients2.google.com/service/update2/crx\" }";
        if let Some(id) = CHROME_STORE_ID {
            let dirs = if cfg!(target_os = "macos") {
                vec![
                    home.join("Library/Application Support/Google/Chrome/External Extensions"),
                    home.join("Library/Application Support/BraveSoftware/Brave-Browser/External Extensions"),
                ]
            } else {
                vec![] // Linux only reads system-wide folders (needs root)
            };
            for d in dirs {
                if std::fs::create_dir_all(&d).is_ok() {
                    let _ = std::fs::write(d.join(format!("{id}.json")), json);
                }
            }
        }
    }
}

#[cfg(test)]
mod path_tests {
    use super::plain_path;
    use std::path::PathBuf;

    #[test]
    fn strips_the_verbatim_prefix() {
        let verbatim = [r"\", r"\", "?", r"\"].concat();
        assert_eq!(
            plain_path(PathBuf::from(format!(r"{verbatim}C:\Apps\Fast\extension"))),
            PathBuf::from(r"C:\Apps\Fast\extension")
        );
        assert_eq!(
            plain_path(PathBuf::from(format!(r"{verbatim}UNC\srv\share\x"))),
            PathBuf::from([r"\", r"\", r"srv\share\x"].concat())
        );
        assert_eq!(plain_path(PathBuf::from(r"C:\plain\path")), PathBuf::from(r"C:\plain\path"));
    }
}
