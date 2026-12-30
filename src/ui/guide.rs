mod samples;
use super::{
    Action, Model, Options, Panel, Sheet,
    geometry::rect,
    icons::Icon,
    paint::{Align::*, Face::*},
};
use crate::config::DisplaySettings;
use std::time::Instant;

const STEPS: [&str; 5] = ["屏幕比例", "文字", "线宽", "清残影", "预览"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Nav {
    Open,
    ClearSettings,
    Step(usize),
    Previous,
    Next,
    Cancel,
    ToggleClock,
    Finish(bool),
}

pub(super) struct Guide {
    original: DisplaySettings,
    pub(super) step: usize,
    clock: bool,
    sample: Option<Box<Model>>,
    error: Option<&'static str>,
}

impl Model {
    pub(super) fn open_guide(&mut self) {
        self.slide = None;
        self.editor = None;
        self.guide = Some(Guide {
            original: self.settings.display.clone(),
            step: 0,
            clock: false,
            sample: None,
            error: None,
        });
    }

    pub(super) fn navigate(&mut self, nav: Nav) {
        if matches!(nav, Nav::Open | Nav::ClearSettings) {
            self.open_guide();
        }
        let Some(guide) = self.guide.as_mut() else {
            return;
        };
        guide.error = None;
        match nav {
            Nav::Open => return,
            Nav::ClearSettings => guide.step = 3,
            Nav::Previous => guide.step = guide.step.saturating_sub(1),
            Nav::Next if guide.step + 1 < STEPS.len() => guide.step += 1,
            Nav::Step(i) => guide.step = i.min(STEPS.len() - 1),
            Nav::ToggleClock => guide.clock = !guide.clock,
            Nav::Cancel => {
                self.settings.display = guide.original.clone();
                self.guide = None;
                self.start_services();
                self.last_clear = Instant::now();
                return;
            }
            Nav::Next | Nav::Finish(_) => {
                let mut guide = self.guide.take().unwrap();
                self.settings.display.calibrated = true;
                if !self.persist(true) {
                    guide.error = self.notice.take();
                    self.guide = Some(guide);
                    return;
                }
                self.panel = None;
                self.last_clear = Instant::now();
                self.start_services();
                if nav == Nav::Finish(true)
                    && let Some(file) = &self.file
                {
                    self.exported = file
                        .export(
                            &self.settings.display,
                            self.device.as_deref().unwrap_or("Display"),
                            self.launch,
                        )
                        .ok();
                    self.panel = Some(Panel::Exported);
                }
                if self.panel.is_none() {
                    self.refresh_on_switch(None);
                }
                return;
            }
        }
        if guide.step + 1 == STEPS.len() {
            // The preview is isolated from all real sources, secrets and live actions.
            let sample = guide.sample.get_or_insert_with(|| {
                let demo = Options::parse_from(["--demo".into()]).expect("demo options");
                Box::new(Model::new(&demo))
            });
            sample.settings.display = self.settings.display.clone();
        }
    }

    pub(super) fn guide_page(&self, page: &mut Sheet, signal: (u32, u32)) {
        let guide = self.guide.as_ref().unwrap();
        if guide.step + 1 == STEPS.len() {
            guide.preview(page, self.demo);
            return;
        }
        let paper = page.map.paper;
        let width = (paper.w - 64.).min(1216.);
        let card = rect(paper.cx() - width * 0.5, paper.cy() - 333., width, 666.);
        let header = card.row(0., 48.);
        page.icon(header.col(0., 38.), Icon::Brand);
        page.label(header.col(52., 138.), "显示校准", 31., Bold, Left);
        let id = if self.demo {
            "演示模式"
        } else {
            self.device.as_deref().unwrap_or("默认显示")
        };
        page.label(header.col(206., header.w - 490.), id, 22., Medium, Left);
        page.button(
            header.col(width - 258., 134.),
            if self.launch.fullscreen {
                "退出全屏"
            } else {
                "全屏  F11"
            },
            false,
            Action::Fullscreen,
        );
        page.button(
            header.col(width - 110., 110.),
            if self.pending_services.is_some() {
                "稍后"
            } else {
                "取消"
            },
            false,
            Action::Guide(Nav::Cancel),
        );
        let tabs = card.row(70., 52.);
        for (i, name) in STEPS.iter().enumerate() {
            let tab = tabs.split(i, STEPS.len(), 0.);
            page.label(
                tab,
                format!("{}  {name}", i + 1),
                22.,
                if i == guide.step { Bold } else { Medium },
                Center,
            );
            page.hit(tab, Action::Guide(Nav::Step(i)));
            if i == guide.step {
                page.ink(tab.row(46., 6.));
            }
        }
        page.frame_px(tabs.row(51., 1.), 1.);
        let (title, hint) = match guide.step {
            0 => (
                "确认屏幕比例",
                "在目标屏幕全屏观察。圆应与正方形四边相切，外框应完整可见。",
            ),
            1 => (
                "比较相同文字的清晰度",
                "先选笔画边缘，再选字重。留意小字是否粘连、数字是否缺笔。",
            ),
            2 => (
                "选择四边均匀的线宽",
                "比较两排矩形和进度条。选择能看清、又不会盖过文字的最细一档。",
            ),
            _ => ("选择清残影方式", self.settings.display.anim_type.hint()),
        };
        page.label(card.row(142., 53.), title, 35., Bold, Left);
        page.label(card.row(197., 38.), hint, 22., Medium, Left);
        let area = card.row(255., 320.);
        let d = &self.settings.display;
        match guide.step {
            0 => samples::mapping(page, area, d, signal),
            1 => samples::type_samples(page, area, d),
            2 => samples::frames(page, area, d),
            _ => samples::clearing(page, area, d),
        }
        page.rule(card.row(598., 1.5));
        let foot = card.row(614., 52.);
        if guide.step > 0 {
            page.button(
                foot.col(0., 138.),
                "上一步",
                false,
                Action::Guide(Nav::Previous),
            );
        }
        let msg = if self.demo {
            "演示模式，不写入配置"
        } else {
            "可随时按 G 重新校准"
        };
        page.label(foot.col(152., foot.w - 342.), msg, 20., Medium, Center);
        page.button(
            foot.col(foot.w - 174., 174.),
            if guide.step == 3 {
                "查看预览"
            } else {
                "下一步"
            },
            true,
            Action::Guide(Nav::Next),
        );
    }

    pub(super) fn export_page(&self, page: &mut Sheet) {
        let paper = page.map.paper;
        let w = (paper.w - 76.).min(1000.);
        let card = rect(paper.cx() - w / 2., paper.cy() - 175., w, 350.);
        let exported = self.exported.as_ref();
        page.label(
            card.row(0., 62.),
            if exported.is_some() {
                "校准已保存，启动脚本已导出"
            } else {
                "校准已保存，脚本导出失败"
            },
            34.,
            Bold,
            Center,
        );
        let name = exported
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("请检查配置目录的写入权限，按 G 重试导出");
        page.label(card.row(82., 46.), name, 24., Medium, Center);
        if let Some(path) = exported.and_then(|p| p.parent()) {
            page.label(
                card.row(134., 42.),
                path.display().to_string(),
                20.,
                Medium,
                Center,
            );
            page.label(
                card.row(190., 42.),
                "在其他电脑上使用时，将脚本放在程序旁边。",
                22.,
                Medium,
                Center,
            );
        }
        if let Some(note) = self.notice {
            page.label(card.row(233., 32.), note, 20., Medium, Center);
        }
        let row = card.row(283., 54.);
        page.button(
            row.split(0, 2, 16.),
            "打开脚本文件夹",
            false,
            Action::OpenScripts,
        );
        page.button(row.split(1, 2, 16.), "完成", true, Action::Close);
    }
}

impl Guide {
    fn preview(&self, page: &mut Sheet, demo: bool) {
        let sample = self.sample.as_ref().expect("preview model");
        if self.clock {
            sample.clock(page);
        } else {
            sample.board(page);
        }
        page.controls.clear();
        let header = page.map.paper.row(0., 79.);
        page.white(header);
        let row = header.inset(22., 14.);
        let n = if demo { 4 } else { 5 };
        let mut action =
            |i, label: &str, primary, a| page.button(row.split(i, n, 12.), label, primary, a);
        action(0, "返回调整", false, Action::Guide(Nav::Previous));
        action(
            1,
            if self.clock {
                "看仪表盘"
            } else {
                "看时钟"
            },
            false,
            Action::Guide(Nav::ToggleClock),
        );
        if let Some(label) = sample.settings.display.anim_type.preview_label() {
            action(2, label, false, Action::Clear);
        } else {
            action(2, "设置清屏", false, Action::Guide(Nav::Step(3)));
        }
        action(
            3,
            if demo { "使用效果" } else { "保存使用" },
            true,
            Action::Guide(Nav::Finish(false)),
        );
        if !demo {
            action(
                4,
                if row.w > 850. {
                    "保存并导出脚本"
                } else {
                    "保存并导出"
                },
                false,
                Action::Guide(Nav::Finish(true)),
            );
        }
        page.rule(header.row(77., 2.));
        if let Some(msg) = self.error {
            let warning = header.row(80., 53.);
            page.ink(warning);
            page.label(warning, msg, 23., Reverse, Center);
        }
    }
}
