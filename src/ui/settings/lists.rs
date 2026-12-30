use super::{
    Action, Change, Field, Left, Medium, Model, Panel, Rect, Screen, Sheet, choices, fields,
    pagination,
};
use crate::config::LOCAL;

impl Model {
    pub(super) fn sources_page(&self, page: &mut Sheet, area: Rect) -> String {
        let active = &self.settings.active_source_id;
        let mut entries = vec![(LOCAL.to_owned(), "本地".to_owned(), String::new())];
        for entry in self.sources.list() {
            if entry.id == LOCAL {
                continue;
            }
            let status = match entry.seen.elapsed().as_secs() {
                0..=5 => "在线",
                6..=9 => "延迟",
                _ => "离线",
            };
            entries.push((entry.id, entry.name, status.into()));
        }
        if self.demo {
            entries.push(("192.0.2.12".into(), "工作站".into(), "演示".into()));
        }
        if !entries.iter().any(|(id, _, _)| id == active) {
            entries.push((
                active.clone(),
                self.settings.active_source_name.clone(),
                "离线".into(),
            ));
        }
        for (row, index) in pagination(page, area, self.list_page, entries.len(), 5).enumerate() {
            let (id, name, status) = &entries[index];
            let text = if id == LOCAL {
                "本地   /   本机采集".into()
            } else {
                format!("{name}    ·    {id}    ·    {status}")
            };
            page.button(
                area.row(row as f32 * 76., 60.),
                text,
                id == active,
                Action::Source(id.clone(), name.clone()),
            );
        }
        if entries.len() == 1 {
            page.label(
                area.row(100., 60.),
                "其他设备推送数据后会自动出现在这里。",
                24.,
                Medium,
                Left,
            );
            page.label(
                area.row(186., 56.),
                "ink-collector --target=<展示端 IP>:<端口>",
                24.,
                Medium,
                Left,
            );
        }
        self.receiver.clone()
    }

    pub(super) fn periods_page(&self, page: &mut Sheet, area: Rect, peak: bool) -> String {
        let s = &self.settings;
        let count = if peak {
            s.peak_ranges.len()
        } else {
            s.schedule.len()
        };
        if peak {
            let row = fields(page, area, 0, "DeepSeek");
            if self.demo {
                page.label(row, "演示模式不读取密钥，也不请求余额", 22., Medium, Left);
            } else if s.deepseek_api_key.is_empty() {
                page.button(row, "设置 API Key", false, Action::Edit(Field::Key));
            } else {
                page.button(
                    row.split(0, 2, 12.),
                    "更换密钥",
                    false,
                    Action::Edit(Field::Key),
                );
                page.button(
                    row.split(1, 2, 12.),
                    "移除密钥",
                    false,
                    Action::Panel(Panel::ConfirmKey),
                );
            }
            let row = fields(page, area, 1, "工作日峰时");
            page.button(row, "+ 添加时段", false, Action::Change(Change::AddPeak));
        } else {
            let row = fields(page, area, 0, "默认界面");
            choices(
                page,
                row,
                [
                    (
                        "仪表盘",
                        s.default_screen == Screen::Dashboard,
                        Change::Default(Screen::Dashboard),
                    ),
                    (
                        "时钟",
                        s.default_screen == Screen::Clock,
                        Change::Default(Screen::Clock),
                    ),
                ],
            );
            let row = fields(page, area, 1, "定时切屏");
            choices(
                page,
                row.col(0., row.w * 0.64),
                [
                    ("关闭", !s.schedule_enabled, Change::ScheduleEnabled(false)),
                    ("启用", s.schedule_enabled, Change::ScheduleEnabled(true)),
                ],
            );
            page.button(
                row.col(row.w * 0.64 + 12., row.w * 0.36 - 12.),
                "+ 添加时段",
                false,
                Action::Change(Change::AddSchedule),
            );
        }
        if count == 0 {
            let text = if peak {
                "未添加峰时，全天显示谷时"
            } else {
                "尚未添加定时切屏时段"
            };
            page.label(area.row(210., 54.), text, 25., Medium, Left);
        }
        for (row, i) in pagination(page, area, self.list_page, count, 4).enumerate() {
            let row = area.row(143. + row as f32 * 65., 50.);
            let period = if peak {
                s.peak_ranges[i]
            } else {
                s.schedule[i].period
            };
            let width = (row.w - 148.) / 3.;
            if peak {
                page.label(
                    row.col(0., width),
                    format!("时段  {:02}", i + 1),
                    22.,
                    Medium,
                    Left,
                );
            } else {
                page.button(
                    row.col(0., width),
                    s.schedule[i].screen.label(),
                    false,
                    Action::Change(Change::CycleScreen(i)),
                );
            }
            let start = if peak {
                Field::PeakStart(i)
            } else {
                Field::Start(i)
            };
            let end = if peak {
                Field::PeakEnd(i)
            } else {
                Field::End(i)
            };
            page.button(
                row.col(width + 12., width),
                String::from(period.start),
                false,
                Action::Edit(start),
            );
            page.label(row.col(2. * width + 19., 32.), "至", 21., Medium, Left);
            page.button(
                row.col(2. * width + 46., width),
                String::from(period.end),
                false,
                Action::Edit(end),
            );
            let delete = if peak {
                Change::DeletePeak(i)
            } else {
                Change::DeleteSchedule(i)
            };
            page.button(
                row.col(row.w - 90., 90.),
                "删除",
                false,
                Action::Change(delete),
            );
        }
        if peak {
            "周末为谷时   ·   余额每 15 分钟更新".into()
        } else {
            "支持跨午夜，按列表顺序匹配，其余时间使用默认界面".into()
        }
    }
}
