//! Fast Download Manager — a lightweight, multi-connection download manager.
//!
//! One executable does everything: the app itself, its own installer (when the
//! file is named "...Setup..." or run with --install), the uninstaller
//! (--uninstall) and the browser's native-messaging host.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod anim;
mod clipboard;
#[cfg(windows)]
mod backdrop;
#[cfg(windows)]
mod drag;
mod engine;
mod installer;
mod integration;
mod ipc;
mod logo;
mod media;
mod model;
mod native_host;
mod net;
mod platform;
mod proxy;
#[cfg(feature = "shots")]
mod shots;
mod ui;

use model::AddRequest;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // A browser started us as its native-messaging host.
    if native_host::is_host_invocation(&args) {
        native_host::run();
        return Ok(());
    }
    if args.iter().any(|a| a == "--uninstall") {
        installer::uninstall(&args);
        return Ok(());
    }
    if installer::is_setup_invocation(&args) {
        return installer::run_gui(&args);
    }
    if let Some(i) = args.iter().position(|a| a == "--export-icons") {
        let dir = args.get(i + 1).map(std::path::PathBuf::from).unwrap_or_else(|| "icons".into());
        if let Err(e) = logo::export(&dir) {
            eprintln!("{e}");
        }
        return Ok(());
    }
    if args.iter().any(|a| a == "--register-browser") {
        let exe = std::env::current_exe().unwrap_or_default();
        match integration::install(&engine::data_dir(), &exe) {
            Ok(m) => println!("{m}"),
            Err(e) => eprintln!("{e}"),
        }
        return Ok(());
    }

    let background = args.iter().any(|a| a == "--background");
    let url = args.iter().find(|a| a.starts_with("http://") || a.starts_with("https://")).cloned();

    // Single instance: hand the request to the running app and quit.
    let data_dir = engine::data_dir();
    let msg = match &url {
        Some(u) => serde_json::json!({"type": "add", "url": u, "from": "cli"}),
        None => serde_json::json!({"type": "show"}),
    };
    // Started by the browser helper while the app is already running: nothing to do (and
    // the window must not pop up).
    if background && ipc::send_to_running(&data_dir, &serde_json::json!({"type": "ping"})) {
        return Ok(());
    }
    if ipc::send_to_running(&data_dir, &msg) {
        return Ok(());
    }

    let engine = engine::Engine::new();
    ipc::start_server(engine.clone());
    let e3 = engine.clone();
    platform::keep_awake_while(move || {
        let st = e3.inner.state.lock();
        st.settings.keep_awake && st.downloads.iter().any(|d| d.status.is_active())
    });
    // Keep the sign-in entry pointing at this copy of the app.
    if engine.inner.state.lock().settings.start_with_windows {
        let _ = platform::set_autostart(true);
    }
    clipboard::start(engine.clone());
    if let Some(u) = url {
        engine.submit_request(AddRequest { url: u, source: "manual", ..Default::default() });
    }

    let translucent = engine.inner.state.lock().settings.vibrancy && cfg!(target_os = "macos");
    let viewport = eframe::egui::ViewportBuilder::default()
        .with_title("Fast Download Manager")
        .with_app_id("fast-download-manager")
        .with_inner_size([1080.0, 720.0])
        .with_min_inner_size([880.0, 540.0])
        .with_icon(logo::icon_data(64, false))
        .with_visible(!(background && cfg!(windows)))
        .with_transparent(cfg!(windows) || translucent)
        // The app draws its own title bar (merged with the toolbar) on Windows.
        .with_decorations(!cfg!(windows));
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions { viewport, ..Default::default() };
    #[cfg(windows)]
    {
        options.wgpu_options.wgpu_setup = see_through_gpu();
    }
    let e2 = engine.clone();
    let res = eframe::run_native(
        "Fast Download Manager",
        options,
        Box::new(move |cc| Ok(Box::new(ui::FdmApp::new(cc, e2)))),
    );
    engine.save_now();
    // Only remove the port file if it is still ours.
    if ipc::read_port_file(&data_dir).is_some_and(|(_, t)| t == engine.inner.ipc_token) {
        let _ = std::fs::remove_file(ipc::port_file(&data_dir));
    }
    res
}

/// DirectX 12 presenting through DirectComposition, so the window can be see-through; on the power-saving chip, which
/// drives the laptop screen.
#[cfg(windows)]
fn see_through_gpu() -> eframe::egui_wgpu::WgpuSetup {
    use eframe::egui_wgpu::WgpuSetupCreateNew;
    let mut setup = WgpuSetupCreateNew::without_display_handle();
    setup.instance_descriptor.backends = wgpu::Backends::DX12;
    setup.instance_descriptor.backend_options.dx12.presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
    setup.power_preference = wgpu::PowerPreference::LowPower;
    let usual = setup.device_descriptor.clone();
    setup.device_descriptor = std::sync::Arc::new(move |adapter| {
        let mut d = usual(adapter);
        d.memory_hints = wgpu::MemoryHints::MemoryUsage;
        d
    });
    setup.into()
}
