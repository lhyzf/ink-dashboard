// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use sysinfo::{Disks, Networks, System};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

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
    pub gpu_model: String,
}

// 用 Arc 共享，Tauri manage 和 collector 线程共用同一份数据
struct AppState {
    system: Mutex<System>,
    disks: Mutex<Disks>,
    networks: Mutex<Networks>,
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

fn collect_system_info(state: &AppState) -> SystemInfo {
    let mut sys = state.system.lock().unwrap();
    let mut disks = state.disks.lock().unwrap();
    let mut networks = state.networks.lock().unwrap();

    sys.refresh_cpu_all();
    sys.refresh_memory();
    disks.refresh(true);
    networks.refresh(true);

    let cpu_usage: Vec<f32> = sys.cpus().iter().map(|cpu| cpu.cpu_usage()).collect();
    let cpu_model = sys
        .cpus()
        .first()
        .map(|cpu| cpu.brand().to_string())
        .unwrap_or_else(|| "Unknown".to_string());
    let cpu_cores = sys.cpus().len();

    let memory_total = sys.total_memory();
    let memory_used = sys.used_memory();

    let (disk_total, disk_used, disk_name) = if let Some(disk) = disks.iter().next() {
        let total = disk.total_space();
        let used = total - disk.available_space();
        let name = disk.name().to_str().unwrap_or("Unknown").to_string();
        (total, used, name)
    } else {
        (0, 0, "No disk".to_string())
    };

    let mut total_up: u64 = 0;
    let mut total_down: u64 = 0;
    for (_name, data) in networks.iter() {
        total_up += data.transmitted();
        total_down += data.received();
    }

    SystemInfo {
        cpu_usage,
        cpu_model,
        cpu_cores,
        memory_total,
        memory_used,
        memory_free: memory_total - memory_used,
        disk_total,
        disk_used,
        disk_name,
        network_up: total_up,
        network_down: total_down,
        gpu_model: get_gpu_info(),
    }
}

fn spawn_collector(app: AppHandle, state: Arc<AppState>) {
    let gpu_model = get_gpu_info();
    eprintln!("[collector] spawned, gpu={}", gpu_model);

    thread::spawn(move || loop {
        let mut info = collect_system_info(&state);
        info.gpu_model = gpu_model.clone();

        if let Err(e) = app.emit("sys-info", &info) {
            eprintln!("[collector] emit error: {}", e);
        }

        thread::sleep(Duration::from_secs(1));
    });
}

#[tauri::command]
fn get_system_info(state: tauri::State<Arc<AppState>>) -> SystemInfo {
    collect_system_info(state.as_ref())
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
            eprintln!("[setup] starting collector...");
            spawn_collector(app.handle().clone(), state_clone);
            eprintln!("[setup] done");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![get_system_info])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
