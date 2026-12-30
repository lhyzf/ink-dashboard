use crate::config::{Antialias, DisplaySettings, Mapping, Refresh, Screen, launcher::valid_device};
use std::path::PathBuf;

const HELP: &str = "\
Ink Dashboard
  --demo                      演示数据，不采集、联网或读写设置
  --receiver-port=8420        设置局域网接收端口
  --no-receiver               禁用接收器
  --loopback                  接收器仅监听本机回环地址
  --config-dir=PATH           指定独立配置目录
  --size=1280x720             初始窗口逻辑尺寸
  --fullscreen                全屏启动
  --secondary                 优先在第一块副屏上启动
  --device=NAME               按标识隔离设备显示参数，首次使用启动引导
  --setup                     重新打开显示校准引导
  --calibrated                使用脚本中的校准结果，不进入首次引导
  --antialias=gray|contrast|mono --weight=400 --stroke=2
  --clear=off|stripe|full     手动、切屏和定时共用的清屏方式
  --clear-on-switch=on|off    切换界面时是否自动清屏
  --clear-ms=600 --cycles=1 --clear-minutes=0
  --refresh=1 --charts=smooth|static --seconds|--minutes
  --clock | --dashboard       指定启动界面
  --mapping=native|fit|corrected|pixel
  --ratio=4:3                 目标面板比例或分辨率，默认采用整屏校正
  --calibrate                 打开比例校准图
  --seconds                   显示秒
  --smooth                    灰阶抗锯齿";

pub struct Options {
    pub demo: bool,
    pub port: Option<u16>,
    pub loopback: bool,
    pub directory: Option<PathBuf>,
    pub size: (u32, u32),
    pub fullscreen: bool,
    pub secondary: bool,
    pub device: Option<String>,
    pub setup: bool,
    pub calibrated: bool,
    tuning: Vec<Tuning>,
    pub screen: Option<Screen>,
    pub mapping: Option<Mapping>,
    pub ratio: Option<(u32, u32)>,
    pub calibrate: bool,
    #[cfg(feature = "snapshot")]
    pub snapshot: Option<PathBuf>,
    #[cfg(feature = "snapshot")]
    pub verify_ui: Option<PathBuf>,
}

pub fn ratio(input: &str) -> Option<(u32, u32)> {
    let (w, h) = input.trim().split_once([':', '：', 'x', 'X', '×', '/'])?;
    let (w, h) = (w.trim().parse().ok()?, h.trim().parse().ok()?);
    DisplaySettings::valid_ratio(w, h).then_some((w, h))
}

impl Options {
    pub fn parse() -> Result<Self, String> {
        Self::parse_from(std::env::args().skip(1))
    }

    pub(crate) fn parse_from(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut options = Self {
            demo: false,
            port: Some(8420),
            loopback: false,
            directory: None,
            size: (1280, 720),
            fullscreen: false,
            secondary: false,
            device: None,
            setup: false,
            calibrated: false,
            tuning: Vec::new(),
            screen: None,
            mapping: None,
            ratio: None,
            calibrate: false,
            #[cfg(feature = "snapshot")]
            snapshot: None,
            #[cfg(feature = "snapshot")]
            verify_ui: None,
        };
        for arg in args {
            let (key, value) = arg
                .split_once('=')
                .map_or((arg.as_str(), None), |(key, v)| (key, Some(v)));
            match (key, value) {
                ("--help" | "-h", None) => {
                    println!("{HELP}");
                    #[cfg(feature = "snapshot")]
                    println!(
                        "  --snapshot=FILE.png         保存演示画面并退出\n  --verify-ui=DIR             运行原生交互检查并导出预览"
                    );
                    std::process::exit(0);
                }
                ("--demo", None) => options.demo = true,
                ("--receiver-port", Some(port)) => {
                    options.port = Some(port.parse().map_err(|_| "端口应为 0–65535")?)
                }
                ("--no-receiver", None) => options.port = None,
                ("--loopback", None) => options.loopback = true,
                ("--config-dir", Some(dir)) if !dir.is_empty() => {
                    options.directory = Some(dir.into())
                }
                ("--size", Some(s)) => {
                    options.size = ratio(s)
                        .filter(|(w, h)| (320..=8192).contains(w) && (240..=8192).contains(h))
                        .ok_or("无效窗口尺寸")?;
                }
                ("--fullscreen", None) => options.fullscreen = true,
                ("--secondary", None) => options.secondary = true,
                ("--setup", None) => options.setup = true,
                ("--calibrated", None) => options.calibrated = true,
                ("--device", Some(id)) if valid_device(id) => options.device = Some(id.to_owned()),
                ("--device", _) => {
                    return Err("设备名只支持 1 至 48 个英文字符、数字、连字符或下划线".into());
                }
                ("--clock", None) => options.screen = Some(Screen::Clock),
                ("--dashboard", None) => options.screen = Some(Screen::Dashboard),
                ("--mapping", Some(mode)) => {
                    options.mapping = Some(match mode {
                        "native" => Mapping::Native,
                        "fit" => Mapping::Fit,
                        "corrected" => Mapping::Corrected,
                        "pixel" => Mapping::Pixel,
                        _ => return Err("映射模式应为 native、fit、corrected 或 pixel".into()),
                    })
                }
                ("--ratio", Some(r)) => {
                    options.ratio =
                        Some(ratio(r).ok_or("无效面板比例，请使用 4:3 或 1440x1080 等格式")?)
                }
                ("--calibrate", None) => options.calibrate = true,
                ("--seconds", None) => options.tuning.push(Tuning::Seconds(true)),
                ("--minutes", None) => options.tuning.push(Tuning::Seconds(false)),
                ("--smooth", None) => options.tuning.push(Tuning::Text(Antialias::Gray)),
                #[cfg(feature = "snapshot")]
                ("--snapshot", Some(file)) if !file.is_empty() => {
                    options.demo = true;
                    options.snapshot = Some(file.into());
                }
                #[cfg(feature = "snapshot")]
                ("--verify-ui", Some(dir)) if !dir.is_empty() => {
                    options.verify_ui = Some(dir.into());
                }
                (key, Some(value)) => options.tuning.push(Tuning::parse(key, value)?),
                _ => return Err(format!("无法识别的启动参数 {key}\n{HELP}")),
            }
        }
        #[cfg(feature = "snapshot")]
        {
            if let Some(dir) = &options.verify_ui {
                options.demo = true;
                options.size = (1920, 1080);
                options.snapshot = Some(dir.join("native.png"));
                // The interaction suite always starts on an unmodified demo dashboard.
                options.screen = None;
                options.ratio = None;
                options.mapping = None;
                options.device = None;
                options.setup = false;
                options.calibrated = false;
                options.tuning.clear();
                options.calibrate = false;
            }
            if options.snapshot.is_some() {
                options.fullscreen = false;
            }
        }
        if options.mapping == Some(Mapping::Pixel)
            && !options.ratio.is_some_and(|(w, h)| w.min(h) >= 240)
        {
            return Err("点对点居中需要实际分辨率，例如 --ratio=1800x900 --mapping=pixel".into());
        }
        Ok(options)
    }

    pub fn capturing(&self) -> bool {
        #[cfg(feature = "snapshot")]
        return self.snapshot.is_some();
        #[cfg(not(feature = "snapshot"))]
        false
    }

    pub fn apply(&self, settings: &mut DisplaySettings) {
        if let Some((w, h)) = self.ratio {
            (settings.display_ratio_w, settings.display_ratio_h) = (w, h);
            settings.mapping = Mapping::Corrected;
        }
        if let Some(mode) = self.mapping {
            settings.mapping = mode;
        }
        if self.calibrated {
            settings.calibrated = true;
        }
        for &param in &self.tuning {
            use Tuning::*;
            match param {
                Text(aa) => settings.antialias = aa,
                Weight(n) => settings.font_weight = n,
                Stroke(n) => settings.stroke_px = n,
                Seconds(enabled) => settings.show_seconds = enabled,
                Charts(smooth) => settings.smooth_charts = smooth,
                RefreshSeconds(n) => settings.refresh_seconds = n,
                Clear(mode) => settings.anim_type = mode,
                ClearOnSwitch(enabled) => settings.clear_on_switch = enabled,
                ClearMinutes(n) => settings.clear_minutes = n,
                ClearDuration(n) => settings.anim_config.flicker.duration = n,
                Cycles(n) => settings.anim_config.flicker.cycles = n,
                StripeWidth(n) => settings.anim_config.stripe.bar_width = n,
                StripeDuration(n) => settings.anim_config.stripe.duration = n,
                StripeGroups(n) => settings.anim_config.stripe.stripe_repeats = n,
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Tuning {
    Text(Antialias),
    Weight(u32),
    Stroke(u32),
    Seconds(bool),
    Charts(bool),
    RefreshSeconds(u32),
    Clear(Refresh),
    ClearOnSwitch(bool),
    ClearMinutes(u32),
    ClearDuration(u32),
    Cycles(u32),
    StripeWidth(u32),
    StripeDuration(u32),
    StripeGroups(u32),
}

impl Tuning {
    fn parse(key: &str, value: &str) -> Result<Self, String> {
        let number = |min, max| {
            value
                .parse::<u32>()
                .ok()
                .filter(|n| (min..=max).contains(n))
                .ok_or_else(|| format!("{key} 应在 {min} 到 {max} 之间"))
        };
        Ok(match (key, value) {
            ("--antialias", "gray") => Self::Text(Antialias::Gray),
            ("--antialias", "contrast") => Self::Text(Antialias::Contrast),
            ("--antialias", "mono") => Self::Text(Antialias::Mono),
            ("--weight", _) => {
                let n = number(300, 700)?;
                if !DisplaySettings::WEIGHTS.contains(&n) {
                    return Err("字重应为 300、350、400、500、600 或 700".into());
                }
                Self::Weight(n)
            }
            ("--stroke", _) => Self::Stroke(number(1, 4)?),
            ("--refresh", _) => Self::RefreshSeconds(number(1, 60)?),
            ("--charts", "smooth") => Self::Charts(true),
            ("--charts", "static") => Self::Charts(false),
            ("--clear", "off") => Self::Clear(Refresh::None),
            ("--clear", "stripe") => Self::Clear(Refresh::Stripe),
            ("--clear", "full") => Self::Clear(Refresh::Flicker),
            ("--clear-on-switch", "on") => Self::ClearOnSwitch(true),
            ("--clear-on-switch", "off") => Self::ClearOnSwitch(false),
            ("--clear-minutes", _) => Self::ClearMinutes(number(0, 1440)?),
            ("--clear-ms", _) => Self::ClearDuration(number(300, 10000)?),
            ("--cycles", _) => Self::Cycles(number(1, 3)?),
            ("--stripe-ms", _) => Self::StripeDuration(number(100, 10000)?),
            ("--stripe-width", _) => Self::StripeWidth(number(50, 1280)?),
            ("--stripe-groups", _) => Self::StripeGroups(number(1, 20)?),
            _ => return Err(format!("无法识别的显示参数 {key} 或取值")),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_dimensions_and_rejects_invalid_mapping() {
        assert_eq!(ratio("1404×1872"), Some((1404, 1872)));
        assert_eq!(ratio(" 4 : 3 "), Some((4, 3)));
        for value in ["1:0", "3:", "0x1", "1:20", "9999999999:12", "-4:3"] {
            assert!(ratio(value).is_none());
        }
    }

    #[test]
    fn pixel_mode_requires_a_resolution_and_preserves_explicit_mapping() {
        let parse = |args: &[&str]| Options::parse_from(args.iter().map(|s| s.to_string()));
        assert!(parse(&["--mapping=pixel", "--ratio=2:1"]).is_err());
        assert!(parse(&["--mapping=other"]).is_err());
        assert!(parse(&["--size=230x160"]).is_err());
        let mut settings = DisplaySettings::default();
        let mut input = parse(&["--mapping=pixel", "--ratio=1800x900", "--no-receiver"]).unwrap();
        input.apply(&mut settings);
        assert_eq!(settings.mapping, Mapping::Pixel);
        assert!(input.port.is_none());
        input.mapping = None;
        input.apply(&mut settings);
        assert_eq!(settings.mapping, Mapping::Corrected);
    }
}
