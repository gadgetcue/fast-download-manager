//! The two small windows: "Download" (rename, quality, where to save) and "Download Complete".
//!
//! Each is a window of its own, created at its final size, so nothing is ever resized or stretched and the main window
//! stays where it is (usually in the tray). They are "deferred" windows: only those can be opened while the main window
//! is hidden, so what they show lives in [`Popups`], shared with the app. Contents arrive with a short fade and scale, and fade away.

use super::*;

/// How long a pop-up takes to fade away.
const POP_OUT: f64 = 0.16;
const W: f32 = 460.0;
/// See-through space around the card, for its own rounded shadow (Windows would draw a square one).
const EDGE: f32 = if cfg!(windows) { 48.0 } else { 0.0 };

fn card_rect(ctx: &egui::Context) -> Rect {
    ctx.content_rect().shrink(EDGE)
}

/// What the pop-up windows show.
pub(super) struct Popups {
    pub quick: Option<QuickPopup>,
    pub done: Option<DonePopup>,
    popup: PopupState,
    engine: Engine,
    #[cfg(feature = "shots")]
    shot: crate::shots::Shot,
}

impl Popups {
    pub fn new(engine: Engine) -> Self {
        Self {
            quick: None,
            done: None,
            popup: Default::default(),
            engine,
            #[cfg(feature = "shots")]
            shot: Default::default(),
        }
    }

    /// One frame of the open pop-up window. Returns the folder to start from when "Choose…" was clicked.
    fn draw(&mut self, ui: &mut Ui) -> Option<String> {
        let ctx = ui.ctx().clone();
        #[cfg(feature = "shots")]
        self.shot.tick(&ctx);
        if self.popup.shown.is_none() {
            self.popup.shown = Some(ctx.input(|i| i.time));
            round_popups();
            // "Download Complete" and "Download Failed" appear by themselves, so they never take the focus.
            if self.quick.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
            ctx.request_repaint();
        }
        // this window's own focus decides whether its blue is shown; the main window sets it again in its pass
        // the finished and failed windows never take the focus, yet their default button stays blue
        FOCUSED.store(self.quick.is_none() || ctx.input(|i| i.focused), AtOrd::Relaxed);
        let pal = Pal::new(ui.visuals().dark_mode, false);
        let close = ctx.input(|i| i.viewport().close_requested());
        if self.quick.is_some() {
            self.quick_ui(&ctx, ui, &pal, close)
        } else {
            if self.done.is_some() {
                self.done_ui(&ctx, ui, &pal, close);
            }
            None
        }
    }
}

#[derive(Default)]
pub(super) struct PopupState {
    open: Option<egui::ViewportId>,
    shown: Option<f64>,
    out: Option<f64>,
}

/// Only the contents move; the window itself never changes size.
fn popup_motion(ui: &mut Ui, shown: Option<f64>, out: Option<f64>) {
    let now = ui.input(|i| i.time);
    let t = shown.map_or(0.0, |s| SHEET.at(((now - s) / 0.34) as f32));
    let o = out.map_or(0.0, |s| STANDARD.at(((now - s) / POP_OUT) as f32));
    ui.multiply_opacity((t * (1.0 - o)).clamp(0.0, 1.0));
    // No scaling. A layer's scale is shared by every window of the app, and this layer has the same name in all of
    // them: a pop-up that closed part-way left the main window drawn smaller, with a see-through strip around it. The
    // blur under the card cannot be scaled either, so a scaled card showed bare glass at its edges.
    ui.ctx().set_transform_layer(ui.layer_id(), egui::emath::TSTransform::IDENTITY);
    if t < 1.0 || out.is_some() {
        ui.ctx().request_repaint();
    }
}

/// The pop-up's title strip: a close button (a red light or a Windows cross, as chosen in Settings), which also moves
/// the window.
fn title_strip(ui: &mut Ui, pal: &Pal, windows_buttons: bool) -> bool {
    let screen = card_rect(ui.ctx());
    drag_area(ui, Rect::from_min_size(screen.min, vec2(screen.width(), 36.0)), "fdm-popup-drag");
    let centre = if windows_buttons { pos2(screen.right() - 23.0, screen.top() + 16.0) } else { screen.min + vec2(19.0, 19.0) };
    let size = if windows_buttons { vec2(46.0, 32.0) } else { vec2(28.0, 28.0) };
    let rect = Rect::from_center_size(centre, size);
    let r = ui.interact(rect, egui::Id::unique("fdm-popup-close"), Sense::click());
    // drawn above the content's clip rectangle
    let p = ui.ctx().layer_painter(ui.layer_id());
    let cross = |c: Pos2, k: f32, w: f32, col: Color32| {
        rline(&p, &[c + vec2(-k, -k), c + vec2(k, k)], w, col);
        rline(&p, &[c + vec2(-k, k), c + vec2(k, -k)], w, col);
    };
    if windows_buttons {
        if r.hovered() {
            p.rect_filled(rect, 0.0, Color32::from_rgb(196, 43, 28));
        }
        cross(centre, 5.0, 1.0, if r.hovered() { Color32::WHITE } else { pal.label });
    } else {
        let fill = if r.is_pointer_button_down_on() { Color32::from_rgb(191, 76, 70) } else { Color32::from_rgb(255, 95, 87) };
        p.circle(centre, 5.75, fill, Stroke::new(0.5, Color32::from_rgb(224, 68, 62)));
        if r.hovered() {
            cross(centre, 2.5, 1.3, Color32::from_black_alpha(140));
        }
    }
    label_button(ui, &r, "Close");
    r.on_hover_text("Close (Esc)").clicked()
}

/// A file icon tile: the category colour, its symbol and the extension.
fn type_tile(p: &egui::Painter, r: Rect, cat: Category, name: &str) {
    let k = r.width() / 48.0;
    p.rect_filled(r, 12.0 * k, cat_color(cat));
    paint_icon(p, pos2(r.center().x, r.top() + 18.0 * k), 20.0 * k, cat_icon(cat), Color32::WHITE);
    let ext: String = name.rsplit_once('.').map(|(_, e)| e.to_uppercase()).unwrap_or_else(|| "FILE".into()).chars().take(4).collect();
    p.text(pos2(r.center().x, r.bottom() - 10.0 * k), Align2::CENTER_CENTER, ext, bold(9.5 * k), Color32::WHITE);
}

/// A rounded inset group of rows.
fn inset<R>(ui: &mut Ui, pal: &Pal, add: impl FnOnce(&mut Ui) -> R) -> R {
    let width = ui.available_width();
    egui::Frame::new()
        .fill(pal.well)
        .stroke(Stroke::new(1.0, if pal.dark { alpha(Color32::WHITE, 0.07) } else { alpha(Color32::BLACK, 0.06) }))
        .corner_radius(CornerRadius::same(radius::CARD))
        .inner_margin(Margin::symmetric(12, 4))
        .show(ui, |ui| {
            ui.set_width(width - 26.0);
            add(ui)
        })
        .inner
}

/// One choice in the quality list: a check mark on the chosen one, Finder-blue under the pointer's selection.
fn choice_row(ui: &mut Ui, pal: &Pal, text: &str, detail: &str, on: bool) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    let p = ui.painter();
    let (fg, sub) = if on {
        p.rect_filled(rect, 16.0, pal.accent_fill);
        (Color32::WHITE, Color32::from_white_alpha(210))
    } else {
        if r.hovered() {
            p.rect_filled(rect, 16.0, alpha(pal.label, 0.07));
        }
        (pal.label, pal.secondary)
    };
    if on {
        paint_icon(p, pos2(rect.left() + 13.0, rect.center().y), 13.0, Ico::Check, fg);
    }
    p.text(pos2(rect.left() + 26.0, rect.center().y), Align2::LEFT_CENTER, text, regular(text::BODY), fg);
    p.text(pos2(rect.right() - 8.0, rect.center().y), Align2::RIGHT_CENTER, detail, regular(text::FOOTNOTE), sub);
    focus_ring(ui, &r, rect, 6.0, pal.accent);
    let label = format!("{text} {detail}");
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, &label));
    r.clicked()
}

/// The window's corners are rounded by Windows, as for the main window.
#[cfg(windows)]
fn round_popups() {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::EnumThreadWindows;
    unsafe extern "system" fn each(hwnd: HWND, _: LPARAM) -> i32 {
        // no Windows corners, border or zoom: the pop-up draws 16 px corners on a see-through window and fades
        // only the pop-up windows: not the main window, and not a system dialog
        let mut class = [0u16; 32];
        let n = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetClassNameW(hwnd, class.as_mut_ptr(), 32) };
        if hwnd as isize != MAIN_WINDOW.load(AtOrd::Relaxed) && String::from_utf16_lossy(&class[..n.max(0) as usize]) == "Window Class" {
            crate::backdrop::prepare(hwnd, false);
            glass_for(hwnd);
            // Windows leaves the window's top row as a plain white line (the picture starts one row lower), so the
            // window is cut one row shorter at the top.
            unsafe {
                use windows_sys::Win32::Graphics::Gdi::{CreateRectRgn, DeleteObject, GetWindowRgn, SetWindowRgn};
                let probe = CreateRectRgn(0, 0, 0, 0);
                let has_region = GetWindowRgn(hwnd, probe) != 0;
                DeleteObject(probe);
                if !has_region {
                    let mut r = std::mem::zeroed();
                    windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut r);
                    if r.right > 0 && r.bottom > 1 {
                        SetWindowRgn(hwnd, CreateRectRgn(0, 1, r.right, r.bottom), 1);
                    }
                }
            }
            // no square system shadow: a bare pop-up window has none
            use windows_sys::Win32::UI::WindowsAndMessaging as wm;
            unsafe {
                let style = wm::GetWindowLongW(hwnd, wm::GWL_STYLE) as u32;
                let bare = (style & !(wm::WS_CAPTION | wm::WS_THICKFRAME)) | wm::WS_POPUP;
                wm::SetWindowLongW(hwnd, wm::GWL_STYLE, bare as i32);
                wm::SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, 0, 0, wm::SWP_NOMOVE | wm::SWP_NOSIZE | wm::SWP_NOZORDER | wm::SWP_NOACTIVATE | wm::SWP_FRAMECHANGED);
            }
        }
        1
    }
    unsafe {
        EnumThreadWindows(windows_sys::Win32::System::Threading::GetCurrentThreadId(), Some(each), 0);
    }
}

#[cfg(not(windows))]
fn round_popups() {}

#[cfg(windows)]
thread_local! {
    /// The live blur under the open pop-up window (one at a time).
    static GLASS: std::cell::RefCell<Option<(isize, crate::backdrop::Backdrop)>> = const { std::cell::RefCell::new(None) };
}

/// Puts the blurred glass under a pop-up's card, as the sidebar has.
#[cfg(windows)]
fn glass_for(hwnd: windows_sys::Win32::Foundation::HWND) {
    use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;
    GLASS.with(|g| {
        let mut g = g.borrow_mut();
        if g.as_ref().is_some_and(|(h, _)| *h == hwnd as isize) {
            return;
        }
        *g = None;
        if !blur_allowed() {
            return;
        }
        let Ok(b) = crate::backdrop::Backdrop::new_glass(hwnd as _) else { return };
        let mut r = unsafe { std::mem::zeroed() };
        unsafe { GetClientRect(hwnd, &mut r) };
        let k = unsafe { GetDpiForWindow(hwnd) }.max(96) as f32 / 96.0;
        let e = EDGE * k;
        b.layout_card(e, e, r.right as f32 - 2.0 * e, r.bottom as f32 - 2.0 * e, radius::SHEET as f32 * k);
        *g = Some((hwnd as isize, b));
    });
}

/// Keeps the blur exactly under the card as it is drawn: in the interface's own pixels, which include the text size
/// from Settings (the screen's scale alone left a strip of bare glass around the card at any other text size).
#[cfg(windows)]
fn glass_follow(ctx: &egui::Context) {
    let ppp = ctx.pixels_per_point();
    let r = card_rect(ctx);
    GLASS.with(|g| {
        if let Some((_, b)) = g.borrow().as_ref() {
            let (x0, y0) = ((r.left() * ppp).round(), (r.top() * ppp).round());
            let (x1, y1) = ((r.right() * ppp).round(), (r.bottom() * ppp).round());
            b.layout_card(x0, y0, x1 - x0, y1 - y0, radius::SHEET as f32 * ppp);
        }
    });
}

#[cfg(not(windows))]
fn glass_follow(_: &egui::Context) {}

#[cfg(windows)]
fn glass_on() -> bool {
    GLASS.with(|g| g.borrow().is_some())
}

#[cfg(not(windows))]
fn glass_on() -> bool {
    false
}
/// How high a surface floats: the blur (Gaussian sigma), how far the light pushes the shadow down, its darkness in
/// dark and light mode, and how far out it is drawn, all in points.
pub(super) struct Elevation {
    sigma: f32,
    drop: f32,
    dark: f32,
    light: f32,
    reach: f32,
}

/// A macOS window: a wide, soft shadow that falls mostly below.
pub(super) const WINDOW: Elevation = Elevation { sigma: 16.0, drop: 12.0, dark: 0.46, light: 0.26, reach: EDGE_REACH };
/// Menus sit lower: a tighter shadow.
pub(super) const MENU: Elevation = Elevation { sigma: 9.0, drop: 6.0, dark: 0.36, light: 0.20, reach: 30.0 };
const EDGE_REACH: f32 = 48.0;

/// The window's shadow, drawn only outside the card: the card is see-through glass, so anything painted under it
/// would muddy it. As on macOS it is two soft shadows (a wide ambient one and a tight contact one), both pushed
/// downwards, plus a hairline round the edge. One smooth mesh, so there are no rings or seams.
pub(super) fn card_shadow(p: &egui::Painter, r: Rect, corner: f32, dark: bool, e: &Elevation) {
    const ARC: usize = 20;
    const STEPS: usize = 18;
    // coverage of a Gaussian-blurred rounded rectangle, `d` outside its edge
    let blurred = |p: Pos2, drop: f32, sigma: f32| {
        let c = r.center() + vec2(0.0, drop);
        let half = r.size() / 2.0 - egui::Vec2::splat(corner);
        let q = vec2((p.x - c.x).abs() - half.x, (p.y - c.y).abs() - half.y);
        let d = vec2(q.x.max(0.0), q.y.max(0.0)).length() + q.x.max(q.y).min(0.0) - corner;
        let x = d / (sigma * std::f32::consts::SQRT_2);
        // erfc(x) / 2, to within what 8-bit alpha can show
        let t = 1.0 / (1.0 + 0.47047 * x.abs());
        let tail = 0.5 * t * (0.348_024_2 + t * (-0.095_879_8 + t * 0.747_855_6)) * (-x * x).exp();
        if x >= 0.0 { tail } else { 1.0 - tail }
    };
    let (ambient, contact) = if dark { (e.dark, 0.30) } else { (e.light, 0.12) };
    let mut mesh = egui::Mesh::default();
    for step in 0..=STEPS {
        // closer rings near the edge, where the shadow changes fastest
        let d = e.reach * (step as f32 / STEPS as f32).powf(1.6);
        let fade = 1.0 - ((d / e.reach - 0.7) / 0.3).clamp(0.0, 1.0);
        let rad = corner + d;
        let ring = r.expand(d);
        let corners = [
            (pos2(ring.right() - rad, ring.bottom() - rad), 0.0),
            (pos2(ring.left() + rad, ring.bottom() - rad), 1.0),
            (pos2(ring.left() + rad, ring.top() + rad), 2.0),
            (pos2(ring.right() - rad, ring.top() + rad), 3.0),
        ];
        for (c, quarter) in corners {
            for i in 0..=ARC {
                let a = (quarter + i as f32 / ARC as f32) * std::f32::consts::FRAC_PI_2;
                let v = c + vec2(a.cos(), a.sin()) * rad;
                let wide = ambient * blurred(v, e.drop, e.sigma);
                let near = contact * blurred(v, 1.5, 2.5);
                let alpha = (1.0 - (1.0 - wide) * (1.0 - near)) * fade;
                mesh.colored_vertex(v, Color32::from_black_alpha((alpha * 255.0).round() as u8));
            }
        }
    }
    let n = (4 * (ARC + 1)) as u32;
    for level in 0..STEPS as u32 {
        for i in 0..n {
            let (a, b) = (level * n + i, level * n + (i + 1) % n);
            mesh.add_triangle(a, b, a + n);
            mesh.add_triangle(b, b + n, a + n);
        }
    }
    p.add(egui::Shape::mesh(mesh));
    // the hairline that separates a window from what is behind it
    let line = Color32::from_black_alpha(if dark { 150 } else { 40 });
    p.rect_stroke(r, CornerRadius::same(corner as u8), Stroke::new(0.8, line), egui::StrokeKind::Outside);
}

/// The light catching the top and sides of a window's edge, inside the card.
pub(super) fn card_highlight(p: &egui::Painter, r: Rect, corner: f32, dark: bool) {
    let col = Color32::from_white_alpha(if dark { 30 } else { 120 });
    p.rect_stroke(r, CornerRadius::same(corner as u8), Stroke::new(0.8, col), egui::StrokeKind::Inside);
}
/// The pop-up's background: the whole window as one card with 16 px corners.
fn card(ui: &Ui, pal: &Pal) {
    let corner = if cfg!(windows) { radius::SHEET } else { 0 };
    let r = card_rect(ui.ctx());
    glass_follow(ui.ctx());
    if EDGE > 0.0 {
        card_shadow(ui.painter(), r, corner as f32, pal.dark, &WINDOW);
    }
    // over the live blur the card is a tint; without it, solid
    let fill = if glass_on() {
        if pal.dark { Color32::from_rgba_unmultiplied(30, 30, 34, 208) } else { Color32::from_rgba_unmultiplied(246, 246, 248, 234) }
    } else {
        pal.bg
    };
    ui.painter().rect_filled(r, CornerRadius::same(corner), fill);
    if EDGE > 0.0 {
        card_highlight(ui.painter(), r, corner as f32, pal.dark);
    }
}

impl FdmApp {
    /// Shows whichever pop-up is wanted, in its own window.
    pub(super) fn popup_window(&mut self, ctx: &egui::Context, pal: &Pal) {
        // The final size is decided here, before anything is shown.
        let (id, size, title, take_focus) = {
            let mut pop = self.pop.lock();
            let wanted = match (&pop.quick, &pop.done) {
                (Some(q), _) => (
                    egui::ViewportId::from_hash_of(("fdm-quick", &q.req.url)),
                    vec2(W, if q.is_media { 560.0 } else { 268.0 }),
                    "Download",
                    true,
                ),
                (None, Some(d)) => (egui::ViewportId::from_hash_of("fdm-done"), vec2(360.0, if d.error.is_some() { 392.0 } else { 432.0 }), if d.error.is_some() { "Download Failed" } else { "Download Complete" }, false),
                (None, None) => {
                    pop.popup.open = None;
                    return;
                }
            };
            if pop.popup.open != Some(wanted.0) {
                pop.popup = PopupState { open: Some(wanted.0), ..Default::default() };
            }
            wanted
        };
        let mut builder = egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size(size + egui::Vec2::splat(2.0 * EDGE))
            .with_resizable(false)
            .with_active(take_focus)
            .with_maximize_button(false)
            .with_decorations(!cfg!(windows))
            .with_transparent(cfg!(windows))
            .with_window_level(egui::WindowLevel::AlwaysOnTop)
            .with_icon(crate::logo::icon_data(64, pal.dark));
        if let Some(m) = ctx.input(|i| i.viewport().monitor_size) {
            builder = builder.with_position(pos2(((m.x - size.x) / 2.0 - EDGE).max(0.0), ((m.y - size.y) / 2.0 - EDGE).max(0.0)));
        }
        let shared = self.pop.clone();
        ctx.show_viewport_deferred(id, builder, move |ui, _| {
            let ctx = ui.ctx().clone();
            let (choose, open) = {
                let mut pop = shared.lock();
                let choose = pop.draw(ui);
                (choose, pop.quick.is_some() || pop.done.is_some())
            };
            // The folder dialog runs without the lock: it keeps Windows messages flowing.
            if let Some(start) = choose {
                if let Some(p) = rfd::FileDialog::new().set_directory(&start).pick_folder() {
                    if let Some(q) = shared.lock().quick.as_mut() {
                        q.dir = p.to_string_lossy().to_string();
                    }
                }
                ctx.request_repaint();
            }
            if !open {
                // the main window's next pass takes this window away
                ctx.request_repaint_of(egui::ViewportId::ROOT);
            }
        });
    }
}

impl Popups {
    /// Laid out like a macOS alert: a big icon with a countdown ring, centred text and stacked buttons.
    /// Closes by itself after 10 seconds.
    fn done_ui(&mut self, ctx: &egui::Context, ui: &mut Ui, pal: &Pal, close_asked: bool) {
        if self.popup.out.is_some_and(|t| ctx.input(|i| i.time) - t >= POP_OUT) || close_asked {
            self.done = None;
            self.popup.out = None;
            ctx.request_repaint();
            return;
        }
        let (shown, out) = (self.popup.shown, self.popup.out);
        let windows_buttons = self.engine.inner.state.lock().settings.window_buttons == 1;
        let Some(dp) = self.done.as_mut() else { return };
        const SECS: f32 = 10.0;
        // Pointing at it holds it open; the countdown starts again when the pointer leaves.
        if ctx.input(|i| i.pointer.hover_pos()).is_some_and(|p| card_rect(ctx).contains(p)) {
            dp.started = Instant::now();
        }
        // A failure stays until it is dealt with.
        let failed = dp.error.is_some();
        let left = if failed { SECS } else { (SECS - dp.started.elapsed().as_secs_f32()).max(0.0) };
        let mut close = left <= 0.0 || ctx.input(|i| i.key_pressed(Key::Escape));
        // Enter counts only once the user has clicked into this window.
        dp.clicked |= ctx.input(|i| i.pointer.any_pressed());
        let mut do_open = !failed && dp.clicked && ctx.input(|i| i.key_pressed(Key::Enter));
        let mut do_retry = false;
        let mut do_show = false;
        let mut do_reveal = false;
        let mut do_share = false;
        let mut do_delete = false;
        card(ui, pal);
        egui::CentralPanel::default().frame(egui::Frame::new().outer_margin(EDGE).inner_margin(Margin { left: 24, right: 24, top: 32, bottom: 16 })).show(ui, |ui| {
            popup_motion(ui, shown, out);
            if title_strip(ui, pal, windows_buttons) {
                close = true;
            }
            // icon tile with the countdown ring around it
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 88.0), Sense::hover());
            let c = r.center();
            type_tile(ui.painter(), Rect::from_center_size(c, vec2(56.0, 56.0)), Category::from_file_name(&dp.name), &dp.name);
            let rad = 41.0;
            ui.painter().circle_stroke(c, rad, Stroke::new(3.0, pal.fill));
            let frac = left / SECS;
            if !failed && frac > 0.0 {
                let n = 64usize;
                let steps = ((n as f32) * frac).ceil() as usize;
                let pts: Vec<Pos2> = (0..=steps)
                    .map(|i| {
                        let t = (i as f32 / n as f32).min(frac);
                        let ang = -std::f32::consts::FRAC_PI_2 + t * std::f32::consts::TAU;
                        c + vec2(ang.cos(), ang.sin()) * rad
                    })
                    .collect();
                ui.painter().add(egui::Shape::line(pts, Stroke::new(3.0, pal.accent)));
            }
            ui.add_space(8.0);
            ui.vertical_centered(|ui| {
                let title = if failed { "Download Failed" } else { "Download Complete" };
                ui.label(egui::RichText::new(title).font(bold(text::HEADLINE)).color(pal.label));
                ui.add(egui::Label::new(egui::RichText::new(&dp.name).font(regular(text::BODY)).color(pal.secondary)).truncate());
                if dp.size > 0 {
                    ui.label(egui::RichText::new(fmt_bytes(dp.size)).font(regular(text::FOOTNOTE)).color(pal.secondary));
                }
            });
            ui.add_space(16.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            if let Some(e) = &dp.error {
                egui::ScrollArea::vertical().max_height(56.0).show(ui, |ui| {
                    ui.vertical_centered(|ui| ui.label(egui::RichText::new(e).font(regular(text::BODY)).color(pal.red_text)));
                });
                if mac_button(ui, pal, "Retry", MacBtn::Primary).clicked() {
                    do_retry = true;
                }
                if mac_button(ui, pal, "Show Fast Download Manager", MacBtn::Plain).clicked() {
                    do_show = true;
                }
                if mac_button(ui, pal, "Close", MacBtn::Plain).clicked() {
                    close = true;
                }
                return;
            }
            if mac_button(ui, pal, "Open", MacBtn::Primary).clicked() {
                do_open = true;
            }
            if mac_button(ui, pal, "Show in Folder", MacBtn::Plain).clicked() {
                do_reveal = true;
            }
            if mac_button(ui, pal, "Share…", MacBtn::Plain).clicked() {
                do_share = true;
            }
            let del = mac_button(ui, pal, if dp.confirm_delete { "Click Again to Delete" } else { "Move to Recycle Bin" }, if dp.confirm_delete { MacBtn::DangerOn } else { MacBtn::Danger });
            if del.clicked() {
                if dp.confirm_delete {
                    do_delete = true;
                } else {
                    // Ask once more, and give the user a fresh 10 seconds to decide.
                    dp.confirm_delete = true;
                    dp.started = Instant::now();
                }
            }
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new(format!("Closing in {} s", left.ceil() as u32)).font(regular(text::FOOTNOTE)).color(pal.secondary));
            });
        });
        let path = dp.path.clone();
        let id = dp.id;
        if out.is_some() {
            return;
        }
        if do_retry {
            self.engine.start(id);
            close = true;
        }
        if do_show {
            self.engine.inner.state.lock().focus_request = true;
            ctx.request_repaint_of(egui::ViewportId::ROOT);
            close = true;
        }
        if do_open {
            open_path(&path);
            close = true;
        }
        if do_reveal {
            reveal_path(&path);
            close = true;
        }
        if do_share {
            share_path(&path);
            close = true;
        }
        if do_delete {
            self.engine.remove(id, true);
            close = true;
        }
        if close {
            self.popup.out = Some(ctx.input(|i| i.time));
            ctx.request_repaint();
        } else if !failed {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn quick_ui(&mut self, ctx: &egui::Context, ui: &mut Ui, pal: &Pal, close_asked: bool) -> Option<String> {
        if self.popup.out.is_some_and(|t| ctx.input(|i| i.time) - t >= POP_OUT) {
            self.quick = None;
            self.popup.out = None;
            ctx.request_repaint();
            return None;
        }
        let (shown, out) = (self.popup.shown, self.popup.out);
        let windows_buttons = self.engine.inner.state.lock().settings.window_buttons == 1;
        let Some(q) = self.quick.as_mut() else { return None };
        // fill in the real name once the page has been looked at
        if !q.name_touched {
            if q.is_media {
                if let Some(i) = q.media.lock().as_ref() {
                    if i.error.is_none() && i.status.is_none() && !i.title.is_empty() {
                        q.name = sanitize_file_name(&i.title);
                    }
                }
            } else if let Some(n) = q.probe.lock().as_ref().and_then(|p| p.file_name.clone()) {
                q.name = n;
            }
        }
        let mut go = ctx.input(|i| i.key_pressed(Key::Enter));
        let mut cancel = close_asked || ctx.input(|i| i.key_pressed(Key::Escape));
        let mut pick = false;
        let host = url::Url::parse(&q.req.url).ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string())).unwrap_or_default();
        card(ui, pal);
        egui::CentralPanel::default().frame(egui::Frame::new().outer_margin(EDGE).inner_margin(Margin { left: 20, right: 20, top: 36, bottom: 16 })).show(ui, |ui| {
            popup_motion(ui, shown, out);
            if title_strip(ui, pal, windows_buttons) {
                cancel = true;
            }
            // icon tile, the name as an editable title, and where it comes from
            ui.horizontal_top(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(52.0, 52.0), Sense::hover());
                let cat = if q.is_media { Category::Video } else { Category::from_file_name(&q.name) };
                type_tile(ui.painter(), r, cat, if q.is_media { "video.mp4" } else { &q.name });
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    let name = ui.add(
                        egui::TextEdit::singleline(&mut q.name)
                            .font(bold(text::HEADLINE))
                            .desired_width(f32::INFINITY)
                            .margin(Margin::symmetric(10, 5))
                            .hint_text(if q.is_media { "The video's own title" } else { "File name" })
                            .background_color(field_fill(pal)),
                    );
                    field_edge(ui, pal, &name);
                    if name.changed() {
                        q.name_touched = true;
                    }
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        ui.set_height(28.0);
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let (r, resp) = ui.allocate_exact_size(vec2((ui.available_width() - 208.0).max(40.0), 28.0), Sense::hover());
                        let g = elided(ui, &host, regular(text::FOOTNOTE), pal.secondary, r.width());
                        ui.painter().galley(pos2(r.left() + 2.0, r.center().y - g.size().y / 2.0), g, pal.secondary);
                        resp.on_hover_text(&q.req.url);
                        if copy_button(ui, pal, "fdm-copy-link", "Copy Link", 94.0) {
                            copy_to_clipboard(&q.req.url);
                        }
                        if copy_button(ui, pal, "fdm-copy-name", "Copy Name", 102.0) {
                            copy_to_clipboard(&q.name);
                        }
                    });
                });
            });
            ui.add_space(12.0);
            inset(ui, pal, |ui| {
                grow(ui, pal, "Save to", false, |ui| {
                    if pill(ui, pal, "Choose…", false).clicked() {
                        pick = true;
                    }
                    let folder = std::path::Path::new(&q.dir).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| q.dir.clone());
                    ui.allocate_ui(vec2(220.0, 24.0), |ui| {
                        ui.add(egui::Label::new(egui::RichText::new(folder).color(pal.secondary)).truncate()).on_hover_text(&q.dir);
                    });
                    let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                    paint_icon(ui.painter(), r.center(), 15.0, Ico::Folder, pal.accent);
                });
            });
            if q.is_media {
                ui.add_space(12.0);
                let info = q.media.lock().clone();
                match info.as_ref().filter(|i| i.error.is_none() && i.status.is_none() && !i.choices.is_empty()) {
                    Some(i) => {
                        use crate::media::MediaMode;
                        let cur = q.choice.min(i.choices.len() - 1);
                        let audio = i.choices[cur].spec.mode != MediaMode::Video;
                        let has = |a: bool| i.choices.iter().position(|c| (c.spec.mode != MediaMode::Video) == a);
                        let mut tab = audio;
                        ui.vertical_centered(|ui| {
                            if segmented(ui, pal, &mut tab, &[(false, "Video"), (true, "Audio & MP3")]) {
                                if let Some(n) = has(tab) {
                                    q.choice = n;
                                }
                            }
                        });
                        ui.add_space(8.0);
                        inset(ui, pal, |ui| {
                            egui::ScrollArea::vertical().max_height(228.0).min_scrolled_height(228.0).auto_shrink([false, false]).show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                for (n, c) in i.choices.iter().enumerate() {
                                    if (c.spec.mode != MediaMode::Video) != audio {
                                        continue;
                                    }
                                    let size = c.size.map(|s| format!("about {}", fmt_bytes(s))).unwrap_or_default();
                                    if choice_row(ui, pal, &c.label, &size, n == cur) {
                                        q.choice = n;
                                    }
                                }
                            });
                        });
                    }
                    None => {
                        let (msg, failed) = match info.as_ref() {
                            Some(i) if i.error.is_some() => (i.error.clone().unwrap_or_default(), true),
                            Some(i) if i.status.is_some() => (i.status.clone().unwrap_or_default(), false),
                            _ => ("Reading the video…".to_string(), false),
                        };
                        inset(ui, pal, |ui| {
                            ui.set_height(268.0);
                            ui.centered_and_justified(|ui| {
                                ui.add(egui::Label::new(egui::RichText::new(msg).font(regular(text::BODY)).color(if failed { pal.red_text } else { pal.secondary })).wrap());
                            });
                        });
                    }
                }
            }
            // Cancel leading, the default button trailing
            let bottom = card_rect(ui.ctx()).bottom() - 16.0 - 36.0;
            ui.add_space((bottom - ui.cursor().top()).max(8.0));
            ui.columns(2, |cols| {
                if mac_button(&mut cols[0], pal, "Cancel", MacBtn::Plain).clicked() {
                    cancel = true;
                }
                if mac_button(&mut cols[1], pal, "Download", MacBtn::Primary).clicked() {
                    go = true;
                }
            });
        });
        if out.is_some() {
            return None;
        }
        let choose = pick.then(|| q.dir.clone());
        if go && !cancel {
            let Some(q) = self.quick.as_ref() else { return None };
            let conns = self.engine.inner.state.lock().settings.connections;
            let name = q.name.trim().to_string();
            let picked = q.media.lock().as_ref().and_then(|i| i.choices.get(q.choice.min(i.choices.len().saturating_sub(1))).cloned());
            let media = q.is_media.then(|| {
                let mut spec = picked.map(|c| c.spec).unwrap_or(crate::media::MediaSpec {
                    mode: crate::media::MediaMode::Video,
                    height: None,
                    title: String::new(),
                    kbps: None,
                    portrait: false,
                    name: None,
                    est: None,
                });
                if !name.is_empty() {
                    spec.title = name.clone();
                    spec.name = Some(name.clone());
                }
                spec
            });
            let ext = match media.as_ref().map(|m| m.mode) {
                Some(crate::media::MediaMode::Audio) => "m4a",
                Some(crate::media::MediaMode::Mp3) => "mp3",
                _ => "mp4",
            };
            let is_audio = !matches!(media.as_ref().map(|m| m.mode), Some(crate::media::MediaMode::Video) | None);
            let file_name = if q.is_media {
                Some(if name.is_empty() { format!("Video from {host}") } else { format!("{name}.{ext}") })
            } else if name.is_empty() {
                None
            } else {
                Some(name)
            };
            self.engine.add(NewDownload {
                url: q.req.url.clone(),
                file_name,
                dir: PathBuf::from(q.dir.trim()),
                category: if q.is_media { Some(if is_audio { Category::Music } else { Category::Video }) } else { None },
                connections: conns,
                start_now: true,
                referrer: q.req.referrer.clone(),
                cookies: q.req.cookies.clone(),
                user_agent: q.req.user_agent.clone(),
                media,
            });
            self.popup.out = Some(ctx.input(|i| i.time));
            ctx.request_repaint();
        } else if cancel {
            self.popup.out = Some(ctx.input(|i| i.time));
            ctx.request_repaint();
        }
        choose
    }
}
