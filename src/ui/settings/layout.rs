use super::{Action, Bold, Change, Left, Medium, Model, Panel, Rect, Sheet, pagination};
use crate::{
    config::Kind,
    metrics::{disk_key, disk_label, find_disk, network_label},
    ui::actions::Order,
};

impl Model {
    pub(super) fn layout_page(&self, page: &mut Sheet, area: Rect) -> String {
        let s = &self.settings;
        let index = self.selected_slot;
        let slot = &s.layout().slots[index];
        let custom = s.layouts.contains_key(&s.active_source_id);
        let row = area.row(0., 48.);
        let actions_width = if row.w > 900. { 370. } else { 300. };
        let title = format!(
            "{}   ·   {}",
            s.active_source_name,
            if custom {
                "独立布局"
            } else {
                "共享默认布局"
            }
        );
        page.label(
            row.col(0., row.w - actions_width - 10.),
            title,
            25.,
            Bold,
            Left,
        );
        if custom {
            let actions = row.col(row.w - actions_width, actions_width);
            page.button(
                actions.split(0, 2, 12.),
                "设为共享默认",
                false,
                Action::Change(Change::Template(true)),
            );
            page.button(
                actions.split(1, 2, 12.),
                "恢复默认",
                false,
                Action::Change(Change::Template(false)),
            );
        }
        for (i, item) in s.layout().slots.iter().enumerate() {
            let r = area.row(65., 54.).split(i, 4, 10.);
            let summary = match item.modules.first() {
                None => "空".to_string(),
                Some(_) if item.modules.len() > 1 => format!("{} 项", item.modules.len()),
                Some(m) => m.kind.label().into(),
            };
            page.button(
                r,
                format!("{:02}   {summary}", i + 1),
                index == i,
                Action::EditSlot(i),
            );
        }
        let mode = area.row(141., 49.);
        let is_chart = slot.chart();
        for (i, chart, label) in [(0, true, "图表"), (1, false, "文字")] {
            let action = if chart && slot.modules.len() > 1 {
                Action::Panel(Panel::ConfirmChart)
            } else {
                Action::Change(Change::Chart(chart))
            };
            page.button(
                mode.col(i as f32 * 138., 126.),
                label,
                is_chart == chart,
                action,
            );
        }
        if !is_chart {
            page.button(
                mode.col(mode.w - 185., 185.),
                "+ 添加监控项",
                false,
                Action::Panel(Panel::Metric(None)),
            );
        }
        if slot.modules.is_empty() {
            page.label(
                area.row(230., 60.),
                "此槽位为空，点击上方按钮添加监控项",
                23.,
                Medium,
                Left,
            );
        }
        for (row, i) in pagination(page, area, self.list_page, slot.modules.len(), 3).enumerate() {
            let module = &slot.modules[i];
            let r = area.row(214. + row as f32 * 64., 50.);
            let w = if r.w > 850. { 156. } else { 115. };
            page.button(
                r.col(0., w),
                module.kind.label(),
                false,
                Action::Panel(Panel::Metric(Some(i))),
            );
            let detail = r.col(w + 10., r.w - w - if is_chart { 20. } else { 247. });
            if module.kind.selectable() {
                let target = if module.target.is_empty() {
                    "自动选择".into()
                } else {
                    module.target.clone()
                };
                page.button(detail, target, false, Action::Panel(Panel::Target(i)));
            } else {
                page.label(
                    detail.inset(8., 0.),
                    self.history.read(module).detail,
                    20.,
                    Medium,
                    Left,
                );
            }
            if !is_chart {
                for (j, label, order) in [
                    (0, "上移", Order::Up),
                    (1, "下移", Order::Down),
                    (2, "删除", Order::Delete),
                ] {
                    if (j == 0 && i == 0) || (j == 1 && i + 1 == slot.modules.len()) {
                        continue;
                    }
                    page.button(
                        r.col(r.w - 229. + j as f32 * 79., 71.),
                        label,
                        false,
                        Action::Change(Change::Reorder(i, order)),
                    );
                }
            }
        }
        "点击指标可更换，编辑只影响当前数据源".into()
    }

    pub(super) fn metric_page(&self, page: &mut Sheet, area: Rect, index: Option<usize>) -> String {
        let slot = &self.settings.layout().slots[self.selected_slot];
        let current = index.and_then(|i| slot.modules.get(i)).map(|m| m.kind);
        page.label(
            area.row(0., 59.),
            format!("槽位 {:02}   /   选择监控项", self.selected_slot + 1),
            29.,
            Bold,
            Left,
        );
        for (i, kind) in Kind::ALL.into_iter().enumerate() {
            let frame = area
                .row(91. + (i / 3) as f32 * 99., 83.)
                .split(i % 3, 3, 14.);
            page.button(
                frame,
                kind.label(),
                Some(kind) == current,
                Action::Change(Change::Kind(index, kind)),
            );
        }
        page.button(
            area.row(355., 52.).col(0., 157.),
            "返回",
            false,
            Action::Back,
        );
        "网络和磁盘支持选择具体设备".into()
    }

    pub(super) fn target_page(&self, page: &mut Sheet, area: Rect, index: usize) -> String {
        let Some(module) = self.settings.layout().slots[self.selected_slot]
            .modules
            .get(index)
        else {
            return String::new();
        };
        let is_disk = module.kind == Kind::Disk;
        let mut selected = module.target.clone();
        let mut devices = vec![(
            String::new(),
            if is_disk {
                "自动选择系统盘"
            } else {
                "自动选择活跃网卡"
            }
            .to_owned(),
        )];
        if let Some(info) = self.history.latest() {
            if is_disk {
                if !module.target.is_empty()
                    && let Some(disk) = find_disk(&info.disk_list, &module.target)
                {
                    selected = disk_key(disk);
                }
                devices.extend(
                    info.disk_list
                        .iter()
                        .map(|disk| (disk_key(disk), disk_label(disk))),
                );
            } else {
                devices.extend(
                    info.network_list
                        .iter()
                        .map(|net| (net.name.clone(), network_label(net))),
                );
            }
        }
        for (row, i) in pagination(page, area, self.list_page, devices.len(), 6).enumerate() {
            let (key, text) = &devices[i];
            page.button(
                area.row(row as f32 * 66., 52.),
                text,
                *key == selected,
                Action::Change(Change::Target(index, key.clone())),
            );
        }
        format!(
            "{}   ·   选择{}",
            self.settings.active_source_name,
            if is_disk { "挂载点" } else { "网络接口" }
        )
    }
}
