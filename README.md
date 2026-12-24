<h1 align="center">Fast Download Manager</h1>

<p align="center">
  A fast, lightweight download manager for Windows with a clean macOS-style look.<br>
  Multi-connection downloads, YouTube and social-media video, combined internet connections and a browser extension, all in one small app.
</p>

<p align="center">
  <img src="docs/images/laptop-hero.png" alt="Fast Download Manager in dark and light mode on two laptops" width="100%">
</p>

<p align="center">
  <a href="../../releases/latest"><b>Download the latest installer</b></a>
  &nbsp;·&nbsp;
  <a href="#installation">Installation</a>
  &nbsp;·&nbsp;
  <a href="#uninstallation">Uninstallation</a>
  &nbsp;·&nbsp;
  <a href="CHANGELOG.md">Changelog</a>
</p>

## What it is

Fast Download Manager splits every file into many pieces and downloads them at the same time, so big files arrive much faster than in a browser. It also saves videos and music from YouTube, Instagram, TikTok and 1,000+ other sites, can add the speeds of several internet connections together (for example Wi-Fi plus a phone), and captures downloads straight from your browser.

The whole app is one small executable with no extra software to install. It lives in the system tray, hands memory it is not using back to Windows, and stays out of your way.

## Features

### Download engine
- **Multi-connection downloads.** Each file is split into up to 32 segments that download in parallel. A connection that finishes early takes half of the biggest remaining piece, so every connection stays busy until the end.
- **Pause and resume**, including after you restart the app or the PC. If the file changed on the server, the app tells you instead of mixing old and new data.
- **Automatic retries** with back-off. Stalled connections time out and reconnect.
- **Queue and scheduler.** Set how many downloads run at once, a daily start time and an optional stop time.
- **Speed limiter**, one limit shared by all downloads (videos included) plus one per download.
- **Categories** (Video, Music, Documents, Compressed, Programs, Images) with optional per-category folders, plus history, search and sorting by date, name or size.
- **Keyboard and screen readers.** Arrow keys move through the list, Ctrl-click and Shift-click select several, Ctrl+A selects all and Delete removes.
- **Link check.** The New Download sheet shows the real file name, size and whether the server supports resuming. Add many links at once, one per line.
- **Progress you can read.** Live speed graph, time remaining on the big card, in every row and in the details panel, "Finished in 2m 14s" for completed items, and a segment map for every connection.

### Video and music
- **YouTube, Shorts, Instagram Reels, TikTok, Facebook, X, Reddit, Vimeo and 1,000+ more sites.** Paste the page link and choose the original video (up to 4K and 8K where the site has it), audio only, or **MP3 at 320, 256, 192 or 128 kbps**.
- Powered by [yt-dlp](https://github.com/yt-dlp/yt-dlp) and ffmpeg, which the app fetches the first time you need them and keeps up to date.
- Friendly handling of the YouTube "confirm you're not a bot" check: the app retries, and you can choose to use your Firefox or Edge sign-in. Browser cookies are never read unless you choose that.

### Combine internet connections
- Use Wi-Fi, Ethernet and phones (USB tethering) at the same time. Each download's connections are spread across them, so the speeds add up.
- A **Combine** switch and live Wi-Fi and phone tiles on the dashboard show the speed of each network, with a built-in setup guide and a network test.
- Combining works for normal file downloads. Video-site downloads run over one connection.

### Browser integration
- **Chrome, Edge, Brave, Vivaldi, Opera and Firefox** through a small extension and native messaging.
- Captures browser downloads, adds a right-click **Download with Fast Download Manager** item, and shows a **Download video** button on videos (you can turn it off in Settings).
- A compact **rename and location popup** appears for browser downloads: change the file name, choose the folder and, for videos, pick the quality or MP3 bitrate before the download starts.

### Everyday comfort
- **Runs quietly in the tray.** Closing the window keeps downloads going. Optional **Start with Windows**, and the PC stays awake while something is downloading.
- **"Download Complete" and "Download Failed" popups** while the app is in the tray. They never take the keyboard from what you are doing. A finished one closes after 10 seconds.
- **Clipboard watching.** Copy a link and the app can offer to download it (off by default for the confirmation, so it never interrupts you).
- **Clear Downloads** removes finished and failed items from the list, with an optional "also delete the files" switch that is off by default. Deleted files go to the Recycle Bin.
- Sizes use the same units as Windows Explorer, so what you see matches what is on disk.

### Look and feel
- **Light and dark mode**, following Windows or set by hand.
- **Five dark styles** (Graphite, Midnight, OLED, Mocha, Plum) and **eight accent colors** (Blue, Purple, Pink, Red, Orange, Green, Teal, Graphite), applied instantly in Settings.
- **Liquid Glass** toolbar, sidebar, menus and dialogs: what is behind shows through, blurred. Solid when Windows transparency effects are off or in high contrast.
- A borderless toolbar with one play / pause button, and macOS-style dialogs, sliders and switches.
- Sharp at every display scale (100% to 300%), with a text size setting for extra scaling. The Inter font is built in.
- Settings page in the style of System Settings, plus an About section.

## Screenshots

<p align="center">
  <img src="docs/images/laptop-dark.png" alt="Dark mode with downloads in progress" width="48%">
  <img src="docs/images/laptop-light.png" alt="Light mode with downloads in progress" width="48%">
</p>
<p align="center">
  <img src="docs/images/laptop-settings.png" alt="Settings in the Midnight dark style with a purple accent" width="70%">
</p>

## Installation

**You need:** Windows 10 or 11 (64-bit). No administrator rights are needed, and nothing else has to be installed.

1. **Download the installer.** Open the [latest release](../../releases/latest) and download `Fast-Download-Manager-Setup.exe`.
2. **Run it.** If Windows SmartScreen says "Windows protected your PC", click **More info**, then **Run anyway**. This appears because the app is not code-signed yet.
3. **Click Install.** You can change the install folder and choose whether to add a desktop shortcut and connect your browsers. The app installs for your user account only (`%LOCALAPPDATA%\Programs\Fast Download Manager`), adds a Start menu entry and an entry in Windows **Settings > Apps > Installed apps**, and starts when it is done.
4. **Add the browser extension** (needed only if you want browser downloads captured):
   - Open the app, go to **Settings > Browser** and click **Add to Chrome / Edge / Brave / Firefox**. The app prepares the extension folder, copies its path and opens that browser's extensions page.
   - **Chrome, Edge, Brave, Vivaldi, Opera:** turn on **Developer mode**, click **Load unpacked** and paste the path (it is `%LOCALAPPDATA%\Programs\Fast Download Manager\extension`).
   - **Firefox:** open `about:debugging`, choose **This Firefox**, click **Load Temporary Add-on** and pick the `manifest.json` in that folder.
   - After loading or updating the extension, reload any open YouTube tab so the **Download video** button works.
5. **Use it.** Paste a link with **Ctrl+V**, press **Ctrl+N** for New Download, or just download from your browser.

Silent install for IT use: run the installer with `--install --silent`.

**Updating.** Run the newer installer. It replaces the old version in place, keeps your download list and settings, and closes the old copy if it is still running.

## Uninstallation

1. Open Windows **Settings > Apps > Installed apps**, find **Fast Download Manager**, and choose **Uninstall**.
   (Or run `"%LOCALAPPDATA%\Programs\Fast Download Manager\fast-download-manager.exe" --uninstall`.)
2. The app asks you to confirm, then asks whether to **also remove your download list and settings**. Choose Yes for a clean removal or No to keep them for a later reinstall. Uninstalling never deletes the files you downloaded.
3. Remove the browser extension from your browser's extensions page (the uninstaller removes the browser connection, but the browser keeps the extension itself).

The uninstaller removes the program folder, the shortcuts, the Apps entry and the browser connection. Silent uninstall: `--uninstall --silent`.

Your data lives in `%APPDATA%\FastDownloadManager\Fast Download Manager\data` (download list, settings and the video tools). Delete that folder if you removed the app but kept the data and want it gone.

## Frequently asked questions

**The button on YouTube says "App not reachable".** The app must be installed and running (it can be hidden in the tray), and the extension must be loaded in the same computer's browser. After reloading the extension, reload the YouTube tab as well.

**Does combining connections speed up YouTube downloads?** Not yet. Video-site downloads run over one connection. Normal file downloads from servers that allow several connections per file are spread across every network you switch on.

**Why does the first video download take a moment?** The app downloads yt-dlp and ffmpeg the first time you need them and keeps them up to date.

## For developers

```bash
cargo build --release
```

- **Windows (GNU toolchain):** needs MinGW-w64 binutils (`windres`, `dlltool`) on `PATH`, for example `winget install BrechtSanders.WinLibs.POSIX.MSVCRT`. `packaging/windows/build-installer.ps1` builds `dist/Fast Download Manager Setup.exe`. The MSVC toolchain works as-is.
- **macOS and Linux:** the code also builds there (`packaging/macos/make-dmg.sh` makes the .dmg). The Windows build is the one this README describes.
- **Tests:** `node tools/test-server.js` starts a local test server, then `cargo test --release -- --include-ignored --test-threads=1` runs the unit and end-to-end tests (segments, resume, limiter, flaky servers, bonding and more).

| Path | What |
| --- | --- |
| `src/engine.rs` | Download engine, queue, scheduler, limiter, persistence |
| `src/ui.rs` | Interface (egui / eframe) |
| `src/installer.rs` | Self-installer and uninstaller |
| `src/native_host.rs` | Native-messaging host mode, used when the browser launches the app |
| `src/ipc.rs` | Token-protected localhost channel: single instance, browser and installer |
| `src/integration.rs` | Browser host registration and the embedded extension |
| `src/media.rs` | Video and audio from websites (yt-dlp and ffmpeg) |
| `src/net.rs` | Network adapters and bonding |
| `extension/` | Browser extension (Manifest V3, Chromium and Firefox) |
| `packaging/` | Installer and store packaging scripts |

The interface uses [egui](https://github.com/emilk/egui) through eframe (DirectX 12 on Windows, OpenGL elsewhere): pure Rust, no web view. `vendor/` holds two small patches: one line in wgpu-hal for the see-through window, and the glass pane in egui-wgpu. Some ideas for network combining (finishing work stealing, the shared-connection check) were inspired by [Plexo](https://github.com/anmolkapil/plexo) (MIT); the code here is a separate implementation.

## Credits

Made by **[@gadgetcue](https://www.youtube.com/@gadgetcue)**.

Follow for more apps, tips and reviews:

- **YouTube:** [youtube.com/@gadgetcue](https://www.youtube.com/@gadgetcue)
- **Instagram:** [instagram.com/gadgetcue](https://www.instagram.com/gadgetcue)
- **Telegram:** [t.me/gadgetcue](https://t.me/gadgetcue)

Built with Rust, [egui](https://github.com/emilk/egui), [yt-dlp](https://github.com/yt-dlp/yt-dlp), [ffmpeg](https://ffmpeg.org) and the [Inter](https://rsms.me/inter/) font (SIL Open Font License).
