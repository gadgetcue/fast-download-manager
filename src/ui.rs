//! The user interface. Laid out after Apple's Human Interface Guidelines:
//! a translucent source-list sidebar, a large title, inset-grouped settings,
//! capsule progress bars, sheets for new downloads and SF-style vector icons.

use crate::engine::{Engine, NewDownload, target_dir};
use crate::integration;
use crate::model::*;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontFamily, FontId, Key, Margin, Pos2, Rect, Response, Sense, Shadow,
    Stroke, StrokeKind, Ui, pos2, vec2,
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
}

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
                _ => [[30, 30, 32], [40, 40, 43], [56, 56, 60], [50, 50, 54], [44, 44, 47], [152, 152, 157], [99, 99, 102], [44, 44, 48], [44, 44, 47], [38, 38, 41]],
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
                well: c(9),
                accent: Color32::from_rgb(10, 132, 255),
                green: Color32::from_rgb(48, 209, 88),
                red: Color32::from_rgb(255, 69, 58),
                orange: Color32::from_rgb(255, 159, 10),
            }
        } else {
            Pal {
                dark,
                bg: Color32::WHITE,
                sidebar: if translucent { Color32::from_rgba_unmultiplied(236, 236, 241, 110) } else { Color32::from_rgb(242, 242, 246) },
                separator: Color32::from_rgb(229, 229, 234),
                label: Color32::from_rgb(29, 29, 31),
                secondary: Color32::from_rgb(110, 110, 115),
                tertiary: Color32::from_rgb(174, 174, 178),
                fill: Color32::from_rgb(238, 238, 242),
                hover: Color32::from_rgb(245, 245, 247),
                card: Color32::WHITE,
                pop: Color32::from_rgb(246, 246, 249),
                well: Color32::from_rgb(246, 246, 249),
                accent: Color32::from_rgb(0, 122, 255),
                green: Color32::from_rgb(52, 199, 89),
                red: Color32::from_rgb(255, 59, 48),
                orange: Color32::from_rgb(255, 149, 0),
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
        &["C:\\Windows\\Fonts\\segoeui.ttf", "C:\\Windows\\Fonts\\Nirmala.ttc", "C:\\Windows\\Fonts\\msyh.ttc"]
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
                (Heading, display(22.0)),
                (Body, regular(13.5)),
                (Button, regular(13.5)),
                (Small, regular(11.5)),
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
            v.window_corner_radius = CornerRadius::same(14);
            v.menu_corner_radius = CornerRadius::same(10);
            v.window_stroke = Stroke::new(1.0, p.separator);
            v.window_shadow = Shadow { offset: [0, 10], blur: 40, spread: 0, color: Color32::from_black_alpha(70) };
            v.popup_shadow = Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(45) };
            // macOS-style highlight: the system blue with white text (menus, selected text).
            v.selection.bg_fill = p.accent;
            v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
            v.hyperlink_color = p.accent;
            v.override_text_color = Some(p.label);
            v.slider_trailing_fill = true;
            v.handle_shape = egui::style::HandleShape::Circle;
            v.interact_cursor = Some(egui::CursorIcon::PointingHand);
            for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
                w.corner_radius = CornerRadius::same(7);
            }
            v.widgets.noninteractive.corner_radius = CornerRadius::same(7);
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
    Pause,
    Play,
    Close,
    Folder,
    Retry,
    Down,
    List,
    Warn,
    Gear,
    Search,
    Sun,
    Moon,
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

/// A rounded rectangle outline with SF Symbols weight.
fn rrect(p: &egui::Painter, r: Rect, radius: f32, w: f32, col: Color32) {
    p.rect_stroke(r, radius, Stroke::new(w, col), StrokeKind::Middle);
}

/// SF Symbols-style glyphs drawn with vectors (crisp at any DPI): round caps and
/// joins, a consistent stroke weight, and filled shapes where macOS uses `.fill`.
fn paint_icon(p: &egui::Painter, c: Pos2, s: f32, ico: Ico, col: Color32) {
    let w = (s * 0.13).max(1.5);
    let v = |x: f32, y: f32| c + vec2(x * s, y * s);
    match ico {
        Ico::Pause => {
            for dx in [-0.17, 0.17] {
                p.rect_filled(Rect::from_center_size(v(dx, 0.0), vec2(s * 0.19, s * 0.66)), s * 0.07, col);
            }
        }
        Ico::Play => {
            // Rounded triangle: a filled triangle plus round corners.
            let a = [v(-0.22, -0.32), v(0.36, 0.0), v(-0.22, 0.32)];
            p.add(egui::Shape::convex_polygon(a.to_vec(), col, Stroke::new(s * 0.08, col)));
        }
        Ico::Close => {
            rline(p, &[v(-0.26, -0.26), v(0.26, 0.26)], w, col);
            rline(p, &[v(0.26, -0.26), v(-0.26, 0.26)], w, col);
        }
        Ico::Folder => {
            let body = Rect::from_min_max(v(-0.4, -0.2), v(0.4, 0.32));
            rrect(p, body, s * 0.09, w * 0.9, col);
            rline(p, &[v(-0.4, -0.12), v(-0.4, -0.28), v(-0.1, -0.28), v(0.0, -0.2)], w * 0.9, col);
        }
        Ico::Retry => {
            let r = s * 0.3;
            let pts: Vec<Pos2> = (0..=24)
                .map(|i| {
                    let a = -0.9 + i as f32 / 24.0 * 5.0;
                    c + vec2(a.cos() * r, a.sin() * r)
                })
                .collect();
            let end = *pts.last().unwrap();
            rline(p, &pts, w, col);
            rline(p, &[end + vec2(-s * 0.16, -s * 0.03), end, end + vec2(s * 0.04, -s * 0.17)], w, col);
        }
        Ico::Down => {
            rline(p, &[v(0.0, -0.36), v(0.0, 0.18)], w, col);
            rline(p, &[v(-0.22, -0.02), v(0.0, 0.2), v(0.22, -0.02)], w, col);
            rline(p, &[v(-0.3, 0.38), v(0.3, 0.38)], w, col);
        }
        Ico::List => {
            for dy in [-0.26, 0.0, 0.26] {
                p.circle_filled(v(-0.3, dy), s * 0.07, col);
                rline(p, &[v(-0.12, dy), v(0.34, dy)], w, col);
            }
        }
        Ico::Warn => {
            // exclamationmark.triangle
            let t = [v(0.0, -0.36), v(0.38, 0.3), v(-0.38, 0.3), v(0.0, -0.36)];
            rline(p, &t, w * 0.9, col);
            rline(p, &[v(0.0, -0.1), v(0.0, 0.08)], w * 0.9, col);
            p.circle_filled(v(0.0, 0.19), w * 0.55, col);
        }
        Ico::Gear => {
            for i in 0..8 {
                let a = i as f32 / 8.0 * std::f32::consts::TAU;
                let d = vec2(a.cos(), a.sin());
                rline(p, &[c + d * s * 0.3, c + d * s * 0.41], w * 1.2, col);
            }
            p.circle_stroke(c, s * 0.25, Stroke::new(w, col));
            p.circle_filled(c, s * 0.08, col);
        }
        Ico::Search => {
            p.circle_stroke(v(-0.07, -0.07), s * 0.25, Stroke::new(w, col));
            rline(p, &[v(0.12, 0.12), v(0.33, 0.33)], w * 1.1, col);
        }
        Ico::Sun => {
            p.circle_filled(c, s * 0.17, col);
            for i in 0..8 {
                let a = i as f32 / 8.0 * std::f32::consts::TAU;
                let d = vec2(a.cos(), a.sin());
                rline(p, &[c + d * s * 0.29, c + d * s * 0.38], w, col);
            }
        }
        Ico::Moon => {
            p.circle_stroke(c, s * 0.32, Stroke::new(w, col));
        }
        Ico::Trash => {
            let body = Rect::from_min_max(v(-0.24, -0.18), v(0.24, 0.38));
            rrect(p, body, s * 0.07, w * 0.9, col);
            rline(p, &[v(-0.36, -0.2), v(0.36, -0.2)], w * 0.9, col);
            rline(p, &[v(-0.1, -0.32), v(0.1, -0.32)], w * 0.9, col);
            rline(p, &[v(-0.08, -0.02), v(-0.08, 0.22)], w * 0.7, col);
            rline(p, &[v(0.08, -0.02), v(0.08, 0.22)], w * 0.7, col);
        }
        Ico::Clock => {
            p.circle_stroke(c, s * 0.36, Stroke::new(w, col));
            rline(p, &[v(0.0, -0.2), v(0.0, 0.0), v(0.15, 0.1)], w, col);
        }
        Ico::Film => {
            // play.rectangle
            rrect(p, Rect::from_min_max(v(-0.4, -0.28), v(0.4, 0.28)), s * 0.1, w * 0.9, col);
            p.add(egui::Shape::convex_polygon(vec![v(-0.1, -0.14), v(0.16, 0.0), v(-0.1, 0.14)], col, Stroke::NONE));
        }
        Ico::Note => {
            // music.note
            p.add(egui::Shape::ellipse_filled(v(-0.12, 0.24), vec2(s * 0.15, s * 0.11), col));
            rline(p, &[v(0.02, 0.24), v(0.02, -0.34)], w, col);
            rline(p, &[v(0.02, -0.34), v(0.28, -0.24), v(0.28, -0.12)], w, col);
        }
        Ico::Doc => {
            // doc
            rline(p, &[v(-0.26, -0.38), v(0.08, -0.38), v(0.28, -0.18), v(0.28, 0.38), v(-0.26, 0.38), v(-0.26, -0.38)], w * 0.9, col);
            rline(p, &[v(-0.12, 0.0), v(0.14, 0.0)], w * 0.7, col);
            rline(p, &[v(-0.12, 0.16), v(0.14, 0.16)], w * 0.7, col);
        }
        Ico::Archive => {
            // archivebox
            rrect(p, Rect::from_min_max(v(-0.38, -0.32), v(0.38, -0.12)), s * 0.05, w * 0.9, col);
            rline(p, &[v(-0.3, -0.12), v(-0.3, 0.34), v(0.3, 0.34), v(0.3, -0.12)], w * 0.9, col);
            rline(p, &[v(-0.1, 0.06), v(0.1, 0.06)], w * 0.9, col);
        }
        Ico::Apps => {
            // square.grid.2x2
            for (x, y) in [(-0.17, -0.17), (0.17, -0.17), (-0.17, 0.17), (0.17, 0.17)] {
                p.rect_filled(Rect::from_center_size(v(x, y), vec2(s * 0.26, s * 0.26)), s * 0.07, col);
            }
        }
        Ico::Photo => {
            // photo
            rrect(p, Rect::from_min_max(v(-0.4, -0.3), v(0.4, 0.3)), s * 0.08, w * 0.9, col);
            p.add(egui::Shape::convex_polygon(vec![v(-0.3, 0.22), v(-0.08, -0.04), v(0.12, 0.22)], col, Stroke::NONE));
            p.add(egui::Shape::convex_polygon(vec![v(0.02, 0.22), v(0.16, 0.06), v(0.3, 0.22)], col, Stroke::NONE));
            p.circle_filled(v(0.17, -0.13), s * 0.06, col);
        }
        Ico::Ellipsis => {
            for x in [-0.26, 0.0, 0.26] {
                p.circle_filled(v(x, 0.0), s * 0.075, col);
            }
        }
        // Only drawn as sidebar-style tiles (see icon_chip).
        Ico::Wifi | Ico::Phone => {}
    }
}

/// A macOS 26/27-style icon tile that follows the theme: a glass tile (dark in dark
/// mode, light in light mode) with the glyph in the item's colour. The tile is
/// rasterised with anti-aliasing at the exact physical pixel size, so it is smooth
/// at every display scale.
fn icon_chip(p: &egui::Painter, c: Pos2, size: f32, ico: Ico, tint: Color32, dark: bool) {
    use crate::tiles::Glyph;
    let glyph = match ico {
        Ico::Down => Glyph::Down,
        Ico::Play => Glyph::Play,
        Ico::List => Glyph::List,
        Ico::Clock => Glyph::Clock,
        Ico::Warn => Glyph::Warn,
        Ico::Film => Glyph::Film,
        Ico::Note => Glyph::Note,
        Ico::Doc => Glyph::Doc,
        Ico::Archive => Glyph::Archive,
        Ico::Apps => Glyph::Apps,
        Ico::Photo => Glyph::Photo,
        Ico::Ellipsis => Glyph::Ellipsis,
        Ico::Gear => Glyph::Gear,
        Ico::Wifi => Glyph::Wifi,
        Ico::Phone => Glyph::Phone,
        _ => {
            // Not a sidebar tile glyph: draw it as a plain vector icon.
            paint_icon(p, c, size * 0.66, ico, tint);
            return;
        }
    };
    let ctx = p.ctx().clone();
    let ppp = ctx.pixels_per_point();
    // Snap the tile to whole physical pixels so its edges stay sharp.
    let px = ((size * ppp).round() as u32).clamp(16, 256);
    let side = px as f32 / ppp;
    let min = pos2(((c.x - side / 2.0) * ppp).round() / ppp, ((c.y - side / 2.0) * ppp).round() / ppp);
    let rect = Rect::from_min_size(min, vec2(side, side));
    let key = egui::Id::unique(("fdm-tile", glyph, px, dark, tint.r(), tint.g(), tint.b()));
    let tex = ctx.data_mut(|d| d.get_temp::<egui::TextureHandle>(key)).unwrap_or_else(|| {
        let rgba = crate::tiles::render(glyph, px, dark, [tint.r(), tint.g(), tint.b()]);
        let img = egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], &rgba);
        let t = ctx.load_texture(format!("tile-{glyph:?}-{px}-{dark}"), img, egui::TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(key, t.clone()));
        t
    });
    p.image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
}

/// Small circular icon button.
fn icon_button(ui: &mut Ui, pal: &Pal, ico: Ico, tip: &str, tint: Option<Color32>) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    let col = tint.unwrap_or(pal.secondary);
    if resp.hovered() {
        ui.painter().circle_filled(rect.center(), 14.0, alpha(col, 0.14));
    }
    paint_icon(ui.painter(), rect.center(), 14.0, ico, if resp.hovered() { tint.unwrap_or(pal.label) } else { col });
    resp.on_hover_text(tip)
}

/// Capsule button. `prominent` = filled with the accent color.
pub(crate) fn pill(ui: &mut Ui, pal: &Pal, text: &str, prominent: bool) -> Response {
    pill_sized(ui, pal, text, prominent, 28.0)
}

/// A capsule button of a given height (the header pills share one height).
pub(crate) fn pill_sized(ui: &mut Ui, pal: &Pal, text: &str, prominent: bool, h: f32) -> Response {
    let font = if prominent { bold(13.0 + (h - 28.0) * 0.1) } else { regular(13.0) };
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, Color32::WHITE);
    let size = vec2(galley.size().x + 26.0 + (h - 28.0), h);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let (bg, fg) = if prominent { (pal.accent, Color32::WHITE) } else { (pal.fill, pal.label) };
    let bg = if resp.is_pointer_button_down_on() {
        mix(bg, Color32::BLACK, 0.15)
    } else if resp.hovered() {
        mix(bg, if pal.dark { Color32::WHITE } else { Color32::BLACK }, 0.07)
    } else {
        bg
    };
    ui.painter().rect_filled(rect, h / 2.0, bg);
    ui.painter().galley_with_override_text_color(rect.center() - galley.size() / 2.0, galley, fg);
    resp
}

/// iOS-style switch.
pub(crate) fn toggle(ui: &mut Ui, pal: &Pal, on: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(40.0, 24.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool(resp.id, *on);
    let off = if pal.dark { Color32::from_rgb(72, 72, 76) } else { Color32::from_rgb(225, 225, 230) };
    ui.painter().rect_filled(rect, 12.0, mix(off, pal.green, t));
    let x = egui::lerp(rect.left() + 12.0..=rect.right() - 12.0, t);
    ui.painter().circle_filled(pos2(x, rect.center().y + 0.7), 10.5, Color32::from_black_alpha(35));
    ui.painter().circle_filled(pos2(x, rect.center().y), 10.0, Color32::WHITE);
    resp
}

/// An Apple-style segmented control: one rounded track, the selected segment in the
/// system blue with white text. Returns true when the selection changed.
pub(crate) fn segmented<T: PartialEq + Copy>(ui: &mut Ui, pal: &Pal, cur: &mut T, items: &[(T, &str)]) -> bool {
    let widths: Vec<f32> = items
        .iter()
        .map(|(_, t)| ui.painter().layout_no_wrap((*t).to_string(), bold(12.5), Color32::WHITE).size().x + 24.0)
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + 4.0;
    let (rect, _) = ui.allocate_exact_size(vec2(total, 28.0), Sense::hover());
    let track = if pal.dark { Color32::from_rgb(58, 58, 62) } else { Color32::from_rgb(232, 232, 237) };
    ui.painter().rect_filled(rect, 9.0, track);
    let mut changed = false;
    let mut x = rect.left() + 2.0;
    for (i, ((v, label), w)) in items.iter().zip(&widths).enumerate() {
        let seg = Rect::from_min_size(pos2(x, rect.top() + 2.0), vec2(*w, 24.0));
        let resp = ui.interact(seg, egui::Id::unique(("fdm-seg", *label, i)), Sense::click());
        let on = *cur == *v;
        if on {
            ui.painter().rect_filled(seg, 7.0, pal.accent);
        } else if resp.hovered() {
            ui.painter().rect_filled(seg, 7.0, alpha(pal.label, 0.08));
        }
        let (font, col) = if on { (bold(12.5), Color32::WHITE) } else { (regular(12.5), pal.label) };
        ui.painter().text(seg.center(), Align2::CENTER_CENTER, label, font, col);
        if resp.clicked() && !on {
            *cur = *v;
            changed = true;
        }
        x += *w;
    }
    changed
}

/// An Apple-style slider: thin rounded track, accent-coloured fill and a white round
/// thumb with a soft shadow. Whole-number steps between `min` and `max`.
pub(crate) fn apple_slider(ui: &mut Ui, pal: &Pal, value: &mut f64, min: f64, max: f64, width: f32) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(width, 26.0), Sense::click_and_drag());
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
    let t = (((*value - min) / (max - min)).clamp(0.0, 1.0)) as f32;
    let t = ui.ctx().animate_value_with_time(resp.id, t, 0.08);
    let cy = rect.center().y;
    let track = Rect::from_min_max(pos2(rect.left() + 2.0, cy - 2.0), pos2(rect.right() - 2.0, cy + 2.0));
    let off = if pal.dark { Color32::from_rgb(72, 72, 76) } else { Color32::from_rgb(222, 222, 228) };
    let p = ui.painter();
    p.rect_filled(track, 2.0, off);
    let x = egui::lerp((rect.left() + pad)..=(rect.right() - pad), t);
    let mut fill = track;
    fill.set_right(x);
    p.rect_filled(fill, 2.0, pal.accent);
    // thumb: soft shadow, then white disc with a hairline edge
    p.circle_filled(pos2(x, cy + 1.5), 11.0, Color32::from_black_alpha(if pal.dark { 70 } else { 28 }));
    p.circle_filled(pos2(x, cy + 0.5), 10.5, Color32::from_black_alpha(if pal.dark { 50 } else { 20 }));
    p.circle_filled(pos2(x, cy), 10.0, Color32::WHITE);
    p.circle_stroke(pos2(x, cy), 10.0, Stroke::new(0.5, Color32::from_black_alpha(30)));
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
    Remove(DownloadId, bool),
    Open(PathBuf),
    Reveal(PathBuf),
    Select(DownloadId),
    CopyUrl(String),
    Limit(DownloadId, u64),
}

pub struct FdmApp {
    engine: Engine,
    view: View,
    search: String,
    selected: Option<DownloadId>,
    add: Option<AddSheet>,
    confirm_remove: Option<DownloadId>,
    /// "Clear downloads" confirmation is open; the value is "also delete the files".
    clear_dialog: Option<bool>,
    translucent: bool,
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
    hero: Option<DownloadId>,
    /// The download the big card kept showing (sticks until it stops).
    hero_keep: Option<DownloadId>,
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
    start_hide: u8,
    #[cfg(windows)]
    tray: Option<Tray>,
    last_tray_text: Instant,
    /// The small rename / location window for a download captured from the browser.
    quick: Option<QuickPopup>,
    quick_active: bool,
    quick_was_hidden: bool,
    /// Frames left in which the popup size/position is sent again (the first ones can get lost).
    quick_resend: u8,
    quick_cancel: bool,
    /// The "Download complete" popup (10 second countdown).
    done: Option<DonePopup>,
}

struct DonePopup {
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
}

/// The notification-area icon: click to open, menu for Pause/Resume all and Quit.
#[cfg(windows)]
fn make_tray(ctx: &egui::Context) -> Option<Tray> {
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    let show = MenuItem::new("Show Fast Download Manager", true, None);
    let toggle = MenuItem::new("Pause or resume all downloads", true, None);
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
    Some(Tray { icon, rx })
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
        let translucent = want && apply_vibrancy(cc, cc.egui_ctx.global_style().visuals.dark_mode);
        Self {
            engine,
            view: if std::env::var("FDM_VIEW").as_deref() == Ok("settings") { View::Settings } else { View::All },
            search: String::new(),
            selected: None,
            add: None,
            confirm_remove: None,
            clear_dialog: if std::env::var("FDM_VIEW").as_deref() == Ok("clear") { Some(false) } else { None },
            translucent,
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
            adapters: (None, vec![]),
            net_guide: std::env::var("FDM_VIEW").as_deref() == Ok("guide"),
            net_check: Default::default(),
            net_checking: false,
            browsers: None,
            browser_steps: None,
            last_scroll: None,
            v_was_down: false,
            speed_hist: Vec::new(),
            hero: None,
            hero_keep: None,
            adapters_rx: None,
            default_ip: None,
            dash_seen: None,
            hidden: std::env::args().any(|a| a == "--background") && cfg!(windows),
            start_hide: 6,
            #[cfg(windows)]
            tray: make_tray(&cc.egui_ctx),
            last_tray_text: Instant::now(),
            quick: None,
            quick_active: false,
            quick_was_hidden: false,
            quick_resend: 0,
            quick_cancel: false,
            done: if std::env::var("FDM_VIEW").as_deref() == Ok("done") {
                Some(DonePopup { path: PathBuf::from(r"C:\Windows\notepad.exe"), name: "Sample file.zip".into(), size: 48_300_000, started: Instant::now(), confirm_delete: false, id: 0 })
            } else {
                None
            },
            last_sample: Instant::now(),
        }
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
        self.quick = Some(QuickPopup { req, name, dir, is_media, name_touched: false, choice: 0, probe, media });
    }

    /// The window turns into a small popup in the corner (rename the file / change where it is
    /// saved). It is the same window, resized, so nothing else of the app opens.
    fn quick_enter(&mut self, ctx: &egui::Context, done: bool) {
        if self.quick_active {
            if self.quick_resend == 0 {
                return;
            }
            self.quick_resend -= 1;
            ctx.request_repaint();
        } else {
            self.quick_active = true;
            self.quick_was_hidden = self.hidden;
            self.hidden = false;
            self.quick_resend = 8;
        }
        let size = if done { vec2(360.0, 436.0) } else { vec2(460.0, if self.quick.as_ref().is_some_and(|q| q.is_media) { 420.0 } else { 352.0 }) };
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(vec2(100.0, 100.0)));
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(if done { "Download complete" } else { "Download" }.into()));
        ctx.send_viewport_cmd(egui::ViewportCommand::EnableButtons { close: true, minimized: false, maximize: false });
        ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        if let Some(m) = ctx.input(|i| i.viewport().monitor_size) {
            let at = pos2(((m.x - size.x) / 2.0).max(0.0), ((m.y - size.y) / 2.0).max(0.0));
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(at));
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    }

    fn quick_leave(&mut self, ctx: &egui::Context) {
        self.quick_active = false;
        if self.quick_was_hidden {
            // It was in the tray before: hide first so the resize below is never seen.
            self.hidden = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Title("Fast Download Manager".into()));
        ctx.send_viewport_cmd(egui::ViewportCommand::EnableButtons { close: true, minimized: true, maximize: true });
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
        ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(vec2(760.0, 500.0)));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(1080.0, 720.0)));
        if let Some(m) = ctx.input(|i| i.viewport().monitor_size) {
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos2(((m.x - 1080.0) / 2.0).max(0.0), ((m.y - 720.0) / 2.0).max(0.0))));
        }
    }

    /// The "Download complete" popup, laid out like a macOS alert: a big icon with a countdown
    /// ring, centred text and stacked buttons. Closes by itself after 10 seconds.
    fn done_ui(&mut self, ctx: &egui::Context, ui: &mut Ui, pal: &Pal) {
        let Some(dp) = self.done.as_mut() else { return };
        const SECS: f32 = 10.0;
        let left = (SECS - dp.started.elapsed().as_secs_f32()).max(0.0);
        let mut close = left <= 0.0 || ctx.input(|i| i.key_pressed(Key::Escape));
        let mut do_open = false;
        let mut do_reveal = false;
        let mut do_share = false;
        let mut do_delete = false;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(pal.bg).inner_margin(Margin { left: 26, right: 26, top: 26, bottom: 22 })).show(ui, |ui| {
            // icon tile with the countdown ring around it
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 84.0), Sense::hover());
            let c = r.center();
            let tile = Rect::from_center_size(c, vec2(60.0, 60.0));
            ui.painter().rect_filled(tile.translate(vec2(0.0, 2.0)), 15.0, Color32::from_black_alpha(if pal.dark { 80 } else { 30 }));
            ui.painter().rect_filled(tile, 15.0, pal.green);
            let st = Stroke::new(3.4, Color32::WHITE);
            ui.painter().line_segment([c + vec2(-11.0, 1.0), c + vec2(-3.5, 9.0)], st);
            ui.painter().line_segment([c + vec2(-3.5, 9.0), c + vec2(12.0, -8.0)], st);
            let rad = 41.0;
            ui.painter().circle_stroke(c, rad, Stroke::new(3.0, pal.fill));
            let frac = left / SECS;
            if frac > 0.0 {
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
            ui.add_space(6.0);
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new("Download Complete").font(bold(17.0)).color(pal.label));
                ui.add_space(2.0);
                ui.add(egui::Label::new(egui::RichText::new(&dp.name).font(regular(12.5)).color(pal.secondary)).truncate());
                if dp.size > 0 {
                    ui.label(egui::RichText::new(fmt_bytes(dp.size)).font(regular(12.0)).color(pal.tertiary));
                }
            });
            ui.add_space(14.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            if mac_button(ui, pal, "Open", MacBtn::Primary).clicked() {
                do_open = true;
            }
            if mac_button(ui, pal, "Show in Folder", MacBtn::Plain).clicked() {
                do_reveal = true;
            }
            if mac_button(ui, pal, "Share…", MacBtn::Plain).clicked() {
                do_share = true;
            }
            let del = mac_button(ui, pal, if dp.confirm_delete { "Delete File — Click Again" } else { "Delete" }, if dp.confirm_delete { MacBtn::DangerOn } else { MacBtn::Danger });
            if del.clicked() {
                if dp.confirm_delete {
                    do_delete = true;
                } else {
                    // Ask once more, and give the user a fresh 10 seconds to decide.
                    dp.confirm_delete = true;
                    dp.started = Instant::now();
                }
            }
            ui.add_space(4.0);
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new(format!("Closing in {} s", left.ceil() as u32)).font(regular(11.5)).color(pal.secondary));
            });
        });
        let path = dp.path.clone();
        let id = dp.id;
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
            self.done = None;
        } else {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn quick_ui(&mut self, ctx: &egui::Context, ui: &mut Ui, pal: &Pal) {
        let Some(q) = self.quick.as_mut() else { return };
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
        let mut go = false;
        let mut cancel = self.quick_cancel;
        let mut pick = false;
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            cancel = true;
        }
        let host = url::Url::parse(&q.req.url).ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string())).unwrap_or_default();
        egui::CentralPanel::default().frame(egui::Frame::new().fill(pal.bg).inner_margin(Margin::same(18))).show(ui, |ui| {
            alert_icon(ui, pal, pal.accent, Some(Ico::Down));
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new(if q.is_media { "Download Video" } else { "Download File" }).font(bold(16.0)).color(pal.label));
                ui.label(egui::RichText::new(&host).font(regular(11.5)).color(pal.secondary));
            });
            ui.add_space(12.0);
            ui.label(egui::RichText::new(if q.is_media { "Name (without extension)" } else { "Name" }).font(regular(12.0)).color(pal.secondary));
            let r = ui.add(
                egui::TextEdit::singleline(&mut q.name)
                    .desired_width(f32::INFINITY)
                    .margin(Margin::symmetric(10, 6))
                    .hint_text(if q.is_media { "The video's own title" } else { "File name" })
                    .background_color(pal.fill),
            );
            if r.changed() {
                q.name_touched = true;
            }
            if q.is_media {
                ui.add_space(8.0);
                ui.label(egui::RichText::new("Quality or MP3").font(regular(12.0)).color(pal.secondary));
                let info = q.media.lock().clone();
                match info.as_ref().filter(|i| i.error.is_none() && i.status.is_none() && !i.choices.is_empty()) {
                    Some(i) => {
                        let cur = q.choice.min(i.choices.len() - 1);
                        let label = |c: &crate::media::MediaChoice| match c.size {
                            Some(sz) => format!("{}   ·   about {}", c.label, fmt_bytes(sz)),
                            None => c.label.clone(),
                        };
                        egui::ComboBox::from_id_salt("qp-quality")
                            .selected_text(label(&i.choices[cur]))
                            .width(ui.available_width())
                            .height(300.0)
                            .show_ui(ui, |ui| {
                                for (n, c) in i.choices.iter().enumerate() {
                                    if ui.selectable_label(n == cur, label(c)).clicked() {
                                        q.choice = n;
                                    }
                                }
                            });
                    }
                    None => {
                        let msg = match info.as_ref() {
                            Some(i) if i.error.is_some() => i.error.clone().unwrap_or_default(),
                            Some(i) if i.status.is_some() => i.status.clone().unwrap_or_default(),
                            _ => "Reading the video…".to_string(),
                        };
                        ui.label(egui::RichText::new(msg).font(regular(12.0)).color(pal.secondary));
                    }
                }
            }
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Save to").font(regular(12.0)).color(pal.secondary));
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut q.dir)
                        .desired_width(ui.available_width() - 92.0)
                        .margin(Margin::symmetric(10, 6))
                        .background_color(pal.fill),
                );
                if pill(ui, pal, "Change…", false).clicked() {
                    pick = true;
                }
            });
            ui.add_space(16.0);
            ui.columns(2, |cols| {
                if mac_button(&mut cols[0], pal, "Cancel", MacBtn::Plain).clicked() {
                    cancel = true;
                }
                if mac_button(&mut cols[1], pal, "Download", MacBtn::Primary).clicked() {
                    go = true;
                }
            });
        });
        if pick {
            if let Some(p) = rfd::FileDialog::new().set_directory(&q.dir).pick_folder() {
                q.dir = p.to_string_lossy().to_string();
            }
        }
        if go {
            let Some(q) = self.quick.take() else { return };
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
            self.quick_cancel = false;
        } else if cancel {
            self.quick = None;
            self.quick_cancel = false;
        }
    }

    fn open_add_sheet(&mut self, req: Option<AddRequest>) {
        let st = self.engine.inner.state.lock();
        let req = req.unwrap_or_default();
        let name = req.filename.clone().unwrap_or_default();
        let guess = if name.is_empty() { file_name_from_url(&req.url) } else { name.clone() };
        let dir = target_dir(&st.settings, Category::from_file_name(&guess));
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

    fn toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }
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
            ui.painter().rect_filled(tile, 14.0, color);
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
    let hov = ctx_hover(ui, &resp);
    let (bg, fg) = match kind {
        MacBtn::Primary => (pal.accent, Color32::WHITE),
        MacBtn::Plain => (pal.fill, pal.label),
        MacBtn::Danger => (pal.fill, pal.red),
        MacBtn::DangerOn => (pal.red, Color32::WHITE),
    };
    let bg = mix(bg, if pal.dark { Color32::WHITE } else { Color32::BLACK }, 0.08 * hov);
    let r = if resp.is_pointer_button_down_on() { rect.shrink(1.0) } else { rect };
    ui.painter().rect_filled(r, 10.0, bg);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, text, bold(13.5), fg);
    resp
}

fn ctx_hover(ui: &Ui, resp: &Response) -> f32 {
    ui.ctx().animate_bool_with_time(resp.id.with("mh"), resp.hovered(), dur(0.12))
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
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        if self.translucent { [0.0; 4] } else { visuals.panel_fill.to_normalized_gamma_f32() }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.engine.save_now();
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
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
            REDUCE_MOTION.store(st.settings.reduce_motion, AtOrd::Relaxed);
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
                if self.quick.is_none() { st.pending.pop_front() } else { None }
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
        if self.quick.is_some() {
            // A small popup is open: the window shows only that.
            if self.done.take().is_some() {
                // the finished-download popup was showing: switch to this one
                self.quick_active = false;
                self.hidden = self.quick_was_hidden;
            }
            self.quick_enter(&ctx, false);
            let pal_q = Pal::new(ui.visuals().dark_mode, false);
            self.quick_ui(&ctx, ui, &pal_q);
            return;
        } else if self.done.is_some() {
            self.quick_enter(&ctx, true);
            let pal_q = Pal::new(ui.visuals().dark_mode, false);
            self.done_ui(&ctx, ui, &pal_q);
            return;
        } else if self.quick_active {
            self.quick_leave(&ctx);
        }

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
            let prev = self.prev_status.insert(d.id, d.status);
            if prev.is_some_and(|p| p != d.status) {
                match d.status {
                    Status::Completed => {
                        self.toast(format!("Downloaded “{}”", d.file_name));
                        // Window is in the tray: tell the user with a small popup that counts down 10 seconds.
                        if settings.finish_popup && (self.hidden || self.done.is_some()) && self.quick.is_none() {
                            let path = d.final_path();
                            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(d.total.unwrap_or(0));
                            self.done = Some(DonePopup { path, name: d.file_name.clone(), size, started: Instant::now(), confirm_delete: false, id: d.id });
                        }
                    }
                    Status::Failed => self.toast(format!("“{}” failed", d.file_name)),
                    _ => {}
                }
            }
        }

        // ---- closing while downloads run: ask first ----
        let active_count = downloads.iter().filter(|d| d.status.is_active()).count();
        // Started in the background (by the browser helper): stay in the tray, show nothing.
        if self.hidden && self.start_hide > 0 {
            self.start_hide -= 1;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            ctx.request_repaint();
        }
        let close_asked = ctx.input(|i| i.viewport().close_requested()) && !self.allow_close;
        #[cfg(windows)]
        let has_tray = self.tray.is_some();
        #[cfg(not(windows))]
        let has_tray = false;
        if close_asked && (self.quick.is_some() || self.done.is_some()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if self.quick.is_some() {
                self.quick_cancel = true;
            } else {
                self.done = None;
            }
        } else if close_asked && has_tray {
            // Closing the window only hides it: downloads keep running in the tray.
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.hidden = true;
        } else if close_asked && active_count > 0 {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.quit_dialog = true;
        }
        // Tell the engine whether anyone is looking, so browser downloads don't need the window.
        HIDDEN_IN_TRAY.store(self.hidden && self.quick.is_none() && self.done.is_none(), std::sync::atomic::Ordering::Relaxed);
        let looking = !self.hidden && ctx.input(|i| i.focused);
        self.engine.inner.window_active.store(looking, std::sync::atomic::Ordering::Relaxed);
        #[cfg(windows)]
        {
            let mut cmds = vec![];
            if let Some(t) = &self.tray {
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

        // ---- sidebar ----
        // Floating glass sidebar (macOS 26/27 style): an inset card with a soft shadow.
        let sidebar_frame = floating_card(&pal)
            .outer_margin(Margin { left: 10, right: 2, top: 10, bottom: 10 })
            .inner_margin(Margin { left: 10, right: 10, top: 14, bottom: 10 });
        egui::Panel::left("sidebar")
            .exact_size(236.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(sidebar_frame)
            .show(ui, |ui| self.sidebar(ui, &pal, &downloads, &settings));

        // ---- details pane ----
        let sel = self.selected.and_then(|id| downloads.iter().find(|d| d.id == id));
        if self.view != View::Settings {
            if let Some(d) = sel {
                egui::Panel::bottom("details")
                    .exact_size(232.0)
                    .resizable(false)
                    .show_separator_line(false)
                    .frame(
                        floating_card(&pal)
                            .outer_margin(Margin { left: 12, right: 12, top: 4, bottom: 12 })
                            .inner_margin(Margin::symmetric(20, 14)),
                    )
                    .show(ui, |ui| details(ui, &pal, d, &mut actions));
            }
        }

        // ---- main content ----
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(pal.bg).inner_margin(Margin { left: 22, right: 22, top: if self.view == View::Settings { 18 } else { 2 }, bottom: 0 }))
            .show(ui, |ui| {
                if self.view == View::Settings {
                    self.settings_page(ui, &pal, settings);
                } else {
                    self.header(ui, &pal, &downloads, queue_paused);
                    ui.add_space(8.0);
                    self.dash(ui, &pal, &downloads, &settings, &mut actions);
                    self.list(ui, &pal, &downloads, &mut actions);
                }
            });

        if self.net_guide {
            self.network_guide_window(&ctx);
        }

        // ---- sheets ----
        self.add_sheet(&ctx, &pal);
        self.remove_dialog(&ctx, &pal, &downloads);
        self.clear_downloads_dialog(&ctx, &pal, &downloads);

        // ---- toast ----
        if let Some((msg, at)) = &self.toast {
            if at.elapsed() < Duration::from_secs(4) {
                egui::Area::new(egui::Id::unique("toast")).order(egui::Order::Tooltip).anchor(Align2::CENTER_TOP, vec2(107.0, 18.0)).show(&ctx, |ui| {
                    egui::Frame::new()
                        .fill(if pal.dark { Color32::from_rgb(58, 58, 62) } else { Color32::from_rgb(40, 40, 44) })
                        .corner_radius(CornerRadius::same(18))
                        .inner_margin(Margin::symmetric(16, 9))
                        .shadow(Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(50) })
                        .show(ui, |ui| ui.label(egui::RichText::new(msg).color(Color32::WHITE)));
                });
                ctx.request_repaint_after(Duration::from_millis(500));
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
                Action::Remove(id, false) => self.engine.remove(id, false),
                Action::Remove(id, true) => self.confirm_remove = Some(id),
                Action::Open(p) => open_path(&p),
                Action::Reveal(p) => reveal_path(&p),
                Action::Select(id) => self.selected = if self.selected == Some(id) { None } else { Some(id) },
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
    }
}

impl FdmApp {
    fn sidebar(&mut self, ui: &mut Ui, pal: &Pal, downloads: &[Download], settings: &Settings) {
        // App title
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
            paint_app_icon(ui.painter(), r);
            ui.add(
                egui::Label::new(egui::RichText::new("Fast Download Manager").font(bold(13.0)).color(pal.label))
                    .truncate(),
            );
        });
        ui.add_space(12.0);
        egui::Panel::bottom("sidebar-footer")
            .frame(egui::Frame::NONE)
            .resizable(false)
            .show_separator_line(false)
            .show(ui, |ui| self.sidebar_footer(ui, pal, downloads, settings));
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.sidebar_lists(ui, pal, downloads));
    }

    fn sidebar_lists(&mut self, ui: &mut Ui, pal: &Pal, downloads: &[Download]) {
        ui.spacing_mut().item_spacing.y = 2.0;
        let count = |v: View| downloads.iter().filter(|d| v.matches(d)).count();
        let section = |ui: &mut Ui, t: &str| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(egui::RichText::new(t).font(bold(11.0)).color(pal.secondary));
            });
            ui.add_space(2.0);
        };

        section(ui, "Library");
        for (v, ico, col) in [
            (View::All, Ico::Down, pal.accent),
            (View::Active, Ico::Play, pal.green),
            (View::Queued, Ico::List, pal.orange),
            (View::Completed, Ico::Clock, Color32::from_rgb(142, 110, 230)),
            (View::Unfinished, Ico::Warn, pal.red),
        ] {
            let n = count(v);
            if self.side_item(ui, pal, v.title(), Some((ico, col)), None, n, self.view == v).clicked() {
                self.view = v;
            }
        }
        ui.add_space(10.0);
        section(ui, "Categories");
        for c in Category::ALL {
            let n = count(View::Cat(c));
            if self.side_item(ui, pal, c.name(), Some((cat_icon(c), cat_color(c))), None, n, self.view == View::Cat(c)).clicked() {
                self.view = View::Cat(c);
            }
        }

    }

    fn sidebar_footer(&mut self, ui: &mut Ui, pal: &Pal, downloads: &[Download], settings: &Settings) {
        ui.add_space(6.0);
        if settings.bond_networks {
            let speeds = self.engine.inner.state.lock().net_speeds.clone();
            for (name, sp) in speeds.iter().filter(|(n, _)| settings.networks.contains(n)) {
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(format!("{name}  {}/s", fmt_bytes(*sp as u64))).font(regular(11.5)).color(pal.secondary),
                        )
                        .truncate(),
                    );
                });
            }
        }
        let speed: f64 = downloads.iter().filter(|d| d.status.is_active()).map(|d| d.speed).sum();
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            let txt = if speed > 0.0 { format!("↓ {}/s", fmt_bytes(speed as u64)) } else { "Idle".into() };
            ui.label(egui::RichText::new(txt).font(bold(12.5)).color(pal.label));
        });
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            let t = if settings.speed_limit_kib > 0 {
                format!("Limited to {}/s", fmt_bytes(settings.speed_limit_kib * 1024))
            } else {
                "No speed limit".into()
            };
            ui.label(egui::RichText::new(t).font(regular(11.5)).color(pal.secondary));
        });
        ui.add_space(6.0);
        if self
            .side_item(ui, pal, "Settings", Some((Ico::Gear, Color32::from_rgb(142, 142, 147))), None, 0, self.view == View::Settings)
            .clicked()
        {
            self.view = View::Settings;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn side_item(
        &self,
        ui: &mut Ui,
        pal: &Pal,
        text: &str,
        ico: Option<(Ico, Color32)>,
        dot: Option<Color32>,
        count: usize,
        selected: bool,
    ) -> Response {
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 28.0), Sense::click());
        let rect = rect.shrink2(vec2(0.0, 0.0));
        let p = ui.painter();
        if selected {
            p.rect_filled(rect, 7.0, alpha(pal.label, if pal.dark { 0.12 } else { 0.08 }));
        } else if resp.hovered() {
            p.rect_filled(rect, 7.0, alpha(pal.label, 0.05));
        }
        let ic = pos2(rect.left() + 19.0, rect.center().y);
        if let Some((i, c)) = ico {
            icon_chip(p, ic, 22.0, i, c, pal.dark);
        }
        if let Some(c) = dot {
            p.rect_filled(Rect::from_center_size(ic, vec2(12.0, 12.0)), 3.5, c);
        }
        p.text(pos2(rect.left() + 36.0, rect.center().y), Align2::LEFT_CENTER, text, regular(13.5), pal.label);
        if count > 0 {
            p.text(pos2(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, count, regular(12.0), pal.secondary);
        }
        resp
    }

    fn header(&mut self, ui: &mut Ui, pal: &Pal, downloads: &[Download], queue_paused: bool) {
        let w = ui.available_width();
        let n = downloads.iter().filter(|d| self.view.matches(d)).count();
        let active = downloads.iter().filter(|d| d.status.is_active()).count();
        let count = if active > 0 {
            format!("{n} {} · {active} downloading", if n == 1 { "item" } else { "items" })
        } else {
            format!("{n} {}", if n == 1 { "item" } else { "items" })
        };
        // Lower-priority groups drop out as the window gets narrower.
        let tier = if w >= 674.0 {
            0
        } else if w >= 592.0 {
            1
        } else if w >= 524.0 {
            2
        } else {
            3
        };
        let search_w = [218.0, 218.0, 150.0, 120.0][tier];
        let dark = ui.visuals().dark_mode;
        let running = downloads.iter().any(|d| d.status.is_active());
        let pop = pal.pop;
        ui.allocate_ui_with_layout(vec2(w, 36.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            self.search_pill(ui, pal, search_w);
            if tier == 0 {
                capsule(ui, pal, 2, |ui| {
                    let theme_tip = if dark { "Switch to light mode" } else { "Switch to dark mode" };
                    let r = pill_btn(ui, pal, theme_tip, false, true, move |p, c, s, col| {
                        if dark {
                            paint_icon(p, c, s, Ico::Sun, col);
                        } else {
                            // Filled crescent: a disc with a bite in the capsule colour.
                            p.circle_filled(c, s * 0.47, col);
                            p.circle_filled(c + vec2(s * 0.24, -s * 0.2), s * 0.4, pop);
                        }
                    });
                    if r.clicked() {
                        let mut st = self.engine.inner.state.lock();
                        st.settings.theme = if dark { 1 } else { 2 };
                        st.mark_dirty();
                    }
                    if pill_btn(ui, pal, "Settings", false, true, |p, c, s, col| paint_icon(p, c, s, Ico::Gear, col)).clicked() {
                        self.view = View::Settings;
                    }
                });
            }
            capsule(ui, pal, if self.view == View::Completed { 1 } else { 3 }, |ui| {
                if pill_btn(ui, pal, "Clear downloads…", false, true, |p, c, s, col| paint_icon(p, c, s, Ico::Trash, col)).clicked() {
                    self.clear_dialog = Some(false);
                }
                if self.view != View::Completed {
                    let t = ui.ctx().animate_bool_with_time(egui::Id::new("fdm-pp"), running, dur(0.18));
                    let tip = if running { "Pause all" } else { "Resume all" };
                    let r = pill_btn(ui, pal, tip, false, true, move |p, c, s, col| {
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
                    let qt = if queue_paused { "Queue is stopped. Click to start it" } else { "Queue is running. Click to stop it" };
                    if pill_btn(ui, pal, qt, !queue_paused, true, |p, c, s, col| paint_icon(p, c, s, Ico::List, col)).clicked() {
                        let mut st = self.engine.inner.state.lock();
                        st.queue_paused = !st.queue_paused;
                    }
                }
            });
            let label = if tier == 3 { "+  New" } else { "+  New Download" };
            if pill_sized(ui, pal, label, true, 34.0).on_hover_text("New download (Ctrl+N)").clicked() {
                self.open_add_sheet(None);
            }
            // The title takes whatever room is left.
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(egui::RichText::new(self.view.title()).font(bold(16.0)).color(pal.label)).truncate());
                if tier < 2 {
                    ui.add(egui::Label::new(egui::RichText::new(count).font(regular(12.0)).color(pal.secondary)).truncate());
                }
            });
        });
    }

    /// Floating speed, network and active-download cards above the list.
    fn dash(&mut self, ui: &mut Ui, pal: &Pal, downloads: &[Download], settings: &Settings, actions: &mut Vec<Action>) {
        self.hero = None;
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
        let nets_on = true;
        let selected: Vec<String> = settings.networks.clone();
        let live = tiles.iter().filter(|t| t.4 > 1.0).count();
        let gap = 12.0;
        let w = ui.available_width();
        let h1 = 148.0;
        let (rect, _) = ui.allocate_exact_size(vec2(w, h1), Sense::hover());
        let left_w = if !nets_on { w } else { ((w - gap) / 2.0).floor() };
        let left = Rect::from_min_size(rect.min, vec2(left_w, h1));
        let right = Rect::from_min_max(pos2(left.right() + gap, rect.top()), rect.max);
        let p = ui.painter().clone();
        let card = |r: Rect| {
            p.rect_filled(r.translate(vec2(0.0, 3.0)), 16.0, Color32::from_black_alpha(if pal.dark { 60 } else { 14 }));
            p.rect_filled(r, 16.0, pal.card);
            p.rect_stroke(
                r,
                16.0,
                Stroke::new(1.0, if pal.dark { alpha(Color32::WHITE, 0.07) } else { alpha(Color32::BLACK, 0.07) }),
                StrokeKind::Inside,
            );
        };

        // ---- speed card ----
        card(left);
        let title = if live >= 2 { "COMBINED SPEED" } else { "SPEED" };
        let g = p.layout_no_wrap(title.to_string(), bold(11.0), pal.secondary);
        let tw = g.size().x;
        p.galley(pos2(left.left() + 18.0, left.top() + 16.0), g, pal.secondary);
        if live >= 2 {
            paint_combined(ui.ctx(), &p, pos2(left.left() + 18.0 + tw + 12.0, left.top() + 22.0), pal.accent, true);
        }
        let (num, unit) = {
            let s = fmt_bytes(total as u64);
            match s.rsplit_once(' ') {
                Some((n, u)) => (n.to_string(), format!("{u}/s")),
                None => (s, "/s".into()),
            }
        };
        let g = p.layout_no_wrap(num, display(36.0), pal.label);
        let nw = g.size().x;
        p.galley(pos2(left.left() + 18.0, left.top() + 34.0), g, pal.label);
        p.text(pos2(left.left() + 18.0 + nw + 6.0, left.top() + 62.0), Align2::LEFT_CENTER, unit, regular(13.0), pal.secondary);
        // sparkline of the last 60 seconds
        let gr = Rect::from_min_max(pos2(left.left() + 18.0, left.top() + 84.0), pos2(left.right() - 18.0, left.bottom() - 14.0));
        if self.speed_hist.len() >= 2 && gr.width() > 20.0 {
            let max = self.speed_hist.iter().cloned().fold(1.0_f32, f32::max) * 1.15;
            let n = self.speed_hist.len();
            let pts: Vec<Pos2> = self
                .speed_hist
                .iter()
                .enumerate()
                .map(|(i, v)| pos2(gr.right() - gr.width() * (n - 1 - i) as f32 / 59.0, gr.bottom() - gr.height() * (v / max).clamp(0.0, 1.0)))
                .collect();
            let mut area = pts.clone();
            area.push(pos2(pts[n - 1].x, gr.bottom()));
            area.push(pos2(pts[0].x, gr.bottom()));
            p.add(egui::Shape::convex_polygon(area, alpha(pal.accent, if pal.dark { 0.14 } else { 0.10 }), Stroke::NONE));
            p.add(egui::Shape::line(pts, Stroke::new(2.0, pal.accent)));
        }

        // ---- networks card: Wi-Fi and mobile tiles; click a tile to use it for combining ----
        if nets_on {
            card(right);
            p.text(pos2(right.left() + 18.0, right.top() + 20.0), Align2::LEFT_CENTER, "NETWORKS", bold(11.0), pal.secondary);
            // "Combine" switch (turns combining on or off for every download)
            let sw = Rect::from_min_size(pos2(right.right() - 18.0 - 40.0, right.top() + 8.0), vec2(40.0, 24.0));
            p.text(pos2(sw.left() - 8.0, sw.center().y), Align2::RIGHT_CENTER, "Combine", regular(12.0), pal.secondary);
            let mut on = bonded;
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(sw));
            if toggle(&mut child, pal, &mut on).changed() {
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
            let sum: f64 = tiles.iter().map(|t| t.4).sum::<f64>().max(1.0);
            for (i, (name, ico, col, adapter, sp)) in tiles.iter().enumerate() {
                let cy = right.top() + 66.0 + i as f32 * 52.0;
                let connected = adapter.is_some();
                let used = adapter.as_ref().is_some_and(|a| selected.contains(&a.name));
                let row_rect = Rect::from_min_max(pos2(right.left() + 8.0, cy - 24.0), pos2(right.right() - 8.0, cy + 24.0));
                let r = ui.interact(row_rect, egui::Id::unique(("fdm-net-tile", i)), Sense::click());
                if connected && r.hovered() {
                    p.rect_filled(row_rect, 10.0, alpha(pal.label, 0.05));
                }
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
                icon_chip(&p, pos2(right.left() + 34.0, cy), 30.0, *ico, if lit { *col } else { pal.tertiary }, pal.dark);
                let tx = right.left() + 58.0;
                p.text(pos2(tx, cy - 9.0), Align2::LEFT_CENTER, name, bold(13.0), if connected { pal.label } else { pal.secondary });
                let sub = match adapter {
                    None => "Not connected".to_string(),
                    Some(a) if media_here => format!("{} · {} · video download", a.name, a.ip),
                    Some(_) if bonded && !used => "Not used for combining. Click to use".to_string(),
                    Some(a) => format!("{} · {}", a.name, a.ip),
                };
                p.text(pos2(tx, cy + 8.0), Align2::LEFT_CENTER, sub, regular(11.0), pal.tertiary);
                let sp_txt = if lit { format!("{}/s", fmt_bytes(*sp as u64)) } else { "—".to_string() };
                p.text(pos2(right.right() - 18.0, cy - 9.0), Align2::RIGHT_CENTER, sp_txt, bold(13.0), if lit { pal.label } else { pal.tertiary });
                let bar = Rect::from_min_size(pos2(tx, cy + 19.0), vec2(right.right() - 18.0 - tx, 3.0));
                p.rect_filled(bar, 1.5, pal.fill);
                if lit {
                    let mut fr = bar;
                    fr.set_width((bar.width() * (*sp / sum) as f32).max(if *sp > 1.0 { 3.0 } else { 0.0 }));
                    p.rect_filled(fr, 1.5, *col);
                }
            }
        }
        ui.add_space(12.0);

        // ---- the active download ----
        let keep = self.hero_keep.and_then(|id| active.iter().copied().find(|d| d.id == id));
        let Some(d) = keep.or_else(|| active.iter().copied().max_by(|a, b| a.speed.total_cmp(&b.speed))) else {
            self.hero_keep = None;
            return;
        };
        self.hero_keep = Some(d.id);
        self.hero = Some(d.id);
        let h2 = 84.0;
        let (r2, _) = ui.allocate_exact_size(vec2(w, h2), Sense::hover());
        card(r2);
        let cc = cat_color(d.category);
        let badge = Rect::from_center_size(pos2(r2.left() + 44.0, r2.center().y), vec2(44.0, 44.0));
        p.rect_filled(badge, 11.0, alpha(cc, if pal.dark { 0.28 } else { 0.15 }));
        let ext: String = d.file_name.rsplit_once('.').map(|(_, e)| e.to_uppercase()).unwrap_or_else(|| "FILE".into()).chars().take(4).collect();
        p.text(badge.center(), Align2::CENTER_CENTER, ext, bold(11.0), cc);
        let pct = d.progress().map(|f| f.clamp(0.0, 1.0));
        let right_x = r2.right() - 18.0 - 36.0;
        let big = pct.map(|f| format!("{:.0}%", f * 100.0)).unwrap_or_default();
        let gbig = p.layout_no_wrap(big, display(28.0), pal.label);
        let bw = gbig.size().x;
        let eta = d.eta_secs().filter(|_| d.status == Status::Downloading).map(fmt_eta);
        let eta_g = eta.map(|e| p.layout_no_wrap(e, regular(11.5), pal.secondary));
        let ew = eta_g.as_ref().map(|g| g.size().x).unwrap_or(0.0);
        let bx = right_x - bw.max(ew) - 12.0;
        let big_y = if eta_g.is_some() { r2.center().y - gbig.size().y / 2.0 - 8.0 } else { r2.center().y - gbig.size().y / 2.0 };
        p.galley(pos2(bx + bw.max(ew) - bw, big_y), gbig.clone(), pal.label);
        if let Some(g) = eta_g {
            p.galley(pos2(bx + bw.max(ew) - ew, big_y + gbig.size().y - 2.0), g, pal.secondary);
        }
        let tx = badge.right() + 14.0;
        let tw = (bx - tx - 12.0).max(40.0);
        let name = elided(ui, &d.file_name, bold(14.5), pal.label, tw - 110.0);
        let name_w = name.size().x;
        p.galley(pos2(tx, r2.top() + 14.0), name, pal.label);
        if combined_active(d) {
            paint_combined(ui.ctx(), &p, pos2(tx + name_w + 12.0, r2.top() + 23.0), pal.accent, true);
        }
        let bar = Rect::from_min_size(pos2(tx, r2.top() + 38.0), vec2(tw, 6.0));
        p.rect_filled(bar, 3.0, pal.fill);
        if let Some(f) = pct {
            let f = ui.ctx().animate_value_with_time(egui::Id::unique(("fdm-hero", d.id)), f, 0.45);
            let mut fr = bar;
            fr.set_width((bar.width() * f).max(6.0));
            p.rect_filled(fr, 3.0, pal.accent);
        }
        let sl = elided(ui, &status_line(d), regular(11.5), pal.secondary, tw);
        p.galley(pos2(tx, r2.top() + 52.0), sl, pal.secondary);
        let btn = Rect::from_center_size(pos2(r2.right() - 34.0, r2.center().y), vec2(30.0, 30.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(btn));
        if icon_button(&mut child, pal, Ico::Pause, "Pause", None).clicked() {
            actions.push(Action::Pause(d.id));
        }
        ui.add_space(8.0);
    }

    fn list(&mut self, ui: &mut Ui, pal: &Pal, downloads: &[Download], actions: &mut Vec<Action>) {
        let q = self.search.to_lowercase();
        let mut items: Vec<&Download> = downloads
            .iter()
            .filter(|d| self.view.matches(d))
            .filter(|d| Some(d.id) != self.hero)
            .filter(|d| q.is_empty() || d.file_name.to_lowercase().contains(&q) || d.url.to_lowercase().contains(&q))
            .collect();
        // Newest first; history sorted by completion time.
        if self.view == View::Completed {
            items.sort_by(|a, b| b.finished.cmp(&a.finished));
        } else {
            items.sort_by(|a, b| b.id.cmp(&a.id));
        }

        if items.is_empty() {
            ui.add_space(ui.available_height() * 0.3);
            ui.vertical_centered(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 28.0, pal.fill);
                paint_icon(ui.painter(), r.center(), 28.0, Ico::Down, pal.tertiary);
                ui.add_space(8.0);
                ui.label(egui::RichText::new("No Downloads").font(bold(17.0)).color(pal.label));
                ui.label(
                    egui::RichText::new(format!("Press {SHORTCUT_NEW}, paste a link, or download from your browser."))
                        .color(pal.secondary),
                );
            });
            return;
        }

        let selected = self.selected;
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
        egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, ROW_H, items.len(), |ui, range| {
            for d in &items[range] {
                row(ui, pal, d, selected == Some(d.id), hover_ok, actions);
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
                d.finished.map(|f| f.format("%b %e, %H:%M").to_string()).unwrap_or_default()
            )
        }
        Status::Failed => format!("Failed — {}", d.error.clone().unwrap_or_default()),
    }
}

const ROW_H: f32 = 62.0;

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
        let g = p.layout_no_wrap("Combined".to_string(), bold(12.0), col);
        let wd = g.size().x;
        p.galley(pos2(at.x + 30.0, at.y - g.size().y / 2.0), g, col);
        w += 4.0 + wd;
    }
    w
}

fn row(ui: &mut Ui, pal: &Pal, d: &Download, selected: bool, hover_ok: bool, actions: &mut Vec<Action>) {
    let w = ui.available_width();
    let h = ROW_H;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    let hovered = hover_ok && resp.hovered();
    let p = ui.painter().clone();
    if selected {
        p.rect_filled(rect, 10.0, alpha(pal.accent, if pal.dark { 0.22 } else { 0.10 }));
    } else if hovered {
        p.rect_filled(rect, 10.0, pal.hover);
    }

    // file badge
    let badge = Rect::from_center_size(pos2(rect.left() + 28.0, rect.center().y), vec2(36.0, 36.0));
    let cc = cat_color(d.category);
    p.rect_filled(badge, 9.0, alpha(cc, if pal.dark { 0.28 } else { 0.15 }));
    let ext = d.file_name.rsplit_once('.').map(|(_, e)| e.to_uppercase()).unwrap_or_else(|| "FILE".into());
    let ext: String = ext.chars().take(4).collect();
    p.text(badge.center(), Align2::CENTER_CENTER, ext, bold(if d.file_name.len() > 0 { 10.0 } else { 9.0 }), cc);

    // buttons (right side)
    let btns: Vec<(Ico, &str, Action, Option<Color32>)> = match d.status {
        Status::Downloading | Status::Connecting => vec![(Ico::Pause, "Pause", Action::Pause(d.id), None)],
        Status::Queued => vec![
            (Ico::Play, "Start now", Action::Start(d.id), None),
            (Ico::Pause, "Pause", Action::Pause(d.id), None),
        ],
        Status::Paused => vec![(Ico::Play, "Resume", Action::Start(d.id), None)],
        Status::Failed => vec![
            (Ico::Retry, "Retry", Action::Start(d.id), None),
            (Ico::Retry, "Restart from scratch", Action::Restart(d.id), Some(pal.orange)),
        ],
        Status::Completed => vec![(Ico::Folder, "Show in folder", Action::Reveal(d.final_path()), None)],
    };
    let n_btn = btns.len() + 1;
    let btn_w = 30.0;
    let right = rect.right() - 10.0 - n_btn as f32 * btn_w;
    let mut clicked_button = false;
    {
        let mut x = right;
        let all = btns.into_iter().chain(std::iter::once((Ico::Close, "Remove from list", Action::Remove(d.id, false), None)));
        for (ico, tip, act, tint) in all {
            let r = Rect::from_center_size(pos2(x + btn_w / 2.0, rect.center().y), vec2(28.0, 28.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
            if (hovered || selected || (hover_ok && ui.rect_contains_pointer(r)) || d.status.is_active())
                && icon_button(&mut child, pal, ico, tip, tint).clicked()
            {
                actions.push(act);
                clicked_button = true;
            }
            x += btn_w;
        }
    }

    // text
    let tx = badge.right() + 14.0;
    let tw = right - tx - 10.0;
    let name = elided(ui, &d.file_name, bold(14.0), pal.label, tw);
    let has_bar = !matches!(d.status, Status::Completed | Status::Failed);
    let top = if has_bar { rect.top() + 9.0 } else { rect.top() + 14.0 };
    p.galley(pos2(tx, top), name, pal.label);
    if has_bar {
        let bar = Rect::from_min_size(pos2(tx, top + 22.0), vec2(tw, 5.0));
        p.rect_filled(bar, 3.0, pal.fill);
        let col = match d.status {
            Status::Paused | Status::Queued => pal.tertiary,
            _ => pal.accent,
        };
        match d.progress() {
            Some(f) => {
                // Glide to each new value instead of jumping; egui only redraws while it is moving.
                let f = ui.ctx().animate_value_with_time(egui::Id::unique(("fdm-bar", d.id)), f.clamp(0.0, 1.0), 0.45);
                let mut fr = bar;
                fr.set_width((bar.width() * f).max(5.0));
                p.rect_filled(fr, 3.0, col);
            }
            None if d.status.is_active() => {
                // indeterminate: a sliding capsule
                let t = (ui.input(|i| i.time) as f32 * 0.8).fract();
                let seg = bar.width() * 0.25;
                let x0 = bar.left() + (bar.width() + seg) * t - seg;
                let fr = Rect::from_x_y_ranges(x0.max(bar.left())..=(x0 + seg).min(bar.right()), bar.y_range());
                p.rect_filled(fr, 3.0, col);
            }
            None => {}
        }
    }
    let sl_col = if d.status == Status::Failed { pal.red } else { pal.secondary };
    let sl = elided(ui, &status_line(d), regular(11.5), sl_col, tw);
    let sl_y = if has_bar { top + 32.0 } else { top + 20.0 };
    let (slw, slh) = (sl.size().x, sl.size().y);
    p.galley(pos2(tx, sl_y), sl, sl_col);
    if combined_active(d) && tx + slw + 12.0 + 76.0 < tx + tw {
        paint_combined(ui.ctx(), &p, pos2(tx + slw + 12.0, sl_y + slh / 2.0), pal.accent, true);
    }

    // separator
    if !selected {
        p.line_segment(
            [pos2(tx, rect.bottom() - 0.5), pos2(rect.right() - 8.0, rect.bottom() - 0.5)],
            Stroke::new(0.5, pal.separator),
        );
    }

    if !clicked_button {
        if resp.double_clicked() && d.status == Status::Completed {
            actions.push(Action::Open(d.final_path()));
        } else if resp.clicked() {
            actions.push(Action::Select(d.id));
        }
    }
    resp.context_menu(|ui| {
        ui.set_min_width(190.0);
        if d.status == Status::Completed {
            if ui.button("Open").clicked() {
                actions.push(Action::Open(d.final_path()));
            }
            if ui.button("Show in Folder").clicked() {
                actions.push(Action::Reveal(d.final_path()));
            }
        } else if d.status.is_active() {
            if ui.button("Pause").clicked() {
                actions.push(Action::Pause(d.id));
            }
        } else {
            if ui.button("Start Now").clicked() {
                actions.push(Action::Start(d.id));
            }
            if d.status != Status::Queued && ui.button("Move to Queue").clicked() {
                actions.push(Action::Enqueue(d.id));
            }
        }
        if ui.button("Restart").clicked() {
            actions.push(Action::Restart(d.id));
        }
        if ui.button("Copy Link").clicked() {
            actions.push(Action::CopyUrl(d.url.clone()));
        }
        ui.separator();
        if ui.button("Remove from List").clicked() {
            actions.push(Action::Remove(d.id, false));
        }
        if d.status == Status::Completed && ui.button(egui::RichText::new("Delete File…").color(pal.red)).clicked() {
            actions.push(Action::Remove(d.id, true));
        }
    });
}

fn details(ui: &mut Ui, pal: &Pal, d: &Download, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(&d.file_name).font(bold(15.0)).color(pal.label));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if d.status == Status::Completed {
                if pill(ui, pal, "Open", true).clicked() {
                    actions.push(Action::Open(d.final_path()));
                }
                if pill(ui, pal, "Show in Folder", false).clicked() {
                    actions.push(Action::Reveal(d.final_path()));
                }
            }
            if pill(ui, pal, "Copy Link", false).clicked() {
                actions.push(Action::CopyUrl(d.url.clone()));
            }
        });
    });
    ui.add_space(6.0);

    // Segment map: one lane showing what each connection has fetched.
    if let Some(total) = d.total.filter(|_| d.status != Status::Completed && !d.segments.is_empty()) {
        let w = ui.available_width();
        let (bar, _) = ui.allocate_exact_size(vec2(w, 12.0), Sense::hover());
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
                ui.painter().rect_filled(Rect::from_x_y_ranges(x0..=x1, bar.y_range()), 0.0, col);
            }
            // segment boundary tick
            ui.painter().line_segment([pos2(x0, bar.top()), pos2(x0, bar.bottom())], Stroke::new(1.0, pal.bg));
        }
        ui.add_space(4.0);
    }

    let kv = |ui: &mut Ui, k: &str, v: String| {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(84.0, 18.0), Sense::hover());
            ui.painter().text(r.left_center(), Align2::LEFT_CENTER, k, regular(12.0), pal.secondary);
            ui.add(egui::Label::new(egui::RichText::new(v).font(regular(12.0))).truncate());
        });
    };
    ui.columns(2, |cols| {
        let ui = &mut cols[0];
        kv(ui, "Address", d.url.clone());
        kv(ui, "Saved to", d.final_path().display().to_string());
        kv(
            ui,
            "Connections",
            format!(
                "{} active of {} · {}",
                d.active_connections,
                d.connections,
                if d.resumable { "resumable" } else { "single stream" }
            ),
        );
        if !d.net_share.is_empty() {
            let total: u64 = d.net_share.iter().map(|x| x.1).sum::<u64>().max(1);
            let parts: Vec<String> =
                d.net_share.iter().map(|(n, b)| format!("{n} {:.0}%", *b as f64 * 100.0 / total as f64)).collect();
            kv(ui, "Networks", parts.join(" · "));
            if combined_active(d) {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(84.0, 18.0), Sense::hover());
                    ui.painter().text(r.left_center(), Align2::LEFT_CENTER, "Combined", regular(12.0), pal.secondary);
                    let (r, _) = ui.allocate_exact_size(vec2(110.0, 18.0), Sense::hover());
                    paint_combined(ui.ctx(), ui.painter(), r.left_center(), pal.accent, true);
                });
            }
        }
        let ui = &mut cols[1];
        kv(ui, "Status", d.error.clone().map(|e| format!("Failed — {e}")).unwrap_or_else(|| d.status.label().into()));
        kv(ui, "Size", d.total.map(fmt_bytes).unwrap_or_else(|| "Unknown".into()));
        if d.status == Status::Downloading {
            kv(ui, "Time left", d.eta_secs().map(|e| fmt_eta(e).trim_end_matches(" left").to_string()).unwrap_or_else(|| "Calculating…".into()));
        } else if let Some(t) = d.finished.filter(|_| d.active_ms >= 1000) {
            let _ = t;
            kv(ui, "Took", fmt_took(d.active_ms / 1000));
        }
        kv(ui, "Added", d.added.format("%b %e %Y, %H:%M").to_string());
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(84.0, 18.0), Sense::hover());
            ui.painter().text(r.left_center(), Align2::LEFT_CENTER, "Speed limit", regular(12.0), pal.secondary);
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
}

// ---------------------------------------------------------------------------
// Sheets
// ---------------------------------------------------------------------------

impl FdmApp {
    fn add_sheet(&mut self, ctx: &egui::Context, pal: &Pal) {
        let Some(sheet) = self.add.as_mut() else { return };
        let mut close = false;
        let mut submit: Option<bool> = None;
        let engine = self.engine.clone();
        let settings = self.engine.inner.state.lock().settings.clone();
        let mut media_submit: Option<crate::media::MediaChoice> = None;
        let mut goto_settings = false;
        let mut use_browser: Option<String> = None;
        let modal = egui::Modal::new(egui::Id::unique("add-sheet"))
            .frame(sheet_frame(pal))
            .backdrop_color(Color32::from_black_alpha(if pal.dark { 110 } else { 60 }))
            .show(ctx, |ui| {
                ui.set_width(520.0);
                let field_label = |ui: &mut Ui, t: &str| ui.label(egui::RichText::new(t).font(regular(12.0)).color(pal.secondary));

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
                ui.label(egui::RichText::new(title).font(bold(17.0)));
                ui.add_space(12.0);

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
                        .background_color(pal.fill),
                );
                if sheet.focus {
                    r.request_focus();
                    sheet.focus = false;
                }
                if r.changed() {
                    sheet.last_edit = Instant::now();
                }
                let settled = sheet.last_edit.elapsed() > Duration::from_millis(450);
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
                        .corner_radius(CornerRadius::same(10))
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
                                    ui.label(egui::RichText::new(&msg).color(pal.red));
                                    if msg == crate::media::SIGNIN_MSG {
                                        ui.add_space(6.0);
                                        ui.label(egui::RichText::new("Use the sign-in of a browser you're already signed in with (only this setting reads it):").font(regular(11.5)).color(pal.secondary));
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
                                    ui.add(egui::Label::new(egui::RichText::new(&i.title).font(bold(14.0))).truncate());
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
                                        ui.label(egui::RichText::new(sub.join(" · ")).font(regular(12.0)).color(pal.secondary));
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
                        egui::ComboBox::from_id_salt("quality")
                            .selected_text(text(&i.choices[cur]))
                            .width(ui.available_width())
                            .height(360.0)
                            .show_ui(ui, |ui| {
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
                        None => ("Checking link…".to_string(), pal.tertiary),
                        Some(p) if p.error.is_some() => (p.error.clone().unwrap_or_default(), pal.red),
                        Some(p) => {
                            let mut s = p.size.map(fmt_bytes).unwrap_or_else(|| "Unknown size".into());
                            s.push_str(if p.resumable { " · Resumable, multi-connection" } else { " · Single connection, can't resume" });
                            (s, pal.secondary)
                        }
                    };
                    ui.add_space(2.0);
                    ui.label(egui::RichText::new(txt).font(regular(11.5)).color(col));
                }
                if single && !first_url.is_empty() && !detected {
                    ui.checkbox(&mut sheet.force_media, "This is a video or music page (use the video engine)");
                }
                ui.add_space(8.0);
                if !media_mode {
                    if single {
                        field_label(ui, "File name");
                        ui.add(
                            egui::TextEdit::singleline(&mut sheet.file_name)
                                .hint_text(if guessed.is_empty() { "Automatic".to_string() } else { guessed.clone() })
                                .desired_width(f32::INFINITY)
                                .margin(Margin::symmetric(10, 6))
                                .background_color(pal.fill),
                        );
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
                            .background_color(pal.fill),
                    );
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
                        egui::ComboBox::from_id_salt("cat").selected_text(shown).width(150.0).show_ui(ui, |ui| {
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
                            if apple_slider(ui, pal, &mut v, 1.0, 32.0, 220.0).changed() {
                                sheet.connections = v as u8;
                            }
                            ui.label(egui::RichText::new(sheet.connections.to_string()).color(pal.secondary));
                        });
                    });
                }
                ui.add_space(18.0);
                let ok = !urls.is_empty() && (!media_mode || media_submit.is_some());
                ui.horizontal(|ui| {
                    if let Some(r) = &sheet.referrer {
                        ui.add(
                            egui::Label::new(egui::RichText::new(format!("From {r}")).font(regular(11.0)).color(pal.tertiary))
                                .truncate(),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add_enabled_ui(ok, |ui| pill(ui, pal, "Download", true)).inner.clicked() {
                            submit = Some(true);
                        }
                        if ui.add_enabled_ui(ok, |ui| pill(ui, pal, "Add to Queue", false)).inner.clicked() {
                            submit = Some(false);
                        }
                        if pill(ui, pal, "Cancel", false).clicked() {
                            close = true;
                        }
                    });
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
            self.add = None;
        }
    }

    fn quit_sheet(&mut self, ctx: &egui::Context, pal: &Pal, active: usize) {
        let mut choice = None;
        let m = egui::Modal::new(egui::Id::unique("confirm-quit"))
            .frame(sheet_frame(pal))
            .backdrop_color(Color32::from_black_alpha(if pal.dark { 110 } else { 60 }))
            .show(ctx, |ui| {
                ui.set_width(300.0);
                alert_icon(ui, pal, pal.accent, None);
                ui.vertical_centered(|ui| {
                    ui.label(egui::RichText::new("Quit Fast Download Manager?").font(bold(16.0)));
                    ui.add_space(4.0);
                    let n = if active == 1 { "1 download is".to_string() } else { format!("{active} downloads are") };
                    ui.label(
                        egui::RichText::new(format!("{n} in progress. They will pause and resume the next time you open the app."))
                            .color(pal.secondary),
                    );
                });
                ui.add_space(16.0);
                ui.spacing_mut().item_spacing.y = 8.0;
                if mac_button(ui, pal, "Quit", MacBtn::Primary).clicked() {
                    choice = Some(true);
                }
                if mac_button(ui, pal, "Cancel", MacBtn::Plain).clicked() {
                    choice = Some(false);
                }
            });
        if m.should_close() {
            choice = Some(false);
        }
        match choice {
            Some(true) => {
                self.quit_dialog = false;
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Some(false) => self.quit_dialog = false,
            None => {}
        }
    }

    /// "Clear downloads": removes finished and failed entries from the list (never active,
    /// queued or paused ones), optionally deleting the downloaded files too.
    fn clear_downloads_dialog(&mut self, ctx: &egui::Context, pal: &Pal, downloads: &[Download]) {
        let Some(mut delete_files) = self.clear_dialog else { return };
        let done: Vec<DownloadId> = downloads.iter().filter(|d| d.status == Status::Completed).map(|d| d.id).collect();
        let failed: Vec<DownloadId> = downloads.iter().filter(|d| d.status == Status::Failed).map(|d| d.id).collect();
        let total = done.len() + failed.len();
        let mut go = false;
        let mut cancel = false;
        let m = egui::Modal::new(egui::Id::unique("clear-downloads"))
            .frame(sheet_frame(pal))
            .backdrop_color(Color32::from_black_alpha(if pal.dark { 110 } else { 60 }))
            .show(ctx, |ui| {
                ui.set_width(320.0);
                alert_icon(ui, pal, if delete_files { pal.red } else { pal.accent }, Some(Ico::Trash));
                ui.vertical_centered(|ui| {
                    ui.label(egui::RichText::new("Clear Downloads").font(bold(16.0)));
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
                        toggle(ui, pal, &mut delete_files);
                        ui.label("Also delete the files from disk");
                    });
                    if delete_files {
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new("The downloaded files will be permanently deleted.").font(regular(11.5)).color(pal.red));
                    }
                }
                ui.add_space(16.0);
                ui.spacing_mut().item_spacing.y = 8.0;
                if total > 0 && mac_button(ui, pal, "Clear", if delete_files { MacBtn::DangerOn } else { MacBtn::Primary }).clicked() {
                    go = true;
                }
                if mac_button(ui, pal, if total > 0 { "Cancel" } else { "Close" }, MacBtn::Plain).clicked() {
                    cancel = true;
                }
            });
        if m.should_close() {
            cancel = true;
        }
        if go {
            for id in done.into_iter().chain(failed) {
                self.engine.remove(id, delete_files);
                if self.selected == Some(id) {
                    self.selected = None;
                }
            }
            self.clear_dialog = None;
        } else if cancel {
            self.clear_dialog = None;
        } else {
            self.clear_dialog = Some(delete_files);
        }
    }

    fn remove_dialog(&mut self, ctx: &egui::Context, pal: &Pal, downloads: &[Download]) {
        let Some(id) = self.confirm_remove else { return };
        let Some(d) = downloads.iter().find(|d| d.id == id) else {
            self.confirm_remove = None;
            return;
        };
        let mut choice = None;
        let m = egui::Modal::new(egui::Id::unique("confirm-remove"))
            .frame(sheet_frame(pal))
            .backdrop_color(Color32::from_black_alpha(if pal.dark { 110 } else { 60 }))
            .show(ctx, |ui| {
                ui.set_width(300.0);
                alert_icon(ui, pal, pal.red, Some(Ico::Warn));
                ui.vertical_centered(|ui| {
                    ui.label(egui::RichText::new("Delete This File?").font(bold(16.0)));
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(format!("“{}” will be permanently deleted from disk.", d.file_name)).color(pal.secondary));
                });
                ui.add_space(16.0);
                ui.spacing_mut().item_spacing.y = 8.0;
                if mac_button(ui, pal, "Delete", MacBtn::DangerOn).clicked() {
                    choice = Some(true);
                }
                if mac_button(ui, pal, "Cancel", MacBtn::Plain).clicked() {
                    choice = Some(false);
                }
            });
        if m.should_close() {
            choice = Some(false);
        }
        match choice {
            Some(true) => {
                self.engine.remove(id, true);
                if self.selected == Some(id) {
                    self.selected = None;
                }
                self.confirm_remove = None;
            }
            Some(false) => self.confirm_remove = None,
            None => {}
        }
    }

    // -----------------------------------------------------------------------
    // Settings page (inset grouped, like System Settings)
    // -----------------------------------------------------------------------

    fn settings_page(&mut self, ui: &mut Ui, pal: &Pal, mut s: Settings) {
        let before = serde_json::to_string(&s).unwrap_or_default();
        ui.label(egui::RichText::new("Settings").font(display(26.0)));
        ui.add_space(12.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width().min(680.0));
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
            group(ui, pal, "Capture", |ui| {
                grow(ui, pal, "Watch the clipboard for download links", true, |ui| {
                    toggle(ui, pal, &mut s.clipboard_monitor);
                });
                grow(ui, pal, "Small rename / location window for browser downloads", true, |ui| {
                    toggle(ui, pal, &mut s.quick_popup);
                });
                grow(ui, pal, "Show a popup when a download finishes (while in the tray)", true, |ui| {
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
                    egui::ComboBox::from_id_salt("cookies").selected_text(cur).width(110.0).show_ui(ui, |ui| {
                        for (k, v) in browsers {
                            if ui.selectable_label(s.media_cookies_browser == *k, *v).clicked() {
                                s.media_cookies_browser = k.to_string();
                            }
                        }
                    });
                });
                grow(ui, pal, "Video engine (yt-dlp + ffmpeg)", false, |ui| {
                    if pill(ui, pal, "Update Now", false).clicked() {
                        self.engine.update_media_engine();
                        self.toast("Checking for a newer video engine…");
                    }
                    let tools = crate::media::tools_dir(self.engine.data_dir());
                    let y = tools.join(if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" }).exists();
                    let f = tools.join(if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" }).exists();
                    let t = match (y, f) {
                        (true, true) => "Installed",
                        (true, false) => "ffmpeg added on first 4K/MP3 download",
                        _ => "Added automatically on first use",
                    };
                    ui.label(egui::RichText::new(t).color(pal.secondary));
                });
                ui.label(
                    egui::RichText::new(
                        "YouTube (up to 8K, Shorts), Instagram Reels, TikTok, Facebook, X, Reddit, Vimeo and 1,000+ other sites. Paste a link, or right-click a page in your browser.",
                    )
                    .font(regular(11.5))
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
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(12, 10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(egui::RichText::new(format!("Almost done in {}", b.name())).font(bold(13.5)));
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
                    .font(regular(11.5))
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
                        ui.painter().circle_filled(r.center(), 9.5, col);
                        if s.accent as usize == i {
                            ui.painter().circle_stroke(r.center(), 12.0, Stroke::new(2.0, col));
                        }
                        if resp.on_hover_text(ACCENT_NAMES[i]).clicked() {
                            s.accent = i as u8;
                        }
                    }
                });
                grow(ui, pal, "Reduce toolbar animations", true, |ui| {
                    toggle(ui, pal, &mut s.reduce_motion);
                });
                grow(ui, pal, "Text size", true, |ui| {
                    let mut cur = [0.9f32, 1.0, 1.15, 1.3].iter().position(|v| (s.ui_scale - v).abs() < 0.01).unwrap_or(1);
                    if segmented(ui, pal, &mut cur, &[(0usize, "Small"), (1, "Default"), (2, "Large"), (3, "Largest")]) {
                        s.ui_scale = [0.9f32, 1.0, 1.15, 1.3][cur];
                    }
                });
                grow(ui, pal, "Translucent sidebar (macOS, restart to apply)", false, |ui| {
                    toggle(ui, pal, &mut s.vibrancy);
                });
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
    ui.label(egui::RichText::new(title).font(bold(13.0)).color(pal.label));
    ui.add_space(4.0);
    egui::Frame::new()
        .fill(pal.well)
        .stroke(Stroke::new(1.0, pal.separator))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
    ui.add_space(18.0);
}

/// A settings row: label on the left, controls right-aligned.
fn grow(ui: &mut Ui, pal: &Pal, label: &str, separator: bool, add: impl FnOnce(&mut Ui)) {
    let w = ui.available_width();
    let (row, _) = ui.allocate_exact_size(vec2(w, 38.0), Sense::hover());
    // Controls first (right-aligned), then the label gets whatever width is left.
    let mut right =
        ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::right_to_left(egui::Align::Center)));
    add(&mut right);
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

fn sheet_frame(pal: &Pal) -> egui::Frame {
    egui::Frame::new()
        .fill(pal.bg)
        .corner_radius(CornerRadius::same(18))
        .inner_margin(Margin::same(24))
        .stroke(Stroke::new(1.0, pal.separator))
        .shadow(Shadow { offset: [0, 12], blur: 48, spread: 0, color: Color32::from_black_alpha(80) })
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
                        ui.label(egui::RichText::new(format!("↓ {}/s", fmt_bytes(speed as u64))).color(pal.green));
                    }
                });
            }
            ui.label(
                egui::RichText::new(
                    "Connect each network first (for example two phones over USB tethering, Wi-Fi and a LAN cable). \
                     Each download's connections are spread across the networks you turn on, and faster networks \
                     automatically take over more of the file. Works with servers that allow multiple connections.",
                )
                .font(regular(11.5))
                .color(pal.secondary),
            );
            ui.add_space(8.0);
        });
    }
}

/// `over` (straight alpha) painted on top of an opaque `base`.
fn blend(base: Color32, over: Color32) -> Color32 {
    let a = over.a() as f32 / 255.0;
    let [r, g, b, _] = over.to_srgba_unmultiplied();
    let f = |x: u8, y: u8| (x as f32 * (1.0 - a) + y as f32 * a) as u8;
    Color32::from_rgb(f(base.r(), r), f(base.g(), g), f(base.b(), b))
}

/// A floating card: rounded, softly shadowed, with a fine rim (macOS 26/27 style).
fn floating_card(pal: &Pal) -> egui::Frame {
    egui::Frame::new()
        .fill(pal.sidebar)
        .corner_radius(CornerRadius::same(16))
        .stroke(Stroke::new(1.0, if pal.dark { alpha(Color32::WHITE, 0.07) } else { alpha(Color32::BLACK, 0.06) }))
        .shadow(Shadow {
            offset: [0, 6],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(if pal.dark { 90 } else { 26 }),
        })
}

static REDUCE_MOTION: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Animation length in seconds, or 0 when animations are switched off in Settings.
fn dur(t: f32) -> f32 {
    if REDUCE_MOTION.load(AtOrd::Relaxed) {
        0.0
    } else {
        t
    }
}

fn cap_stroke(pal: &Pal) -> Stroke {
    Stroke::new(1.0, if pal.dark { pal.separator } else { alpha(Color32::BLACK, 0.078) })
}

fn cap_shadow(pal: &Pal) -> Shadow {
    Shadow { offset: [0, 1], blur: 4, spread: 0, color: Color32::from_black_alpha(if pal.dark { 70 } else { 24 }) }
}

/// A capsule: one rounded group of toolbar buttons floating on the bar (34 high, no gaps inside).
fn capsule<R>(ui: &mut Ui, pal: &Pal, buttons: usize, add: impl FnOnce(&mut Ui) -> R) -> R {
    // Exact width (buttons + padding + border) so the capsule sits right in a right-to-left row.
    let w = 32.0 * buttons as f32 + 8.0;
    ui.allocate_ui_with_layout(vec2(w, 34.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        egui::Frame::new()
            .fill(pal.pop)
            .corner_radius(CornerRadius::same(17))
            .stroke(cap_stroke(pal))
            .shadow(cap_shadow(pal))
            .inner_margin(Margin::symmetric(3, 2))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.horizontal(add).inner
            })
            .inner
    })
    .inner
}
/// An icon pill (32 x 28): resting grey, text colour with a soft fill on hover, shrinks a little
/// when pressed, and lights up in the accent colour when `on`.
fn pill_btn(
    ui: &mut Ui,
    pal: &Pal,
    tip: &str,
    on: bool,
    enabled: bool,
    paint: impl FnOnce(&egui::Painter, Pos2, f32, Color32),
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(32.0, 28.0), if enabled { Sense::click() } else { Sense::hover() });
    let ctx = ui.ctx().clone();
    let hov = enabled && resp.hovered();
    let down = enabled && resp.is_pointer_button_down_on();
    let h = ctx.animate_bool_with_time(resp.id.with("h"), hov && !on, dur(0.12));
    let pr = ctx.animate_bool_with_time(resp.id.with("p"), down, dur(0.07));
    let o = ctx.animate_bool_with_time(resp.id.with("o"), on, dur(0.16));
    let r = rect.shrink(pr * 1.5);
    let p = ui.painter();
    if o > 0.0 {
        p.rect_filled(r, 14.0, alpha(pal.accent, 0.14 * o));
    }
    if h > 0.0 {
        p.rect_filled(r, 14.0, alpha(if pal.dark { Color32::WHITE } else { Color32::BLACK }, 0.055 * h.min(1.0)));
    }
    let mut col = mix(pal.secondary, pal.label, h);
    col = mix(col, pal.accent, o);
    if !enabled {
        col = alpha(pal.tertiary, 0.6);
    }
    paint(p, rect.center(), 16.0 * (1.0 - 0.14 * pr), col);
    resp.on_hover_text(tip)
}

/// A floating capsule toolbar holding icon buttons.
fn toolbar_capsule<R>(ui: &mut Ui, pal: &Pal, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(pal.pop)
        .corner_radius(CornerRadius::same(20))
        .stroke(Stroke::new(1.0, if pal.dark { alpha(Color32::WHITE, 0.08) } else { alpha(Color32::BLACK, 0.07) }))
        .shadow(Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(if pal.dark { 70 } else { 22 }) })
        .inner_margin(Margin::symmetric(6, 3))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.horizontal(add).inner
        })
        .inner
}

/// One button that is Pause while downloads run and Play otherwise; the two icons
/// cross-fade and scale a little when it switches.
fn play_pause_button(ui: &mut Ui, pal: &Pal, running: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
    let resp = resp.on_hover_text(if running { "Pause all" } else { "Resume all" });
    if resp.hovered() {
        ui.painter().circle_filled(rect.center(), 16.0, alpha(pal.label, 0.08));
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, running, 0.18);
    let size = 16.0;
    ui.painter().add(egui::Shape::Noop);
    let c = rect.center();
    // pause fades in, play fades out (and the reverse)
    paint_icon(ui.painter(), c, size * (0.7 + 0.3 * t), Ico::Pause, alpha(pal.label, t));
    paint_icon(ui.painter(), c, size * (1.0 - 0.3 * t), Ico::Play, alpha(pal.label, 1.0 - t));
    resp
}

/// A round toolbar button with an icon, a hover highlight and an optional "on" state.
fn bar_button(ui: &mut Ui, pal: &Pal, ico: Ico, tip: &str, on: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
    let bg = if on {
        alpha(pal.accent, if pal.dark { 0.30 } else { 0.16 })
    } else if resp.hovered() {
        alpha(pal.label, 0.08)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().circle_filled(rect.center(), 16.0, bg);
    let col = if on { pal.accent } else { pal.label };
    if ico == Ico::Moon {
        // Filled crescent: a disc with a bite in the button's background colour.
        let capsule = pal.pop;
        let under = if bg == Color32::TRANSPARENT { capsule } else { blend(capsule, bg) };
        let c = rect.center();
        ui.painter().circle_filled(c, 7.0, col);
        ui.painter().circle_filled(c + vec2(3.6, -3.0), 6.0, under);
    } else {
        paint_icon(ui.painter(), rect.center(), 15.0, ico, col);
    }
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
                        ui.label(egui::RichText::new("Combine Internet Connections").font(display(24.0)));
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
                                ui.painter().text(r.center(), Align2::CENTER_CENTER, n, bold(13.0), Color32::WHITE);
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new(title).font(bold(14.5)));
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
                            .corner_radius(CornerRadius::same(10))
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
                                                    ui.label(egui::RichText::new(t).color(pal.green))
                                                }
                                                Err(e) => ui.label(egui::RichText::new(format!("✗ {e}")).color(pal.red)),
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
                                                .font(regular(11.5))
                                                .color(pal.orange),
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
                            (true, 0 | 1) => ("Switch on at least two networks to combine them.".to_string(), pal.orange),
                            (true, n) => (format!("Ready: downloads will use {n} networks at once."), pal.green),
                        };
                        ui.label(egui::RichText::new(txt).font(bold(13.5)).color(col));
                        ui.add_space(12.0);
                        ui.label(egui::RichText::new("If something doesn't work").font(bold(13.5)));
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
                            ui.label(egui::RichText::new(tip).font(regular(12.0)).color(pal.secondary));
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

impl FdmApp {
    /// Toolbar search pill: magnifier, text and a clear button that only shows when there is text.
    fn search_pill(&mut self, ui: &mut Ui, pal: &Pal, width: f32) {
        let (rect, _) = ui.allocate_exact_size(vec2(width, 34.0), Sense::hover());
        let id = egui::Id::unique("fdm-search");
        let focused = ui.memory(|m| m.focused()) == Some(id);
        let ui_p = ui.painter();
        ui_p.add(cap_shadow(pal).as_shape(rect, CornerRadius::same(17)));
        ui_p.rect_filled(rect, 17.0, pal.pop);
        ui_p.rect_stroke(rect, 17.0, if focused { Stroke::new(1.5, alpha(pal.accent, 0.8)) } else { cap_stroke(pal) }, StrokeKind::Inside);
        let cy = rect.center().y;
        paint_icon(ui_p, pos2(rect.left() + 15.0, cy), 14.0, Ico::Search, pal.tertiary);
        let clear_w = if self.search.is_empty() { 10.0 } else { 26.0 };
        let text_rect = Rect::from_min_max(pos2(rect.left() + 28.0, rect.top() + 1.0), pos2(rect.right() - clear_w, rect.bottom() - 1.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
        child.add(
            egui::TextEdit::singleline(&mut self.search)
                .id(id)
                .hint_text(egui::RichText::new("Search downloads").color(pal.tertiary))
                .font(regular(13.0))
                .frame(egui::Frame::NONE)
                .margin(Margin::ZERO)
                .align(Align2::LEFT_CENTER)
                .min_size(vec2(text_rect.width(), 30.0))
                .desired_width(text_rect.width()),
        );
        if focused && ui.input(|i| i.key_pressed(Key::Escape)) {
            self.search.clear();
        }
        if !self.search.is_empty() {
            let r = Rect::from_center_size(pos2(rect.right() - 14.0, cy), vec2(20.0, 20.0));
            let resp = ui.interact(r, egui::Id::unique("fdm-search-clear"), Sense::click());
            let col = if resp.hovered() { pal.label } else { pal.tertiary };
            paint_icon(ui.painter(), r.center(), 11.0, Ico::Close, col);
            if resp.clicked() {
                self.search.clear();
            }
        }
    }
}
