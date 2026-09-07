use serde::{Deserialize, Serialize};
use sysinfo::{Disks, Networks, System};
use std::collections::HashMap;
use std::process::Command;

#[derive(Serialize, Deserialize, Clone)]
pub struct NetInterface {
    pub name: String,
    pub display: String,
    pub upload: u64,
    pub download: u64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct DiskInfo {
    pub name: String,
    pub mount_point: String,
    pub total: u64,
    pub used: u64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct SystemInfo {
    pub cpu_usage: Vec<f32>,
    pub cpu_model: String,
    pub cpu_cores: usize,
    pub memory_total: u64,
    pub memory_used: u64,
    pub memory_free: u64,
    pub disk_total: u64,
    pub disk_used: u64,
    pub disk_name: String,
    #[serde(default)]
    pub disk_list: Vec<DiskInfo>,
    pub network_list: Vec<NetInterface>,
    pub gpu_model: String,
    pub gpu_usage: f32,
}

pub struct CollectorState {
    pub system: System,
    pub disks: Disks,
    pub networks: Networks,
    pub iface_names: HashMap<String, String>,
    pub gpu_model: String,
    pub disk_name: String,
}

pub fn get_iface_names() -> HashMap<String, String> {
    let mut map = HashMap::new();
    let output = Command::new("networksetup")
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

fn iface_display(name: &str, cache: &HashMap<String, String>) -> String {
    if let Some(display) = cache.get(name) {
        display.clone()
    } else if name.starts_with("en") { "Ethernet".to_string() }
    else if name == "lo0" { "Loopback".to_string() }
    else if name.starts_with("utun") { "VPN".to_string() }
    else if name.starts_with("awdl") { "AirDrop".to_string() }
    else if name.starts_with("bridge") { "Bridge".to_string() }
    else if name.starts_with("vmenet") { "VM".to_string() }
    else if name.starts_with("llw") { "LowLatency".to_string() }
    else { name.to_string() }
}

pub fn get_gpu_info() -> String {
    let output = Command::new("system_profiler")
        .arg("SPDisplaysDataType")
        .output();
    match output {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                let line = line.trim();
                if line.starts_with("Chipset Model:") || line.contains("Chipset Model:") {
                    return line.replace("Chipset Model:", "").trim().to_string();
                }
            }
            "Unknown GPU".to_string()
        }
        Err(_) => "GPU info unavailable".to_string(),
    }
}

pub fn get_gpu_usage() -> f32 {
    let output = Command::new("ioreg")
        .args(["-r", "-c", "IOAccelerator", "-d", "4"])
        .output();
    match output {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                if let Some(pos) = line.find("\"Device Utilization %\"") {
                    let rest = &line[pos + 22..];
                    if let Some(eq_pos) = rest.find('=') {
                        let after_eq = &rest[eq_pos + 1..];
                        let num: String = after_eq
                            .trim()
                            .chars()
                            .take_while(|c| c.is_ascii_digit())
                            .collect();
                        if let Ok(v) = num.parse::<f32>() {
                            return v;
                        }
                    }
                }
            }
            0.0
        }
        Err(_) => 0.0,
    }
}

impl CollectorState {
    pub fn new() -> Self {
        Self {
            system: System::new_all(),
            disks: Disks::new_with_refreshed_list(),
            networks: Networks::new_with_refreshed_list(),
            iface_names: get_iface_names(),
            gpu_model: get_gpu_info(),
            disk_name: {
                let disks = Disks::new_with_refreshed_list();
                disks.iter().next()
                    .map(|d| d.name().to_str().unwrap_or("Unknown").to_string())
                    .unwrap_or_else(|| "No disk".to_string())
            },
        }
    }

    /// 预热一次 refresh
    pub fn warmup(&mut self) {
        self.system.refresh_cpu_all();
        self.networks.refresh(true);
    }

    /// 采集一次系统信息（transmitted/received 已是 delta）
    pub fn collect(&mut self) -> SystemInfo {
        self.system.refresh_cpu_all();
        self.system.refresh_memory();
        self.networks.refresh(true);
        self.disks.refresh(true);

        let cpu_usage: Vec<f32> = self.system.cpus().iter().map(|c| c.cpu_usage()).collect();
        let cpu_model = self.system.cpus().first()
            .map(|c| c.brand().to_string())
            .unwrap_or_else(|| "Unknown".to_string());
        let cpu_cores = self.system.cpus().len();
        let mem_total = self.system.total_memory();
        let mem_used = self.system.used_memory();

        // Build disk_list from all disks (deduplicated by name)
        let mut disk_list: Vec<DiskInfo> = Vec::new();
        for disk in self.disks.iter() {
            let name = disk.name().to_str().unwrap_or("Unknown").to_string();
            if disk_list.iter().any(|d| d.name == name) { continue; }
            disk_list.push(DiskInfo {
                name,
                mount_point: disk.mount_point().to_str().unwrap_or("").to_string(),
                total: disk.total_space(),
                used: disk.total_space() - disk.available_space(),
            });
        }

        // Keep backward compat fields from first disk
        let first = self.disks.iter().next();
        let disk_total = first.map(|d| d.total_space()).unwrap_or(0);
        let disk_used = first.map(|d| d.total_space() - d.available_space()).unwrap_or(0);

        let mut net_list: Vec<NetInterface> = self.networks
            .iter()
            .map(|(name, data)| NetInterface {
                name: name.clone(),
                display: iface_display(name, &self.iface_names),
                upload: data.transmitted(),
                download: data.received(),
            })
            .collect();
        net_list.sort_by(|a, b| {
            let a_en = a.name.starts_with("en");
            let b_en = b.name.starts_with("en");
            b_en.cmp(&a_en).then_with(|| a.name.cmp(&b.name))
        });

        SystemInfo {
            cpu_usage,
            cpu_model,
            cpu_cores,
            memory_total: mem_total,
            memory_used: mem_used,
            memory_free: mem_total.saturating_sub(mem_used),
            disk_total,
            disk_used,
            disk_name: self.disk_name.clone(),
            disk_list,
            network_list: net_list,
            gpu_model: self.gpu_model.clone(),
            gpu_usage: get_gpu_usage(),
        }
    }
}
