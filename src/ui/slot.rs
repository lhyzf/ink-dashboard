use super::{
    Action, Model,
    geometry::{Rect, rect},
    icons::Icon,
    paint::{Align::*, Face::*, Sheet},
};
use crate::{
    config::Kind,
    metrics::{POINTS, Reading},
};

impl Model {
    pub fn slot(&self, page: &mut Sheet, index: usize, area: Rect) {
        let slot = &self.settings.layout().slots[index];
        if slot.modules.is_empty() {
            let add = rect(area.cx() - 102., area.cy() - 26., 204., 52.);
            page.button(add, "+  添加监控项", false, Action::EditSlot(index));
        } else if slot.chart() {
            let module = &slot.modules[0];
            let (history, offset) = self
                .slide
                .as_ref()
                .map_or((&self.history, 0.), |slide| (&slide.history, slide.offset));
            chart(page, area, module.kind, &history.read(module), offset);
            page.hit(area, Action::EditSlot(index));
        } else {
            let count = slot.modules.len();
            let capacity = if count > 2 {
                ((area.h - 38.) / 92.).floor().max(1.) as usize
            } else {
                count
            };
            let pages = count.div_ceil(capacity);
            let current = self.slot_pages[index] % pages;
            let h = (area.h - if pages > 1 { 42. } else { 0. }) / capacity.min(count) as f32;
            for (i, module) in slot
                .modules
                .iter()
                .skip(current * capacity)
                .take(capacity)
                .enumerate()
            {
                let row = area.row(i as f32 * h, h);
                let readout = self.history.read(module);
                if h > 185. {
                    expanded(page, row, module.kind, &readout);
                } else {
                    compact(page, row, module.kind, &readout, !module.target.is_empty());
                }
                page.hit(row, Action::EditSlot(index));
            }
            if pages > 1 {
                let next = area.row(area.h - 38., 38.);
                page.label(
                    next,
                    format!("{}/{}   下一页  ›", current + 1, pages),
                    20.,
                    Bold,
                    Right,
                );
                page.hit(next, Action::NextSlot(index));
            }
        }
    }
}

fn heading(page: &mut Sheet, area: Rect, kind: Kind, size: f32) {
    page.icon(area.col(0., size + 3.), Icon::Monitor(kind));
    page.label(
        area.col(size + 14., area.w - size - 14.),
        kind.label(),
        size,
        Bold,
        Left,
    );
}

fn heading_with_note(page: &mut Sheet, area: Rect, kind: Kind, size: f32, note: &str) {
    heading(page, area.col(0., 119.), kind, size);
    page.label(area.col(122., area.w - 122.), note, 19., Medium, Right);
}

fn percentage(reading: &Reading) -> String {
    reading
        .value
        .map_or_else(|| "—".into(), |v| format!("{v:.0}%"))
}

fn compact(page: &mut Sheet, area: Rect, kind: Kind, reading: &Reading, pinned: bool) {
    let compact = area.w < 420.;
    let size = if compact { 22. } else { 26. };
    let title_w = if compact { 96. } else { 116. };
    let value_w = if compact { 88. } else { 116. };
    let bar_h = (area.h * 0.14).clamp(9., 19.);
    let height = (area.h * 0.45).min(57.);
    let top = (area.h - height - bar_h - 9.) * 0.5;
    let row = area.row(top, height);
    let device = if kind == Kind::Network {
        &reading.detail
    } else {
        &reading.device
    };
    let subtitle = reading
        .pressure
        .as_deref()
        .or_else(|| (pinned && !device.is_empty()).then_some(device.as_str()));
    if let Some(subtitle) = subtitle {
        let title = area.col(0., title_w - 5.);
        heading(page, title.row(top - 8., height * 0.75), kind, size);
        page.label(
            title.row(top + height * 0.65, height * 0.50),
            subtitle,
            17.,
            Medium,
            Left,
        );
    } else {
        heading(page, row.col(0., title_w), kind, size);
    }
    if let Some((down, up)) = &reading.network {
        let rates = area.col(title_w, area.w - title_w);
        speeds(page, rates, down, up, 24.);
        return;
    }
    let detail = row.col(title_w + 3., row.w - title_w - value_w - 8.);
    page.label(
        detail,
        &reading.detail,
        if compact { 20. } else { 25. },
        Medium,
        Center,
    );
    page.label(
        row.col(row.w - value_w, value_w),
        percentage(reading),
        if compact { 30. } else { 39. },
        Digits,
        Right,
    );
    bar(page, area.row(top + height + 9., bar_h), reading.value);
}

fn bar(page: &mut Sheet, area: Rect, percent: Option<f32>) {
    page.frame(area, 2.);
    let Some(percent) = percent else { return };
    page.ink(area.col(0., area.w * percent.clamp(0., 100.) / 100.));
    for n in 1..20 {
        let x = area.w * n as f32 / 20.;
        if x < area.w * percent / 100. {
            page.white(area.col(x - 1., 2.).inset(0., 2.));
        } else if n % 5 == 0 {
            page.rule(area.col(x - 1., 2.));
        }
    }
}

fn expanded(page: &mut Sheet, area: Rect, kind: Kind, reading: &Reading) {
    let h = area.h.min(305.);
    let area = area.row((area.h - h) / 2., h);
    heading_with_note(
        page,
        area.row(0., h * 0.19),
        kind,
        27.,
        reading.pressure.as_deref().unwrap_or_default(),
    );
    if let Some((down, up)) = &reading.network {
        speeds(page, area.row(h * 0.215, h * 0.54), down, up, 40.);
    } else {
        page.label(
            area.row(h * 0.18, h * 0.44),
            percentage(reading),
            h * 0.33,
            Digits,
            Left,
        );
        bar(page, area.row(h * 0.66, h * 0.08), reading.value);
    }
    let detail = if kind == Kind::Disk && !reading.device.is_empty() {
        format!("{}   {}", reading.device, reading.detail)
    } else {
        reading.detail.clone()
    };
    page.label(area.row(h * 0.8, h * 0.19), detail, 23., Medium, Left);
}

fn speeds(page: &mut Sheet, area: Rect, down: &str, up: &str, size: f32) {
    for (i, icon, text) in [(0, Icon::Down, down), (1, Icon::Up, up)] {
        let row = area.row(i as f32 * area.h / 2., area.h / 2.);
        page.icon(row.col(0., size * 0.82), icon);
        page.label(
            row.col(size + 2., row.w - size - 2.),
            text,
            size,
            Digits,
            Left,
        );
    }
}

fn chart(page: &mut Sheet, area: Rect, kind: Kind, reading: &Reading, offset: f32) {
    let narrow = area.w < 340. || area.h < 245.;
    let font = if narrow { 22. } else { 26. };
    let head_h = (area.h * 0.14).clamp(30., 43.);
    heading_with_note(
        page,
        area.row(0., head_h),
        kind,
        font,
        reading.pressure.as_deref().unwrap_or(&reading.device),
    );
    let number_h = (area.h * 0.33).min(108.);
    let number = area.row(head_h, number_h);
    if let Some((down, up)) = &reading.network
        && number.w < 335.
    {
        speeds(page, number, down, up, (number.h * 0.4).min(32.));
    } else if let Some((down, up)) = &reading.network {
        for (i, icon, speed) in [(0, Icon::Down, down), (1, Icon::Up, up)] {
            let cell = number.split(i, 2, 10.);
            let (amount, unit) = speed.split_once(' ').unwrap_or((speed, ""));
            let arrow_w = (cell.w * 0.18).min(29.);
            let label_w = (cell.w * 0.33).min(54.);
            page.icon(cell.col(0., arrow_w), icon);
            page.label(
                cell.col(arrow_w + 1., cell.w - arrow_w - label_w - 5.),
                amount,
                (number_h * 0.49).min(44.),
                Digits,
                Center,
            );
            page.label(cell.col(cell.w - label_w, label_w), unit, 19., Medium, Left);
        }
    } else {
        page.label(number, percentage(reading), number_h * 0.79, Digits, Left);
    }
    let caption_h = if narrow { 30. } else { 36. };
    let caption = area.row(area.h - caption_h, caption_h);
    page.label(
        caption,
        &reading.detail,
        if narrow { 19. } else { 22. },
        Medium,
        Left,
    );
    let y = head_h + number_h + 7.;
    let plot = area.row(y, area.h - y - caption_h - 14.).inset(2., 1.);
    if plot.h < 22. {
        return;
    }
    if reading.network.is_some() {
        let unit = (plot.h - 12.) / 2.;
        for (i, series, icon) in [
            (0, &reading.series, Icon::Down),
            (1, &reading.upload, Icon::Up),
        ] {
            let row = plot.row(i as f32 * (unit + 12.), unit);
            page.icon(row.col(0., 21.), icon);
            let graph = row.col(29., row.w - 29.);
            let max = series
                .iter()
                .rev()
                .take(POINTS)
                .flatten()
                .fold(1024_f32, |a, b| a.max(*b));
            plot_series(page, graph, series, max, offset);
        }
    } else {
        for y in [plot.y, plot.cy()] {
            let count = (plot.w / 13.).floor() as usize;
            for i in 0..count {
                page.ink(rect(plot.x + i as f32 * plot.w / count as f32, y, 4., 1.6));
            }
        }
        plot_series(page, plot, &reading.series, 100., offset);
    }
}

fn plot_series(page: &mut Sheet, area: Rect, samples: &[Option<f32>], max: f32, offset: f32) {
    page.rule(area.row(area.h - 1., 2.));
    if samples.is_empty() {
        return;
    }
    let dx = area.w / (POINTS - 1) as f32;
    let mut segment = Vec::new();
    let end = (samples.len() - 1) as f32 - offset;
    let start = (end - (POINTS - 1) as f32).max(0.);
    // Clip both moving edges to the plot. Only the geometry is interpolated.
    for i in start.floor() as usize..=end.ceil() as usize {
        let at = (i as f32).clamp(start, end);
        if let Some(value) = sample_at(samples, at) {
            let x = area.right() - (end - at) * dx;
            let y = area.bottom() - (value / max).clamp(0., 1.) * area.h;
            segment.push((x, y));
            if at == end {
                page.ink(rect(x - 4., y - 4., 8., 8.));
            }
        } else if !segment.is_empty() {
            page.line(std::mem::take(&mut segment), 3.5);
        }
    }
    if segment.len() > 1 {
        page.line(segment, 3.5);
    }
}

fn sample_at(samples: &[Option<f32>], at: f32) -> Option<f32> {
    let left = samples[at.floor() as usize]?;
    let right = samples[at.ceil() as usize]?;
    Some(left + (right - left) * at.fract())
}

#[test]
fn moving_chart_edges_stop_at_missing_readings() {
    let values = [Some(10.), Some(30.), None, Some(0.)];
    assert_eq!(sample_at(&values, 0.5), Some(20.));
    assert_eq!(sample_at(&values, 1.), Some(30.));
    assert_eq!(sample_at(&values, 1.1), None);
    assert_eq!(sample_at(&values, 2.9), None);
}
