use super::*;
use crate::ui::Transition;

const MODES: [Refresh; 3] = [Refresh::None, Refresh::Stripe, Refresh::Flicker];

#[test]
fn launcher_flags_control_the_effect_and_switch_trigger_separately() {
    for (flag, mode) in [
        ("off", Refresh::None),
        ("stripe", Refresh::Stripe),
        ("full", Refresh::Flicker),
    ] {
        let options = Options::parse_from([
            "--demo".into(),
            format!("--clear={flag}"),
            "--clear-on-switch=off".into(),
            "--clear-minutes=5".into(),
        ])
        .unwrap();
        let mut model = Model::new(&options);
        model.switch(Screen::Clock);
        assert_eq!(active(&model), Refresh::None);
        model.handle(Action::Clear);
        assert_eq!(active(&model), mode);
        model.transition = None;
        model.maybe_clear(model.last_clear + Duration::from_secs(300));
        assert_eq!(active(&model), mode);
    }
    assert!(Options::parse_from(["--clear-on-switch=wrong".into()]).is_err());
}

fn active(model: &Model) -> Refresh {
    match model.transition {
        None => Refresh::None,
        Some(Transition::Stripe { .. }) => Refresh::Stripe,
        Some(Transition::Full { .. }) => Refresh::Flicker,
    }
}

#[test]
fn manual_switch_timer_and_guide_use_one_mode() {
    for mode in MODES {
        for on_switch in [true, false] {
            let mut m = isolated();
            m.handle(Action::Change(Change::Refresh(mode)));
            m.handle(Action::Change(Change::ClearOnSwitch(on_switch)));
            m.handle(Action::Change(Change::ClearMinutes(1)));
            let switched = if on_switch { mode } else { Refresh::None };
            m.handle(Action::Clear);
            assert_eq!(active(&m), mode);
            m.transition = None;
            m.handle(Action::Screen(Screen::Clock));
            assert_eq!(active(&m), switched);
            m.transition = None;
            m.open(Panel::Refresh);
            m.handle(Action::Clear);
            assert_eq!(active(&m), mode);
            m.transition = None;
            m.handle(Action::Close);
            assert_eq!(active(&m), switched);
            m.transition = None;
            m.open_guide();
            for step in [3, 4] {
                m.navigate(Nav::Step(step));
                m.handle(Action::Clear);
                assert_eq!(active(&m), mode);
                m.transition = None;
            }
            m.navigate(Nav::Finish(false));
            assert_eq!(active(&m), switched);
            m.transition = None;
            assert_eq!(
                m.maybe_clear(m.last_clear + Duration::from_secs(60)),
                mode != Refresh::None
            );
            assert_eq!(active(&m), mode);
        }
    }
}

#[test]
fn stripe_starts_at_first_render_then_resets_the_periodic_timer() {
    let mut m = isolated();
    m.handle(Action::Change(Change::Refresh(Refresh::Stripe)));
    m.handle(Action::Change(Change::ClearMinutes(1)));
    let due = m.last_clear + Duration::from_secs(60);
    assert!(m.maybe_clear(due));
    let map = Projection::display(1280., 720., 1., &m.settings);
    let first = due + Duration::from_secs(3);
    let mut page = m.page(map, (1280, 720));
    for ms in [0, 300, 799, 800] {
        let now = first + Duration::from_millis(ms);
        assert_eq!(m.cover(now), None);
        assert_eq!(m.stripe_frame(&mut page, now, 1280.).is_some(), ms < 800);
    }
    assert_eq!(active(&m), Refresh::None);
    let end = first + Duration::from_millis(800);
    assert!(!m.maybe_clear(end + Duration::from_secs(59)));
    assert!(m.maybe_clear(end + Duration::from_secs(60)));
    assert_eq!(active(&m), Refresh::Stripe);
}

#[test]
fn named_device_keeps_mode_even_after_postponing_setup() {
    let temp = tempfile::tempdir().unwrap();
    let mut options =
        Options::parse_from(["--device=Desk", "--clear=full", "--no-receiver"].map(str::to_owned))
            .unwrap();
    options.directory = Some(temp.path().to_owned());
    let mut m = Model::new(&options);
    assert_eq!(m.settings.display.anim_type, Refresh::Flicker);
    assert!(m.guide.is_some());
    m.pending_services = None;
    m.navigate(Nav::Cancel);
    for mode in [Refresh::None, Refresh::Stripe] {
        m.handle(Action::Change(Change::Refresh(mode)));
        m.handle(Action::Change(Change::ClearOnSwitch(false)));
        let reopened = Model::new(&options);
        assert_eq!(reopened.settings.display.anim_type, mode);
        assert!(!reopened.settings.display.clear_on_switch);
        assert!(reopened.guide.is_some());
    }
}

#[test]
fn off_hides_preview_and_only_relevant_inputs_are_shown() {
    let mut m = isolated();
    for mode in MODES {
        m.handle(Action::Change(Change::Refresh(mode)));
        m.open(Panel::Refresh);
        for setup in [false, true] {
            if setup {
                m.navigate(Nav::ClearSettings);
            }
            let map = Projection::display(1024., 768., 1., &m.settings);
            check_controls(&m, map, 1024, 768);
            let sheet = m.page(map, (1024, 768));
            let has = |f: fn(&Action) -> bool| sheet.controls.iter().any(|(_, a)| f(a));
            assert_eq!(has(|a| matches!(a, Action::Clear)), mode != Refresh::None);
            assert_eq!(
                has(|a| matches!(a, Action::Edit(Field::StripeDuration))),
                mode == Refresh::Stripe
            );
            assert_eq!(
                has(|a| matches!(a, Action::Edit(Field::Cycles))),
                mode == Refresh::Flicker
            );
            assert_eq!(
                has(|a| matches!(a, Action::Change(Change::ClearMinutes(_)))),
                mode != Refresh::None
            );
        }
        m.navigate(Nav::Cancel);
    }
}
