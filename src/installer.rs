//! Self-installer and uninstaller.
//!
//! The release executable is a single file that installs itself: when its
//! file name contains "setup"/"install" (or it's run with `--install`) it shows
//! a small installer window, copies itself to a per-user location, writes the
//! browser extension, creates shortcuts / an app bundle / a .desktop entry,
//! registers browser integration and an uninstaller, then launches the app.
//! No administrator rights are needed on any platform.

use crate::{engine, integration, ipc, ui};
use eframe::egui::{self, Color32, CornerRadius, Margin, Sense, Stroke, vec2};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const APP_NAME: &str = "Fast Download Manager";
const EXE_NAME: &str = if cfg!(windows) { "fast-download-manager.exe" } else { "fast-download-manager" };
#[cfg(not(windows))]
static ICON_PNG: &[u8] = include_bytes!("../assets/icons/icon-512.png");

pub fn is_setup_invocation(args: &[String]) -> bool {
    if args.iter().any(|a| a == "--install") {
        return true;
    }
    let stem = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_lowercase()))
        .unwrap_or_default();
    stem.contains("setup") || stem.contains("install")
}

/// Default per-user install folder (holds the executable).
pub fn default_install_dir() -> PathBuf {
    let base = directories::BaseDirs::new();
    if cfg!(windows) {
        base.map(|b| b.data_local_dir().join("Programs").join(APP_NAME)).unwrap_or_default()
    } else if cfg!(target_os = "macos") {
        base.map(|b| b.home_dir().join("Applications").join(format!("{APP_NAME}.app")).join("Contents/MacOS"))
            .unwrap_or_default()
    } else {
        base.map(|b| b.data_local_dir().join("fast-download-manager")).unwrap_or_default()
    }
}

#[derive(Clone)]
pub struct Options {
    pub dir: PathBuf,
    pub desktop_shortcut: bool,
    pub browser: bool,
    pub launch: bool,
}

fn step(progress: &Arc<Mutex<(f32, String)>>, f: f32, msg: &str) {
    if let Ok(mut p) = progress.lock() {
        *p = (f, msg.to_string());
    }
}

/// Ask a running copy to quit and wait for it.
fn close_running() {
    let dir = engine::data_dir();
    if ipc::request(&dir, serde_json::json!({"type": "quit"}), Duration::from_secs(2)).is_some() {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(8) {
            std::thread::sleep(Duration::from_millis(200));
            if ipc::request(&dir, serde_json::json!({"type": "ping"}), Duration::from_millis(500)).is_none() {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

pub fn install(opts: &Options, progress: &Arc<Mutex<(f32, String)>>) -> Result<PathBuf, String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    step(progress, 0.1, "Closing Fast Download Manager…");
    close_running();

    step(progress, 0.3, "Copying files…");
    std::fs::create_dir_all(&opts.dir).map_err(|e| format!("Can't create {}: {e}", opts.dir.display()))?;
    let target = opts.dir.join(EXE_NAME);
    let same = me.canonicalize().ok() == target.canonicalize().ok();
    if !same {
        if target.exists() {
            // A running executable can't be overwritten on Windows, but it can be renamed.
            let old = opts.dir.join(format!("{EXE_NAME}.old"));
            let _ = std::fs::remove_file(&old);
            std::fs::rename(&target, &old).map_err(|e| format!("Couldn't replace the old version: {e}"))?;
            let _ = std::fs::remove_file(&old);
        }
        std::fs::copy(&me, &target).map_err(|e| format!("Couldn't copy the app: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755));
        }
    }

    step(progress, 0.5, "Adding the browser extension…");
    let ext_dir = extension_install_dir(&opts.dir);
    integration::write_extension(&ext_dir).map_err(|e| format!("Couldn't write the extension: {e}"))?;

    step(progress, 0.65, "Creating shortcuts…");
    platform::register(opts, &target)?;

    if opts.browser {
        step(progress, 0.85, "Setting up browser integration…");
        let data = engine::data_dir();
        let _ = std::fs::create_dir_all(&data);
        integration::install(&data, &target)?;
        integration::register_store_extension();
    }
    step(progress, 1.0, "Installed");
    Ok(target)
}

/// The unpacked extension sits next to the installed app.
pub fn extension_install_dir(exe_dir: &Path) -> PathBuf {
    if cfg!(target_os = "macos") {
        // .app/Contents/MacOS -> .app/Contents/Resources/extension
        exe_dir.parent().map(|c| c.join("Resources").join("extension")).unwrap_or_else(|| exe_dir.join("extension"))
    } else {
        exe_dir.join("extension")
    }
}

pub fn launch(exe: &Path) {
    let mut cmd = std::process::Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0000_0008 | 0x0000_0200); // detached, new process group
    }
    let _ = cmd.spawn();
}

// ---------------------------------------------------------------------------
// Uninstall
// ---------------------------------------------------------------------------

pub fn uninstall(args: &[String]) {
    let quiet = args.iter().any(|a| a == "--silent");
    if !quiet {
        let r = rfd::MessageDialog::new()
            .set_title("Uninstall Fast Download Manager")
            .set_description("Remove Fast Download Manager from this computer? Files you downloaded are kept.")
            .set_buttons(rfd::MessageButtons::OkCancelCustom("Uninstall".into(), "Cancel".into()))
            .set_level(rfd::MessageLevel::Warning)
            .show();
        if !matches!(r, rfd::MessageDialogResult::Custom(ref s) if s == "Uninstall") && r != rfd::MessageDialogResult::Ok {
            return;
        }
    }
    close_running();
    let data = engine::data_dir();
    integration::uninstall(&data);
    let exe = std::env::current_exe().unwrap_or_default();
    let dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    platform::unregister(&dir);
    let _ = std::fs::remove_dir_all(extension_install_dir(&dir));
    let remove_data = !quiet
        && rfd::MessageDialog::new()
            .set_title("Uninstall Fast Download Manager")
            .set_description("Also remove your download list and settings?")
            .set_buttons(rfd::MessageButtons::YesNo)
            .show()
            == rfd::MessageDialogResult::Yes;
    if remove_data {
        let _ = std::fs::remove_dir_all(&data);
    }
    platform::delete_self_later(&exe, &dir);
}

// ---------------------------------------------------------------------------
// Platform specifics
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod platform {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\FastDownloadManager";
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    fn start_menu() -> Option<PathBuf> {
        directories::BaseDirs::new().map(|b| b.config_dir().join(r"Microsoft\Windows\Start Menu\Programs"))
    }
    fn desktop() -> Option<PathBuf> {
        directories::UserDirs::new().and_then(|u| u.desktop_dir().map(Path::to_path_buf))
    }

    fn ps_quote(s: &str) -> String {
        format!("'{}'", s.replace('\'', "''"))
    }

    /// The icon as a file whose name changes with its content, so Windows' icon cache
    /// (Start menu, taskbar, Apps list) can't keep showing an old one.
    fn write_icon(dir: &Path) -> PathBuf {
        // The Start menu / app list shows this file: pick the variant that suits the
        // current Windows theme (dark icon on a dark Start menu).
        let dark = {
            use winreg::RegKey;
            use winreg::enums::HKEY_CURRENT_USER;
            RegKey::predef(HKEY_CURRENT_USER)
                .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
                .and_then(|k| k.get_value::<u32, _>("SystemUsesLightTheme"))
                .map(|v| v == 0)
                .unwrap_or(false)
        };
        let ico_bytes = crate::logo::ico(dark);
        let ICO: &[u8] = &ico_bytes;
        let name = format!("app-{:08x}.ico", crc32fast::hash(ICO));
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if n.starts_with("app-") && n.ends_with(".ico") && n != name {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
        let p = dir.join(name);
        let _ = std::fs::write(&p, ICO);
        p
    }

    /// Tell Explorer and the Start menu that icons changed.
    fn refresh_shell_icons(paths: &[PathBuf]) {
        use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNE_UPDATEITEM, SHCNF_IDLIST, SHCNF_PATHW};
        unsafe {
            for p in paths {
                let wide: Vec<u16> = p.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
                SHChangeNotify(SHCNE_UPDATEITEM as i32, SHCNF_PATHW, wide.as_ptr() as _, std::ptr::null());
            }
            SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null());
        }
    }

    fn shortcut(lnk: &Path, target: &Path, icon: &Path) -> Result<(), String> {
        // Recreate rather than update, so the shell re-reads it.
        let _ = std::fs::remove_file(lnk);
        let script = format!(
            "$s=(New-Object -ComObject WScript.Shell).CreateShortcut({});$s.TargetPath={};$s.WorkingDirectory={};$s.IconLocation={};$s.Description='Fast Download Manager';$s.Save()",
            ps_quote(&lnk.to_string_lossy()),
            ps_quote(&target.to_string_lossy()),
            ps_quote(&target.parent().unwrap_or(target).to_string_lossy()),
            ps_quote(&format!("{},0", icon.to_string_lossy())),
        );
        let out = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() && lnk.exists() {
            Ok(())
        } else {
            Err(format!("Couldn't create a shortcut: {}", String::from_utf8_lossy(&out.stderr).trim()))
        }
    }

    pub fn register(opts: &Options, exe: &Path) -> Result<(), String> {
        let icon = write_icon(exe.parent().unwrap_or(exe));
        let mut links = vec![];
        if let Some(sm) = start_menu() {
            let _ = std::fs::create_dir_all(&sm);
            let l = sm.join(format!("{APP_NAME}.lnk"));
            shortcut(&l, exe, &icon)?;
            links.push(l);
        }
        if opts.desktop_shortcut {
            if let Some(d) = desktop() {
                let l = d.join(format!("{APP_NAME}.lnk"));
                if shortcut(&l, exe, &icon).is_ok() {
                    links.push(l);
                }
            }
        }
        links.push(exe.to_path_buf());
        refresh_shell_icons(&links);
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (k, _) = hkcu.create_subkey(UNINSTALL_KEY).map_err(|e| e.to_string())?;
        let exe_s = exe.to_string_lossy().to_string();
        let size_kb = std::fs::metadata(exe).map(|m| (m.len() / 1024) as u32).unwrap_or(0);
        let set = |n: &str, v: &str| k.set_value(n, &v.to_string()).map_err(|e| e.to_string());
        set("DisplayName", APP_NAME)?;
        set("DisplayVersion", env!("CARGO_PKG_VERSION"))?;
        set("Publisher", APP_NAME)?;
        set("DisplayIcon", &icon.to_string_lossy())?;
        set("InstallLocation", &exe.parent().unwrap_or(exe).to_string_lossy())?;
        set("UninstallString", &format!("\"{exe_s}\" --uninstall"))?;
        set("QuietUninstallString", &format!("\"{exe_s}\" --uninstall --silent"))?;
        k.set_value("NoModify", &1u32).map_err(|e| e.to_string())?;
        k.set_value("NoRepair", &1u32).map_err(|e| e.to_string())?;
        k.set_value("EstimatedSize", &size_kb).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn unregister(_dir: &Path) {
        if let Some(sm) = start_menu() {
            let _ = std::fs::remove_file(sm.join(format!("{APP_NAME}.lnk")));
        }
        if let Some(d) = desktop() {
            let _ = std::fs::remove_file(d.join(format!("{APP_NAME}.lnk")));
        }
        let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(UNINSTALL_KEY);
        let _ = crate::platform::set_autostart(false);
    }

    pub fn delete_self_later(_exe: &Path, dir: &Path) {
        // The running executable can't delete itself; a detached shell does it a moment later.
        let cmd = format!("ping -n 3 127.0.0.1 >nul & rmdir /s /q \"{}\"", dir.display());
        let _ = std::process::Command::new("cmd.exe")
            .raw_arg(format!("/c {cmd}"))
            .creation_flags(CREATE_NO_WINDOW | 0x0000_0008)
            .spawn();
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;

    fn icns(png: &[u8]) -> Vec<u8> {
        // Minimal .icns with a single 512px PNG ("ic09") entry.
        let mut v = Vec::with_capacity(png.len() + 16);
        v.extend_from_slice(b"icns");
        v.extend_from_slice(&((png.len() + 16) as u32).to_be_bytes());
        v.extend_from_slice(b"ic09");
        v.extend_from_slice(&((png.len() + 8) as u32).to_be_bytes());
        v.extend_from_slice(png);
        v
    }

    pub fn register(_opts: &Options, _exe: &Path) -> Result<(), String> {
        let contents = _exe.parent().and_then(Path::parent).ok_or("bad bundle path")?;
        let res = contents.join("Resources");
        std::fs::create_dir_all(&res).map_err(|e| e.to_string())?;
        std::fs::write(res.join("AppIcon.icns"), icns(ICON_PNG)).map_err(|e| e.to_string())?;
        let plist = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>{APP_NAME}</string>
<key>CFBundleDisplayName</key><string>{APP_NAME}</string>
<key>CFBundleIdentifier</key><string>app.fastdownloadmanager</string>
<key>CFBundleVersion</key><string>{v}</string>
<key>CFBundleShortVersionString</key><string>{v}</string>
<key>CFBundleExecutable</key><string>{EXE_NAME}</string>
<key>CFBundleIconFile</key><string>AppIcon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
</dict></plist>
"#,
            v = env!("CARGO_PKG_VERSION")
        );
        std::fs::write(contents.join("Info.plist"), plist).map_err(|e| e.to_string())?;
        // Let Finder pick up the new icon.
        let _ = std::process::Command::new("touch").arg(contents.parent().unwrap_or(contents)).status();
        Ok(())
    }

    pub fn unregister(_dir: &Path) {}

    pub fn delete_self_later(_exe: &Path, dir: &Path) {
        // dir = .app/Contents/MacOS -> remove the whole bundle
        if let Some(bundle) = dir.parent().and_then(Path::parent) {
            if bundle.extension().is_some_and(|e| e == "app") {
                let _ = std::fs::remove_dir_all(bundle);
            }
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod platform {
    use super::*;

    fn home() -> PathBuf {
        directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf()).unwrap_or_default()
    }
    fn desktop_file() -> PathBuf {
        home().join(".local/share/applications/fast-download-manager.desktop")
    }
    fn icon_file() -> PathBuf {
        home().join(".local/share/icons/hicolor/512x512/apps/fast-download-manager.png")
    }
    fn bin_link() -> PathBuf {
        home().join(".local/bin/fast-download-manager")
    }

    pub fn register(opts: &Options, exe: &Path) -> Result<(), String> {
        let icon = icon_file();
        std::fs::create_dir_all(icon.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(&icon, ICON_PNG).map_err(|e| e.to_string())?;
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName={APP_NAME}\nComment=Fast multi-connection download manager\nExec=\"{}\" %U\nIcon=fast-download-manager\nTerminal=false\nCategories=Network;FileTransfer;\nStartupWMClass=fast-download-manager\n",
            exe.display()
        );
        let df = desktop_file();
        std::fs::create_dir_all(df.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(&df, &entry).map_err(|e| e.to_string())?;
        let link = bin_link();
        let _ = std::fs::create_dir_all(link.parent().unwrap());
        let _ = std::fs::remove_file(&link);
        let _ = std::os::unix::fs::symlink(exe, &link);
        if opts.desktop_shortcut {
            if let Some(d) = directories::UserDirs::new().and_then(|u| u.desktop_dir().map(Path::to_path_buf)) {
                let p = d.join("fast-download-manager.desktop");
                if std::fs::write(&p, &entry).is_ok() {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755));
                }
            }
        }
        let _ = std::process::Command::new("update-desktop-database")
            .arg(df.parent().unwrap())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        Ok(())
    }

    pub fn unregister(_dir: &Path) {
        let _ = std::fs::remove_file(desktop_file());
        let _ = std::fs::remove_file(icon_file());
        let _ = std::fs::remove_file(bin_link());
        if let Some(d) = directories::UserDirs::new().and_then(|u| u.desktop_dir().map(Path::to_path_buf)) {
            let _ = std::fs::remove_file(d.join("fast-download-manager.desktop"));
        }
    }

    pub fn delete_self_later(exe: &Path, dir: &Path) {
        // On Unix a running executable can simply be unlinked.
        let _ = std::fs::remove_file(exe);
        let _ = std::fs::remove_dir_all(dir);
    }
}

// ---------------------------------------------------------------------------
// Installer window
// ---------------------------------------------------------------------------

#[derive(PartialEq)]
enum Phase {
    Ready,
    Installing,
    Done(PathBuf),
    Failed(String),
}

struct SetupApp {
    opts: Options,
    dir_text: String,
    phase: Phase,
    progress: Arc<Mutex<(f32, String)>>,
    result: Arc<Mutex<Option<Result<PathBuf, String>>>>,
    upgrading: bool,
}

pub fn run_gui(args: &[String]) -> eframe::Result<()> {
    let opts = Options { dir: default_install_dir(), desktop_shortcut: true, browser: true, launch: true };
    if args.iter().any(|a| a == "--silent") {
        let p = Arc::new(Mutex::new((0.0, String::new())));
        match install(&opts, &p) {
            Ok(exe) => {
                if !args.iter().any(|a| a == "--no-launch") {
                    launch(&exe);
                }
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    let upgrading = opts.dir.join(EXE_NAME).exists();
    let viewport = egui::ViewportBuilder::default()
        .with_title(format!("{APP_NAME} Setup"))
        .with_inner_size([520.0, 400.0])
        .with_resizable(false)
        .with_maximize_button(false)
        .with_icon(crate::logo::icon_data(64, false));
    let native = eframe::NativeOptions { viewport, centered: true, ..Default::default() };
    eframe::run_native(
        &format!("{APP_NAME} Setup"),
        native,
        Box::new(move |cc| {
            ui::setup_style(&cc.egui_ctx);
            Ok(Box::new(SetupApp {
                dir_text: opts.dir.to_string_lossy().to_string(),
                opts,
                phase: Phase::Ready,
                progress: Arc::new(Mutex::new((0.0, String::new()))),
                result: Arc::new(Mutex::new(None)),
                upgrading,
            }))
        }),
    )
}

impl eframe::App for SetupApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let pal = ui::Pal::new(ui.visuals().dark_mode, false);
        if let Some(r) = self.result.lock().ok().and_then(|mut r| r.take()) {
            self.phase = match r {
                Ok(exe) => Phase::Done(exe),
                Err(e) => Phase::Failed(e),
            };
        }
        if self.phase == Phase::Installing {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(pal.bg).inner_margin(Margin::same(28)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
                    ui::paint_app_icon(ui.painter(), r);
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new(APP_NAME).font(ui::display(22.0)).color(pal.label));
                        let sub = if self.upgrading {
                            format!("Update to version {}", env!("CARGO_PKG_VERSION"))
                        } else {
                            format!("Version {}", env!("CARGO_PKG_VERSION"))
                        };
                        ui.label(egui::RichText::new(sub).color(pal.secondary));
                    });
                });
                ui.add_space(22.0);
                match &self.phase {
                    Phase::Ready => self.ready(ui, &pal),
                    Phase::Installing => {
                        let (f, msg) = self.progress.lock().map(|p| p.clone()).unwrap_or_default();
                        ui.add_space(30.0);
                        ui.label(egui::RichText::new(msg).color(pal.label));
                        ui.add_space(8.0);
                        let w = ui.available_width();
                        let (bar, _) = ui.allocate_exact_size(vec2(w, 6.0), Sense::hover());
                        ui.painter().rect_filled(bar, 3.0, pal.fill);
                        let mut fill = bar;
                        fill.set_width(bar.width() * f.max(0.03));
                        ui.painter().rect_filled(fill, 3.0, pal.accent);
                    }
                    Phase::Done(exe) => {
                        let exe = exe.clone();
                        ui.add_space(20.0);
                        ui.label(egui::RichText::new("Fast Download Manager is installed.").font(ui::bold(15.0)));
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(
                                "Find it in the Start menu / Applications. To capture browser downloads, open the app's \
                                 Settings › Browser and add the extension.",
                            )
                            .color(pal.secondary),
                        );
                        ui.add_space(24.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui::pill(ui, &pal, "Open", true).clicked() {
                                launch(&exe);
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                            if ui::pill(ui, &pal, "Close", false).clicked() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        });
                    }
                    Phase::Failed(e) => {
                        let e = e.clone();
                        ui.add_space(20.0);
                        ui.label(egui::RichText::new("Installation didn't finish").font(ui::bold(15.0)).color(pal.red));
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new(e).color(pal.secondary));
                        ui.add_space(24.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui::pill(ui, &pal, "Try Again", true).clicked() {
                                self.phase = Phase::Ready;
                            }
                            if ui::pill(ui, &pal, "Close", false).clicked() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        });
                    }
                }
            });
    }
}

impl SetupApp {
    fn ready(&mut self, ui: &mut egui::Ui, pal: &ui::Pal) {
        ui.label(egui::RichText::new("Install location").font(ui::regular(12.0)).color(pal.secondary));
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.dir_text)
                    .desired_width(ui.available_width() - 96.0)
                    .margin(Margin::symmetric(10, 6))
                    .background_color(pal.fill),
            );
            if ui::pill(ui, pal, "Change…", false).clicked() {
                if let Some(p) = rfd::FileDialog::new().pick_folder() {
                    self.dir_text = p.join(APP_NAME).to_string_lossy().to_string();
                }
            }
        });
        ui.add_space(14.0);
        egui::Frame::new()
            .fill(if pal.dark { Color32::from_rgb(38, 38, 41) } else { Color32::from_rgb(246, 246, 249) })
            .stroke(Stroke::new(1.0, pal.separator))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(14, 4))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let row = |ui: &mut egui::Ui, label: &str, v: &mut bool| {
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), 34.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.label(label);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui::toggle(ui, pal, v));
                        },
                    );
                };
                if !cfg!(target_os = "macos") {
                    row(ui, "Desktop shortcut", &mut self.opts.desktop_shortcut);
                }
                row(ui, "Browser integration", &mut self.opts.browser);
                row(ui, "Open when finished", &mut self.opts.launch);
            });
        ui.add_space(20.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label = if self.upgrading { "Update" } else { "Install" };
            if ui::pill(ui, pal, label, true).clicked() {
                let mut opts = self.opts.clone();
                opts.dir = PathBuf::from(self.dir_text.trim());
                if cfg!(target_os = "macos") && !self.dir_text.contains(".app") {
                    opts.dir = opts.dir.join(format!("{APP_NAME}.app")).join("Contents/MacOS");
                }
                let progress = self.progress.clone();
                let result = self.result.clone();
                let ctx = ui.ctx().clone();
                self.phase = Phase::Installing;
                std::thread::spawn(move || {
                    let r = install(&opts, &progress);
                    if let (Ok(exe), true) = (&r, opts.launch) {
                        launch(exe);
                        if let Ok(mut res) = result.lock() {
                            *res = Some(r);
                        }
                        ctx.request_repaint();
                        std::thread::sleep(Duration::from_millis(600));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        return;
                    }
                    if let Ok(mut res) = result.lock() {
                        *res = Some(r);
                    }
                    ctx.request_repaint();
                });
            }
            ui.label(
                egui::RichText::new("No administrator rights needed.").font(ui::regular(11.5)).color(pal.tertiary),
            );
        });
    }
}
