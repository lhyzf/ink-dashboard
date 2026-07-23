// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use sysinfo::{Disks, Networks, System};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

#[derive(Serialize, Clone)]
pub struct NetInterface {
    pub name: String,
    pub display: String, // 显示名（如 "Wi-Fi"）
    pub upload: u64,     // 本秒上传字节
    pub download: u64,   // 本秒下载字节
}

#[derive(Serialize, Clone)]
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
    pub network_list: Vec<NetInterface>,
    pub gpu_model: String,
    pub gpu_usage: f32,
}

struct AppState {
    system: Mutex<System>,
    disks: Mutex<Disks>,
    networks: Mutex<Networks>,
}

struct CachedInfo {
    cpu_model: String,
    cpu_cores: usize,
    gpu_model: String,
    disk_name: String,
}

/// 接口名 → 显示名（参考 stats）
fn iface_display_name(name: &str) -> &str {
    if name.starts_with("en") {
        // en0 通常是 Wi-Fi，en1 通常是 Ethernet
        // 简单规则：en0 = Wi-Fi，其他 en* = Ethernet
        if name == "en0" { "Wi-Fi" } else { "Ethernet" }
    } else if name == "lo0" {
        "Loopback"
    } else if name.starts_with("utun") {
        "VPN"
    } else if name.starts_with("awdl") {
        "AirDrop"
    } else if name.starts_with("bridge") {
        "Bridge"
    } else if name.starts_with("vmenet") {
        "VM"
    } else if name.starts_with("llw") {
        "LowLatency"
    } else {
        name
    }
}

/// 是否是需要过滤的虚拟接口
fn should_filter(name: &str) -> bool {
    // 过滤：lo0, awdl, llw, vmenet, bridge, utun
    name == "lo0"
        || name.starts_with("awdl")
        || name.starts_with("llw")
        || name.starts_with("vmenet")
        || name.starts_with("bridge")
        || name.starts_with("utun")
}

fn get_gpu_info() -> String {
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

fn get_gpu_usage() -> f32 {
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

fn collect_fast(state: &AppState) -> (Vec<f32>, u64, u64, Vec<NetInterface>) {
    let mut sys = state.system.lock().unwrap();
    let mut networks = state.networks.lock().unwrap();

    sys.refresh_cpu_all();
    sys.refresh_memory();
    // refresh 后 transmitted()/received() 就是自上次 refresh 以来的增量
    networks.refresh(true);

    let cpu_usage: Vec<f32> = sys.cpus().iter().map(|cpu| cpu.cpu_usage()).collect();
    let mem_total = sys.total_memory();
    let mem_used = sys.used_memory();

    // sysinfo 的 transmitted()/received() 已经是 delta（本次 refresh 间隔内的字节数）
    let mut net_list: Vec<NetInterface> = networks
        .iter()
        .filter(|(name, _)| !should_filter(name))
        .map(|(name, data)| NetInterface {
            name: name.clone(),
            display: iface_display_name(name).to_string(),
            upload: data.transmitted(),
            download: data.received(),
        })
        .collect();

    // 排序：en* 物理接口优先
    net_list.sort_by(|a, b| {
        let a_en = a.name.starts_with("en");
        let b_en = b.name.starts_with("en");
        b_en.cmp(&a_en).then_with(|| a.name.cmp(&b.name))
    });

    (cpu_usage, mem_total, mem_used, net_list)
}

fn collect_disk(state: &AppState) -> (u64, u64) {
    let mut disks = state.disks.lock().unwrap();
    disks.refresh(true);
    if let Some(disk) = disks.iter().next() {
        let total = disk.total_space();
        let used = total - disk.available_space();
        (total, used)
    } else {
        (0, 0)
    }
}

fn spawn_collector(app: AppHandle, state: Arc<AppState>) {
    let cached = {
        let sys = state.system.lock().unwrap();
        let cpu_model = sys
            .cpus()
            .first()
            .map(|c| c.brand().to_string())
            .unwrap_or_else(|| "Unknown".to_string());
        let cpu_cores = sys.cpus().len();
        let disk_name = {
            let disks = state.disks.lock().unwrap();
            disks
                .iter()
                .next()
                .map(|d| d.name().to_str().unwrap_or("Unknown").to_string())
                .unwrap_or_else(|| "No disk".to_string())
        };
        CachedInfo {
            cpu_model,
            cpu_cores,
            gpu_model: get_gpu_info(),
            disk_name,
        }
    };

    let mut tick: u64 = 0;
    let mut disk_total: u64 = 0;
    let mut disk_used: u64 = 0;

    // 预热一次 refresh，让第一次 emit 的 delta 有基准
    {
        let mut networks = state.networks.lock().unwrap();
        networks.refresh(true);
    }
    let mut sys = state.system.lock().unwrap();
    sys.refresh_cpu_all();
    drop(sys);
    thread::sleep(Duration::from_secs(1));

    thread::spawn(move || loop {
        let (cpu_usage, mem_total, mem_used, network_list) = collect_fast(&state);

        if tick % 10 == 0 {
            let (t, u) = collect_disk(&state);
            disk_total = t;
            disk_used = u;
        }

        let info = SystemInfo {
            cpu_usage,
            cpu_model: cached.cpu_model.clone(),
            cpu_cores: cached.cpu_cores,
            memory_total: mem_total,
            memory_used: mem_used,
            memory_free: mem_total.saturating_sub(mem_used),
            disk_total,
            disk_used,
            disk_name: cached.disk_name.clone(),
            network_list,
            gpu_model: cached.gpu_model.clone(),
            gpu_usage: get_gpu_usage(),
        };

        let _ = app.emit("sys-info", &info);

        tick += 1;
        thread::sleep(Duration::from_secs(1));
    });
}

#[tauri::command]
fn get_system_info(state: tauri::State<Arc<AppState>>) -> SystemInfo {
    let (cpu_usage, mem_total, mem_used, network_list) = collect_fast(&state);
    let (disk_total, disk_used) = collect_disk(&state);
    let sys = state.system.lock().unwrap();
    SystemInfo {
        cpu_usage,
        cpu_model: sys
            .cpus()
            .first()
            .map(|c| c.brand().to_string())
            .unwrap_or_default(),
        cpu_cores: sys.cpus().len(),
        memory_total: mem_total,
        memory_used: mem_used,
        memory_free: mem_total.saturating_sub(mem_used),
        disk_total,
        disk_used,
        disk_name: String::new(),
        network_list,
        gpu_model: get_gpu_info(),
        gpu_usage: get_gpu_usage(),
    }
}

pub fn main() {
    let system = System::new_all();
    let disks = Disks::new_with_refreshed_list();
    let networks = Networks::new_with_refreshed_list();

    let state = Arc::new(AppState {
        system: Mutex::new(system),
        disks: Mutex::new(disks),
        networks: Mutex::new(networks),
    });

    let state_clone = state.clone();

    tauri::Builder::default()
        .manage(state)
        .setup(move |app| {
            spawn_collector(app.handle().clone(), state_clone);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![get_system_info])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
