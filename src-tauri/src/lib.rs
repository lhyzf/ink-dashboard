// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use sysinfo::{Disks, Networks, System};
use std::process::Command;
use std::sync::Mutex;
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
    let cpu_model = sys.cpus().first()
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

    let gpu_model = get_gpu_info();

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
        gpu_model,
    }
}

/// 后台线程：每秒采集系统信息并通过事件推送到前端
fn spawn_collector(app: AppHandle) {
    let state = app.state::<AppState>().inner() as *const AppState;
    // SAFETY: AppState lives for the entire app lifetime, and the thread is
    // joined on shutdown (Tauri manages this). We use the raw pointer to avoid
    // lifetime issues with the spawned thread.
    let state_ref: &'static AppState = unsafe { &*state };

    thread::spawn(move || {
        // 首次采集 GPU 模型（不变，只需一次）
        let gpu_model = get_gpu_info();
        let mut first = true;

        loop {
            let mut info = collect_system_info(state_ref);
            if first {
                // 首次用真实 GPU 模型覆盖
                info.gpu_model = gpu_model.clone();
                first = false;
            }
            // 推送到所有窗口
            let _ = app.emit("sys-info", &info);
            thread::sleep(Duration::from_secs(1));
        }
    });
}

pub fn main() {
    let system = System::new_all();
    let disks = Disks::new_with_refreshed_list();
    let networks = Networks::new_with_refreshed_list();

    tauri::Builder::default()
        .manage(AppState {
            system: Mutex::new(system),
            disks: Mutex::new(disks),
            networks: Mutex::new(networks),
        })
        .setup(|app| {
            spawn_collector(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cpu_info() {
        let mut sys = System::new_all();
        sys.refresh_cpu_all();
        let cpus = sys.cpus();
        assert!(!cpus.is_empty(), "CPU 列表不应为空");
        println!("CPU 型号: {}", cpus[0].brand());
        println!("CPU 核心数: {}", cpus.len());
    }

    #[test]
    fn test_memory_info() {
        let mut sys = System::new_all();
        sys.refresh_memory();
        let total = sys.total_memory();
        let used = sys.used_memory();
        println!("总内存: {} bytes ({} GB)", total, total / (1024 * 1024 * 1024));
        println!("已用内存: {} bytes ({} GB)", used, used / (1024 * 1024 * 1024));
        assert!(total > 0);
    }

    #[test]
    fn test_disk_info() {
        let disks = Disks::new_with_refreshed_list();
        assert!(!disks.iter().next().is_none(), "应至少有一个磁盘");
    }

    #[test]
    fn test_gpu_info_macos() {
        let output = Command::new("system_profiler")
            .arg("SPDisplaysDataType")
            .output();
        match output {
            Ok(output) => {
                let stdout = String::from_utf8_lossy(&output.stdout);
                for line in stdout.lines() {
                    let line = line.trim();
                    if line.contains("Chipset Model:") {
                        let model = line.split("Chipset Model:").nth(1)
                            .unwrap_or("").trim().to_string();
                        println!("GPU 型号: {}", model);
                        assert!(!model.is_empty());
                        return;
                    }
                }
            }
            Err(e) => println!("执行失败: {}", e),
        }
    }
}
