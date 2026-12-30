mod actions;
mod dashboard;
mod edit;
mod geometry;
mod guide;
mod icons;
mod motion;
mod paint;
mod refresh;
mod settings;
mod slot;
#[cfg(test)]
mod tests;
#[cfg(feature = "snapshot")]
pub(crate) mod verify;

use crate::config::launcher::LaunchContext;
use crate::{
    balance::Balance,
    cli::Options,
    config::{DisplaySettings, Screen, Settings, SettingsFile},
    demo,
    metrics::History,
    sources::Sources,
};
use chrono::{Local, NaiveDateTime};
use geometry::Projection;
use gpui::{
    Context, FocusHandle, KeyDownEvent, PlatformTextSystem, Render, Window, canvas, div,
    prelude::*, rgb,
};
use paint::{GlyphCache, Sheet};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use actions::{Action, Panel};
use edit::Editor;
use guide::{Guide, Nav};
use motion::{ChartSlide, MotionTest};
use refresh::{ClearWindow, Transition};

struct Model {
    settings: Settings,
    file: Option<SettingsFile>,
    device: Option<String>,
    launch: LaunchContext,
    guide: Option<Guide>,
    pending_services: Option<(Option<u16>, bool)>,
    exported: Option<std::path::PathBuf>,
    last_clear: Instant,
    sources: Sources,
    receiver: String,
    history: History,
    collecting: History,
    now: NaiveDateTime,
    demo: bool,
    screen: Screen,
    age: u64,
    last_data: Instant,
    last_redraw: Instant,
    balance: Balance,
    panel: Option<Panel>,
    slot_pages: [usize; 4],
    selected_slot: usize,
    editor: Option<Editor>,
    list_page: usize,
    transition: Option<Transition>,
    slide: Option<ChartSlide>,
    motion_test: MotionTest,
    notice: Option<&'static str>,
}

impl Model {
    fn new(options: &Options) -> Self {
        let file = (!options.demo).then(|| SettingsFile::new(options.directory.clone()));
        let (mut settings, notice) = file.as_ref().map(SettingsFile::load).unwrap_or_default();
        // Seed arguments apply once. A calibrated launcher is a portable,
        // explicit snapshot and therefore takes precedence over a local profile.
        if options.device.is_some() {
            settings.display = DisplaySettings::default();
        }
        if let Some(device) = &options.device
            && !options.calibrated
            && let Some(saved) = settings.profiles.get(device)
        {
            settings.display = saved.clone();
        } else {
            options.apply(&mut settings.display);
        }
        let setup =
            options.setup || (!options.demo && !options.calibrate && !settings.display.calibrated);
        let now = if options.demo {
            demo::time()
        } else {
            Local::now().naive_local()
        };
        let screen = options.screen.unwrap_or_else(|| settings.screen_at(now));
        let mut model = Self {
            settings,
            file,
            device: options.device.clone(),
            launch: LaunchContext {
                fullscreen: options.fullscreen,
                secondary: options.secondary,
                no_receiver: options.port.is_none(),
                loopback: options.loopback,
            },
            guide: None,
            pending_services: (!options.demo).then_some((options.port, options.loopback)),
            exported: None,
            last_clear: Instant::now(),
            sources: Sources::default(),
            receiver: "演示模式，未连接接收器".into(),
            history: if options.demo {
                demo::history()
            } else {
                History::default()
            },
            demo: options.demo,
            now,
            screen,
            age: 0,
            last_data: Instant::now(),
            last_redraw: Instant::now(),
            balance: Balance::default(),
            panel: options.calibrate.then_some(Panel::Calibration),
            slot_pages: [0; 4],
            selected_slot: 0,
            notice,
            collecting: History::default(),
            editor: None,
            list_page: 0,
            transition: None,
            slide: None,
            motion_test: MotionTest::default(),
        };
        if setup {
            model.open_guide();
        } else {
            model.start_services();
        }
        model
    }

    fn start_services(&mut self) {
        if let Some((port, loopback)) = self.pending_services.take() {
            (self.sources, self.receiver) = Sources::start(port, loopback);
            self.balance.tick(&self.settings.deepseek_api_key);
            self.last_data = Instant::now();
            self.now = Local::now().naive_local();
        }
    }

    fn tick(&mut self) -> bool {
        if self.demo || self.guide.is_some() {
            return false;
        }
        let previous = self.now;
        self.now = Local::now().naive_local();
        let minute = previous.and_utc().timestamp().div_euclid(60)
            != self.now.and_utc().timestamp().div_euclid(60);
        if minute && self.settings.schedule_enabled && !self.settings.schedule.is_empty() {
            self.switch(self.settings.screen_at(self.now));
        }
        let clearing = self.maybe_clear(Instant::now());
        let old_age = self.age;
        if let Some(source) = self.sources.get(&self.settings.active_source_id) {
            self.last_data = source.seen;
            self.settings.active_source_name = source.name;
            self.collecting.update(source.seen, source.info);
        }
        self.age = self.last_data.elapsed().as_secs();
        let balance_changed = self.balance.tick(&self.settings.deepseek_api_key);
        let due = self.settings.display.refresh_seconds == 1
            || self.last_redraw.elapsed().as_secs_f32() + 0.04
                >= self.settings.display.refresh_seconds as f32;
        let status_changed = (old_age > 5) != (self.age > 5)
            || (old_age >= 10) != (self.age >= 10)
            || (self.history.latest().is_none() && self.collecting.latest().is_some());
        if due || status_changed {
            self.slide = if self.can_scroll() && !status_changed {
                ChartSlide::new(&self.history, &self.collecting, Instant::now())
            } else {
                None
            };
            self.history = self.collecting.clone();
            self.last_redraw = Instant::now();
        }
        match self.panel {
            Some(Panel::Sources) => true,
            Some(_) => false,
            None => {
                clearing
                    || minute
                    || self.settings.display.show_seconds
                    || balance_changed
                    || (self.screen == Screen::Dashboard && (due || status_changed))
            }
        }
    }

    fn save(&mut self) -> bool {
        self.persist(false)
    }

    fn persist(&mut self, display_only: bool) -> bool {
        if self.guide.is_some() {
            return false;
        }
        let Some(file) = &self.file else {
            return true;
        };
        if file
            .save_active(&self.settings, self.device.as_deref(), display_only)
            .is_err()
        {
            self.notice = Some("无法写入设置，请检查配置目录");
            false
        } else {
            true
        }
    }

    fn select_source(&mut self, id: String, name: String) {
        self.slide = None;
        self.settings.active_source_id = id;
        self.settings.active_source_name = name;
        self.history = if self.demo {
            demo::history()
        } else {
            History::default()
        };
        self.collecting = History::default();
        self.last_data = Instant::now();
        self.slot_pages = [0; 4];
        self.age = 0;
        self.tick();
        self.save();
        self.panel = None;
    }

    fn page(&self, map: Projection, signal: (u32, u32)) -> Sheet {
        let mut sheet = Sheet::new(map, &self.settings.display);
        match self.panel {
            _ if self.editor.is_some() => self.editor_page(&mut sheet),
            _ if self.guide.is_some() => self.guide_page(&mut sheet, signal),
            Some(Panel::Exported) => self.export_page(&mut sheet),
            Some(Panel::Calibration) => self.calibration(&mut sheet, signal),
            Some(Panel::Motion) => self.motion_test.draw(&mut sheet, signal),
            Some(panel) => self.settings_page(&mut sheet, panel, signal),
            None => match self.screen {
                Screen::Dashboard => self.board(&mut sheet),
                Screen::Clock => self.clock(&mut sheet),
            },
        }
        sheet
    }
}

pub struct Dashboard {
    model: Model,
    capturing: bool,
    clear_window: ClearWindow,
    focus: FocusHandle,
    glyphs: Rc<RefCell<GlyphCache>>,
    keyboard: Option<usize>,
    controls: Vec<Action>,
}

impl Dashboard {
    fn projection(&self, window: &Window, cx: &gpui::App) -> Projection {
        let viewport = window.viewport_size();
        if !self.capturing
            && !window.is_fullscreen()
            && let Some(display) = window.display(cx)
        {
            let size = display.bounds().size;
            return Projection::windowed(
                viewport.width.into(),
                viewport.height.into(),
                window.scale_factor(),
                &self.model.settings,
                (size.width.into(), size.height.into()),
            );
        }
        Projection::display(
            viewport.width.into(),
            viewport.height.into(),
            window.scale_factor(),
            &self.model.settings,
        )
    }
    pub fn new(
        options: &Options,
        system: Arc<dyn PlatformTextSystem>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let model = Model::new(options);
        if !options.demo {
            cx.spawn(async |view, cx| {
                loop {
                    // Resynchronize after every wakeup instead of accumulating drift in the seconds clock.
                    let subsec = Local::now().timestamp_subsec_nanos() % 1_000_000_000;
                    let delay = Duration::from_nanos(1_002_000_000 - u64::from(subsec));
                    cx.background_executor().timer(delay).await;
                    if view
                        .update(cx, |view, cx| {
                            if view.model.tick() {
                                cx.notify();
                            }
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .detach();
        }
        Self {
            model,
            capturing: options.capturing(),
            clear_window: ClearWindow::default(),
            focus,
            glyphs: Rc::new(RefCell::new(GlyphCache::new(system))),
            keyboard: None,
            controls: Vec::new(),
        }
    }

    fn dispatch(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        if self.model.transition.is_some() {
            self.model.transition = None;
            self.model.last_clear = Instant::now();
            cx.notify();
            return;
        }
        self.keyboard = None;
        match action {
            Action::Fullscreen => window.toggle_fullscreen(),
            Action::Clear => {
                self.model.handle(Action::Clear);
                if matches!(self.model.transition, Some(Transition::Full { .. }))
                    && !self.capturing
                    && !window.is_fullscreen()
                {
                    self.clear_window = ClearWindow::Entering(Instant::now());
                    window.toggle_fullscreen();
                }
            }
            Action::Guide(Nav::Finish(true)) => {
                if let Some((screen, primary)) = window.display(cx).zip(cx.primary_display()) {
                    self.model.launch.secondary = screen.id() != primary.id();
                }
                self.model.navigate(Nav::Finish(true));
            }
            Action::Paste => {
                if let Some(editor) = &mut self.model.editor
                    && let Some(text) = cx.read_from_clipboard().and_then(|item| item.text())
                {
                    editor.select_all();
                    editor.type_text(&text);
                }
            }
            other => self.model.handle(other),
        }
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if event.is_held && matches!(key.key.as_str(), "f" | "enter" | "space" | "escape" | "g") {
            return;
        }
        if self.model.transition.is_some() {
            if key.key == "escape" {
                self.dispatch(Action::Back, window, cx);
            }
            return;
        }
        if self.model.editor.is_some()
            && key.key != "tab"
            && !(key.key == "enter" && self.keyboard.is_some())
        {
            let command = key.modifiers.control || key.modifiers.platform;
            let action = match key.key.as_str() {
                "escape" => Action::Back,
                "enter" => Action::Apply,
                "backspace" => Action::Backspace,
                "delete" => Action::ClearInput,
                "a" if command => Action::SelectAll,
                "v" if command => Action::Paste,
                _ if !command => {
                    let text = key.key_char.as_deref().unwrap_or(&key.key);
                    if text.chars().count() == 1
                        && let Some(editor) = &mut self.model.editor
                    {
                        editor.type_text(text);
                        self.keyboard = None;
                        cx.notify();
                    }
                    return;
                }
                _ => return,
            };
            return self.dispatch(action, window, cx);
        }
        let action = match key.key.as_str() {
            "f11" => Action::Fullscreen,
            "f" if !key.modifiers.control && !key.modifiers.platform => Action::Clear,
            "escape" if self.model.guide.is_some() => Action::Guide(Nav::Cancel),
            "left" if self.model.guide.is_some() => Action::Guide(Nav::Previous),
            "right" if self.model.guide.is_some() => Action::Guide(Nav::Next),
            "enter" if self.model.guide.is_some() && self.keyboard.is_none() => {
                Action::Guide(Nav::Next)
            }
            _ if self.model.guide.is_some() && !matches!(key.key.as_str(), "tab" | "enter") => {
                return;
            }
            "g" => Action::Guide(Nav::Open),
            "escape" if self.model.panel.is_some() => Action::Back,
            "escape" if window.is_fullscreen() => Action::Fullscreen,
            "escape" => Action::Screen(Screen::Dashboard),
            "space" => Action::Screen(self.model.screen.other()),
            "s" | "," => Action::Panel(Panel::Display),
            "l" => Action::Panel(Panel::Layout),
            "d" => Action::Panel(Panel::Sources),
            "c" => Action::Panel(Panel::Calibration),
            "r" => Action::Panel(Panel::Motion),
            "tab" if !self.controls.is_empty() => {
                let len = self.controls.len();
                self.keyboard = Some(if key.modifiers.shift {
                    (self.keyboard.unwrap_or(0) + len - 1) % len
                } else {
                    (self.keyboard.map_or(0, |index| index + 1)) % len
                });
                cx.notify();
                return;
            }
            "enter" => {
                let Some(action) = self
                    .keyboard
                    .and_then(|index| self.controls.get(index))
                    .cloned()
                else {
                    return;
                };
                action
            }
            _ => return,
        };
        self.dispatch(action, window, cx);
    }
}

impl Render for Dashboard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let map = self.projection(window, cx);
        self.model.launch.fullscreen = window.is_fullscreen();
        let signal = map.signal_size(window.scale_factor());
        if self
            .model
            .animate(Instant::now(), window.refresh_interval(cx))
        {
            window.request_animation_frame();
        }
        // Solid clears replace the window root, even outside a fitted or
        // centred panel's content mask. Do not draw controls on top of them.
        let now = Instant::now();
        let cover = if self.clear_window.waiting(now, window.is_fullscreen()) {
            // GPUI enters fullscreen asynchronously. Start the actual hold
            // only once the viewport covers the monitor.
            Some(0)
        } else {
            self.model.cover(now)
        };
        if cover.is_none() && self.clear_window.restore() {
            window.toggle_fullscreen();
        }
        let mut sheet = if cover.is_some() {
            window.request_animation_frame();
            Sheet::new(map, &self.model.settings.display)
        } else {
            self.model.page(map, signal)
        };
        let stripe = self
            .model
            .stripe_frame(&mut sheet, now, window.viewport_size().width.into());
        if stripe.is_some() {
            sheet.controls.clear();
            window.request_animation_frame();
        }
        if let Some(index) = self.keyboard {
            sheet.focus_ring(index);
        }
        let buttons = std::mem::take(&mut sheet.controls);
        self.controls = buttons.iter().map(|(_, action)| action.clone()).collect();
        let glyphs = self.glyphs.clone();
        let mut root = div()
            .relative()
            .size_full()
            .bg(rgb(cover.unwrap_or(0xffffff)))
            .overflow_hidden()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, _, window, _| {
                        sheet.draw(window, &mut glyphs.borrow_mut());
                        if let Some(frame) = stripe {
                            frame.draw(window);
                        }
                    },
                )
                .size_full(),
            );
        for (index, (area, action)) in buttons.into_iter().enumerate() {
            let bounds = map.bounds(area);
            root = root.child(
                div()
                    .id(("action", index))
                    .absolute()
                    .left(bounds.origin.x)
                    .top(bounds.origin.y)
                    .w(bounds.size.width)
                    .h(bounds.size.height)
                    .cursor_pointer()
                    .on_click(cx.listener(move |view, _, window, cx| {
                        view.dispatch(action.clone(), window, cx)
                    })),
            );
        }
        root
    }
}
