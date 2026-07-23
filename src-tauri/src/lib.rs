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
    pub network_up: u64,
    pub network_down: u64,
    pub network_name: String,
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
    // 从 IOAccelerator 读取 Apple GPU 利用率（无需 sudo）
    let output = Command::new("ioreg")
        .args(["-r", "-c", "IOAccelerator", "-d", "4"])
        .output();

    match output {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                if let Some(pos) = line.find("\"Device Utilization %\"") {
                    let rest = &line[pos + 22..];
                    // 格式: "Device Utilization %"=35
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

fn collect_fast(state: &AppState) -> (Vec<f32>, u64, u64, u64, u64, String) {
    let mut sys = state.system.lock().unwrap();
    let mut networks = state.networks.lock().unwrap();

    sys.refresh_cpu_all();
    sys.refresh_memory();
    networks.refresh(true);

    let cpu_usage: Vec<f32> = sys.cpus().iter().map(|cpu| cpu.cpu_usage()).collect();
    let mem_total = sys.total_memory();
    let mem_used = sys.used_memory();

    let mut total_up: u64 = 0;
    let mut total_down: u64 = 0;
    let mut net_name = String::new();
    for (name, data) in networks.iter() {
        total_up += data.transmitted();
        total_down += data.received();
        // 取第一个非 lo 的有流量接口
        if net_name.is_empty() && name != "lo0" && (data.transmitted() > 0 || data.received() > 0) {
            net_name = name.clone();
        }
    }
    if net_name.is_empty() {
        net_name = "lo0".to_string();
    }

    (cpu_usage, mem_total, mem_used, total_up, total_down, net_name)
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

    eprintln!("[collector] spawned, gpu={}", cached.gpu_model);

    let mut tick: u64 = 0;
    let mut disk_total: u64 = 0;
    let mut disk_used: u64 = 0;

    thread::spawn(move || loop {
        let (cpu_usage, mem_total, mem_used, net_up, net_down, net_name) = collect_fast(&state);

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
            network_up: net_up,
            network_down: net_down,
            network_name: net_name.clone(),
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
    let (cpu_usage, mem_total, mem_used, net_up, net_down, net_name) = collect_fast(&state);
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
        network_up: net_up,
        network_down: net_down,
        network_name: net_name,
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
