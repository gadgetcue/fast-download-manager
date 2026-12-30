# Changelog

## 0.4.1
- Fixed the see-through strip around the sidebar: after a download pop-up closed, the main window could stay drawn slightly smaller than its frame, leaving a gap at its edges.
- Fixed the same strip around the download pop-ups when the text size in Settings is not 100%.
- The dark sidebar and pop-ups are a little more solid, so labels stay readable over a bright window.
- The sidebar fills the window to its edges, and the toolbar, cards and list end on one right edge.
- Clearer order of text: page title, then section titles, then file names. The sidebar no longer repeats the app name.
- The taskbar button now shows how far along the downloads are.
- The speed card says how many downloads are running and when they will all be done, and its graph is filled in.
- In the list, the main button of each row sits at the right edge; the remove button appears beside it when you point at the row.
- Press Return to open a finished download and Space to pause or resume the selected ones.
- Drop a text file of links on the window to add them all.
- Notices are a pane of glass with a symbol, and long ones wrap instead of running off the window.
- The Info pane puts its buttons side by side, and the piece map has round ends.
- Tidier sidebar status, more room under the toolbar, and Settings has the same title as the other pages.

## 0.4.0
- New symbol set in the sidebar, toolbar and buttons, and a macOS-style clear button.
- A video keeps its share of the speed limit while files download.
- The toolbar no longer gets cut off beside the details pane; every sidebar item stays visible in a small window.
- The failed-download window keeps Retry blue, uses plain words and is shorter. The finished window stays while you point at it.
- Enter confirms dialogs, keyboard focus is easier to see, emoji show in file names, and very quick downloads are announced too.
- Pop-ups, menus and dialogs have a macOS-style window shadow and hairline edge; the light pop-up glass is less grey.
- Removing an unfinished download also removes its partly downloaded file, after asking. Everything the app deletes goes to the Recycle Bin.
- The trash button deletes the selected downloads only. Select with click, Ctrl-click, Shift-click, the arrow keys and Ctrl+A; Delete removes. Sort by date, name or size.
- A video downloaded again in another quality gets its own file, and each video download keeps its part files to itself.
- One speed limit is shared by all downloads, videos included, and changes apply at once. Pausing a video stops the whole download process.
- A small window says when a download fails while the app is in the tray. These windows never take the keyboard.
- New settings: Start with Windows (off) and Keep the computer awake while downloading.
- Stored sign-in cookies are dropped once a download finishes.
- Screen readers can read the app.
- Liquid Glass on the toolbar, menus and dialogs, larger card corners and quicker transitions.
- The YouTube share panel's button icon is the right size again (reload the browser extension).
- Scroll bars have their own gutter and scrolling stretches and springs back at the ends.
- The download pop-up's shadow is drawn only outside its card.
- Switches are now the macOS regular size (38 x 22, 18 px knob).
- Sidebar uses solid system-blue symbols; toolbar is borderless with one play/pause button, a neutral list toggle, trash and a Clear (sparkle) button.
- Download pop-up windows sit on live blurred glass like the sidebar.

### macOS look, window and download fixes

- New Finder-style toolbar: title and count on the left, Resume/Pause segmented control, queue, trash and theme buttons in the middle, a split Add button (Paste link, Add multiple links, Add from file) and a flat Search pill on the right. New shortcuts: Ctrl+Shift+V, Ctrl+O.
- The download pop-up no longer has a thin white line across its top edge.
- A plain background-colour layer under the window, so a frame Windows shows a moment before the app has drawn it matches the app instead of showing see-through glass.

- Sidebar flush with the window with a live blur of whatever is behind it ("Translucent sidebar" switch; solid when the window is in the background); "Fast Download Manager" title; thinner Settings gear.
- Window corners are Windows' own rounded ones, so the window's shadow is rounded too (it was square); pop-ups have their own rounded soft shadow.
- The traffic lights (close, minimize, zoom), the window edges and the minimize / maximize handling work whatever the old "translucent sidebar" setting says (with it off they did nothing).
- A window being moved can no longer hang off any edge of the screen, which made its picture flash squeezed for a frame.
- Resizing from an edge follows the pointer much more closely: a step takes about 4 ms instead of about 37 ms, because the window's graphics buffers are kept a little larger than the window and are not rebuilt for every step.
- Finder-style toolbar lined up with the window buttons, round single buttons, Windows' own smooth move and resize, fades instead of stretching.
- Windows drawing moved to DirectX 12 (wgpu) to make the see-through sidebar possible.
- Pop-ups are windows of their own at their final size, open while the app is in the tray, and have Copy Link and Copy Name.
- Window buttons can be macOS lights or Windows buttons. Filled buttons turn grey when the window is inactive.
- No zoom or stretch on maximize, restore and minimize. Dragging no longer shakes a window that hangs below the screen.
- Downloads: safer resume, retries that reset on progress, plain-request fallback, clearer errors, system proxy.
- Combined networks: each is health-checked, lost or stalled links are set aside and re-tested.

- New look: the toolbar is the title bar (Mac-style close / minimize / zoom buttons in the sidebar), large page titles, downloads in grouped "In Progress" and "Completed" cards with file-type tiles and status chips, a details panel on the right, one compact speed and network card, and centered dialogs and Settings. The smallest window is now 880 x 540.
- Redesign following Apple's Human Interface Guidelines: sheets spring up over a dimmed window, rows collapse in and out, the sidebar selection glides, switches stretch, segmented controls slide, and progress bars move smoothly with a soft light sweep.
- Every control has a keyboard focus ring and responds to Space and Enter; Ctrl+, opens Settings and Ctrl+F searches.
- Dialogs put Cancel on the left and the action on the right. Empty lists say what belongs there, and a bad link explains what to type.
- Higher text contrast, larger small print and larger click areas.
- "Reduce motion" (also follows the Windows animation setting) keeps fades and drops movement.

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
