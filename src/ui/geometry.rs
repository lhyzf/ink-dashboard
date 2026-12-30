use crate::config::{Mapping, Settings};
use gpui::{Bounds, Pixels, point, px, size};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub fn right(self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
    pub fn cx(self) -> f32 {
        self.x + self.w * 0.5
    }
    pub fn cy(self) -> f32 {
        self.y + self.h * 0.5
    }

    pub fn inset(self, x: f32, y: f32) -> Self {
        rect(self.x + x, self.y + y, self.w - x * 2., self.h - y * 2.)
    }

    pub fn row(self, y: f32, height: f32) -> Self {
        rect(self.x, self.y + y, self.w, height)
    }
    pub fn col(self, x: f32, width: f32) -> Self {
        rect(self.x + x, self.y, width, self.h)
    }

    pub fn split(self, i: usize, n: usize, gap: f32) -> Self {
        let width = (self.w + gap) / n as f32;
        self.col(i as f32 * width, width - gap)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Projection {
    pub paper: Rect,
    pub sx: f32,
    pub sy: f32,
    left: f32,
    top: f32,
    pub(super) panel_grid: Option<f32>,
}

impl Projection {
    /// In windowed mode the controller still rescales the whole monitor.
    /// Only the portion occupied by the viewport belongs to this dashboard.
    pub fn windowed(w: f32, h: f32, dpr: f32, settings: &Settings, monitor: (f32, f32)) -> Self {
        let d = &settings.display;
        if d.mapping != Mapping::Corrected
            || w <= 0.
            || h <= 0.
            || monitor.0 <= 0.
            || monitor.1 <= 0.
        {
            return Self::display(w, h, dpr, settings);
        }
        let panel_w = w / monitor.0 * d.display_ratio_w as f32;
        let panel_h = h / monitor.1 * d.display_ratio_h as f32;
        let mut map = Self::new(
            w,
            h,
            Mapping::Corrected,
            (panel_w / panel_h).clamp(0.25, 4.),
        );
        if d.has_resolution() {
            map = map.with_panel(panel_w.round() as u32, panel_h.round() as u32, dpr);
        }
        map
    }

    pub fn display(w: f32, h: f32, dpr: f32, settings: &Settings) -> Self {
        let (width, height) = (
            settings.display.display_ratio_w,
            settings.display.display_ratio_h,
        );
        let mode = settings.display.mapping;
        let mut map = Self::new(w, h, mode, width as f32 / height as f32);
        match mode {
            Mapping::Corrected => map = map.with_panel(width, height, dpr),
            Mapping::Pixel if settings.display.has_resolution() => {
                // Some controllers crop the centre of the source signal instead of scaling it.
                // Retain a proportional preview if the window is smaller than the panel.
                let scale = map.sx.min(height as f32 / (map.paper.h * dpr));
                map.sx = scale;
                map.sy = scale;
                map.left = ((w - map.paper.w * scale) * dpr * 0.5).round() / dpr;
                map.top = ((h - map.paper.h * scale) * dpr * 0.5).round() / dpr;
            }
            _ => {}
        }
        map
    }

    /// Coordinates are in panel space. The output may be pre-distorted for a controller
    /// which rescales the entire video signal onto a panel with a different aspect ratio.
    pub fn new(w: f32, h: f32, mode: Mapping, target: f32) -> Self {
        let (w, h) = (w.max(1.), h.max(1.));
        let panel = match mode {
            Mapping::Native => (w / h).clamp(0.25, 4.0),
            _ => target,
        };
        let signal = if mode == Mapping::Corrected {
            w / h
        } else {
            panel
        };
        let output_h = h.min(w / signal);
        let output_w = output_h * signal;
        let paper = rect(0., 0., 720. * panel.max(1.), 720. / panel.min(1.));
        Self {
            paper,
            sx: output_w / paper.w,
            sy: output_h / paper.h,
            left: (w - output_w) * 0.5,
            top: (h - output_h) * 0.5,
            panel_grid: None,
        }
    }

    /// A resolution (1800x900) carries more information than an aspect ratio (2:1).
    /// When the input has sufficient pixels, place rule edges on the *panel* grid first.
    pub fn with_panel(mut self, width: u32, height: u32, dpr: f32) -> Self {
        let grid = height as f32 / self.paper.h;
        if width.min(height) >= 240 && grid <= self.sx.min(self.sy) * dpr + 0.001 {
            self.panel_grid = Some(grid);
        }
        self
    }

    pub fn font_scale(self, dpr: f32) -> f32 {
        self.panel_grid.map_or(dpr, |grid| grid / self.sy)
    }

    pub fn panel_size(self) -> Option<(u32, u32)> {
        self.panel_grid.map(|grid| {
            (
                (self.paper.w * grid).round() as u32,
                (self.paper.h * grid).round() as u32,
            )
        })
    }

    pub fn signal_size(self, dpr: f32) -> (u32, u32) {
        (
            (self.paper.w * self.sx * dpr).round() as u32,
            (self.paper.h * self.sy * dpr).round() as u32,
        )
    }

    pub fn x(self, x: f32) -> f32 {
        self.left + x * self.sx
    }
    pub fn y(self, y: f32) -> f32 {
        self.top + y * self.sy
    }

    /// Drawing and GPUI hit regions use the exact same transform.
    pub fn bounds(self, r: Rect) -> Bounds<Pixels> {
        Bounds::new(
            point(px(self.x(r.x)), px(self.y(r.y))),
            size(px(r.w * self.sx), px(r.h * self.sy)),
        )
    }

    pub fn pixels(self, r: Rect, dpr: f32) -> Bounds<Pixels> {
        let snap = |v: f32| (v * dpr).round() / dpr;
        let panel = |v: f32| self.panel_grid.map_or(v, |grid| (v * grid).round() / grid);
        let left = snap(self.x(panel(r.x)));
        let top = snap(self.y(panel(r.y)));
        let width = (snap(self.x(panel(r.right()))) - left).max(1. / dpr);
        let height = (snap(self.y(panel(r.bottom()))) - top).max(1. / dpr);
        Bounds::new(point(px(left), px(top)), size(px(width), px(height)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrected_windows_follow_the_monitor_transform_when_resized() {
        let mut s = Settings::default();
        s.display.set_target(1800, 900);
        for dpr in [1., 1.25, 1.5, 2.] {
            for (w, h) in [(1280., 720.), (960., 720.), (800., 900.), (1920., 1080.)] {
                let p = Projection::windowed(w / dpr, h / dpr, dpr, &s, (1920. / dpr, 1080. / dpr));
                assert!((p.sx / p.sy - 8. / 9.).abs() < 0.00001);
                assert_eq!(p.signal_size(dpr), (w as u32, h as u32));
                assert_eq!(
                    p.panel_size(),
                    Some(((w * 15. / 16.) as u32, (h * 5. / 6.) as u32))
                );
            }
        }
    }

    #[test]
    fn old_4_3_panel_fills_a_16_9_signal_with_matching_inverse_scale() {
        let p = Projection::new(1280., 720., Mapping::Corrected, 4. / 3.);
        assert_eq!(p.paper, rect(0., 0., 960., 720.));
        assert_eq!(p.x(960.), 1280.);
        assert_eq!(p.y(720.), 720.);
        assert!((p.sx * 0.75 - p.sy).abs() < 0.00001);
        assert_eq!(
            p.bounds(rect(240., 180., 480., 360.)).origin,
            point(px(320.), px(180.))
        );
    }

    #[test]
    fn target_is_centered_without_cropping_even_on_portrait_displays() {
        for (w, h) in [
            (640., 360.),
            (800., 600.),
            (1872., 1404.),
            (1080., 1920.),
            (1200., 825.),
        ] {
            for mode in [Mapping::Fit, Mapping::Corrected, Mapping::Native] {
                for panel in [0.25, 0.75, 1., 4. / 3., 16. / 9., 4.] {
                    let p = Projection::new(w, h, mode, panel);
                    assert!(p.x(0.) >= -0.001 && p.y(0.) >= -0.001);
                    assert!(
                        p.x(p.paper.right()) <= w + 0.001 && p.y(p.paper.bottom()) <= h + 0.001
                    );
                    assert!((p.x(p.paper.cx()) - w / 2.).abs() < 0.001);
                    assert!((p.y(p.paper.cy()) - h / 2.).abs() < 0.001);
                    if mode != Mapping::Corrected {
                        assert!((p.sx - p.sy).abs() < 0.001);
                    }
                }
            }
        }
    }

    #[test]
    fn full_hd_to_1800_by_900_preserves_panel_pixels_independently_of_windows_dpi() {
        for dpr in [1., 1.25, 1.5, 2.] {
            let p = Projection::new(1920. / dpr, 1080. / dpr, Mapping::Corrected, 2.)
                .with_panel(1800, 900, dpr);
            assert_eq!(p.signal_size(dpr), (1920, 1080));
            assert!((p.sx / p.sy - 8. / 9.).abs() < 0.0001);
            assert!((p.font_scale(dpr) * p.sy - 1.25).abs() < 0.0001);
            let square = p.pixels(rect(250., 128., 428., 428.), dpr);
            let x = f32::from(square.size.width) * dpr * (1800. / 1920.);
            let y = f32::from(square.size.height) * dpr * (900. / 1080.);
            assert!((x - y).abs() <= 1.);
            assert!((x - 535.).abs() <= 1.);
        }
    }

    #[test]
    fn centered_pixel_mode_leaves_sixty_and_ninety_pixels_of_padding() {
        let mut settings = Settings::default();
        settings.display.set_target(1800, 900);
        settings.display.mapping = Mapping::Pixel;
        for dpr in [1., 1.25, 1.5, 2.] {
            let p = Projection::display(1920. / dpr, 1080. / dpr, dpr, &settings);
            assert_eq!(p.signal_size(dpr), (1800, 900));
            assert_eq!((p.x(0.) * dpr).round(), 60.);
            assert_eq!((p.y(0.) * dpr).round(), 90.);
            let preview = Projection::display(800. / dpr, 600. / dpr, dpr, &settings);
            assert_eq!(preview.signal_size(dpr), (800, 400));
        }
    }

    #[test]
    fn physical_rules_never_disappear_and_adjacent_edges_share_pixels() {
        let p = Projection::new(713., 436., Mapping::Fit, 16. / 9.);
        for dpr in [1., 1.25, 1.5, 2.] {
            let a = p.pixels(rect(0., 0., 244.4, 0.2), dpr);
            let b = p.pixels(rect(244.4, 0., 10., 30.), dpr);
            assert!((f32::from(a.right() - b.left())).abs() < 0.01);
            assert!(f32::from(a.size.height) * dpr >= 1.);
        }
    }
}
