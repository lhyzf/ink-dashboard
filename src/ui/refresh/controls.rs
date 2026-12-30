use super::Sheet;
use crate::{
    config::{DisplaySettings, Refresh},
    ui::{
        Action,
        actions::Change,
        edit::Field,
        geometry::Rect,
        paint::{Align::*, Face::*},
    },
};

impl Refresh {
    pub(in crate::ui) fn preview_label(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Stripe => Some("试扫条纹  F"),
            Self::Flicker => Some("试清黑白  F"),
        }
    }

    pub(in crate::ui) fn hint(self) -> &'static str {
        match self {
            Self::None => "关闭后，按 F、切换界面和定时任务都不会清屏。",
            Self::Stripe => "黑白条纹从左向右扫过窗口。可调整扫过时间、条纹总宽度和组数。",
            Self::Flicker => "试清时先全黑，再全白，最后恢复画面。对闪烁敏感时请关闭。",
        }
    }
}

fn row(page: &mut Sheet, area: Rect, index: u32, title: &str) -> Rect {
    let r = area.row(index as f32 * 65., 49.);
    page.label(r.col(0., 133.), title, 22., Bold, Left);
    r.col(142., r.w - 142.)
}

impl Sheet {
    /// Keep the real settings panel and the preflight guide in sync.
    pub(in crate::ui) fn clear_controls(&mut self, area: Rect, d: &DisplaySettings) {
        let modes = row(self, area, 0, "清屏方式");
        for (i, (name, mode)) in [
            ("关闭", Refresh::None),
            ("条纹扫屏", Refresh::Stripe),
            ("全屏黑白", Refresh::Flicker),
        ]
        .into_iter()
        .enumerate()
        {
            self.button(
                modes.split(i, 3, 12.),
                name,
                d.anim_type == mode,
                Action::Change(Change::Refresh(mode)),
            );
        }

        let Some(preview) = d.anim_type.preview_label() else {
            self.label(area.row(84., 58.), "清屏已关闭", 30., Bold, Center);
            self.label(
                area.row(150., 39.),
                "如需只手动清屏，请先选择效果，再关闭切屏和定时触发。",
                21.,
                Medium,
                Center,
            );
            return;
        };

        let full = &d.anim_config.flicker;
        let stripe = &d.anim_config.stripe;
        if d.anim_type == Refresh::Stripe {
            let controls = row(self, area, 1, "条纹参数");
            for (i, (label, field)) in [
                (
                    format!("时长 {} ms", stripe.duration),
                    Field::StripeDuration,
                ),
                (format!("总宽 {}", stripe.bar_width), Field::BarWidth),
                (format!("{} 组", stripe.stripe_repeats), Field::Repeats),
            ]
            .into_iter()
            .enumerate()
            {
                self.button(controls.split(i, 3, 12.), label, false, Action::Edit(field));
            }
        } else {
            let timings = row(self, area, 1, "黑白各停留");
            let times = [150, 300, 500, 800];
            for (i, n) in times.into_iter().enumerate() {
                self.button(
                    timings.split(i, 5, 8.),
                    format!("{n} ms"),
                    full.duration == 2 * n,
                    Action::Change(Change::ClearMs(2 * n)),
                );
            }
            let other = !times.iter().any(|n| full.duration == 2 * n);
            self.button(
                timings.split(4, 5, 8.),
                if other {
                    format!("{} ms", full.duration as f32 / 2.)
                } else {
                    "自定".into()
                },
                other,
                Action::Edit(Field::HoldMillis),
            );
        }
        let periods = row(self, area, 2, "定时清屏");
        let minutes = [0, 1, 5, 10, 30];
        for (i, n) in minutes.into_iter().enumerate() {
            self.button(
                periods.split(i, 6, 8.),
                if n == 0 {
                    "关闭".into()
                } else {
                    format!("{n} 分")
                },
                n == d.clear_minutes,
                Action::Change(Change::ClearMinutes(n)),
            );
        }
        let custom = !minutes.contains(&d.clear_minutes);
        self.button(
            periods.split(5, 6, 8.),
            if custom {
                format!("{} 分", d.clear_minutes)
            } else {
                "自定".into()
            },
            custom,
            Action::Edit(Field::ClearMinutes),
        );

        let switches = row(self, area, 3, "切换界面");
        let count = if d.anim_type == Refresh::Flicker {
            4
        } else {
            3
        };
        for (i, (title, enabled)) in [("不清屏", false), ("清屏", true)].into_iter().enumerate()
        {
            self.button(
                switches.split(i, count, 10.),
                title,
                enabled == d.clear_on_switch,
                Action::Change(Change::ClearOnSwitch(enabled)),
            );
        }
        if d.anim_type == Refresh::Flicker {
            self.button(
                switches.split(2, count, 10.),
                format!("执行 {} 轮", full.cycles),
                false,
                Action::Edit(Field::Cycles),
            );
        }
        self.button(
            switches.split(count - 1, count, 10.),
            preview,
            false,
            Action::Clear,
        );
    }
}
