mod controls;
use super::{Model, paint::Sheet};
use crate::config::{Refresh, Screen};
use gpui::{Bounds, Window, fill, point, px, rgb, size};
use std::time::{Duration, Instant};

/// Only an explicit manual clear may temporarily occupy a whole monitor.
/// Automatic clears do not change the window's placement.
#[derive(Default)]
pub(super) enum ClearWindow {
    #[default]
    Unchanged,
    Entering(Instant),
    Restore,
}

impl ClearWindow {
    pub fn waiting(&mut self, now: Instant, fullscreen: bool) -> bool {
        match self {
            Self::Entering(_) if fullscreen => *self = Self::Restore,
            Self::Entering(t) if now.saturating_duration_since(*t) < Duration::from_secs(2) => {
                return true;
            }
            Self::Entering(_) => *self = Self::Unchanged,
            Self::Restore if !fullscreen => *self = Self::Unchanged,
            _ => {}
        }
        false
    }

    pub fn restore(&mut self) -> bool {
        matches!(std::mem::take(self), Self::Restore)
    }
}

#[derive(Clone, Copy)]
pub(super) enum Transition {
    Stripe {
        started: Option<Instant>,
        from: Option<Screen>,
    },
    Full {
        phase: u32,
        phases: u32,
        since: Option<Instant>,
        hold: Duration,
    },
}

impl Model {
    pub(super) fn switch(&mut self, screen: Screen) {
        if screen != self.screen {
            if self.panel.is_none() && self.guide.is_none() {
                self.refresh_on_switch(Some(self.screen));
            }
            self.screen = screen;
        }
    }

    pub(super) fn refresh_on_switch(&mut self, from: Option<Screen>) {
        if self.settings.display.clear_on_switch {
            self.start_refresh(from);
        }
    }

    /// All triggers, including manual tests in the guide, use this one selector.
    pub(super) fn start_refresh(&mut self, from: Option<Screen>) -> bool {
        if self.transition.is_some() {
            return false;
        }
        let d = &self.settings.display;
        self.transition = Some(match d.anim_type {
            Refresh::None => return false,
            Refresh::Stripe => Transition::Stripe {
                started: None,
                from,
            },
            Refresh::Flicker => {
                let full = &d.anim_config.flicker;
                Transition::Full {
                    phase: 0,
                    phases: full.cycles.clamp(1, 3) * 2,
                    since: None,
                    hold: Duration::from_micros(u64::from(full.duration.clamp(300, 10000)) * 500),
                }
            }
        });
        self.slide = None;
        true
    }

    pub(super) fn maybe_clear(&mut self, now: Instant) -> bool {
        let minutes = self.settings.display.clear_minutes;
        minutes != 0
            && self.panel.is_none()
            && self.guide.is_none()
            && now.saturating_duration_since(self.last_clear)
                >= Duration::from_secs(u64::from(minutes) * 60)
            && self.start_refresh(None)
    }

    /// Begin timing each solid after it has reached a render pass. A slow or
    /// inactive window must never skip white by catching up multiple phases.
    pub(super) fn cover(&mut self, now: Instant) -> Option<u32> {
        let Some(Transition::Full {
            phase,
            phases,
            since,
            hold,
        }) = &mut self.transition
        else {
            return None;
        };
        if now.saturating_duration_since(*since.get_or_insert(now)) >= *hold {
            *phase += 1;
            *since = Some(now);
            if *phase >= *phases {
                self.transition = None;
                self.last_clear = now;
                return None;
            }
        }
        Some(if phase.is_multiple_of(2) { 0 } else { 0xffffff })
    }

    pub(super) fn stripe_frame(
        &mut self,
        page: &mut Sheet,
        now: Instant,
        window_width: f32,
    ) -> Option<StripeFrame> {
        let Some(Transition::Stripe { started, from }) = &mut self.transition else {
            return None;
        };
        let config = &self.settings.display.anim_config.stripe;
        let progress = now
            .saturating_duration_since(*started.get_or_insert(now))
            .as_secs_f32()
            * 1000.
            / config.duration.max(1) as f32;
        if progress >= 1. {
            self.transition = None;
            self.last_clear = now;
            return None;
        }
        let width = window_width * config.bar_width as f32 / 1280.;
        let head = (window_width + width) * progress;
        let area = page.map.paper;
        let cut = ((head - page.map.x(0.)) / page.map.sx).clamp(0., area.w);
        if let Some(from) = *from
            && cut < area.w
        {
            let mut previous = Sheet::new(page.map, &self.settings.display);
            previous.white(area);
            match from {
                Screen::Clock => self.clock(&mut previous),
                Screen::Dashboard => self.board(&mut previous),
            }
            page.clip_sheet(previous, area.col(cut, area.w - cut));
        }
        Some(StripeFrame {
            head,
            width,
            bands: config.stripe_repeats * 2,
        })
    }
}

/// Draw after the content mask is popped, so the moving stripes include any
/// letterbox margins. Neither a solid frame nor a fullscreen toggle is needed.
pub(super) struct StripeFrame {
    head: f32,
    width: f32,
    bands: u32,
}

impl StripeFrame {
    pub fn draw(self, window: &mut Window) {
        let viewport = window.viewport_size();
        let dpr = window.scale_factor();
        let edge = |i: u32| {
            let x = self.head - self.width + self.width * i as f32 / self.bands as f32;
            px((x.clamp(0., f32::from(viewport.width)) * dpr).round() / dpr)
        };
        for i in 0..self.bands {
            let (left, right) = (edge(i), edge(i + 1));
            if left < right {
                let bounds = Bounds::new(point(left, px(0.)), size(right - left, viewport.height));
                window.paint_quad(fill(bounds, rgb(if i % 2 == 0 { 0xffffff } else { 0 })));
            }
        }
    }
}
