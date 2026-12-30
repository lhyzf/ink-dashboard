use super::{
    Model, Nav,
    edit::{Editor, Field},
};
use crate::{
    balance::Balance,
    config::{Antialias, Kind, Mapping, Module, Period, Refresh, Schedule, Screen},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Panel {
    Display,
    Exported,
    Layout,
    Sources,
    Schedule,
    Refresh,
    Account,
    Calibration,
    Motion,
    Metric(Option<usize>),
    Target(usize),
    ConfirmChart,
    ConfirmKey,
}

#[derive(Clone)]
pub(super) enum Action {
    Screen(Screen),
    Source(String, String),
    Panel(Panel),
    EditSlot(usize),
    NextSlot(usize),
    Fullscreen,
    Back,
    Close,
    OpenDirectory,
    Page(usize),
    Edit(Field),
    Apply,
    SelectAll,
    Paste,
    Backspace,
    ClearInput,
    Type(&'static str),
    Clear,
    Guide(Nav),
    OpenScripts,
    StopMotion,
    Change(Change),
}

#[derive(Clone, Copy)]
pub(super) enum Order {
    Up,
    Down,
    Delete,
}

#[derive(Clone)]
pub(super) enum Change {
    Weight(u32),
    Stroke(u32),
    ClearMinutes(u32),
    ClearOnSwitch(bool),
    ClearMs(u32),
    SmoothCharts(bool),
    Default(Screen),
    Mapping(Mapping),
    Ratio(u32, u32),
    Seconds(bool),
    Text(Antialias),
    Interval(u32),
    Chart(bool),
    Kind(Option<usize>, Kind),
    Reorder(usize, Order),
    Target(usize, String),
    Template(bool),
    ScheduleEnabled(bool),
    AddSchedule,
    DeleteSchedule(usize),
    CycleScreen(usize),
    AddPeak,
    DeletePeak(usize),
    ForgetKey,
    Refresh(Refresh),
}

impl Model {
    pub(super) fn sync_schedule(&mut self) {
        if self.settings.schedule_enabled {
            self.screen = self.settings.screen_at(self.now);
        }
    }

    pub(super) fn open(&mut self, panel: Panel) {
        if panel == Panel::Motion {
            self.motion_test.start();
        }
        self.editor = None;
        self.panel = Some(panel);
        self.list_page = 0;
    }

    fn back(&mut self) {
        if self.editor.take().is_some() {
            return;
        }
        match self.panel {
            Some(Panel::Target(_) | Panel::Metric(_) | Panel::ConfirmChart) => {
                self.open(Panel::Layout)
            }
            Some(Panel::ConfirmKey) => self.open(Panel::Account),
            Some(Panel::Calibration) => self.open(Panel::Display),
            Some(Panel::Motion) => self.open(Panel::Calibration),
            _ => self.close_panel(),
        }
    }

    fn close_panel(&mut self) {
        self.editor = None;
        if self.panel.take().is_some() {
            self.refresh_on_switch(None);
        }
    }

    pub(super) fn handle(&mut self, action: Action) {
        match action {
            Action::Screen(screen) => {
                self.panel = None;
                self.switch(screen);
            }
            Action::NextSlot(index) => {
                self.slot_pages[index] = self.slot_pages[index].wrapping_add(1)
            }
            Action::Panel(panel) => self.open(panel),
            Action::StopMotion => self.motion_test.stop(),
            Action::Back => self.back(),
            Action::Close => self.close_panel(),
            Action::Clear => {
                self.start_refresh(None);
            }
            Action::Guide(nav) => self.navigate(nav),
            Action::OpenScripts => {
                if let Some(file) = &self.file
                    && file.open_scripts().is_err()
                {
                    self.notice = Some("无法打开脚本文件夹");
                }
            }
            Action::EditSlot(index) => {
                self.selected_slot = index;
                self.open(Panel::Layout);
            }
            Action::Source(id, name) => self.select_source(id, name),
            Action::Change(change) => {
                self.change(change);
                self.save();
            }
            Action::OpenDirectory => {
                if let Some(file) = &self.file
                    && file.open().is_err()
                {
                    self.notice = Some("无法打开配置文件夹");
                }
            }
            Action::Page(n) => self.list_page = n,
            Action::Edit(field) => self.editor = Some(Editor::new(field, self)),
            Action::Apply => self.apply_editor(),
            Action::SelectAll => {
                if let Some(editor) = &mut self.editor {
                    editor.select_all();
                }
            }
            Action::Backspace => {
                if let Some(editor) = &mut self.editor {
                    editor.backspace();
                }
            }
            Action::ClearInput => {
                if let Some(editor) = &mut self.editor {
                    editor.select_all();
                    editor.backspace();
                }
            }
            Action::Type(key) => {
                if let Some(editor) = &mut self.editor {
                    editor.type_text(key);
                }
            }
            Action::Fullscreen | Action::Paste => {}
        }
    }

    fn change(&mut self, change: Change) {
        let slot = self.selected_slot;
        let s = &mut self.settings;
        match change {
            Change::Weight(n) => s.display.font_weight = n,
            Change::Stroke(n) => s.display.stroke_px = n,
            Change::ClearMinutes(n) => {
                self.last_clear = std::time::Instant::now();
                s.display.clear_minutes = n;
            }
            Change::ClearMs(n) => s.display.anim_config.flicker.duration = n,
            Change::ClearOnSwitch(enabled) => s.display.clear_on_switch = enabled,
            Change::SmoothCharts(enabled) => s.display.smooth_charts = enabled,
            Change::Default(screen) => {
                s.default_screen = screen;
                self.sync_schedule();
            }
            Change::Mapping(mapping) => s.display.mapping = mapping,
            Change::Ratio(w, h) => s.display.set_target(w, h),
            Change::Interval(interval) => s.display.refresh_seconds = interval,
            Change::Seconds(shown) => s.display.show_seconds = shown,
            Change::Text(aa) => s.display.antialias = aa,
            Change::Chart(chart) => {
                if s.layout().slots[slot].chart() == chart {
                    return;
                }
                let list = &mut s.layout_mut().slots[slot].modules;
                if chart {
                    list.truncate(1);
                    if list.is_empty() {
                        list.push(Module::new(Kind::Cpu, true));
                    }
                }
                if let Some(first) = list.first_mut() {
                    first.chart = chart;
                }
                self.slot_pages[slot] = 0;
                self.open(Panel::Layout);
            }
            Change::Kind(index, kind) => {
                if let Some(i) = index
                    && s.layout().slots[slot]
                        .modules
                        .get(i)
                        .is_some_and(|m| m.kind == kind)
                {
                    self.open(if kind.selectable() {
                        Panel::Target(i)
                    } else {
                        Panel::Layout
                    });
                    if !kind.selectable() {
                        self.list_page = i / 3;
                    }
                    return;
                }
                let list = &mut s.layout_mut().slots[slot].modules;
                let row = match index {
                    Some(i) if i < list.len() => {
                        list[i] = Module::new(kind, list[i].chart);
                        i
                    }
                    None => {
                        list.push(Module::new(kind, false));
                        list.len() - 1
                    }
                    _ => return,
                };
                self.slot_pages[slot] = 0;
                self.open(if kind.selectable() {
                    Panel::Target(row)
                } else {
                    Panel::Layout
                });
                if !kind.selectable() {
                    self.list_page = row / 3;
                }
            }
            Change::Reorder(index, order) => {
                let list = &mut s.layout_mut().slots[slot].modules;
                if index >= list.len() {
                    return;
                }
                let position = match order {
                    Order::Up if index > 0 => {
                        list.swap(index, index - 1);
                        index - 1
                    }
                    Order::Down if index + 1 < list.len() => {
                        list.swap(index, index + 1);
                        index + 1
                    }
                    Order::Delete => {
                        list.remove(index);
                        index.min(list.len().saturating_sub(1))
                    }
                    _ => index,
                };
                self.slot_pages[slot] = 0;
                self.list_page = position / 3;
            }
            Change::Target(index, target) => {
                if s.layout().slots[slot]
                    .modules
                    .get(index)
                    .is_some_and(|m| m.target != target)
                {
                    s.layout_mut().slots[slot].modules[index].target = target;
                }
                self.open(Panel::Layout);
                self.list_page = index / 3;
            }
            Change::Template(publish) => {
                s.use_template(publish);
                self.slot_pages = [0; 4];
                self.list_page = 0;
            }
            Change::ScheduleEnabled(enabled) => {
                s.schedule_enabled = enabled;
                self.sync_schedule();
            }
            Change::AddSchedule => {
                s.schedule.push(Schedule {
                    period: Period::hours(22, 8),
                    screen: Screen::Clock,
                });
                self.list_page = (s.schedule.len() - 1) / 4;
                self.sync_schedule();
            }
            Change::DeleteSchedule(i) => {
                if i < s.schedule.len() {
                    s.schedule.remove(i);
                }
                self.sync_schedule();
            }
            Change::CycleScreen(i) => {
                if let Some(item) = s.schedule.get_mut(i) {
                    item.screen = item.screen.other();
                }
                self.sync_schedule();
            }
            Change::AddPeak => {
                s.peak_ranges.push(Period::hours(9, 12));
                self.list_page = (s.peak_ranges.len() - 1) / 4;
            }
            Change::DeletePeak(i) => {
                if i < s.peak_ranges.len() {
                    s.peak_ranges.remove(i);
                }
            }
            Change::ForgetKey => {
                s.deepseek_api_key.clear();
                self.balance = Balance::default();
                self.open(Panel::Account);
            }
            Change::Refresh(mode) => {
                self.last_clear = std::time::Instant::now();
                s.display.anim_type = mode;
            }
        }
    }
}
