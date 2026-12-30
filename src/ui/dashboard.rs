use super::{
    Action, Model, Panel,
    geometry::{Rect, rect},
    icons::Icon,
    paint::{Align::*, Face::*, Sheet},
};
use crate::config::{LOCAL, Mapping, Refresh, Screen};
use chrono::Datelike;

impl Model {
    pub fn board(&self, page: &mut Sheet) {
        let paper = page.map.paper;
        let margin = if paper.w < 960. { 24. } else { 36. };
        let content = paper.inset(margin, 22.);
        self.header(page, content.row(0., 58.));
        let body = content.row(60., content.h - 60.);
        if self.age >= 10 {
            self.offline(page, body);
            return;
        }
        let ratio = paper.w / paper.h;
        if (1.27..=2.3).contains(&ratio) {
            let split = body.h * 0.49;
            let rule = body.w * 0.535;
            let row = body.row(0., split);
            self.time_block(page, row.col(0., rule - 26.).inset(0., 12.), false);
            page.rule(rect(row.x + rule, row.y + 24., 2., row.h - 48.));
            self.slot(
                page,
                0,
                row.col(rule + 30., row.w - rule - 30.).inset(0., 15.),
            );
            page.rule(body.row(split, 3.));
            let bottom = body.row(split + 25., body.h - split - 25.);
            for i in 0..3 {
                let area = bottom.split(i, 3, 48.);
                self.slot(page, i + 1, area);
                if i > 0 {
                    page.rule(rect(area.x - 25., area.y, 2., area.h));
                }
            }
        } else if ratio > 2.3 {
            let split = body.w * 0.38;
            self.time_block(page, body.col(0., split - 24.), false);
            page.rule(rect(body.x + split, body.y + 24., 2., body.h - 24.));
            self.grid(
                page,
                body.col(split + 24., body.w - split - 24.)
                    .row(22., body.h - 22.),
            );
        } else {
            let clock_h = (body.h * 0.315).clamp(182., 355.);
            self.time_block(page, body.row(4., clock_h - 12.), false);
            page.rule(body.row(clock_h, 3.));
            let area = body.row(clock_h + 22., body.h - clock_h - 22.);
            if ratio < 0.54 {
                let h = (area.h + 40.) / 4.;
                for i in 0..4 {
                    let panel = area.row(h * i as f32, h - 40.);
                    if i > 0 {
                        page.rule(panel.row(-21., 2.));
                    }
                    self.slot(page, i, panel);
                }
            } else {
                self.grid(page, area);
            }
        }
    }

    fn grid(&self, page: &mut Sheet, area: Rect) {
        page.rule(rect(area.cx() - 1., area.y, 2., area.h));
        page.rule(rect(area.x, area.cy() - 1., area.w, 2.));
        let row_height = (area.h - 40.) / 2.;
        for i in 0..4 {
            let slot = area
                .row((i / 2) as f32 * (row_height + 40.), row_height)
                .split(i % 2, 2, 38.);
            self.slot(page, i, slot);
        }
    }

    fn header(&self, page: &mut Sheet, area: Rect) {
        let narrow = area.w < 900.;
        let bar = area.row(0., 40.);
        page.icon(bar.col(0., 40.), Icon::Brand);
        let word = if narrow { "INK" } else { "Ink Dashboard" };
        let name_w = if narrow { 58. } else { 218. };
        page.label(bar.col(53., name_w), word, 30., Bold, Left);
        let offset = 53. + name_w + 15.;
        page.rule(bar.col(offset, 2.).inset(0., 4.));
        let controls_w = if narrow { 329. } else { 392. };
        let source = bar.col(
            offset + 24.,
            (bar.w - offset - 24. - controls_w - 12.).min(540.),
        );
        let state = if self.age >= 10 {
            "离线"
        } else if self.history.latest().is_none() {
            "连接中"
        } else if self.age > 5 {
            "延迟"
        } else if self.demo {
            "演示"
        } else {
            "在线"
        };
        let name = if self.settings.active_source_id == LOCAL {
            "本地"
        } else {
            &self.settings.active_source_name
        };
        let tag = source
            .col(0., if state == "连接中" { 80. } else { 60. })
            .inset(0., 4.);
        if self.age < 6 && self.history.latest().is_some() {
            page.ink(tag);
            page.label(tag, state, 20., Reverse, Center);
        } else {
            page.frame(tag, 2.);
            page.label(tag, state, 20., Bold, Center);
        }
        let name_width = (source.w - tag.w - 42.).min(18. + name.chars().count() as f32 * 23.);
        page.label(source.col(tag.w + 14., name_width), name, 23., Medium, Left);
        page.icon(source.col(tag.w + name_width + 14., 24.), Icon::Chevron);
        page.hit(source.inset(0., -6.), Action::Panel(Panel::Sources));

        let buttons = bar.col(bar.w - controls_w, controls_w);
        let width = (controls_w - 50.) / 3.;
        for (i, icon, title, action) in [
            (0, Icon::Clock, "时钟", Action::Screen(Screen::Clock)),
            (
                1,
                Icon::Clear,
                "清屏",
                if self.settings.display.anim_type == Refresh::None {
                    Action::Panel(Panel::Refresh)
                } else {
                    Action::Clear
                },
            ),
            (2, Icon::Settings, "设置", Action::Panel(Panel::Display)),
        ] {
            let button = buttons.col(i as f32 * width, width);
            page.icon(button.col(4., 27.), icon);
            page.label(button.col(40., width - 43.), title, 23., Medium, Left);
            page.hit(button.inset(0., -6.), action);
        }
        let expand = buttons.col(buttons.w - 46., 46.);
        page.icon(expand.col(14., 32.), Icon::Expand);
        page.hit(expand.inset(0., -6.), Action::Fullscreen);
        page.rule(area.row(area.h - 3., 3.));
    }

    pub fn clock(&self, page: &mut Sheet) {
        let content = page.map.paper.inset(34., 34.);
        self.time_block(page, content, true);
    }

    fn time_block(&self, page: &mut Sheet, area: Rect, standalone: bool) {
        let seconds = self.settings.display.show_seconds;
        let format = if seconds { "%H:%M:%S" } else { "%H:%M" };
        let time = self.now.format(format).to_string();
        let weekday = [
            "星期一",
            "星期二",
            "星期三",
            "星期四",
            "星期五",
            "星期六",
            "星期日",
        ][self.now.weekday().num_days_from_monday() as usize];
        let peak = if self.settings.peak_at(self.now) {
            "峰时"
        } else {
            "谷时"
        };
        let large = standalone && area.w > 900.;
        let has_balance = !self.balance.text.is_empty();
        let date_size = if large {
            49.
        } else if area.h < 220. {
            27.
        } else {
            31.
        };
        let date_height = date_size * 1.6;
        let gap = if standalone { 22. } else { 4. };
        let time_size = (area.w / if seconds { 4.02 } else { 2.56 })
            .min((area.h - date_height - gap) * 0.97)
            .min(if standalone { 508. } else { 315. });
        let time_h = time_size * 1.02;
        let top = (area.h - time_h - date_height - gap) / 2.;
        page.label(
            area.row(top - time_size * 0.06, time_h),
            time,
            time_size,
            Digits,
            Center,
        );
        let row = area.row(top + time_h + gap - 3., date_height);
        let width = ((if has_balance { 23. } else { 14.8 }) * date_size).min(row.w);
        let group = row.col((row.w - width) / 2., width);
        let date = self.now.format("%Y.%m.%d").to_string();
        let base = width / if has_balance { 23. } else { 14.8 };
        page.label(group.col(0., base * 5.85), date, date_size, Bold, Center);
        page.label(
            group.col(6.24 * base, base * 3.42),
            weekday,
            date_size,
            Medium,
            Center,
        );
        let tag = group
            .col(10.55 * base, base * 3.05)
            .inset(0., (group.h - 1.4 * base) / 2.);
        page.frame(tag, 2.);
        page.label(tag, peak, base * 0.86, Bold, Center);
        if has_balance {
            page.label(
                group.col(14.0 * base, base * 9.),
                &self.balance.text,
                base * 0.82,
                Medium,
                Right,
            );
        }
        let target = if standalone {
            Screen::Dashboard
        } else {
            Screen::Clock
        };
        page.hit(
            if standalone { page.map.paper } else { area },
            Action::Screen(target),
        );
    }

    fn offline(&self, page: &mut Sheet, area: Rect) {
        let mid = area.cy();
        page.label(
            rect(area.x, mid - 165., area.w, 65.),
            &self.settings.active_source_name,
            38.,
            Medium,
            Center,
        );
        page.label(
            rect(area.x, mid - 95., area.w, 112.),
            "设备离线",
            82.,
            Bold,
            Center,
        );
        page.label(
            rect(area.x, mid + 20., area.w, 54.),
            format!("已 {} 秒未收到数据", self.age),
            29.,
            Medium,
            Center,
        );
        let buttons = rect(area.cx() - 220., mid + 104., 440., 58.);
        page.button(
            buttons.split(0, 2, 18.),
            "选择数据源",
            false,
            Action::Panel(Panel::Sources),
        );
        page.button(
            buttons.split(1, 2, 18.),
            "切回本地",
            true,
            Action::Source(LOCAL.into(), "本地".into()),
        );
    }

    pub fn calibration(&self, page: &mut Sheet, signal: (u32, u32)) {
        let area = page.map.paper;
        page.frame(area.inset(3., 3.), 5.);
        let mode = match self.settings.display.mapping {
            Mapping::Native => "跟随窗口",
            Mapping::Fit => "等比留白",
            Mapping::Corrected => "整屏校正",
            Mapping::Pixel => "点对点居中",
        };
        let ratio = format!(
            "{} × {}",
            self.settings.display.display_ratio_w, self.settings.display.display_ratio_h
        );
        let source = format!("{} × {}", signal.0, signal.1);
        let head = if self.settings.display.mapping == Mapping::Native {
            format!("{mode}   /   {source}")
        } else {
            format!("{mode}   /   {source}  →  {ratio}")
        };
        page.label(area.row(32., 56.).inset(24., 0.), head, 34., Bold, Center);
        let side = (area.h - 292.).min(area.w - 204.).min(600.);
        let square = rect(
            area.cx() - side / 2.,
            area.cy() - side / 2. - 20.,
            side,
            side,
        );
        page.frame(square, 3.);
        page.ellipse(square, 4.);
        page.ink(square.col(side / 2. - 1., 2.));
        page.ink(square.row(side / 2. - 1., 2.));
        for i in [0., 1.] {
            let x = (area.w / 2. - side / 2.) / 2. + i * (area.w + side) / 2.;
            for j in 0..3 {
                let thickness = (j + 1) as f32;
                let y = square.y + (j as f32 + 0.5) * side / 3.;
                for n in -5..=5 {
                    let offset = n as f32 * (thickness + 4.);
                    if i == 0. {
                        page.ink(rect(x + offset, y - 32., thickness, 64.));
                    } else {
                        page.ink(rect(x - 32., y + offset, 64., thickness));
                    }
                }
            }
        }
        page.label(
            area.row(area.h - 128., 44.),
            "检查圆形、正方形与四周黑框是否完整",
            26.,
            Medium,
            Center,
        );
        let buttons = rect(area.cx() - 249., area.h - 73., 498., 48.);
        page.button(
            buttons.split(0, 2, 18.),
            "动态测试  R",
            false,
            Action::Panel(Panel::Motion),
        );
        page.button(
            buttons.split(1, 2, 18.),
            "返回显示设置",
            true,
            Action::Panel(Panel::Display),
        );
    }
}
