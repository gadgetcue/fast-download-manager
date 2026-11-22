//! The app icon, in the style of macOS 26/27 ("Liquid Glass"): a continuous-
//! corner frosted squircle carrying a "speed arrow" (a download arrow with motion
//! lines) in a blue gradient, with depth shadow, specular sheen and a rim light. Light and
//! dark variants follow the system appearance.
//!
//! The same shader rasterises the window icon at runtime and is mirrored in
//! `tools/make-icons.js` for the .ico / .png / .icns files.

/// Returns straight-alpha RGBA for a `size`×`size` icon.
pub fn render(size: u32, dark: bool) -> Vec<u8> {
    let s = size as f32;
    let ss = if size <= 64 { 4 } else { 2 }; // supersampling
    let mut out = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let mut acc = [0f32; 4];
            for sy in 0..ss {
                for sx in 0..ss {
                    let fx = (x as f32 + (sx as f32 + 0.5) / ss as f32) / s;
                    let fy = (y as f32 + (sy as f32 + 0.5) / ss as f32) / s;
                    if let Some([r, g, b, a]) = shade(fx, fy, dark) {
                        // premultiply while accumulating
                        acc[0] += r * a;
                        acc[1] += g * a;
                        acc[2] += b * a;
                        acc[3] += a;
                    }
                }
            }
            let n = (ss * ss) as f32;
            let a = acc[3] / n;
            let i = ((y * size + x) * 4) as usize;
            if a > 0.0 {
                out[i] = (acc[0] / acc[3] * 255.0).clamp(0.0, 255.0) as u8;
                out[i + 1] = (acc[1] / acc[3] * 255.0).clamp(0.0, 255.0) as u8;
                out[i + 2] = (acc[2] / acc[3] * 255.0).clamp(0.0, 255.0) as u8;
                out[i + 3] = (a * 255.0).clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn over(dst: [f32; 3], src: [f32; 3], a: f32) -> [f32; 3] {
    mix(dst, src, a.clamp(0.0, 1.0))
}

/// Superellipse ("squircle", n≈5) signed distance approximation in unit space.
fn squircle(x: f32, y: f32) -> f32 {
    let m = 0.06; // margin like macOS icon grid
    let half = 0.5 - m;
    let nx = ((x - 0.5).abs() / half).max(0.0);
    let ny = ((y - 0.5).abs() / half).max(0.0);
    let n = 5.0;
    let v = nx.powf(n) + ny.powf(n);
    // map to an approximate distance (in unit space) near the edge
    (v.powf(1.0 / n) - 1.0) * half
}

fn shade(x: f32, y: f32, dark: bool) -> Option<[f32; 4]> {
    let d = squircle(x, y);
    let px = 1.0 / 512.0;
    if d > px {
        return None;
    }
    let edge_a = ((px - d) / (2.0 * px)).clamp(0.0, 1.0);

    // Frosted-glass tile: a soft vertical gradient.
    let (top, bot) = if dark {
        ([0.20, 0.21, 0.24], [0.06, 0.065, 0.08])
    } else {
        ([1.0, 1.0, 1.0], [0.88, 0.91, 0.96])
    };
    let mut c = mix(top, bot, ((y - 0.06) / 0.88).clamp(0.0, 1.0));

    // Glyph colours: a vivid blue gradient (lighter in dark mode).
    let (g_top, g_bot) = if dark {
        ([0.45, 0.78, 1.0], [0.16, 0.52, 1.0])
    } else {
        ([0.20, 0.62, 1.0], [0.0, 0.40, 0.96])
    };
    let gcol = mix(g_top, g_bot, ((y - 0.18) / 0.64).clamp(0.0, 1.0));

    // Soft shadow under the glyph (light) / glow around it (dark): depth like Liquid Glass.
    let (main_sd, lines_sd) = glyph_sdf(x, y - if dark { 0.0 } else { 0.018 });
    let blur = 0.045;
    let shadow = (1.0 - (main_sd.max(0.0) / blur)).clamp(0.0, 1.0);
    if dark {
        c = over(c, [0.10, 0.45, 1.0], shadow * shadow * 0.35);
    } else {
        c = over(c, [0.05, 0.18, 0.45], shadow * shadow * 0.16);
    }

    // Motion lines (semi-transparent) and the arrow with its base bar.
    let (main_d, lines_d) = glyph_sdf(x, y);
    let aa = 1.2 / 512.0;
    let cov = |d: f32| ((aa - d) / (2.0 * aa)).clamp(0.0, 1.0);
    let _ = lines_sd;
    c = over(c, gcol, cov(lines_d) * 0.45);
    let m = cov(main_d);
    if m > 0.0 {
        // Inner glass highlight on the upper part of each stroke.
        let lift = ((-main_d) / 0.05).clamp(0.0, 1.0);
        let sheen = if y < 0.5 { 0.18 } else { 0.08 };
        let g = over(gcol, [1.0, 1.0, 1.0], (1.0 - lift) * sheen);
        c = over(c, g, m);
    }

    // Specular highlight across the top of the tile (glass sheen).
    let hl = ((0.42 - y) / 0.36).clamp(0.0, 1.0);
    c = over(c, [1.0, 1.0, 1.0], hl * hl * if dark { 0.07 } else { 0.12 });

    // Rim light, brighter at the top.
    let rim = (1.0 - (-d / 0.012)).clamp(0.0, 1.0) * if y < 0.5 { 1.0 } else { 0.4 };
    if d > -0.012 {
        c = over(c, [1.0, 1.0, 1.0], rim * if dark { 0.22 } else { 0.55 });
    }
    // Hairline outline so the light icon reads on white backgrounds.
    if !dark && d > -0.006 {
        let k = (1.0 - (-d / 0.006)).clamp(0.0, 1.0);
        c = over(c, [0.55, 0.62, 0.74], k * (0.15 + 0.35 * y));
    }
    Some([c[0], c[1], c[2], edge_a])
}

/// Distance from (x, y) to a capsule (segment a-b with radius r); negative inside.
fn capsule(x: f32, y: f32, ax: f32, ay: f32, bx: f32, by: f32, r: f32) -> f32 {
    let (px, py) = (x - ax, y - ay);
    let (vx, vy) = (bx - ax, by - ay);
    let t = ((px * vx + py * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
    ((px - vx * t).powi(2) + (py - vy * t).powi(2)).sqrt() - r
}

/// Signed distances to the "speed arrow" glyph: (arrow + base bar, motion lines).
/// Geometry matches the chosen concept on a 0..1 grid.
fn glyph_sdf(x: f32, y: f32) -> (f32, f32) {
    let shaft = capsule(x, y, 0.53, 0.20, 0.53, 0.57, 0.05);
    let left = capsule(x, y, 0.35, 0.44, 0.53, 0.62, 0.05);
    let right = capsule(x, y, 0.71, 0.44, 0.53, 0.62, 0.05);
    let bar = capsule(x, y, 0.33, 0.78, 0.73, 0.78, 0.04);
    let main = shaft.min(left).min(right).min(bar);
    let l1 = capsule(x, y, 0.19, 0.32, 0.31, 0.32, 0.025);
    let l2 = capsule(x, y, 0.13, 0.46, 0.25, 0.46, 0.025);
    let l3 = capsule(x, y, 0.19, 0.60, 0.31, 0.60, 0.025);
    (main, l1.min(l2).min(l3))
}

pub fn icon_data(size: u32, dark: bool) -> eframe::egui::IconData {
    eframe::egui::IconData { rgba: render(size, dark), width: size, height: size }
}

/// A texture of the icon for drawing inside the UI (crisp at the given pixel size).
pub fn texture(ctx: &eframe::egui::Context, px: u32, dark: bool) -> eframe::egui::TextureHandle {
    let img = eframe::egui::ColorImage::from_rgba_unmultiplied([px as usize, px as usize], &render(px, dark));
    ctx.load_texture(if dark { "app-icon-dark" } else { "app-icon-light" }, img, eframe::egui::TextureOptions::LINEAR)
}

/// Encode as PNG (used to write icon files from `--export-icons`).
pub fn png(size: u32, dark: bool) -> Vec<u8> {
    let rgba = render(size, dark);
    let mut raw = Vec::with_capacity((size * (size * 4 + 1)) as usize);
    for row in rgba.chunks((size * 4) as usize) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut z = vec![];
    {
        use std::io::Write;
        let mut e = flate2::write::ZlibEncoder::new(&mut z, flate2::Compression::best());
        let _ = e.write_all(&raw);
        let _ = e.finish();
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut c = crc32fast::Hasher::new();
        c.update(kind);
        c.update(data);
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        out.extend_from_slice(&c.finalize().to_be_bytes());
    }
    let mut out = vec![137, 80, 78, 71, 13, 10, 26, 10];
    let mut ihdr = vec![];
    ihdr.extend_from_slice(&size.to_be_bytes());
    ihdr.extend_from_slice(&size.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// Writes all icon assets (PNG sizes, Windows .ico, light and dark) into `dir`.
pub fn export(dir: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for dark in [false, true] {
        let tag = if dark { "dark" } else { "light" };
        std::fs::write(dir.join(format!("icon-{tag}-1024.png")), png(1024, dark))?;
        std::fs::write(dir.join(format!("icon-{tag}-512.png")), png(512, dark))?;
    }
    for s in [16, 32, 48, 128] {
        std::fs::write(dir.join(format!("ext-{s}.png")), png(s, false))?;
    }
    std::fs::write(dir.join("icon.ico"), ico(false))?;
    std::fs::write(dir.join("icon-dark.ico"), ico(true))
}

/// A Windows .ico (PNG entries, 16 to 256 px) of the light or dark icon.
pub fn ico(dark: bool) -> Vec<u8> {
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let imgs: Vec<Vec<u8>> = sizes.iter().map(|s| png(*s, dark)).collect();
    let mut ico = vec![0, 0, 1, 0];
    ico.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut off = 6 + 16 * sizes.len() as u32;
    for (s, img) in sizes.iter().zip(&imgs) {
        ico.push((*s % 256) as u8);
        ico.push((*s % 256) as u8);
        ico.extend_from_slice(&[0, 0, 1, 0, 32, 0]);
        ico.extend_from_slice(&(img.len() as u32).to_le_bytes());
        ico.extend_from_slice(&off.to_le_bytes());
        off += img.len() as u32;
    }
    for img in &imgs {
        ico.extend_from_slice(img);
    }
    ico
}
