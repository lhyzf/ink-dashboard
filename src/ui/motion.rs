//! The hardware refreshes the panel. GPUI needs frames only while geometry moves.
use super::{
    Action, Model, Panel,
    geometry::rect,
    paint::{Align::*, Face::*, Sheet},
};
use crate::{config::Screen, metrics::History};
use std::time::{Duration, Instant};

const SLIDE: Duration = Duration::from_millis(280);
const TEST: Duration = Duration::from_secs(8);

pub(super) struct ChartSlide {
    pub(super) history: History,
    pub(super) offset: f32,
    steps: f32,
    start: Instant,
}

impl ChartSlide {
    pub(super) fn new(previous: &History, current: &History, start: Instant) -> Option<Self> {
        let (history, steps) = current.scrolling_from(previous)?;
        Some(Self {
            history,
            steps: steps as f32,
            offset: steps as f32,
            start,
        })
    }

    fn advance(&mut self, now: Instant) -> bool {
        let t = now.saturating_duration_since(self.start).as_secs_f32() / SLIDE.as_secs_f32();
        if t >= 1. {
            self.offset = 0.;
            return false;
        }
        self.offset = self.steps * (1. - t * t * (3. - 2. * t));
        true
    }
}

impl Model {
    pub(super) fn can_scroll(&self) -> bool {
        self.settings.display.smooth_charts
            && self.screen == Screen::Dashboard
            && self.guide.is_none()
            && self.panel.is_none()
            && self.transition.is_none()
            && self.age <= 5
            && self.settings.layout().slots.iter().any(|slot| slot.chart())
    }

    pub(super) fn animate(&mut self, now: Instant, interval: Option<Duration>) -> bool {
        if self.guide.is_some() || self.transition.is_some() {
            return false;
        }
        if self.can_scroll()
            && let Some(slide) = &mut self.slide
            && slide.advance(now)
        {
            return true;
        }
        self.slide = None;
        self.panel == Some(Panel::Motion) && self.motion_test.update(now, interval)
    }
}

#[derive(Default)]
pub(super) struct MotionTest {
    running: bool,
    first: Option<Instant>,
    elapsed: Duration,
    drawn: u32,
    reported_at: Duration,
    fps: Option<f64>,
    hz: Option<f64>,
}

impl MotionTest {
    pub(super) fn start(&mut self) {
        *self = Self {
            running: true,
            ..Default::default()
        };
    }

    pub(super) fn stop(&mut self) {
        self.running = false;
        if !self.elapsed.is_zero() {
            self.fps = Some(self.drawn as f64 / self.elapsed.as_secs_f64());
        }
    }

    #[cfg(feature = "snapshot")]
    pub(super) fn report(&self) {
        if self.elapsed.as_secs_f64() >= 1.
            && let Some(fps) = self.fps
        {
            println!(
                "Hidden window: {} GPUI frame intervals in {:.3} s, {:.1} FPS, system Hz {:?}",
                self.drawn,
                self.elapsed.as_secs_f64(),
                fps,
                self.hz.map(f64::round)
            );
        } else {
            println!("No sustained platform frame callbacks while hidden");
        }
    }

    fn update(&mut self, now: Instant, interval: Option<Duration>) -> bool {
        if !self.running {
            return false;
        }
        self.hz = interval
            .filter(|d| !d.is_zero())
            .map(|d| 1. / d.as_secs_f64());
        let Some(first) = self.first else {
            self.first = Some(now);
            return true;
        };
        self.elapsed = now.saturating_duration_since(first);
        self.drawn += 1;
        if self.elapsed >= TEST {
            self.stop();
            return false;
        }
        if self.elapsed.saturating_sub(self.reported_at) >= Duration::from_millis(500) {
            self.reported_at = self.elapsed;
            self.fps = Some(self.drawn as f64 / self.elapsed.as_secs_f64());
        }
        true
    }

    pub(super) fn draw(&self, page: &mut Sheet, signal: (u32, u32)) {
        let paper = page.map.paper;
        page.frame(paper.inset(3., 3.), 5.);
        let w = (paper.w - 88.).min(1312.);
        let area = rect(paper.cx() - w * 0.5, paper.cy() - 310., w, 620.);
        let title = area.row(0., 64.);
        page.label(title.col(0., w * 0.46), "动态测试", 42., Bold, Left);
        page.label(
            title.col(w * 0.46, w * 0.54),
            format!("{} × {} px", signal.0, signal.1),
            28.,
            Medium,
            Right,
        );
        page.ink(area.row(77., 3.));
        let digits = |v: Option<f64>| v.map_or_else(|| "—".into(), |v| format!("{v:.1}"));
        let time = self.elapsed.min(TEST).as_secs_f32();
        for (i, (label, value)) in [
            ("系统报告  Hz", digits(self.hz)),
            ("GPUI 绘制  FPS", digits(self.fps)),
            (
                if self.running {
                    "剩余时间  s"
                } else {
                    "测试时长  s"
                },
                if self.running {
                    format!("{}", 8 - time.floor() as u32)
                } else {
                    format!("{time:.1}")
                },
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let cell = area.split(i, 3, 18.);
            page.label(cell.row(100., 44.), label, 25., Medium, Center);
            page.label(cell.row(145., 80.), value, 64., Digits, Center);
        }
        let track = area.row(252., 137.);
        page.frame(track, 3.);
        for tick in 1..20 {
            let x = track.x + track.w * tick as f32 / 20.;
            let h = if tick % 5 == 0 { 22. } else { 11. };
            page.ink(rect(x - 1., track.y, 2., h));
            page.ink(rect(x - 1., track.bottom() - h, 2., h));
        }
        // Travel left to right and back twice in 8s. Position is time-based
        // so a missed frame does not change the test speed.
        let phase = 1. - (time.rem_euclid(4.) * 0.5 - 1.).abs();
        let travel = track.inset(12., 28.);
        let mark = travel.col((travel.w - 108.) * phase, 108.);
        for (x, width) in [
            (0., 2.),
            (10., 4.),
            (22., 8.),
            (40., 28.),
            (78., 8.),
            (94., 4.),
            (106., 2.),
        ] {
            page.ink(mark.col(x, width));
        }
        page.label(
            area.row(418., 44.),
            if self.running {
                "观察移动条是否连贯，细线后方是否有残影"
            } else {
                "测试已停止"
            },
            26.,
            Bold,
            Center,
        );
        page.label(
            area.row(471., 40.),
            "程序绘制速度仅供参考，无法测量投屏端的实际刷新率",
            22.,
            Medium,
            Center,
        );
        let buttons = rect(area.cx() - 267., area.y + 555., 534., 59.);
        page.button(buttons.split(0, 2, 18.), "返回校准图", false, Action::Back);
        let (text, action) = if self.running {
            ("停止测试", Action::StopMotion)
        } else {
            ("重新测试", Action::Panel(Panel::Motion))
        };
        page.button(buttons.split(1, 2, 18.), text, true, action);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;
    use std::sync::Arc;

    #[test]
    fn test_counts_render_intervals_without_confusing_them_with_display_hz() {
        let mut test = MotionTest::default();
        test.start();
        let start = Instant::now();
        for n in 0..=240 {
            let running = test.update(
                start + Duration::from_secs_f64(n as f64 / 30.),
                Some(Duration::from_secs_f64(1. / 60.)),
            );
            assert_eq!(running, n < 240);
        }
        assert!((test.hz.unwrap() - 60.).abs() < 0.01);
        assert!((test.fps.unwrap() - 30.).abs() < 0.01);
        assert!(!test.update(start + Duration::from_secs(10), None));
        test.start();
        assert!(test.fps.is_none());
        assert!(test.update(start, None));
        assert!(test.hz.is_none());
        test.stop();
        assert!(!test.running);
    }

    #[test]
    fn chart_motion_needs_new_contiguous_samples_and_ends_without_more_frames() {
        let previous = demo::history();
        let mut current = previous.clone();
        let start = Instant::now();
        assert!(ChartSlide::new(&previous, &current, start).is_none());
        assert!(ChartSlide::new(&History::default(), &current, start).is_none());
        for i in 0..3 {
            current.update(start + Duration::from_secs(i), Arc::new(Default::default()));
        }
        let mut slide = ChartSlide::new(&previous, &current, start).unwrap();
        assert_eq!(slide.offset, 3.);
        assert!(slide.advance(slide.start + SLIDE / 2));
        assert_eq!(slide.offset, 1.5);
        assert!(!slide.advance(slide.start + SLIDE));
        assert_eq!(slide.offset, 0.);
        current.update(
            start + Duration::from_secs(20),
            Arc::new(Default::default()),
        );
        assert!(ChartSlide::new(&previous, &current, start).is_none());
    }
}
