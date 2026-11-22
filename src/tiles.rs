//! Sidebar icon tiles in the macOS 26/27 style: a smooth continuous-corner glass
//! tile (dark in dark mode, light in light mode) carrying an SF-Symbols-style glyph
//! in the item's colour. Each tile is rasterised with anti-aliasing at the exact
//! physical pixel size, so edges are smooth at every display scale.

use tiny_skia::{
    BlendMode, Color, FillRule, GradientStop, LinearGradient, Mask, MaskType, Paint, Path, PathBuilder, Pixmap,
    Point, Rect, SpreadMode, Stroke, Transform,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Glyph {
    Down,
    Play,
    List,
    Clock,
    Warn,
    Film,
    Note,
    Doc,
    Archive,
    Apps,
    Photo,
    Ellipsis,
    Gear,
    Wifi,
    Phone,
}

fn solid(r: u8, g: u8, b: u8, a: u8) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(r, g, b, a);
    p.anti_alias = true;
    p
}

fn gradient(top: [u8; 4], bottom: [u8; 4], y0: f32, y1: f32) -> Paint<'static> {
    let mut p = Paint::default();
    p.anti_alias = true;
    p.shader = LinearGradient::new(
        Point::from_xy(0.0, y0),
        Point::from_xy(0.0, y1),
        vec![
            GradientStop::new(0.0, Color::from_rgba8(top[0], top[1], top[2], top[3])),
            GradientStop::new(1.0, Color::from_rgba8(bottom[0], bottom[1], bottom[2], bottom[3])),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap_or(tiny_skia::Shader::SolidColor(Color::from_rgba8(top[0], top[1], top[2], top[3])));
    p
}

/// A rounded square with continuous ("squircle-like") corners.
fn tile_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    // The control-point factor pushes the curve further into the corner than a
    // circular arc would, which is what gives Apple's icons their softer look.
    let k = 0.66;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + r * k, y, x + w, y + r - r * k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + r * k, x + w - r + r * k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - r * k, y + h, x, y + h - r + r * k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - r * k, x + r - r * k, y, x + r, y);
    pb.close();
    pb.finish()
}

struct Canvas {
    px: Pixmap,
    cx: f32,
    cy: f32,
    k: f32,
    w: f32,
    /// Blend used by `line` (DestinationOut cuts a shape out of what is already drawn).
    line_blend: BlendMode,
}

impl Canvas {
    fn p(&self, x: f32, y: f32) -> (f32, f32) {
        (self.cx + x * self.k, self.cy + y * self.k)
    }
    fn stroke(&self, width: f32) -> Stroke {
        Stroke { width, line_cap: tiny_skia::LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Stroke::default() }
    }
    fn line(&mut self, pts: &[(f32, f32)], width: f32) {
        let mut pb = PathBuilder::new();
        for (i, &(x, y)) in pts.iter().enumerate() {
            let (a, b) = self.p(x, y);
            if i == 0 {
                pb.move_to(a, b);
            } else {
                pb.line_to(a, b);
            }
        }
        if let Some(path) = pb.finish() {
            let s = self.stroke(width);
            let mut paint = solid(255, 255, 255, 255);
            paint.blend_mode = self.line_blend;
            self.px.stroke_path(&path, &paint, &s, Transform::identity(), None);
        }
    }
    fn fill_poly(&mut self, pts: &[(f32, f32)], round: f32, blend: BlendMode) {
        let mut pb = PathBuilder::new();
        for (i, &(x, y)) in pts.iter().enumerate() {
            let (a, b) = self.p(x, y);
            if i == 0 {
                pb.move_to(a, b);
            } else {
                pb.line_to(a, b);
            }
        }
        pb.close();
        if let Some(path) = pb.finish() {
            let mut paint = solid(255, 255, 255, 255);
            paint.blend_mode = blend;
            self.px.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
            if round > 0.0 {
                let s = self.stroke(round);
                self.px.stroke_path(&path, &paint, &s, Transform::identity(), None);
            }
        }
    }
    fn dot(&mut self, x: f32, y: f32, r: f32, blend: BlendMode) {
        let (a, b) = self.p(x, y);
        if let Some(path) = PathBuilder::from_circle(a, b, r * self.k) {
            let mut paint = solid(255, 255, 255, 255);
            paint.blend_mode = blend;
            self.px.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }
    fn ring(&mut self, x: f32, y: f32, r: f32, width: f32) {
        let (a, b) = self.p(x, y);
        if let Some(path) = PathBuilder::from_circle(a, b, r * self.k) {
            let s = self.stroke(width);
            self.px.stroke_path(&path, &solid(255, 255, 255, 255), &s, Transform::identity(), None);
        }
    }
    fn rrect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, width: Option<f32>) {
        let (ax, ay) = self.p(x0, y0);
        let (bx, by) = self.p(x1, y1);
        let rad = r * self.k;
        let mut pb = PathBuilder::new();
        let kk = 0.5523;
        pb.move_to(ax + rad, ay);
        pb.line_to(bx - rad, ay);
        pb.cubic_to(bx - rad + rad * kk, ay, bx, ay + rad - rad * kk, bx, ay + rad);
        pb.line_to(bx, by - rad);
        pb.cubic_to(bx, by - rad + rad * kk, bx - rad + rad * kk, by, bx - rad, by);
        pb.line_to(ax + rad, by);
        pb.cubic_to(ax + rad - rad * kk, by, ax, by - rad + rad * kk, ax, by - rad);
        pb.line_to(ax, ay + rad);
        pb.cubic_to(ax, ay + rad - rad * kk, ax + rad - rad * kk, ay, ax + rad, ay);
        pb.close();
        if let Some(path) = pb.finish() {
            let paint = solid(255, 255, 255, 255);
            match width {
                Some(wd) => {
                    let s = self.stroke(wd);
                    self.px.stroke_path(&path, &paint, &s, Transform::identity(), None);
                }
                None => self.px.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None),
            }
        }
    }
}

/// Draw the glyph in white (alpha = coverage) on a transparent pixmap.
fn draw_glyph(g: Glyph, c: &mut Canvas) {
    let w = c.w;
    match g {
        Glyph::Down => {
            c.line(&[(0.0, -0.32), (0.0, 0.1)], w);
            c.line(&[(-0.2, -0.08), (0.0, 0.14), (0.2, -0.08)], w);
            c.line(&[(-0.27, 0.32), (0.27, 0.32)], w);
        }
        Glyph::Play => {
            c.fill_poly(&[(-0.17, -0.3), (0.31, 0.0), (-0.17, 0.3)], w * 0.8, BlendMode::SourceOver);
        }
        Glyph::List => {
            for y in [-0.24, 0.0, 0.24] {
                c.dot(-0.28, y, 0.055, BlendMode::SourceOver);
                c.line(&[(-0.12, y), (0.3, y)], w);
            }
        }
        Glyph::Clock => {
            c.ring(0.0, 0.0, 0.31, w);
            c.line(&[(0.0, -0.16), (0.0, 0.0), (0.13, 0.08)], w * 0.9);
        }
        Glyph::Warn => {
            c.fill_poly(&[(0.0, -0.3), (0.31, 0.24), (-0.31, 0.24)], w * 1.1, BlendMode::SourceOver);
            c.line_blend = BlendMode::DestinationOut;
            c.line(&[(0.0, -0.08), (0.0, 0.05)], w * 0.95);
            c.dot(0.0, 0.15, 0.058, BlendMode::DestinationOut);
            c.line_blend = BlendMode::SourceOver;
        }
        Glyph::Film => {
            c.rrect(-0.31, -0.22, 0.31, 0.22, 0.09, Some(w));
            c.fill_poly(&[(-0.07, -0.1), (0.12, 0.0), (-0.07, 0.1)], w * 0.5, BlendMode::SourceOver);
        }
        Glyph::Note => {
            c.dot(-0.11, 0.2, 0.115, BlendMode::SourceOver);
            c.line(&[(0.0, 0.2), (0.0, -0.3)], w * 0.9);
            c.line(&[(0.0, -0.3), (0.2, -0.2), (0.22, -0.06)], w * 0.9);
        }
        Glyph::Doc => {
            c.rrect(-0.22, -0.32, 0.22, 0.32, 0.07, Some(w));
            c.line(&[(-0.1, -0.08), (0.1, -0.08)], w * 0.8);
            c.line(&[(-0.1, 0.06), (0.1, 0.06)], w * 0.8);
            c.line(&[(-0.1, 0.2), (0.02, 0.2)], w * 0.8);
        }
        Glyph::Archive => {
            c.rrect(-0.32, -0.27, 0.32, -0.07, 0.05, Some(w));
            c.line(&[(-0.25, -0.07), (-0.25, 0.22), (-0.2, 0.28), (0.2, 0.28), (0.25, 0.22), (0.25, -0.07)], w);
            c.line(&[(-0.09, 0.05), (0.09, 0.05)], w * 0.9);
        }
        Glyph::Apps => {
            for (x, y) in [(-0.15, -0.15), (0.15, -0.15), (-0.15, 0.15), (0.15, 0.15)] {
                c.rrect(x - 0.11, y - 0.11, x + 0.11, y + 0.11, 0.05, None);
            }
        }
        Glyph::Photo => {
            c.rrect(-0.31, -0.25, 0.31, 0.25, 0.08, Some(w));
            c.dot(-0.12, -0.08, 0.06, BlendMode::SourceOver);
            c.line(&[(-0.27, 0.2), (-0.06, 0.02), (0.07, 0.14), (0.15, 0.07), (0.27, 0.2)], w * 0.85);
        }
        Glyph::Ellipsis => {
            for x in [-0.24, 0.0, 0.24] {
                c.dot(x, 0.0, 0.07, BlendMode::SourceOver);
            }
        }
        Glyph::Wifi => {
            for rad in [0.14f32, 0.27, 0.40] {
                let pts: Vec<(f32, f32)> = (0..=12)
                    .map(|i| {
                        let a = (-135.0 + i as f32 * (90.0 / 12.0)).to_radians();
                        (a.cos() * rad, 0.22 + a.sin() * rad)
                    })
                    .collect();
                c.line(&pts, w);
            }
            c.dot(0.0, 0.22, 0.06, BlendMode::SourceOver);
        }
        Glyph::Phone => {
            c.rrect(-0.17, -0.33, 0.17, 0.33, 0.07, Some(w));
            c.line(&[(-0.05, 0.21), (0.05, 0.21)], w * 0.9);
        }
        Glyph::Gear => {
            c.ring(0.0, 0.0, 0.2, w);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let (s, co) = a.sin_cos();
                c.line(&[(co * 0.27, s * 0.27), (co * 0.33, s * 0.33)], w * 1.25);
            }
        }
    }
}

/// Premultiplied RGBA pixels of one tile, `px` × `px`.
pub fn render(g: Glyph, px: u32, dark: bool, tint: [u8; 3]) -> Vec<u8> {
    let size = px as f32;
    let Some(mut tile) = Pixmap::new(px, px) else { return vec![0; (px * px * 4) as usize] };

    // Tile body: a glass-like vertical gradient with a soft rim.
    let inset = 0.5;
    let radius = size * 0.235;
    if let Some(path) = tile_path(inset, inset, size - 2.0 * inset, size - 2.0 * inset, radius) {
        let (top, bottom) = if dark { ([40, 41, 46, 255], [18, 19, 22, 255]) } else { ([255, 255, 255, 255], [233, 233, 239, 255]) };
        tile.fill_path(&path, &gradient(top, bottom, 0.0, size), FillRule::Winding, Transform::identity(), None);
        // Top highlight (inner rim light).
        let rim = if dark { ([255, 255, 255, 58], [255, 255, 255, 0]) } else { ([255, 255, 255, 255], [255, 255, 255, 0]) };
        let stroke = Stroke { width: (size * 0.045).max(0.9), ..Stroke::default() };
        tile.stroke_path(&path, &gradient(rim.0, rim.1, 0.0, size * 0.55), &stroke, Transform::identity(), None);
        // Hairline edge so the tile reads on any background.
        let edge = if dark { solid(0, 0, 0, 90) } else { solid(0, 0, 0, 38) };
        let hair = Stroke { width: 0.8, ..Stroke::default() };
        if let Some(outer) = tile_path(0.4, 0.4, size - 0.8, size - 0.8, radius) {
            tile.stroke_path(&outer, &edge, &hair, Transform::identity(), None);
        }
    }

    // Glyph mask.
    if let Some(glyph_px) = Pixmap::new(px, px) {
        let mut canvas = Canvas { px: glyph_px, cx: size / 2.0, cy: size / 2.0, k: size * 0.74, w: (size * 0.74 * 0.1).max(1.4), line_blend: BlendMode::SourceOver };
        draw_glyph(g, &mut canvas);
        {
            let mask = Mask::from_pixmap(canvas.px.as_ref(), MaskType::Alpha);
            let (hi, lo) = if dark {
                let up = |c: u8| c.saturating_add(((255 - c) as f32 * 0.18) as u8);
                ([up(tint[0]), up(tint[1]), up(tint[2]), 255], [tint[0], tint[1], tint[2], 255])
            } else {
                let dn = |c: u8| (c as f32 * 0.92) as u8;
                ([tint[0], tint[1], tint[2], 255], [dn(tint[0]), dn(tint[1]), dn(tint[2]), 255])
            };
            if let Some(full) = Rect::from_xywh(0.0, 0.0, size, size) {
                tile.fill_rect(full, &gradient(hi, lo, size * 0.2, size * 0.8), Transform::identity(), Some(&mask));
            }
        }
    }
    tile.take()
}
