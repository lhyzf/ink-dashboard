use super::{Antialias, DisplaySettings, Mapping, Refresh, SettingsFile};
use std::{
    fs,
    io::{self, Write},
    path::PathBuf,
};
use tempfile::NamedTempFile;

/// Retain the chosen window placement and network restrictions on restart.
#[derive(Clone, Copy, Default)]
pub struct LaunchContext {
    pub fullscreen: bool,
    pub secondary: bool,
    pub no_receiver: bool,
    pub loopback: bool,
}

pub fn valid_device(id: &str) -> bool {
    (1..=48).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

impl DisplaySettings {
    // Whitelist the fields instead of serializing a copy of the user's main settings.
    fn arguments(&self, device: &str, launch: LaunchContext) -> io::Result<String> {
        if !valid_device(device) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "无效的设备名"));
        }
        let mapping = match self.mapping {
            Mapping::Native => "native",
            Mapping::Fit => "fit",
            Mapping::Corrected => "corrected",
            Mapping::Pixel => "pixel",
        };
        let aa = match self.antialias {
            Antialias::Gray => "gray",
            Antialias::Contrast => "contrast",
            Antialias::Mono => "mono",
        };
        let clear = match self.anim_type {
            Refresh::None => "off",
            Refresh::Stripe => "stripe",
            Refresh::Flicker => "full",
        };
        let seconds = if self.show_seconds {
            "--seconds"
        } else {
            "--minutes"
        };
        let charts = if self.smooth_charts {
            "smooth"
        } else {
            "static"
        };
        let mut target = String::new();
        if launch.fullscreen {
            target.push_str(" --fullscreen");
        }
        if launch.secondary {
            target.push_str(" --secondary");
        }
        if launch.no_receiver {
            target.push_str(" --no-receiver");
        } else if launch.loopback {
            target.push_str(" --loopback");
        }
        let stripe = &self.anim_config.stripe;
        let full = &self.anim_config.flicker;
        let on_switch = if self.clear_on_switch { "on" } else { "off" };
        Ok(format!(
            "--device={device}{target} --calibrated --ratio={}x{} --mapping={mapping} \
             --antialias={aa} --weight={} --stroke={} {seconds} --refresh={} --charts={charts} \
             --clear={clear} --clear-on-switch={on_switch} --clear-ms={} --cycles={} --clear-minutes={} \
             --stripe-ms={} --stripe-width={} --stripe-groups={}",
            self.display_ratio_w,
            self.display_ratio_h,
            self.font_weight,
            self.stroke_px,
            self.refresh_seconds,
            full.duration,
            full.cycles,
            self.clear_minutes,
            stripe.duration,
            stripe.bar_width,
            stripe.stripe_repeats
        ))
    }
}

impl SettingsFile {
    pub fn open_scripts(&self) -> io::Result<()> {
        Self::open_folder(&self.directory().join("scripts"))
    }

    pub fn export(
        &self,
        display: &DisplaySettings,
        device: &str,
        launch: LaunchContext,
    ) -> io::Result<PathBuf> {
        let args = display.arguments(device, launch)?;
        let exe = std::env::current_exe()?;
        let exe = exe
            .to_str()
            .filter(|s| !s.contains(['\r', '\n', '"']))
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "无法写入程序路径"))?;
        #[cfg(windows)]
        let (ext, script) = (
            "cmd",
            format!(
                "@echo off\r\nsetlocal DisableDelayedExpansion\r\nchcp 65001 >nul\r\n\
             set \"app=%~dp0ink-dashboard.exe\"\r\n\
             if not exist \"%app%\" set \"app={}\"\r\n\
             start \"\" \"%app%\" {args}\r\n",
                exe.replace('%', "%%")
            ),
        );
        #[cfg(not(windows))]
        let (ext, script) = ("sh", shell_launcher(exe, &args));
        let dir = self.directory().join("scripts");
        fs::create_dir_all(&dir)?;
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
        let mut temp = NamedTempFile::new_in(&dir)?;
        temp.write_all(script.as_bytes())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            temp.as_file()
                .set_permissions(fs::Permissions::from_mode(0o700))?;
        }
        temp.as_file().sync_all()?;
        for i in 0..1000 {
            let suffix = if i == 0 {
                String::new()
            } else {
                format!("-{i}")
            };
            let path = dir.join(format!("Ink-{device}-{stamp}{suffix}.{ext}"));
            match temp.persist_noclobber(&path) {
                Ok(_) => return Ok(path),
                Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => temp = e.file,
                Err(e) => return Err(e.error),
            }
        }
        Err(io::Error::new(io::ErrorKind::AlreadyExists, "同名脚本过多"))
    }
}

#[cfg(not(windows))]
fn shell_launcher(exe: &str, args: &str) -> String {
    let mut script = String::from("#!/bin/sh\ndir=$(dirname \"$0\")\napp=\"$dir/ink-dashboard\"\n");
    #[cfg(target_os = "macos")]
    script.push_str(
        "[ -x \"$app\" ] || app=\"$dir/Ink Dashboard.app/Contents/MacOS/ink-dashboard\"\n",
    );
    script.push_str(&format!(
        "[ -x \"$app\" ] || app='{}'\nexec \"$app\" {args}\n",
        exe.replace('\'', "'\\''")
    ));
    script
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Options;

    #[cfg(target_os = "macos")]
    #[test]
    fn launcher_finds_the_app_bundle_after_moving_to_another_mac() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("Portable copy");
        let exe = dir.join("Ink Dashboard.app/Contents/MacOS/ink-dashboard");
        fs::create_dir_all(exe.parent().unwrap()).unwrap();
        fs::write(&exe, "#!/bin/sh\nprintf '%s\\n' \"$@\"\n").unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
        let script = dir.join("Display.sh");
        fs::write(
            &script,
            shell_launcher("/missing/original", "--device=Desk --seconds"),
        )
        .unwrap();
        let result = std::process::Command::new("/bin/sh")
            .arg(script)
            .output()
            .unwrap();
        assert!(result.status.success());
        assert_eq!(result.stdout, b"--device=Desk\n--seconds\n");
    }

    #[test]
    fn launch_arguments_roundtrip_and_never_overwrite() {
        let mut d = DisplaySettings {
            calibrated: true,
            mapping: Mapping::Pixel,
            display_ratio_w: 1404,
            display_ratio_h: 1872,
            antialias: Antialias::Contrast,
            font_weight: 300,
            stroke_px: 3,
            show_seconds: true,
            refresh_seconds: 7,
            smooth_charts: true,
            anim_type: Refresh::Flicker,
            clear_on_switch: false,
            clear_minutes: 12,
            ..Default::default()
        };
        d.anim_config.flicker.cycles = 2;
        d.anim_config.flicker.duration = 794;
        d.anim_config.stripe.bar_width = 666;
        let launch = LaunchContext {
            fullscreen: true,
            secondary: true,
            no_receiver: true,
            loopback: false,
        };
        let args = d.arguments("Reader_01", launch).unwrap();
        let cli = Options::parse_from(args.split_whitespace().map(str::to_owned)).unwrap();
        let mut out = DisplaySettings::default();
        cli.apply(&mut out);
        assert_eq!(
            serde_json::to_value(&out).unwrap(),
            serde_json::to_value(&d).unwrap()
        );
        assert_eq!(cli.device.as_deref(), Some("Reader_01"));
        assert!(cli.calibrated && cli.fullscreen && cli.secondary && cli.port.is_none());
        let temp = tempfile::tempdir().unwrap();
        let file = SettingsFile::new(Some(temp.path().into()));
        let first = file.export(&d, "Reader_01", launch).unwrap();
        let second = file.export(&d, "Reader_01", launch).unwrap();
        assert_ne!(first, second);
        assert!(fs::read_to_string(first).unwrap().contains(&args));
        for s in [
            "",
            "a&b",
            "../file",
            "abc%PATH%",
            "a=b",
            "a b",
            "\r\n",
            "a|b",
            "中文",
        ] {
            assert!(d.arguments(s, launch).is_err());
            assert!(Options::parse_from([format!("--device={s}")]).is_err());
        }
    }
}
