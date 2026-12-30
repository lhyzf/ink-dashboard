use super::{
    Action, Model, Panel,
    geometry::{Rect, rect},
    paint::{Align::*, Face::*, Sheet},
};
use crate::{balance::Balance, cli::ratio, config::Time};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Field {
    Ratio,
    RefreshSeconds,
    StripeDuration,
    BarWidth,
    Repeats,
    HoldMillis,
    ClearMinutes,
    Cycles,
    Start(usize),
    End(usize),
    PeakStart(usize),
    PeakEnd(usize),
    Key,
}

impl Field {
    fn label(self) -> &'static str {
        match self {
            Self::Ratio => "面板分辨率或宽高比",
            Self::RefreshSeconds => "仪表盘刷新间隔",
            Self::StripeDuration => "条纹清屏时长",
            Self::BarWidth => "条纹总宽度",
            Self::Repeats => "条纹组数",
            Self::HoldMillis => "黑屏和白屏各自的停留时间",
            Self::ClearMinutes => "定时清屏间隔",
            Self::Cycles => "黑白循环次数",
            Self::Start(_) | Self::PeakStart(_) => "开始时间",
            Self::End(_) | Self::PeakEnd(_) => "结束时间",
            Self::Key => "DeepSeek API Key",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Self::Ratio => "例如 1800×900 或 4:3，宽高比范围 1:4 至 4:1",
            Self::RefreshSeconds => "1 至 60 秒",
            Self::StripeDuration => "100 至 10000 毫秒",
            Self::HoldMillis => "每段 150 至 5000 毫秒，每轮由黑屏和白屏两段组成",
            Self::ClearMinutes => "0 至 1440 分钟，输入 0 关闭定时清屏",
            Self::BarWidth => "50 至 1280，按 1280 宽的输出折算",
            Self::Repeats => "1 至 20 次",
            Self::Cycles => "1 至 3 次",
            Self::Start(_) | Self::PeakStart(_) | Self::End(_) | Self::PeakEnd(_) => {
                "24 小时制，例如 09:30 或 0930"
            }
            Self::Key => "请输入或粘贴新密钥。密钥明文保存在本机配置中。",
        }
    }
}

pub(super) struct Editor {
    pub(super) field: Field,
    text: String,
    selected: bool,
    invalid: bool,
}

impl Editor {
    pub(super) fn new(field: Field, model: &Model) -> Self {
        let s = &model.settings;
        let text = match field {
            Field::Ratio => format!(
                "{}:{}",
                s.display.display_ratio_w, s.display.display_ratio_h
            ),
            Field::RefreshSeconds => s.display.refresh_seconds.to_string(),
            Field::StripeDuration => s.display.anim_config.stripe.duration.to_string(),
            Field::BarWidth => s.display.anim_config.stripe.bar_width.to_string(),
            Field::Repeats => s.display.anim_config.stripe.stripe_repeats.to_string(),
            Field::HoldMillis => s
                .display
                .anim_config
                .flicker
                .duration
                .div_ceil(2)
                .to_string(),
            Field::Cycles => s.display.anim_config.flicker.cycles.to_string(),
            Field::ClearMinutes => s.display.clear_minutes.to_string(),
            Field::Start(i) => s.schedule[i].period.start.into(),
            Field::End(i) => s.schedule[i].period.end.into(),
            Field::PeakStart(i) => s.peak_ranges[i].start.into(),
            Field::PeakEnd(i) => s.peak_ranges[i].end.into(),
            Field::Key => String::new(),
        };
        Self {
            field,
            text,
            selected: true,
            invalid: false,
        }
    }

    pub(super) fn select_all(&mut self) {
        self.selected = true;
    }

    pub(super) fn type_text(&mut self, value: &str) {
        if self.selected {
            self.text.clear();
            self.selected = false;
        }
        let limit = if self.field == Field::Key { 512 } else { 16 };
        for c in value.trim().chars() {
            if self.text.len() >= limit {
                break;
            }
            if (self.field == Field::Key && c.is_ascii_graphic()) || c.is_ascii_digit() {
                self.text.push(c);
            } else if matches!(c, ':' | '：' | 'x' | 'X' | '×' | '/') {
                self.text.push(':');
            }
        }
        self.invalid = false;
    }

    pub(super) fn backspace(&mut self) {
        if self.selected {
            self.text.clear();
            self.selected = false;
        } else {
            self.text.pop();
        }
        self.invalid = false;
    }

    fn draw(&self, page: &mut Sheet) {
        let paper = page.map.paper;
        let width = (paper.w - 64.).min(780.);
        let area = rect(paper.cx() - width / 2., paper.cy() - 285., width, 570.);
        page.label(area.row(0., 58.), self.field.label(), 38., Bold, Left);
        let value = area.row(85., 80.);
        let secret = self.field == Field::Key;
        let text = if secret {
            "•".repeat(self.text.len().min(24))
        } else {
            self.text.clone()
        };
        page.frame(value, 3.);
        if self.selected && !text.is_empty() {
            page.ink(value);
        }
        page.label(
            value.inset(20., 0.),
            if text.is_empty() { "▏".into() } else { text },
            44.,
            if self.selected && !self.text.is_empty() {
                Reverse
            } else {
                Digits
            },
            Center,
        );
        page.hit(value, Action::SelectAll);
        let hint = area.row(178., 48.);
        page.label(
            hint,
            if self.invalid {
                format!("输入无效，{}", self.field.hint())
            } else {
                self.field.hint().into()
            },
            22.,
            Medium,
            Left,
        );
        if secret {
            page.button(
                area.row(266., 65.).split(0, 2, 18.),
                "从剪贴板粘贴",
                false,
                Action::Paste,
            );
            page.button(
                area.row(266., 65.).split(1, 2, 18.),
                "清空输入",
                false,
                Action::ClearInput,
            );
        } else {
            self.keypad(page, area);
        }
        let buttons = area.row(488., 65.);
        page.button(buttons.split(0, 2, 18.), "取消  Esc", false, Action::Back);
        page.button(buttons.split(1, 2, 18.), "保存  Enter", true, Action::Apply);
    }

    fn keypad(&self, page: &mut Sheet, area: Rect) {
        for (i, key) in [
            "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", ":", "退格",
        ]
        .iter()
        .enumerate()
        {
            let field = area
                .row(252. + (i / 6) as f32 * 93., 77.)
                .split(i % 6, 6, 12.);
            page.button(
                field,
                *key,
                false,
                if i == 11 {
                    Action::Backspace
                } else {
                    Action::Type(key)
                },
            );
        }
    }

    fn commit(&self, model: &mut Model) -> Option<()> {
        let s = &mut model.settings;
        let number = |min, max| {
            self.text
                .parse::<u32>()
                .ok()
                .filter(|n| (min..=max).contains(n))
        };
        let time = || {
            let input = &self.text;
            if input.len() == 4 && input.bytes().all(|c| c.is_ascii_digit()) {
                return Time::parse(&format!("{}:{}", &input[..2], &input[2..]));
            }
            Time::parse(input)
        };
        match self.field {
            Field::Ratio => {
                let (width, height) = ratio(&self.text)?;
                s.display.set_target(width, height);
            }
            Field::RefreshSeconds => s.display.refresh_seconds = number(1, 60)?,
            Field::StripeDuration => s.display.anim_config.stripe.duration = number(100, 10000)?,
            Field::BarWidth => s.display.anim_config.stripe.bar_width = number(50, 1280)?,
            Field::Repeats => s.display.anim_config.stripe.stripe_repeats = number(1, 20)?,
            Field::HoldMillis => s.display.anim_config.flicker.duration = number(150, 5000)? * 2,
            Field::Cycles => s.display.anim_config.flicker.cycles = number(1, 3)?,
            Field::ClearMinutes => {
                s.display.clear_minutes = number(0, 1440)?;
                model.last_clear = std::time::Instant::now();
            }
            Field::Start(i) => s.schedule.get_mut(i)?.period.start = time()?,
            Field::End(i) => s.schedule.get_mut(i)?.period.end = time()?,
            Field::PeakStart(i) => s.peak_ranges.get_mut(i)?.start = time()?,
            Field::PeakEnd(i) => s.peak_ranges.get_mut(i)?.end = time()?,
            Field::Key => {
                if self.text.is_empty() || model.demo {
                    return None;
                }
                s.deepseek_api_key = self.text.clone();
                model.balance = Balance::default();
                model.balance.tick(&s.deepseek_api_key);
            }
        }
        if model.panel == Some(Panel::Schedule) {
            model.sync_schedule();
        }
        Some(())
    }
}

impl Model {
    pub(super) fn editor_page(&self, page: &mut Sheet) {
        if let Some(editor) = &self.editor {
            editor.draw(page);
        }
    }

    pub(super) fn apply_editor(&mut self) {
        if let Some(mut editor) = self.editor.take() {
            if editor.commit(self).is_some() {
                self.save();
            } else {
                editor.invalid = true;
                self.editor = Some(editor);
            }
        }
    }
}
