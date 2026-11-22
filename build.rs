fn main() {
    // Embed the icon, the application manifest (per-monitor DPI v2, common
    // controls v6, UTF-8, long paths) and version info into Windows builds.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=assets/windows/fdm.rc");
    println!("cargo:rerun-if-changed=assets/windows/icon.ico");
    println!("cargo:rerun-if-changed=assets/windows/app.manifest");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        // windres hands include paths to the preprocessor through a shell, which
        // breaks on paths with spaces, so run it from the assets folder with
        // relative names only.
        let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("fdm-res.o");
        let windres = std::env::var("WINDRES").unwrap_or_else(|_| "windres".into());
        let status = std::process::Command::new(windres)
            .current_dir("assets/windows")
            .args(["-i", "fdm.rc", "-O", "coff", "-o"])
            .arg(&out)
            .status()
            .expect("windres not found (install MinGW-w64 binutils)");
        assert!(status.success(), "windres failed");
        println!("cargo:rustc-link-arg={}", out.display());
    } else {
        #[cfg(windows)]
        embed_resource::compile("assets/windows/fdm.rc", embed_resource::NONE)
            .manifest_required()
            .expect("failed to compile Windows resources");
    }
}
