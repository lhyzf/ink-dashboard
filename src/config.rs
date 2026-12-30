pub mod launcher;
mod storage;
pub use storage::SettingsFile;

use chrono::{Datelike, NaiveDateTime, Timelike};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const LOCAL: &str = "__local__";
pub const TEMPLATE: &str = "__default__";

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum Screen {
    #[default]
    #[serde(rename = "screen-dashboard")]
    Dashboard,
    #[serde(rename = "screen-clock")]
    Clock,
}

impl Screen {
    pub fn other(self) -> Self {
        match self {
            Self::Dashboard => Self::Clock,
            Self::Clock => Self::Dashboard,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Dashboard => "仪表盘",
            Self::Clock => "时钟",
        }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mapping {
    #[default]
    Native,
    Fit,
    Corrected,
    Pixel,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Refresh {
    #[default]
    None,
    Stripe,
    Flicker,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct RefreshConfig {
    pub stripe: Stripe,
    pub flicker: Flicker,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Stripe {
    pub duration: u32,
    pub bar_width: u32,
    pub stripe_repeats: u32,
}

impl Default for Stripe {
    fn default() -> Self {
        Self {
            duration: 800,
            bar_width: 400,
            stripe_repeats: 4,
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Flicker {
    pub duration: u32,
    pub cycles: u32,
}

impl Default for Flicker {
    fn default() -> Self {
        Self {
            duration: 600,
            cycles: 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Cpu,
    Gpu,
    Memory,
    Disk,
    Network,
}

impl Kind {
    pub const ALL: [Self; 5] = [
        Self::Cpu,
        Self::Gpu,
        Self::Memory,
        Self::Disk,
        Self::Network,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Cpu => "CPU",
            Self::Gpu => "GPU",
            Self::Memory => "内存",
            Self::Disk => "磁盘",
            Self::Network => "网络",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Cpu => "cpu",
            Self::Gpu => "gpu",
            Self::Memory => "mem",
            Self::Disk => "disk",
            Self::Network => "net",
        }
    }

    pub fn selectable(self) -> bool {
        matches!(self, Self::Disk | Self::Network)
    }
}

/// Keep the existing "disk-text:name@C:\" representation, including any colons in the target.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct Module {
    pub kind: Kind,
    pub chart: bool,
    pub target: String,
}

impl Module {
    pub fn new(kind: Kind, chart: bool) -> Self {
        Self {
            kind,
            chart,
            target: String::new(),
        }
    }
}

impl TryFrom<String> for Module {
    type Error = &'static str;
    fn try_from(id: String) -> Result<Self, Self::Error> {
        let (base, target) = id.split_once(':').unwrap_or((&id, ""));
        let (key, mode) = base.split_once('-').ok_or("invalid module")?;
        let kind = Kind::ALL
            .into_iter()
            .find(|kind| kind.key() == key)
            .ok_or("unknown metric")?;
        let chart = match mode {
            "text" => false,
            "chart" => true,
            _ => return Err("unknown mode"),
        };
        Ok(Self {
            kind,
            chart,
            target: target.to_owned(),
        })
    }
}

impl From<Module> for String {
    fn from(module: Module) -> Self {
        let mode = if module.chart { "chart" } else { "text" };
        let mut id = format!("{}-{mode}", module.kind.key());
        if !module.target.is_empty() {
            id.push(':');
            id.push_str(&module.target);
        }
        id
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Slot {
    pub modules: Vec<Module>,
}

impl Slot {
    pub fn chart(&self) -> bool {
        matches!(self.modules.as_slice(), [module] if module.chart)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Layout {
    pub slots: [Slot; 4],
}

impl Default for Layout {
    fn default() -> Self {
        let chart = |kind| Slot {
            modules: vec![Module::new(kind, true)],
        };
        Self {
            slots: [
                Slot {
                    modules: vec![
                        Module::new(Kind::Memory, false),
                        Module::new(Kind::Disk, false),
                    ],
                },
                chart(Kind::Cpu),
                chart(Kind::Gpu),
                chart(Kind::Network),
            ],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct Time(u16);

impl Time {
    fn hour(hour: u16) -> Self {
        Self(hour * 60)
    }

    pub fn parse(s: &str) -> Option<Self> {
        let (hour, minute) = s.split_once(':')?;
        let h = hour.parse::<u16>().ok()?;
        let m = minute.parse::<u16>().ok()?;
        (h < 24 && m < 60).then(|| Self(h * 60 + m))
    }
}

impl TryFrom<String> for Time {
    type Error = &'static str;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        Self::parse(&s).ok_or("expected HH:MM")
    }
}

impl From<Time> for String {
    fn from(t: Time) -> Self {
        format!("{:02}:{:02}", t.0 / 60, t.0 % 60)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Period {
    pub start: Time,
    pub end: Time,
}

impl Period {
    pub fn hours(start: u16, end: u16) -> Self {
        Self {
            start: Time::hour(start),
            end: Time::hour(end),
        }
    }

    fn contains(self, now: NaiveDateTime) -> bool {
        let minute = (now.hour() * 60 + now.minute()) as u16;
        let (start, end) = (self.start.0, self.end.0);
        if start <= end {
            (start..end).contains(&minute)
        } else {
            minute >= start || minute < end
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Schedule {
    #[serde(flatten)]
    pub period: Period,
    pub screen: Screen,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Antialias {
    #[default]
    Gray,
    Contrast,
    Mono,
}

impl Antialias {
    pub fn label(self) -> &'static str {
        match self {
            Self::Gray => "灰阶抗锯齿",
            Self::Contrast => "增强灰阶",
            Self::Mono => "纯黑白",
        }
    }
}

/// Portable, non-secret settings. Only these fields may enter a device launcher.
#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplaySettings {
    pub calibrated: bool,
    pub mapping: Mapping,
    pub display_ratio_w: u32,
    pub display_ratio_h: u32,
    pub antialias: Antialias,
    pub font_weight: u32,
    pub stroke_px: u32,
    pub show_seconds: bool,
    pub refresh_seconds: u32,
    pub smooth_charts: bool,
    pub anim_type: Refresh,
    pub anim_config: RefreshConfig,
    pub clear_on_switch: bool,
    pub clear_minutes: u32,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            calibrated: false,
            mapping: Mapping::Native,
            display_ratio_w: 16,
            display_ratio_h: 9,
            antialias: Antialias::Gray,
            font_weight: 400,
            stroke_px: 2,
            show_seconds: false,
            refresh_seconds: 5,
            smooth_charts: false,
            anim_type: Refresh::None,
            anim_config: RefreshConfig::default(),
            clear_on_switch: true,
            clear_minutes: 0,
        }
    }
}

impl DisplaySettings {
    pub const WEIGHTS: [u32; 6] = [300, 350, 400, 500, 600, 700];
    pub fn valid_ratio(width: u32, height: u32) -> bool {
        (1..=65535).contains(&width)
            && (1..=65535).contains(&height)
            && (0.25..=4.0).contains(&(width as f32 / height as f32))
    }

    pub fn has_resolution(&self) -> bool {
        self.display_ratio_w.min(self.display_ratio_h) >= 240
    }

    pub fn set_target(&mut self, width: u32, height: u32) {
        (self.display_ratio_w, self.display_ratio_h) = (width, height);
        if self.mapping == Mapping::Native {
            self.mapping = Mapping::Corrected;
        }
        if self.mapping == Mapping::Pixel && !self.has_resolution() {
            self.mapping = Mapping::Fit;
        }
    }

    fn normalize(&mut self) {
        if !Self::valid_ratio(self.display_ratio_w, self.display_ratio_h) {
            (self.display_ratio_w, self.display_ratio_h) = (16, 9);
        }
        if self.mapping == Mapping::Pixel && !self.has_resolution() {
            self.mapping = Mapping::Fit;
        }
        self.refresh_seconds = self.refresh_seconds.clamp(1, 60);
        self.font_weight = Self::WEIGHTS
            .into_iter()
            .min_by_key(|n| n.abs_diff(self.font_weight))
            .unwrap_or(400);
        self.stroke_px = self.stroke_px.clamp(1, 4);
        self.clear_minutes = self.clear_minutes.min(1440);
        let stripe = &mut self.anim_config.stripe;
        stripe.duration = stripe.duration.clamp(100, 10000);
        stripe.bar_width = stripe.bar_width.clamp(50, 1280);
        stripe.stripe_repeats = stripe.stripe_repeats.clamp(1, 20);
        let flicker = &mut self.anim_config.flicker;
        flicker.duration = flicker.duration.clamp(300, 10000);
        flicker.cycles = flicker.cycles.clamp(1, 3);
    }
}

// Do not derive Debug. Older settings can contain a plaintext API key.
#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub default_screen: Screen,
    #[serde(flatten)]
    pub display: DisplaySettings,
    pub profiles: BTreeMap<String, DisplaySettings>,
    pub schedule: Vec<Schedule>,
    pub schedule_enabled: bool,
    pub peak_ranges: Vec<Period>,
    pub deepseek_api_key: String,
    pub active_source_id: String,
    pub active_source_name: String,
    pub layouts: BTreeMap<String, Layout>,
    #[serde(flatten)]
    extra: BTreeMap<String, serde_json::Value>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            default_screen: Screen::Dashboard,
            display: DisplaySettings::default(),
            profiles: BTreeMap::new(),
            schedule: Vec::new(),
            schedule_enabled: false,
            peak_ranges: vec![Period::hours(9, 12), Period::hours(14, 18)],
            deepseek_api_key: String::new(),
            active_source_id: LOCAL.into(),
            active_source_name: "本地".into(),
            layouts: BTreeMap::from([(TEMPLATE.into(), Layout::default())]),
            extra: BTreeMap::new(),
        }
    }
}

impl Settings {
    pub fn layout(&self) -> &Layout {
        self.layouts
            .get(&self.active_source_id)
            .unwrap_or_else(|| &self.layouts[TEMPLATE])
    }

    pub fn layout_mut(&mut self) -> &mut Layout {
        if !self.layouts.contains_key(&self.active_source_id) {
            self.layouts.insert(
                self.active_source_id.clone(),
                self.layouts[TEMPLATE].clone(),
            );
        }
        self.layouts
            .get_mut(&self.active_source_id)
            .expect("source layout was just initialized")
    }

    pub fn use_template(&mut self, publish: bool) {
        if let Some(current) = self.layouts.remove(&self.active_source_id)
            && publish
        {
            self.layouts.insert(TEMPLATE.to_string(), current);
        }
    }

    pub fn screen_at(&self, now: NaiveDateTime) -> Screen {
        if self.schedule_enabled
            && let Some(item) = self.schedule.iter().find(|s| s.period.contains(now))
        {
            return item.screen;
        }
        self.default_screen
    }

    pub fn peak_at(&self, now: NaiveDateTime) -> bool {
        now.weekday().number_from_monday() <= 5 && self.peak_ranges.iter().any(|p| p.contains(now))
    }

    fn normalize(&mut self) {
        self.display.normalize();
        for display in self.profiles.values_mut() {
            display.normalize();
        }
        if self.active_source_id.is_empty() || self.active_source_id == TEMPLATE {
            self.active_source_id = LOCAL.into();
        }
        if self.active_source_id == LOCAL {
            self.active_source_name = "本地".into();
        } else if self.active_source_name.is_empty() {
            self.active_source_name = self.active_source_id.clone();
        }
        self.layouts.entry(TEMPLATE.to_string()).or_default();
        for layout in self.layouts.values_mut() {
            for slot in &mut layout.slots {
                if slot.modules.len() != 1 {
                    for module in &mut slot.modules {
                        module.chart = false;
                    }
                }
            }
        }
    }
}
