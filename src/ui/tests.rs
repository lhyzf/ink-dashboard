mod refresh;

use super::{Action, Model, Nav, Panel, Projection, actions::Change, edit::Field};
use crate::{
    cli::Options,
    config::{Antialias, Kind, LOCAL, Mapping, Module, Refresh, Screen, SettingsFile},
};
use std::time::{Duration, Instant};

fn isolated() -> Model {
    Model::new(&Options::parse_from(["--demo".into()]).unwrap())
}

#[test]
fn a_new_profile_uses_default_mapping_and_clear_mode() {
    let options = Options::parse_from(["--demo", "--device=Desk"].map(str::to_owned)).unwrap();
    let running = Model::new(&options);
    let d = &running.settings.display;
    assert!(!d.calibrated);
    assert_eq!(d.mapping, Mapping::Native);
    assert_eq!((d.font_weight, d.stroke_px), (400, 2));
    assert_eq!(d.antialias, Antialias::Gray);
    assert_eq!(d.anim_type, Refresh::None);
}

#[test]
fn smooth_charts_do_not_keep_the_motion_test_running() {
    let options = Options::parse_from(
        ["--demo", "--seconds", "--charts=smooth", "--refresh=1"].map(str::to_owned),
    )
    .unwrap();
    let mut running = Model::new(&options);
    let d = &running.settings.display;
    assert!(d.show_seconds && d.smooth_charts && d.refresh_seconds == 1);
    assert!(!running.animate(Instant::now(), None));
    running.handle(Action::Panel(Panel::Motion));
    let now = Instant::now();
    assert!(running.animate(now, None));
    assert!(!running.animate(now + Duration::from_secs(8), None));
    running.handle(Action::Back);
    assert!(running.panel == Some(Panel::Calibration));
}

#[test]
fn charts_animate_only_on_the_dashboard_after_a_new_sample() {
    let mut model = isolated();
    model.demo = false;
    model.settings.display.smooth_charts = true;
    model.settings.display.refresh_seconds = 1;
    model.history = Default::default();
    let sample = || ink_collector::SystemInfo {
        cpu_usage: vec![70.],
        ..Default::default()
    };
    model.sources.insert(LOCAL.into(), "本地".into(), sample());
    model.tick();
    assert!(model.slide.is_none());
    model.sources.insert(LOCAL.into(), "本地".into(), sample());
    model.tick();
    assert!(model.animate(Instant::now(), None));
    model.open(Panel::Display);
    assert!(!model.animate(Instant::now(), None));
    model.handle(Action::Back);
    model.tick();
    assert!(model.slide.is_none());
    model.handle(Action::Screen(Screen::Clock));
    model.sources.insert(LOCAL.into(), "本地".into(), sample());
    model.tick();
    assert!(model.slide.is_none());
}

#[test]
fn display_edits_validate_before_persisting_and_survive_a_restart() {
    let temp = tempfile::tempdir().unwrap();
    let mut model = isolated();
    assert!(model.file.is_none());
    model.file = Some(SettingsFile::new(Some(temp.path().to_owned())));
    model.open(Panel::Display);
    model.handle(Action::Edit(Field::Ratio));
    model.handle(Action::Type("1800×0"));
    model.handle(Action::Apply);
    assert!(model.editor.is_some());
    assert_eq!(model.settings.display.mapping, Mapping::Native);
    assert_eq!(temp.path().read_dir().unwrap().count(), 0);
    model.handle(Action::SelectAll);
    model.handle(Action::Type("1800×900"));
    model.handle(Action::Apply);
    assert!(model.editor.is_none());
    assert_eq!(model.settings.display.mapping, Mapping::Corrected);
    model.handle(Action::Change(Change::Mapping(Mapping::Pixel)));
    model.handle(Action::Change(Change::Interval(30)));
    let (saved, warning) = model.file.unwrap().load();
    assert_eq!(warning, None);
    assert_eq!(saved.display.mapping, Mapping::Pixel);
    assert_eq!(
        (saved.display.display_ratio_w, saved.display.display_ratio_h),
        (1800, 900)
    );
    assert_eq!(saved.display.refresh_seconds, 30);
}

#[test]
fn deleting_the_last_schedule_reverts_to_the_default_screen() {
    let mut model = isolated();
    model.open(Panel::Schedule);
    model.handle(Action::Change(Change::ScheduleEnabled(true)));
    model.handle(Action::Change(Change::AddSchedule));
    model.handle(Action::Edit(Field::Start(0)));
    model.handle(Action::Type("1030"));
    model.handle(Action::Apply);
    assert_eq!(model.screen, Screen::Dashboard);
    model.handle(Action::Edit(Field::Start(0)));
    model.handle(Action::Type("10:20"));
    model.handle(Action::Apply);
    assert_eq!(model.screen, Screen::Clock);
    model.handle(Action::Change(Change::DeleteSchedule(0)));
    assert_eq!(model.screen, Screen::Dashboard);
}

#[test]
fn selecting_an_unchanged_metric_preserves_shared_layout_inheritance() {
    let mut model = isolated();
    model.handle(Action::EditSlot(0));
    for change in [
        Change::Chart(false),
        Change::Kind(Some(0), Kind::Memory),
        Change::Kind(Some(1), Kind::Disk),
        Change::Target(1, String::new()),
    ] {
        model.handle(Action::Change(change));
    }
    assert!(!model.settings.layouts.contains_key(LOCAL));
    model.handle(Action::Change(Change::Target(
        1,
        "Archive@/Volumes/Archive".into(),
    )));
    assert!(model.settings.layouts.contains_key(LOCAL));
    model.handle(Action::Source("192.0.2.12".into(), "工作站".into()));
    assert!(
        model.settings.layout().slots[0].modules[1]
            .target
            .is_empty()
    );
    model.handle(Action::Source(LOCAL.into(), "本地".into()));
    assert_eq!(
        model.settings.layout().slots[0].modules[1].target,
        "Archive@/Volumes/Archive"
    );
}

#[test]
fn switching_devices_never_displays_old_samples_during_disconnect_and_recovery() {
    let mut model = isolated();
    model.demo = false; // The test uses an in-memory registry, with no OS sampler or HTTP listener.
    model.settings.display.refresh_seconds = 60;
    model.handle(Action::Source("192.0.2.12".into(), "工作站".into()));
    assert!(model.history.latest().is_none());
    model.last_data = Instant::now() - Duration::from_secs(11);
    assert!(model.tick() && model.age >= 10);
    let sample = ink_collector::SystemInfo {
        cpu_usage: vec![36.],
        ..Default::default()
    };
    model
        .sources
        .insert("192.0.2.12".into(), "服务端".into(), sample);
    assert!(model.tick());
    assert_eq!(model.age, 0);
    assert_eq!(model.settings.active_source_name, "服务端");
    assert_eq!(model.history.latest().unwrap().cpu_usage, vec![36.]);
    assert_eq!(
        model
            .history
            .read(&Module::new(Kind::Cpu, true))
            .series
            .len(),
        1
    );
    model.handle(Action::Source(LOCAL.into(), "本地".into()));
    assert!(model.history.latest().is_none());
}

#[test]
fn all_click_regions_fit_and_remain_disjoint_at_supported_aspect_ratios() {
    let mut model = isolated();
    for _ in 0..6 {
        model.handle(Action::Change(Change::AddSchedule));
        model.handle(Action::Change(Change::AddPeak));
        model.handle(Action::Change(Change::Kind(None, Kind::Memory)));
    }
    for id in 1..10 {
        model.sources.insert(
            format!("192.0.2.{id}"),
            format!("主机{id}"),
            Default::default(),
        );
    }
    for (w, h) in [
        (1800, 900),
        (4, 3),
        (3, 4),
        (1, 1),
        (1, 4),
        (4, 1),
        (16, 9),
        (1440, 1080),
    ] {
        model.settings.display.set_target(w, h);
        let map = Projection::display(1536., 864., 1.25, &model.settings);
        for panel in [
            None,
            Some(Panel::Display),
            Some(Panel::Exported),
            Some(Panel::Calibration),
            Some(Panel::Motion),
            Some(Panel::Sources),
            Some(Panel::Layout),
            Some(Panel::Target(1)),
            Some(Panel::Metric(None)),
            Some(Panel::Schedule),
            Some(Panel::Refresh),
            Some(Panel::Account),
            Some(Panel::ConfirmChart),
            Some(Panel::ConfirmKey),
        ] {
            model.panel = panel;
            model.list_page = 0;
            check_controls(&model, map, w, h);
        }
        model.open_guide();
        for i in 0..5 {
            model.navigate(Nav::Step(i));
            check_controls(&model, map, w, h);
        }
        model.navigate(Nav::Cancel);
    }
}

fn check_controls(model: &Model, map: Projection, w: u32, h: u32) {
    let page = model.page(map, map.signal_size(1.25));
    assert!(!page.controls.is_empty());
    for (i, (r, _)) in page.controls.iter().enumerate() {
        assert!(
            r.x >= 0.
                && r.y >= 0.
                && r.w > 0.
                && r.h > 0.
                && r.right() <= map.paper.w + 0.01
                && r.bottom() <= map.paper.h + 0.01,
            "{w}x{h} control {i} {r:?}"
        );
        for (other, _) in &page.controls[..i] {
            assert!(
                r.right() <= other.x + 0.01
                    || other.right() <= r.x + 0.01
                    || r.bottom() <= other.y + 0.01
                    || other.bottom() <= r.y + 0.01,
                "{w}x{h} control {i} {r:?} overlaps {other:?}"
            );
        }
    }
}

#[test]
fn first_use_does_not_start_sources_or_persist_trials_and_profiles_are_isolated() {
    let temp = tempfile::tempdir().unwrap();
    let mut options = Options::parse_from(
        ["--device=Desk", "--ratio=1440x1080", "--no-receiver"].map(str::to_owned),
    )
    .unwrap();
    options.directory = Some(temp.path().to_owned());
    let mut model = Model::new(&options);
    assert!(model.guide.is_some() && model.pending_services.is_some());
    assert!(!model.tick());
    model.handle(Action::Change(Change::Weight(300)));
    model.handle(Action::Edit(Field::Ratio));
    model.handle(Action::Type("1872x1404"));
    model.handle(Action::Apply);
    assert_eq!(temp.path().read_dir().unwrap().count(), 0);
    // Avoid starting an OS collector in a unit test.
    model.pending_services = None;
    model.navigate(Nav::Cancel);
    assert_eq!(model.settings.display.font_weight, 400);
    assert_eq!(model.settings.display.mapping, Mapping::Corrected);
    assert_eq!(model.settings.display.display_ratio_w, 1440);
    assert!(model.guide.is_none());
    model.settings.active_source_id = "192.0.2.120".into();
    model.settings.deepseek_api_key = "never-export-this-test-value".into();
    model.open_guide();
    model.handle(Action::Change(Change::Weight(300)));
    model.handle(Action::Change(Change::Stroke(3)));
    model.handle(Action::Change(Change::Text(Antialias::Contrast)));
    model.handle(Action::Change(Change::ClearMinutes(10)));
    model.navigate(Nav::Step(4));
    model.navigate(Nav::Finish(true));
    assert!(model.guide.is_none() && model.panel == Some(Panel::Exported));
    let data = std::fs::read_to_string(model.exported.unwrap()).unwrap();
    assert!(!data.contains("never-export") && !data.contains("192.0.2.120"));
    assert!(data.contains("--weight=300 --stroke=3") && data.contains("--clear-minutes=10"));
    let (saved, warning) = model.file.unwrap().load();
    assert!(warning.is_none());
    assert_eq!(saved.display.font_weight, 400);
    assert_eq!(saved.display.mapping, Mapping::Native);
    assert!(!saved.display.calibrated);
    assert!(saved.profiles["Desk"].calibrated);
    assert_eq!(saved.active_source_id, "192.0.2.120");
    options.setup = true;
    let loaded = Model::new(&options);
    assert_eq!(loaded.settings.display.font_weight, 300);
    assert_eq!(loaded.settings.display.antialias, Antialias::Contrast);
    assert_eq!(loaded.settings.display.stroke_px, 3);
    options.calibrated = true;
    assert_eq!(Model::new(&options).settings.display.font_weight, 400);
    options.device = Some("Other".into());
    options.calibrated = false;
    assert_eq!(Model::new(&options).settings.display.stroke_px, 2);
}

#[test]
fn full_clear_does_not_skip_phases_or_trigger_on_each_tick() {
    let mut m = isolated();
    m.handle(Action::Change(Change::Refresh(Refresh::Flicker)));
    let start = Instant::now();
    m.last_clear = start;
    m.settings.display.anim_config.flicker.cycles = 2;
    m.settings.display.clear_minutes = 1;
    assert!(!m.maybe_clear(start + Duration::from_secs(59)));
    let at = start + Duration::from_secs(60);
    m.open(Panel::Display);
    assert!(!m.maybe_clear(at));
    m.panel = None;
    m.open_guide();
    assert!(!m.maybe_clear(at));
    m.guide = None;
    assert!(m.maybe_clear(at));
    assert_eq!(m.cover(at), Some(0));
    assert_eq!(m.cover(at + Duration::from_millis(299)), Some(0));
    assert_eq!(m.cover(at + Duration::from_secs(2)), Some(0xffffff));
    assert_eq!(m.cover(at + Duration::from_millis(2299)), Some(0xffffff));
    assert_eq!(m.cover(at + Duration::from_millis(2300)), Some(0));
    assert_eq!(m.cover(at + Duration::from_millis(2600)), Some(0xffffff));
    assert_eq!(m.cover(at + Duration::from_millis(2900)), None);
    assert!(!m.maybe_clear(at + Duration::from_secs(3)));
    assert!(m.transition.is_none());
    m.settings.display.clear_minutes = 0;
    m.handle(Action::Change(Change::ClearOnSwitch(false)));
    m.switch(Screen::Clock);
    assert!(m.transition.is_none());
    m.handle(Action::Clear);
    assert_eq!(m.cover(at), Some(0));
}

#[test]
fn temporary_fullscreen_is_restored_only_for_manual_clears() {
    use super::ClearWindow;
    let now = Instant::now();
    let mut state = ClearWindow::default();
    assert!(!state.waiting(now, true));
    assert!(!state.restore());
    state = ClearWindow::Entering(now);
    assert!(state.waiting(now, false));
    assert!(!state.waiting(now + Duration::from_millis(200), true));
    assert!(state.restore());
    assert!(!state.restore());
    state = ClearWindow::Entering(now);
    assert!(!state.waiting(now + Duration::from_secs(3), false));
    assert!(!state.restore());
}

#[test]
fn failed_save_keeps_trials_open_and_cancel_restores_display() {
    let mut m = isolated();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("not-a-directory");
    std::fs::write(&path, b"untouched").unwrap();
    m.file = Some(SettingsFile::new(Some(path.clone())));
    m.open_guide();
    m.handle(Action::Change(Change::Weight(350)));
    m.navigate(Nav::Step(4));
    m.navigate(Nav::Finish(true));
    assert_eq!(m.guide.as_ref().unwrap().step, 4);
    assert!(m.exported.is_none());
    m.navigate(Nav::Cancel);
    assert_eq!(m.settings.display.font_weight, 400);
    assert!(!m.settings.display.calibrated);
    assert_eq!(std::fs::read(path).unwrap(), b"untouched");
}

#[test]
fn guide_clear_timing_uses_per_phase_values_and_limits_cycles() {
    let mut m = isolated();
    m.open_guide();
    m.navigate(Nav::Step(3));
    m.handle(Action::Change(Change::Refresh(Refresh::Flicker)));
    for (field, input, valid) in [
        (Field::HoldMillis, "120", false),
        (Field::HoldMillis, "425", true),
        (Field::Cycles, "4", false),
        (Field::Cycles, "2", true),
        (Field::ClearMinutes, "1441", false),
        (Field::ClearMinutes, "8", true),
    ] {
        m.handle(Action::Edit(field));
        m.handle(Action::Type(input));
        m.handle(Action::Apply);
        assert_eq!(m.editor.is_none(), valid);
    }
    assert_eq!(m.settings.display.clear_minutes, 8);
    assert_eq!(m.settings.display.anim_config.flicker.cycles, 2);
    assert_eq!(m.settings.display.anim_config.flicker.duration, 850);
    m.handle(Action::Clear);
    let now = Instant::now();
    assert_eq!(m.cover(now), Some(0));
    assert_eq!(m.cover(now + Duration::from_millis(424)), Some(0));
    assert_eq!(m.cover(now + Duration::from_millis(425)), Some(0xffffff));
}
