//! Apple-style motion: cubic-bezier curves, tweens that only ask for redraws while
//! something is moving, and a "Reduce motion" switch that keeps fades but drops movement.

use eframe::egui::{Context, Id};
use std::sync::atomic::{AtomicBool, Ordering};

/// A CSS-style `cubic-bezier(x1, y1, x2, y2)` timing curve.
#[derive(Clone, Copy)]
pub struct Curve(f32, f32, f32, f32);

/// Sheets and panels (iOS presentation curve).
pub const SHEET: Curve = Curve(0.32, 0.72, 0.0, 1.0);
/// Small state changes.
pub const STANDARD: Curve = Curve(0.2, 0.8, 0.2, 1.0);
/// A gentle overshoot, used sparingly (switch knob, segmented thumb).
pub const SPRING: Curve = Curve(0.34, 1.3, 0.64, 1.0);

impl Curve {
    pub fn at(self, x: f32) -> f32 {
        if x <= 0.0 {
            return 0.0;
        }
        if x >= 1.0 {
            return 1.0;
        }
        let axis = |a: f32, b: f32, t: f32| {
            let u = 1.0 - t;
            3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
        };
        // x(t) rises monotonically, so bisection always finds the matching t.
        let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
        for _ in 0..24 {
            let mid = (lo + hi) / 2.0;
            if axis(self.0, self.2, mid) < x {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        axis(self.1, self.3, (lo + hi) / 2.0)
    }
}

static APP_REDUCE: AtomicBool = AtomicBool::new(false);
static OS_REDUCE: AtomicBool = AtomicBool::new(false);

/// The app's own "Reduce motion" setting.
pub fn set_reduce(on: bool) {
    APP_REDUCE.store(on, Ordering::Relaxed);
}

/// Follow Windows Settings > Accessibility > Visual effects > Animation effects.
pub fn refresh_system_preference() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW};
        let mut on: i32 = 1;
        if SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut on as *mut i32 as _, 0) != 0 {
            OS_REDUCE.store(on == 0, Ordering::Relaxed);
        }
    }
}

pub fn reduced() -> bool {
    APP_REDUCE.load(Ordering::Relaxed) || OS_REDUCE.load(Ordering::Relaxed)
}

/// Multiplier for movement and scaling: 0 when motion is reduced (fades still play).
pub fn shift() -> f32 {
    if reduced() { 0.0 } else { 1.0 }
}

#[derive(Clone, Copy)]
struct Tween {
    from: f32,
    to: f32,
    start: f64,
    frame: u64,
}

/// Glides towards `target`. The first time an id is seen it starts at the target.
pub fn tween(ctx: &Context, id: Id, target: f32, secs: f32, curve: Curve) -> f32 {
    run(ctx, id, None, target, secs, curve)
}

/// 0 → 1 from the first frame `id` is shown; starts over after it has been away.
pub fn appear(ctx: &Context, id: Id, secs: f32, curve: Curve) -> f32 {
    run(ctx, id, Some(0.0), 1.0, secs, curve)
}

fn run(ctx: &Context, id: Id, enter_from: Option<f32>, target: f32, secs: f32, curve: Curve) -> f32 {
    let now = ctx.input(|i| i.time);
    let frame = ctx.cumulative_frame_nr();
    let key = id.with("fdm-tween");
    let old: Option<Tween> = ctx.data(|d| d.get_temp(key));
    let value = |t: &Tween| {
        let x = if secs <= 0.0 { 1.0 } else { ((now - t.start) as f32 / secs).clamp(0.0, 1.0) };
        (t.from + (t.to - t.from) * curve.at(x), x)
    };
    let mut t = match old {
        // An "appear" that skipped a frame was off screen: play it again.
        Some(t) if enter_from.is_none() || frame <= t.frame + 1 => t,
        _ => Tween { from: enter_from.unwrap_or(target), to: target, start: now, frame },
    };
    if t.to != target {
        t = Tween { from: value(&t).0, to: target, start: now, frame };
    }
    t.frame = frame;
    let (v, x) = value(&t);
    ctx.data_mut(|d| d.insert_temp(key, t));
    if x < 1.0 && t.from != t.to {
        ctx.request_repaint();
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_start_and_end_in_place() {
        for c in [SHEET, STANDARD, SPRING] {
            assert_eq!(c.at(0.0), 0.0);
            assert_eq!(c.at(1.0), 1.0);
            assert!(c.at(0.999) > 0.98);
        }
        assert!(STANDARD.at(0.3) > 0.6, "eases out");
    }
}
