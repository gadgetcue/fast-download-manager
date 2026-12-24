//! Window moving, sizing and the minimise / maximise animations, handled below the toolkit.
//!
//! Moving and sizing are Windows' own loops, so the window itself follows the pointer. Two things are added: a window is
//! not let down past the bottom of the screen (on some PCs a window hanging below it is squeezed into its on-screen part
//! for a few frames at a time while it moves, which looks like shaking), and each new size waits for the compositor, so
//! the edges do not run ahead of the picture.
//!
//! Animations: Windows' own scale a picture of the window, which stretches the text, so they are switched off (see
//! `round_corners`) and the whole window fades instead. Nothing is ever scaled.
//!
//! Maximise button: reported to Windows as such, so Windows 11 offers its snap layouts over it.
#![allow(unsafe_op_in_unsafe_fn)]
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, InvalidateRect, MonitorFromPoint, MonitorFromRect, ScreenToClient, MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// How faint the window goes while it changes size. Not near 0: Windows stops taking frames from a see-through window,
/// and drawing then stalls for most of a second.
const DIM: u8 = 110;
const WM_UNLAYER: u32 = WM_APP + 9;
const SUBCLASS: usize = 0x5AFD;
const WM_MOUSELEAVE_NC: u32 = 0x02A2; // WM_NCMOUSELEAVE

static MAX_HOVER: AtomicBool = AtomicBool::new(false);
static MAX_DOWN: AtomicBool = AtomicBool::new(false);
static MAX_RECT: parking_lot::Mutex<Option<[i32; 4]>> = parking_lot::Mutex::new(None);

/// Where the app's maximise button is, in client pixels (None: there is none).
pub fn set_max_button(r: Option<[i32; 4]>) {
    *MAX_RECT.lock() = r;
}

/// (pointer over it, held down): Windows gets the mouse there, not the toolkit.
pub fn max_button_state() -> (bool, bool) {
    (MAX_HOVER.load(Ordering::Relaxed), MAX_DOWN.load(Ordering::Relaxed))
}

thread_local! {
    /// inside Windows' move or size loop
    static IN_LOOP: Cell<bool> = const { Cell::new(false) };
    /// an animated minimise or maximise is under way
    static BUSY: Cell<bool> = const { Cell::new(false) };
    static WAS_MINIMISED: Cell<bool> = const { Cell::new(false) };
    static WAS_ZOOMED: Cell<bool> = const { Cell::new(false) };
    static LAST_STEP: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Ask for minimise, maximise or restore the way the system menu does, so it is animated.
fn system(hwnd: HWND, command: u32) {
    unsafe {
        PostMessageW(hwnd, WM_SYSCOMMAND, command as usize, 0);
    }
}

pub fn minimise(hwnd: isize) {
    system(hwnd as HWND, SC_MINIMIZE);
}

pub fn toggle_maximise(hwnd: isize) {
    let zoomed = unsafe { IsZoomed(hwnd as HWND) } != 0;
    system(hwnd as HWND, if zoomed { SC_RESTORE } else { SC_MAXIMIZE });
}

/// Frame timings during a move or resize, written when FDM_TRACE names a file.
fn trace(kind: &str, micros: u128) {
    static FILE: std::sync::OnceLock<Option<parking_lot::Mutex<std::fs::File>>> = std::sync::OnceLock::new();
    let file = FILE.get_or_init(|| std::env::var_os("FDM_TRACE").and_then(|p| std::fs::File::create(p).ok()).map(parking_lot::Mutex::new));
    if let Some(f) = file {
        use std::io::Write;
        let _ = writeln!(f.lock(), "{kind} {micros}");
    }
}

/// Writes how long its scope took (FDM_TRACE).
pub struct FrameTimer(&'static str, Instant);
impl FrameTimer {
    pub fn new(kind: &'static str) -> Self {
        Self(kind, Instant::now())
    }
}
impl Drop for FrameTimer {
    fn drop(&mut self) {
        trace(self.0, self.1.elapsed().as_micros());
    }
}






pub fn install(hwnd: HWND) {
    unsafe {
        SetWindowSubclass(hwnd, Some(proc), SUBCLASS, 0);
    }
}

unsafe fn point_of(lparam: LPARAM) -> POINT {
    POINT { x: (lparam & 0xFFFF) as u16 as i16 as i32, y: ((lparam >> 16) & 0xFFFF) as u16 as i16 as i32 }
}

/// Which edge or corner of the frameless window the pointer is on.
unsafe fn border(hwnd: HWND, lparam: LPARAM) -> Option<u32> {
    if IsZoomed(hwnd) != 0 {
        return None;
    }
    let p = point_of(lparam);
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    GetWindowRect(hwnd, &mut r);
    let dpi = GetDpiForWindow(hwnd).max(96) as i32;
    let (edge, corner) = (6 * dpi / 96, 14 * dpi / 96);
    let (left, right, top, bottom) = (p.x - r.left, r.right - 1 - p.x, p.y - r.top, r.bottom - 1 - p.y);
    let near_x = |d: i32| (left < d, right < d);
    let near_y = |d: i32| (top < d, bottom < d);
    let (l, rt) = near_x(edge);
    let (t, b) = near_y(edge);
    if !(l || rt || t || b) {
        return None;
    }
    let (lc, rc) = near_x(corner);
    let (tc, bc) = near_y(corner);
    Some(match () {
        _ if tc && lc => HTTOPLEFT,
        _ if tc && rc => HTTOPRIGHT,
        _ if bc && lc => HTBOTTOMLEFT,
        _ if bc && rc => HTBOTTOMRIGHT,
        _ if l => HTLEFT,
        _ if rt => HTRIGHT,
        _ if t => HTTOP,
        _ => HTBOTTOM,
    })
}

/// Stop a moving window at the edges of the work area, unless there is another screen on that side to go to.
///
/// A see-through window that hangs off the edge of the desktop is squeezed into its on-screen part for a few frames at a
/// time while it moves (the whole picture shrinks and snaps back, which shows as a flash), so it is never let out.
unsafe fn keep_on_screen(r: &mut RECT) {
    let mut p = POINT { x: 0, y: 0 };
    GetCursorPos(&mut p);
    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut mi);
    let (work, screen) = (mi.rcWork, mi.rcMonitor);
    let (width, height) = (r.right - r.left, r.bottom - r.top);
    let none = |rc: RECT| MonitorFromRect(&rc, MONITOR_DEFAULTTONULL).is_null();
    // below
    let below = RECT { left: r.left, top: screen.bottom + 1, right: r.right, bottom: screen.bottom + 2 };
    if r.bottom > work.bottom && height <= work.bottom - work.top && none(below) {
        r.top = work.bottom - height;
        r.bottom = work.bottom;
    }
    // above
    let above = RECT { left: r.left, top: screen.top - 2, right: r.right, bottom: screen.top - 1 };
    if r.top < work.top && height <= work.bottom - work.top && none(above) {
        r.top = work.top;
        r.bottom = work.top + height;
    }
    // to the right
    let right = RECT { left: screen.right + 1, top: r.top, right: screen.right + 2, bottom: r.bottom };
    if r.right > work.right && width <= work.right - work.left && none(right) {
        r.left = work.right - width;
        r.right = work.right;
    }
    // to the left
    let left = RECT { left: screen.left - 2, top: r.top, right: screen.left - 1, bottom: r.bottom };
    if r.left < work.left && width <= work.right - work.left && none(left) {
        r.left = work.left;
        r.right = work.left + width;
    }
}

/// Fade the whole window between two opacities.
unsafe fn fade(hwnd: HWND, from: u8, to: u8, millis: u32) {
    let start = Instant::now();
    loop {
        let t = (start.elapsed().as_secs_f32() * 1000.0 / millis as f32).min(1.0);
        let eased = 1.0 - (1.0 - t).powi(3);
        SetLayeredWindowAttributes(hwnd, 0, (from as f32 + (to as f32 - from as f32) * eased).round() as u8, LWA_ALPHA);
        if t >= 1.0 {
            break;
        }
        DwmFlush();
    }
}

unsafe fn layered(hwnd: HWND, on: bool) {
    let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    SetWindowLongW(hwnd, GWL_EXSTYLE, if on { ex | WS_EX_LAYERED } else { ex & !WS_EX_LAYERED } as i32);
}

/// Minimise, or come back from it, with a fade of the whole window. False: nothing to animate.
///
/// Maximise and restore are applied at once and the content fades in (see [`settling`]): a see-through window that
/// changes size stops drawing for about a second on this kind of window.
unsafe fn animate(hwnd: HWND, command: u32, wparam: WPARAM, lparam: LPARAM) -> bool {
    if BUSY.get() || crate::anim::reduced() || IsWindowVisible(hwnd) == 0 {
        return false;
    }
    let minimised = IsIconic(hwnd) != 0;
    match command {
        SC_MINIMIZE if !minimised => {}
        SC_RESTORE if minimised => {}
        _ => return false,
    }
    let started = Instant::now();
    BUSY.set(true);
    layered(hwnd, true);
    if minimised {
        SetLayeredWindowAttributes(hwnd, 0, DIM, LWA_ALPHA);
        DefSubclassProc(hwnd, WM_SYSCOMMAND, wparam, lparam);
        DwmFlush();
        fade(hwnd, DIM, 255, 160);
    } else {
        fade(hwnd, 255, 0, 140);
        DefSubclassProc(hwnd, WM_SYSCOMMAND, wparam, lparam);
    }
    // never left see-through: a minimised window is out of sight anyway
    SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
    layered(hwnd, false);
    BUSY.set(false);
    trace("animation", started.elapsed().as_micros());
    // the toolkit rewrites the window styles after a size change and may bring the flag back: clear it again later
    PostMessageW(hwnd, WM_UNLAYER, 0, 0);
    true
}

/// When the window last changed between maximised and not.
static ZOOMED_AT: parking_lot::Mutex<Option<Instant>> = parking_lot::Mutex::new(None);

/// How far the content has faded in after that (1: done).
pub fn settling() -> f32 {
    let t = ZOOMED_AT.lock().map_or(1.0, |at| at.elapsed().as_secs_f32() / 0.18);
    if crate::anim::reduced() {
        1.0
    } else {
        1.0 - (1.0 - t.min(1.0)).powi(3)
    }
}

unsafe fn over_max(hwnd: HWND, lparam: LPARAM) -> bool {
    let Some(r) = *MAX_RECT.lock() else { return false };
    let mut p = point_of(lparam);
    ScreenToClient(hwnd, &mut p);
    p.x >= r[0] && p.x < r[2] && p.y >= r[1] && p.y < r[3]
}

unsafe fn repaint(hwnd: HWND) {
    InvalidateRect(hwnd, std::ptr::null(), 0);
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, _data: usize) -> LRESULT {
    match msg {
        WM_NCHITTEST => {
            if let Some(hit) = border(hwnd, lparam) {
                return hit as LRESULT;
            }
            if over_max(hwnd, lparam) {
                return HTMAXBUTTON as LRESULT;
            }
        }
        WM_NCMOUSEMOVE => {
            let over = wparam == HTMAXBUTTON as usize;
            if MAX_HOVER.swap(over, Ordering::Relaxed) != over {
                repaint(hwnd);
            }
            if over {
                let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: hwnd, dwHoverTime: 0 };
                TrackMouseEvent(&mut t);
            }
        }
        WM_MOUSELEAVE_NC => {
            MAX_DOWN.store(false, Ordering::Relaxed);
            if MAX_HOVER.swap(false, Ordering::Relaxed) {
                repaint(hwnd);
            }
        }
        WM_NCLBUTTONDOWN if wparam == HTMAXBUTTON as usize => {
            MAX_DOWN.store(true, Ordering::Relaxed);
            repaint(hwnd);
            return 0;
        }
        WM_NCLBUTTONUP if wparam == HTMAXBUTTON as usize => {
            if MAX_DOWN.swap(false, Ordering::Relaxed) {
                system(hwnd, if IsZoomed(hwnd) != 0 { SC_RESTORE } else { SC_MAXIMIZE });
            }
            return 0;
        }
        WM_UNLAYER => {
            layered(hwnd, false);
            return 0;
        }
        WM_SYSCOMMAND => {
            if animate(hwnd, (wparam & 0xFFF0) as u32, wparam, lparam) {
                return 0;
            }
        }
        WM_ENTERSIZEMOVE => {
            IN_LOOP.set(true);
            LAST_STEP.set(None);
        }
        WM_EXITSIZEMOVE => IN_LOOP.set(false),
        WM_MOVING => {
            if let Some(last) = LAST_STEP.replace(Some(Instant::now())) {
                trace("move-interval", last.elapsed().as_micros());
            }
            keep_on_screen(&mut *(lparam as *mut RECT));
            DefSubclassProc(hwnd, msg, wparam, lparam);
            return 1;
        }
        WM_SIZE => {
            if WAS_ZOOMED.replace(wparam == SIZE_MAXIMIZED as usize) != (wparam == SIZE_MAXIMIZED as usize) && wparam != SIZE_MINIMIZED as usize {
                *ZOOMED_AT.lock() = Some(Instant::now());
            }
            let restored = WAS_MINIMISED.replace(wparam == SIZE_MINIMIZED as usize) && wparam != SIZE_MINIMIZED as usize;
            let start = Instant::now();
            let result = DefSubclassProc(hwnd, msg, wparam, lparam);
            trace("size-def", start.elapsed().as_micros());
            let t1 = Instant::now();
            crate::backdrop::blacken(hwnd);
            trace("size-black", t1.elapsed().as_micros());
            if IN_LOOP.get() {
                // The toolkit has just drawn at this size (about 3 ms: the swap chain buffers are kept a little larger than
                // the window, see wgpu-hal's dx12 configure). Not waiting for the screen here keeps each step short, so
                // the window follows the pointer closely and the picture is never far from the frame.
                trace("size-frame", start.elapsed().as_micros());
            } else if restored && !BUSY.get() && !crate::anim::reduced() {
                // brought back without the system menu (by a dock, or the app itself)
                BUSY.set(true);
                layered(hwnd, true);
                fade(hwnd, DIM, 255, 160);
                layered(hwnd, false);
                BUSY.set(false);
            }
            return result;
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}
