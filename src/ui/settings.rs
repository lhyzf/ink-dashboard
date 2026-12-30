mod layout;
mod lists;

use super::{
    Action, Model, Nav, Panel,
    actions::Change,
    edit::Field,
    geometry::{Rect, rect},
    icons::Icon,
    paint::{Align::*, Face::*, Sheet},
};
use crate::config::{Antialias, Mapping, Refresh, Screen};

const TABS: [(Panel, &str); 6] = [
    (Panel::Display, "显示"),
    (Panel::Layout, "布局"),
    (Panel::Sources, "数据源"),
    (Panel::Schedule, "定时"),
    (Panel::Refresh, "清屏"),
    (Panel::Account, "峰谷与余额"),
];

fn fields(page: &mut Sheet, area: Rect, row: usize, name: &str) -> Rect {
    let row = area.row(row as f32 * 69., 51.);
    let label_w = if row.w > 850. { 193. } else { 135. };
    page.label(row.col(0., label_w - 12.), name, 24., Bold, Left);
    row.col(label_w, row.w - label_w)
}

fn choices<const N: usize>(page: &mut Sheet, area: Rect, options: [(&str, bool, Change); N]) {
    for (i, (label, selected, change)) in options.into_iter().enumerate() {
        page.button(
            area.split(i, N, 10.),
            label,
            selected,
            Action::Change(change),
        );
    }
}

fn pagination(
    page: &mut Sheet,
    area: Rect,
    offset: usize,
    count: usize,
    size: usize,
) -> std::ops::Range<usize> {
    let pages = count.div_ceil(size).max(1);
    let current = offset.min(pages - 1);
    if pages > 1 {
        let row = area.row(area.h - 48., 46.);
        page.label(
            row,
            format!("{} / {pages}", current + 1),
            22.,
            Medium,
            Center,
        );
        page.button(
            row.col(0., 135.),
            "上一页",
            false,
            Action::Page((current + pages - 1) % pages),
        );
        page.button(
            row.col(row.w - 135., 135.),
            "下一页",
            false,
            Action::Page((current + 1) % pages),
        );
    }
    current * size..((current + 1) * size).min(count)
}

impl Model {
    pub(super) fn settings_page(&self, page: &mut Sheet, panel: Panel, signal: (u32, u32)) {
        let paper = page.map.paper;
        let width = (paper.w - 56.).min(1160.);
        let card = rect(paper.cx() - width / 2., paper.cy() - 336., width, 672.);
        let head = card.row(0., 51.);
        page.icon(head.col(0., 42.), Icon::Brand);
        page.label(head.col(58., 115.), "设置", 32., Bold, Left);
        if self.demo {
            page.label(
                head.col(157., head.w - 335.),
                "演示模式 · 不保存设置",
                21.,
                Medium,
                Right,
            );
        } else {
            page.button(
                head.col(head.w - 378., 212.),
                "打开配置文件夹",
                false,
                Action::OpenDirectory,
            );
        }
        page.button(head.col(head.w - 147., 147.), "完成", true, Action::Close);
        let tabs = card.row(80., 54.);
        let active = match panel {
            Panel::Metric(_) | Panel::Target(_) | Panel::ConfirmChart => Panel::Layout,
            Panel::ConfirmKey => Panel::Account,
            _ => panel,
        };
        for (i, (target, label)) in TABS.into_iter().enumerate() {
            let tab = tabs.split(i, TABS.len(), 0.);
            page.label(
                tab,
                label,
                24.,
                if target == active { Bold } else { Medium },
                Center,
            );
            if active == target {
                page.ink(tab.row(tab.h - 5., 5.));
            }
            page.hit(tab, Action::Panel(target));
        }
        page.rule(tabs.row(tabs.h - 1., 1.));
        let area = card.row(164., 460.);
        let hint = match panel {
            Panel::Display => self.display_page(page, area, signal),
            Panel::Layout => self.layout_page(page, area),
            Panel::Sources => self.sources_page(page, area),
            Panel::Schedule => self.periods_page(page, area, false),
            Panel::Refresh => self.refresh_page(page, area),
            Panel::Account => self.periods_page(page, area, true),
            Panel::Target(i) => self.target_page(page, area, i),
            Panel::Metric(i) => self.metric_page(page, area, i),
            Panel::ConfirmChart => {
                self.confirm(page, area, "切换为图表将只保留第一项", Change::Chart(true))
            }
            Panel::ConfirmKey => self.confirm(
                page,
                area,
                "移除本机保存的 DeepSeek 密钥？",
                Change::ForgetKey,
            ),
            Panel::Calibration | Panel::Motion | Panel::Exported => unreachable!(),
        };
        let footer = card.row(636., 36.);
        page.rule(footer.row(-4., 1.5));
        let back = matches!(panel, Panel::Metric(_) | Panel::Target(_));
        page.label(
            footer.col(0., footer.w - 124.),
            self.notice.unwrap_or(&hint),
            20.,
            Medium,
            Left,
        );
        page.label(
            footer.col(footer.w - 127., 127.),
            if back { "Esc  返回" } else { "Esc  关闭" },
            20.,
            Medium,
            Right,
        );
        page.hit(footer.col(footer.w - 127., 127.), Action::Back);
    }

    fn display_page(&self, page: &mut Sheet, area: Rect, signal: (u32, u32)) -> String {
        let s = &self.settings;
        let modes = fields(page, area, 0, "显示方式");
        let selections = if s.display.has_resolution() {
            modes.col(0., (modes.w + 10.) * 0.75 - 10.)
        } else {
            modes
        };
        choices(
            page,
            selections,
            [
                (
                    "跟随窗口",
                    s.display.mapping == Mapping::Native,
                    Change::Mapping(Mapping::Native),
                ),
                (
                    "等比留白",
                    s.display.mapping == Mapping::Fit,
                    Change::Mapping(Mapping::Fit),
                ),
                (
                    "整屏校正",
                    s.display.mapping == Mapping::Corrected,
                    Change::Mapping(Mapping::Corrected),
                ),
            ],
        );
        if s.display.has_resolution() {
            page.button(
                modes.split(3, 4, 10.),
                "点对点居中",
                s.display.mapping == Mapping::Pixel,
                Action::Change(Change::Mapping(Mapping::Pixel)),
            );
        }
        let presets = fields(page, area, 1, "目标面板");
        let profile = (s.display.display_ratio_w, s.display.display_ratio_h);
        let sizes = [(16, 9), (2, 1), (4, 3), (3, 2), (3, 4)];
        for (i, (w, h)) in sizes.into_iter().enumerate() {
            page.button(
                presets.split(i, sizes.len(), 10.),
                format!("{w}:{h}"),
                profile == (w, h) && s.display.mapping != Mapping::Native,
                Action::Change(Change::Ratio(w, h)),
            );
        }
        let custom = fields(page, area, 2, "设备与校准");
        let (w, h) = profile;
        let ratio = if w.min(h) >= 240 {
            format!("{w} × {h}")
        } else {
            format!("{w} : {h}")
        };
        page.button(
            custom.split(0, 3, 10.),
            "校准向导  G",
            false,
            Action::Guide(Nav::Open),
        );
        page.button(
            custom.split(1, 3, 10.),
            if custom.w > 700. {
                format!("自定义  {ratio}")
            } else {
                ratio
            },
            false,
            Action::Edit(Field::Ratio),
        );
        page.button(
            custom.split(2, 3, 10.),
            "查看校准图",
            false,
            Action::Panel(Panel::Calibration),
        );
        let text = fields(page, area, 3, "文字与线条");
        choices(
            page,
            text,
            [
                (
                    "灰阶抗锯齿",
                    s.display.antialias == Antialias::Gray,
                    Change::Text(Antialias::Gray),
                ),
                (
                    "增强灰阶",
                    s.display.antialias == Antialias::Contrast,
                    Change::Text(Antialias::Contrast),
                ),
                (
                    "纯黑白",
                    s.display.antialias == Antialias::Mono,
                    Change::Text(Antialias::Mono),
                ),
            ],
        );
        let interval = fields(page, area, 4, "数据刷新");
        for (i, n) in [1, 5, 10, 30].into_iter().enumerate() {
            page.button(
                interval.split(i, 5, 10.),
                format!("{n} 秒"),
                s.display.refresh_seconds == n,
                Action::Change(Change::Interval(n)),
            );
        }
        let custom_interval = ![1, 5, 10, 30].contains(&s.display.refresh_seconds);
        page.button(
            interval.split(4, 5, 10.),
            if custom_interval {
                format!("{} 秒", s.display.refresh_seconds)
            } else {
                "自定义".into()
            },
            custom_interval,
            Action::Edit(Field::RefreshSeconds),
        );
        let seconds = fields(page, area, 5, "时钟与图表");
        choices(
            page,
            seconds.split(0, 2, 30.),
            [
                ("分钟", !s.display.show_seconds, Change::Seconds(false)),
                ("秒", s.display.show_seconds, Change::Seconds(true)),
            ],
        );
        choices(
            page,
            seconds.split(1, 2, 30.),
            [
                (
                    "静态图表",
                    !s.display.smooth_charts,
                    Change::SmoothCharts(false),
                ),
                (
                    "流畅图表",
                    s.display.smooth_charts,
                    Change::SmoothCharts(true),
                ),
            ],
        );
        let detail = match s.display.mapping {
            Mapping::Native => "按当前窗口排版，面板原生分辨率下推荐".to_string(),
            Mapping::Fit => "保持面板比例，空白区域留白".to_string(),
            Mapping::Pixel if signal == profile => {
                "点对点居中，不放大画面。适用于控制器裁切信号四周的情况。".into()
            }
            Mapping::Pixel => "当前窗口小于目标分辨率，正在等比预览。请按 F11 全屏。".into(),
            Mapping::Corrected => format!(
                "信号横向预缩放 {:.2}%   ·   请在目标屏幕按 F11 全屏",
                100. * page.map.sx / page.map.sy
            ),
        };
        page.label(area.row(410., 40.), detail, 22., Medium, Left);
        format!(
            "{}   ·   字重 {}   ·   线宽 {} px   ·   按 G 调整",
            self.device.as_deref().unwrap_or("默认显示"),
            s.display.font_weight,
            s.display.stroke_px
        )
    }

    fn refresh_page(&self, page: &mut Sheet, area: Rect) -> String {
        let d = &self.settings.display;
        page.clear_controls(area, d);
        page.rule(area.row(271., 1.5));
        page.label(area.row(288., 50.), d.anim_type.hint(), 22., Medium, Left);
        let row = area.row(363., 56.);
        page.button(
            row.col(0., 218.),
            "打开校准向导",
            false,
            Action::Guide(Nav::ClearSettings),
        );
        let help = match d.anim_type {
            Refresh::Stripe => "条纹总宽度按 1280 像素宽的窗口折算",
            Refresh::Flicker => "手动试清时临时全屏，结束后恢复窗口",
            Refresh::None => "切换清屏方式会保留各自的参数",
        };
        page.label(row.col(237., row.w - 237.), help, 20., Medium, Right);
        if d.anim_type == Refresh::None {
            "已暂停所有清屏操作".into()
        } else {
            "按 F 试清，按 Esc 中止。定时清屏只在仪表盘和时钟运行。".into()
        }
    }

    fn confirm(&self, page: &mut Sheet, area: Rect, message: &str, change: Change) -> String {
        page.label(area.row(90., 70.), message, 32., Bold, Center);
        let row = area.row(220., 60.);
        page.button(row.split(0, 2, 14.), "取消", false, Action::Back);
        page.button(row.split(1, 2, 14.), "确认", true, Action::Change(change));
        String::new()
    }
}
