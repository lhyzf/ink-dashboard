#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::Gpu;

#[cfg(not(windows))]
pub struct Gpu {
    pub model: String,
    #[cfg(target_os = "linux")]
    busy_path: Option<std::path::PathBuf>,
}

#[cfg(target_os = "macos")]
impl Gpu {
    pub fn new() -> Self {
        let model = std::process::Command::new("/usr/sbin/system_profiler")
            .arg("SPDisplaysDataType")
            .output()
            .ok()
            .and_then(|out| {
                String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .find_map(|line| line.trim().strip_prefix("Chipset Model:"))
                    .map(|model| model.trim().to_string())
            })
            .unwrap_or_default();
        Self { model }
    }

    pub fn usage(&self) -> Option<f32> {
        let output = std::process::Command::new("/usr/sbin/ioreg")
            .args(["-r", "-c", "IOAccelerator", "-d", "4"])
            .output()
            .ok()?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let value = stdout
            .split_once("\"Device Utilization %\"")?
            .1
            .trim_start()
            .strip_prefix('=')?
            .trim_start();
        value
            .chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
            .parse()
            .ok()
    }
}

#[cfg(target_os = "linux")]
impl Gpu {
    pub fn new() -> Self {
        let busy_path = std::fs::read_dir("/sys/class/drm")
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path().join("device/gpu_busy_percent"))
            .find(|path| path.is_file());
        let model = busy_path
            .as_ref()
            .and_then(|path| std::fs::read_to_string(path.with_file_name("product_name")).ok())
            .map(|name| name.trim().to_owned())
            .unwrap_or_default();
        Self { model, busy_path }
    }

    pub fn usage(&self) -> Option<f32> {
        std::fs::read_to_string(self.busy_path.as_ref()?)
            .ok()?
            .trim()
            .parse()
            .ok()
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
impl Gpu {
    pub fn new() -> Self {
        Self {
            model: String::new(),
        }
    }
    pub fn usage(&self) -> Option<f32> {
        None
    }
}
