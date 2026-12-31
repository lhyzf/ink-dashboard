use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Instant;
use sysinfo::{Disks, Networks, System};

mod gpu;
mod memory;
pub use memory::MemoryPressure;

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct NetInterface {
    pub name: String,
    pub display: String,
    pub upload: u64,
    pub download: u64,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct DiskInfo {
    pub name: String,
    pub mount_point: String,
    pub total: u64,
    pub used: u64,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct SystemInfo {
    pub cpu_usage: Vec<f32>,
    pub cpu_model: String,
    pub cpu_cores: usize,
    pub memory_total: u64,
    pub memory_used: u64,
    pub memory_free: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_pressure: Option<MemoryPressure>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_pressure_percent: Option<u8>,
    pub disk_total: u64,
    pub disk_used: u64,
    pub disk_name: String,
    #[serde(default)]
    pub disk_list: Vec<DiskInfo>,
    pub network_list: Vec<NetInterface>,
    pub gpu_model: String,
    pub gpu_usage: f32,
    /// Absent in v1. Keep gpu_usage numeric so older receivers can still decode it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gpu_available: Option<bool>,
}

#[derive(Serialize, Deserialize)]
pub struct PushPayload {
    pub hostname: Option<String>,
    pub info: SystemInfo,
}

pub struct CollectorState {
    system: System,
    disks: Disks,
    networks: Networks,
    iface_names: HashMap<String, String>,
    gpu: gpu::Gpu,
    last_sample: Instant,
}

#[cfg(target_os = "macos")]
fn get_iface_names() -> HashMap<String, String> {
    let mut map = HashMap::new();
    let output = std::process::Command::new("/usr/sbin/networksetup")
        .args(["-listallhardwareports"])
        .output();
    if let Ok(output) = output {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut port_name = String::new();
        for line in stdout.lines() {
            if let Some(name) = line.strip_prefix("Hardware Port: ") {
                port_name = name.trim().to_string();
            } else if let Some(dev) = line.strip_prefix("Device: ") {
                let dev = dev.trim().to_string();
                if !port_name.is_empty() {
                    map.insert(dev, port_name.clone());
                    port_name.clear();
                }
            }
        }
    }
    map
}

#[cfg(not(target_os = "macos"))]
fn get_iface_names() -> HashMap<String, String> {
    HashMap::new()
}

fn iface_display(name: &str, cache: &HashMap<String, String>) -> String {
    if let Some(display) = cache.get(name) {
        display.clone()
    } else if name.starts_with("en") {
        "Ethernet".to_string()
    } else if name == "lo0" {
        "Loopback".to_string()
    } else if name.starts_with("utun") {
        "VPN".to_string()
    } else if name.starts_with("awdl") {
        "AirDrop".to_string()
    } else if name.starts_with("bridge") {
        "Bridge".to_string()
    } else if name.starts_with("vmenet") {
        "VM".to_string()
    } else if name.starts_with("llw") {
        "LowLatency".to_string()
    } else {
        name.to_string()
    }
}

fn rate(delta: u64, elapsed: f64) -> u64 {
    (delta as f64 / elapsed.max(0.001)).round() as u64
}

impl Default for CollectorState {
    fn default() -> Self {
        Self::new()
    }
}

impl CollectorState {
    pub fn new() -> Self {
        // Avoid collecting unrelated process data on dashboard startup.
        let mut collector = Self {
            system: System::new(),
            disks: Disks::new_with_refreshed_list(),
            networks: Networks::new_with_refreshed_list(),
            iface_names: get_iface_names(),
            gpu: gpu::Gpu::new(),
            last_sample: Instant::now(),
        };
        collector.system.refresh_cpu_all();
        collector.networks.refresh(true);
        collector.last_sample = Instant::now();
        collector
    }

    /// Call after a warm-up interval so CPU and network deltas are meaningful.
    pub fn collect(&mut self) -> SystemInfo {
        self.system.refresh_cpu_usage();
        let memory = memory::collect(&mut self.system);
        self.networks.refresh(true);
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_sample).as_secs_f64();
        self.last_sample = now;
        self.disks.refresh(true);

        let cpus = self.system.cpus();
        let disk_list: Vec<_> = self
            .disks
            .iter()
            .map(|disk| DiskInfo {
                name: disk.name().to_string_lossy().into_owned(),
                mount_point: disk.mount_point().to_string_lossy().into_owned(),
                total: disk.total_space(),
                used: disk.total_space().saturating_sub(disk.available_space()),
            })
            .collect();
        let first = disk_list.first();

        let mut network_list: Vec<_> = self
            .networks
            .iter()
            .map(|(name, data)| NetInterface {
                name: name.clone(),
                display: iface_display(name, &self.iface_names),
                upload: rate(data.transmitted(), elapsed),
                download: rate(data.received(), elapsed),
            })
            .collect();
        network_list.sort_by(|a, b| a.name.cmp(&b.name));
        let usage = self.gpu.usage();

        SystemInfo {
            cpu_usage: cpus.iter().map(|cpu| cpu.cpu_usage()).collect(),
            cpu_model: cpus
                .first()
                .map(|cpu| cpu.brand().trim().to_string())
                .unwrap_or_default(),
            cpu_cores: cpus.len(),
            memory_total: memory.total,
            memory_used: memory.used,
            memory_free: memory.total.saturating_sub(memory.used),
            memory_pressure: memory.pressure,
            memory_pressure_percent: memory.pressure_percent,
            disk_total: first.map_or(0, |d| d.total),
            disk_used: first.map_or(0, |d| d.used),
            disk_name: first.map(|d| d.name.clone()).unwrap_or_default(),
            disk_list,
            network_list,
            gpu_model: self.gpu.model.clone(),
            gpu_usage: usage.unwrap_or_default(),
            gpu_available: Some(usage.is_some()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_uses_actual_elapsed_seconds() {
        assert_eq!(rate(100, 2.5), 40);
        assert_eq!(rate(1024, 0.5), 2048);
        assert_eq!(rate(0, 1.0), 0);
    }

    #[test]
    fn accepts_legacy_push_without_disk_list_gpu_flag_or_memory_pressure() {
        let mut value = serde_json::to_value(SystemInfo::default()).unwrap();
        assert!(value.get("memory_pressure").is_none());
        assert!(value.get("memory_pressure_percent").is_none());
        value.as_object_mut().unwrap().remove("disk_list");
        let info: SystemInfo = serde_json::from_value(value).unwrap();
        assert!(info.disk_list.is_empty());
        assert_eq!(info.gpu_available, None);
        assert_eq!(info.memory_pressure, None);
        assert_eq!(info.memory_pressure_percent, None);
    }
}
