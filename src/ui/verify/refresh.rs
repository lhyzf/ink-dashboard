use super::{Check, Transition};
use std::time::{Duration, Instant};

impl Check<'_> {
    pub(super) fn check_disabled(&mut self, name: &str) {
        let baseline = self.capture(name);
        self.key("f");
        self.inspect(|v| assert!(v.model.transition.is_none()));
        let after = self.capture(&format!("{name}-after-f"));
        assert!(
            baseline == after,
            "disabled clearing changed pixels in {name}"
        );
    }

    pub(super) fn assert_stripe_mode(&self) {
        self.inspect(|v| {
            assert!(matches!(
                v.model.transition,
                Some(Transition::Stripe { .. })
            ));
            assert!(matches!(v.clear_window, crate::ui::ClearWindow::Unchanged));
        });
    }

    /// Put the real GPUI window near 30% and 70% of the sweep, with generous
    /// headroom for rendering. The top and bottom margins should carry the
    /// same four moving black bands, even with centered pixel mapping.
    pub(super) fn check_moving_stripes(&mut self, name: &str) {
        self.assert_stripe_mode();
        let duration = self
            .handle
            .update(self.cx, |view, _, _| {
                std::mem::replace(
                    &mut view.model.settings.display.anim_config.stripe.duration,
                    10000,
                )
            })
            .unwrap();
        let mut starts = Vec::new();
        for elapsed in [3, 7] {
            self.handle
                .update(self.cx, |view, _, cx| {
                    let Some(Transition::Stripe { started, .. }) = &mut view.model.transition
                    else {
                        panic!("stripe ended early")
                    };
                    *started = Some(Instant::now() - Duration::from_secs(elapsed));
                    cx.notify();
                })
                .unwrap();
            let frame = self.capture(&format!("{name}-{elapsed}"));
            let black = |y: u32| {
                (0..frame.width())
                    .filter(|x| frame.get_pixel(*x, y).0 == [0, 0, 0, 255])
                    .collect::<Vec<_>>()
            };
            let row = black(0);
            assert_eq!(row, black(frame.height() - 1));
            assert!(
                (296..=304).contains(&row.len()),
                "wrong black coverage for {name}: {}",
                row.len()
            );
            assert_eq!(
                row.windows(2).filter(|pair| pair[1] > pair[0] + 1).count(),
                3
            );
            for x in row.iter().step_by(20) {
                assert!((0..frame.height()).all(|y| frame.get_pixel(*x, y)[0] == 0));
            }
            starts.push(row[0]);
        }
        assert!(
            starts[0] < 400 && starts[1] > 1100,
            "striped band did not move in {name}"
        );
        self.key("escape");
        self.handle
            .update(self.cx, |view, _, _| {
                assert!(view.model.transition.is_none());
                view.model.settings.display.anim_config.stripe.duration = duration;
            })
            .unwrap();
        println!(
            "{name} verified four moving bands from x={} to x={}",
            starts[0], starts[1]
        );
    }
}
