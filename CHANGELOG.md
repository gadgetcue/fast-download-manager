# Changelog

## 0.3.0

A big round of polish on the download manager: a new pill toolbar, dark styles and accent colors, a finished-download popup, a rename/location popup for browser downloads, and much lower idle memory.

### New features

- **Pill toolbar.** The toolbar is now a row of floating capsules (New Download, Clear / Pause / Queue, theme and Settings) with a search pill. The title bar takes the toolbar color on Windows 11. Hover, press and "lit" states animate, and there is a "Reduce toolbar animations" switch.
- **Dark styles and accent colors.** Five dark looks (Graphite, Midnight, OLED, Mocha, Plum) and eight accent colors (Blue, Purple, Pink, Red, Orange, Green, Teal, Graphite), applied live from Settings > Appearance.
- **"Download complete" popup.** When a download finishes while the app sits in the tray, a centered macOS-style popup counts down 10 seconds and offers Open, Show in Folder, Share and Delete (Delete asks twice). It can be turned off in Settings.
- **Small rename / location popup for browser downloads.** Clicking the browser button or a downloadable link shows a compact window to rename the file, choose the folder and, for videos, pick the original video, audio only or an MP3 bitrate (320, 256, 192 or 128 kbps).
- **Clear Downloads.** Removes finished and failed items (never running, queued or paused ones), with an optional "also delete the files" switch that is off by default.
- **Time remaining and "Finished in ...".** Time left shows on the big card, in every row and in the details panel. Finished items show how long they took.
- **Run in the background.** The app lives in the system tray, starts hidden when the browser helper launches it, and never pops up on its own.
- **Combine networks.** A Combine switch and clickable network tiles show Wi-Fi and a second connection (for example an iPhone over USB-C) with live per-network speed and an animated "Combined" label.
- **About section.** Credits, version, and YouTube and Instagram links.
- **Settings for capture.** Switches for the browser pop-up on videos (synced with the extension), asking before downloading a copied link, and confirming browser downloads.

### Improvements

- **Idle memory.** While hidden in the tray the app gives unused memory back to Windows: about 152 MB before, about 1 MB in Task Manager after.
- **Sizes match Windows Explorer.** File sizes and speed limits now use 1024-based units, so the numbers agree with what Explorer shows.
- **Steady video totals.** For YouTube-style downloads the total is estimated from the chosen quality up front, so the size and progress bar no longer jump when the audio part starts.
- **macOS-style dialogs.** The rename popup, Quit, Clear Downloads and Delete confirmations use a centered icon, centered text and full-width rounded buttons.
- **Apple-style controls.** Sliders, segmented controls and selection highlights follow macOS styling; header pills line up at one height.
- **Dashboard.** The Speed and Networks tiles are always visible and the same size; speed from video downloads is shown on the network it really uses.
- **Light and dark icons.** The Start-menu icon follows the Windows theme; sidebar icons are crisp anti-aliased tiles in both themes.
- **Browser extension 0.3.1.** A smaller "Download video" pill and a matching toggle in Settings.

### Fixes

- Plain video links now offer the original video, not only MP3.
- YouTube "confirm you're not a bot" errors are retried automatically, with buttons to retry using Firefox or Edge sign-in (no browser cookies are read unless you choose it).
- Ctrl+V and the Paste button now open the New Download sheet with a copied link.
- The download bar animates smoothly when a download starts.
- No more UI flicker when the pointer moves quickly over the window.
- Text no longer looks stretched when minimizing and maximizing.
- Closing the popup after Download no longer flashes the main window open.
- Updating the app closes any old copy that was still running.
