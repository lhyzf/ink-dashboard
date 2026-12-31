//! Optional desktop smoke test. All input is dispatched inside one hidden GPUI window.
mod refresh;

use super::{Action, Dashboard, Nav, Panel, Transition, actions::Change, edit::Field};
use crate::config::{Antialias, Kind, Mapping, Refresh, Screen};
use gpui::{
    AnyWindowHandle, App, AsyncApp, Keystroke, MouseButton, MouseDownEvent, MouseUpEvent,
    PlatformInput, Window, WindowHandle,
};
use image::{
    RgbaImage,
    imageops::{FilterType, resize},
};
use std::path::Path;

struct Check<'a> {
    handle: WindowHandle<Dashboard>,
    cx: &'a mut AsyncApp,
    dir: &'a Path,
}

impl Check<'_> {
    fn frame<R>(&mut self, f: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        let handle: AnyWindowHandle = self.handle.into();
        handle
            .update(self.cx, |_, win, cx| {
                win.draw(cx).clear(cx);
                let result = f(win, cx);
                win.draw(cx).clear(cx);
                result
            })
            .unwrap()
    }

    fn capture(&mut self, name: &str) -> RgbaImage {
        let image = self
            .frame(|win, _| win.render_to_image())
            .expect("render GPUI frame");
        image
            .save(self.dir.join(format!("{name}.png")))
            .expect("save frame");
        image
    }

    fn key(&mut self, key: &'static str) {
        self.frame(|win, cx| win.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx));
    }

    fn click(&mut self, is_target: impl Fn(&Action) -> bool) {
        let position = self
            .handle
            .update(self.cx, |view, window, cx| {
                let map = view.projection(window, cx);
                let sheet = view.model.page(map, map.signal_size(window.scale_factor()));
                let (rect, _) = sheet
                    .controls
                    .into_iter()
                    .find(|(_, a)| is_target(a))
                    .expect("missing control");
                map.bounds(rect).center()
            })
            .unwrap();
        let button = MouseButton::Left;
        self.frame(|win, cx| {
            win.simulate_mouse_move(position, cx);
            win.dispatch_event(
                PlatformInput::MouseDown(MouseDownEvent {
                    button,
                    position,
                    modifiers: Default::default(),
                    click_count: 1,
                    first_mouse: false,
                }),
                cx,
            );
        });
        self.frame(|win, cx| {
            win.dispatch_event(
                PlatformInput::MouseUp(MouseUpEvent {
                    button,
                    position,
                    modifiers: Default::default(),
                    click_count: 1,
                }),
                cx,
            );
        });
    }

    fn inspect(&self, check: impl FnOnce(&Dashboard)) {
        self.handle
            .read_with(self.cx, |view, _| check(view))
            .unwrap();
    }

    fn panel(&mut self, panel: Panel, name: &str) {
        self.click(|a| matches!(a,Action::Panel(p) if *p==panel));
        self.inspect(|v| assert!(v.model.panel == Some(panel), "failed to open {name}"));
        self.capture(name);
    }

    fn preview(&mut self, name: &str) -> RgbaImage {
        let image = self.capture(name);
        assert_eq!(image.dimensions(), (1920, 1080));
        let gray = image
            .pixels()
            .filter(|p| !matches!(p.0, [0, 0, 0, 255] | [255, 255, 255, 255]))
            .count();
        assert!(
            image
                .pixels()
                .all(|p| p[0] == p[1] && p[1] == p[2] && p[3] == 255),
            "{name} contains color fringes"
        );
        let mut mono = false;
        self.handle
            .read_with(self.cx, |v, _| {
                mono = v.model.settings.display.antialias == Antialias::Mono
            })
            .unwrap();
        if mono {
            assert_eq!(gray, 0, "unexpected grayscale pixels");
        } else {
            assert!(gray > 1000, "{name} is missing antialiasing");
        }
        let preview = resize(&image, 1800, 900, FilterType::Triangle);
        preview
            .save(self.dir.join(format!("{name}-panel.png")))
            .unwrap();
        preview
    }
}

pub(crate) async fn run(handle: WindowHandle<Dashboard>, cx: &mut AsyncApp, dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    let mut ui = Check { handle, cx, dir };
    ui.capture("native");
    ui.panel(Panel::Display, "settings");
    ui.click(|a| matches!(a, Action::Edit(Field::Ratio)));
    for k in ["1", "8", "0", "0", "x", "9", "0", "0", "enter"] {
        ui.key(k);
    }
    ui.inspect(|v| assert_eq!(v.model.settings.display.mapping, Mapping::Corrected));
    ui.capture("settings-mapped");
    ui.click(|a| matches!(a, Action::Change(Change::Mapping(Mapping::Pixel))));
    ui.click(|a| matches!(a, Action::Panel(Panel::Calibration)));
    let centered = ui.capture("pixel");
    assert!(
        centered
            .enumerate_pixels()
            .all(
                |(x, y, p)| ((60..1860).contains(&x) && (90..990).contains(&y))
                    || p.0 == [255, 255, 255, 255]
            )
    );
    assert_eq!(centered.get_pixel(66, 96).0, [0, 0, 0, 255]);
    ui.check_covers();
    ui.key("escape");
    ui.click(|a| matches!(a, Action::Close));
    let native_board = ui.capture("pixel-dashboard");
    ui.key("space");
    let native_clock = ui.capture("pixel-clock");
    ui.key("space");
    ui.key("s");
    ui.click(|a| matches!(a, Action::Change(Change::Mapping(Mapping::Corrected))));
    ui.click(|a| matches!(a, Action::Panel(Panel::Calibration)));
    let cal = ui.preview("calibration");
    // Locate the four sides in the central portion of the simulated panel.
    let black = |x, y| cal.get_pixel(x, y).0[0] < 128;
    let x: Vec<_> = (500..1300)
        .filter(|x| (200..650).filter(|y| black(*x, *y)).count() > 425)
        .collect();
    let y: Vec<_> = (100..760)
        .filter(|y| (680..1120).filter(|x| black(*x, *y)).count() > 410)
        .collect();
    let width = x.last().unwrap() - x[0] + 1;
    let height = y.last().unwrap() - y[0] + 1;
    println!("Panel calibration square {width} x {height} px");
    assert!(width.abs_diff(height) <= 2 && width.abs_diff(535) <= 2);
    ui.key("escape");
    ui.click(|a| matches!(a, Action::Close));
    compare_panel("dashboard", &native_board, &ui.preview("dashboard"));
    ui.key("space");
    ui.inspect(|v| assert_eq!(v.model.screen, Screen::Clock));
    compare_panel("clock", &native_clock, &ui.preview("clock"));
    ui.click(|a| matches!(a, Action::Screen(Screen::Dashboard)));
    ui.check_calibration_and_motion().await;
    ui.click(|a| matches!(a, Action::EditSlot(0)));
    ui.capture("layout");
    ui.click(|a| matches!(a, Action::Panel(Panel::Target(1))));
    ui.capture("disk");
    ui.click(|a| matches!(a,Action::Change(Change::Target(1,key)) if key.starts_with("Archive@")));
    ui.inspect(|v| {
        assert!(
            v.model.settings.layout().slots[0].modules[1]
                .target
                .starts_with("Archive@")
        )
    });
    ui.click(|a| matches!(a, Action::Change(Change::Template(false))));
    ui.click(|a| matches!(a, Action::EditSlot(3)));
    ui.click(|a| matches!(a, Action::Panel(Panel::Metric(Some(0)))));
    ui.capture("metrics");
    ui.click(|a| matches!(a, Action::Change(Change::Kind(Some(0), Kind::Memory))));
    ui.click(|a| matches!(a, Action::Close));
    ui.capture("memory-chart");
    ui.click(|a| matches!(a, Action::EditSlot(3)));
    ui.click(|a| matches!(a, Action::Change(Change::Chart(false))));
    ui.click(|a| matches!(a, Action::Close));
    ui.capture("memory-text");
    ui.panel(Panel::Sources, "sources");
    ui.click(|a| matches!(a,Action::Source(id,_) if id=="192.0.2.12"));
    ui.inspect(|v| {
        assert_eq!(
            v.model.settings.layout().slots[3].modules[0].kind,
            Kind::Network
        )
    });
    ui.key("s");
    ui.panel(Panel::Schedule, "schedule-empty");
    ui.click(|a| matches!(a, Action::Change(Change::AddSchedule)));
    ui.click(|a| matches!(a, Action::Edit(Field::Start(0))));
    ui.capture("time-input");
    for key in ["0", "9", "0", "5", "enter"] {
        ui.key(key);
    }
    ui.inspect(|v| {
        assert_eq!(
            String::from(v.model.settings.schedule[0].period.start),
            "09:05"
        )
    });
    ui.capture("schedule");
    ui.panel(Panel::Refresh, "refresh");
    ui.click(|a| {
        matches!(
            a,
            Action::Change(Change::Refresh(crate::config::Refresh::Stripe))
        )
    });
    ui.capture("stripe");
    ui.click(|a| matches!(a, Action::Change(Change::Refresh(Refresh::None))));
    ui.panel(Panel::Account, "peak");
    ui.panel(Panel::Display, "display");
    ui.click(|a| matches!(a, Action::Edit(Field::Ratio)));
    ui.capture("ratio-input");
    for key in ["4", "x", "3", "enter"] {
        ui.key(key);
    }
    ui.inspect(|v| {
        assert_eq!(
            (
                v.model.settings.display.display_ratio_w,
                v.model.settings.display.display_ratio_h
            ),
            (4, 3)
        )
    });
    ui.key("escape");
    ui.capture("four-three");
    ui.check_export();
    println!("GPUI input, rendering and mapping checks passed");
}

impl Check<'_> {
    fn check_export(&mut self) {
        let temp = tempfile::tempdir().unwrap();
        let mut launch = crate::cli::Options::parse_from(
            [
                "--device=Desk",
                "--setup",
                "--ratio=1800x900",
                "--clear=full",
                "--no-receiver",
            ]
            .map(str::to_owned),
        )
        .unwrap();
        launch.directory = Some(temp.path().to_owned());
        let fresh = super::Model::new(&launch);
        assert!(fresh.guide.is_some() && fresh.pending_services.is_some());
        self.handle
            .update(self.cx, |view, _, cx| {
                view.model = fresh;
                cx.notify();
            })
            .unwrap();
        self.preview("device-ratio");
        self.click(|a| matches!(a, Action::Guide(Nav::Step(1))));
        self.preview("device-type");
        self.click(|a| matches!(a, Action::Change(Change::Weight(350))));
        self.click(|a| matches!(a, Action::Guide(Nav::Step(2))));
        let frames = self.preview("device-frames");
        verify_strokes(&frames);
        self.click(|a| matches!(a, Action::Guide(Nav::Step(3))));
        self.preview("device-clear");
        self.click(|a| matches!(a, Action::Change(Change::Refresh(Refresh::None))));
        self.check_disabled("device-off");
        self.click(|a| matches!(a, Action::Change(Change::Refresh(Refresh::Stripe))));
        self.click(|a| matches!(a, Action::Change(Change::ClearOnSwitch(false))));
        self.preview("device-stripe");
        self.click(|a| matches!(a, Action::Clear));
        self.assert_stripe_mode();
        self.key("escape");
        self.click(|a| matches!(a, Action::Guide(Nav::Step(4))));
        self.preview("device-preview");
        self.click(|a| matches!(a, Action::Clear));
        self.check_moving_stripes("preview-stripe");
        assert_eq!(temp.path().read_dir().unwrap().count(), 0);
        // Test a real save inside an isolated temporary directory, but never
        // start a sampler or server, even when exercising non-demo controls.
        self.handle
            .update(self.cx, |view, _, _| view.model.pending_services = None)
            .unwrap();
        self.click(|a| matches!(a, Action::Guide(Nav::Finish(true))));
        self.inspect(|v| {
            assert!(v.model.panel == Some(Panel::Exported));
            let script = std::fs::read_to_string(v.model.exported.as_ref().unwrap()).unwrap();
            assert!(
                script.contains("--device=Desk")
                    && script.contains("--calibrated")
                    && script.contains("--ratio=1800x900 --mapping=corrected")
                    && script.contains("--weight=350")
                    && script.contains("--no-receiver")
                    && script.contains("--clear=stripe --clear-on-switch=off")
            );
        });
        let next = super::Model::new(&launch);
        assert!(next.guide.is_some() && next.pending_services.is_some());
        assert_eq!(next.settings.display.font_weight, 350);
        assert!(next.settings.display.calibrated);
        assert_eq!(next.settings.display.anim_type, Refresh::Stripe);
        assert!(!next.settings.display.clear_on_switch);
        println!("Isolated first-run guide, launcher export and reload passed");
    }

    fn check_covers(&mut self) {
        self.check_disabled("clear-off");
        self.key("s");
        self.panel(Panel::Refresh, "off-settings");
        self.click(|a| matches!(a, Action::Change(Change::Refresh(Refresh::Stripe))));
        self.click(|a| matches!(a, Action::Clear));
        self.check_moving_stripes("settings-stripe");
        self.click(|a| matches!(a, Action::Change(Change::ClearOnSwitch(false))));
        self.click(|a| matches!(a, Action::Close));
        self.inspect(|v| assert!(v.model.transition.is_none()));
        self.click(|a| matches!(a, Action::Clear));
        self.assert_stripe_mode();
        self.key("escape");
        self.key("f");
        self.check_moving_stripes("dashboard-stripe");
        self.key("s");
        self.panel(Panel::Refresh, "stripe-settings");
        self.click(|a| matches!(a, Action::Change(Change::Refresh(Refresh::Flicker))));
        self.click(|a| matches!(a, Action::Change(Change::ClearOnSwitch(true))));
        self.click(|a| matches!(a, Action::Clear));
        self.inspect(|v| assert!(matches!(v.model.transition, Some(Transition::Full { .. }))));
        self.key("escape");
        self.key("c");
        self.key("f");
        self.handle
            .update(self.cx, |v, _, _| {
                let Some(Transition::Full { hold, .. }) = &mut v.model.transition else {
                    panic!("missing solid")
                };
                *hold = std::time::Duration::from_secs(30);
            })
            .unwrap();
        let black = self.capture("clear-black");
        assert!(black.pixels().all(|p| p.0 == [0, 0, 0, 255]));
        self.handle
            .update(self.cx, |v, _, cx| {
                if let Some(Transition::Full { since, .. }) = &mut v.model.transition {
                    *since = Some(std::time::Instant::now() - std::time::Duration::from_secs(31));
                }
                cx.notify();
            })
            .unwrap();
        let white = self.capture("clear-white");
        assert!(white.pixels().all(|p| p.0 == [255, 255, 255, 255]));
        self.key("escape");
        self.inspect(|v| assert!(v.model.transition.is_none()));
        self.key("s");
        self.panel(Panel::Refresh, "full-settings");
        self.click(|a| matches!(a, Action::Change(Change::Refresh(Refresh::None))));
        self.key("c");
    }

    async fn check_calibration_and_motion(&mut self) {
        self.key("g");
        self.preview("guide-ratio");
        self.click(|a| matches!(a, Action::Guide(Nav::Next)));
        self.preview("guide-type");
        self.click(|a| matches!(a, Action::Change(Change::Text(Antialias::Contrast))));
        self.click(|a| matches!(a, Action::Change(Change::Weight(300))));
        self.key("escape");
        self.inspect(|v| {
            assert_eq!(v.model.settings.display.font_weight, 400);
            assert_eq!(v.model.settings.display.antialias, Antialias::Gray);
        });
        self.key("g");
        self.key("right");
        self.key("enter");
        self.preview("guide-frames");
        self.click(|a| matches!(a, Action::Change(Change::Stroke(1))));
        self.click(|a| matches!(a, Action::Change(Change::Stroke(2))));
        self.click(|a| matches!(a, Action::Guide(Nav::Next)));
        self.click(|a| matches!(a, Action::Change(Change::Seconds(true))));
        self.click(|a| matches!(a, Action::Change(Change::SmoothCharts(true))));
        self.click(|a| matches!(a, Action::Change(Change::Refresh(Refresh::Flicker))));
        self.preview("guide-clear");
        self.click(|a| matches!(a, Action::Guide(Nav::Next)));
        self.preview("guide-preview");
        self.click(|a| matches!(a, Action::Guide(Nav::ToggleClock)));
        self.preview("guide-clock");
        self.click(|a| matches!(a, Action::Guide(Nav::Finish(false))));
        self.inspect(|v| assert!(v.model.guide.is_none() && v.model.settings.display.calibrated));
        self.key("escape");
        self.key("s");
        self.panel(Panel::Refresh, "clear-settings");
        self.click(|a| matches!(a, Action::Change(Change::Refresh(Refresh::None))));
        self.panel(Panel::Display, "saved-display");
        self.click(|a| matches!(a, Action::Change(Change::Interval(1))));
        self.inspect(|v| assert!(v.model.settings.display.smooth_charts));
        self.preview("seconds-settings");
        self.click(|a| matches!(a, Action::Change(Change::Mapping(Mapping::Pixel))));
        self.key("escape");
        let board = self.capture("seconds-dashboard-pixel");
        self.key("space");
        let clock = self.capture("seconds-clock-pixel");
        self.key("s");
        self.click(|a| matches!(a, Action::Change(Change::Mapping(Mapping::Corrected))));
        self.click(|a| matches!(a, Action::Close));
        compare_panel("clock with seconds", &clock, &self.preview("seconds-clock"));
        self.key("space");
        compare_panel(
            "dashboard with seconds",
            &board,
            &self.preview("seconds-dashboard"),
        );
        self.key("s");
        self.click(|a| matches!(a, Action::Change(Change::Text(Antialias::Mono))));
        self.key("escape");
        self.preview("mono");
        self.key("s");
        self.click(|a| matches!(a, Action::Change(Change::Text(Antialias::Gray))));
        self.key("escape");
        self.measure_chart_frames();
        // Let the actual platform frame loop drive a background window, without
        // screenshots or synthetic draws. Some systems suspend all hidden windows.
        self.handle
            .update(self.cx, |view, _, cx| {
                view.model.open(Panel::Motion);
                cx.notify();
            })
            .unwrap();
        self.cx
            .background_executor()
            .timer(std::time::Duration::from_millis(2400))
            .await;
        self.handle
            .update(self.cx, |view, _, _| {
                view.model.motion_test.stop();
                view.model.motion_test.report();
            })
            .unwrap();
        self.key("r");
        self.inspect(|v| assert!(v.model.panel == Some(Panel::Motion)));
        let start = self.capture("motion-start");
        self.click(|a| matches!(a, Action::StopMotion));
        let stopped = self.preview("motion-stopped");
        assert_ne!(resize(&start, 1800, 900, FilterType::Triangle), stopped);
        self.click(|a| matches!(a, Action::Panel(Panel::Motion)));
        self.key("escape");
        self.inspect(|v| assert!(v.model.panel == Some(Panel::Calibration)));
        self.click(|a| matches!(a, Action::Panel(Panel::Motion)));
        self.key("s");
        self.click(|a| matches!(a, Action::Change(Change::SmoothCharts(false))));
        self.inspect(|v| assert!(!v.model.settings.display.smooth_charts));
        self.click(|a| matches!(a, Action::Change(Change::Seconds(false))));
        self.click(|a| matches!(a, Action::Close));
    }

    // Time only GPUI scene preparation. Present, capture, PNG encoding and the
    // device's wireless transport are deliberately outside the measurement.
    fn measure_chart_frames(&mut self) {
        use std::{
            sync::Arc,
            time::{Duration, Instant},
        };
        let previous = crate::demo::history();
        let mut next = previous.clone();
        let mut sample = previous.latest().unwrap().clone();
        sample.cpu_usage.fill(80.);
        sample.gpu_usage = 54.;
        next.update(Instant::now(), Arc::new(sample));
        let handle: AnyWindowHandle = self.handle.into();
        let mut times = Vec::with_capacity(102);
        for i in 0..119 {
            self.handle
                .update(self.cx, |view, _, _| {
                    let started = Instant::now() - Duration::from_millis((i % 17) * 16);
                    view.model.history = next.clone();
                    view.model.slide = super::ChartSlide::new(&previous, &next, started);
                })
                .unwrap();
            let elapsed = handle
                .update(self.cx, |_, window, cx| {
                    window.simulate_next_frame(cx);
                    window.refresh();
                    let start = Instant::now();
                    window.draw(cx).clear(cx);
                    start.elapsed()
                })
                .unwrap();
            if i >= 17 {
                times.push(elapsed);
            }
        }
        times.sort_unstable();
        let ms = |p: usize| times[times.len() * p / 100].as_secs_f64() * 1000.;
        println!(
            "Chart scene CPU ({} frames, no present): median {:.2} ms, p95 {:.2} ms",
            times.len(),
            ms(50),
            ms(95)
        );
        self.handle
            .update(self.cx, |view, _, _| {
                view.model.history = previous;
                view.model.slide = None;
            })
            .unwrap();
    }
}

// Compare the scaled signal to a 1:1 GPUI rendering on the same display and font stack.
// Integrate coverage across each edge of the first row of calibration
// buttons, away from text and corners. Fractional antialiasing counts.
fn verify_strokes(frames: &RgbaImage) {
    let measure = |x, y, vertical| {
        (-7i32..7)
            .map(|t| {
                let (x, y) = if vertical { (x + t, y) } else { (x, y + t) };
                f32::from(255 - frames.get_pixel(x as u32, y as u32)[0]) / 255.
            })
            .sum::<f32>()
    };
    for i in 0..4 {
        let x = 145 + (386.25 * i as f32).round() as i32;
        let y = 455;
        let widths = [
            measure(x, y + 36, true),
            measure(x + 351, y + 36, true),
            measure(x + 28, y, false),
            measure(x + 28, y + 75, false),
        ];
        println!("Panel edges, requested {} px, measured {widths:.2?}", i + 1);
        assert!(widths.iter().all(|w| (*w - (i + 1) as f32).abs() < 0.1));
    }
}

fn compare_panel(name: &str, centered: &RgbaImage, preview: &RgbaImage) {
    let mut different = 0u32;
    let mut error = 0u64;
    for (x, y, pixel) in preview.enumerate_pixels() {
        let expected = centered.get_pixel(x + 60, y + 90).0[0];
        let actual = pixel.0[0];
        error += expected.abs_diff(actual) as u64;
        if (expected < 128) != (actual < 128) {
            different += 1;
        }
    }
    let pixels = preview.width() * preview.height();
    println!(
        "{name}: {different} / {pixels} binary pixels differ from 1:1, mean gray error {:.3}/255",
        error as f64 / pixels as f64
    );
    // Allow for the triangle filter at high contrast edges, but catch regressions
    // in stem positions or stroke width affecting over 0.25% of the demo panel.
    assert!(different <= pixels / 400, "{name}: panel mapping drift");
}
