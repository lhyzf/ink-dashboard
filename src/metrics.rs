use crate::config::{Kind, Module};
use ink_collector::{DiskInfo, MemoryPressure, NetInterface, SystemInfo};
use std::{collections::VecDeque, sync::Arc, time::Instant};

pub const POINTS: usize = 60;
const GIB: f64 = 1_073_741_824.;

#[derive(Clone, Default)]
pub struct History {
    samples: VecDeque<Arc<SystemInfo>>,
    last_seen: Option<Instant>,
}

impl History {
    pub fn update(&mut self, seen: Instant, info: Arc<SystemInfo>) {
        if self.last_seen == Some(seen) {
            return;
        }
        if self.last_seen.is_some_and(|previous| {
            seen.saturating_duration_since(previous) >= crate::sources::OFFLINE
        }) {
            self.samples.clear();
        }
        if self.samples.len() == POINTS {
            self.samples.pop_front();
        }
        self.samples.push_back(info);
        self.last_seen = Some(seen);
    }

    pub fn latest(&self) -> Option<&SystemInfo> {
        self.samples.back().map(AsRef::as_ref)
    }

    /// Keep outgoing samples until the last animation frame. Source changes,
    /// repeated samples and gaps with no overlap have no continuous motion.
    pub fn scrolling_from(&self, previous: &Self) -> Option<(Self, usize)> {
        let last = previous.samples.back()?;
        let steps = self
            .samples
            .iter()
            .rev()
            .position(|sample| Arc::ptr_eq(sample, last))?;
        if steps == 0 {
            return None;
        }
        let mut combined = previous.clone();
        combined.samples.extend(
            self.samples
                .iter()
                .skip(self.samples.len() - steps)
                .cloned(),
        );
        combined.last_seen = self.last_seen;
        Some((combined, steps))
    }

    fn interface(&self, info: &SystemInfo) -> Option<String> {
        // Use the busiest interface over the whole visible history, not a different one for each point.
        let mut traffic = std::collections::HashMap::<&str, u128>::new();
        for sample in self.samples.iter().rev().take(POINTS) {
            for net in &sample.network_list {
                *traffic.entry(&net.name).or_default() += net.download as u128 + net.upload as u128;
            }
        }
        info.network_list
            .iter()
            .max_by_key(|net| {
                let name = net.name.to_ascii_lowercase();
                let physical = name != "lo" && name != "lo0" && !name.contains("loopback");
                (
                    physical,
                    traffic.get(net.name.as_str()).copied().unwrap_or(0),
                )
            })
            .map(|net| net.name.clone())
    }

    pub fn read(&self, module: &Module) -> Reading {
        let mut result = Reading::default();
        let Some(info) = self.latest() else {
            result.detail = "等待采样".into();
            return result;
        };
        let target = if module.kind == Kind::Network && module.target.is_empty() {
            self.interface(info).unwrap_or_default()
        } else {
            module.target.clone()
        };
        result.detail = match module.kind {
            Kind::Cpu => {
                let model = info.cpu_model.trim();
                let cores = info.cpu_cores.max(info.cpu_usage.len());
                match (model, cores) {
                    ("", 0) => "暂无 CPU 信息".to_owned(),
                    ("", n) => format!("{n} 个逻辑核心"),
                    (_, 0) => model.to_owned(),
                    (_, n) => format!("{model} · {n} 个逻辑核心"),
                }
            }
            Kind::Gpu => {
                if !gpu_available(info) {
                    "暂无 GPU 读数".into()
                } else if info.gpu_model.is_empty() {
                    "图形处理器".into()
                } else {
                    info.gpu_model.clone()
                }
            }
            Kind::Memory => {
                result.pressure = memory_pressure(info);
                capacity(info.memory_used, info.memory_total)
            }
            Kind::Disk => {
                if let Some(disk) = find_disk(&info.disk_list, &target) {
                    result.device = disk_label(disk);
                    capacity(disk.used, disk.total)
                } else {
                    unavailable(&target)
                }
            }
            Kind::Network => {
                if let Some(iface) = network(info, &target) {
                    result.network = Some((rate(iface.download), rate(iface.upload)));
                    network_label(iface)
                } else {
                    unavailable(&target)
                }
            }
        };
        result.value = value(info, module.kind, &target);
        if module.chart {
            for sample in &self.samples {
                result.series.push(value(sample, module.kind, &target));
                if module.kind == Kind::Network {
                    result
                        .upload
                        .push(network(sample, &target).map(|net| net.upload as f32));
                }
            }
        }
        result
    }
}

#[derive(Default)]
pub struct Reading {
    pub value: Option<f32>,
    pub detail: String,
    pub pressure: Option<String>,
    pub device: String,
    pub network: Option<(String, String)>,
    pub series: Vec<Option<f32>>,
    pub upload: Vec<Option<f32>>,
}

fn memory_pressure(info: &SystemInfo) -> Option<String> {
    let level = info.memory_pressure.map(|pressure| match pressure {
        MemoryPressure::Normal => "正常",
        MemoryPressure::Warning => "警告",
        MemoryPressure::Critical => "危急",
    });
    match (level, info.memory_pressure_percent.filter(|&p| p <= 100)) {
        (Some(level), Some(p)) => Some(format!("压力 {p}% {level}")),
        (Some(level), None) => Some(format!("压力{level}")),
        (None, Some(p)) => Some(format!("压力 {p}%")),
        (None, None) => None,
    }
}

fn unavailable(target: &str) -> String {
    if target.is_empty() {
        "暂无设备".into()
    } else {
        format!("未连接 · {target}")
    }
}

fn gpu_available(info: &SystemInfo) -> bool {
    info.gpu_available.unwrap_or(!matches!(
        info.gpu_model.as_str(),
        "" | "Unknown GPU" | "GPU info unavailable"
    ))
}

fn percent(used: u64, total: u64) -> Option<f32> {
    (total != 0).then(|| 100. * used.min(total) as f32 / total as f32)
}

fn value(info: &SystemInfo, kind: Kind, target: &str) -> Option<f32> {
    match kind {
        Kind::Cpu => (!info.cpu_usage.is_empty())
            .then(|| info.cpu_usage.iter().sum::<f32>() / info.cpu_usage.len() as f32),
        Kind::Gpu => gpu_available(info).then_some(info.gpu_usage),
        Kind::Memory => percent(info.memory_used, info.memory_total),
        Kind::Disk => {
            let disk = find_disk(&info.disk_list, target)?;
            percent(disk.used, disk.total)
        }
        Kind::Network => network(info, target).map(|net| net.download as f32),
    }
}

fn network<'a>(info: &'a SystemInfo, target: &str) -> Option<&'a NetInterface> {
    info.network_list.iter().find(|net| net.name == target)
}

pub fn network_label(net: &NetInterface) -> String {
    if net.display.is_empty() || net.display == net.name {
        net.name.clone()
    } else {
        format!("{} · {}", net.display, net.name)
    }
}

pub fn disk_label(disk: &DiskInfo) -> String {
    if disk.name.is_empty() {
        disk.mount_point.clone()
    } else if disk.mount_point.is_empty() || disk.name == disk.mount_point {
        disk.name.clone()
    } else {
        format!("{} · {}", disk.name, disk.mount_point)
    }
}

pub fn disk_key(disk: &DiskInfo) -> String {
    if disk.mount_point.is_empty() {
        disk.name.clone()
    } else {
        format!("{}@{}", disk.name, disk.mount_point)
    }
}

pub fn find_disk<'a>(disks: &'a [DiskInfo], key: &str) -> Option<&'a DiskInfo> {
    if key.is_empty() {
        return disks
            .iter()
            .find(|disk| disk.mount_point == "/" || disk.mount_point.eq_ignore_ascii_case("C:\\"))
            .or_else(|| disks.first());
    }
    // A label might itself contain '@'. Match name and mount without splitting drive letters.
    disks
        .iter()
        .find(|disk| disk_key(disk) == key)
        .or_else(|| disks.iter().find(|disk| disk.name == key))
}

fn capacity(used: u64, total: u64) -> String {
    if total == 0 {
        return "暂无容量数据".into();
    }
    let (unit, suffix) = if total as f64 >= 1024. * GIB {
        (1024. * GIB, "TiB")
    } else {
        (GIB, "GiB")
    };
    let total = format!("{:.1}", total as f64 / unit);
    let total = total.strip_suffix(".0").unwrap_or(&total);
    format!("{:.1} / {total} {suffix}", used as f64 / unit)
}

pub fn rate(bytes: u64) -> String {
    let mut speed = bytes as f64;
    let mut unit = "B/s";
    for next in ["KiB/s", "MiB/s", "GiB/s", "TiB/s"] {
        if speed < 1024. {
            break;
        }
        speed /= 1024.;
        unit = next;
    }
    if speed >= 100. || bytes < 1024 {
        format!("{speed:.0} {unit}")
    } else {
        format!("{speed:.1} {unit}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn memory_pressure_is_an_optional_label_and_never_changes_the_usage_chart() {
        let mut history = History::default();
        let start = Instant::now();
        for (i, (level, percent, label)) in [
            (
                Some(MemoryPressure::Warning),
                Some(62),
                Some("压力 62% 警告"),
            ),
            (Some(MemoryPressure::Critical), None, Some("压力危急")),
            (None, Some(0), Some("压力 0%")),
            (Some(MemoryPressure::Normal), Some(101), Some("压力正常")),
            (None, None, None),
        ]
        .into_iter()
        .enumerate()
        {
            let sample = SystemInfo {
                memory_total: 16 << 30,
                memory_used: 12 << 30,
                memory_pressure: level,
                memory_pressure_percent: percent,
                ..Default::default()
            };
            history.update(start + Duration::from_secs(i as u64), Arc::new(sample));
            for chart in [false, true] {
                let reading = history.read(&Module::new(Kind::Memory, chart));
                assert_eq!(reading.pressure.as_deref(), label);
                assert_eq!(reading.value, Some(75.));
                assert_eq!(reading.detail, "12.0 / 16 GiB");
                if chart {
                    assert_eq!(reading.series, vec![Some(75.); i + 1]);
                }
            }
            assert!(
                history
                    .read(&Module::new(Kind::Cpu, false))
                    .pressure
                    .is_none()
            );
        }
    }

    #[test]
    fn duplicate_volumes_and_missing_devices_do_not_alias() {
        let disks = ["C:\\", "D:\\"].map(|mount| DiskInfo {
            name: "Work@Lab".into(),
            mount_point: mount.into(),
            ..Default::default()
        });
        assert_eq!(
            find_disk(&disks, "Work@Lab@D:\\").unwrap().mount_point,
            "D:\\"
        );
        assert_eq!(find_disk(&disks, "Work@Lab").unwrap().mount_point, "C:\\");
        assert!(find_disk(&disks, "Work@Lab@E:\\").is_none());
    }

    #[test]
    fn history_skips_duplicate_snapshots_and_resets_after_an_outage() {
        let mut history = History::default();
        let start = Instant::now();
        let sample = Arc::new(SystemInfo {
            cpu_usage: vec![20., 80.],
            ..Default::default()
        });
        for second in 0..70 {
            let now = start + Duration::from_secs(second);
            for _ in 0..2 {
                history.update(now, sample.clone());
            }
        }
        let module = Module::new(Kind::Cpu, true);
        assert_eq!(history.read(&module).series, vec![Some(50.); 60]);
        history.update(start + Duration::from_secs(90), sample);
        assert_eq!(history.read(&module).series, vec![Some(50.)]);
        assert!(
            history
                .read(&Module::new(Kind::Memory, true))
                .value
                .is_none()
        );
    }

    #[test]
    fn network_uses_one_interface_across_both_lines_and_marks_missing_samples() {
        let mut history = History::default();
        let start = Instant::now();
        for (i, name) in ["A", "B", "A"].into_iter().enumerate() {
            let info = SystemInfo {
                network_list: vec![NetInterface {
                    name: name.into(),
                    upload: 1,
                    download: 1024,
                    ..Default::default()
                }],
                ..Default::default()
            };
            history.update(start + Duration::from_secs(i as u64), Arc::new(info));
        }
        let reading = history.read(&Module::new(Kind::Network, true));
        assert_eq!(reading.series, vec![Some(1024.), None, Some(1024.)]);
        assert_eq!(reading.upload, vec![Some(1.), None, Some(1.)]);
        assert_eq!(reading.network.unwrap().0, "1.0 KiB/s");
    }
}
