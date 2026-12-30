//! The user interface. Laid out after Apple's Human Interface Guidelines:
//! a translucent source-list sidebar, a large title, inset-grouped settings,
//! capsule progress bars, sheets for new downloads and SF-style vector icons.

use crate::anim::{self, SHEET, SPRING, STANDARD};
use crate::engine::{Engine, NewDownload, target_dir};
use crate::integration;
use crate::model::*;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontFamily, FontId, Key, Margin, Pos2, Rect, Response, Sense, Shadow,
    Stroke, StrokeKind, Ui, emath::TSTransform, pos2, vec2,
};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

// ---------------------------------------------------------------------------
// Palette
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub(crate) struct Pal {
    pub(crate) dark: bool,
    pub(crate) bg: Color32,
    pub(crate) sidebar: Color32,
    pub(crate) separator: Color32,
    pub(crate) label: Color32,
    pub(crate) secondary: Color32,
    pub(crate) tertiary: Color32,
    pub(crate) fill: Color32,
    pub(crate) hover: Color32,
    pub(crate) accent: Color32,
    /// Dashboard cards.
    pub(crate) card: Color32,
    /// Floating capsules and menus.
    pub(crate) pop: Color32,
    /// Recessed panels.
    pub(crate) well: Color32,
    pub(crate) green: Color32,
    pub(crate) red: Color32,
    pub(crate) orange: Color32,
    /// Accent dark enough to carry white text at 4.5:1.
    pub(crate) accent_fill: Color32,
    /// Status colours that stay readable as text.
    pub(crate) red_text: Color32,
    pub(crate) green_text: Color32,
    pub(crate) orange_text: Color32,
    /// Selected rows: the accent while the window is focused, grey otherwise (macOS).
    pub(crate) select: Color32,
    pub(crate) on_select: Color32,
}

/// Whether the window has keyboard focus (read by every Pal::new).
static FOCUSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

use std::sync::atomic::{AtomicU8, Ordering as AtOrd};

/// Which dark look and accent colour are chosen in Settings (read by every Pal::new).
static DARK_STYLE: AtomicU8 = AtomicU8::new(0);
static ACCENT: AtomicU8 = AtomicU8::new(0);

pub(crate) const DARK_STYLES: [(u8, &str); 5] = [(0, "Graphite"), (1, "Midnight"), (2, "OLED"), (3, "Mocha"), (4, "Plum")];
pub(crate) const ACCENT_NAMES: [&str; 8] = ["Blue", "Purple", "Pink", "Red", "Orange", "Green", "Teal", "Graphite"];

pub(crate) fn accent_color(i: u8, dark: bool) -> Color32 {
    let (d, l) = match i {
        1 => ([191, 90, 242], [175, 82, 222]),
        2 => ([255, 55, 95], [255, 45, 85]),
        3 => ([255, 69, 58], [255, 59, 48]),
        4 => ([255, 159, 10], [255, 149, 0]),
        5 => ([48, 209, 88], [52, 199, 89]),
        6 => ([64, 200, 224], [48, 176, 199]),
        7 => ([152, 152, 157], [110, 110, 115]),
        _ => ([10, 132, 255], [0, 122, 255]),
    };
    let c = if dark { d } else { l };
    Color32::from_rgb(c[0], c[1], c[2])
}

impl Pal {
    pub(crate) fn new(dark: bool, translucent: bool) -> Self {
        let mut p = Self::base(dark, translucent);
        p.accent = accent_color(ACCENT.load(AtOrd::Relaxed), dark);
        p.accent_fill = under_white(p.accent);
        if FOCUSED.load(AtOrd::Relaxed) {
            p.select = p.accent;
            p.on_select = Color32::WHITE;
        } else {
            p.select = if dark { Color32::from_white_alpha(31) } else { Color32::from_rgba_unmultiplied(128, 128, 128, 64) };
            p.on_select = p.label;
        }
        if !dark {
            p.red_text = under_white(p.red);
            p.green_text = under_white(p.green);
            p.orange_text = under_white(p.orange);
        }
        p
    }

    fn base(dark: bool, translucent: bool) -> Self {
        if dark {
            // bg, sidebar, separator, fill, hover, secondary, tertiary, card, pop, well
            let t: [[u8; 3]; 10] = match DARK_STYLE.load(AtOrd::Relaxed) {
                1 => [[13, 17, 28], [20, 25, 40], [36, 43, 64], [30, 37, 58], [24, 30, 48], [141, 150, 176], [88, 96, 120], [24, 30, 48], [28, 35, 56], [19, 24, 39]],
                2 => [[0, 0, 0], [12, 12, 14], [38, 38, 42], [30, 30, 34], [20, 20, 23], [142, 142, 147], [92, 92, 96], [18, 18, 21], [26, 26, 29], [12, 12, 14]],
                3 => [[30, 26, 24], [40, 35, 32], [62, 55, 50], [54, 48, 44], [44, 39, 36], [160, 150, 142], [105, 97, 90], [46, 41, 38], [48, 43, 40], [38, 33, 30]],
                4 => [[27, 22, 33], [37, 30, 46], [58, 49, 70], [48, 40, 60], [40, 33, 50], [156, 148, 168], [100, 93, 112], [42, 35, 53], [46, 38, 58], [34, 28, 42]],
                _ => [[28, 28, 30], [37, 37, 40], [58, 58, 61], [58, 58, 62], [50, 50, 53], [166, 166, 172], [99, 99, 102], [44, 44, 46], [48, 48, 51], [44, 44, 46]],
            };
            let c = |i: usize| Color32::from_rgb(t[i][0], t[i][1], t[i][2]);
            Pal {
                dark,
                bg: c(0),
                sidebar: if translucent { Color32::from_rgba_unmultiplied(t[1][0], t[1][1], t[1][2], 90) } else { c(1) },
                separator: c(2),
                label: Color32::from_rgb(245, 245, 247),
                secondary: c(5),
                tertiary: c(6),
                fill: c(3),
                hover: c(4),
                card: c(7),
                pop: c(8),
                well: c(7),
                accent: Color32::from_rgb(10, 132, 255),
                green: Color32::from_rgb(48, 209, 88),
                red: Color32::from_rgb(255, 69, 58),
                orange: Color32::from_rgb(255, 159, 10),
                accent_fill: Color32::from_rgb(10, 132, 255),
                red_text: Color32::from_rgb(255, 105, 97),
                green_text: Color32::from_rgb(48, 209, 88),
                orange_text: Color32::from_rgb(255, 159, 10),
                select: Color32::TRANSPARENT,
                on_select: Color32::WHITE,
            }
        } else {
            Pal {
                dark,
                bg: Color32::from_rgb(242, 242, 247),
                sidebar: if translucent { Color32::from_rgba_unmultiplied(250, 250, 252, 130) } else { Color32::from_rgb(235, 235, 240) },
                separator: Color32::from_rgb(229, 229, 234),
                label: Color32::from_rgb(29, 29, 31),
                secondary: Color32::from_rgb(96, 96, 101),
                tertiary: Color32::from_rgb(174, 174, 178),
                fill: Color32::from_rgb(234, 234, 239),
                hover: Color32::from_rgb(232, 232, 237),
                card: Color32::WHITE,
                pop: Color32::WHITE,
                well: Color32::WHITE,
                accent: Color32::from_rgb(0, 122, 255),
                green: Color32::from_rgb(52, 199, 89),
                red: Color32::from_rgb(255, 59, 48),
                orange: Color32::from_rgb(255, 149, 0),
                accent_fill: Color32::from_rgb(0, 122, 255),
                red_text: Color32::from_rgb(255, 59, 48),
                green_text: Color32::from_rgb(52, 199, 89),
                orange_text: Color32::from_rgb(255, 149, 0),
                select: Color32::TRANSPARENT,
                on_select: Color32::WHITE,
            }
        }
    }
}

fn cat_icon(c: Category) -> Ico {
    match c {
        Category::Video => Ico::Film,
        Category::Music => Ico::Note,
        Category::Documents => Ico::Doc,
        Category::Compressed => Ico::Archive,
        Category::Programs => Ico::Apps,
        Category::Images => Ico::Photo,
        Category::Other => Ico::Ellipsis,
    }
}

fn cat_color(c: Category) -> Color32 {
    match c {
        Category::Video => Color32::from_rgb(175, 82, 222),
        Category::Music => Color32::from_rgb(255, 45, 85),
        Category::Documents => Color32::from_rgb(0, 122, 255),
        Category::Compressed => Color32::from_rgb(255, 149, 0),
        Category::Programs => Color32::from_rgb(88, 86, 214),
        Category::Images => Color32::from_rgb(52, 199, 89),
        Category::Other => Color32::from_rgb(142, 142, 147),
    }
}

fn alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a * 255.0) as u8)
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

/// WCAG relative luminance.
fn luminance(c: Color32) -> f32 {
    let f = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
}

/// Darkens `c` until white on it (or it on white) reaches 4.5:1.
fn under_white(mut c: Color32) -> Color32 {
    while 1.05 / (luminance(c) + 0.05) < 4.5 {
        c = mix(c, Color32::BLACK, 0.04);
    }
    c
}

fn scale_about(c: Pos2, k: f32) -> TSTransform {
    TSTransform::new(c.to_vec2() * (1.0 - k), k)
}

/// The clickable area of a control: at least 44 points tall.
fn hit_rect(r: Rect) -> Rect {
    r.expand2(vec2(0.0, ((44.0 - r.height()) / 2.0).max(0.0)))
}

/// Duration for anything that moves: instant when motion is reduced.
fn moving(secs: f32) -> f32 {
    secs * anim::shift()
}

fn window_focused() -> bool {
    FOCUSED.load(AtOrd::Relaxed)
}

/// Keyboard focus ring, like macOS (buttons take focus from the Tab key only, never from a click).
fn focus_ring(ui: &Ui, resp: &Response, rect: Rect, radius: f32, accent: Color32) {
    if resp.has_focus() {
        ui.painter().rect_stroke(rect.expand(1.0), radius + 1.0, Stroke::new(3.0, alpha(accent, 0.85)), StrokeKind::Outside);
    }
}

/// (hover, press) amounts, 0..1.
fn feel(ui: &Ui, resp: &Response) -> (f32, f32) {
    let down = resp.is_pointer_button_down_on();
    let hov = anim::tween(ui.ctx(), resp.id.with("h"), resp.hovered() as u8 as f32, 0.18, STANDARD);
    let press = anim::tween(ui.ctx(), resp.id.with("p"), down as u8 as f32, if down { 0.07 } else { 0.22 }, STANDARD);
    (hov, press)
}

/// A menu row: symbol and title, filled blue with white text under the pointer.
fn menu_item(ui: &mut Ui, ico: Ico, text: &str) -> bool {
    let pal = Pal::new(ui.visuals().dark_mode, false);
    let w = ui.available_width().clamp(180.0, 260.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 26.0), Sense::click());
    let on = resp.hovered() || resp.has_focus();
    let col = if on { Color32::WHITE } else { pal.label };
    if on {
        ui.painter().rect_filled(rect, 16.0, pal.accent);
    }
    paint_icon(ui.painter(), pos2(rect.left() + 15.0, rect.center().y), 14.0, ico, col);
    ui.painter().text(pos2(rect.left() + 30.0, rect.center().y), Align2::LEFT_CENTER, text, regular(text::BODY), col);
    label_button(ui, &resp, text);
    resp.clicked()
}

/// The up and down chevrons of a macOS pop-up button.
fn popup_chevrons(ui: &Ui, rect: Rect, visuals: &egui::style::WidgetVisuals, _open: bool) {
    let c = rect.center();
    let col = visuals.fg_stroke.color;
    let p = ui.painter();
    rline(p, &[c + vec2(-3.0, -2.0), c + vec2(0.0, -5.0), c + vec2(3.0, -2.0)], 1.4, col);
    rline(p, &[c + vec2(-3.0, 2.0), c + vec2(0.0, 5.0), c + vec2(3.0, 2.0)], 1.4, col);
}

/// Menus and pop-ups grow out of the corner they open from.
fn menu_anim(ui: &mut Ui) {
    let pal = Pal::new(ui.visuals().dark_mode, false);
    let v = ui.visuals_mut();
    v.override_text_color = None;
    v.selection.bg_fill = pal.accent;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.inactive.fg_stroke.color = pal.label;
    v.widgets.noninteractive.fg_stroke.color = pal.label;
    for w in [&mut v.widgets.hovered, &mut v.widgets.active] {
        w.weak_bg_fill = pal.accent;
        w.bg_fill = pal.accent;
        w.fg_stroke.color = Color32::WHITE;
        w.corner_radius = CornerRadius::same(radius::MENU);
    }
    let layer = ui.layer_id();
    let t = anim::appear(ui.ctx(), layer.id.with("menu"), 0.2, STANDARD);
    ui.multiply_opacity(t);
    // the glass goes under everything in the menu; its size is known from the frame before
    match ui.ctx().memory(|m| m.area_rect(layer.id)) {
        Some(r) => {
            let under = ui.painter().with_clip_rect(Rect::EVERYTHING);
            pane_shadow(&under, r, radius::MENU, pal.dark, &popup::MENU);
            under.add(glass_shape(&pal, Pane::Menu, r, CornerRadius::same(radius::MENU), t));
        }
        None => ui.ctx().request_repaint(),
    }
    let k = 1.0 - 0.06 * (1.0 - t) * anim::shift();
    ui.ctx().set_transform_layer(layer, scale_about(ui.max_rect().left_top(), k));
}

#[path = "popup.rs"]
mod popup;
use popup::Popups;

/// The type scale. Weight says the rest of the hierarchy: bold for titles and headings, regular for content;
/// primary text in `label`, supporting text in `secondary`, hints and disabled text in `tertiary`.
/// Buttons: one filled (system blue) action per screen or dialog, others tinted grey, row actions icon-only and quiet,
/// destructive ones red and never the default.
mod text {
    pub const TITLE: f32 = 22.0;
    pub const HEADLINE: f32 = 15.0;
    /// the name of the page, in the toolbar
    pub const PAGE: f32 = 19.0;
    pub const BODY: f32 = 13.0;
    pub const CALLOUT: f32 = 12.0;
    pub const FOOTNOTE: f32 = 11.0;
}

/// Spacing, on a 4 pt grid (macOS system metrics; the HIG asks for consistent spacing and gives no numbers).
mod space {
    /// between related controls
    pub const S: f32 = 8.0;
    /// the window's content margin, and the padding of sheets
    pub const XL: f32 = 20.0;
    /// The toolbar band is 52 pt tall: its controls, the traffic lights and the Windows buttons share this centre line.
    pub const BAND: f32 = 52.0;
    pub const BAND_CENTRE: f32 = BAND / 2.0;
}

/// Corner radii, macOS proportions. Capsules (toolbar pills, search, switches, segmented controls and the large
/// dialog buttons) are half their height and are not listed here.
mod radius {
    pub const SHEET: u8 = 24;
    pub const CARD: u8 = 22;
    pub const MENU: u8 = 16;
    pub const CONTROL: u8 = 16;
    pub const SIDEBAR: f32 = 16.0;
    pub const CHIP: f32 = 16.0;
}

#[cfg(windows)]
static MAIN_WINDOW: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

const SHEET_OUT: f32 = 0.2;

/// What a pane of Liquid Glass belongs to: it decides how much of what is behind shows through.
#[derive(Clone, Copy)]
enum Pane {
    Toolbar,
    Menu,
    Dialog,
}

/// Liquid Glass over whatever has been painted so far in this window: it shows through, blurred. With
/// transparency effects off, in high contrast, or where there is no wgpu, the surface is simply solid.
fn glass_shape(pal: &Pal, pane: Pane, rect: Rect, corners: CornerRadius, opacity: f32) -> egui::Shape {
    let (base, see) = match pane {
        Pane::Toolbar => (pal.bg, if pal.dark { 0.60 } else { 0.64 }),
        Pane::Menu => (pal.card, if pal.dark { 0.74 } else { 0.76 }),
        Pane::Dialog => (pal.card, if pal.dark { 0.78 } else { 0.80 }),
    };
    #[cfg(windows)]
    if blur_allowed() {
        let rim = match pane {
            Pane::Toolbar => 0.0,
            _ if pal.dark => 0.16,
            _ => 0.5,
        };
        let glass = eframe::egui_wgpu::Glass {
            radii: [corners.nw, corners.ne, corners.sw, corners.se].map(|r| r as f32),
            tint: alpha(base.to_opaque(), see),
            rim,
            opacity,
        };
        return egui::Shape::Callback(egui::PaintCallback { rect, callback: std::sync::Arc::new(glass) });
    }
    let _ = see;
    egui::Shape::rect_filled(rect, corners, base.to_opaque().gamma_multiply(opacity))
}

/// The soft shadow of a floating pane, drawn only outside it so it never muddies the glass.
fn pane_shadow(p: &egui::Painter, rect: Rect, corner: u8, dark: bool, height: &popup::Elevation) {
    if cfg!(windows) {
        popup::card_shadow(p, rect, corner as f32, dark, height);
    }
}

/// A menu's frame with nothing painted in it: `menu_anim` lays the glass.
fn menu_frame(ctx: &egui::Context) -> egui::Frame {
    egui::Frame::menu(&ctx.global_style()).fill(Color32::TRANSPARENT).stroke(Stroke::NONE).shadow(Shadow::NONE)
}

/// The same for a drop-down list.
fn menu_style_glass() -> egui::style::StyleModifier {
    egui::style::StyleModifier::new(|style: &mut egui::Style| {
        egui::containers::menu::menu_style(style);
        style.visuals.window_fill = Color32::TRANSPARENT;
        style.visuals.window_stroke = Stroke::NONE;
        style.visuals.popup_shadow = Shadow::NONE;
    })
}

/// The toolbar: glass over the page that scrolls under it, and the place to drag the window by.
fn toolbar_glass(ui: &Ui, pal: &Pal, band: Rect, corner_ne: u8) {
    ui.painter().add(glass_shape(pal, Pane::Toolbar, band, CornerRadius { nw: 0, ne: corner_ne, sw: 0, se: 0 }, ui.opacity()));
    drag_area(ui, band, "fdm-drag-main");
}

/// A sheet: dims the window and springs up over it. `closing` (when it started) plays it out.
fn sheet<T>(ctx: &egui::Context, pal: &Pal, name: &str, closing: Option<f64>, content: impl FnOnce(&mut Ui) -> T) -> egui::ModalResponse<T> {
    let id = egui::Id::unique(("fdm-sheet", name));
    let now = ctx.input(|i| i.time);
    let open = anim::appear(ctx, id.with("open"), 0.42, SHEET);
    let fade = anim::appear(ctx, id.with("fade"), 0.2, STANDARD);
    let out = closing.map_or(0.0, |t| STANDARD.at((now - t) as f32 / SHEET_OUT));
    let a = fade * (1.0 - out);
    let screen = ctx.content_rect();
    egui::Area::new(id.with("dim")).order(egui::Order::Middle).fixed_pos(screen.min).interactable(false).fade_in(false).show(ctx, |ui| {
        let dim = if pal.dark { 120.0 } else { 62.0 };
        ui.painter().rect_filled(screen, window_corner(ui.ctx()) as f32, Color32::from_black_alpha((dim * a) as u8));
    });
    let m = egui::Modal::new(id)
        .area(egui::Modal::default_area(id).fade_in(false))
        .frame(sheet_frame())
        .backdrop_color(Color32::TRANSPARENT)
        .show(ctx, |ui| {
            ui.multiply_opacity(a);
            // room for the glass under the contents, filled in once their size is known
            let under = ui.painter().with_clip_rect(Rect::EVERYTHING);
            let slot = under.add(egui::Shape::Noop);
            let out = content(ui);
            let r = ui.min_rect().expand(space::XL);
            pane_shadow(&under, r, radius::SHEET, pal.dark, &popup::WINDOW);
            under.set(slot, glass_shape(pal, Pane::Dialog, r, CornerRadius::same(radius::SHEET), a));
            out
        });
    let k = anim::shift();
    let scale = 1.0 - ((1.0 - open) * 0.06 + out * 0.04) * k;
    let dy = ((1.0 - open) * 34.0 + out * 14.0) * k;
    let mut t = scale_about(screen.center(), scale);
    t.translation.y += dy;
    ctx.set_transform_layer(m.response.layer_id, t);
    if closing.is_some() {
        ctx.request_repaint();
    }
    m
}

/// Cancel on the left, the action on the right.
fn alert_buttons(ui: &mut Ui, pal: &Pal, action: &str, kind: MacBtn) -> (bool, bool) {
    let mut r = (false, false);
    let mut tabbed = false;
    ui.columns(2, |c| {
        let cancel = mac_button(&mut c[0], pal, "Cancel", MacBtn::Plain);
        let yes = mac_button(&mut c[1], pal, action, kind);
        // a button reached with Tab answers Enter itself
        tabbed = cancel.has_focus() || yes.has_focus();
        r = (cancel.clicked(), yes.clicked());
    });
    if !tabbed && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter)) {
        r.1 = true;
    }
    r
}

/// A capsule progress bar that glides to new values, with a soft light sweep while data flows.
fn progress_bar(ctx: &egui::Context, p: &egui::Painter, id: egui::Id, bar: Rect, frac: f32, col: Color32, track: Color32, flowing: bool) {
    let r = bar.height() / 2.0;
    p.rect_filled(bar, r, track);
    let frac = frac.clamp(0.0, 1.0);
    // Only a visible jump is eased; a few points at a time is already smooth, and easing
    // every tiny step would keep the window redrawing for the whole download.
    let memo = id.with("step");
    let (last, mut secs): (f32, f32) = ctx.data(|d| d.get_temp(memo)).unwrap_or((frac, 0.0));
    if frac != last {
        secs = if (frac - last).abs() * bar.width() >= 6.0 { moving(0.5) } else { 0.0 };
        ctx.data_mut(|d| d.insert_temp(memo, (frac, secs)));
    }
    let f = anim::tween(ctx, id, frac, secs, STANDARD);
    let mut fill = bar;
    fill.set_width((bar.width() * f).max(bar.height()));
    p.rect_filled(fill, r, col);
    if !flowing || anim::reduced() || !ctx.input(|i| i.focused) || fill.width() < 24.0 {
        return;
    }
    // One sweep every few seconds: the window only redraws fast while it is crossing.
    const SWEEP: f64 = 0.9;
    const EVERY: f64 = 3.6;
    let at = ctx.input(|i| i.time) % EVERY;
    if at >= SWEEP {
        ctx.request_repaint_after(Duration::from_secs_f64(EVERY - at));
        return;
    }
    let t = (at / SWEEP) as f32;
    let w = 80.0;
    let x = fill.left() - w + (fill.width() + w) * t;
    let mut mesh = egui::Mesh::default();
    for (i, dx) in [0.0, w / 2.0, w].into_iter().enumerate() {
        let c = Color32::from_white_alpha(if i == 1 { 80 } else { 0 });
        mesh.colored_vertex(pos2(x + dx, fill.top()), c);
        mesh.colored_vertex(pos2(x + dx, fill.bottom()), c);
    }
    for i in [0u32, 2] {
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i + 1, i + 2, i + 3);
    }
    p.with_clip_rect(fill.shrink2(vec2(r, 0.0))).add(egui::Shape::mesh(mesh));
    ctx.request_repaint_after(Duration::from_millis(33));
}

pub(crate) fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
pub(crate) fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}
/// Inter Display: tighter spacing for large titles.
pub(crate) fn display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("display".into()))
}

const SHORTCUT_NEW: &str = if cfg!(target_os = "macos") { "⌘N" } else { "Ctrl+N" };

// ---------------------------------------------------------------------------
// Fonts, style and window icon
// ---------------------------------------------------------------------------

// Inter (SIL Open Font License) is embedded so the UI looks identical everywhere.
static INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
static INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");
static INTER_DISPLAY: &[u8] = include_bytes!("../assets/fonts/InterDisplay-SemiBold.ttf");

/// System fonts used only as glyph fallbacks for scripts Inter doesn't cover
/// (CJK, Arabic, Devanagari, Thai…), loaded on demand.
fn fallback_font_paths() -> &'static [&'static str] {
    if cfg!(windows) {
        &["C:\\Windows\\Fonts\\segoeui.ttf", "C:\\Windows\\Fonts\\Nirmala.ttc", "C:\\Windows\\Fonts\\msyh.ttc", "C:\\Windows\\Fonts\\seguiemj.ttf", "C:\\Windows\\Fonts\\seguisym.ttf"]
    } else if cfg!(target_os = "macos") {
        &[
            "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
            "/System/Library/Fonts/PingFang.ttc",
        ]
    } else {
        &[
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ]
    }
}

/// True if the text has characters Inter can't draw.
pub fn needs_fallback(text: &str) -> bool {
    text.chars().any(|c| {
        let u = c as u32;
        (0x0590..0x1E00).contains(&u) || (0x2E80..0xFFF0).contains(&u) || u >= 0x20000
            || (0x2300..0x2C00).contains(&u) || (0x1F000..0x20000).contains(&u)
    })
}

fn font_definitions(with_fallbacks: bool) -> egui::FontDefinitions {
    use std::sync::Arc;
    let mut fonts = egui::FontDefinitions::default();
    let defaults = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    fonts.font_data.insert("inter".into(), Arc::new(egui::FontData::from_static(INTER_REGULAR)));
    fonts.font_data.insert("inter-semibold".into(), Arc::new(egui::FontData::from_static(INTER_SEMIBOLD)));
    fonts.font_data.insert("inter-display".into(), Arc::new(egui::FontData::from_static(INTER_DISPLAY)));
    let mut extra = vec![];
    if with_fallbacks {
        for (i, p) in fallback_font_paths().iter().enumerate() {
            if let Ok(bytes) = std::fs::read(p) {
                let name = format!("fallback-{i}");
                fonts.font_data.insert(name.clone(), Arc::new(egui::FontData::from_owned(bytes)));
                extra.push(name);
            }
        }
    }
    let chain = |first: &str| -> Vec<String> {
        let mut v = vec![first.to_string()];
        v.extend(defaults.iter().cloned());
        v.extend(extra.iter().cloned());
        v
    };
    fonts.families.insert(FontFamily::Proportional, chain("inter"));
    fonts.families.insert(FontFamily::Name("bold".into()), chain("inter-semibold"));
    fonts.families.insert(FontFamily::Name("display".into()), chain("inter-display"));
    fonts
}

/// Adds system fallback fonts (called once, the first time non-Latin text shows up).
pub fn load_fallback_fonts(ctx: &egui::Context) {
    ctx.set_fonts(font_definitions(true));
}

pub fn setup_style(ctx: &egui::Context) {
    ctx.set_fonts(font_definitions(false));
    // One mouse-wheel notch scrolls about three list lines (egui's default of 40 points
    // feels sluggish next to native Windows/macOS/Linux apps). Trackpads report pixel
    // deltas and are unaffected.
    ctx.options_mut(|o| o.input_options.line_scroll_speed = 110.0);

    apply_look(ctx);
}

/// (Re)builds the egui styles from the palette; called again when the look changes in Settings.
pub fn apply_look(ctx: &egui::Context) {
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let p = Pal::new(theme == egui::Theme::Dark, false);
        ctx.style_mut_of(theme, |s| {
            use egui::TextStyle::*;
            s.text_styles = [
                (Heading, display(text::TITLE)),
                (Body, regular(text::BODY)),
                (Button, regular(text::BODY)),
                (Small, regular(text::CALLOUT)),
                (Monospace, FontId::monospace(12.0)),
            ]
            .into();
            s.spacing.item_spacing = vec2(8.0, 6.0);
            s.spacing.button_padding = vec2(12.0, 5.0);
            s.spacing.interact_size.y = 26.0;
            let v = &mut s.visuals;
            v.panel_fill = p.bg;
            v.window_fill = p.bg;
            v.extreme_bg_color = p.fill;
            v.faint_bg_color = p.hover;
            v.window_corner_radius = CornerRadius::same(radius::SHEET);
            v.menu_corner_radius = CornerRadius::same(radius::MENU);
            s.spacing.menu_margin = Margin::same(8);
            v.window_stroke = Stroke::new(1.0, p.separator);
            v.window_shadow = Shadow { offset: [0, 10], blur: 40, spread: 0, color: Color32::from_black_alpha(70) };
            v.popup_shadow = Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(45) };
            // macOS-style highlight: the system blue with white text (menus, selected text).
            v.selection.bg_fill = alpha(p.accent, if p.dark { 0.40 } else { 0.30 });
            // egui draws this round a focused text field: the macOS focus ring.
            v.selection.stroke = Stroke::new(3.0, alpha(p.accent, 0.5));
            v.hyperlink_color = p.accent;
            v.override_text_color = Some(p.label);
            v.slider_trailing_fill = true;
            v.handle_shape = egui::style::HandleShape::Circle;
            v.interact_cursor = Some(egui::CursorIcon::PointingHand);
            for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
                w.corner_radius = CornerRadius::same(radius::CONTROL);
            }
            v.widgets.noninteractive.corner_radius = CornerRadius::same(radius::CONTROL);
            // Thin overlay scroll bars in grey.
            // macOS overlay scrolling: no space reserved, a thin rounded handle that shows only while scrolling or
            // when the pointer is over it, widening under the pointer; no edge fade; momentum and rubber band.
            s.spacing.scroll = egui::style::ScrollStyle::floating();
            s.spacing.scroll.bar_width = 9.0;
            s.spacing.scroll.floating_width = 5.0;
            s.spacing.scroll.floating_allocated_width = 9.0;
            s.spacing.scroll.handle_min_length = 28.0;
            s.spacing.scroll.foreground_color = false;
            s.spacing.scroll.dormant_handle_opacity = 0.0;
            s.spacing.scroll.active_handle_opacity = 0.55;
            s.spacing.scroll.interact_handle_opacity = 0.85;
            s.spacing.scroll.dormant_background_opacity = 0.0;
            s.spacing.scroll.active_background_opacity = 0.0;
            s.spacing.scroll.interact_background_opacity = 0.0;
            s.spacing.scroll.fade.strength = 0.0;
            s.spacing.scroll.kinetic.rubber_band = false;
            v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.separator);
            v.widgets.inactive.bg_fill = p.fill;
            v.widgets.inactive.weak_bg_fill = p.fill;
            v.widgets.inactive.bg_stroke = Stroke::NONE;
            v.widgets.hovered.bg_fill = mix(p.fill, p.label, 0.06);
            v.widgets.hovered.weak_bg_fill = mix(p.fill, p.label, 0.06);
            v.widgets.hovered.bg_stroke = Stroke::NONE;
            v.widgets.hovered.expansion = 0.0;
            v.widgets.active.bg_fill = mix(p.fill, p.label, 0.12);
            v.widgets.active.weak_bg_fill = mix(p.fill, p.label, 0.12);
            v.widgets.active.expansion = 0.0;
            v.widgets.inactive.fg_stroke = Stroke::new(1.5, p.label);
            v.widgets.hovered.fg_stroke = Stroke::new(1.5, p.label);
            v.widgets.active.fg_stroke = Stroke::new(1.5, p.label);
        });
    }
}

// ---------------------------------------------------------------------------
// Vector icons (SF Symbols-like, drawn with the painter)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum Ico {
    Sparkle,
    Pause,
    Play,
    Close,
    Folder,
    Retry,
    Restart,
    Copy,
    Down,
    List,
    Warn,
    Gear,
    Search,
    Sun,
    Trash,
    Clock,
    Film,
    Note,
    Doc,
    Archive,
    Apps,
    Photo,
    Ellipsis,
    Wifi,
    Phone,
    DownCircle,
    Plus,
    Check,
    Link,
    Open,
    Moon,
    Clear,
    ClearFill,
}

/// The app icon (light or dark variant), rasterised at the exact pixel size so it stays crisp at any DPI.
pub(crate) fn paint_app_icon(p: &egui::Painter, r: Rect) {
    let ctx = p.ctx().clone();
    let dark = ctx.global_style().visuals.dark_mode;
    let px = ((r.width() * ctx.pixels_per_point()).ceil() as u32).clamp(16, 512);
    let id = egui::Id::unique(("fdm-app-icon", dark, px));
    let tex = ctx.data_mut(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| {
        let t = crate::logo::texture(&ctx, px, dark);
        ctx.data_mut(|d| d.insert_temp(id, t.clone()));
        t
    });
    p.image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
}

/// A stroked polyline with round caps and joins, like SF Symbols.
fn rline(p: &egui::Painter, pts: &[Pos2], w: f32, col: Color32) {
    if pts.len() >= 2 {
        p.add(egui::Shape::line(pts.to_vec(), Stroke::new(w, col)));
    }
    for q in pts {
        p.circle_filled(*q, w / 2.0, col);
    }
}

/// The redrawn SF Symbols-style set, as approved on the symbol sheet: 32 coverage masks of 128×128,
/// eight to a row in the source page (assets/symbols.html), deflated.
const SYMBOLS: &[u8] = include_bytes!("../assets/symbols.a8.deflate");
const GLYPH: usize = 128;

fn glyph_index(ico: Ico) -> Option<usize> {
    Some(match ico {
        Ico::Sparkle => 0,
        Ico::Pause => 1,
        Ico::Play => 2,
        Ico::Close => 3,
        Ico::Folder => 4,
        Ico::Retry => 5,
        Ico::Restart => 6,
        Ico::Copy => 7,
        Ico::Down => 8,
        Ico::List => 9,
        Ico::Warn => 10,
        Ico::Gear => 11,
        Ico::Search => 12,
        Ico::Sun => 13,
        Ico::Trash => 14,
        Ico::Clock => 15,
        Ico::Film => 16,
        Ico::Note => 17,
        Ico::Doc => 18,
        Ico::Archive => 19,
        Ico::Apps => 20,
        Ico::Photo => 21,
        Ico::Ellipsis => 22,
        Ico::Wifi => 23,
        Ico::Phone => 24,
        Ico::DownCircle => 25,
        Ico::Plus => 26,
        Ico::Check => 27,
        Ico::Link => 28,
        Ico::Moon => 29,
        Ico::Clear => 30,
        Ico::ClearFill => 31,
        Ico::Open => return None,
    })
}

/// One mask shrunk to the exact number of screen pixels (area average, so it stays crisp).
fn glyph_texture(ctx: &egui::Context, index: usize, px: usize) -> egui::TextureHandle {
    let id = egui::Id::unique(("fdm-symbol", index, px));
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return t;
    }
    static ATLAS: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    let all = ATLAS.get_or_init(|| {
        let mut out = Vec::new();
        std::io::Read::read_to_end(&mut flate2::read::DeflateDecoder::new(SYMBOLS), &mut out).expect("the built-in symbols");
        out
    });
    let src = &all[index * GLYPH * GLYPH..(index + 1) * GLYPH * GLYPH];
    let step = GLYPH as f32 / px as f32;
    let mut pixels = Vec::with_capacity(px * px);
    for y in 0..px {
        for x in 0..px {
            let (x0, x1, y0, y1) = (x as f32 * step, (x + 1) as f32 * step, y as f32 * step, (y + 1) as f32 * step);
            let mut sum = 0.0;
            for sy in y0 as usize..(y1.ceil() as usize).min(GLYPH) {
                let h = y1.min(sy as f32 + 1.0) - y0.max(sy as f32);
                for sx in x0 as usize..(x1.ceil() as usize).min(GLYPH) {
                    let w = x1.min(sx as f32 + 1.0) - x0.max(sx as f32);
                    sum += src[sy * GLYPH + sx] as f32 * w * h;
                }
            }
            let a = (sum / (step * step)).round().clamp(0.0, 255.0) as u8;
            pixels.push(Color32::from_rgba_premultiplied(a, a, a, a));
        }
    }
    let t = ctx.load_texture("fdm-symbol", egui::ColorImage::new([px, px], pixels), egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}

/// Draws a symbol in a box a little larger than `s` (as on the sheet), turned by `turn` radians.
fn paint_glyph(p: &egui::Painter, c: Pos2, s: f32, index: usize, col: Color32, turn: f32) {
    let ctx = p.ctx().clone();
    let ppp = ctx.pixels_per_point();
    let px = (s * 1.08 * ppp).round().clamp(4.0, GLYPH as f32) as usize;
    let tex = glyph_texture(&ctx, index, px);
    let side = px as f32 / ppp;
    let mut min = c - vec2(side, side) / 2.0;
    if turn == 0.0 {
        // on whole screen pixels, so a still symbol is sharp
        min = pos2((min.x * ppp).round() / ppp, (min.y * ppp).round() / ppp);
    }
    let mut mesh = egui::Mesh::with_texture(tex.id());
    mesh.add_rect_with_uv(Rect::from_min_size(min, vec2(side, side)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), col);
    if turn != 0.0 {
        mesh.rotate(egui::emath::Rot2::from_angle(turn), c);
    }
    p.add(egui::Shape::mesh(mesh));
}

/// A rounded rectangle outline with SF Symbols weight.
fn rrect(p: &egui::Painter, r: Rect, radius: f32, w: f32, col: Color32) {
    p.rect_stroke(r, radius, Stroke::new(w, col), StrokeKind::Middle);
}

/// One symbol of the set. (`arrow.up.forward.square` is not on the sheet, so it is drawn here.)
fn paint_icon(p: &egui::Painter, c: Pos2, s: f32, ico: Ico, col: Color32) {
    if let Some(i) = glyph_index(ico) {
        paint_glyph(p, c, s, i, col, 0.0);
        return;
    }
    let w = (s * 0.12).max(1.5);
    let v = |x: f32, y: f32| c + vec2(x * s, y * s);
    rline(p, &[v(-0.06, -0.3), v(-0.34, -0.3), v(-0.34, 0.34), v(0.3, 0.34), v(0.3, 0.06)], w, col);
    rline(p, &[v(-0.06, 0.06), v(0.34, -0.34)], w, col);
    rline(p, &[v(0.1, -0.36), v(0.36, -0.36), v(0.36, -0.1)], w, col);
}
/// Small circular icon button.
fn icon_button(ui: &mut Ui, pal: &Pal, id: egui::Id, ico: Ico, tip: &str, tint: Option<Color32>) -> Response {
    let (_, rect) = ui.allocate_space(vec2(32.0, 32.0));
    let resp = ui.interact(hit_rect(rect), id, Sense::click());
    let col = tint.unwrap_or(pal.secondary);
    let (hov, press) = feel(ui, &resp);
    let k = 1.0 - 0.08 * press * anim::shift();
    ui.painter().circle_filled(rect.center(), 15.0 * k, alpha(col, 0.14 * hov + 0.08 * press));
    paint_icon(ui.painter(), rect.center(), 14.0 * k, ico, mix(col, tint.unwrap_or(pal.label), hov));
    focus_ring(ui, &resp, rect, 16.0, pal.accent);
    label_button(ui, &resp, tip);
    resp.on_hover_text(tip)
}

/// Retry / restart: a plain macOS symbol button. Grey at rest, label colour with a faint
/// round fill on hover, a soft pressed state, and the arrow turns when pressed.
fn refresh_button(ui: &mut Ui, pal: &Pal, id: egui::Id, back: bool, tip: &str) -> Response {
    let (_, rect) = ui.allocate_space(vec2(32.0, 32.0));
    let resp = ui.interact(hit_rect(rect), id, Sense::click());
    let (hov, press) = feel(ui, &resp);
    let now = ui.input(|i| i.time);
    if resp.clicked() {
        ui.ctx().data_mut(|d| d.insert_temp(id.with("spin"), now));
    }
    const SPIN: f64 = 0.55;
    let mut turn = 0.0;
    if !anim::reduced() {
        turn = press * std::f32::consts::FRAC_PI_4;
        let since = ui.ctx().data(|d| d.get_temp::<f64>(id.with("spin"))).map(|t| now - t);
        if let Some(t) = since.filter(|t| *t < SPIN) {
            turn += std::f32::consts::TAU * STANDARD.at((t / SPIN) as f32);
            ui.ctx().request_repaint();
        }
    }
    let col = mix(pal.secondary, pal.label, hov);
    ui.painter().circle_filled(rect.center(), 15.0, alpha(pal.label, 0.07 * hov + 0.07 * press));
    paint_glyph(ui.painter(), rect.center(), 15.0, if back { 6 } else { 5 }, col, if back { -turn } else { turn });
    focus_ring(ui, &resp, rect, 16.0, pal.accent);
    label_button(ui, &resp, tip);
    resp.on_hover_text(tip)
}

/// Capsule button. `prominent` = filled with the accent color.
pub(crate) fn pill(ui: &mut Ui, pal: &Pal, text: &str, prominent: bool) -> Response {
    pill_sized(ui, pal, text, prominent, 30.0)
}

/// A capsule button of a given height (the header pills share one height).
pub(crate) fn pill_sized(ui: &mut Ui, pal: &Pal, text: &str, prominent: bool, h: f32) -> Response {
    let grey = prominent && !window_focused();
    let (bg, fg) = if grey { (pal.fill, pal.secondary) } else if prominent { (pal.accent_fill, Color32::WHITE) } else { (pal.fill, pal.label) };
    let font = if prominent { bold(13.0 + (h - 30.0) * 0.1) } else { regular(text::BODY) };
    // A leading "+" is drawn as the plus symbol.
    let (plus, text) = text.strip_prefix('+').map_or((false, text), |t| (true, t.trim_start()));
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, fg);
    let lead = if !plus { 0.0 } else if text.is_empty() { 12.0 } else { 18.0 };
    let (id, rect) = ui.allocate_space(vec2(galley.size().x + lead + 28.0 + (h - 30.0), h));
    let resp = ui.interact(hit_rect(rect), id, Sense::click());
    let (hov, press) = feel(ui, &resp);
    let over = if pal.dark || prominent { Color32::WHITE } else { Color32::BLACK };
    let bg = mix(mix(bg, over, 0.07 * hov), Color32::BLACK, 0.18 * press);
    let t = scale_about(rect.center(), 1.0 - 0.03 * press * anim::shift());
    ui.painter().rect_filled(t * rect, h / 2.0, bg);
    let at = rect.center() - galley.size() / 2.0 + vec2(lead / 2.0, 0.0);
    if plus {
        let c = pos2(if text.is_empty() { rect.center().x } else { at.x - 12.0 }, rect.center().y);
        paint_icon(ui.painter(), t * c, 14.0, Ico::Plus, fg);
    }
    let mut txt = egui::Shape::galley(at, galley, fg);
    txt.transform(t);
    ui.painter().add(txt);
    focus_ring(ui, &resp, rect, h / 2.0, pal.accent);
    label_button(ui, &resp, if text.is_empty() { "Add" } else { text });
    resp
}

/// A macOS switch: a capsule knob that stretches while pressed and springs across.
pub(crate) fn toggle(ui: &mut Ui, pal: &Pal, on: &mut bool) -> Response {
    let (id, rect) = ui.allocate_space(vec2(38.0, 22.0));
    let mut resp = ui.interact(hit_rect(rect), id, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = anim::tween(ui.ctx(), id.with("on"), *on as u8 as f32, moving(0.34), SPRING);
    let (_, press) = feel(ui, &resp);
    let off = if pal.dark { Color32::from_rgb(72, 72, 76) } else { Color32::from_rgb(214, 214, 220) };
    ui.painter().rect_filled(rect, 11.0, mix(off, pal.accent, t.clamp(0.0, 1.0)));
    let w = 26.0 + 4.0 * press * anim::shift();
    let x = egui::lerp((rect.left() + 2.0)..=(rect.right() - 2.0 - w), t);
    let knob = Rect::from_min_size(pos2(x, rect.top() + 2.0), vec2(w, 18.0));
    ui.painter().rect_filled(knob.translate(vec2(0.0, 1.0)), 9.0, Color32::from_black_alpha(40));
    ui.painter().rect_filled(knob, 9.0, Color32::WHITE);
    focus_ring(ui, &resp, rect, 11.0, pal.accent);
    let (enabled, value, label) = (ui.is_enabled(), *on, row_label(ui));
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, value, &label));
    resp
}

/// A macOS checkbox: blue with a white check when on.
fn checkbox(ui: &mut Ui, pal: &Pal, on: &mut bool, label: &str) -> Response {
    let g = ui.painter().layout_no_wrap(label.to_string(), regular(text::BODY), pal.label);
    let (rect, mut resp) = ui.allocate_exact_size(vec2(22.0 + g.size().x, 22.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let b = Rect::from_center_size(pos2(rect.left() + 8.0, rect.center().y), vec2(15.0, 15.0));
    let p = ui.painter();
    if *on {
        p.rect_filled(b, 4.5, pal.accent);
        paint_icon(p, b.center(), 13.0, Ico::Check, Color32::WHITE);
    } else {
        p.rect_filled(b, 4.5, if pal.dark { Color32::from_rgb(72, 72, 76) } else { Color32::WHITE });
        p.rect_stroke(b, 4.5, Stroke::new(1.0, alpha(pal.label, 0.22)), StrokeKind::Inside);
    }
    p.galley(pos2(rect.left() + 22.0, rect.center().y - g.size().y / 2.0), g, pal.label);
    focus_ring(ui, &resp, b, 4.5, pal.accent);
    let value = *on;
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, value, label));
    resp
}

/// An Apple-style segmented control: a raised thumb that slides to the chosen segment.
/// Returns true when the selection changed.
pub(crate) fn segmented<T: PartialEq + Copy>(ui: &mut Ui, pal: &Pal, cur: &mut T, items: &[(T, &str)]) -> bool {
    let widths: Vec<f32> = items
        .iter()
        .map(|(_, t)| ui.painter().layout_no_wrap((*t).to_string(), bold(text::BODY), Color32::WHITE).size().x + 22.0)
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + 4.0;
    let (rect, _) = ui.allocate_exact_size(vec2(total, 30.0), Sense::hover());
    let track = if pal.dark { Color32::from_rgb(24, 24, 27) } else { Color32::from_rgb(230, 230, 235) };
    ui.painter().rect_filled(rect, 15.0, track);
    let group = egui::Id::unique(("fdm-seg", items.first().map(|x| x.1), items.len()));
    let mut changed = false;
    let mut x = rect.left() + 2.0;
    let mut segs = vec![];
    for (i, ((v, _), w)) in items.iter().zip(&widths).enumerate() {
        let seg = Rect::from_min_size(pos2(x, rect.top() + 2.0), vec2(*w, 26.0));
        let resp = ui.interact(hit_rect(seg), group.with(i), Sense::click());
        if resp.clicked() && *cur != *v {
            *cur = *v;
            changed = true;
        }
        segs.push((seg, resp));
        x += *w;
    }
    if let Some(i) = items.iter().position(|(v, _)| *v == *cur) {
        let seg = segs[i].0;
        let dx = anim::tween(ui.ctx(), group.with("x"), seg.left() - rect.left(), moving(0.32), SHEET);
        let w = anim::tween(ui.ctx(), group.with("w"), seg.width(), moving(0.32), SHEET);
        let thumb = Rect::from_min_size(pos2(rect.left() + dx, seg.top()), vec2(w, seg.height()));
        ui.painter().rect_filled(thumb.translate(vec2(0.0, 1.0)), 13.0, Color32::from_black_alpha(if pal.dark { 80 } else { 36 }));
        ui.painter().rect_filled(thumb, 13.0, if pal.dark { Color32::from_rgb(99, 99, 104) } else { Color32::WHITE });
    }
    for ((v, label), (seg, resp)) in items.iter().zip(&segs) {
        let on = *cur == *v;
        let (hov, _) = feel(ui, resp);
        if !on {
            ui.painter().rect_filled(*seg, 13.0, alpha(pal.label, 0.07 * hov));
        }
        ui.painter().text(seg.center(), Align2::CENTER_CENTER, label, if on { bold(text::BODY) } else { regular(text::BODY) }, pal.label);
        focus_ring(ui, resp, *seg, 13.0, pal.accent);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, *label));
    }
    changed
}

/// An Apple-style slider: thin rounded track, accent-coloured fill and a white round
/// thumb with a soft shadow. Whole-number steps between `min` and `max`.
pub(crate) fn apple_slider(ui: &mut Ui, pal: &Pal, value: &mut f64, min: f64, max: f64, width: f32) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click_and_drag());
    let pad = 11.0;
    if resp.dragged() || resp.clicked() || resp.is_pointer_button_down_on() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - (rect.left() + pad)) / (rect.width() - 2.0 * pad)).clamp(0.0, 1.0) as f64;
            let nv = (min + t * (max - min)).round();
            if (nv - *value).abs() > f64::EPSILON {
                *value = nv;
                resp.mark_changed();
            }
        }
    }
    if resp.has_focus() {
        ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
        let step = ui.input(|i| i.num_presses(Key::ArrowRight) as f64 - i.num_presses(Key::ArrowLeft) as f64);
        let nv = (*value + step).clamp(min, max);
        if (nv - *value).abs() > f64::EPSILON {
            *value = nv;
            resp.mark_changed();
        }
    }
    let t = (((*value - min) / (max - min)).clamp(0.0, 1.0)) as f32;
    let t = anim::tween(ui.ctx(), resp.id.with("v"), t, moving(0.1), STANDARD);
    let (_, press) = feel(ui, &resp);
    let cy = rect.center().y;
    let track = Rect::from_min_max(pos2(rect.left() + 2.0, cy - 3.0), pos2(rect.right() - 2.0, cy + 3.0));
    let off = if pal.dark { Color32::from_rgb(72, 72, 76) } else { Color32::from_rgb(222, 222, 228) };
    let p = ui.painter();
    p.rect_filled(track, 3.0, off);
    let x = egui::lerp((rect.left() + pad)..=(rect.right() - pad), t);
    let mut fill = track;
    fill.set_right(x);
    p.rect_filled(fill, 3.0, pal.accent);
    let grow = 1.0 + 0.1 * press * anim::shift();
    let knob = Rect::from_center_size(pos2(x, cy), vec2(24.0, 16.0) * grow);
    p.rect_filled(knob.translate(vec2(0.0, 1.5)).expand(1.0), 10.0, Color32::from_black_alpha(if pal.dark { 70 } else { 24 }));
    p.rect_filled(knob, 9.0, Color32::WHITE);
    p.rect_stroke(knob, 9.0, Stroke::new(0.5, Color32::from_black_alpha(30)), StrokeKind::Middle);
    focus_ring(ui, &resp, knob, 9.0, pal.accent);
    let (now, label) = (*value, row_label(ui));
    resp.widget_info(|| egui::WidgetInfo::slider(true, now, &label));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn elided(ui: &Ui, text: &str, font: FontId, color: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap = egui::text::TextWrapping {
        max_width: width.max(10.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    ui.painter().layout_job(job)
}

// ---------------------------------------------------------------------------
// App
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum View {
    All,
    Active,
    Queued,
    Completed,
    Unfinished,
    Cat(Category),
    Settings,
}

impl View {
    fn title(self) -> &'static str {
        match self {
            View::All => "All Downloads",
            View::Active => "Downloading",
            View::Queued => "Queue",
            View::Completed => "History",
            View::Unfinished => "Unfinished",
            View::Cat(c) => c.name(),
            View::Settings => "Settings",
        }
    }
    fn matches(self, d: &Download) -> bool {
        match self {
            View::All => true,
            View::Active => d.status.is_active(),
            View::Queued => d.status == Status::Queued,
            View::Completed => d.status == Status::Completed,
            View::Unfinished => matches!(d.status, Status::Paused | Status::Failed),
            View::Cat(c) => d.category == c,
            View::Settings => false,
        }
    }
}

struct AddSheet {
    urls: String,
    file_name: String,
    dir: String,
    dir_touched: bool,
    category: Option<Category>,
    connections: u8,
    referrer: Option<String>,
    cookies: Option<String>,
    user_agent: Option<String>,
    source: &'static str,
    focus: bool,
    /// Result of looking up the URL (real name and size).
    probe: std::sync::Arc<parking_lot::Mutex<Option<crate::engine::ProbeInfo>>>,
    probed_url: String,
    last_edit: Instant,
    /// Video/audio page mode (YouTube, Reels, TikTok…).
    force_media: bool,
    media_info: std::sync::Arc<parking_lot::Mutex<Option<crate::media::MediaInfo>>>,
    media_url: String,
    media_choice: usize,
    /// A web link currently on the clipboard (offered by the Paste button).
    clip_link: Option<String>,
    clip_checked: Instant,
}

enum Action {
    Start(DownloadId),
    Pause(DownloadId),
    Enqueue(DownloadId),
    Restart(DownloadId),
    /// Take these off the list; files stay, except the partly downloaded part of unfinished ones (asked first).
    Remove(Vec<DownloadId>),
    /// Remove and move the files to the Recycle Bin (always asked first).
    Delete(Vec<DownloadId>),
    Sort(u8),
    ReverseSort,
    Open(PathBuf),
    Reveal(PathBuf),
    /// A click on a row: (id, Ctrl held, Shift held).
    Select(DownloadId, bool, bool),
    CopyUrl(String),
    Limit(DownloadId, u64),
}

pub struct FdmApp {
    engine: Engine,
    view: View,
    search: String,
    /// Selected rows, in no particular order.
    selected: Vec<DownloadId>,
    /// Where a Shift selection starts, and the row the arrow keys are on.
    anchor: Option<DownloadId>,
    cursor: Option<DownloadId>,
    /// The rows of the list as last shown, top to bottom.
    order: Vec<DownloadId>,
    /// A row the arrow keys moved to, to be scrolled into view.
    scroll_to: Option<DownloadId>,
    add: Option<AddSheet>,
    confirm: Option<Confirm>,
    /// Title and text of the confirmation, kept while it fades out.
    confirm_text: (String, String),
    /// "Clear downloads" confirmation is open; the value is "also delete the files".
    clear_dialog: Option<bool>,
    translucent: bool,
    /// Blurred wallpaper behind the sidebar: its path, the texture, and when it was last looked at.
    /// The blur under the sidebar (None: not tried yet; Some(None): Windows refused).
    #[cfg(windows)]
    backdrop: Option<Option<crate::backdrop::Backdrop>>,
    toast: Option<(String, Instant)>,
    last_frame_active: bool,
    applied_theme: Option<u8>,
    applied_look: (u8, u8),
    last_dark: Option<bool>,
    applied_zoom: f32,
    fallback_fonts: bool,
    quit_dialog: bool,
    allow_close: bool,
    prev_status: std::collections::HashMap<DownloadId, Status>,
    launched: chrono::DateTime<chrono::Local>,
    adapters: (Option<Instant>, Vec<crate::net::NetAdapter>),
    /// The "Combine internet connections" guide window is open.
    net_guide: bool,
    net_check: std::sync::Arc<parking_lot::Mutex<Option<Vec<crate::net::NetCheck>>>>,
    net_checking: bool,
    /// Browsers found on this PC (cached) and the last "Add to browser" result.
    browsers: Option<Vec<(integration::Browser, PathBuf)>>,
    browser_steps: Option<(integration::Browser, String)>,
    /// When the list was last scrolled (hover effects pause while scrolling).
    last_scroll: Option<Instant>,
    /// Was Ctrl+V held on the previous frame (backup paste detection)?
    v_was_down: bool,
    /// Total download speed, one sample per second (last 60 s), for the speed graph.
    speed_hist: Vec<f32>,
    /// The download shown in the big card above the list (not repeated in the list).
    /// The download the big card kept showing (sticks until it stops).
    /// Pending background lookup of the network adapters (so the UI thread never waits on it).
    adapters_rx: Option<std::sync::mpsc::Receiver<(Vec<crate::net::NetAdapter>, Option<std::net::IpAddr>)>>,
    /// Address of the connection the system uses by default (video downloads run on it).
    default_ip: Option<std::net::IpAddr>,
    /// Last time something was downloading (the cards linger briefly instead of flickering away).
    dash_seen: Option<Instant>,
    last_sample: Instant,
    /// The window is hidden in the tray (downloads keep running).
    hidden: bool,
    /// Frames at start-up during which a background start keeps the window hidden.
    #[cfg(windows)]
    tray: Option<Tray>,
    last_tray_text: Instant,
    /// The small rename / location window for a download captured from the browser.
    /// The small pop-up windows (rename / finished).
    pop: std::sync::Arc<parking_lot::Mutex<Popups>>,
    /// Frames left in which the popup size/position is sent again (the first ones can get lost).
    /// The "Download complete" popup (10 second countdown).

    closing: std::collections::HashMap<&'static str, f64>,
    /// What a closing sheet keeps showing after the data behind it is gone.
    clear_snapshot: (Vec<DownloadId>, Vec<DownloadId>),
    /// Sidebar selection pill: where it is, where it is gliding from.
    side_target: Option<Rect>,
    side_drawn: Option<Rect>,
    side_from: f32,
    side_view: View,
    rows: ListAnim,
    /// The previous frame's downloads, so removed rows can animate out.
    last_downloads: Vec<Download>,
    details_id: Option<DownloadId>,
    os_checked: Option<Instant>,
    /// Overall progress on the app's taskbar button (None: not tried yet; Some(None): Windows refused).
    #[cfg(windows)]
    taskbar: Option<Option<crate::platform::TaskbarProgress>>,
    #[cfg(feature = "shots")]
    shot: crate::shots::Shot,
}

#[derive(Default)]
struct ListAnim {
    key: String,
    ids: Vec<DownloadId>,
    enter: std::collections::HashMap<DownloadId, f64>,
    ghosts: Vec<(Download, usize, f64)>,
}

/// The question before something is removed or deleted.
#[derive(Clone)]
struct Confirm {
    ids: Vec<DownloadId>,
    /// Also move the files to the Recycle Bin.
    delete: bool,
}

struct DonePopup {
    /// Set when this is a "Download Failed" notice.
    error: Option<String>,
    /// The user has clicked into the window: only then does Enter open the file.
    clicked: bool,
    path: PathBuf,
    name: String,
    size: u64,
    started: Instant,
    confirm_delete: bool,
    id: DownloadId,
}

struct QuickPopup {
    req: AddRequest,
    name: String,
    dir: String,
    is_media: bool,
    name_touched: bool,
    /// Index into the quality list of the page (video resolutions, audio, MP3 bitrates).
    choice: usize,
    probe: std::sync::Arc<parking_lot::Mutex<Option<crate::engine::ProbeInfo>>>,
    media: std::sync::Arc<parking_lot::Mutex<Option<crate::media::MediaInfo>>>,
}

#[cfg(windows)]
enum TrayCmd {
    Show,
    Toggle,
    Quit,
}

#[cfg(windows)]
struct Tray {
    icon: tray_icon::TrayIcon,
    rx: std::sync::mpsc::Receiver<TrayCmd>,
    toggle: tray_icon::menu::MenuItem,
    /// What the pause / resume entry says now (true: "Pause all").
    pausing: Option<bool>,
}

/// The notification-area icon: click to open, menu for Pause/Resume all and Quit.
#[cfg(windows)]
fn make_tray(ctx: &egui::Context) -> Option<Tray> {
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    let show = MenuItem::new("Show Fast Download Manager", true, None);
    let toggle = MenuItem::new("Resume all downloads", true, None);
    let quit = MenuItem::new("Quit", true, None);
    let menu = Menu::new();
    menu.append_items(&[&show, &toggle, &PredefinedMenuItem::separator(), &quit]).ok()?;
    let icon = tray_icon::Icon::from_rgba(crate::logo::render(32, false), 32, 32).ok()?;
    let (tx, rx) = std::sync::mpsc::channel();
    let (show_id, toggle_id, quit_id) = (show.id().clone(), toggle.id().clone(), quit.id().clone());
    let (c1, tx1) = (ctx.clone(), tx.clone());
    MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
        let cmd = if e.id == show_id {
            TrayCmd::Show
        } else if e.id == toggle_id {
            TrayCmd::Toggle
        } else if e.id == quit_id {
            TrayCmd::Quit
        } else {
            return;
        };
        let _ = tx1.send(cmd);
        c1.request_repaint();
    }));
    let c2 = ctx.clone();
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            let _ = tx.send(TrayCmd::Show);
            c2.request_repaint();
        }
    }));
    let icon = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("Fast Download Manager")
        .with_icon(icon)
        .build()
        .ok()?;
    Some(Tray { icon, rx, toggle, pausing: None })
}

/// True while the window is hidden in the tray (read by the memory trimmer).
static HIDDEN_IN_TRAY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// While the window is hidden in the tray, hand the memory the process isn't using back to
/// Windows every few seconds (graphics buffers, font atlas, freed download buffers).
#[cfg(windows)]
fn spawn_memory_trimmer() {
    std::thread::Builder::new()
        .name("mem-trim".into())
        .spawn(|| loop {
            std::thread::sleep(Duration::from_secs(4));
            if HIDDEN_IN_TRAY.load(std::sync::atomic::Ordering::Relaxed) {
                unsafe {
                    windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet(windows_sys::Win32::System::Threading::GetCurrentProcess());
                }
            }
        })
        .ok();
}

impl FdmApp {
    pub fn new(cc: &eframe::CreationContext<'_>, engine: Engine) -> Self {
        #[cfg(windows)]
        spawn_memory_trimmer();
        setup_style(&cc.egui_ctx);
        engine.set_repaint_ctx(cc.egui_ctx.clone());
        let want = engine.inner.state.lock().settings.vibrancy;
        // On Windows this also finds the window, installs the move / size / minimise handling and sets up the corners, so it
        // must run whatever the old "translucent sidebar" setting says (the blur has its own switch, `sidebar_blur`).
        let translucent = if cfg!(windows) {
            apply_vibrancy(cc, cc.egui_ctx.global_style().visuals.dark_mode);
            false
        } else {
            want && apply_vibrancy(cc, cc.egui_ctx.global_style().visuals.dark_mode)
        };
        Self {
            pop: std::sync::Arc::new(parking_lot::Mutex::new(Popups::new(engine.clone()))),
            engine,
            view: if std::env::var("FDM_VIEW").as_deref() == Ok("settings") { View::Settings } else { View::All },
            search: String::new(),
            selected: vec![],
            anchor: None,
            cursor: None,
            order: vec![],
            scroll_to: None,
            add: None,
            confirm: None,
            confirm_text: Default::default(),
            clear_dialog: if std::env::var("FDM_VIEW").as_deref() == Ok("clear") { Some(false) } else { None },
            translucent,
            #[cfg(windows)]
            backdrop: None,
            toast: None,
            last_frame_active: false,
            applied_theme: None,
            applied_look: (255, 255),
            last_dark: None,
            applied_zoom: 0.0,
            fallback_fonts: false,
            quit_dialog: false,
            allow_close: false,
            prev_status: Default::default(),
            launched: chrono::Local::now(),
            adapters: (None, vec![]),
            net_guide: std::env::var("FDM_VIEW").as_deref() == Ok("guide"),
            net_check: Default::default(),
            net_checking: false,
            browsers: None,
            browser_steps: None,
            last_scroll: None,
            v_was_down: false,
            speed_hist: Vec::new(),
            adapters_rx: None,
            default_ip: None,
            dash_seen: None,
            hidden: std::env::args().any(|a| a == "--background") && cfg!(windows),
            #[cfg(windows)]
            tray: make_tray(&cc.egui_ctx),
            last_tray_text: Instant::now(),
            last_sample: Instant::now(),
            closing: Default::default(),
            clear_snapshot: Default::default(),
            side_target: None,
            side_drawn: None,
            side_from: 0.0,
            side_view: View::All,
            rows: Default::default(),
            last_downloads: Vec::new(),
            details_id: None,
            os_checked: None,
            #[cfg(windows)]
            taskbar: None,
            #[cfg(feature = "shots")]
            shot: Default::default(),
        }
    }

    fn begin_close(&mut self, ctx: &egui::Context, name: &'static str) {
        let now = ctx.input(|i| i.time);
        self.closing.entry(name).or_insert(now);
        ctx.request_repaint();
    }

    /// True once a closing sheet has finished playing out.
    fn close_done(&mut self, ctx: &egui::Context, name: &'static str) -> bool {
        let done = self.closing.get(name).is_some_and(|t| ctx.input(|i| i.time) - t >= SHEET_OUT as f64);
        if done {
            self.closing.remove(name);
        }
        done
    }

    fn open_quick_popup(&mut self, req: AddRequest) {
        let is_media = req.media || crate::media::is_media_url(&req.url);
        let name = req.filename.clone().unwrap_or_else(|| if is_media { String::new() } else { file_name_from_url(&req.url) });
        let dir = {
            let st = self.engine.inner.state.lock();
            target_dir(&st.settings, if is_media { Category::Video } else { Category::from_file_name(&name) }).to_string_lossy().to_string()
        };
        let probe: std::sync::Arc<parking_lot::Mutex<Option<crate::engine::ProbeInfo>>> = Default::default();
        let media: std::sync::Arc<parking_lot::Mutex<Option<crate::media::MediaInfo>>> = Default::default();
        if is_media {
            self.engine.media_probe(req.url.clone(), media.clone());
        } else {
            self.engine.probe(req.url.clone(), req.referrer.clone(), req.cookies.clone(), req.user_agent.clone(), probe.clone());
        }
        self.pop.lock().quick = Some(QuickPopup { req, name, dir, is_media, name_touched: false, choice: 0, probe, media });
    }

    fn open_add_sheet(&mut self, req: Option<AddRequest>) {
        let st = self.engine.inner.state.lock();
        let req = req.unwrap_or_default();
        let name = req.filename.clone().unwrap_or_default();
        let guess = if name.is_empty() { file_name_from_url(&req.url) } else { name.clone() };
        let dir = target_dir(&st.settings, Category::from_file_name(&guess));
        self.closing.remove("add");
        self.add = Some(AddSheet {
            urls: req.url,
            file_name: name,
            dir: dir.to_string_lossy().to_string(),
            dir_touched: false,
            category: None,
            connections: st.settings.connections,
            referrer: req.referrer,
            cookies: req.cookies,
            user_agent: req.user_agent,
            source: if req.source.is_empty() { "manual" } else { req.source },
            focus: true,
            probe: Default::default(),
            probed_url: String::new(),
            last_edit: Instant::now() - Duration::from_secs(5),
            force_media: req.media,
            media_info: Default::default(),
            media_url: String::new(),
            media_choice: 0,
            clip_link: clipboard_link(),
            clip_checked: Instant::now(),
        });
    }

    /// Reads links from a text file (one per line) into a new download sheet.
    fn add_from_file(&mut self) {
        let Some(p) = rfd::FileDialog::new().add_filter("Text files", &["txt", "csv", "list"]).pick_file() else { return };
        self.add_links_in(&p);
    }

    /// Opens the New Download sheet with every link found in a text file.
    fn add_links_in(&mut self, p: &Path) {
        // a list of links is small: anything large is not one, and must not be read into memory
        if std::fs::metadata(p).is_ok_and(|m| m.len() > 4 * 1024 * 1024) {
            self.toast("That file is too large to be a list of links");
            return;
        }
        match std::fs::read_to_string(p) {
            Ok(text) => {
                let links: Vec<&str> = text.lines().map(str::trim).filter(|l| l.starts_with("http://") || l.starts_with("https://") || l.starts_with("ftp://")).collect();
                if links.is_empty() {
                    self.toast("No links found in that file");
                } else {
                    self.open_add_sheet(Some(AddRequest { url: links.join("\n"), ..Default::default() }));
                }
            }
            Err(_) => self.toast("Could not read that file"),
        }
    }

    fn toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }
}

/// The fill of a text field: white in light mode, a faint lift in dark.
fn field_fill(pal: &Pal) -> Color32 {
    if pal.dark { mix(pal.card, Color32::WHITE, 0.06) } else { Color32::WHITE }
}

/// The hairline round a text field (the focus ring is drawn over it by the text field itself).
fn field_edge(ui: &Ui, pal: &Pal, resp: &Response) {
    if !resp.has_focus() {
        let col = if pal.dark { alpha(Color32::WHITE, 0.10) } else { alpha(Color32::BLACK, 0.12) };
        ui.painter().rect_stroke(resp.rect, radius::CONTROL as f32, Stroke::new(1.0, col), StrokeKind::Inside);
    }
}

/// A small capsule with the doc.on.doc symbol; for a moment after a click it shows a
/// check and "Copied". Its size never changes.
fn copy_button(ui: &mut Ui, pal: &Pal, id: &str, label: &str, width: f32) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 28.0), Sense::hover());
    let r = ui.interact(rect, egui::Id::unique(id), Sense::click());
    let now = ui.input(|i| i.time);
    if r.clicked() {
        ui.data_mut(|d| d.insert_temp(r.id, now));
    }
    let done = ui.data(|d| d.get_temp::<f64>(r.id)).is_some_and(|t| now - t < 1.5);
    if done {
        ui.ctx().request_repaint_after(Duration::from_millis(200));
    }
    let (hov, press) = feel(ui, &r);
    let p = ui.painter();
    p.rect_filled(rect, 16.0, pal.fill);
    p.rect_filled(rect, 16.0, alpha(pal.label, 0.05 * hov + 0.07 * press));
    let text = if done { "Copied" } else { label };
    let g = p.layout_no_wrap(text.to_string(), bold(text::CALLOUT), pal.label);
    let x = rect.center().x - (g.size().x + 18.0) / 2.0;
    paint_icon(p, pos2(x + 6.0, rect.center().y), 13.0, if done { Ico::Check } else { Ico::Copy }, pal.accent);
    p.galley(pos2(x + 18.0, rect.center().y - g.size().y / 2.0), g, pal.label);
    focus_ring(ui, &r, rect, 16.0, pal.accent);
    label_button(ui, &r, label);
    r.clicked()
}

/// Puts text on the system clipboard, retrying briefly if another program holds it.
fn copy_to_clipboard(text: &str) -> bool {
    for _ in 0..6 {
        if let Ok(mut c) = arboard::Clipboard::new() {
            if c.set_text(text.to_string()).is_ok() {
                return true;
            }
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    false
}

/// A single http(s) link on the clipboard, if there is one.
fn clipboard_link() -> Option<String> {
    let text = arboard::Clipboard::new().ok()?.get_text().ok()?;
    let t = text.trim();
    ((t.starts_with("http://") || t.starts_with("https://")) && !t.contains(char::is_whitespace)).then(|| t.to_string())
}

/// True while Ctrl and V are both physically down (Windows). Used as a backup for
/// keyboard paste when the toolkit doesn't deliver a paste event.
fn ctrl_v_down() -> bool {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
        (GetAsyncKeyState(0x11) as u16 & 0x8000) != 0 && (GetAsyncKeyState(0x56) as u16 & 0x8000) != 0
    }
    #[cfg(not(windows))]
    false
}

fn apply_vibrancy(cc: &eframe::CreationContext<'_>, dark: bool) -> bool {
    #[cfg(target_os = "windows")]
    {
        // No Mica backdrop: a DWM backdrop behind an OpenGL window can flicker the whole
        // window on fast redraws (e.g. a quickly moving pointer). A plain dark or light
        // title bar is enough here, as the content is opaque anyway.
        set_titlebar_dark(cc, dark);
        disable_window_animations(cc);
        round_corners(cc);
        false
    }
    #[cfg(target_os = "macos")]
    {
        let _ = dark;
        window_vibrancy::apply_vibrancy(cc, window_vibrancy::NSVisualEffectMaterial::Sidebar, None, None).is_ok()
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = (cc, dark);
        false
    }
}

#[cfg(target_os = "windows")]
fn round_corners(w: &impl raw_window_handle::HasWindowHandle) {
    use raw_window_handle::RawWindowHandle;
    if let Ok(h) = w.window_handle() {
        if let RawWindowHandle::Win32(h) = h.as_raw() {
            MAIN_WINDOW.store(h.hwnd.get(), std::sync::atomic::Ordering::Relaxed);
            crate::drag::install(h.hwnd.get() as _);
            let round: i32 = 2; // DWMWCP_ROUND
            unsafe {
                // DWMWA_WINDOW_CORNER_PREFERENCE
                windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(h.hwnd.get() as _, 33, &round as *const i32 as _, 4);
                // DWMWA_TRANSITIONS_FORCEDISABLED: Windows animates maximise, restore and minimise by scaling a
                // picture of the window, which shows as zooming and stretching. Without it they are immediate.
                let off: i32 = 1;
                windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(h.hwnd.get() as _, 3, &off as *const i32 as _, 4);
            }
        }
    }
}

/// Match the native title bar to the app theme (Windows 10 1809+ / 11).
#[cfg(target_os = "windows")]
fn set_titlebar_dark(w: &impl raw_window_handle::HasWindowHandle, dark: bool) {
    use raw_window_handle::RawWindowHandle;
    if let Ok(h) = w.window_handle() {
        if let RawWindowHandle::Win32(h) = h.as_raw() {
            let v: i32 = dark as i32;
            unsafe {
                windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
                    h.hwnd.get() as _,
                    20, // DWMWA_USE_IMMERSIVE_DARK_MODE
                    &v as *const i32 as _,
                    4,
                );
            }
        }
    }
}

/// Windows 11: paint the title bar in the toolbar colour so the two read as one block.
#[cfg(target_os = "windows")]
fn set_titlebar_colors(w: &impl raw_window_handle::HasWindowHandle, bar: Color32, text: Color32) {
    use raw_window_handle::RawWindowHandle;
    let cr = |c: Color32| c.r() as u32 | (c.g() as u32) << 8 | (c.b() as u32) << 16;
    if let Ok(h) = w.window_handle() {
        if let RawWindowHandle::Win32(h) = h.as_raw() {
            for (attr, col) in [(35u32, cr(bar)), (36, cr(text)), (34, cr(bar))] {
                unsafe {
                    windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(h.hwnd.get() as _, attr as _, &col as *const u32 as _, 4);
                }
            }
        }
    }
}

/// Windows animates minimize/maximize/restore by scaling the window's last frame,
/// which makes an OpenGL window's text look stretched until the animation ends.
/// Turning the transition off for this window makes those changes instant and crisp.
#[cfg(target_os = "windows")]
fn disable_window_animations(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    if let Ok(h) = cc.window_handle() {
        if let RawWindowHandle::Win32(w) = h.as_raw() {
            let on: i32 = 1;
            unsafe {
                windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
                    w.hwnd.get() as _,
                    windows_sys::Win32::Graphics::Dwm::DWMWA_TRANSITIONS_FORCEDISABLED as u32,
                    &on as *const i32 as _,
                    4,
                );
            }
        }
    }
}

pub fn open_path(p: &Path) {
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(p).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(p).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(p).spawn();
}

/// The big centred icon at the top of an alert (a rounded tile, or the app icon when `ico` is None).
fn alert_icon(ui: &mut Ui, pal: &Pal, color: Color32, ico: Option<Ico>) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 66.0), Sense::hover());
    let tile = Rect::from_center_size(r.center(), vec2(56.0, 56.0));
    match ico {
        Some(i) => {
            ui.painter().rect_filled(tile.translate(vec2(0.0, 2.0)), 14.0, Color32::from_black_alpha(if pal.dark { 80 } else { 30 }));
            ui.painter().rect_filled(tile, 16.0, color);
            paint_icon(ui.painter(), tile.center(), 26.0, i, Color32::WHITE);
        }
        None => paint_app_icon(ui.painter(), tile),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum MacBtn {
    Primary,
    Plain,
    Danger,
    DangerOn,
}

/// A full-width rounded button like the ones in a macOS alert.
fn mac_button(ui: &mut Ui, pal: &Pal, text: &str, kind: MacBtn) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
    let (hov, press) = feel(ui, &resp);
    let (bg, fg) = match kind {
        MacBtn::Primary => (pal.accent_fill, Color32::WHITE),
        MacBtn::Plain => (pal.fill, pal.label),
        MacBtn::Danger => (pal.fill, pal.red_text),
        MacBtn::DangerOn => (under_white(pal.red), Color32::WHITE),
    };
    // as on macOS, filled buttons lose their colour while the window is in the background
    let (bg, fg) = if matches!(kind, MacBtn::Primary | MacBtn::DangerOn) && !window_focused() { (pal.fill, pal.secondary) } else { (bg, fg) };
    let bg = mix(mix(bg, if pal.dark { Color32::WHITE } else { Color32::BLACK }, 0.08 * hov), Color32::BLACK, 0.18 * press);
    let t = scale_about(rect.center(), 1.0 - 0.03 * press * anim::shift());
    ui.painter().rect_filled(t * rect, 18.0, bg);
    if !pal.dark && bg != pal.accent_fill {
        ui.painter().rect_stroke(t * rect, 18.0, Stroke::new(1.0, Color32::from_black_alpha(18)), StrokeKind::Inside);
    }
    let galley = ui.painter().layout_no_wrap(text.to_string(), bold(text::BODY), fg);
    let mut txt = egui::Shape::galley(rect.center() - galley.size() / 2.0, galley, fg);
    txt.transform(t);
    ui.painter().add(txt);
    focus_ring(ui, &resp, rect, 18.0, pal.accent);
    label_button(ui, &resp, text);
    resp
}

/// Opens the Windows share sheet for a file; if that is not available, copies the path instead.
pub fn share_path(p: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let wide = |s: &std::ffi::OsStr| s.encode_wide().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let verb = wide("share".as_ref());
        let file = wide(p.as_os_str());
        let r = unsafe {
            windows_sys::Win32::UI::Shell::ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), 1)
        } as isize;
        if r <= 32 {
            copy_to_clipboard(&p.display().to_string());
        }
    }
    #[cfg(not(windows))]
    {
        copy_to_clipboard(&p.display().to_string());
    }
}

pub fn reveal_path(p: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", p.display())).spawn();
    }
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg("-R").arg(p).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(p.parent().unwrap_or(p)).spawn();
}

impl eframe::App for FdmApp {
    #[cfg(feature = "shots")]
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.shot.input(raw);
    }

    /// A minimised main window runs no interface, so it could not open a pop-up: take it, unseen, to the tray.
    #[cfg(windows)]
    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, ShowWindow, SW_HIDE, SW_SHOWNOACTIVATE};
        let hwnd = MAIN_WINDOW.load(AtOrd::Relaxed);
        if hwnd == 0 || self.tray.is_none() || unsafe { IsIconic(hwnd as _) } == 0 {
            return;
        }
        let wanted = {
            let st = self.engine.inner.state.lock();
            st.settings.quick_popup && st.pending.front().is_some_and(|p| p.source == "browser")
        };
        if wanted {
            let cloak = |on: i32| unsafe {
                windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(hwnd as _, 13, &on as *const i32 as _, 4);
            };
            cloak(1);
            unsafe {
                ShowWindow(hwnd as _, SW_SHOWNOACTIVATE);
                ShowWindow(hwnd as _, SW_HIDE);
            }
            cloak(0);
            self.hidden = true;
        }
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        // on Windows the window is see-through and the app paints every opaque part itself
        if self.translucent || cfg!(windows) { [0.0; 4] } else { visuals.panel_fill.to_normalized_gamma_f32() }
    }

    #[cfg(windows)]
    fn on_exit(&mut self) {
        self.engine.save_now();
    }

    #[cfg(not(windows))]
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.engine.save_now();
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        #[cfg(windows)]
        let _frame_timer = crate::drag::FrameTimer::new("ui-frame");
        let ctx = ui.ctx().clone();
        FOCUSED.store(ctx.input(|i| i.focused), AtOrd::Relaxed);
        if self.os_checked.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
            self.os_checked = Some(Instant::now());
            anim::refresh_system_preference();
        }
        #[cfg(feature = "shots")]
        let pop_open = {
            let p = self.pop.lock();
            p.quick.is_some() || p.done.is_some()
        };
        #[cfg(feature = "shots")]
        if !pop_open {
            self.shot.tick(&ctx);
        }
        #[cfg(feature = "shots")]
        self.shot_setup();
        let theme = self.engine.inner.state.lock().settings.theme;
        if self.applied_theme != Some(theme) {
            self.applied_theme = Some(theme);
            ctx.set_theme(match theme {
                1 => egui::ThemePreference::Light,
                2 => egui::ThemePreference::Dark,
                _ => egui::ThemePreference::System,
            });
        }
        let look = {
            let st = self.engine.inner.state.lock();
            anim::set_reduce(st.settings.reduce_motion);
            (st.settings.dark_style, st.settings.accent)
        };
        let mut look_changed = false;
        if self.applied_look != look {
            look_changed = true;
            self.applied_look = look;
            DARK_STYLE.store(look.0, AtOrd::Relaxed);
            ACCENT.store(look.1, AtOrd::Relaxed);
            apply_look(&ctx);
        }
        let dark = ui.visuals().dark_mode;
        if cfg!(windows) && (look_changed || self.last_dark != Some(dark)) {
            let pb = Pal::new(dark, false);
            refresh_vibrancy(frame, dark, pb.bg, pb.label);
        }
        if self.last_dark != Some(dark) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(std::sync::Arc::new(crate::logo::icon_data(64, dark)))));
        }
        self.last_dark = Some(dark);
        let pal = Pal::new(ui.visuals().dark_mode, self.translucent);

        // ---- external events: browser / clipboard requests, focus ----
        let (pending, focus, downloads, settings, queue_paused) = {
            let mut st = self.engine.inner.state.lock();
            // Browser downloads go to the small popup (when it is on); the rest to the full dialog.
            let to_popup = st.settings.quick_popup && st.pending.front().is_some_and(|p| p.source == "browser");
            let pending = if to_popup {
                if self.pop.lock().quick.is_none() { st.pending.pop_front() } else { None }
            } else if self.add.is_none() {
                st.pending.pop_front()
            } else {
                None
            };
            let focus = std::mem::take(&mut st.focus_request);
            (pending, focus, st.downloads.clone(), st.settings.clone(), st.queue_paused)
        };
        if let Some(req) = pending {
            if req.source == "browser" && settings.quick_popup {
                self.open_quick_popup(req);
            } else {
                self.open_add_sheet(Some(req));
            }
        }
        // The small pop-ups are windows of their own; a new download takes over from "Download Complete".
        {
            let mut p = self.pop.lock();
            if p.quick.is_some() {
                p.done = None;
            }
        }
        let pal_popup = Pal::new(ui.visuals().dark_mode, false);
        self.popup_window(&ctx, &pal_popup);

        // ---- text size (in addition to the OS display scale) ----
        let zoom = std::env::var("FDM_ZOOM").ok().and_then(|z| z.parse().ok()).unwrap_or(settings.ui_scale).clamp(0.75, 2.5);
        if (self.applied_zoom - zoom).abs() > 0.001 {
            self.applied_zoom = zoom;
            ctx.set_zoom_factor(zoom);
        }

        // ---- glyph fallback for non-Latin file names ----
        let sheet_needs = self.add.as_ref().is_some_and(|s| needs_fallback(&s.file_name) || needs_fallback(&s.urls));
        if !self.fallback_fonts
            && (sheet_needs || needs_fallback(&self.search) || downloads.iter().any(|d| needs_fallback(&d.file_name)))
        {
            self.fallback_fonts = true;
            load_fallback_fonts(&ctx);
        }

        // ---- completion notices ----
        for d in &downloads {
            let prev = self.prev_status.insert(d.id, d.status).or_else(|| (d.added > self.launched).then_some(Status::Connecting));
            if prev.is_some_and(|p| p != d.status) {
                match d.status {
                    Status::Completed => {
                        self.toast(format!("Downloaded “{}”", d.file_name));
                        // Window is in the tray: tell the user with a small popup that counts down 10 seconds.
                        let (has_quick, has_done) = {
                            let p = self.pop.lock();
                            (p.quick.is_some(), p.done.is_some())
                        };
                        if settings.finish_popup && (self.hidden || has_done) && !has_quick {
                            let path = d.final_path();
                            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(d.total.unwrap_or(0));
                            self.pop.lock().done = Some(DonePopup { error: None, clicked: false, path, name: d.file_name.clone(), size, started: Instant::now(), confirm_delete: false, id: d.id });
                        }
                    }
                    Status::Failed => {
                        self.toast(format!("“{}” failed", d.file_name));
                        // Nobody sees the window in the tray: say so in a small window that takes no focus.
                        if self.hidden && self.pop.lock().quick.is_none() {
                            let error = d.error.clone().unwrap_or_else(|| "Something went wrong.".into());
                            self.pop.lock().done = Some(DonePopup { error: Some(error), clicked: false, path: d.final_path(), name: d.file_name.clone(), size: 0, started: Instant::now(), confirm_delete: false, id: d.id });
                        }
                    }
                    _ => {}
                }
            }
        }

        // ---- closing while downloads run: ask first ----
        let active_count = downloads.iter().filter(|d| d.status.is_active()).count();
        // Started in the background (by the browser helper): stay in the tray, show nothing.
        // The toolkit shows the window once after its first frame: hide it again until that has happened.
        if self.hidden && ctx.input(|i| i.time) < 1.5 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            ctx.request_repaint();
        }
        let close_asked = ctx.input(|i| i.viewport().close_requested()) && !self.allow_close;
        #[cfg(windows)]
        let has_tray = self.tray.is_some();
        #[cfg(not(windows))]
        let has_tray = false;
        if close_asked && has_tray {
            // Closing the window only hides it: downloads keep running in the tray.
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.hidden = true;
        } else if close_asked && active_count > 0 {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.quit_dialog = true;
        }
        // Tell the engine whether anyone is looking, so browser downloads don't need the window.
        let no_popup = {
            let p = self.pop.lock();
            p.quick.is_none() && p.done.is_none()
        };
        HIDDEN_IN_TRAY.store(self.hidden && no_popup, std::sync::atomic::Ordering::Relaxed);
        let looking = !self.hidden && ctx.input(|i| i.focused);
        self.engine.inner.window_active.store(looking, std::sync::atomic::Ordering::Relaxed);
        #[cfg(windows)]
        {
            let mut cmds = vec![];
            if let Some(t) = &mut self.tray {
                let running = downloads.iter().any(|d| d.status.is_active());
                if t.pausing != Some(running) {
                    t.pausing = Some(running);
                    t.toggle.set_text(if running { "Pause all downloads" } else { "Resume all downloads" });
                }
                while let Ok(c) = t.rx.try_recv() {
                    cmds.push(c);
                }
                if self.last_tray_text.elapsed() > Duration::from_secs(2) {
                    self.last_tray_text = Instant::now();
                    let active: Vec<&Download> = downloads.iter().filter(|d| d.status.is_active()).collect();
                    let text = if active.is_empty() {
                        "Fast Download Manager".to_string()
                    } else {
                        let sp: f64 = active.iter().map(|d| d.speed).sum();
                        format!("Fast Download Manager · {} downloading · {}/s", active.len(), fmt_bytes(sp as u64))
                    };
                    let _ = t.icon.set_tooltip(Some(text));
                }
            }
            for c in cmds {
                match c {
                    TrayCmd::Show => {
                        self.hidden = false;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    }
                    TrayCmd::Toggle => {
                        if downloads.iter().any(|d| d.status.is_active()) {
                            self.engine.pause_all();
                        } else {
                            self.engine.resume_all();
                        }
                    }
                    TrayCmd::Quit => {
                        self.allow_close = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
        }
        if self.quit_dialog {
            self.quit_sheet(&ctx, &pal, active_count);
        }
        // ---- requests from other processes ----
        let (quit, notice) = {
            let mut st = self.engine.inner.state.lock();
            (std::mem::take(&mut st.quit_request), st.notice.take())
        };
        if quit {
            self.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if let Some(n) = notice {
            self.toast = Some((n, Instant::now() + Duration::from_secs(6)));
        }
        if focus {
            self.hidden = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }

        // ---- keyboard shortcuts ----
        let typing = ctx.egui_wants_keyboard_input();
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::N)) {
            self.open_add_sheet(None);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, Key::V)) {
            self.open_add_sheet(None);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::O)) {
            self.add_from_file();
        }
        // A text file of links dropped on the window.
        let dropped: Option<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().next().map(|f| f.path().to_path_buf()));
        if let Some(p) = dropped {
            if self.add.is_none() {
                self.add_links_in(&p);
            }
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::Comma)) {
            self.view = View::Settings;
        }
        if self.view != View::Settings && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::F)) {
            ctx.memory_mut(|m| m.request_focus(egui::Id::unique("fdm-search")));
        }
        // Outside Settings the only text field is Search, and a link never belongs there, so Ctrl+V
        // with a link opens the New Download sheet even when Search has the keyboard focus.
        // Backup: if Ctrl+V went down but no paste event came with it, paste the link ourselves.
        let v_down = ctx.input(|i| i.focused) && ctrl_v_down();
        let v_edge = v_down && !self.v_was_down;
        self.v_was_down = v_down;
        let got_paste_event =
            ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_) | egui::Event::PasteImage(_))));
        if v_edge && !got_paste_event && !(typing && self.view == View::Settings && self.add.is_none()) {
            if let Some(link) = clipboard_link() {
                match self.add.as_mut() {
                    None => self.open_add_sheet(Some(AddRequest { url: link, ..Default::default() })),
                    Some(sheet) => {
                        if !sheet.urls.lines().any(|x| x.trim() == link) {
                            if !sheet.urls.trim().is_empty() && !sheet.urls.ends_with('\n') {
                                sheet.urls.push('\n');
                            }
                            sheet.urls.push_str(&link);
                            sheet.last_edit = Instant::now();
                        }
                    }
                }
            }
        }
        if (!typing || self.view != View::Settings) && self.add.is_none() {
            let pasted = ctx.input(|i| {
                i.events.iter().find_map(|e| if let egui::Event::Paste(t) = e { Some(t.clone()) } else { None })
            });
            if let Some(t) = pasted.filter(|t| t.trim().starts_with("http")) {
                self.open_add_sheet(Some(AddRequest { url: t.trim().to_string(), ..Default::default() }));
            }
        }

        let mut actions: Vec<Action> = vec![];
        // Only a text field keeps these keys: a button reached with Tab must not swallow Delete or Ctrl+A.
        self.list_keys(&ctx, ctx.text_edit_focused(), &mut actions);
        let any_active = downloads.iter().any(|d| d.status.is_active());

        // ---- speed history (for the graph) ----
        if self.last_sample.elapsed() >= Duration::from_secs(1) {
            self.last_sample = Instant::now();
            let total: f64 = downloads.iter().filter(|d| d.status.is_active()).map(|d| d.speed).sum();
            self.speed_hist.push(total as f32);
            if self.speed_hist.len() > 60 {
                self.speed_hist.remove(0);
            }
        }
        if downloads.iter().any(|d| d.status.is_active()) {
            ctx.request_repaint_after(Duration::from_millis(1000));
        }
        // ---- overall progress on the taskbar button ----
        #[cfg(windows)]
        if !self.hidden {
            let hwnd = MAIN_WINDOW.load(AtOrd::Relaxed);
            if hwnd != 0 {
                let bar = self.taskbar.get_or_insert_with(crate::platform::TaskbarProgress::new);
                if let Some(bar) = bar {
                    let running: Vec<&Download> = downloads.iter().filter(|d| d.status.is_active()).collect();
                    let (done, all) = running.iter().filter_map(|d| d.total.map(|t| (d.shown(), t))).fold((0u64, 0u64), |a, b| (a.0 + b.0, a.1 + b.1));
                    let show = if running.is_empty() {
                        crate::platform::Progress::None
                    } else if all == 0 {
                        crate::platform::Progress::Busy
                    } else {
                        crate::platform::Progress::Part((done as f64 * 1000.0 / all as f64) as u16)
                    };
                    bar.set(hwnd, show);
                }
            }
        }

        // A pop-up window shares this layer's name and with it any scale set on it: never draw this window scaled.
        ctx.set_transform_layer(ui.layer_id(), TSTransform::IDENTITY);

        // ---- sidebar ----
        // A full-height sidebar flush with the window edges, a hairline against the content.
        let corner = window_corner(&ctx);
        #[cfg(windows)]
        let side_fill = self.sidebar_fill(&ctx, &pal, &settings, corner as f32);
        #[cfg(not(windows))]
        let side_fill = Pal::new(pal.dark, false).sidebar;
        let hairline = Stroke::new(1.0, if pal.dark { alpha(Color32::BLACK, 0.55) } else { alpha(Color32::BLACK, 0.10) });
        let side = egui::Panel::left("sidebar")
            .exact_size(SIDEBAR_W)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(side_fill).corner_radius(CornerRadius { nw: corner, sw: corner, ne: 0, se: 0 }).inner_margin(Margin { left: 10, right: 10, top: 14, bottom: 10 }))
            .show(ui, |ui| {
                self.sidebar(ui, &pal, &downloads, &settings)
            })
            .response
            .rect;
        ui.ctx().layer_painter(ui.layer_id()).vline(side.right() - 0.5, side.y_range(), hairline);

        let win_buttons = cfg!(windows) && settings.window_buttons == 1;

        // ---- inspector (slides in from the right) ----
        self.selected.retain(|id| downloads.iter().any(|d| d.id == *id));
        let sel = match self.selected[..] {
            [id] => downloads.iter().find(|d| d.id == id),
            _ => None,
        };
        if let Some(d) = sel {
            self.details_id = Some(d.id);
        }
        let showing = self.view != View::Settings && sel.is_some();
        let k = anim::tween(&ctx, egui::Id::unique("fdm-details"), showing as u8 as f32, moving(0.38), SHEET);
        if self.view != View::Settings && k > 0.02 {
            if let Some(d) = self.details_id.and_then(|id| downloads.iter().find(|d| d.id == id)) {
                egui::Panel::right("details")
                    .exact_size(INSPECTOR_W * k)
                    .resizable(false)
                    .show_separator_line(false)
                    .frame(
                        egui::Frame::new()
                            .fill(if pal.dark { pal.card } else { Color32::WHITE })
                            .corner_radius(CornerRadius { nw: 0, sw: 0, ne: corner, se: corner })
                            .multiply_with_opacity(k)
                            .inner_margin(Margin { left: 14, right: 14, top: if win_buttons { 56 } else { 14 }, bottom: 12 }),
                    )
                    .show(ui, |ui| {
                        ui.multiply_opacity(k);
                        details(ui, &pal, d, &mut actions)
                    });
            }
        }

        // ---- main content ----
        egui::CentralPanel::default()
            // the content pane is opaque and carries the right-hand corners (unless the details pane does)
            .frame(egui::Frame::new().fill(pal.bg).corner_radius(CornerRadius { nw: 0, sw: 0, ne: if k > 0.02 { 0 } else { corner }, se: if k > 0.02 { 0 } else { corner } }).inner_margin(Margin { left: space::XL as i8, right: (space::XL - GUTTER) as i8, top: (space::BAND_CENTRE - 18.0) as i8, bottom: 0 }))
            .show(ui, |ui| {
                // The toolbar is the title bar. It floats: the page scrolls under its glass.
                let top = ui.max_rect().top() - (space::BAND_CENTRE - 18.0);
                let band = Rect::from_min_max(pos2(ui.max_rect().left() - space::XL, top), pos2(ui.max_rect().right() + space::XL - GUTTER, top + space::BAND));
                let corner_ne = if k > 0.02 { 0 } else { corner };
                // Switching pages cross-fades with a small rise.
                let page = anim::appear(ui.ctx(), egui::Id::unique(("fdm-page", self.view.title())), 0.18, STANDARD);
                ui.multiply_opacity(page);
                // the content fades in after the window is maximised or restored
                #[cfg(windows)]
                {
                    let k = crate::drag::settling();
                    if k < 1.0 {
                        ui.multiply_opacity(0.35 + 0.65 * k);
                        ui.ctx().request_repaint();
                    }
                }
                ui.add_space(10.0 * (1.0 - page) * anim::shift());
                if self.view == View::Settings {
                    self.settings_page(ui, &pal, settings, band, corner_ne);
                } else {
                    // Room for the Windows buttons when nothing else is in that corner.
                    let reserve = if win_buttons && k <= 0.02 { 138.0 - 20.0 + 8.0 } else { 0.0 };
                    let content = ui.available_rect_before_wrap();
                    let page_rect = Rect::from_min_max(pos2(content.left(), band.top()), content.max);
                    let mut under = ui.new_child(egui::UiBuilder::new().max_rect(page_rect));
                    under.set_clip_rect(Rect::from_min_max(band.min, pos2(band.right(), content.bottom())));
                    self.list(&mut under, &pal, &downloads, &settings, &mut actions);
                    toolbar_glass(ui, &pal, band, corner_ne);
                    self.header(ui, &pal, &downloads, queue_paused, reserve + GUTTER);
                }
            });

        #[cfg(windows)]
        if win_buttons {
            caption_buttons(&ctx, &pal);
        } else {
            crate::drag::set_max_button(None);
        }

        if self.net_guide {
            self.network_guide_window(&ctx);
        }

        // ---- sheets ----
        self.add_sheet(&ctx, &pal);
        self.confirm_dialog(&ctx, &pal, &downloads);
        self.clear_downloads_dialog(&ctx, &pal, &downloads);

        // ---- toast ----
        if let Some((msg, at)) = &self.toast {
            if at.elapsed() < Duration::from_secs(4) {
                let left = 4.0 - at.elapsed().as_secs_f32();
                let inn = anim::appear(&ctx, egui::Id::unique(("toast-in", msg)), 0.4, SHEET);
                let a = inn * (left / 0.25).min(1.0);
                let dy = 18.0 - 22.0 * (1.0 - a) * anim::shift();
                // A pane of glass like the menus, with a symbol that says what kind of news it is.
                let low = msg.to_lowercase();
                let mark = if low.starts_with("downloaded") || low.contains("copied") || low.starts_with("added") {
                    Some((Ico::Check, pal.green_text))
                } else if low.contains("fail") || low.contains("couldn't") || low.contains("could not") || low.starts_with("no ") {
                    Some((Ico::Warn, pal.orange_text))
                } else {
                    None
                };
                egui::Area::new(egui::Id::unique("toast")).order(egui::Order::Tooltip).fade_in(false).interactable(false).anchor(Align2::CENTER_TOP, vec2(SIDEBAR_W / 2.0, dy)).show(&ctx, |ui| {
                    ui.multiply_opacity(a);
                    let under = ui.painter().with_clip_rect(Rect::EVERYTHING);
                    let slot = under.add(egui::Shape::Noop);
                    let inner = egui::Frame::new().inner_margin(Margin::symmetric(16, 9)).show(ui, |ui| {
                        ui.set_max_width(460.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if let Some((ico, col)) = mark {
                                let (r, _) = ui.allocate_exact_size(vec2(16.0, 18.0), Sense::hover());
                                paint_icon(ui.painter(), r.center(), 15.0, ico, col);
                            }
                            ui.add(egui::Label::new(egui::RichText::new(msg).font(regular(text::BODY)).color(pal.label)).wrap());
                        });
                    });
                    let r = inner.response.rect;
                    let round = (r.height() / 2.0).min(18.0) as u8;
                    pane_shadow(&under, r, round, pal.dark, &popup::MENU);
                    under.set(slot, glass_shape(&pal, Pane::Menu, r, CornerRadius::same(round), a));
                });
                if left < 0.3 {
                    ctx.request_repaint();
                } else {
                    ctx.request_repaint_after(Duration::from_secs_f32(left - 0.25));
                }
            } else {
                self.toast = None;
            }
        }

        // ---- apply actions ----
        for a in actions {
            match a {
                Action::Start(id) => self.engine.start(id),
                Action::Pause(id) => self.engine.pause(id),
                Action::Enqueue(id) => self.engine.enqueue(id),
                Action::Restart(id) => self.engine.restart(id),
                Action::Remove(ids) => {
                    // Nothing on disk is lost for finished or untouched ones, so those go at once.
                    if downloads.iter().any(|d| ids.contains(&d.id) && d.has_partial()) {
                        self.confirm = Some(Confirm { ids, delete: false });
                    } else {
                        self.forget(&ids, false);
                    }
                }
                Action::Delete(ids) => self.confirm = Some(Confirm { ids, delete: true }),
                Action::Sort(by) => self.change_sort(Some(by)),
                Action::ReverseSort => self.change_sort(None),
                Action::Open(p) => open_path(&p),
                Action::Reveal(p) => reveal_path(&p),
                Action::Select(id, ctrl, shift) => self.click_row(id, ctrl, shift),
                Action::CopyUrl(u) => {
                    ctx.copy_text(u);
                    self.toast("Link copied");
                }
                Action::Limit(id, l) => self.engine.set_download_limit(id, l),
            }
        }

        if any_active || self.last_frame_active {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        self.last_frame_active = any_active;
        self.last_downloads = downloads;
    }
}

impl FdmApp {
    fn sidebar(&mut self, ui: &mut Ui, pal: &Pal, downloads: &[Download], settings: &Settings) {
        // Window controls sit inside the sidebar, like a macOS window.
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
        drag_area(ui, bar.expand2(vec2(10.0, 8.0)), "fdm-drag-side");
        #[cfg(windows)]
        if settings.window_buttons == 0 {
            traffic_lights(ui, pal, {
                let window = ui.ctx().content_rect();
                pos2(window.left() + space::XL, window.top() + space::BAND_CENTRE)
            });
        }
        // The app title: under the traffic lights, or in their row when Windows buttons are used.
        // No app name here: macOS sidebars have none, and it competed with the page title.
        ui.add_space(8.0);
        // The selection pill is painted underneath the items, and glides between them.
        let painter = ui.painter().clone();
        let slot = painter.add(egui::Shape::Noop);
        self.side_target = None;
        let footer = egui::Panel::bottom("sidebar-footer")
            .frame(egui::Frame::NONE)
            .resizable(false)
            .show_separator_line(false)
            .show(ui, |ui| self.sidebar_footer(ui, pal, downloads, settings))
            .response
            .rect;
        // no edge fade: it paints a solid band, which shows as a box on the see-through sidebar
        ui.spacing_mut().scroll.fade.strength = 0.0;
        // twelve rows and two headings: close the rows up before any of them drops out of sight
        let row = ((footer.top() - ui.cursor().top() - 64.0) / 12.0 - 1.0).clamp(21.0, 30.0).floor();
        ui.data_mut(|d| d.insert_temp(egui::Id::unique("fdm-side-row"), row));
        let list = egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.sidebar_lists(ui, pal, downloads)).inner_rect;
        let Some(target) = self.side_target else { return };
        if self.side_view != self.view {
            self.side_view = self.view;
            self.side_from = self.side_drawn.map_or(0.0, |r| r.top() - target.top());
        }
        let p = anim::appear(ui.ctx(), egui::Id::unique(("fdm-side", self.view.title())), moving(0.22), SHEET);
        let pill = target.translate(vec2(0.0, self.side_from * (1.0 - p)));
        self.side_drawn = Some(pill);
        let shape = egui::Shape::rect_filled(pill, radius::SIDEBAR, pal.select);
        if p >= 1.0 && self.view != View::Settings {
            painter.with_clip_rect(list).set(slot, shape);
        } else {
            painter.set(slot, shape);
        }
    }

    /// Draws the blurred wallpaper where the sidebar is on screen, under a tint. Solid when the window is in the
    /// background, when switched off, with transparency effects off or in high contrast.
    #[cfg(windows)]
    /// Lay the live blur under the sidebar, and say how the sidebar should be filled over it.
    #[cfg(windows)]
    fn sidebar_fill(&mut self, ctx: &egui::Context, pal: &Pal, settings: &Settings, corner: f32) -> Color32 {
        let solid = Pal::new(pal.dark, false).sidebar.to_opaque();
        let hwnd = MAIN_WINDOW.load(AtOrd::Relaxed);
        if hwnd == 0 {
            return solid;
        }
        if self.backdrop.is_none() {
            crate::backdrop::prepare(hwnd as _, true);
            self.backdrop = Some(crate::backdrop::Backdrop::new(hwnd as _).ok());
        }
        let Some(Some(b)) = &self.backdrop else { return solid };
        // As on macOS, a window in the background turns solid.
        let on = settings.sidebar_blur && blur_allowed() && ctx.input(|i| i.focused);
        b.set_under([pal.bg.r(), pal.bg.g(), pal.bg.b()]);
        let ppp = ctx.pixels_per_point();
        let height = ctx.content_rect().height() * ppp;
        b.layout(if on { SIDEBAR_W * ppp } else { 0.0 }, height, corner * ppp);
        if !on {
            return solid;
        }
        if pal.dark { Color32::from_rgba_unmultiplied(30, 30, 34, 208) } else { Color32::from_rgba_unmultiplied(244, 244, 248, 210) }
    }

    fn sidebar_lists(&mut self, ui: &mut Ui, pal: &Pal, downloads: &[Download]) {
        ui.spacing_mut().item_spacing.y = 1.0;
        let count = |v: View| downloads.iter().filter(|d| v.matches(d)).count();
        let section = |ui: &mut Ui, t: &str| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(egui::RichText::new(t).font(bold(text::FOOTNOTE)).color(pal.secondary));
            });
            ui.add_space(3.0);
        };

        section(ui, "Library");
        for (v, ico, col) in [
            (View::All, Ico::DownCircle, pal.accent),
            (View::Active, Ico::Down, pal.green),
            (View::Queued, Ico::List, pal.orange),
            (View::Completed, Ico::Clock, Color32::from_rgb(142, 110, 230)),
            (View::Unfinished, Ico::Warn, pal.red),
        ] {
            let n = count(v);
            if self.side_item(ui, pal, v.title(), (ico, col), n, self.view == v).clicked() {
                self.view = v;
            }
        }
        ui.add_space(10.0);
        section(ui, "Categories");
        for c in Category::ALL {
            let n = count(View::Cat(c));
            if self.side_item(ui, pal, c.name(), (cat_icon(c), cat_color(c)), n, self.view == View::Cat(c)).clicked() {
                self.view = View::Cat(c);
            }
        }
        ui.data_mut(|d| d.remove::<f32>(egui::Id::unique("fdm-side-row")));
    }

    fn sidebar_footer(&mut self, ui: &mut Ui, pal: &Pal, downloads: &[Download], settings: &Settings) {
        ui.add_space(6.0);
        // in a short window the categories matter more than these two lines
        if ui.ctx().content_rect().height() >= 540.0 {
            if settings.bond_networks {
                let speeds = self.engine.inner.state.lock().net_speeds.clone();
                for (name, sp) in speeds.iter().filter(|(n, _)| settings.networks.contains(n)) {
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!("{name}  {}/s", fmt_bytes(*sp as u64))).font(regular(text::CALLOUT)).color(pal.secondary),
                            )
                            .truncate(),
                        );
                    });
                }
            }
            let speed: f64 = downloads.iter().filter(|d| d.status.is_active()).map(|d| d.speed).sum();
            let running = downloads.iter().any(|d| d.status.is_active());
            let txt = if speed > 0.0 { format!("{}/s", fmt_bytes(speed as u64)) } else if running { "Starting…".into() } else { "Idle".into() };
            let t = if settings.speed_limit_kib > 0 {
                format!("Limited to {}/s", fmt_bytes(settings.speed_limit_kib * 1024))
            } else {
                "No speed limit".into()
            };
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
            let p = ui.painter();
            p.hline(r.left() + 8.0..=r.right() - 8.0, r.top(), Stroke::new(1.0, alpha(pal.label, if pal.dark { 0.09 } else { 0.08 })));
            let dot = pos2(r.left() + 18.0, r.top() + 25.0);
            p.circle_filled(dot, 11.0, alpha(if running { pal.accent } else { pal.label }, if running { 0.18 } else { 0.07 }));
            paint_icon(p, dot, 12.0, Ico::Down, if running { pal.accent } else { pal.secondary });
            p.text(pos2(r.left() + 36.0, r.top() + 17.0), Align2::LEFT_CENTER, txt, bold(text::BODY), pal.label);
            p.text(pos2(r.left() + 36.0, r.top() + 33.0), Align2::LEFT_CENTER, t, regular(text::FOOTNOTE), pal.secondary);
        }
        ui.add_space(4.0);
        if self
            .side_item(ui, pal, "Settings", (Ico::Gear, pal.accent), 0, self.view == View::Settings)
            .clicked()
        {
            self.view = View::Settings;
        }
    }

    fn side_item(&mut self, ui: &mut Ui, pal: &Pal, text: &str, ico: (Ico, Color32), count: usize, selected: bool) -> Response {
        let w = ui.available_width();
        let h = ui.data(|d| d.get_temp::<f32>(egui::Id::unique("fdm-side-row"))).unwrap_or(30.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
        let (hov, _) = feel(ui, &resp);
        if selected {
            self.side_target = Some(rect);
        }
        // White text only where the blue highlight actually is, also while it glides.
        let lit = self.side_drawn.map_or(selected, |r| (r.center().y - rect.center().y).abs() < 15.0);
        let p = ui.painter();
        if !selected {
            p.rect_filled(rect, radius::SIDEBAR, alpha(pal.label, 0.06 * hov));
        }
        let col = if lit { pal.on_select } else { pal.label };
        let white = lit && pal.on_select == Color32::WHITE;
        paint_icon(p, pos2(rect.left() + 18.0, rect.center().y), 16.0, ico.0, if white { Color32::WHITE } else { pal.accent });
        p.text(pos2(rect.left() + 36.0, rect.center().y), Align2::LEFT_CENTER, text, regular(text::BODY), col);
        if count > 0 {
            let fg = if white { Color32::WHITE } else { pal.secondary };
            let g = p.layout_no_wrap(count.to_string(), bold(text::FOOTNOTE), fg);
            let bw = (g.size().x + 12.0).max(20.0);
            let badge = Rect::from_min_size(pos2(rect.right() - 6.0 - bw, rect.center().y - 9.0), vec2(bw, 18.0));
            p.rect_filled(badge, 9.0, if white { Color32::from_white_alpha(55) } else { alpha(pal.label, if pal.dark { 0.10 } else { 0.07 }) });
            p.galley(badge.center() - g.size() / 2.0, g, fg);
        }
        focus_ring(ui, &resp, rect, radius::SIDEBAR, pal.accent);
        if resp.gained_focus() {
            resp.scroll_to_me(None);
        }
        let label = if count > 0 { format!("{text}, {count}") } else { text.to_string() };
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, selected, &label));
        resp
    }

    /// A unified toolbar, as in Finder: it is the window's title bar, with the page title in it.
    fn header(&mut self, ui: &mut Ui, pal: &Pal, downloads: &[Download], queue_paused: bool, reserve: f32) {
        let w = ui.available_width() - reserve;
        let n = downloads.iter().filter(|d| self.view.matches(d)).count();
        let active = downloads.iter().filter(|d| d.status.is_active()).count();
        let mut count = format!("{n} {}", if n == 1 { "item" } else { "items" });
        if active > 0 {
            count.push_str(&format!(" · {active} downloading"));
        }
        let dark = ui.visuals().dark_mode;
        let running = downloads.iter().any(|d| d.status.is_active());
        let pop = pal.pop;
        let (band, _) = ui.allocate_exact_size(vec2(w, 36.0), Sense::hover());
        // the title keeps its own width, so it is not cut off when the details pane narrows the page
        let natural = |t: &str, f: FontId| ui.painter().layout_no_wrap(t.to_string(), f, pal.label).size().x;
        let title_w = (natural(self.view.title(), display(text::PAGE)).max(natural(&count, regular(text::FOOTNOTE))) + 14.0).min(180.0);
        let title = elided(ui, self.view.title(), display(text::PAGE), pal.label, title_w - 8.0);
        let sub = elided(ui, &count, regular(text::FOOTNOTE), pal.secondary, title_w - 8.0);
        ui.painter().galley(pos2(band.left(), band.center().y - 18.0), title, pal.label);
        ui.painter().galley(pos2(band.left(), band.center().y + 5.0), sub, pal.secondary);
        let room = w - title_w;
        // Search gives way first; if the tools still don't fit (details pane open in a small window), the least
        // needed ones are left out rather than drawn over the title.
        let tools: usize = if self.view == View::Completed { 3 } else { 5 };
        let need = 40.0 * tools as f32 + 2.0 * space::S;
        // tighten in this order: the search field, then the Add button's label, then tools move into a "more" menu
        let full_add = room - 112.0 - 110.0 - need >= 0.0;
        let add_w = if full_add { 112.0 } else { 64.0 };
        let search_w = (room - add_w - need).clamp(90.0, 220.0);
        let fit = (((room - add_w - search_w - 2.0 * space::S) / 40.0).max(0.0) as usize).min(tools);
        let shown = if fit < tools { fit.saturating_sub(1) } else { tools };
        // a hairline appears once the list has been scrolled under the band
        if ui.data(|d| d.get_temp::<bool>(egui::Id::unique("fdm-scrolled"))).unwrap_or(false) {
            ui.painter().hline(band.left() - 20.0..=band.right() + 20.0 + reserve, band.bottom() + 7.0, Stroke::new(1.0, pal.separator));
        }
        let controls = Rect::from_min_max(pos2(band.left() + title_w, band.top()), band.max);
        ui.scope_builder(egui::UiBuilder::new().max_rect(controls).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = space::S;
            // Finder-style: search on the far right, Add beside it, and the tool group centred in what is left.
            self.search_pill(ui, pal, search_w);
            let label = if full_add { "+  Add" } else { "+" };
            let (main, arrow) = split_add(ui, pal, label);
            if main {
                self.open_add_sheet(None);
            }
            let mut pick = 0;
            egui::Popup::menu(&arrow).align(egui::RectAlign::BOTTOM_END).frame(menu_frame(ui.ctx())).show(|ui| {
                menu_anim(ui);
                ui.set_min_width(250.0);
                ui.set_max_width(250.0);
                ui.spacing_mut().item_spacing.y = 1.0;
                if menu_row(ui, pal, "Paste link", "Ctrl V") {
                    pick = 1;
                }
                if menu_row(ui, pal, "Add multiple links…", "Ctrl Shift V") {
                    pick = 2;
                }
                ui.separator();
                if menu_row(ui, pal, "Add from file…", "Ctrl O") {
                    pick = 3;
                }
            });
            match pick {
                1 => self.open_add_sheet(Some(AddRequest { url: clipboard_link().unwrap_or_default(), ..Default::default() })),
                2 => self.open_add_sheet(None),
                3 => self.add_from_file(),
                _ => {}
            }
            let completed = self.view == View::Completed;
            // how many of: play, queue, trash, clear, light / dark
            let gw = fit as f32 * 40.0;
            let base = if completed { 0 } else { 2 };
            ui.add_space(((ui.available_width() - gw) / 2.0).max(0.0));
            ui.allocate_ui_with_layout(vec2(gw, 34.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if !completed && shown > 0 {
                    // one play / pause button: the icon swaps with the state
                    let t = anim::tween(ui.ctx(), egui::Id::unique("fdm-pp"), running as u8 as f32, 0.28, STANDARD);
                    let tip = if running { "Pause all" } else { "Resume all" };
                    let r = tool_btn(ui, pal, tip, false, move |p, c, s, col| {
                        paint_icon(p, c, s * (0.7 + 0.3 * t), Ico::Pause, alpha(col, t));
                        paint_icon(p, c, s * (1.0 - 0.3 * t), Ico::Play, alpha(col, 1.0 - t));
                    });
                    if r.clicked() {
                        if running {
                            self.engine.pause_all();
                        } else {
                            self.engine.resume_all();
                        }
                    }
                    let qt = if queue_paused { "Start the queue" } else { "Stop the queue" };
                    if shown > 1 && tool_btn(ui, pal, qt, !queue_paused, |p, c, s, col| paint_icon(p, c, s, Ico::List, col)).clicked() {
                        let mut st = self.engine.inner.state.lock();
                        st.queue_paused = !st.queue_paused;
                    }
                }
                // acts on the selected downloads only
                let picked = self.selected.clone();
                if shown > base {
                    let trash = ui
                        .add_enabled_ui(!picked.is_empty(), |ui| {
                            let tip = if picked.is_empty() { "Select downloads to delete them" } else { "Delete selected downloads… (Del)" };
                            tool_btn(ui, pal, tip, false, |p, c, s, col| paint_icon(p, c, s, Ico::Trash, col))
                        })
                        .inner;
                    if trash.clicked() {
                        self.confirm = Some(Confirm { ids: picked.clone(), delete: true });
                    }
                }
                if shown > base + 1 && tool_btn(ui, pal, "Clear finished downloads…", false, |p, c, s, col| paint_icon(p, c, s, Ico::Clear, col)).clicked() {
                    self.clear_dialog = Some(false);
                }
                if shown > base + 2 {
                    let tip = if dark { "Switch to light mode" } else { "Switch to dark mode" };
                    let r = tool_btn(ui, pal, tip, false, move |p, c, s, col| {
                        if dark {
                            paint_icon(p, c, s, Ico::Sun, col);
                        } else {
                            paint_icon(p, c, s, Ico::Moon, col);
                        }
                    });
                    if r.clicked() {
                        let mut st = self.engine.inner.state.lock();
                        st.settings.theme = if dark { 1 } else { 2 };
                        st.mark_dirty();
                    }
                }
                // whatever does not fit stays reachable here
                if shown < tools && fit > 0 {
                    let more = tool_btn(ui, pal, "More", false, |p, c, s, col| paint_icon(p, c, s, Ico::Ellipsis, col));
                    let mut pick = None;
                    egui::Popup::menu(&more).align(egui::RectAlign::BOTTOM_END).frame(menu_frame(ui.ctx())).show(|ui| {
                        menu_anim(ui);
                        ui.set_min_width(240.0);
                        ui.set_max_width(240.0);
                        ui.spacing_mut().item_spacing.y = 1.0;
                        let names: &[&str] = if completed {
                            &["Delete selected…", "Clear finished…", "Light / dark mode"]
                        } else {
                            &["Pause or resume all", "Start or stop the queue", "Delete selected…", "Clear finished…", "Light / dark mode"]
                        };
                        for (i, name) in names.iter().enumerate().skip(shown) {
                            if menu_row(ui, pal, name, "") {
                                pick = Some(i + if completed { 2 } else { 0 });
                            }
                        }
                    });
                    match pick {
                        Some(0) if running => self.engine.pause_all(),
                        Some(0) => self.engine.resume_all(),
                        Some(1) => {
                            let mut st = self.engine.inner.state.lock();
                            st.queue_paused = !st.queue_paused;
                        }
                        Some(2) if !picked.is_empty() => self.confirm = Some(Confirm { ids: picked.clone(), delete: true }),
                        Some(3) => self.clear_dialog = Some(false),
                        Some(4) => {
                            let mut st = self.engine.inner.state.lock();
                            st.settings.theme = if dark { 1 } else { 2 };
                            st.mark_dirty();
                        }
                        _ => {}
                    }
                }
            });
        });
    }
    /// Floating speed, network and active-download cards above the list.
    fn dash(&mut self, ui: &mut Ui, pal: &Pal, downloads: &[Download], settings: &Settings) {
        if !matches!(self.view, View::All | View::Active) || !self.search.is_empty() {
            return;
        }
        let active: Vec<&Download> = downloads.iter().filter(|d| d.status.is_active()).collect();
        // Keep the speed and network cards visible whenever something is downloading,
        // combining is on, or there are at least two connections that could be combined.
        // Look the adapters up on a background thread: asking Windows can take a moment,
        // and doing it on the UI thread shows up as a stutter.
        if let Some(rx) = &self.adapters_rx {
            if let Ok((v, def)) = rx.try_recv() {
                self.adapters.1 = v;
                self.default_ip = def;
                self.adapters_rx = None;
            }
        }
        if self.adapters_rx.is_none() && self.adapters.0.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
            self.adapters.0 = Some(Instant::now());
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send((crate::net::adapters(), crate::net::default_route_ip()));
            });
            self.adapters_rx = Some(rx);
            ui.ctx().request_repaint_after(Duration::from_millis(300));
        }
        let can_combine = self.adapters.1.len() >= 2;
        if !active.is_empty() {
            self.dash_seen = Some(Instant::now());
        }
        let lingering = self.dash_seen.is_some_and(|t| t.elapsed() < Duration::from_secs(5));
        // The top tiles stay put, whatever the Combine switch says.
        let _ = (lingering, can_combine);
        let total: f64 = active.iter().map(|d| d.speed).sum();
        let bonded = settings.bond_networks;
        // Two fixed tiles when combining is on: Wi-Fi and a phone / second connection.
        let speeds = if bonded { self.engine.inner.state.lock().net_speeds.clone() } else { vec![] };
        let is_wifi = |n: &str| {
            let l = n.to_lowercase();
            l.contains("wi-fi") || l.contains("wifi") || l.contains("wlan") || l.contains("wireless") || l == "en0"
        };
        let wifi = self.adapters.1.iter().find(|a| is_wifi(&a.name)).cloned();
        let mobile = self.adapters.1.iter().find(|a| !is_wifi(&a.name)).cloned();
        // Video and audio downloads (yt-dlp) run on one connection, the system default;
        // show that traffic on the network it really uses.
        let media_speed: f64 = active.iter().filter(|d| d.media.is_some()).map(|d| d.speed).sum();
        let default_ip = self.default_ip;
        let media_on = |a: &Option<crate::net::NetAdapter>| -> bool {
            media_speed > 0.0 && a.as_ref().is_some_and(|a| Some(a.ip) == default_ip)
        };
        let speed_of = |a: &Option<crate::net::NetAdapter>| -> f64 {
            let own = a.as_ref().and_then(|a| speeds.iter().find(|(n, _)| *n == a.name).map(|x| x.1)).unwrap_or(0.0);
            // With Combine off, ordinary downloads also run on the default connection.
            let plain = if !bonded && a.as_ref().is_some_and(|a| Some(a.ip) == default_ip) {
                active.iter().filter(|d| d.media.is_none()).map(|d| d.speed).sum::<f64>()
            } else {
                0.0
            };
            own + plain + if media_on(a) { media_speed } else { 0.0 }
        };
        let tiles = [
            ("Wi-Fi".to_string(), Ico::Wifi, pal.accent, wifi.clone(), speed_of(&wifi)),
            (
                match &mobile {
                    Some(m) if m.name.to_lowercase().contains("ethernet") || m.name.to_lowercase().contains("lan") => "iPhone / Mobile".to_string(),
                    Some(m) => m.name.clone(),
                    None => "iPhone / Mobile".to_string(),
                },
                Ico::Phone,
                pal.green,
                mobile.clone(),
                speed_of(&mobile),
            ),
        ];
        let selected: Vec<String> = settings.networks.clone();
        let live = tiles.iter().filter(|t| t.4 > 1.0).count();
        let w = ui.available_width() - 3.0;
        let h1 = 122.0;
        let (rect, _) = ui.allocate_exact_size(vec2(w, h1), Sense::hover());
        let left_w = (w * 0.38).floor().clamp(130.0, 280.0);
        let left = Rect::from_min_size(rect.min, vec2(left_w, h1));
        let right = Rect::from_min_max(pos2(left.right(), rect.top()), rect.max);
        let p = ui.painter().clone();
        card(&p, rect, pal);
        p.line_segment([pos2(left.right(), rect.top() + 16.0), pos2(left.right(), rect.bottom() - 16.0)], Stroke::new(1.0, pal.separator));

        // ---- speed ----
        let title = if live >= 2 { "Combined speed" } else { "Speed" };
        let g = p.layout_no_wrap(title.to_string(), bold(text::CALLOUT), pal.secondary);
        let tw = g.size().x;
        p.galley(pos2(left.left() + 18.0, left.top() + 14.0), g, pal.secondary);
        if live >= 2 {
            paint_combined(ui.ctx(), &p, pos2(left.left() + 18.0 + tw + 10.0, left.top() + 21.0), pal.accent, false);
        }
        // how many are running and when they will all be done
        if !active.is_empty() {
            let left_bytes: u64 = active.iter().filter_map(|d| d.total.map(|t| t.saturating_sub(d.shown()))).sum();
            let known = active.iter().all(|d| d.total.is_some());
            let mut note = format!("{} active", active.len());
            if known && total >= 1.0 {
                note.push_str(&format!(" · {}", fmt_eta((left_bytes as f64 / total) as u64)));
            }
            let room = left.right() - 14.0 - (left.left() + 18.0 + tw + if live >= 2 { 44.0 } else { 10.0 });
            if room > 60.0 {
                let g = elided(ui, &note, regular(text::FOOTNOTE), pal.secondary, room);
                p.galley(pos2(left.right() - 14.0 - g.size().x, left.top() + 15.0), g, pal.secondary);
            }
        }
        let (num, unit) = {
            let s = fmt_bytes(total as u64);
            match s.rsplit_once(' ') {
                Some((n, u)) => (n.to_string(), format!("{u}/s")),
                None => (s, "/s".into()),
            }
        };
        let g = p.layout_no_wrap(num, display(32.0), pal.label);
        let nw = g.size().x;
        p.galley(pos2(left.left() + 18.0, left.top() + 32.0), g, pal.label);
        p.text(pos2(left.left() + 18.0 + nw + 5.0, left.top() + 58.0), Align2::LEFT_CENTER, unit, regular(text::CALLOUT), pal.secondary);
        // sparkline of the last 60 seconds
        let gr = Rect::from_min_max(pos2(left.left() + 18.0, left.top() + 78.0), pos2(left.right() - 18.0, left.bottom() - 14.0));
        if gr.width() > 20.0 {
            // the base line is always there, so an idle card does not look unfinished
            p.hline(gr.x_range(), gr.bottom(), Stroke::new(1.0, alpha(pal.label, if pal.dark { 0.10 } else { 0.08 })));
            let peak = self.speed_hist.iter().cloned().fold(0.0_f32, f32::max);
            if self.speed_hist.len() >= 2 && peak > 0.0 {
                let max = peak.max(1.0) * 1.15;
                let n = self.speed_hist.len();
                let pts: Vec<Pos2> = self
                    .speed_hist
                    .iter()
                    .enumerate()
                    .map(|(i, v)| pos2(gr.right() - gr.width() * (n - 1 - i) as f32 / 59.0, gr.bottom() - (gr.height() - 2.0) * (v / max).clamp(0.0, 1.0)))
                    .collect();
                // a soft fill under the line, fading to nothing at the base
                let mut mesh = egui::Mesh::default();
                for q in &pts {
                    let t = ((gr.bottom() - q.y) / gr.height()).clamp(0.0, 1.0);
                    mesh.colored_vertex(*q, alpha(pal.accent, 0.10 + 0.22 * t));
                    mesh.colored_vertex(pos2(q.x, gr.bottom()), alpha(pal.accent, 0.0));
                }
                for i in 0..pts.len() as u32 - 1 {
                    mesh.add_triangle(2 * i, 2 * i + 1, 2 * i + 2);
                    mesh.add_triangle(2 * i + 1, 2 * i + 2, 2 * i + 3);
                }
                p.add(egui::Shape::mesh(mesh));
                p.add(egui::Shape::line(pts.clone(), Stroke::new(2.0, pal.accent)));
                if let Some(q) = pts.last() {
                    p.circle_filled(*q, 3.0, pal.accent);
                }
            }
        }

        // ---- networks: click a row to use it for combining ----
        p.text(pos2(right.left() + 18.0, right.top() + 21.0), Align2::LEFT_CENTER, "Networks", bold(text::CALLOUT), pal.secondary);
        let sw = Rect::from_min_size(pos2(right.right() - 16.0 - 38.0, right.top() + 10.0), vec2(38.0, 22.0));
        p.text(pos2(sw.left() - 8.0, sw.center().y), Align2::RIGHT_CENTER, "Combine", regular(text::CALLOUT), pal.secondary);
        let mut on = bonded;
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(sw));
        child.data_mut(|d| d.insert_temp(egui::Id::unique("fdm-row-label"), "Combine internet connections".to_string()));
        let flipped = toggle(&mut child, pal, &mut on).changed();
        child.data_mut(|d| d.remove::<String>(egui::Id::unique("fdm-row-label")));
        if flipped {
            {
                let mut st = self.engine.inner.state.lock();
                st.settings.bond_networks = on;
                if on && st.settings.networks.is_empty() {
                    st.settings.networks = self.adapters.1.iter().map(|a| a.name.clone()).collect();
                }
            }
            self.engine.save_now();
            self.engine.request_repaint();
        }
        let health = self.engine.network_health();
        for (i, (name, ico, col, adapter, sp)) in tiles.iter().enumerate() {
            let cy = right.top() + 58.0 + i as f32 * 40.0;
            let connected = adapter.is_some();
            let used = adapter.as_ref().is_some_and(|a| selected.contains(&a.name));
            let row_rect = Rect::from_min_max(pos2(right.left() + 8.0, cy - 19.0), pos2(right.right() - 8.0, cy + 19.0));
            let r = ui.interact(row_rect, egui::Id::unique(("fdm-net-tile", i)), Sense::click());
            let (hov, _) = feel(ui, &r);
            if connected {
                p.rect_filled(row_rect, 16.0, alpha(pal.label, 0.05 * hov));
            }
            focus_ring(ui, &r, row_rect, 16.0, pal.accent);
            let using = adapter.as_ref().is_some_and(|a| selected.contains(&a.name));
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, connected, using, format!("Use {name} for combining")));
            if connected && r.clicked() {
                if let Some(a) = adapter {
                    {
                        let mut st = self.engine.inner.state.lock();
                        if let Some(pos) = st.settings.networks.iter().position(|n| *n == a.name) {
                            st.settings.networks.remove(pos);
                        } else {
                            st.settings.networks.push(a.name.clone());
                        }
                    }
                    self.engine.save_now();
                    self.engine.request_repaint();
                }
            }
            let media_here = media_on(adapter);
            let lit = connected && (!bonded || used || media_here);
            let dot = pos2(right.left() + 30.0, cy);
            p.circle_filled(dot, 15.0, alpha(if lit { *col } else { pal.tertiary }, 0.18));
            paint_icon(&p, dot, 15.0, *ico, if lit { *col } else { pal.tertiary });
            let tx = right.left() + 54.0;
            let sp_txt = if lit { format!("{}/s", fmt_bytes(*sp as u64)) } else { "—".to_string() };
            let sg = p.layout_no_wrap(sp_txt, bold(text::BODY), if lit { pal.label } else { pal.secondary });
            let room = right.right() - 18.0 - sg.size().x - 8.0 - tx;
            p.galley(pos2(right.right() - 18.0 - sg.size().x, cy - sg.size().y / 2.0), sg, pal.label);
            let offline = bonded && used && adapter.as_ref().is_some_and(|a| health.iter().any(|(n, ok)| *n == a.name && !ok));
            let sub = match adapter {
                None => "Not connected".to_string(),
                Some(a) if offline => format!("{} · No internet, not used", a.name),
                Some(a) if media_here => format!("{} · {} · video download", a.name, a.ip),
                Some(_) if bonded && !used => "Not used for combining. Click to use".to_string(),
                Some(a) => format!("{} · {}", a.name, a.ip),
            };
            let ng = elided(ui, name, bold(text::BODY), if connected { pal.label } else { pal.secondary }, room);
            p.galley(pos2(tx, cy - 15.0), ng, pal.label);
            let ug = elided(ui, &sub, regular(text::FOOTNOTE), pal.secondary, room);
            p.galley(pos2(tx, cy + 1.0), ug, pal.secondary);
        }
        ui.add_space(6.0);
    }

    fn list(&mut self, ui: &mut Ui, pal: &Pal, downloads: &[Download], settings: &Settings, actions: &mut Vec<Action>) {
        let sort = (settings.sort, settings.sort_reverse);
        // the list starts below the floating toolbar
        const LEAD: f32 = space::BAND + 10.0;
        let area = ui.max_rect();
        let q = self.search.to_lowercase();
        let mut items: Vec<&Download> = downloads
            .iter()
            .filter(|d| self.view.matches(d))
            .filter(|d| q.is_empty() || d.file_name.to_lowercase().contains(&q) || d.url.to_lowercase().contains(&q))
            .collect();
        // Unfinished work first, then what is done; each part in the chosen order.
        let history = self.view == View::Completed;
        items.sort_by(|a, b| {
            let part = (a.status == Status::Completed).cmp(&(b.status == Status::Completed));
            let by = match sort.0 {
                1 => a.file_name.to_lowercase().cmp(&b.file_name.to_lowercase()),
                2 => b.total.unwrap_or(b.downloaded).cmp(&a.total.unwrap_or(a.downloaded)),
                _ if history => b.finished.cmp(&a.finished).then(b.id.cmp(&a.id)),
                _ => b.id.cmp(&a.id),
            };
            part.then(if sort.1 { by.reverse() } else { by })
        });
        // Only what can be seen stays selected, so Delete never reaches a hidden row.
        self.order = items.iter().map(|d| d.id).collect();
        let order = &self.order;
        self.selected.retain(|id| order.contains(id));

        // ---- rows that arrived or left since the last frame animate in and out ----
        const IN: f64 = 0.34;
        const OUT: f64 = 0.28;
        let now = ui.input(|i| i.time);
        let key = format!("{}\u{1}{q}\u{1}{}{}", self.view.title(), sort.0, sort.1);
        let ids: Vec<DownloadId> = items.iter().map(|d| d.id).collect();
        let a = &mut self.rows;
        if a.key != key {
            *a = ListAnim { key, ids, ..Default::default() };
        } else if a.ids != ids {
            for id in &ids {
                if !a.ids.contains(id) {
                    a.enter.insert(*id, now);
                }
            }
            for (i, id) in a.ids.iter().enumerate() {
                if !ids.contains(id) {
                    if let Some(d) = self.last_downloads.iter().find(|d| d.id == *id) {
                        a.ghosts.push((d.clone(), i, now));
                    }
                }
            }
            a.ids = ids;
        }
        a.enter.retain(|_, t| now - *t < IN);
        a.ghosts.retain(|g| now - g.2 < OUT && !a.ids.contains(&g.0.id));
        if !a.enter.is_empty() || !a.ghosts.is_empty() {
            ui.ctx().request_repaint();
        }

        if items.is_empty() && a.ghosts.is_empty() {
            ui.data_mut(|d| d.insert_temp(egui::Id::unique("fdm-scrolled"), false));
            ui.add_space(LEAD);
            self.dash(ui, pal, downloads, settings);
            self.empty_state(ui, pal);
            return;
        }
        // (a copy, so the page above the list can be drawn from inside the scroll area)
        let ghosts = a.ghosts.clone();

        // (download, how much of the row is showing, leaving)
        let mut entries: Vec<(&Download, f32, bool)> = items
            .iter()
            .map(|d| (*d, a.enter.get(&d.id).map_or(1.0, |t| STANDARD.at(((now - t) / IN) as f32)), false))
            .collect();
        for (d, at, t) in &ghosts {
            let i = (*at).min(entries.len());
            entries.insert(i, (d, 1.0 - STANDARD.at(((now - t) / OUT) as f32), true));
        }

        let picked = self.selected.clone();
        let scroll_to = self.scroll_to.take();
        // Rows slide under a still pointer while scrolling; pausing hover highlights and
        // row buttons until scrolling settles stops them flashing on and off.
        let scrolling = ui.ctx().input(|i| i.smooth_scroll_delta.y.abs() > 0.0 || i.events.iter().any(|e| matches!(e, egui::Event::MouseWheel { .. })));
        if scrolling {
            self.last_scroll = Some(Instant::now());
        }
        let hover_ok = self.last_scroll.is_none_or(|t| t.elapsed() > Duration::from_millis(250));
        if !hover_ok {
            ui.ctx().request_repaint_after(Duration::from_millis(260));
        }
        let pitch = |f: f32| ROW_H * if anim::reduced() { 1.0 } else { f };
        // Each run of rows with the same section is one inset card with a header.
        let section = |d: &Download| d.status == Status::Completed;
        const HEAD: f32 = 34.0;
        let bar_area = Rect::from_min_max(pos2(area.left(), area.top() + LEAD), area.max);
        ui.spacing_mut().scroll.fade.strength = 0.0;
        let scrolled = elastic(ui, "list", |ui, en| egui::ScrollArea::vertical().auto_shrink([false, false]).scroll([false, en]).scroll_bar_rect(bar_area).show_viewport(ui, |ui, view| {
            let origin = ui.cursor().top();
            ui.add_space(LEAD);
            self.dash(ui, pal, downloads, settings);
            let first = |i: usize| i == 0 || section(entries[i - 1].0) != section(entries[i].0);
            let last = |i: usize| i + 1 == entries.len() || section(entries[i + 1].0) != section(entries[i].0);
            let head = |i: usize| if first(i) { HEAD } else { 0.0 };
            let total: f32 = (0..entries.len()).map(|i| head(i) + pitch(entries[i].1)).sum::<f32>() + 16.0;
            let (all, _) = ui.allocate_exact_size(vec2(ui.available_width() - 3.0, total), Sense::hover());
            // how far down the page the list begins
            let above = all.top() - origin;
            let mut y = 0.0;
            for (i, (d, f, leaving)) in entries.iter().enumerate() {
                if head(i) > 0.0 {
                    let name = if section(d) { "Completed" } else { "In Progress" };
                    ui.painter().text(all.min + vec2(14.0, y + 19.0), Align2::LEFT_CENTER, name, bold(text::HEADLINE), pal.label);
                    if i == 0 {
                        let r = Rect::from_min_size(pos2(all.right() - 176.0, all.top() + y + 4.0), vec2(170.0, 28.0));
                        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::right_to_left(egui::Align::Center)));
                        sort_button(&mut child, pal, sort, actions);
                    }
                    y += HEAD;
                }
                let h = pitch(*f);
                if scroll_to == Some(d.id) && !*leaving {
                    let r = Rect::from_min_size(all.min + vec2(0.0, y), vec2(all.width(), ROW_H));
                    ui.scroll_to_rect(Rect::from_min_max(r.min - vec2(0.0, LEAD), r.max), None);
                }
                if h > 0.5 && above + y + h >= view.min.y && above + y <= view.max.y {
                    let r = Rect::from_min_size(all.min + vec2(0.0, y), vec2(all.width(), ROW_H));
                    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(("fdm-row", d.id)).max_rect(r));
                    child.shrink_clip_rect(Rect::from_min_size(r.min, vec2(r.width(), h)));
                    child.multiply_opacity(*f);
                    let ends = (first(i), last(i));
                    if *leaving {
                        let mut ignored = vec![];
                        row(&mut child, pal, d, ends, &[], false, &mut ignored);
                    } else {
                        row(&mut child, pal, d, ends, &picked, hover_ok, actions);
                    }
                }
                y += h;
            }
        }));
        let under = scrolled.state.clamped_offset().y > 1.0;
        ui.data_mut(|d| d.insert_temp(egui::Id::unique("fdm-scrolled"), under));
    }

    /// What an empty list says, so it is never a blank area.
    fn empty_state(&mut self, ui: &mut Ui, pal: &Pal) {
        let (ico, title, hint) = if !self.search.is_empty() {
            (Ico::Search, "No Results".to_string(), format!("Nothing matches “{}”.", self.search))
        } else {
            match self.view {
                View::Active => (Ico::Down, "Nothing Downloading".into(), "Downloads in progress appear here.".into()),
                View::Queued => (Ico::List, "Queue Is Empty".into(), "Choose Add to Queue to download something later.".into()),
                View::Completed => (Ico::Clock, "No History Yet".into(), "Finished downloads appear here.".into()),
                View::Unfinished => (Ico::Warn, "Nothing Unfinished".into(), "Paused and failed downloads appear here.".into()),
                View::Cat(c) => (cat_icon(c), format!("No {} Downloads", c.name()), "They appear here when you add them.".into()),
                _ => (Ico::Down, "No Downloads".into(), format!("Press {SHORTCUT_NEW}, paste a link, or download from your browser.")),
            }
        };
        let add = self.search.is_empty();
        ui.add_space((ui.available_height() * 0.5 - 130.0).max(16.0));
        ui.vertical_centered(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(104.0, 104.0), Sense::hover());
            ui.painter().rect_filled(r, 26.0, alpha(pal.accent, if pal.dark { 0.22 } else { 0.12 }));
            paint_icon(ui.painter(), r.center(), 50.0, ico, pal.accent);
            ui.add_space(14.0);
            ui.label(egui::RichText::new(title).font(display(text::TITLE)).color(pal.label));
            ui.add_space(2.0);
            ui.label(egui::RichText::new(hint).color(pal.secondary));
            ui.add_space(16.0);
            if !add {
                if pill_sized(ui, pal, "Clear Search", false, 36.0).clicked() {
                    self.search.clear();
                }
            } else if pill_sized(ui, pal, "+  Add Download", false, 38.0).clicked() {
                self.open_add_sheet(None);
            }
        });
    }
}

fn status_line(d: &Download) -> String {
    if let Some(n) = d.note.as_ref().filter(|_| d.status.is_active()) {
        return n.clone();
    }
    let size = |b| fmt_bytes(b);
    let of = match d.total {
        Some(t) => format!("{} of {}", size(d.shown()), size(t)),
        None => size(d.shown()),
    };
    match d.status {
        Status::Downloading => {
            let mut s = format!("{of} · {}/s", size(d.speed as u64));
            if let Some(e) = d.eta_secs() {
                s.push_str(&format!(" · {}", fmt_eta(e)));
            }
            if d.active_connections > 0 {
                s.push_str(&format!(
                    " · {} connection{}",
                    d.active_connections,
                    if d.active_connections == 1 { "" } else { "s" }
                ));
            }
            s
        }
        Status::Connecting => "Connecting…".into(),
        Status::Queued if d.shown() == 0 => "Queued".into(),
        Status::Queued => format!("Queued · {of}"),
        Status::Paused => match d.progress() {
            Some(p) => format!("Paused · {:.0}% · {of}", p * 100.0),
            None => format!("Paused · {of}"),
        },
        Status::Completed if !d.final_path().exists() => "File was moved or deleted".into(),
        Status::Completed => {
            let took = if d.active_ms >= 1000 { format!("Finished in {} · ", fmt_took(d.active_ms / 1000)) } else { String::new() };
            format!(
                "{took}{} · {}",
                size(d.total.unwrap_or(d.downloaded)),
                d.finished.map(|f| f.format("%b %-d, %H:%M").to_string()).unwrap_or_default()
            )
        }
        Status::Failed => format!("Failed — {}", d.error.clone().unwrap_or_default()),
    }
}

const ROW_H: f32 = 84.0;
const INSPECTOR_W: f32 = 312.0;
const SIDEBAR_W: f32 = 232.0;
/// Room a page list keeps on its right for the scroll bar (its 9 pt, plus 3).
const GUTTER: f32 = 12.0;

/// The corner radius of the app's own fills: none, the system rounds the window.
fn window_corner(ctx: &egui::Context) -> u8 {
    // Windows 11 rounds the window itself; rounding the fills and the blur again left an inset panel with a see-through
    // strip around the sidebar, as wide as the corner.
    let _ = ctx;
    0
}

/// Is this download currently pulling data over two or more networks at once?
fn combined_active(d: &Download) -> bool {
    d.status.is_active() && d.speed > 0.0 && d.net_share.iter().filter(|x| x.1 > 0).count() >= 2
}

/// A small flowing "›››" with an optional label, shown while networks are combined.
/// It only asks for redraws while it is on screen, so an idle app stays idle.
fn paint_combined(ctx: &egui::Context, p: &egui::Painter, at: Pos2, col: Color32, label: bool) -> f32 {
    let t = ctx.input(|i| i.time) as f32;
    // A bright wave runs left to right across three chevrons, over and over.
    for i in 0..3 {
        let phase = (t * 2.2 - i as f32 * 0.28).rem_euclid(1.0);
        let a = 0.22 + 0.78 * (1.0 - phase).powf(2.0);
        let x = at.x + 4.0 + i as f32 * 7.5 + phase * 1.5;
        let c = alpha(col, a);
        let pts = vec![pos2(x - 2.4, at.y - 4.4), pos2(x + 2.0, at.y), pos2(x - 2.4, at.y + 4.4)];
        p.add(egui::Shape::line(pts.clone(), Stroke::new(2.0, c)));
        for q in pts {
            p.circle_filled(q, 1.0, c);
        }
    }
    ctx.request_repaint_after(Duration::from_millis(40));
    let mut w = 28.0;
    if label {
        let g = p.layout_no_wrap("Combined".to_string(), bold(text::CALLOUT), col);
        let wd = g.size().x;
        p.galley(pos2(at.x + 30.0, at.y - g.size().y / 2.0), g, col);
        w += 4.0 + wd;
    }
    w
}

/// Coloured dot and word for a download's state.
fn state_of(pal: &Pal, d: &Download) -> (&'static str, Color32, Color32) {
    match d.status {
        Status::Downloading => ("Downloading", pal.accent, pal.accent),
        Status::Connecting => ("Connecting", pal.accent, pal.accent),
        Status::Queued => ("Queued", pal.orange, pal.orange_text),
        Status::Paused => ("Paused", pal.orange, pal.orange_text),
        Status::Failed => ("Failed", pal.red, pal.red_text),
        Status::Completed if !d.final_path().exists() => ("Missing", pal.tertiary, pal.secondary),
        Status::Completed => ("Done", pal.green, pal.green_text),
    }
}

/// A capsule with the state's dot and word; returns its width.
fn status_chip(p: &egui::Painter, at: Pos2, pal: &Pal, d: &Download) -> f32 {
    let (word, dot, text) = state_of(pal, d);
    let g = p.layout_no_wrap(word.to_string(), bold(text::FOOTNOTE), text);
    let r = Rect::from_min_size(at, vec2(g.size().x + 24.0, 18.0));
    p.rect_filled(r, radius::CHIP, alpha(dot, if pal.dark { 0.20 } else { 0.13 }));
    let ico = match d.status {
        Status::Downloading | Status::Connecting => Ico::Down,
        Status::Queued => Ico::Clock,
        Status::Paused => Ico::Pause,
        Status::Failed => Ico::Warn,
        Status::Completed if !d.final_path().exists() => Ico::Warn,
        Status::Completed => Ico::Check,
    };
    paint_icon(p, pos2(r.left() + 10.0, r.center().y), 11.0, ico, text);
    p.galley(pos2(r.left() + 17.0, r.center().y - g.size().y / 2.0), g, text);
    r.width()
}

/// The status line without the word the chip already says.
fn meta_line(d: &Download) -> String {
    match d.status {
        Status::Failed => d.error.clone().unwrap_or_default(),
        Status::Completed if !d.final_path().exists() => "File was moved or deleted".into(),
        Status::Connecting | Status::Queued if d.shown() == 0 && d.note.is_none() => String::new(),
        _ => {
            let mut s = status_line(d);
            for lead in ["Paused · ", "Queued · "] {
                if let Some(rest) = s.strip_prefix(lead) {
                    s = rest.to_string();
                }
            }
            if d.status == Status::Paused && d.progress().is_some() {
                // The percentage sits next to the progress bar.
                if let Some((_, rest)) = s.split_once("% · ") {
                    s = rest.to_string();
                }
            }
            s
        }
    }
}

/// A large file-type tile: the category's symbol with the extension under it.
fn file_tile(p: &egui::Painter, r: Rect, d: &Download) {
    let cc = cat_color(d.category);
    let k = r.width() / 48.0;
    p.rect_filled(r, 12.0 * k, cc);
    paint_icon(p, pos2(r.center().x, r.top() + 18.0 * k), 20.0 * k, cat_icon(d.category), Color32::WHITE);
    let ext = d.file_name.rsplit_once('.').map(|(_, e)| e.to_uppercase()).unwrap_or_else(|| "FILE".into());
    let ext: String = ext.chars().take(4).collect();
    p.text(pos2(r.center().x, r.bottom() - 10.0 * k), Align2::CENTER_CENTER, ext, bold(9.5 * k), Color32::WHITE);
}

fn row(ui: &mut Ui, pal: &Pal, d: &Download, ends: (bool, bool), picked: &[DownloadId], hover_ok: bool, actions: &mut Vec<Action>) {
    let selected = picked.contains(&d.id);
    let w = ui.available_width();
    let (_, rect) = ui.allocate_space(vec2(w, ROW_H));
    let resp = ui.interact(rect.intersect(ui.clip_rect()), egui::Id::unique(("fdm-row", d.id)), Sense::click());
    let hovered = hover_ok && ui.rect_contains_pointer(rect);
    let p = ui.painter().clone();
    let sel_t = anim::tween(ui.ctx(), resp.id.with("sel"), selected as u8 as f32, 0.2, STANDARD);
    let hov_t = anim::tween(ui.ctx(), resp.id.with("hov"), hovered as u8 as f32, 0.18, STANDARD);
    let (top_r, bot_r) = (if ends.0 { radius::CARD } else { 0 }, if ends.1 { radius::CARD } else { 0 });
    let round = CornerRadius { nw: top_r, ne: top_r, sw: bot_r, se: bot_r };
    p.rect_filled(rect, round, pal.card);
    p.rect_filled(rect, round, alpha(pal.label, 0.035 * hov_t * (1.0 - sel_t)));
    p.rect_filled(rect, round, pal.select.gamma_multiply(sel_t));
    focus_ring(ui, &resp, rect.shrink(3.0), radius::CONTROL as f32, pal.accent);
    // On the blue fill everything in the row turns white.
    let white = sel_t > 0.5 && pal.on_select == Color32::WHITE;
    let mut on = *pal;
    if white {
        let w = Color32::WHITE;
        let soft = Color32::from_white_alpha(215);
        on = Pal {
            label: w, secondary: soft, tertiary: soft, accent: w, orange: w, red: w, green: w,
            red_text: w, orange_text: w, green_text: w,
            fill: Color32::from_white_alpha(70), separator: Color32::TRANSPARENT, ..on
        };
    }
    let pal = &on;

    let badge = Rect::from_center_size(pos2(rect.left() + 38.0, rect.center().y), vec2(48.0, 48.0));
    file_tile(&p, badge, d);

    // circular buttons; the main one is always there, the rest appear on hover
    let btns: Vec<(Ico, &str, Action, Option<Color32>)> = match d.status {
        Status::Downloading | Status::Connecting => vec![(Ico::Pause, "Pause", Action::Pause(d.id), None)],
        Status::Queued => vec![
            (Ico::Play, "Start now", Action::Start(d.id), None),
            (Ico::Pause, "Pause", Action::Pause(d.id), None),
        ],
        Status::Paused => vec![(Ico::Play, "Resume", Action::Start(d.id), None)],
        Status::Failed => vec![
            (Ico::Retry, "Retry", Action::Start(d.id), None),
            (Ico::Restart, "Restart from scratch", Action::Restart(d.id), None),
        ],
        Status::Completed => vec![(Ico::Folder, "Show in folder", Action::Reveal(d.final_path()), None)],
    };
    let n_btn = btns.len() + 1;
    let btn_w = 36.0;
    let right = rect.right() - 14.0 - n_btn as f32 * btn_w;
    let mut clicked_button = false;
    {
        let mut x = right;
        let all = btns.into_iter().chain(std::iter::once((Ico::Close, "Remove from list", Action::Remove(vec![d.id]), None)));
        let focus = ui.memory(|m| m.focused());
        let ids: Vec<egui::Id> = (0..n_btn).map(|i| egui::Id::unique(("fdm-row-btn", d.id, i))).collect();
        let show = hovered || selected || resp.has_focus() || focus.is_some_and(|f| ids.contains(&f));
        let a = anim::tween(ui.ctx(), resp.id.with("btns"), show as u8 as f32, 0.18, STANDARD);
        for (i, (ico, tip, act, tint)) in all.enumerate() {
            // the main button ends the row, level with the cards' own padding; the others come in on its left
            let _ = x;
            let r = Rect::from_center_size(pos2(rect.right() - 16.0 - 16.0 - i as f32 * btn_w, rect.center().y), vec2(32.0, 32.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
            // Refresh symbols stay plain grey; other main buttons sit on an accent disc.
            let refresh = matches!(ico, Ico::Retry | Ico::Restart);
            let tint = if i == 0 {
                if !refresh {
                    p.circle_filled(r.center(), 16.0, alpha(pal.accent, if pal.dark || white { 0.24 } else { 0.13 }));
                }
                Some(pal.accent)
            } else {
                child.multiply_opacity(a);
                tint
            };
            if i == 0 || a > 0.01 {
                let resp = if refresh {
                    refresh_button(&mut child, pal, ids[i], ico == Ico::Restart, tip)
                } else {
                    icon_button(&mut child, pal, ids[i], ico, tip, tint)
                };
                if resp.clicked() {
                    actions.push(act);
                    clicked_button = true;
                }
            }
            x += btn_w;
        }
    }

    // text
    let tx = badge.right() + 14.0;
    let tw = (right - tx - 12.0).max(40.0);
    let name = elided(ui, &d.file_name, bold(text::BODY), pal.label, tw);
    let has_bar = !matches!(d.status, Status::Completed | Status::Failed);
    let top = if has_bar { rect.top() + 12.0 } else { rect.top() + 21.0 };
    p.galley(pos2(tx, top), name, pal.label);
    let chip_y = top + 23.0;
    let chip_w = status_chip(&p, pos2(tx, chip_y), pal, d);
    let col = if d.status == Status::Failed { pal.red_text } else { pal.secondary };
    let mx = tx + chip_w + 8.0;
    let sl = elided(ui, &meta_line(d), regular(text::CALLOUT), col, tx + tw - mx);
    let (slw, slh) = (sl.size().x, sl.size().y);
    p.galley(pos2(mx, chip_y + 9.0 - slh / 2.0), sl, col);
    if combined_active(d) && mx + slw + 12.0 + 76.0 < tx + tw {
        paint_combined(ui.ctx(), &p, pos2(mx + slw + 12.0, chip_y + 9.0), pal.accent, true);
    }
    if has_bar {
        let pct = d.progress().map(|f| format!("{:.0}%", f.clamp(0.0, 1.0) * 100.0));
        let pw = if pct.is_some() { 38.0 } else { 0.0 };
        let bar = Rect::from_min_size(pos2(tx, chip_y + 26.0), vec2((tw - pw).max(30.0), 4.0));
        let col = match d.status {
            Status::Paused | Status::Queued => pal.tertiary,
            _ => pal.accent,
        };
        match d.progress() {
            Some(f) => progress_bar(ui.ctx(), &p, egui::Id::unique(("fdm-bar", d.id)), bar, f, col, pal.fill, d.status == Status::Downloading),
            None if d.status.is_active() => {
                // indeterminate: a sliding capsule
                p.rect_filled(bar, 2.0, pal.fill);
                let t = (ui.input(|i| i.time) as f32 * 0.8).fract();
                let seg = bar.width() * 0.25;
                let x0 = bar.left() + (bar.width() + seg) * t - seg;
                let fr = Rect::from_x_y_ranges(x0.max(bar.left())..=(x0 + seg).min(bar.right()), bar.y_range());
                p.rect_filled(fr, 2.0, col);
                ui.ctx().request_repaint_after(Duration::from_millis(33));
            }
            None => {
                p.rect_filled(bar, 2.0, pal.fill);
            }
        }
        if let Some(t) = pct {
            p.text(pos2(tx + tw, bar.center().y), Align2::RIGHT_CENTER, t, bold(text::FOOTNOTE), pal.secondary);
        }
    }

    // hairline between rows of the same card
    if !ends.1 {
        p.line_segment([pos2(tx, rect.bottom() - 0.5), pos2(rect.right(), rect.bottom() - 0.5)], Stroke::new(1.0, pal.separator));
    }

    if !clicked_button {
        if resp.double_clicked() && d.status == Status::Completed {
            actions.push(Action::Open(d.final_path()));
        } else if resp.clicked() {
            let m = ui.input(|i| i.modifiers);
            actions.push(Action::Select(d.id, m.command, m.shift));
        }
    }
    let name = d.file_name.clone();
    let state = status_line(d);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, selected, format!("{name}, {state}")));
    egui::Popup::context_menu(&resp).frame(menu_frame(ui.ctx())).show(|ui| {
        menu_anim(ui);
        ui.set_min_width(220.0);
        ui.set_max_width(220.0);
        ui.spacing_mut().item_spacing.y = 1.0;
        // Right-clicking one of several selected rows acts on all of them.
        if selected && picked.len() > 1 {
            if menu_item(ui, Ico::Close, &format!("Remove {} from List", picked.len())) {
                actions.push(Action::Remove(picked.to_vec()));
                ui.close();
            }
            if menu_item(ui, Ico::Trash, &format!("Delete {} Downloads…", picked.len())) {
                actions.push(Action::Delete(picked.to_vec()));
                ui.close();
            }
            return;
        }
        if d.status == Status::Completed {
            if menu_item(ui, Ico::Open, "Open") {
                actions.push(Action::Open(d.final_path()));
                ui.close();
            }
            if menu_item(ui, Ico::Folder, "Show in Folder") {
                actions.push(Action::Reveal(d.final_path()));
                ui.close();
            }
        } else if d.status.is_active() {
            if menu_item(ui, Ico::Pause, "Pause") {
                actions.push(Action::Pause(d.id));
                ui.close();
            }
        } else {
            if menu_item(ui, Ico::Play, "Start Now") {
                actions.push(Action::Start(d.id));
                ui.close();
            }
            if d.status != Status::Queued && menu_item(ui, Ico::List, "Move to Queue") {
                actions.push(Action::Enqueue(d.id));
                ui.close();
            }
        }
        if menu_item(ui, Ico::Restart, "Restart") {
            actions.push(Action::Restart(d.id));
            ui.close();
        }
        if menu_item(ui, Ico::Link, "Copy Link") {
            actions.push(Action::CopyUrl(d.url.clone()));
            ui.close();
        }
        ui.separator();
        if menu_item(ui, Ico::Close, "Remove from List") {
            actions.push(Action::Remove(vec![d.id]));
            ui.close();
        }
        if d.status == Status::Completed && menu_item(ui, Ico::Trash, "Delete File…") {
            actions.push(Action::Delete(vec![d.id]));
            ui.close();
        }
    });
}

/// The "Sort: Date" button above the list, with its menu.
fn sort_button(ui: &mut Ui, pal: &Pal, sort: (u8, bool), actions: &mut Vec<Action>) {
    const NAMES: [&str; 3] = ["Date", "Name", "Size"];
    let text = format!("Sort: {}{}", NAMES[(sort.0 as usize).min(2)], if sort.1 { " (reversed)" } else { "" });
    let g = ui.painter().layout_no_wrap(text.clone(), regular(text::CALLOUT), pal.secondary);
    let (_, rect) = ui.allocate_space(vec2(g.size().x + 30.0, 28.0));
    let resp = ui.interact(rect, egui::Id::unique("fdm-sort"), Sense::click());
    let (hov, press) = feel(ui, &resp);
    ui.painter().rect_filled(rect, 14.0, alpha(pal.label, 0.06 * hov + 0.06 * press));
    ui.painter().galley(pos2(rect.left() + 10.0, rect.center().y - g.size().y / 2.0), g, pal.secondary);
    let c = pos2(rect.right() - 12.0, rect.center().y);
    rline(ui.painter(), &[c + vec2(-3.5, -1.5), c + vec2(0.0, 2.0), c + vec2(3.5, -1.5)], 1.4, pal.secondary);
    focus_ring(ui, &resp, rect, 14.0, pal.accent);
    label_button(ui, &resp, &text);
    egui::Popup::menu(&resp).align(egui::RectAlign::BOTTOM_END).frame(menu_frame(ui.ctx())).show(|ui| {
        menu_anim(ui);
        ui.set_min_width(250.0);
        ui.set_max_width(250.0);
        ui.spacing_mut().item_spacing.y = 1.0;
        for (i, name) in NAMES.iter().enumerate() {
            if menu_row(ui, pal, name, if sort.0 as usize == i { "✓" } else { "" }) {
                actions.push(Action::Sort(i as u8));
            }
        }
        ui.separator();
        if menu_row(ui, pal, "Reverse order", if sort.1 { "✓" } else { "" }) {
            actions.push(Action::ReverseSort);
        }
    });
}

/// The settings row a switch or slider sits in.
fn row_label(ui: &Ui) -> String {
    ui.data(|d| d.get_temp::<String>(egui::Id::unique("fdm-row-label"))).unwrap_or_default()
}

/// Tells screen readers what a custom-painted button is called.
fn label_button(ui: &Ui, resp: &Response, label: &str) {
    let on = ui.is_enabled();
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, label));
}

/// A label / value line inside an inspector section.
fn kv(ui: &mut Ui, pal: &Pal, k: &str, v: String, line: bool) {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
    let p = ui.painter().clone();
    let kg = p.layout_no_wrap(k.to_string(), regular(text::BODY), pal.secondary);
    let kw = kg.size().x;
    p.galley(pos2(r.left(), r.center().y - kg.size().y / 2.0), kg, pal.secondary);
    let vg = elided(ui, &v, regular(text::BODY), pal.label, r.width() - kw - 12.0);
    p.galley(pos2(r.right() - vg.size().x, r.center().y - vg.size().y / 2.0), vg, pal.label);
    resp.on_hover_text(v);
    if line {
        p.line_segment([pos2(r.left(), r.bottom()), pos2(r.right(), r.bottom())], Stroke::new(1.0, pal.separator));
    }
}

/// A grouped, inset section of the inspector.
fn section_card(ui: &mut Ui, pal: &Pal, title: &str, add: impl FnOnce(&mut Ui)) {
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(egui::RichText::new(title).font(bold(text::CALLOUT)).color(pal.secondary));
    });
    ui.add_space(3.0);
    let fill = if pal.dark { alpha(Color32::WHITE, 0.05) } else { pal.bg };
    egui::Frame::new().fill(fill).corner_radius(CornerRadius::same(radius::CARD)).inner_margin(Margin::symmetric(12, 2)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 1.0;
        add(ui);
    });
}

fn details(ui: &mut Ui, pal: &Pal, d: &Download, actions: &mut Vec<Action>) {
    ui.set_width(INSPECTOR_W - 38.0);
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    ui.painter().text(bar.left_center(), Align2::LEFT_CENTER, "Info", bold(text::BODY), pal.secondary);
    let close = Rect::from_center_size(pos2(bar.right() - 12.0, bar.center().y), vec2(32.0, 32.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(close));
    if icon_button(&mut child, pal, egui::Id::unique("fdm-info-close"), Ico::Close, "Close", None).clicked() {
        actions.push(Action::Select(d.id, false, false));
    }
    elastic(ui, "info", |ui, en| egui::ScrollArea::vertical().auto_shrink([false, false]).scroll([false, en]).show(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(6.0);
            let (r, _) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::hover());
            file_tile(ui.painter(), r, d);
            ui.add_space(8.0);
            ui.add(egui::Label::new(egui::RichText::new(&d.file_name).font(bold(text::HEADLINE)).color(pal.label)).wrap());
            ui.add_space(2.0);
            let (word, ..) = state_of(pal, d);
            let cw = ui.painter().layout_no_wrap(word.to_string(), bold(text::FOOTNOTE), pal.label).size().x + 24.0;
            let (c, _) = ui.allocate_exact_size(vec2(cw, 18.0), Sense::hover());
            status_chip(ui.painter(), c.min, pal, d);
        });
        ui.add_space(12.0);

        // two to a row, so the facts below start higher up
        let completed = d.status == Status::Completed;
        ui.columns(2, |c| {
            if completed {
                if mac_button(&mut c[0], pal, "Open", MacBtn::Plain).clicked() {
                    actions.push(Action::Open(d.final_path()));
                }
                if mac_button(&mut c[1], pal, "Show in Folder", MacBtn::Plain).clicked() {
                    actions.push(Action::Reveal(d.final_path()));
                }
            } else {
                if d.status.is_active() {
                    if mac_button(&mut c[0], pal, "Pause", MacBtn::Plain).clicked() {
                        actions.push(Action::Pause(d.id));
                    }
                } else if mac_button(&mut c[0], pal, if d.status == Status::Failed { "Retry" } else { "Resume" }, MacBtn::Plain).clicked() {
                    actions.push(Action::Start(d.id));
                }
                if mac_button(&mut c[1], pal, "Copy Link", MacBtn::Plain).clicked() {
                    actions.push(Action::CopyUrl(d.url.clone()));
                }
            }
        });
        if completed && mac_button(ui, pal, "Copy Link", MacBtn::Plain).clicked() {
            actions.push(Action::CopyUrl(d.url.clone()));
        }

        // Segment map: one lane showing what each connection has fetched.
        if let Some(total) = d.total.filter(|_| d.status != Status::Completed && !d.segments.is_empty()) {
            ui.add_space(8.0);
            let w = ui.available_width();
            let (bar, _) = ui.allocate_exact_size(vec2(w, 10.0), Sense::hover());
            ui.painter().rect_filled(bar, 4.0, pal.fill);
            let tot = total.max(1) as f32;
            for s in &d.segments {
                if s.end == u64::MAX {
                    continue;
                }
                let x0 = bar.left() + bar.width() * (s.start as f32 / tot);
                let x1 = bar.left() + bar.width() * (s.pos.min(s.end) as f32 / tot);
                if x1 > x0 {
                    let col = if d.status.is_active() { pal.accent } else { pal.tertiary };
                    // the ends follow the round track
                    let (l, r) = (if x0 <= bar.left() + 0.5 { 4 } else { 0 }, if x1 >= bar.right() - 0.5 { 4 } else { 0 });
                    ui.painter().rect_filled(Rect::from_x_y_ranges(x0..=x1, bar.y_range()), CornerRadius { nw: l, sw: l, ne: r, se: r }, col);
                }
                // segment boundary tick
                if x0 > bar.left() + 1.0 {
                    ui.painter().line_segment([pos2(x0, bar.top()), pos2(x0, bar.bottom())], Stroke::new(1.0, pal.card));
                }
            }
        }

        if let Some(e) = &d.error {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(e).font(regular(text::CALLOUT)).color(pal.red_text));
        }

        section_card(ui, pal, "Transfer", |ui| {
            kv(ui, pal, "Size", d.total.map(fmt_bytes).unwrap_or_else(|| "Unknown".into()), true);
            if d.status == Status::Downloading {
                kv(ui, pal, "Time left", d.eta_secs().map(|e| fmt_eta(e).trim_end_matches(" left").to_string()).unwrap_or_else(|| "Calculating…".into()), true);
            } else if d.finished.is_some() && d.active_ms >= 1000 {
                kv(ui, pal, "Took", fmt_took(d.active_ms / 1000), true);
            }
            if d.status.is_active() {
                kv(ui, pal, "Connections", format!("{} of {}", d.active_connections, d.connections), true);
            }
            kv(ui, pal, "Resume", if d.resumable { "Supported".into() } else { "Single stream".into() }, true);
            if !d.net_share.is_empty() {
                let total: u64 = d.net_share.iter().map(|x| x.1).sum::<u64>().max(1);
                let parts: Vec<String> =
                    d.net_share.iter().map(|(n, b)| format!("{n} {:.0}%", *b as f64 * 100.0 / total as f64)).collect();
                kv(ui, pal, "Networks", parts.join(" · "), true);
            }
            ui.horizontal(|ui| {
                ui.set_height(32.0);
                ui.label(egui::RichText::new("Speed limit").font(regular(text::BODY)).color(pal.secondary));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut kib = d.speed_limit / 1024;
                    let resp = ui.add(
                        egui::DragValue::new(&mut kib)
                            .range(0..=1_000_000)
                            .speed(16)
                            .custom_formatter(|n, _| if n == 0.0 { "Unlimited".into() } else { format!("{n:.0} KB/s") })
                            .custom_parser(|s| {
                                let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
                                Some(digits.parse::<f64>().unwrap_or(0.0))
                            }),
                    );
                    if resp.changed() {
                        actions.push(Action::Limit(d.id, kib * 1024));
                    }
                });
            });
        });
        section_card(ui, pal, "File", |ui| {
            kv(ui, pal, "Address", d.url.clone(), true);
            kv(ui, pal, "Saved to", d.final_path().display().to_string(), true);
            kv(ui, pal, "Added", d.added.format("%b %-d %Y, %H:%M").to_string(), false);
        });
        ui.add_space(8.0);
    }));
}

// ---------------------------------------------------------------------------
// Sheets
// ---------------------------------------------------------------------------

impl FdmApp {
    fn add_sheet(&mut self, ctx: &egui::Context, pal: &Pal) {
        if self.close_done(ctx, "add") {
            self.add = None;
        }
        let closing = self.closing.get("add").copied();
        let Some(sheet) = self.add.as_mut() else { return };
        let mut close = false;
        let mut submit: Option<bool> = None;
        let engine = self.engine.clone();
        let settings = self.engine.inner.state.lock().settings.clone();
        let mut media_submit: Option<crate::media::MediaChoice> = None;
        let mut goto_settings = false;
        let mut use_browser: Option<String> = None;
        let modal = self::sheet(ctx, pal, "add", closing, |ui| {
                ui.set_width(520.0);
                let field_label = |ui: &mut Ui, t: &str| ui.label(egui::RichText::new(t).font(regular(text::BODY)).color(pal.secondary));

                // URL parsing first so the title can reflect the mode.
                let urls: Vec<String> = sheet
                    .urls
                    .lines()
                    .map(|l| l.trim().to_string())
                    .filter(|l| l.starts_with("http://") || l.starts_with("https://"))
                    .collect();
                let single = urls.len() <= 1;
                let first_url = urls.first().cloned().unwrap_or_default();
                let detected = crate::media::is_media_url(&first_url);
                let media_mode = single && !first_url.is_empty() && (sheet.force_media || detected);

                let title = match (sheet.source, media_mode) {
                    (_, true) => "Download Video or Audio",
                    ("browser", _) => "Download from Browser",
                    ("clipboard", _) => "Download Copied Link",
                    _ => "New Download",
                };
                ui.vertical_centered(|ui| ui.label(egui::RichText::new(title).font(display(text::TITLE))));
                ui.add_space(16.0);

                // Re-read the clipboard about twice a second while the sheet is open.
                if sheet.clip_checked.elapsed() > Duration::from_millis(500) {
                    sheet.clip_link = clipboard_link();
                    sheet.clip_checked = Instant::now();
                }
                ui.ctx().request_repaint_after(Duration::from_millis(500));
                let paste_link = sheet.clip_link.clone().filter(|l| !sheet.urls.lines().any(|x| x.trim() == l));
                ui.horizontal(|ui| {
                    field_label(ui, "Address (one per line for a batch)");
                    if let Some(link) = &paste_link {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if pill(ui, pal, "Paste", false).on_hover_text(link.as_str()).clicked() {
                                if sheet.urls.trim().is_empty() {
                                    sheet.urls = link.clone();
                                } else {
                                    if !sheet.urls.ends_with('\n') {
                                        sheet.urls.push('\n');
                                    }
                                    sheet.urls.push_str(link);
                                }
                                sheet.last_edit = Instant::now();
                            }
                        });
                    }
                });
                let r = ui.add(
                    egui::TextEdit::multiline(&mut sheet.urls)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY)
                        .hint_text("A file link, or a YouTube / Instagram / TikTok / X link")
                        .margin(Margin::symmetric(10, 7))
                        .background_color(field_fill(pal)),
                );
                field_edge(ui, pal, &r);
                if sheet.focus {
                    r.request_focus();
                    sheet.focus = false;
                }
                if r.changed() {
                    sheet.last_edit = Instant::now();
                }
                let settled = sheet.last_edit.elapsed() > Duration::from_millis(450);
                if settled && !sheet.urls.trim().is_empty() && urls.is_empty() {
                    ui.label(egui::RichText::new("Enter a link that starts with http:// or https://.").font(regular(text::BODY)).color(pal.red_text));
                }
                if !settled {
                    ui.ctx().request_repaint_after(Duration::from_millis(200));
                }

                // ---------------- video / audio pages ----------------
                if media_mode {
                    if settled && first_url != sheet.media_url {
                        sheet.media_url = first_url.clone();
                        sheet.media_choice = 0;
                        *sheet.media_info.lock() = None;
                        engine.media_probe(first_url.clone(), sheet.media_info.clone());
                    }
                    let info = sheet.media_info.lock().clone().filter(|i| i.url == first_url);
                    ui.add_space(8.0);
                    let ready = info.as_ref().is_some_and(|i| i.error.is_none() && i.status.is_none() && !i.choices.is_empty());
                    egui::Frame::new()
                        .fill(alpha(pal.label, if pal.dark { 0.06 } else { 0.035 }))
                        .corner_radius(CornerRadius::same(radius::CARD))
                        .inner_margin(Margin::symmetric(12, 10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            match &info {
                                None => {
                                    ui.horizontal(|ui| {
                                        ui.add(egui::Spinner::new().size(14.0));
                                        ui.label(egui::RichText::new("Reading the page…").color(pal.secondary));
                                    });
                                }
                                Some(i) if i.status.is_some() => {
                                    ui.horizontal(|ui| {
                                        ui.add(egui::Spinner::new().size(14.0));
                                        ui.label(egui::RichText::new(i.status.clone().unwrap_or_default()).color(pal.secondary));
                                    });
                                }
                                Some(i) if i.error.is_some() => {
                                    let msg = i.error.clone().unwrap_or_default();
                                    ui.label(egui::RichText::new(&msg).color(pal.red_text));
                                    if msg == crate::media::SIGNIN_MSG {
                                        ui.add_space(6.0);
                                        ui.label(egui::RichText::new("Use the sign-in of a browser you're already signed in with (only this setting reads it):").font(regular(text::FOOTNOTE)).color(pal.secondary));
                                        ui.add_space(4.0);
                                        ui.horizontal_wrapped(|ui| {
                                            for (b, _) in integration::installed_browsers() {
                                                if pill(ui, pal, &format!("Use {}", b.name()), true).clicked() {
                                                    use_browser = Some(b.name().to_ascii_lowercase());
                                                }
                                            }
                                            if pill(ui, pal, "Open Settings", false).clicked() {
                                                goto_settings = true;
                                            }
                                        });
                                    }
                                }
                                Some(i) => {
                                    ui.add(egui::Label::new(egui::RichText::new(&i.title).font(bold(text::HEADLINE))).truncate());
                                    let mut sub = vec![];
                                    if let Some(u) = &i.uploader {
                                        sub.push(u.clone());
                                    }
                                    if let Some(d) = i.duration {
                                        let d = d as u64;
                                        sub.push(if d >= 3600 {
                                            format!("{}:{:02}:{:02}", d / 3600, (d % 3600) / 60, d % 60)
                                        } else {
                                            format!("{}:{:02}", d / 60, d % 60)
                                        });
                                    }
                                    if !sub.is_empty() {
                                        ui.label(egui::RichText::new(sub.join(" · ")).font(regular(text::CALLOUT)).color(pal.secondary));
                                    }
                                }
                            }
                        });
                    if let Some(i) = info.as_ref().filter(|_| ready) {
                        ui.add_space(10.0);
                        field_label(ui, "Quality");
                        let cur = sheet.media_choice.min(i.choices.len() - 1);
                        let text = |c: &crate::media::MediaChoice| match c.size {
                            Some(s) => format!("{}   ·   about {}", c.label, fmt_bytes(s)),
                            None => c.label.clone(),
                        };
                        egui::ComboBox::from_id_salt("quality").popup_style(menu_style_glass()).icon(popup_chevrons)
                            .selected_text(text(&i.choices[cur]))
                            .width(ui.available_width())
                            .height(360.0)
                            .show_ui(ui, |ui| {
                                menu_anim(ui);
                                for (n, c) in i.choices.iter().enumerate() {
                                    if n > 0
                                        && c.spec.mode != crate::media::MediaMode::Video
                                        && i.choices[n - 1].spec.mode == crate::media::MediaMode::Video
                                    {
                                        ui.separator();
                                    }
                                    if ui.selectable_label(n == cur, text(c)).clicked() {
                                        sheet.media_choice = n;
                                    }
                                }
                            });
                        media_submit = Some(i.choices[cur].clone());
                    }
                } else if single && !first_url.is_empty() && settled && first_url != sheet.probed_url {
                    // ---------------- plain files: look up name and size ----------------
                    sheet.probed_url = first_url.clone();
                    *sheet.probe.lock() = None;
                    engine.probe(
                        first_url.clone(),
                        sheet.referrer.clone(),
                        sheet.cookies.clone(),
                        sheet.user_agent.clone(),
                        sheet.probe.clone(),
                    );
                }

                let probe = sheet.probe.lock().clone().filter(|p| p.url == first_url);
                let probed_name = probe.as_ref().and_then(|p| p.file_name.clone());
                let guessed = if !sheet.file_name.is_empty() {
                    sheet.file_name.clone()
                } else {
                    probed_name.clone().or_else(|| urls.first().map(|u| file_name_from_url(u))).unwrap_or_default()
                };
                let cat = if media_mode {
                    match media_submit.as_ref().map(|c| c.spec.mode) {
                        Some(crate::media::MediaMode::Video) | None => Category::Video,
                        _ => Category::Music,
                    }
                } else {
                    sheet.category.unwrap_or_else(|| Category::from_file_name(&guessed))
                };
                if (r.changed() || probed_name.is_some() || media_mode) && !sheet.dir_touched {
                    sheet.dir = target_dir(&settings, cat).to_string_lossy().to_string();
                }
                if !media_mode && single && !first_url.is_empty() {
                    let (txt, col) = match &probe {
                        None => ("Checking link…".to_string(), pal.secondary),
                        Some(p) if p.error.is_some() => (p.error.clone().unwrap_or_default(), pal.red_text),
                        Some(p) => {
                            let mut s = p.size.map(fmt_bytes).unwrap_or_else(|| "Unknown size".into());
                            s.push_str(if p.resumable { " · Resumable, multi-connection" } else { " · Single connection, can't resume" });
                            (s, pal.secondary)
                        }
                    };
                    ui.add_space(2.0);
                    ui.label(egui::RichText::new(txt).font(regular(text::FOOTNOTE)).color(col));
                }
                if single && !first_url.is_empty() && !detected {
                    checkbox(ui, pal, &mut sheet.force_media, "This is a video or music page");
                }
                ui.add_space(8.0);
                if !media_mode {
                    if single {
                        field_label(ui, "File name");
                        let f = ui.add(
                            egui::TextEdit::singleline(&mut sheet.file_name)
                                .hint_text(if guessed.is_empty() { "Automatic".to_string() } else { guessed.clone() })
                                .desired_width(f32::INFINITY)
                                .margin(Margin::symmetric(10, 6))
                                .background_color(field_fill(pal)),
                        );
                        field_edge(ui, pal, &f);
                        ui.add_space(8.0);
                    } else {
                        ui.label(egui::RichText::new(format!("{} links will be added.", urls.len())).color(pal.secondary));
                        ui.add_space(8.0);
                    }
                }
                field_label(ui, "Save to");
                ui.horizontal(|ui| {
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut sheet.dir)
                            .desired_width(ui.available_width() - 96.0)
                            .margin(Margin::symmetric(10, 6))
                            .background_color(field_fill(pal)),
                    );
                    field_edge(ui, pal, &r);
                    if r.changed() {
                        sheet.dir_touched = true;
                    }
                    if pill(ui, pal, "Choose…", false).clicked() {
                        if let Some(p) = rfd::FileDialog::new().set_directory(&sheet.dir).pick_folder() {
                            sheet.dir = p.to_string_lossy().to_string();
                            sheet.dir_touched = true;
                        }
                    }
                });
                if !media_mode {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        field_label(ui, "Category");
                        let shown = match sheet.category {
                            Some(c) => c.name().to_string(),
                            None if single => format!("{} (auto)", cat.name()),
                            None => "Automatic".to_string(),
                        };
                        egui::ComboBox::from_id_salt("cat").popup_style(menu_style_glass()).icon(popup_chevrons).selected_text(shown).width(150.0).show_ui(ui, |ui| {
                            menu_anim(ui);
                            if ui.selectable_label(sheet.category.is_none(), "Automatic").clicked() {
                                sheet.category = None;
                            }
                            for c in Category::ALL {
                                if ui.selectable_label(sheet.category == Some(c), c.name()).clicked() {
                                    sheet.category = Some(c);
                                    if !sheet.dir_touched {
                                        sheet.dir = target_dir(&settings, c).to_string_lossy().to_string();
                                    }
                                }
                            }
                        });
                        ui.add_space(16.0);
                        field_label(ui, "Connections");
                        ui.horizontal(|ui| {
                            let mut v = sheet.connections as f64;
                            if apple_slider(ui, pal, &mut v, 1.0, 32.0, 160.0).changed() {
                                sheet.connections = v as u8;
                            }
                            ui.label(egui::RichText::new(sheet.connections.to_string()).color(pal.secondary));
                        });
                    });
                }
                ui.add_space(18.0);
                let ok = !urls.is_empty() && (!media_mode || media_submit.is_some());
                if let Some(r) = &sheet.referrer {
                    ui.add(egui::Label::new(egui::RichText::new(format!("From {r}")).font(regular(text::CALLOUT)).color(pal.secondary)).truncate());
                    ui.add_space(4.0);
                }
                if ui.add_enabled_ui(ok, |ui| mac_button(ui, pal, "Download", MacBtn::Primary)).inner.clicked() {
                    submit = Some(true);
                }
                ui.add_space(2.0);
                ui.columns(2, |c| {
                    if mac_button(&mut c[0], pal, "Cancel", MacBtn::Plain).clicked() {
                        close = true;
                    }
                    if c[1].add_enabled_ui(ok, |ui| mac_button(ui, pal, "Add to Queue", MacBtn::Plain)).inner.clicked() {
                        submit = Some(false);
                    }
                });
                if ui.input(|i| i.key_pressed(Key::Enter) && i.modifiers.command) && ok {
                    submit = Some(true);
                }
                if !media_mode {
                    media_submit = None;
                }
                urls
            });
        if modal.should_close() {
            close = true;
        }
        if closing.is_some() {
            return;
        }
        if let Some(start_now) = submit {
            let urls = modal.inner;
            let n = urls.len();
            for u in urls {
                // The chosen quality for a single video page; batches of video
                // links get the best quality.
                let media = match &media_submit {
                    Some(c) => Some(c.spec.clone()),
                    None if crate::media::is_media_url(&u) => Some(crate::media::MediaSpec {
                        mode: crate::media::MediaMode::Video,
                        height: None,
                        title: String::new(),
                        kbps: None,
                        portrait: false,
                        name: None,
                        est: None,
                    }),
                    None => None,
                };
                let (file_name, category) = match &media {
                    Some(spec) => {
                        let ext = match spec.mode {
                            crate::media::MediaMode::Video => "mp4",
                            crate::media::MediaMode::Audio => "m4a",
                            crate::media::MediaMode::Mp3 => "mp3",
                        };
                        let base = if spec.title.is_empty() {
                            let host = url::Url::parse(&u).ok().and_then(|x| x.host_str().map(|h| h.trim_start_matches("www.").to_string()));
                            format!("Video from {}", host.unwrap_or_default())
                        } else {
                            sanitize_file_name(&spec.title)
                        };
                        let cat = if spec.mode == crate::media::MediaMode::Video { Category::Video } else { Category::Music };
                        (Some(format!("{base}.{ext}")), Some(cat))
                    }
                    None => (
                        if n == 1 && !sheet.file_name.trim().is_empty() { Some(sheet.file_name.clone()) } else { None },
                        sheet.category,
                    ),
                };
                self.engine.add(NewDownload {
                    file_name,
                    url: u,
                    dir: PathBuf::from(sheet.dir.trim()),
                    category,
                    connections: sheet.connections,
                    start_now,
                    referrer: sheet.referrer.clone(),
                    cookies: sheet.cookies.clone(),
                    user_agent: sheet.user_agent.clone(),
                    media,
                });
            }
            if !start_now {
                self.toast(format!("Added {n} to the queue"));
            }
            close = true;
        }
        if goto_settings {
            close = true;
            self.view = View::Settings;
        }
        if let Some(b) = use_browser {
            // The user chose a browser: remember it and read the page again.
            self.engine.inner.state.lock().settings.media_cookies_browser = b;
            self.engine.save_now();
            if let Some(sheet) = self.add.as_mut() {
                sheet.media_url.clear();
                *sheet.media_info.lock() = None;
            }
        }
        if close {
            self.begin_close(ctx, "add");
        }
    }

    fn quit_sheet(&mut self, ctx: &egui::Context, pal: &Pal, active: usize) {
        if self.close_done(ctx, "quit") {
            self.quit_dialog = false;
            return;
        }
        let closing = self.closing.get("quit").copied();
        let mut choice = None;
        let m = self::sheet(ctx, pal, "quit", closing, |ui| {
            ui.set_width(300.0);
            alert_icon(ui, pal, pal.accent, None);
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new("Quit Fast Download Manager?").font(bold(text::HEADLINE)));
                ui.add_space(4.0);
                let n = if active == 1 { "1 download is".to_string() } else { format!("{active} downloads are") };
                ui.label(
                    egui::RichText::new(format!("{n} in progress. They will pause and resume the next time you open the app."))
                        .color(pal.secondary),
                );
            });
            ui.add_space(16.0);
            let (cancel, quit) = alert_buttons(ui, pal, "Quit", MacBtn::Primary);
            if quit {
                choice = Some(true);
            }
            if cancel {
                choice = Some(false);
            }
        });
        if m.should_close() {
            choice = Some(false);
        }
        if closing.is_some() {
            return;
        }
        match choice {
            Some(true) => {
                self.quit_dialog = false;
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Some(false) => self.begin_close(ctx, "quit"),
            None => {}
        }
    }

    /// "Clear downloads": removes finished and failed entries from the list (never active,
    /// queued or paused ones), optionally deleting the downloaded files too.
    fn clear_downloads_dialog(&mut self, ctx: &egui::Context, pal: &Pal, downloads: &[Download]) {
        if self.close_done(ctx, "clear") {
            self.clear_dialog = None;
        }
        let Some(mut delete_files) = self.clear_dialog else { return };
        let closing = self.closing.get("clear").copied();
        let (done, failed) = if closing.is_some() {
            self.clear_snapshot.clone()
        } else {
            (
                downloads.iter().filter(|d| d.status == Status::Completed).map(|d| d.id).collect::<Vec<_>>(),
                downloads.iter().filter(|d| d.status == Status::Failed).map(|d| d.id).collect::<Vec<_>>(),
            )
        };
        let total = done.len() + failed.len();
        let mut go = false;
        let mut cancel = false;
        let m = self::sheet(ctx, pal, "clear", closing, |ui| {
            ui.set_width(320.0);
            alert_icon(ui, pal, if delete_files { pal.red } else { pal.accent }, Some(Ico::Trash));
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new("Clear Downloads").font(bold(text::HEADLINE)));
                ui.add_space(4.0);
                if total == 0 {
                    ui.label(egui::RichText::new("There are no finished or failed downloads to clear.").color(pal.secondary));
                } else {
                    ui.label(
                        egui::RichText::new(format!(
                            "This removes {} finished and {} failed download{} from the list. Downloads that are running, queued or paused are not touched.",
                            done.len(),
                            failed.len(),
                            if total == 1 { "" } else { "s" }
                        ))
                        .color(pal.secondary),
                    );
                }
            });
            if total > 0 {
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.data_mut(|d| d.insert_temp(egui::Id::unique("fdm-row-label"), "Also delete the files from disk".to_string()));
                    toggle(ui, pal, &mut delete_files);
                    ui.data_mut(|d| d.remove::<String>(egui::Id::unique("fdm-row-label")));
                    ui.label("Also delete the files from disk");
                });
                if delete_files {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("The downloaded files will be moved to the Recycle Bin.").font(regular(text::BODY)).color(pal.red_text));
                }
            }
            ui.add_space(16.0);
            if total > 0 {
                let (no, yes) = if delete_files {
                    alert_buttons(ui, pal, "Delete Files", MacBtn::DangerOn)
                } else {
                    alert_buttons(ui, pal, "Clear List", MacBtn::Primary)
                };
                cancel |= no;
                go |= yes;
            } else {
                cancel |= mac_button(ui, pal, "Done", MacBtn::Plain).clicked();
            }
        });
        if m.should_close() {
            cancel = true;
        }
        if closing.is_some() {
            return;
        }
        self.clear_dialog = Some(delete_files);
        if go {
            self.clear_snapshot = (done.clone(), failed.clone());
            for id in done.into_iter().chain(failed) {
                self.engine.remove(id, delete_files);
                self.selected.retain(|x| *x != id);
            }
            self.begin_close(ctx, "clear");
        } else if cancel {
            self.clear_snapshot = (done, failed);
            self.begin_close(ctx, "clear");
        }
    }

    /// Asks before removing something that loses data: files, or the part of an unfinished download.
    fn confirm_dialog(&mut self, ctx: &egui::Context, pal: &Pal, downloads: &[Download]) {
        if self.close_done(ctx, "remove") {
            self.confirm = None;
        }
        let Some(c) = self.confirm.clone() else { return };
        let closing = self.closing.get("remove").copied();
        if closing.is_none() {
            let found: Vec<&Download> = downloads.iter().filter(|d| c.ids.contains(&d.id)).collect();
            let n = found.len();
            if n == 0 {
                self.confirm = None;
                return;
            }
            let name = &found[0].file_name;
            let partial = found.iter().filter(|d| d.has_partial()).count();
            self.confirm_text = match (c.delete, n) {
                (true, 1) => ("Delete This Download?".into(), format!("“{name}” will be removed from the list and its file moved to the Recycle Bin.")),
                (true, _) => (format!("Delete {n} Downloads?"), "They will be removed from the list and their files moved to the Recycle Bin.".into()),
                (false, 1) => ("Remove This Download?".into(), format!("“{name}” isn't finished. The part already downloaded will be moved to the Recycle Bin.")),
                (false, _) => (
                    format!("Remove {n} Downloads?"),
                    format!("{partial} of them {} finished, so the part already downloaded will be moved to the Recycle Bin. Finished files stay where they are.", if partial == 1 { "isn't" } else { "aren't" }),
                ),
            };
        }
        let (title, body) = self.confirm_text.clone();
        let mut choice = None;
        let m = self::sheet(ctx, pal, "remove", closing, |ui| {
            ui.set_width(300.0);
            alert_icon(ui, pal, pal.red, Some(Ico::Warn));
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new(title).font(bold(text::HEADLINE)));
                ui.add_space(4.0);
                ui.label(egui::RichText::new(body).color(pal.secondary));
            });
            ui.add_space(16.0);
            let (cancel, yes) = alert_buttons(ui, pal, if c.delete { "Delete" } else { "Remove" }, MacBtn::DangerOn);
            if yes {
                choice = Some(true);
            }
            if cancel {
                choice = Some(false);
            }
        });
        if m.should_close() {
            choice = Some(false);
        }
        if closing.is_some() {
            return;
        }
        if choice == Some(true) {
            self.forget(&c.ids, c.delete);
        }
        if choice.is_some() {
            self.begin_close(ctx, "remove");
        }
    }

    fn forget(&mut self, ids: &[DownloadId], delete_files: bool) {
        for id in ids {
            self.engine.remove(*id, delete_files);
        }
        self.selected.retain(|x| !ids.contains(x));
    }

    fn change_sort(&mut self, by: Option<u8>) {
        let mut st = self.engine.inner.state.lock();
        match by {
            Some(by) => {
                st.settings.sort = by;
                st.settings.sort_reverse = false;
            }
            None => st.settings.sort_reverse = !st.settings.sort_reverse,
        }
        st.mark_dirty();
    }

    fn click_row(&mut self, id: DownloadId, ctrl: bool, shift: bool) {
        if shift && self.anchor.is_some() {
            self.select_to(id);
        } else if ctrl {
            if !self.selected.contains(&id) {
                self.selected.push(id);
            } else {
                self.selected.retain(|x| *x != id);
            }
            self.anchor = Some(id);
        } else {
            // a second click on the only selected row clears it (and closes the Info pane)
            self.selected = if self.selected == [id] { vec![] } else { vec![id] };
            self.anchor = Some(id);
        }
        self.cursor = Some(id);
    }

    /// Selects everything between the anchor and `id`.
    fn select_to(&mut self, id: DownloadId) {
        let at = |x: Option<DownloadId>| x.and_then(|x| self.order.iter().position(|o| *o == x));
        if let Some(b) = at(Some(id)) {
            let a = at(self.anchor).unwrap_or(b);
            self.selected = self.order[a.min(b)..=a.max(b)].to_vec();
        }
    }

    /// Arrows, Delete, Ctrl+A and Escape on the list.
    fn list_keys(&mut self, ctx: &egui::Context, typing: bool, actions: &mut Vec<Action>) {
        let busy = self.add.is_some() || self.confirm.is_some() || self.clear_dialog.is_some() || self.quit_dialog || self.net_guide;
        if typing || busy || self.view == View::Settings || self.order.is_empty() || egui::Popup::is_any_open(ctx) {
            return;
        }
        let key = |m: egui::Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        if key(egui::Modifiers::COMMAND, Key::A) {
            self.selected = self.order.clone();
        }
        // Shift first: a plain match would also take it.
        let step = if key(egui::Modifiers::SHIFT, Key::ArrowDown) {
            Some((1, true))
        } else if key(egui::Modifiers::SHIFT, Key::ArrowUp) {
            Some((-1, true))
        } else if key(egui::Modifiers::NONE, Key::ArrowDown) {
            Some((1, false))
        } else if key(egui::Modifiers::NONE, Key::ArrowUp) {
            Some((-1, false))
        } else {
            None
        };
        if let Some((by, extend)) = step {
            let now = self.cursor.filter(|c| self.selected.contains(c)).and_then(|c| self.order.iter().position(|o| *o == c));
            let next = match now {
                Some(i) => (i as isize + by).clamp(0, self.order.len() as isize - 1) as usize,
                None if by > 0 => 0,
                None => self.order.len() - 1,
            };
            let id = self.order[next];
            if extend && self.anchor.is_some() {
                self.select_to(id);
            } else {
                self.selected = vec![id];
                self.anchor = Some(id);
            }
            self.cursor = Some(id);
            self.scroll_to = Some(id);
            // the arrows belong to the list here, not to keyboard focus
            ctx.memory_mut(|m| {
                if let Some(f) = m.focused() {
                    m.surrender_focus(f);
                }
            });
        }
        // Return opens a finished file and Space pauses or resumes, as long as no button holds the keyboard.
        if !self.selected.is_empty() && ctx.memory(|m| m.focused()).is_none() {
            let picked: Vec<Download> = self.last_downloads.iter().filter(|d| self.selected.contains(&d.id)).cloned().collect();
            if let [d] = &picked[..] {
                if d.status == Status::Completed && key(egui::Modifiers::NONE, Key::Enter) {
                    actions.push(Action::Open(d.final_path()));
                }
            }
            if picked.iter().any(|d| d.status != Status::Completed) && key(egui::Modifiers::NONE, Key::Space) {
                let any_running = picked.iter().any(|d| d.status.is_active() || d.status == Status::Queued);
                for d in &picked {
                    match d.status {
                        Status::Completed => {}
                        s if any_running => {
                            if s.is_active() || s == Status::Queued {
                                actions.push(Action::Pause(d.id));
                            }
                        }
                        _ => actions.push(Action::Start(d.id)),
                    }
                }
            }
        }
        if !self.selected.is_empty() {
            if key(egui::Modifiers::NONE, Key::Delete) {
                actions.push(Action::Delete(self.selected.clone()));
            }
            if key(egui::Modifiers::NONE, Key::Escape) {
                self.selected.clear();
            }
        }
    }

    // -----------------------------------------------------------------------
    // Settings page (inset grouped, like System Settings)
    // -----------------------------------------------------------------------

    fn settings_page(&mut self, ui: &mut Ui, pal: &Pal, mut s: Settings, band: Rect, corner_ne: u8) {
        let before = serde_json::to_string(&s).unwrap_or_default();
        let column = ui.available_width().min(660.0);
        let indent = ((ui.available_width() - column) / 2.0).floor();
        let content = ui.available_rect_before_wrap();
        let page_rect = Rect::from_min_max(pos2(content.left(), band.top()), content.max);
        let bar_area = Rect::from_min_max(pos2(content.left(), band.bottom()), content.max);
        let mut under = ui.new_child(egui::UiBuilder::new().max_rect(page_rect));
        under.set_clip_rect(Rect::from_min_max(band.min, pos2(band.right(), content.bottom())));
        under.spacing_mut().scroll.fade.strength = 0.0;
        elastic(&mut under, "settings", |ui, en| egui::ScrollArea::vertical().auto_shrink([false, false]).scroll([false, en]).scroll_bar_rect(bar_area).show(ui, |ui| {
            ui.add_space(space::BAND + 10.0);
            ui.horizontal_top(|ui| {
            ui.add_space(indent);
            ui.vertical(|ui| {
            ui.set_width(column);
            group(ui, pal, "Downloads", |ui| {
                grow(ui, pal, "Download folder", true, |ui| {
                    if pill(ui, pal, "Change…", false).clicked() {
                        if let Some(p) = rfd::FileDialog::new().set_directory(&s.download_dir).pick_folder() {
                            s.download_dir = p;
                        }
                    }
                    let max_w = (ui.available_width() * 0.55).max(60.0);
                    ui.allocate_ui(vec2(max_w, 24.0), |ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(s.download_dir.display().to_string()).color(pal.secondary),
                            )
                            .truncate(),
                        )
                        .on_hover_text(s.download_dir.display().to_string());
                    });
                });
                grow(ui, pal, "Sort into category folders", true, |ui| {
                    toggle(ui, pal, &mut s.category_folders);
                });
                grow(ui, pal, "Simultaneous downloads", true, |ui| {
                    ui.label(egui::RichText::new(s.max_concurrent.to_string()).color(pal.secondary));
                    let mut v = s.max_concurrent as f64;
                    if apple_slider(ui, pal, &mut v, 1.0, 10.0, 150.0).changed() {
                        s.max_concurrent = v as usize;
                    }
                });
                grow(ui, pal, "Connections per download", true, |ui| {
                    ui.label(egui::RichText::new(s.connections.to_string()).color(pal.secondary));
                    let mut v = s.connections as f64;
                    if apple_slider(ui, pal, &mut v, 1.0, 32.0, 150.0).changed() {
                        s.connections = v as u8;
                    }
                });
                grow(ui, pal, "Retries on error", false, |ui| {
                    ui.label(egui::RichText::new(s.max_retries.to_string()).color(pal.secondary));
                    let mut v = s.max_retries as f64;
                    if apple_slider(ui, pal, &mut v, 0.0, 20.0, 150.0).changed() {
                        s.max_retries = v as u32;
                    }
                });
            });
            group(ui, pal, "Speed", |ui| {
                let mut limited = s.speed_limit_kib > 0;
                grow(ui, pal, "Limit download speed", true, |ui| {
                    if toggle(ui, pal, &mut limited).changed() {
                        s.speed_limit_kib = if limited { 1024 } else { 0 };
                    }
                });
                grow(ui, pal, "Maximum speed", false, |ui| {
                    // Edit a copy: a DragValue clamps its value to the range every
                    // frame, which would silently turn "no limit" (0) into 16 KB/s.
                    let mut v = s.speed_limit_kib.max(16);
                    let r = ui.add_enabled(limited, egui::DragValue::new(&mut v).range(16..=10_000_000).speed(32).suffix(" KB/s"));
                    if limited && r.changed() {
                        s.speed_limit_kib = v;
                    }
                });
            });
            group(ui, pal, "Scheduler", |ui| {
                grow(ui, pal, "Start the queue every day at", true, |ui| {
                    time_picker(ui, &mut s.schedule.start_hour, &mut s.schedule.start_minute, "start");
                    toggle(ui, pal, &mut s.schedule.enabled);
                });
                grow(ui, pal, "Stop all downloads at", false, |ui| {
                    time_picker(ui, &mut s.schedule.stop_hour, &mut s.schedule.stop_minute, "stop");
                    toggle(ui, pal, &mut s.schedule.stop_enabled);
                });
            });
            group(ui, pal, "System", |ui| {
                if cfg!(windows) {
                    grow(ui, pal, "Start with Windows, hidden in the tray", true, |ui| {
                        if toggle(ui, pal, &mut s.start_with_windows).changed() {
                            if let Err(e) = crate::platform::set_autostart(s.start_with_windows) {
                                s.start_with_windows = !s.start_with_windows;
                                self.toast(format!("Couldn't change Start with Windows: {e}"));
                            }
                        }
                    });
                }
                grow(ui, pal, "Keep the computer awake while downloading", false, |ui| {
                    toggle(ui, pal, &mut s.keep_awake);
                });
            });
            group(ui, pal, "Capture", |ui| {
                grow(ui, pal, "Watch the clipboard for download links", true, |ui| {
                    toggle(ui, pal, &mut s.clipboard_monitor);
                });
                grow(ui, pal, "Small rename / location window for browser downloads", true, |ui| {
                    toggle(ui, pal, &mut s.quick_popup);
                });
                grow(ui, pal, "Pop up when a download finishes or fails (while in the tray)", true, |ui| {
                    toggle(ui, pal, &mut s.finish_popup);
                });
                grow(ui, pal, "Ask before downloading a copied link", true, |ui| {
                    toggle(ui, pal, &mut s.confirm_clipboard_downloads);
                });
                grow(ui, pal, "Confirm downloads sent by the browser", true, |ui| {
                    toggle(ui, pal, &mut s.confirm_browser_downloads);
                });
                grow(ui, pal, "Show Download video pop-up on videos", false, |ui| {
                    toggle(ui, pal, &mut s.video_popup);
                });
            });
            group(ui, pal, "Video & Audio", |ui| {
                grow(ui, pal, "Sign-in cookies for private or age-restricted videos", true, |ui| {
                    let browsers: &[(&str, &str)] = &[
                        ("", "None"),
                        ("firefox", "Firefox"),
                        ("chrome", "Chrome"),
                        ("edge", "Edge"),
                        ("brave", "Brave"),
                        ("opera", "Opera"),
                        ("vivaldi", "Vivaldi"),
                        ("safari", "Safari"),
                    ];
                    let cur = browsers.iter().find(|b| b.0 == s.media_cookies_browser).map(|b| b.1).unwrap_or("None");
                    egui::ComboBox::from_id_salt("cookies").popup_style(menu_style_glass()).icon(popup_chevrons).selected_text(cur).width(110.0).show_ui(ui, |ui| {
                        menu_anim(ui);
                        for (k, v) in browsers {
                            if ui.selectable_label(s.media_cookies_browser == *k, *v).clicked() {
                                s.media_cookies_browser = k.to_string();
                            }
                        }
                    });
                });
                grow(ui, pal, "Video download tools", false, |ui| {
                    if pill(ui, pal, "Update Now", false).clicked() {
                        self.engine.update_media_engine();
                        self.toast("Checking for newer video tools…");
                    }
                    let tools = crate::media::tools_dir(self.engine.data_dir());
                    let y = tools.join(if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" }).exists();
                    let f = tools.join(if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" }).exists();
                    let t = match (y, f) {
                        (true, true) => "Installed",
                        (true, false) => "Converter added on your first 4K or MP3 download",
                        _ => "Added automatically on first use",
                    };
                    ui.label(egui::RichText::new(t).color(pal.secondary));
                });
                ui.label(
                    egui::RichText::new(
                        "YouTube (up to 8K, Shorts), Instagram Reels, TikTok, Facebook, X, Reddit, Vimeo and 1,000+ other sites. Paste a link, or right-click a page in your browser.",
                    )
                    .font(regular(text::BODY))
                    .color(pal.secondary),
                );
                ui.add_space(8.0);
            });
            self.networks_group(ui, pal, &mut s);
            group(ui, pal, "Browser", |ui| {
                if self.browsers.is_none() {
                    self.browsers = Some(integration::installed_browsers());
                }
                let browsers = self.browsers.clone().unwrap_or_default();
                if browsers.is_empty() {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("No supported browser found (Chrome, Edge, Brave, Firefox, Vivaldi, Opera).").color(pal.secondary));
                }
                let n = browsers.len();
                for (i, (b, exe)) in browsers.iter().enumerate() {
                    grow(ui, pal, b.name(), i + 1 < n, |ui| {
                        if pill(ui, pal, &format!("Add to {}", b.name()), true).clicked() {
                            match integration::add_to_browser(self.engine.data_dir(), *b, exe) {
                                Ok(dir) => {
                                    let path = dir.display().to_string();
                                    let copied = copy_to_clipboard(&path);
                                    self.browser_steps = Some((*b, path));
                                    self.toast(if copied { "Folder path copied" } else { "Couldn't copy the path. Use Copy Path Again" });
                                }
                                Err(e) => self.toast(format!("Couldn't set up {}: {e}", b.name())),
                            }
                        }
                    });
                }
                if let Some((b, dir)) = self.browser_steps.clone() {
                    ui.add_space(6.0);
                    egui::Frame::new()
                        .fill(alpha(pal.accent, if pal.dark { 0.16 } else { 0.08 }))
                        .corner_radius(CornerRadius::same(radius::CONTROL))
                        .inner_margin(Margin::symmetric(12, 10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(egui::RichText::new(format!("Almost done in {}", b.name())).font(bold(text::BODY)));
                            ui.label(egui::RichText::new(b.steps()).color(pal.secondary));
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.add(egui::Label::new(egui::RichText::new(&dir).font(FontId::monospace(11.5))).truncate());
                            });
                            ui.horizontal(|ui| {
                                if pill(ui, pal, "Copy Path Again", false).clicked() {
                                    let copied = copy_to_clipboard(&dir);
                                    self.toast(if copied { "Folder path copied" } else { "Couldn't copy the path" });
                                }
                                if pill(ui, pal, "Show Folder", false).clicked() {
                                    open_path(std::path::Path::new(&dir));
                                }
                                if pill(ui, pal, "Done", false).clicked() {
                                    self.browser_steps = None;
                                }
                            });
                        });
                }
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(
                        "The app connects itself to every browser and opens the right page. Browsers only install \
                         extensions without any click when they come from their store (Chrome Web Store, Edge \
                         Add-ons, Firefox Add-ons), so the browser asks for one confirmation here.",
                    )
                    .font(regular(text::FOOTNOTE))
                    .color(pal.secondary),
                );
                ui.add_space(8.0);
            });
            group(ui, pal, "Appearance", |ui| {
                grow(ui, pal, "Appearance", true, |ui| {
                    let mut cur = s.theme;
                    if segmented(ui, pal, &mut cur, &[(0u8, "Automatic"), (1, "Light"), (2, "Dark")]) {
                        s.theme = cur;
                    }
                });
                grow(ui, pal, "Dark style", true, |ui| {
                    let mut cur = s.dark_style;
                    if segmented(ui, pal, &mut cur, &DARK_STYLES) {
                        s.dark_style = cur;
                    }
                });
                grow(ui, pal, "Accent color", true, |ui| {
                    for i in (0..ACCENT_NAMES.len()).rev() {
                        let (r, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                        let col = accent_color(i as u8, pal.dark);
                        let (hov, press) = feel(ui, &resp);
                        ui.painter().circle_filled(r.center(), 9.5 + hov - 1.5 * press, col);
                        let ring = anim::tween(ui.ctx(), resp.id.with("ring"), (s.accent as usize == i) as u8 as f32, moving(0.3), SPRING);
                        if ring > 0.01 {
                            ui.painter().circle_stroke(r.center(), 9.0 + 3.0 * ring, Stroke::new(2.0, alpha(col, ring.min(1.0))));
                        }
                        focus_ring(ui, &resp, r, 13.0, pal.accent);
                        let on = s.accent as usize == i;
                        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, ACCENT_NAMES[i]));
                        if resp.on_hover_text(ACCENT_NAMES[i]).clicked() {
                            s.accent = i as u8;
                        }
                    }
                });
                grow(ui, pal, "Reduce motion", true, |ui| {
                    toggle(ui, pal, &mut s.reduce_motion);
                });
                grow(ui, pal, "Text size", true, |ui| {
                    let mut cur = [0.9f32, 1.0, 1.15, 1.3].iter().position(|v| (s.ui_scale - v).abs() < 0.01).unwrap_or(1);
                    if segmented(ui, pal, &mut cur, &[(0usize, "Small"), (1, "Default"), (2, "Large"), (3, "Largest")]) {
                        s.ui_scale = [0.9f32, 1.0, 1.15, 1.3][cur];
                    }
                });
                if cfg!(windows) {
                    grow(ui, pal, "Window buttons", true, |ui| {
                        segmented(ui, pal, &mut s.window_buttons, &[(0u8, "macOS"), (1, "Windows")]);
                    });
                    grow(ui, pal, "Translucent sidebar", false, |ui| {
                        toggle(ui, pal, &mut s.sidebar_blur);
                    });
                } else {
                    grow(ui, pal, "Translucent sidebar (restart to apply)", false, |ui| {
                        toggle(ui, pal, &mut s.vibrancy);
                    });
                }
            });
            group(ui, pal, "About", |ui| {
                grow(ui, pal, "Fast Download Manager", true, |ui| {
                    ui.label(egui::RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION"))).color(pal.secondary));
                });
                grow(ui, pal, "Brought to you by @gadgetcue", true, |ui| {
                    if pill(ui, pal, "YouTube @gadgetcue", false).clicked() {
                        open_path(std::path::Path::new("https://www.youtube.com/@gadgetcue"));
                    }
                    if pill(ui, pal, "Instagram @gadgetcue", false).clicked() {
                        open_path(std::path::Path::new("https://www.instagram.com/gadgetcue"));
                    }
                });
                grow(ui, pal, "App data (downloads list, settings, video tools)", false, |ui| {
                    if pill(ui, pal, "Show Folder", false).clicked() {
                        open_path(self.engine.data_dir());
                    }
                });
            });
            ui.add_space(20.0);
            });
            });
        }));
        toolbar_glass(ui, pal, band, corner_ne);
        ui.painter().text(pos2(content.left(), band.center().y), Align2::LEFT_CENTER, "Settings", display(text::PAGE), pal.label);
        if serde_json::to_string(&s).unwrap_or_default() != before {
            let mut st = self.engine.inner.state.lock();
            st.settings = s;
            st.mark_dirty();
        }
    }
}

fn time_picker(ui: &mut Ui, h: &mut u8, m: &mut u8, id: &str) {
    ui.push_id(id, |ui| {
        ui.add(egui::DragValue::new(m).range(0..=59).custom_formatter(|n, _| format!("{n:02}")));
        ui.label(":");
        ui.add(egui::DragValue::new(h).range(0..=23).custom_formatter(|n, _| format!("{n:02}")));
    });
}

/// An inset-grouped section with a caption.
fn group(ui: &mut Ui, pal: &Pal, title: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_space(16.0);
        ui.label(egui::RichText::new(title).font(bold(text::CALLOUT)).color(pal.secondary));
    });
    ui.add_space(4.0);
    let width = ui.available_width();
    egui::Frame::new()
        .fill(pal.well)
        .corner_radius(CornerRadius::same(radius::CARD))
        .shadow(cap_shadow(pal))
        .inner_margin(Margin::symmetric(16, 4))
        .show(ui, |ui| {
            ui.set_width(width - 32.0);
            add(ui);
        });
    ui.add_space(20.0);
}

/// A settings row: label on the left, controls right-aligned.
fn grow(ui: &mut Ui, pal: &Pal, label: &str, separator: bool, add: impl FnOnce(&mut Ui)) {
    let w = ui.available_width();
    let (row, _) = ui.allocate_exact_size(vec2(w, 46.0), Sense::hover());
    // Controls first (right-aligned), then the label gets whatever width is left.
    let mut right =
        ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::right_to_left(egui::Align::Center)));
    // switches and sliders in this row are read out with its label
    right.data_mut(|d| d.insert_temp(egui::Id::unique("fdm-row-label"), label.to_string()));
    add(&mut right);
    right.data_mut(|d| d.remove::<String>(egui::Id::unique("fdm-row-label")));
    let used = right.min_rect().width();
    let label_rect = Rect::from_min_size(row.min, vec2((w - used - 12.0).max(40.0), row.height()));
    let mut left =
        ui.new_child(egui::UiBuilder::new().max_rect(label_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
    left.add(egui::Label::new(label).truncate());
    if separator {
        ui.painter().line_segment(
            [pos2(row.left(), row.bottom() + 0.5), pos2(row.right(), row.bottom() + 0.5)],
            Stroke::new(0.5, pal.separator),
        );
    }
}

/// Re-tint the system backdrop after a light/dark switch.
fn refresh_vibrancy(frame: &eframe::Frame, dark: bool, bar: Color32, text: Color32) {
    #[cfg(target_os = "windows")]
    {
        set_titlebar_dark(frame, dark);
        set_titlebar_colors(frame, bar, text);
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (frame, dark, bar, text);
}

/// Only the space around a sheet's contents: `sheet` paints the glass itself.
fn sheet_frame() -> egui::Frame {
    egui::Frame::new().inner_margin(Margin::same(space::XL as i8))
}

impl FdmApp {
    /// Settings › Networks: use several connections (5G phones, Wi-Fi, Ethernet) at once.
    fn networks_group(&mut self, ui: &mut Ui, pal: &Pal, s: &mut Settings) {
        if self.adapters.0.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
            self.adapters = (Some(Instant::now()), crate::net::adapters());
            ui.ctx().request_repaint_after(Duration::from_secs(3));
        }
        let adapters = self.adapters.1.clone();
        let speeds = self.engine.inner.state.lock().net_speeds.clone();
        group(ui, pal, "Networks", |ui| {
            grow(ui, pal, "Combine internet connections", true, |ui| {
                toggle(ui, pal, &mut s.bond_networks);
                if pill(ui, pal, "Setup Guide", false).clicked() {
                    self.net_guide = true;
                }
            });
            if adapters.is_empty() {
                ui.label(egui::RichText::new("No network connections found.").color(pal.secondary));
            }
            let n = adapters.len();
            for (i, a) in adapters.iter().enumerate() {
                let mut on = s.networks.contains(&a.name);
                let speed = speeds.iter().find(|(k, _)| *k == a.name).map(|x| x.1).unwrap_or(0.0);
                let label = format!("{}  ·  {}", a.name, a.ip);
                grow(ui, pal, &label, i + 1 < n, |ui| {
                    ui.add_enabled_ui(s.bond_networks, |ui| {
                        if toggle(ui, pal, &mut on).changed() {
                            if on {
                                s.networks.push(a.name.clone());
                            } else {
                                s.networks.retain(|x| x != &a.name);
                            }
                        }
                    });
                    if s.bond_networks && on && speed > 1.0 {
                        ui.label(egui::RichText::new(format!("↓ {}/s", fmt_bytes(speed as u64))).color(pal.green_text));
                    }
                });
            }
            ui.label(
                egui::RichText::new(
                    "Connect each network first (for example two phones over USB tethering, Wi-Fi and a LAN cable). \
                     Each download's connections are spread across the networks you turn on, and faster networks \
                     automatically take over more of the file. Works with servers that allow multiple connections.",
                )
                .font(regular(text::FOOTNOTE))
                .color(pal.secondary),
            );
            ui.add_space(8.0);
        });
    }
}

/// A content card: large radius and a soft shadow.
fn card(p: &egui::Painter, r: Rect, pal: &Pal) {
    p.add(cap_shadow(pal).as_shape(r, CornerRadius::same(radius::CARD)));
    p.rect_filled(r, radius::CARD as f32, pal.card);
}

/// Empty toolbar space moves the window; a double click maximises it.
/// Call before adding widgets there, so they stay on top.
fn drag_area(ui: &Ui, rect: Rect, id: &str) {
    let r = ui.interact(rect, egui::Id::unique(id), Sense::click_and_drag());
    if r.double_clicked() {
        let max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
        #[cfg(windows)]
        {
            let _ = max;
            crate::drag::toggle_maximise(MAIN_WINDOW.load(AtOrd::Relaxed));
        }
        #[cfg(not(windows))]
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
    } else if r.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
}

/// Close, minimise and zoom, as on a Mac window: flat 12 px circles, 20 px apart.
#[cfg(windows)]
fn traffic_lights(ui: &mut Ui, pal: &Pal, at: Pos2) {
    let group = Rect::from_min_size(at - vec2(10.0, 10.0), vec2(60.0, 20.0));
    let over = ui.rect_contains_pointer(group);
    let focused = ui.input(|i| i.focused);
    let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
    // (tip, fill, border, pressed)
    let lights: [(&str, [u8; 3], [u8; 3], [u8; 3]); 3] = [
        ("Close", [255, 95, 87], [224, 68, 62], [191, 76, 70]),
        ("Minimize", [254, 188, 46], [222, 161, 35], [191, 141, 35]),
        (if maximized { "Restore" } else { "Zoom" }, [40, 200, 64], [26, 171, 41], [30, 150, 48]),
    ];
    let rgb = |c: [u8; 3]| Color32::from_rgb(c[0], c[1], c[2]);
    for (i, (tip, fill, border, pressed)) in lights.into_iter().enumerate() {
        let center = at + vec2(i as f32 * 20.0, 0.0);
        let r = ui.interact(Rect::from_center_size(center, vec2(20.0, 22.0)), egui::Id::unique(("fdm-light", i)), Sense::click());
        let (col, rim) = if r.is_pointer_button_down_on() {
            (rgb(pressed), rgb(pressed))
        } else if focused || over {
            (rgb(fill), rgb(border))
        } else {
            let g = if pal.dark { Color32::from_rgb(74, 74, 74) } else { Color32::from_rgb(206, 206, 206) };
            (g, g)
        };
        let p = ui.painter();
        p.circle(center, 5.75, col, Stroke::new(0.5, rim));
        if over {
            let ink = Color32::from_black_alpha(140);
            match i {
                0 => {
                    rline(p, &[center + vec2(-2.5, -2.5), center + vec2(2.5, 2.5)], 1.3, ink);
                    rline(p, &[center + vec2(-2.5, 2.5), center + vec2(2.5, -2.5)], 1.3, ink);
                }
                1 => rline(p, &[center + vec2(-3.2, 0.0), center + vec2(3.2, 0.0)], 1.4, ink),
                _ => {
                    // the two diagonal wedges of the zoom button
                    let k = if maximized { -1.0 } else { 1.0 };
                    for d in [-1.0f32, 1.0] {
                        let tip_at = center + vec2(d * 3.1, d * 3.1) * if maximized { 0.25 } else { 1.0 };
                        let pts = vec![tip_at, tip_at + vec2(-d * k * 4.4, 0.0), tip_at + vec2(0.0, -d * k * 4.4)];
                        p.add(egui::Shape::convex_polygon(pts, ink, Stroke::NONE));
                    }
                }
            }
        }
        label_button(ui, &r, tip);
        focus_ring(ui, &r, Rect::from_center_size(center, vec2(12.0, 12.0)), 6.0, pal.accent);
        if r.on_hover_text(tip).clicked() {
            match i {
                #[cfg(windows)]
                1 => crate::drag::minimise(MAIN_WINDOW.load(AtOrd::Relaxed)),
                #[cfg(windows)]
                2 => crate::drag::toggle_maximise(MAIN_WINDOW.load(AtOrd::Relaxed)),
                _ => ui.ctx().send_viewport_cmd(match i {
                    0 => egui::ViewportCommand::Close,
                    1 => egui::ViewportCommand::Minimized(true),
                    _ => egui::ViewportCommand::Maximized(!maximized),
                }),
            }
        }
    }
}

/// Minimise, maximise and close, top right, as Windows 11 draws them.
#[cfg(windows)]
fn caption_buttons(ctx: &egui::Context, pal: &Pal) {
    let screen = ctx.content_rect();
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    egui::Area::new(egui::Id::unique("fdm-caption"))
        .order(egui::Order::Middle)
        .fade_in(false)
        .fixed_pos(pos2(screen.right() - 138.0, screen.top()))
        .show(ctx, |ui| {
            let (strip, _) = ui.allocate_exact_size(vec2(138.0, space::BAND), Sense::hover());
            for i in 0..3 {
                let rect = Rect::from_min_size(strip.min + vec2(46.0 * i as f32, 0.0), vec2(46.0, space::BAND));
                let r = ui.interact(rect, egui::Id::unique(("fdm-cap", i)), Sense::click());
                // The maximise button belongs to Windows (for snap layouts): it reports its own state.
                let (mut over, mut down) = (r.hovered(), r.is_pointer_button_down_on());
                if i == 1 {
                    let ppp = ctx.pixels_per_point();
                    crate::drag::set_max_button(Some([rect.left(), rect.top(), rect.right(), rect.bottom()].map(|v| (v * ppp).round() as i32)));
                    let (h, d) = crate::drag::max_button_state();
                    (over, down) = (over || h, down || d);
                }
                label_button(ui, &r, ["Minimize", "Maximize", "Close"][i]);
                let close = i == 2;
                let p = ui.painter();
                if close && (over || down) {
                    p.rect_filled(rect, 0.0, if down { Color32::from_rgb(181, 43, 30) } else { Color32::from_rgb(196, 43, 28) });
                } else if over || down {
                    p.rect_filled(rect, 0.0, alpha(pal.label, if down { 0.11 } else { 0.07 }));
                }
                let col = if close && (over || down) { Color32::WHITE } else { pal.label };
                let st = Stroke::new(1.0, col);
                let c = rect.center();
                match i {
                    0 => {
                        p.line_segment([c + vec2(-5.0, 0.0), c + vec2(5.0, 0.0)], st);
                    }
                    1 if maximized => {
                        rrect(p, Rect::from_min_size(c + vec2(-5.0, -3.0), vec2(8.0, 8.0)), 1.5, 1.0, col);
                        rline(p, &[c + vec2(-2.5, -5.0), c + vec2(3.5, -5.0), c + vec2(5.0, -3.5), c + vec2(5.0, 2.5)], 1.0, col);
                    }
                    1 => rrect(p, Rect::from_center_size(c, vec2(10.0, 10.0)), 2.0, 1.0, col),
                    _ => {
                        p.line_segment([c + vec2(-5.0, -5.0), c + vec2(5.0, 5.0)], st);
                        p.line_segment([c + vec2(-5.0, 5.0), c + vec2(5.0, -5.0)], st);
                    }
                }
                if r.clicked() {
                    let hwnd = MAIN_WINDOW.load(AtOrd::Relaxed);
                    match i {
                        0 => crate::drag::minimise(hwnd),
                        1 => crate::drag::toggle_maximise(hwnd),
                        _ => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    }
                }
            }
        });
}

/// False when the person turned transparency effects off, or uses high contrast.
#[cfg(windows)]
fn blur_allowed() -> bool {
    static CACHE: parking_lot::Mutex<Option<(Instant, bool)>> = parking_lot::Mutex::new(None);
    let mut c = CACHE.lock();
    if let Some((_, v)) = c.filter(|(t, _)| t.elapsed() < Duration::from_secs(3)) {
        return v;
    }
    let see_through = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_value::<u32, _>("EnableTransparency"))
        .map_or(true, |v| v != 0);
    let high_contrast = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Control Panel\Accessibility\HighContrast")
        .and_then(|k| k.get_value::<String, _>("Flags"))
        .ok()
        .and_then(|f| f.parse::<u32>().ok())
        .is_some_and(|f| f & 1 != 0);
    let v = see_through && !high_contrast;
    *c = Some((Instant::now(), v));
    v
}

fn cap_stroke(pal: &Pal) -> Stroke {
    Stroke::new(1.0, if pal.dark { pal.separator } else { alpha(Color32::BLACK, 0.078) })
}

fn cap_shadow(pal: &Pal) -> Shadow {
    Shadow { offset: [0, 1], blur: 4, spread: 0, color: Color32::from_black_alpha(if pal.dark { 70 } else { 24 }) }
}

/// The Add button: a blue capsule with a label and, after a hairline, a small arrow that opens a menu.
fn split_add(ui: &mut Ui, pal: &Pal, label: &str) -> (bool, Response) {
    let grey = !window_focused();
    let (bg, fg) = if grey { (pal.fill, pal.secondary) } else { (pal.accent_fill, Color32::WHITE) };
    let (plus, text) = label.strip_prefix('+').map_or((false, label), |t| (true, t.trim_start()));
    let galley = ui.painter().layout_no_wrap(text.to_string(), bold(13.4), fg);
    let lead = if !plus { 0.0 } else if text.is_empty() { 12.0 } else { 18.0 };
    let main_w = galley.size().x + lead + 28.0 + 4.0;
    let arrow_w = 30.0;
    let (id, rect) = ui.allocate_space(vec2(main_w + arrow_w, 34.0));
    let main_r = Rect::from_min_size(rect.min, vec2(main_w, 34.0));
    let arrow_r = Rect::from_min_max(pos2(main_r.right(), rect.top()), rect.max);
    let m = ui.interact(hit_rect(main_r), id.with("m"), Sense::click());
    let a = ui.interact(hit_rect(arrow_r), id.with("a"), Sense::click());
    let (mh, mp) = feel(ui, &m);
    let (ah, ap) = feel(ui, &a);
    let tint = |base: Color32, h: f32, p: f32| mix(mix(base, Color32::WHITE, 0.07 * h), Color32::BLACK, 0.18 * p);
    let paint = ui.painter();
    paint.rect_filled(main_r, CornerRadius { nw: 17, sw: 17, ne: 0, se: 0 }, tint(bg, mh, mp));
    paint.rect_filled(arrow_r, CornerRadius { nw: 0, sw: 0, ne: 17, se: 17 }, tint(bg, ah, ap));
    paint.line_segment([pos2(main_r.right(), rect.top() + 8.0), pos2(main_r.right(), rect.bottom() - 8.0)], Stroke::new(1.0, alpha(Color32::WHITE, 0.3)));
    let at = main_r.center() - galley.size() / 2.0 + vec2(lead / 2.0, 0.0);
    if plus {
        paint_icon(paint, pos2(if text.is_empty() { main_r.center().x } else { at.x - 12.0 }, main_r.center().y), 14.0, Ico::Plus, fg);
    }
    paint.galley(at, galley, fg);
    let c = arrow_r.center();
    rline(paint, &[c + vec2(-3.5, -1.5), c + vec2(0.0, 2.0), c + vec2(3.5, -1.5)], 1.6, fg);
    focus_ring(ui, &m, main_r, 17.0, pal.accent);
    focus_ring(ui, &a, arrow_r, 17.0, pal.accent);
    label_button(ui, &m, "New download");
    label_button(ui, &a, "More ways to add");
    (m.on_hover_text("New download (Ctrl+N)").clicked(), a.on_hover_text("More ways to add"))
}

/// A menu row with the shortcut on the right; filled blue under the pointer.
fn menu_row(ui: &mut Ui, pal: &Pal, text: &str, shortcut: &str) -> bool {
    let w = ui.available_width().max(250.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
    let on = resp.hovered() || resp.has_focus();
    let (c1, c2) = if on { (Color32::WHITE, alpha(Color32::WHITE, 0.8)) } else { (pal.label, pal.secondary) };
    if on {
        ui.painter().rect_filled(rect, 8.0, pal.accent);
    }
    ui.painter().text(pos2(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, text, regular(text::BODY), c1);
    ui.painter().text(pos2(rect.right() - 12.0, rect.center().y), Align2::RIGHT_CENTER, shortcut, regular(text::CALLOUT), c2);
    let label = if shortcut == "✓" { format!("{text}, selected") } else { text.to_string() };
    label_button(ui, &resp, &label);
    resp.clicked()
}
/// A two-way segmented control (88 by 30): a grey track with a raised tile under the chosen icon.
fn view_segments(ui: &mut Ui, pal: &Pal, sel: usize, tips: [&str; 2], icons: [fn(&egui::Painter, Pos2, f32, Color32); 2]) -> Option<usize> {
    let (track, _) = ui.allocate_exact_size(vec2(88.0, 30.0), Sense::hover());
    ui.painter().rect_filled(track, 9.0, alpha(pal.label, if pal.dark { 0.10 } else { 0.07 }));
    let mut hit = None;
    for i in 0..2 {
        let seg = Rect::from_min_size(track.min + vec2(2.0 + 42.0 * i as f32, 2.0), vec2(42.0, 26.0));
        let resp = ui.interact(hit_rect(seg), egui::Id::new(("fdm-seg", i)), Sense::click());
        let on = i == sel;
        let p = ui.painter();
        if on {
            if !pal.dark {
                p.add(cap_shadow(pal).as_shape(seg, CornerRadius::same(7)));
            }
            p.rect_filled(seg, 7.0, if pal.dark { Color32::from_white_alpha(46) } else { Color32::WHITE });
        } else if resp.hovered() {
            p.rect_filled(seg, 7.0, alpha(pal.label, 0.06));
        }
        icons[i](p, seg.center(), 15.0, if on { pal.label } else { pal.secondary });
        resp.clone().on_hover_text(tips[i]);
        if resp.clicked() && !on {
            hit = Some(i);
        }
    }
    hit
}

/// A capsule: one rounded group of toolbar buttons floating on the bar (34 high, no gaps inside).
fn capsule<R>(ui: &mut Ui, pal: &Pal, buttons: usize, add: impl FnOnce(&mut Ui) -> R) -> R {
    // Exact width (buttons + padding + border) so the capsule sits right in a right-to-left row.
    // One button alone is a circle: 36 by 36.
    let single = buttons == 1;
    let w = if single { 36.0 } else { 36.0 * buttons as f32 + 8.0 };
    ui.allocate_ui_with_layout(vec2(w, if single { 36.0 } else { 34.0 }), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        egui::Frame::new()
            .fill(pal.pop)
            .corner_radius(CornerRadius::same(if single { 18 } else { 17 }))
            .stroke(cap_stroke(pal))
            .shadow(cap_shadow(pal))
            .inner_margin(if single { Margin::symmetric(2, 2) } else { Margin::symmetric(3, 2) })
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.data_mut(|d| d.insert_temp(egui::Id::unique("fdm-round"), single));
                ui.horizontal(add).inner
            })
            .inner
    })
    .inner
}
/// macOS-style elastic scrolling for a scroll area: when the wheel or trackpad pushes past the top or bottom, the
/// content follows the finger (with growing resistance) and springs back with a small settle when it stops.
fn elastic<R>(
    ui: &mut Ui,
    key: &str,
    f: impl FnOnce(&mut Ui, bool) -> egui::scroll_area::ScrollAreaOutput<R>,
) -> egui::scroll_area::ScrollAreaOutput<R> {
    const MAX: f32 = 130.0;
    const K: f32 = 170.0;
    const C: f32 = 2.0 * 13.04 * 0.72;
    let ctx = ui.ctx().clone();
    let id = ui.id().with(("fdm-elastic", key));
    let rect = ui.available_rect_before_wrap();
    // over (px, + = pulled down at the top), velocity, at top, at bottom, time of last input
    let (mut over, mut vel, at_top, at_bot, last) = ctx.data(|d| d.get_temp::<(f32, f32, bool, bool, f64)>(id)).unwrap_or((0.0, 0.0, true, false, -1.0));
    let (now, dt) = ctx.input(|i| (i.time, i.stable_dt.min(0.05)));
    let hovered = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|p| rect.contains(p));
    let d = if hovered && !anim::reduced() { ctx.input(|i| i.smooth_scroll_delta.y) } else { 0.0 };
    let mut last = last;
    let mut enabled = true;
    if d != 0.0 {
        last = now;
        if over != 0.0 && over * d < 0.0 {
            // coming back: the content returns first
            let n = over + d;
            if n * over <= 0.0 {
                over = 0.0;
            } else {
                over = n;
            }
            vel = 0.0;
            enabled = false;
        } else if over != 0.0 || (d > 0.0 && at_top) || (d < 0.0 && at_bot) {
            over += d * 0.6 * (1.0 - over.abs() / MAX).max(0.0);
            vel = 0.0;
        }
    } else if over != 0.0 && now - last > 0.05 {
        let before = over;
        vel += (-K * over - C * vel) * dt;
        over += vel * dt;
        if over * before <= 0.0 || (over.abs() < 0.3 && vel.abs() < 6.0) {
            over = 0.0;
            vel = 0.0;
        }
    }
    over = over.clamp(-MAX, MAX);
    if over != 0.0 {
        ctx.request_repaint();
    }
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.translate(vec2(0.0, over))).layout(*ui.layout()));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    let out = f(&mut child, enabled);
    ui.allocate_rect(rect, Sense::hover());
    let top = out.state.offset().y <= 0.5;
    let bot = out.state.offset().y + out.inner_rect.height() >= out.content_size.y - 0.5;
    ctx.data_mut(|d| d.insert_temp(id, (over, vel, top, bot, last)));
    out
}

/// A borderless toolbar button (36 x 30): grey glyph, soft grey fill under the pointer; a toggled-on button gets a
/// neutral fill (light fill and dark glyph in light mode, grey fill and white glyph in dark).
fn tool_btn(ui: &mut Ui, pal: &Pal, tip: &str, on: bool, paint: impl FnOnce(&egui::Painter, Pos2, f32, Color32)) -> Response {
    let (id, rect) = ui.allocate_space(vec2(36.0, 30.0));
    let resp = ui.interact(hit_rect(rect), id, Sense::click());
    let (hov, press) = feel(ui, &resp);
    let o = anim::tween(ui.ctx(), id.with("o"), on as u8 as f32, 0.2, STANDARD);
    let r = rect.shrink(press * anim::shift() * 1.5);
    let p = ui.painter();
    let lit = if pal.dark { Color32::from_rgb(99, 99, 102) } else { Color32::from_rgb(229, 229, 234) };
    p.rect_filled(r, 10.0, alpha(lit, o));
    p.rect_filled(r, 10.0, alpha(if pal.dark { Color32::WHITE } else { Color32::BLACK }, (0.07 * hov + 0.06 * press) * (1.0 - o)));
    let col = mix(mix(pal.secondary, pal.label, hov), pal.label, o);
    paint(p, rect.center(), 16.0 * (1.0 - 0.1 * press), col);
    focus_ring(ui, &resp, rect, 10.0, pal.accent);
    label_button(ui, &resp, tip);
    resp.on_hover_text(tip).on_disabled_hover_text(tip)
}
/// An icon pill (36 x 30, clickable 44 tall): resting grey, text colour with a soft fill on
/// hover, shrinks a little when pressed, and lights up in the accent colour when `on`.
fn pill_btn(
    ui: &mut Ui,
    pal: &Pal,
    tip: &str,
    on: bool,
    enabled: bool,
    paint: impl FnOnce(&egui::Painter, Pos2, f32, Color32),
) -> Response {
    let round = ui.data(|d| d.get_temp::<bool>(egui::Id::unique("fdm-round"))).unwrap_or(false);
    let (id, rect) = ui.allocate_space(vec2(if round { 30.0 } else { 36.0 }, 30.0));
    let resp = ui.interact(hit_rect(rect), id, if enabled { Sense::click() } else { Sense::hover() });
    let (hov, press) = feel(ui, &resp);
    let hov = if enabled && !on { hov } else { 0.0 };
    let o = anim::tween(ui.ctx(), id.with("o"), on as u8 as f32, 0.2, STANDARD);
    let pr = press * anim::shift();
    let r = rect.shrink(pr * 1.5);
    let p = ui.painter();
    p.rect_filled(r, 15.0, alpha(pal.accent, 0.15 * o));
    p.rect_filled(r, 15.0, alpha(if pal.dark { Color32::WHITE } else { Color32::BLACK }, 0.06 * hov + 0.06 * press));
    let mut col = mix(mix(pal.secondary, pal.label, hov), pal.accent, o);
    if !enabled {
        col = alpha(pal.tertiary, 0.6);
    }
    paint(p, rect.center(), 16.0 * (1.0 - 0.1 * pr), col);
    focus_ring(ui, &resp, rect, 15.0, pal.accent);
    resp.on_hover_text(tip)
}

impl FdmApp {
    /// "Combine internet connections" guide, in its own window.
    fn network_guide_window(&mut self, ctx: &egui::Context) {
        if self.adapters.0.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
            self.adapters = (Some(Instant::now()), crate::net::adapters());
        }
        ctx.request_repaint_after(Duration::from_secs(3));
        let adapters = self.adapters.1.clone();
        let engine = self.engine.clone();
        let check = self.net_check.clone();
        let mut close = false;
        let mut start_check = false;
        let checking = self.net_checking;
        let builder = egui::ViewportBuilder::default()
            .with_title("Combine Internet Connections")
            .with_inner_size([600.0, 720.0])
            .with_min_inner_size([480.0, 420.0])
            .with_icon(crate::logo::icon_data(64, ctx.global_style().visuals.dark_mode));
        ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("fdm-network-guide"), builder, |ui, _class| {
            if ui.ctx().input(|i| i.viewport().close_requested()) {
                close = true;
            }
            let pal = Pal::new(ui.visuals().dark_mode, false);
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(pal.bg).inner_margin(Margin::symmetric(26, 20)))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        ui.label(egui::RichText::new("Combine Internet Connections").font(display(text::TITLE)));
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(
                                "Use Jio 5G, Airtel 5G, Wi-Fi and LAN at the same time. Each download is split into \
                                 pieces and every network fetches its own pieces, so the speeds add up.",
                            )
                            .color(pal.secondary),
                        );
                        ui.add_space(14.0);

                        let step = |ui: &mut Ui, n: &str, title: &str, body: &[&str]| {
                            ui.horizontal_top(|ui| {
                                let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
                                ui.painter().circle_filled(r.center(), 13.0, pal.accent);
                                ui.painter().text(r.center(), Align2::CENTER_CENTER, n, bold(text::BODY), Color32::WHITE);
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new(title).font(bold(text::HEADLINE)));
                                    for b in body {
                                        ui.label(egui::RichText::new(*b).color(pal.secondary));
                                    }
                                });
                            });
                            ui.add_space(12.0);
                        };

                        step(ui, "1", "Connect every network to this computer", &[
                            "• Jio / Airtel 5G phone: connect it with a USB cable, then turn on USB tethering \
                             (Android: Settings › Connections › Mobile Hotspot and Tethering › USB tethering. \
                             iPhone: Settings › Personal Hotspot › Allow Others to Join).",
                            "• A phone Wi-Fi hotspot only works as an extra network if this PC has a second Wi-Fi \
                             adapter (a small USB Wi-Fi dongle). One Wi-Fi card can join only one network.",
                            "• Wi-Fi: join your router as usual.",
                            "• LAN: plug an Ethernet cable into your router or modem.",
                        ]);
                        step(ui, "2", "Turn on the networks you want to combine", &[
                            "Each connected network appears below. Turn on combining, then switch on each network.",
                        ]);

                        // Live network list with toggles.
                        let mut st = engine.inner.state.lock();
                        let mut changed = false;
                        egui::Frame::new()
                            .fill(pal.well)
                            .stroke(Stroke::new(1.0, pal.separator))
                            .corner_radius(CornerRadius::same(radius::CARD))
                            .inner_margin(Margin::symmetric(14, 4))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                grow(ui, &pal, "Combine internet connections", !adapters.is_empty(), |ui| {
                                    changed |= toggle(ui, &pal, &mut st.settings.bond_networks).changed();
                                });
                                if adapters.is_empty() {
                                    ui.label(egui::RichText::new("No connected networks found.").color(pal.secondary));
                                }
                                let checks = check.lock().clone().unwrap_or_default();
                                for (i, a) in adapters.iter().enumerate() {
                                    let mut on = st.settings.networks.contains(&a.name);
                                    let label = format!("{}  ·  {}", a.name, a.ip);
                                    let enabled = st.settings.bond_networks;
                                    grow(ui, &pal, &label, i + 1 < adapters.len(), |ui| {
                                        ui.add_enabled_ui(enabled, |ui| {
                                            if toggle(ui, &pal, &mut on).changed() {
                                                changed = true;
                                            }
                                        });
                                        if let Some(c) = checks.iter().find(|c| c.name == a.name) {
                                            match &c.result {
                                                Ok(s) => {
                                                    let mut t = format!("✓ {} ms", s.latency_ms);
                                                    if let Some(m) = s.mbps {
                                                        t.push_str(&format!(" · {m:.0} Mbps"));
                                                    }
                                                    ui.label(egui::RichText::new(t).color(pal.green_text))
                                                }
                                                Err(e) => ui.label(egui::RichText::new(format!("✗ {e}")).color(pal.red_text)),
                                            };
                                        }
                                    });
                                    // Same public address as another adapter: one internet connection, no gain.
                                    if let Some(c) = checks.iter().find(|c| c.name == a.name) {
                                        let shared = c.shares_with(&checks);
                                        if !shared.is_empty() {
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "Shares one internet connection with {}. Combining these two adds no speed.",
                                                    shared.join(", ")
                                                ))
                                                .font(regular(text::FOOTNOTE))
                                                .color(pal.orange_text),
                                            );
                                            ui.add_space(4.0);
                                        }
                                    }
                                    if on != st.settings.networks.contains(&a.name) {
                                        if on {
                                            st.settings.networks.push(a.name.clone());
                                        } else {
                                            st.settings.networks.retain(|x| x != &a.name);
                                        }
                                    }
                                }
                            });
                        if changed {
                            st.mark_dirty();
                        }
                        let on_count = adapters.iter().filter(|a| st.settings.networks.contains(&a.name)).count();
                        let bonding = st.settings.bond_networks;
                        drop(st);
                        ui.add_space(14.0);

                        step(ui, "3", "Test the networks", &[
                            "Checks each network's own internet access, latency and speed (a short 4-second test), \
                             and warns when two networks share one internet connection.",
                        ]);
                        ui.horizontal(|ui| {
                            ui.add_space(34.0);
                            let label = if checking { "Testing…" } else { "Test Networks" };
                            if ui.add_enabled_ui(!checking, |ui| pill(ui, &pal, label, true)).inner.clicked() {
                                start_check = true;
                            }
                            if checking {
                                ui.add(egui::Spinner::new().size(14.0));
                            }
                        });
                        ui.add_space(14.0);
                        step(ui, "4", "Download something big", &[
                            "Use 8–16 connections per download (Settings › Downloads). The sidebar shows the live \
                             speed of each network while it downloads.",
                        ]);

                        ui.add_space(4.0);
                        let (txt, col) = match (bonding, on_count) {
                            (false, _) => ("Combining is off.".to_string(), pal.secondary),
                            (true, 0 | 1) => ("Switch on at least two networks to combine them.".to_string(), pal.orange_text),
                            (true, n) => (format!("Ready: downloads will use {n} networks at once."), pal.green_text),
                        };
                        ui.label(egui::RichText::new(txt).font(bold(text::BODY)).color(col));
                        ui.add_space(12.0);
                        ui.label(egui::RichText::new("If something doesn't work").font(bold(text::BODY)));
                        ui.add_space(2.0);
                        for tip in [
                            "• A network shows ✗: turn USB tethering off and on again, or reconnect the cable. A phone \
                             that never appears may need its maker's USB driver on Windows.",
                            "• Wi-Fi turns off when the LAN cable is plugged in: run gpedit.msc › Computer Configuration \
                             › Administrative Templates › Network › Windows Connection Manager, and set \"Minimize the \
                             number of simultaneous connections\" to Disabled.",
                            "• No speed gain: Wi-Fi and LAN on the same router share one internet connection. Combine \
                             networks that reach the internet separately (for example home broadband plus a 5G phone).",
                            "• Switching networks on or off reconnects running downloads automatically; nothing is lost.",
                            "• Combining works with servers that allow several connections per file (most download sites \
                             and CDNs). Video-site downloads (YouTube etc.) use one network.",
                        ] {
                            ui.label(egui::RichText::new(tip).font(regular(text::CALLOUT)).color(pal.secondary));
                        }
                        ui.add_space(16.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if pill(ui, &pal, "Done", true).clicked() {
                                close = true;
                            }
                        });
                    });
                });
        });
        if start_check {
            self.net_checking = true;
            *self.net_check.lock() = None;
            self.engine.check_networks(self.net_check.clone());
        }
        if self.net_checking && self.net_check.lock().is_some() {
            self.net_checking = false;
        }
        if close {
            self.net_guide = false;
        }
    }
}

#[cfg(feature = "shots")]
impl FdmApp {
    /// Opens the screen named by FDM_VIEW once, for screenshots.
    fn shot_setup(&mut self) {
        if !self.shot.first() {
            return;
        }
        let demo = |u: &str| AddRequest { url: u.to_string(), source: "browser", ..Default::default() };
        match std::env::var("FDM_VIEW").unwrap_or_default().as_str() {
            "add" => self.open_add_sheet(Some(AddRequest { url: "http://127.0.0.1:9/ubuntu-desktop.iso".into(), ..Default::default() })),
            "badadd" => self.open_add_sheet(Some(AddRequest { url: "not a link".into(), ..Default::default() })),
            "quick" => self.open_quick_popup(demo("http://127.0.0.1:9/Holiday photos.zip")),
            "media" => {
                self.open_quick_popup(demo("http://127.0.0.1:9/watch"));
                if let Some(q) = self.pop.lock().quick.as_mut() {
                    use crate::media::{MediaChoice, MediaInfo, MediaMode, MediaSpec};
                    let c = |mode, height, label: &str, mb: u64| MediaChoice {
                        spec: MediaSpec { mode, height, title: String::new(), kbps: None, portrait: false, name: None, est: None },
                        label: label.into(),
                        size: Some(mb * 1_048_576),
                    };
                    q.is_media = true;
                    q.name = "A walk in the mountains".into();
                    q.media = std::sync::Arc::new(parking_lot::Mutex::new(Some(MediaInfo {
                        title: "A walk in the mountains".into(),
                        choices: vec![
                            c(MediaMode::Video, Some(2160), "2160p (4K)", 1480),
                            c(MediaMode::Video, Some(1080), "1080p", 420),
                            c(MediaMode::Video, Some(720), "720p", 230),
                            c(MediaMode::Audio, None, "Audio only (M4A)", 9),
                            c(MediaMode::Mp3, None, "MP3 320 kbps", 14),
                        ],
                        ..Default::default()
                    })));
                }
            }
            "remove" => self.confirm = self.engine.inner.state.lock().downloads.iter().find(|d| d.status == Status::Completed).map(|d| d.id).map(|id| Confirm { ids: vec![id], delete: true }),
            "quit" => self.quit_dialog = true,
            "done" | "failed" => self.pop.lock().done = Some(DonePopup { error: (std::env::var("FDM_VIEW").as_deref() == Ok("failed")).then(|| "The server said the file is not there (404).".into()), clicked: false, path: PathBuf::from(r"C:\Windows\notepad.exe"), name: "Sample file.zip".into(), size: 48_300_000, started: Instant::now(), confirm_delete: false, id: 0 }),
            "details" => self.selected = self.engine.inner.state.lock().downloads.iter().map(|d| d.id).max().into_iter().collect(),
            "search" => self.search = "zzz".into(),
            "history" => self.view = View::Completed,
            "music" => self.view = View::Cat(Category::Music),
            _ => {}
        }
    }
}

impl FdmApp {
    /// Toolbar search pill: magnifier, text and a clear button that only shows when there is text.
    fn search_pill(&mut self, ui: &mut Ui, pal: &Pal, width: f32) {
        let (rect, _) = ui.allocate_exact_size(vec2(width, 34.0), Sense::hover());
        let id = egui::Id::unique("fdm-search");
        let focused = ui.memory(|m| m.focused()) == Some(id);
        let ui_p = ui.painter();
        ui_p.rect_filled(rect, 17.0, alpha(pal.label, if pal.dark { 0.10 } else { 0.07 }));
        if focused {
            ui_p.rect_stroke(rect.expand(1.0), 18.0, Stroke::new(3.0, alpha(pal.accent, 0.5)), StrokeKind::Outside);
        }
        let cy = rect.center().y;
        paint_icon(ui_p, pos2(rect.left() + 15.0, cy), 14.0, Ico::Search, pal.secondary);
        let clear_w = if self.search.is_empty() { 10.0 } else { 32.0 };
        let text_rect = Rect::from_min_max(pos2(rect.left() + 28.0, rect.top() + 1.0), pos2(rect.right() - clear_w, rect.bottom() - 1.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
        let field = child.add(
            egui::TextEdit::singleline(&mut self.search)
                .id(id)
                .hint_text(egui::RichText::new("Search").color(pal.secondary))
                .font(regular(text::BODY))
                .frame(egui::Frame::NONE)
                .margin(Margin::ZERO)
                .align(Align2::LEFT_CENTER)
                .min_size(vec2(text_rect.width(), 30.0))
                .desired_width(text_rect.width()),
        );
        ui.ctx().accesskit_node_builder(field.id, |n| n.set_label("Search downloads"));
        if focused && ui.input(|i| i.key_pressed(Key::Escape)) {
            self.search.clear();
        }
        if !self.search.is_empty() {
            let r = Rect::from_center_size(pos2(rect.right() - 17.0, cy), vec2(30.0, 30.0));
            let resp = ui.interact(r, egui::Id::unique("fdm-search-clear"), Sense::click());
            label_button(ui, &resp, "Clear search");
            focus_ring(ui, &resp, r.shrink(3.0), 12.0, pal.accent);
            let col = if resp.hovered() { pal.label } else { pal.tertiary };
            paint_icon(ui.painter(), r.center(), 15.0, Ico::ClearFill, col);
            if resp.clicked() {
                self.search.clear();
            }
        }
    }
}
