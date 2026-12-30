//! Development only (`--features shots`): saves the window to the PNG named by FDM_SHOT
//! after FDM_SHOT_MS milliseconds, then quits.

use eframe::egui;
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Default)]
pub struct Shot {
    started: Option<Instant>,
    asked: bool,
    image: Arc<Mutex<Option<Arc<egui::ColorImage>>>>,
    setup: bool,
    /// Scripted input still to play, from FDM_INPUT: "<ms> click x y; <ms> key esc; ...".
    script: Option<std::collections::VecDeque<(u128, String)>>,
    release: Vec<egui::Event>,
}

impl Shot {
    /// True once, a moment after the window has opened.
    pub fn first(&mut self) -> bool {
        let start = *self.started.get_or_insert_with(Instant::now);
        start.elapsed().as_millis() >= 800 && !std::mem::replace(&mut self.setup, true)
    }

    /// Plays FDM_INPUT into the app (positions are in points).
    pub fn input(&mut self, raw: &mut egui::RawInput) {
        raw.events.append(&mut self.release);
        let script = self.script.get_or_insert_with(|| {
            std::env::var("FDM_INPUT")
                .unwrap_or_default()
                .split(';')
                .filter_map(|s| s.trim().split_once(' ').and_then(|(t, c)| Some((t.parse().ok()?, c.to_string()))))
                .collect()
        });
        // Screenshots show the focused look unless FDM_BLUR asks for the background one.
        raw.focused = std::env::var_os("FDM_BLUR").is_none();
        if std::env::var_os("FDM_INPUT").is_none() {
            return;
        }
        let start = *self.started.get_or_insert_with(Instant::now);
        if script.front().is_none_or(|s| start.elapsed().as_millis() < s.0) {
            return;
        }
        let Some((_, cmd)) = script.pop_front() else { return };
        let w: Vec<&str> = cmd.split_whitespace().collect();
        let at = || egui::pos2(w[1].parse().unwrap_or(0.0), w[2].parse().unwrap_or(0.0));
        let none = egui::Modifiers::NONE;
        match w.first().copied() {
            Some("move") => raw.events.push(egui::Event::PointerMoved(at())),
            Some(kind @ ("click" | "rclick")) => {
                let button = if kind == "click" { egui::PointerButton::Primary } else { egui::PointerButton::Secondary };
                let pos = at();
                raw.events.push(egui::Event::PointerMoved(pos));
                raw.events.push(egui::Event::PointerButton { pos, button, pressed: true, modifiers: none });
                self.release.push(egui::Event::PointerButton { pos, button, pressed: false, modifiers: none });
            }
            Some("scroll") => {
                raw.events.push(egui::Event::PointerMoved(at()));
                raw.events.push(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -w[3].parse().unwrap_or(0.0)),
                    phase: egui::TouchPhase::Move,
                    modifiers: none,
                    source: egui::MouseWheelSource::Wheel,
                });
            }
            Some("key") => {
                let (ctrl, name) = w[1].strip_prefix("ctrl+").map_or((false, w[1]), |n| (true, n));
                let modifiers = egui::Modifiers { ctrl, command: ctrl, ..none };
                if let Some(key) = egui::Key::from_name(name) {
                    for (pressed, list) in [(true, &mut raw.events), (false, &mut self.release)] {
                        list.push(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
                    }
                }
            }
            _ => {}
        }
    }

    pub fn tick(&mut self, ctx: &egui::Context) {
        let Ok(path) = std::env::var("FDM_SHOT") else { return };
        let start = *self.started.get_or_insert_with(Instant::now);
        let after = std::env::var("FDM_SHOT_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(2500);
        ctx.request_repaint();
        let image = self.image.lock().unwrap().take();
        if let Some(img) = image {
            let _ = std::fs::write(path, png(&img));
            std::process::exit(0);
        }
        if !self.asked && start.elapsed().as_millis() >= after {
            self.asked = true;
            let slot = self.image.clone();
            let done = egui::ScreenshotCallback::new(move |img| *slot.lock().unwrap() = Some(img));
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(done));
        }
    }
}

fn png(img: &egui::ColorImage) -> Vec<u8> {
    let [w, h] = img.size;
    let mut raw = Vec::with_capacity(h * (w * 4 + 1));
    for row in img.pixels.chunks(w) {
        raw.push(0);
        for c in row {
            raw.extend_from_slice(&[c.r(), c.g(), c.b(), if std::env::var_os("FDM_SHOT_ALPHA").is_some() { c.a() } else { 255 }]);
        }
    }
    let mut z = vec![];
    {
        use std::io::Write;
        let mut e = flate2::write::ZlibEncoder::new(&mut z, flate2::Compression::default());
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
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}
