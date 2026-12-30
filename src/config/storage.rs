use super::{Mapping, Module, Period, Schedule, Settings, Slot};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

pub struct SettingsFile(PathBuf);

impl SettingsFile {
    pub fn new(dir: Option<PathBuf>) -> Self {
        let dir = dir.unwrap_or_else(|| {
            dirs::data_dir()
                .map(|base| base.join("com.inkdashboard.dashboard"))
                .or_else(|| std::env::current_exe().ok()?.parent().map(Path::to_owned))
                .unwrap_or_else(|| PathBuf::from("."))
        });
        Self(dir.join("ink-dashboard-settings.json"))
    }

    pub fn directory(&self) -> &Path {
        self.0.parent().unwrap_or(Path::new("."))
    }

    fn backup(&self) -> PathBuf {
        self.0.with_file_name("ink-dashboard-settings.bak.json")
    }

    pub fn load(&self) -> (Settings, Option<&'static str>) {
        if let Ok(bytes) = fs::read(&self.0)
            && let Some(settings) = decode(&bytes)
        {
            return (settings, None);
        }
        if let Ok(bytes) = fs::read(self.backup())
            && let Some(settings) = decode(&bytes)
        {
            return (settings, Some("已从备份恢复配置"));
        }
        let error =
            (self.0.exists() || self.backup().exists()).then_some("配置读取失败，暂用默认值");
        (Settings::default(), error)
    }

    // A second monitor may have finished calibration since this window opened.
    // Merge the active display into the current file while holding a short
    // cross-process lock. Never put the active named profile at the root.
    pub fn save_active(
        &self,
        settings: &Settings,
        device: Option<&str>,
        display_only: bool,
    ) -> io::Result<()> {
        fs::create_dir_all(self.directory())?;
        let guard = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.0.with_extension("lock"))?;
        guard.lock()?;
        let (current, _) = self.load();
        let mut out = if display_only && (self.0.exists() || self.backup().exists()) {
            current
        } else {
            let mut out = settings.clone();
            out.display = current.display;
            out.profiles = current.profiles;
            out
        };
        if let Some(id) = device {
            out.profiles.insert(id.to_owned(), settings.display.clone());
        } else {
            out.display = settings.display.clone();
        }
        self.save(&out)
    }

    fn save(&self, settings: &Settings) -> io::Result<()> {
        fs::create_dir_all(self.directory())?;
        // Never overwrite a usable backup with a damaged primary file.
        let backup = self.backup();
        match fs::read(&self.0) {
            Ok(previous) if decode(&previous).is_some() => {
                self.write_backup(&backup, &previous, settings)?;
            }
            Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err),
            _ => {
                if let Ok(previous) = fs::read(&backup)
                    && decode(&previous).is_some()
                {
                    self.write_backup(&backup, &previous, settings)?;
                }
            }
        }
        self.write(&self.0, &serde_json::to_vec_pretty(settings)?)
    }

    fn write_backup(&self, path: &Path, bytes: &[u8], settings: &Settings) -> io::Result<()> {
        let mut old: Value = serde_json::from_slice(bytes)?;
        // Rotating or removing a key must not leave the previous secret in the backup.
        if let Some(fields) = old.as_object_mut()
            && fields
                .get("deepseekApiKey")
                .and_then(Value::as_str)
                .is_some_and(|key| key != settings.deepseek_api_key)
        {
            fields.remove("deepseekApiKey");
            return self.write(path, &serde_json::to_vec_pretty(&old)?);
        }
        self.write(path, bytes)
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let mut temp = NamedTempFile::new_in(self.directory())?;
        temp.write_all(bytes)?;
        temp.as_file().sync_all()?;
        temp.persist(path)?;
        Ok(())
    }

    pub fn open(&self) -> io::Result<()> {
        Self::open_folder(self.directory())
    }

    pub(super) fn open_folder(path: &Path) -> io::Result<()> {
        fs::create_dir_all(path)?;
        #[cfg(windows)]
        let program = "explorer.exe";
        #[cfg(target_os = "macos")]
        let program = "open";
        #[cfg(not(any(windows, target_os = "macos")))]
        let program = "xdg-open";
        std::process::Command::new(program)
            .arg(std::path::absolute(path)?)
            .spawn()?;
        Ok(())
    }
}

fn valid_entries<T: DeserializeOwned>(value: &mut Value) {
    if let Some(entries) = value.as_array_mut() {
        entries.retain(|item| T::deserialize(item).is_ok());
    }
}

fn decode(bytes: &[u8]) -> Option<Settings> {
    let mut raw: Value = serde_json::from_slice(bytes).ok()?;
    let object = raw.as_object_mut()?;
    if let Some(value) = object.remove("monochrome").and_then(|v| v.as_bool()) {
        object
            .entry("antialias")
            .or_insert_with(|| Value::String(if value { "mono" } else { "gray" }.into()));
    }
    if let Some(profiles) = object.get_mut("profiles").and_then(Value::as_object_mut) {
        profiles.retain(|_, v| serde_json::from_value::<super::DisplaySettings>(v.clone()).is_ok());
    }
    let legacy = !object.contains_key("mapping")
        && (object.contains_key("displayRatioW") || object.contains_key("displayRatioH"));
    if let Some(slots) = object.remove("panelSlots")
        && !object.contains_key("layouts")
    {
        object.insert(
            "layouts".into(),
            serde_json::json!({"__default__": {"slots": slots}}),
        );
    }
    if let Some(layouts) = object.get_mut("layouts").and_then(Value::as_object_mut) {
        layouts.retain(|_, layout| {
            let Some(slots) = layout.get_mut("slots").and_then(Value::as_array_mut) else {
                return false;
            };
            slots.resize(4, Value::Null);
            for slot in slots {
                if let Some(modules) = slot.get_mut("modules") {
                    valid_entries::<Module>(modules);
                }
                if Slot::deserialize(&*slot).is_err() {
                    *slot = serde_json::json!({"modules":[]});
                }
            }
            true
        });
    }
    if let Some(items) = object.get_mut("schedule") {
        valid_entries::<Schedule>(items);
    }
    if let Some(items) = object.get_mut("peakRanges") {
        valid_entries::<Period>(items);
    }

    // Isolate invalid fields rather than discarding other devices' layouts or credentials.
    let mut settings = serde_json::from_value::<Settings>(raw.clone())
        .or_else(|_| {
            let mut fields = raw.as_object().cloned().unwrap_or_default();
            fields.retain(|key, value| {
                serde_json::from_value::<Settings>(serde_json::json!({ (key): value })).is_ok()
            });
            serde_json::from_value(Value::Object(fields))
        })
        .ok()?;
    if legacy {
        settings.display.mapping = Mapping::Corrected;
        settings.display.show_seconds = true;
        settings.display.refresh_seconds = 1;
    }
    settings.normalize();
    Some(settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Kind, Refresh};
    use chrono::NaiveDate;
    use serde_json::json;

    fn read(value: Value) -> Settings {
        decode(&serde_json::to_vec(&value).unwrap()).unwrap()
    }

    #[test]
    fn legacy_color_choice_and_malformed_profiles_are_isolated() {
        let s = read(json!({"monochrome":true,"fontWeight":350,
            "profiles":{"ok":{"antialias":"contrast","strokePx":90,"clearMinutes":9000},
            "bad":{"antialias":"invalid"}},"futureField":54}));
        assert_eq!(s.display.antialias, crate::config::Antialias::Mono);
        assert_eq!(s.display.font_weight, 350);
        assert_eq!(s.profiles.len(), 1);
        assert_eq!(s.profiles["ok"].stroke_px, 4);
        assert_eq!(s.profiles["ok"].clear_minutes, 1440);
        let out = serde_json::to_value(s).unwrap();
        assert!(out.get("monochrome").is_none());
        assert_eq!(out["futureField"], 54);
        assert_eq!(out["antialias"], "mono");
    }

    #[test]
    fn concurrent_display_saves_merge_profiles_and_preserve_other_preferences() {
        let dir = tempfile::tempdir().unwrap();
        let file = SettingsFile::new(Some(dir.path().into()));
        let mut root = Settings::default();
        root.display.font_weight = 350;
        root.deepseek_api_key = "test-only".into();
        root.active_source_id = "desk".into();
        file.save_active(&root, None, false).unwrap();
        std::thread::scope(|scope| {
            for n in 1..=4 {
                let path = dir.path();
                scope.spawn(move || {
                    let mut s = Settings::default();
                    s.display.stroke_px = n;
                    s.display.calibrated = true;
                    let file = SettingsFile::new(Some(path.to_owned()));
                    file.save_active(&s, Some(&format!("panel{n}")), true)
                        .unwrap();
                });
            }
        });
        let (s, w) = file.load();
        assert!(w.is_none());
        assert_eq!(s.profiles.len(), 4);
        for n in 1..=4 {
            assert_eq!(s.profiles[&format!("panel{n}")].stroke_px, n);
        }
        assert_eq!(s.display.font_weight, 350);
        assert_eq!(s.deepseek_api_key, "test-only");
        assert_eq!(s.active_source_id, "desk");
        root.display.font_weight = 300;
        file.save_active(&root, None, false).unwrap();
        assert_eq!(file.load().0.profiles.len(), 4);
    }

    #[test]
    fn migrates_old_settings_including_windows_drive_and_overnight_schedule() {
        let settings = read(json!({
            "displayRatioW": 4, "displayRatioH": 3, "animType": "stripe",
            "activeSourceId":"192.0.2.1", "layouts": { "192.0.2.1": {
                "slots":[{"modules":["disk-text:Data@D:\\","unknown",7]}, {"modules":["net-chart:eth:0"]}]
            }},
            "scheduleEnabled":true,
            "schedule":[{"start":"22:00","end":"08:00","screen":"screen-clock"}],
            "extraSetting":17
        }));
        assert_eq!(settings.display.mapping, Mapping::Corrected);
        assert_eq!(settings.display.anim_type, Refresh::Stripe);
        assert!(settings.display.clear_on_switch);
        let slots = &settings.layout().slots;
        assert_eq!(slots[0].modules.len(), 1);
        assert_eq!(slots[0].modules[0].target, "Data@D:\\");
        assert_eq!(slots[1].modules[0].target, "eth:0");
        assert!(slots[1].chart());
        assert!(slots[3].modules.is_empty());
        let roundtrip = serde_json::to_value(&settings).unwrap();
        assert_eq!(roundtrip["extraSetting"], 17);
        assert_eq!(
            roundtrip["layouts"]["192.0.2.1"]["slots"][0]["modules"][0],
            "disk-text:Data@D:\\"
        );
        let date = NaiveDate::from_ymd_opt(2026, 12, 30).unwrap();
        for (hour, clock) in [(0, true), (7, true), (8, false), (21, false), (22, true)] {
            assert_eq!(
                settings.screen_at(date.and_hms_opt(hour, 0, 0).unwrap())
                    == super::super::Screen::Clock,
                clock
            );
        }
    }

    #[test]
    fn invalid_field_does_not_discard_other_preferences() {
        let settings = read(json!({
            "displayRatioW":0, "displayRatioH":4, "schedule":[null], "mapping":"invalid", "refreshSeconds":0,
            "peakRanges":[{"start":"08:00","end":"09:00"},{"start":"bad","end":"13:30"}],
            "panelSlots":[{"modules":["mem-chart"]}], "activeSourceId":"__default__"
        }));
        assert_eq!(settings.display.display_ratio_w, 16);
        assert_eq!(settings.display.refresh_seconds, 1);
        assert_eq!(settings.peak_ranges.len(), 1);
        assert_eq!(settings.layout().slots[0].modules[0].kind, Kind::Memory);
        assert!(settings.schedule.is_empty());
        assert_eq!(settings.active_source_id, super::super::LOCAL);
    }

    #[test]
    fn backup_survives_invalid_primary_and_following_save() {
        let dir = tempfile::tempdir().unwrap();
        let file = SettingsFile::new(Some(dir.path().to_owned()));
        let mut settings = Settings::default();
        file.save(&settings).unwrap();
        assert!(!file.backup().exists());
        settings.display.refresh_seconds = 11;
        file.save(&settings).unwrap();
        assert_eq!(file.load().0.display.refresh_seconds, 11);
        fs::write(&file.0, b"{").unwrap();
        let (recovered, warning) = file.load();
        assert!(warning.is_some());
        assert_eq!(recovered.display.refresh_seconds, 5);
        file.save(&settings).unwrap();
        assert_eq!(
            decode(&fs::read(file.backup()).unwrap())
                .unwrap()
                .display
                .refresh_seconds,
            5
        );
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    }

    #[test]
    fn clearing_credentials_also_clears_the_recovery_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = SettingsFile::new(Some(dir.path().to_owned()));
        let mut settings = Settings {
            deepseek_api_key: "example-only".into(),
            ..Default::default()
        };
        file.save(&settings).unwrap();
        file.save(&settings).unwrap();
        fs::write(&file.0, b"{").unwrap();
        settings.deepseek_api_key.clear();
        file.save(&settings).unwrap();
        for path in [&file.0, &file.backup()] {
            assert!(!fs::read_to_string(path).unwrap().contains("example-only"));
        }
    }

    #[test]
    fn source_edits_are_copy_on_write_and_can_be_shared_or_reset() {
        let mut settings = Settings::default();
        settings.layout_mut().slots[1].modules.clear();
        settings.active_source_id = "192.0.2.2".into();
        assert!(settings.layout().slots[1].chart());
        settings.layout_mut().slots[2].modules.clear();
        settings.use_template(true);
        assert!(settings.layout().slots[2].modules.is_empty());
        settings.active_source_id = super::super::LOCAL.to_owned();
        assert!(settings.layout().slots[2].chart());
        settings.use_template(false);
        assert!(settings.layout().slots[1].chart());
        assert!(!settings.layout().slots[2].chart());
    }

    #[test]
    fn peak_periods_exclude_weekends_and_end_minute() {
        let settings = Settings::default();
        for (day, hour, peak) in [(2, 9, true), (2, 12, false), (5, 9, false), (6, 16, false)] {
            let date = NaiveDate::from_ymd_opt(2026, 12, day).unwrap();
            assert_eq!(
                settings.peak_at(date.and_hms_opt(hour, 0, 0).unwrap()),
                peak
            );
        }
    }
}
