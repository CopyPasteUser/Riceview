//! Viewport math (fit, 100%, wheel/pinch zoom around cursor, pan)
//! and event-driven slideshow scheduling (no polling loop).
use crate::image_io::Rotation;
use std::time::{Duration, Instant};

pub const MIN_ZOOM: f32 = 0.05;
pub const MAX_ZOOM: f32 = 16.0;
pub const ZOOM_STEP: f32 = 1.25;
pub const FIT_MARGIN_PX: f32 = 16.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ZoomMode {
    #[default]
    Fit,
    Manual(f32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ViewState {
    pub zoom: ZoomMode,
    pub pan: [f32; 2],
    pub rotation: Rotation,
}

impl ViewState {
    pub fn reset(&mut self) {
        self.zoom = ZoomMode::Fit;
        self.pan = [0.0, 0.0];
        self.rotation = Rotation::Deg0;
    }

    pub fn set_fit(&mut self) {
        self.zoom = ZoomMode::Fit;
        self.pan = [0.0, 0.0];
    }

    pub fn set_actual_size(&mut self) {
        self.zoom = ZoomMode::Manual(1.0);
        self.pan = [0.0, 0.0];
    }

    pub fn pan_by(&mut self, dx: f32, dy: f32) {
        self.pan[0] += dx;
        self.pan[1] += dy;
    }

    /// Scale that fits the image inside the available canvas with margin,
    /// capped at 1.0 so small images remain crisp at 100% by default.
    pub fn fit_scale(img_w: f32, img_h: f32, avail_w: f32, avail_h: f32) -> f32 {
        if img_w <= 0.0 || img_h <= 0.0 || avail_w <= 0.0 || avail_h <= 0.0 {
            return 1.0;
        }
        let target_w = (avail_w - FIT_MARGIN_PX * 2.0).max(1.0);
        let target_h = (avail_h - FIT_MARGIN_PX * 2.0).max(1.0);
        (target_w / img_w).min(target_h / img_h).min(1.0)
    }

    pub fn effective_scale(&self, img_w: f32, img_h: f32, avail_w: f32, avail_h: f32) -> f32 {
        match self.zoom {
            ZoomMode::Fit => Self::fit_scale(img_w, img_h, avail_w, avail_h),
            ZoomMode::Manual(s) => s.clamp(MIN_ZOOM, MAX_ZOOM),
        }
    }

    pub fn zoom_percent(&self, img_w: f32, img_h: f32, avail_w: f32, avail_h: f32) -> u32 {
        (self.effective_scale(img_w, img_h, avail_w, avail_h) * 100.0).round() as u32
    }

    /// Adjust zoom by `factor`, keeping the image point under
    /// `cursor_offset_from_center` anchored in place.
    pub fn zoom_by(
        &mut self,
        factor: f32,
        img_w: f32,
        img_h: f32,
        avail_w: f32,
        avail_h: f32,
        cursor_offset_from_center: [f32; 2],
    ) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let old_scale = self.effective_scale(img_w, img_h, avail_w, avail_h);
        let new_scale = (old_scale * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let ratio = new_scale / old_scale;
        self.pan[0] =
            cursor_offset_from_center[0] - (cursor_offset_from_center[0] - self.pan[0]) * ratio;
        self.pan[1] =
            cursor_offset_from_center[1] - (cursor_offset_from_center[1] - self.pan[1]) * ratio;
        self.zoom = ZoomMode::Manual(new_scale);
    }
}

/// Event-driven slideshow timer. Never spawns a thread or polls while inactive.
#[derive(Clone, Debug)]
pub struct Slideshow {
    pub active: bool,
    pub interval_secs: u32,
    next_tick: Option<Instant>,
}

impl Slideshow {
    pub fn new(interval_secs: u32) -> Self {
        Self {
            active: false,
            interval_secs: interval_secs.clamp(1, 60),
            next_tick: None,
        }
    }

    pub fn set_interval(&mut self, secs: u32) {
        self.interval_secs = secs.clamp(1, 60);
    }

    pub fn start(&mut self, now: Instant) {
        self.active = true;
        self.next_tick = Some(now + Duration::from_secs(self.interval_secs as u64));
    }

    pub fn stop(&mut self) {
        self.active = false;
        self.next_tick = None;
    }

    pub fn toggle(&mut self, now: Instant) {
        if self.active {
            self.stop();
        } else {
            self.start(now);
        }
    }

    /// Returns:
    /// - `None` if inactive (no repaint should be scheduled),
    /// - `Some(Duration::ZERO)` if it is time to advance to the next image,
    /// - `Some(remaining)` to pass to `ctx.request_repaint_after(remaining)`.
    pub fn poll(&mut self, now: Instant) -> Option<Duration> {
        if !self.active {
            return None;
        }
        let interval = Duration::from_secs(self.interval_secs as u64);
        let deadline = self.next_tick.unwrap_or(now + interval);
        if now >= deadline {
            self.next_tick = Some(now + interval);
            Some(Duration::ZERO)
        } else {
            self.next_tick = Some(deadline);
            Some(deadline - now)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_scale_shrinks_large_and_caps_small_at_one() {
        let s = ViewState::fit_scale(2000.0, 1000.0, 1032.0, 800.0);
        // Available minus margin = 1000 x 768 -> 1000 / 2000 = 0.5
        assert!((s - 0.5).abs() < 1e-4);
        assert_eq!(ViewState::fit_scale(200.0, 100.0, 1000.0, 800.0), 1.0);
        assert_eq!(ViewState::fit_scale(0.0, 100.0, 1000.0, 800.0), 1.0);
    }

    #[test]
    fn zoom_by_clamps_and_preserves_cursor_anchor() {
        let mut view = ViewState {
            zoom: ZoomMode::Manual(1.0),
            pan: [10.0, -20.0],
            rotation: Rotation::Deg0,
        };
        let cursor = [100.0, 50.0];
        let img_before = [
            (cursor[0] - view.pan[0]) / 1.0,
            (cursor[1] - view.pan[1]) / 1.0,
        ];
        view.zoom_by(2.0, 800.0, 600.0, 800.0, 600.0, cursor);
        let new_scale = view.effective_scale(800.0, 600.0, 800.0, 600.0);
        assert!((new_scale - 2.0).abs() < 1e-4);
        let img_after = [
            (cursor[0] - view.pan[0]) / new_scale,
            (cursor[1] - view.pan[1]) / new_scale,
        ];
        assert!((img_before[0] - img_after[0]).abs() < 1e-3);
        assert!((img_before[1] - img_after[1]).abs() < 1e-3);

        view.zoom_by(1000.0, 800.0, 600.0, 800.0, 600.0, [0.0, 0.0]);
        assert_eq!(view.effective_scale(800.0, 600.0, 800.0, 600.0), MAX_ZOOM);
        view.zoom_by(0.0001, 800.0, 600.0, 800.0, 600.0, [0.0, 0.0]);
        assert_eq!(view.effective_scale(800.0, 600.0, 800.0, 600.0), MIN_ZOOM);
    }

    #[test]
    fn slideshow_poll_is_event_driven() {
        let t0 = Instant::now();
        let mut ss = Slideshow::new(5);
        assert_eq!(ss.poll(t0), None);
        ss.start(t0);
        assert_eq!(
            ss.poll(t0 + Duration::from_secs(2)),
            Some(Duration::from_secs(3))
        );
        assert_eq!(ss.poll(t0 + Duration::from_secs(5)), Some(Duration::ZERO));
        assert_eq!(
            ss.poll(t0 + Duration::from_secs(6)),
            Some(Duration::from_secs(4))
        );
        ss.stop();
        assert_eq!(ss.poll(t0 + Duration::from_secs(10)), None);
    }
}
