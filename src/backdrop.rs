//! Real blur behind the sidebar, and the window's own 16 px corners.
//!
//! The window is see-through (drawn with wgpu through DirectComposition); under it sits a Windows.UI.Composition
//! visual filled with the "host backdrop", which is a live, blurred picture of whatever is behind the window, other
//! programs included. It covers only the sidebar. Everything else is painted opaque by the app.
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::{CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions};
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{CompositionRoundedRectangleGeometry, Compositor, ContainerVisual, SpriteVisual, Visual};
use windows::core::{Interface, Result};
use windows_numerics::Vector2;
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{BLACK_BRUSH, FillRect, GetDC, GetStockObject, ReleaseDC};
use windows_sys::Win32::Foundation::{HWND as SysHwnd, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, WM_ERASEBKGND, WM_NCACTIVATE, WM_NCDESTROY, WM_PAINT, WM_SIZE};

/// Keeps the surface under the app's picture black, however often Windows repaints it.
unsafe extern "system" fn keep_black(hwnd: SysHwnd, msg: u32, wparam: WPARAM, lparam: LPARAM, id: usize, _: usize) -> LRESULT {
    unsafe {
        if msg == WM_ERASEBKGND {
            blacken(hwnd);
            return 1;
        }
        if msg == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, Some(keep_black), id);
        }
        let result = DefSubclassProc(hwnd, msg, wparam, lparam);
        if msg == WM_PAINT || msg == WM_SIZE {
            blacken(hwnd);
        }
        // Windows puts its square 1 px outline back whenever the window's state changes
        if msg == WM_PAINT || msg == WM_SIZE || msg == WM_NCACTIVATE {
            no_border(hwnd);
        }
        result
    }
}

fn no_border(hwnd: SysHwnd) {
    let none: u32 = 0xFFFF_FFFE;
    let hr = unsafe { DwmSetWindowAttribute(hwnd, 34, &none as *const u32 as _, 4) };
    if std::env::var_os("FDM_TRACE").is_some() {
        eprintln!("border {hr:#x}");
    }
}

/// Set up a see-through window. With `native_corners` Windows rounds the window, and its shadow (which would otherwise
/// be a square), with its own 8 px corners; without, the window draws its own corners and has no system shadow.
pub fn prepare(hwnd: *mut core::ffi::c_void, native_corners: bool) {
    let set = |attribute: u32, value: u32| unsafe {
        DwmSetWindowAttribute(hwnd as _, attribute, &value as *const u32 as _, 4);
    };
    set(33, if native_corners { 2 } else { 1 }); // corner preference: round (8 px) or not at all
    no_border(hwnd as _);
    set(3, 1); // no system zoom animations
    set(17, 1); // allow the host backdrop brush
    unsafe { SetWindowSubclass(hwnd as _, Some(keep_black), 2, 0) };
    blacken(hwnd);
}

/// The surface Windows keeps under the app's own picture starts white; black is see-through.
pub fn blacken(hwnd: *mut core::ffi::c_void) {
    unsafe {
        let dc = GetDC(hwnd as _);
        let mut rc = std::mem::zeroed();
        GetClientRect(hwnd as _, &mut rc);
        FillRect(dc, &rc, GetStockObject(BLACK_BRUSH) as _);
        ReleaseDC(hwnd as _, dc);
    }
}

pub struct Backdrop {
    _queue: Option<windows::System::DispatcherQueueController>,
    _compositor: Compositor,
    _target: DesktopWindowTarget,
    visual: SpriteVisual,
    clip: CompositionRoundedRectangleGeometry,
    laid: std::cell::Cell<(f32, f32, f32)>,
    card: std::cell::Cell<[f32; 5]>,
    under: windows::UI::Composition::CompositionColorBrush,
    under_colour: std::cell::Cell<[u8; 3]>,
}

impl Backdrop {
    pub fn new(hwnd: *mut core::ffi::c_void) -> Result<Self> {
        unsafe {
            let queue = CreateDispatcherQueueController(DispatcherQueueOptions {
                dwSize: size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_NONE,
            })?;
            let compositor = Compositor::new()?;
            let interop: ICompositorDesktopInterop = compositor.cast()?;
            // false: under the window's own picture
            let target = interop.CreateDesktopWindowTarget(HWND(hwnd), false)?;
            let visual = compositor.CreateSpriteVisual()?;
            visual.SetBrush(&compositor.CreateHostBackdropBrush()?)?;
            let clip = compositor.CreateRoundedRectangleGeometry()?;
            visual.SetClip(&compositor.CreateGeometricClipWithGeometry(&clip)?)?;
            // A plain fill in the app's background colour under everything: whenever Windows shows the window a
            // moment before the app's picture has caught up (while it is dragged or resized), the gap is this
            // colour, not a see-through or frosted strip.
            let under = compositor.CreateColorBrush()?;
            let fill = compositor.CreateSpriteVisual()?;
            fill.SetBrush(&under)?;
            fill.SetSize(Vector2 { X: 16384.0, Y: 16384.0 })?;
            let root = compositor.CreateContainerVisual()?;
            let kids = root.Children()?;
            kids.InsertAtBottom(&fill)?;
            kids.InsertAtTop(&visual)?;
            target.SetRoot(&root)?;
            Ok(Self { _queue: Some(queue), _compositor: compositor, _target: target, visual, clip, laid: Default::default(), card: Default::default(), under, under_colour: std::cell::Cell::new([0, 0, 0]) })
        }
    }

    /// Glass for a pop-up window: no fill underneath (the window is see-through around its card), and the card's
    /// rectangle is set with `layout_card`. The thread normally already has a dispatcher queue (the main window's).
    pub fn new_glass(hwnd: *mut core::ffi::c_void) -> Result<Self> {
        unsafe {
            let queue = CreateDispatcherQueueController(DispatcherQueueOptions {
                dwSize: size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_NONE,
            })
            .ok();
            let compositor = Compositor::new()?;
            let interop: ICompositorDesktopInterop = compositor.cast()?;
            let target = interop.CreateDesktopWindowTarget(HWND(hwnd), false)?;
            let visual = compositor.CreateSpriteVisual()?;
            visual.SetBrush(&compositor.CreateHostBackdropBrush()?)?;
            let clip = compositor.CreateRoundedRectangleGeometry()?;
            visual.SetClip(&compositor.CreateGeometricClipWithGeometry(&clip)?)?;
            let under = compositor.CreateColorBrush()?;
            let root = compositor.CreateContainerVisual()?;
            root.Children()?.InsertAtTop(&visual)?;
            target.SetRoot(&root)?;
            Ok(Self { _queue: queue, _compositor: compositor, _target: target, visual, clip, laid: Default::default(), card: Default::default(), under, under_colour: std::cell::Cell::new([0, 0, 0]) })
        }
    }

    /// Cover a card at (x, y) of this size (physical pixels), all four corners rounded.
    pub fn layout_card(&self, x: f32, y: f32, width: f32, height: f32, radius: f32) {
        if self.card.replace([x, y, width, height, radius]) == [x, y, width, height, radius] {
            return;
        }
        let _ = self.visual.SetOffset(windows_numerics::Vector3 { X: x, Y: y, Z: 0.0 });
        let _ = self.visual.SetSize(Vector2 { X: width, Y: height });
        let _ = self.clip.SetSize(Vector2 { X: width, Y: height });
        let _ = self.clip.SetCornerRadius(Vector2 { X: radius, Y: radius });
    }
    /// The colour of the plain fill under everything (the app's background).
    pub fn set_under(&self, rgb: [u8; 3]) {
        if self.under_colour.replace(rgb) != rgb {
            let _ = self.under.SetColor(windows::UI::Color { A: 255, R: rgb[0], G: rgb[1], B: rgb[2] });
        }
    }

    /// Cover a sidebar of this size (physical pixels), its left corners rounded.
    pub fn layout(&self, width: f32, height: f32, radius: f32) {
        if self.laid.replace((width, height, radius)) == (width, height, radius) {
            return;
        }
        let _ = self.visual.SetSize(Vector2 { X: width, Y: height });
        // wider than the visual, so only the left corners are round
        let _ = self.clip.SetSize(Vector2 { X: width + radius, Y: height });
        let _ = self.clip.SetCornerRadius(Vector2 { X: radius, Y: radius });
    }
}
