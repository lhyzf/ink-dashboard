use crate::{
    config::{Antialias, DisplaySettings, Mapping},
    ui::{
        Action, Sheet,
        actions::Change,
        edit::Field,
        geometry::{Rect, rect},
        paint::{Align::*, Face::*},
    },
};

pub(super) fn mapping(page: &mut Sheet, area: Rect, d: &DisplaySettings, signal: (u32, u32)) {
    page.frame_px(page.map.paper.inset(3., 3.), 3.);
    let wide = area.w >= 880.;
    let left = area.col(0., (area.w * 0.38).min(415.));
    let side = left.w.min(296.) - 12.;
    let square = rect(left.cx() - side * 0.5, left.cy() - side * 0.5, side, side);
    page.frame_px(square, 2.);
    page.ellipse(square.inset(1., 1.), 2.);
    page.rule(square.row(side * 0.5 - 0.5, 1.));
    page.rule(square.col(side * 0.5 - 0.5, 1.));
    let body = area.col(left.w + 32., area.w - left.w - 32.);
    let (w, h) = (d.display_ratio_w, d.display_ratio_h);
    let active = match d.mapping {
        Mapping::Native => "画面比例已与面板一致时使用",
        Mapping::Corrected => "设备将整幅输入压到面板时使用",
        Mapping::Fit => "按目标宽高比排版，四周允许留白",
        Mapping::Pixel => "设备只显示输入画面的中央区域时使用",
    };
    let size = if d.has_resolution() {
        format!("{w} × {h}")
    } else {
        format!("{w} : {h}")
    };
    let status = if wide {
        format!("当前画面   {} × {} px", signal.0, signal.1)
    } else {
        format!("画面   {} × {}", signal.0, signal.1)
    };
    page.label(body.row(0., 42.), status, 24., Bold, Left);
    let panel = body.row(58., 52.);
    page.label(panel.col(0., 108.), "面板目标", 23., Medium, Left);
    page.button(
        panel.col(115., panel.w - 115.),
        format!("{size}   修改"),
        false,
        Action::Edit(Field::Ratio),
    );
    for (i, (mode, title)) in [
        (Mapping::Native, "跟随窗口"),
        (Mapping::Corrected, "整屏校正"),
        (Mapping::Fit, "等比留白"),
        (Mapping::Pixel, "点对点居中"),
    ]
    .into_iter()
    .enumerate()
    {
        let r = body
            .row(133. + (i / 2) as f32 * 65., 54.)
            .split(i % 2, 2, 12.);
        if mode == Mapping::Pixel && !d.has_resolution() {
            page.button(r, "填写分辨率", false, Action::Edit(Field::Ratio));
        } else {
            page.button(
                r,
                title,
                d.mapping == mode,
                Action::Change(Change::Mapping(mode)),
            );
        }
    }
    page.label(body.row(272., 43.), active, 21., Medium, Left);
}

pub(super) fn type_samples(page: &mut Sheet, area: Rect, d: &DisplaySettings) {
    for (i, aa) in [Antialias::Gray, Antialias::Contrast, Antialias::Mono]
        .into_iter()
        .enumerate()
    {
        let tile = area.row(0., 144.).split(i, 3, 18.);
        let style = (aa, d.font_weight);
        page.button(
            tile.row(0., 44.),
            aa.label(),
            aa == d.antialias,
            Action::Change(Change::Text(aa)),
        );
        page.styled_label(tile.row(49., 55.), "08:36:59", 42., Digits, Center, style);
        page.styled_label(
            tile.row(105., 35.),
            "磁盘  65.2%  ·  余量",
            21.,
            Medium,
            Center,
            style,
        );
        page.hit(tile.row(44., 100.), Action::Change(Change::Text(aa)));
    }
    page.rule(area.row(156., 1.5));
    for (i, weight) in DisplaySettings::WEIGHTS.into_iter().enumerate() {
        let tile = area
            .row(178., 142.)
            .split(i, DisplaySettings::WEIGHTS.len(), 12.);
        let style = (d.antialias, weight);
        page.button(
            tile.row(0., 44.),
            format!("{weight}"),
            weight == d.font_weight,
            Action::Change(Change::Weight(weight)),
        );
        page.styled_label(tile.row(53., 47.), "18:08", 36., Digits, Center, style);
        page.styled_label(tile.row(102., 37.), "墨水屏", 24., Medium, Center, style);
        page.hit(tile.row(44., 98.), Action::Change(Change::Weight(weight)));
    }
}

pub(super) fn clearing(page: &mut Sheet, area: Rect, d: &DisplaySettings) {
    page.clear_controls(area, d);
    let r = area.row(263., 49.);
    page.label(r.col(0., 133.), "时钟与图表", 22., Bold, Left);
    let clock = r.col(142., r.w - 142.);
    let buttons = [
        ("分钟", !d.show_seconds, Change::Seconds(false)),
        ("秒", d.show_seconds, Change::Seconds(true)),
        ("静态图表", !d.smooth_charts, Change::SmoothCharts(false)),
        ("流畅图表", d.smooth_charts, Change::SmoothCharts(true)),
    ];
    for (i, (title, active, change)) in buttons.into_iter().enumerate() {
        page.button(clock.split(i, 4, 9.), title, active, Action::Change(change));
    }
}

pub(super) fn frames(page: &mut Sheet, area: Rect, d: &DisplaySettings) {
    for (i, stroke) in [1, 2, 3, 4].into_iter().enumerate() {
        let col = area.split(i, 4, 20.);
        let change = Change::Stroke(stroke);
        page.button(
            col.row(0., 48.),
            format!("{stroke} px"),
            d.stroke_px == stroke,
            Action::Change(change.clone()),
        );
        let width = stroke as f32;
        for (offset, name) in [(82., "设备状态"), (169., "仪表盘")] {
            let frame = col.row(offset, 60.).inset(4., 0.);
            page.frame_px(frame, width);
            page.label(frame, name, 23., Medium, Center);
        }
        let bar = col.row(268., 28.).inset(4., 0.);
        page.frame_px(bar, width);
        page.ink(bar.inset(7., 7.).col(0., (bar.w - 14.) * 0.57));
        page.hit(col.row(48., 272.), Action::Change(change));
    }
}
