// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use sysinfo::{Disks, Networks, System};
use std::process::Command;
use std::sync::Mutex;
use tauri::State;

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
    // macOS: 使用 system_profiler 获取 GPU 信息
    let output = Command::new("system_profiler")
        .arg("SPDisplaysDataType")
        .output();
    
    match output {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            // 解析 GPU 型号
            for line in stdout.lines() {
                let line = line.trim();
                if line.starts_with("Chipset Model:") || line.contains("Chipset Model:") {
                    return line.replace("Chipset Model:", "").trim().to_string();
                }
                if line.contains("Chipset Model:") {
                    return line.split("Chipset Model:").nth(1)
                        .unwrap_or("")
                        .trim()
                        .to_string();
                }
            }
            "Unknown GPU".to_string()
        }
        Err(_) => "GPU info unavailable".to_string()
    }
}

#[tauri::command]
fn get_system_info(state: State<AppState>) -> SystemInfo {
    let mut sys = state.system.lock().unwrap();
    let mut disks = state.disks.lock().unwrap();
    let mut networks = state.networks.lock().unwrap();
    
    // 刷新所有数据
    sys.refresh_cpu_all();
    sys.refresh_memory();
    disks.refresh(true);
    networks.refresh(true);

    // CPU
    let cpu_usage: Vec<f32> = sys.cpus().iter().map(|cpu| cpu.cpu_usage()).collect();
    let cpu_model = sys
        .cpus()
        .first()
        .map(|cpu| cpu.brand().to_string())
        .unwrap_or_else(|| "Unknown".to_string());
    let cpu_cores = sys.cpus().len();

    // Memory (in bytes)
    let memory_total = sys.total_memory();
    let memory_used = sys.used_memory();

    // Disk
    let (disk_total, disk_used, disk_name) = if let Some(disk) = disks.iter().next() {
        let total = disk.total_space();
        let used = total - disk.available_space();
        let name = disk.name().to_str().unwrap_or("Unknown").to_string();
        (total, used, name)
    } else {
        (0, 0, "No disk".to_string())
    };

    // Network - 使用 received/transmitted (自上次刷新以来的数据)
    let mut total_up: u64 = 0;
    let mut total_down: u64 = 0;

    for (_name, data) in networks.iter() {
        total_up += data.transmitted();
        total_down += data.received();
    }

    // GPU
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
        .invoke_handler(tauri::generate_handler![get_system_info])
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

        let first_cpu = &cpus[0];
        println!("CPU 型号: {}", first_cpu.brand());
        println!("CPU 核心数: {}", cpus.len());

        let usage: Vec<f32> = cpus.iter().map(|cpu| cpu.cpu_usage()).collect();
        println!("CPU 使用率: {:?}", usage);
    }

    #[test]
    fn test_memory_info() {
        let mut sys = System::new_all();
        sys.refresh_memory();

        let total = sys.total_memory();
        let used = sys.used_memory();

        println!(
            "总内存: {} bytes ({} GB)",
            total,
            total / (1024 * 1024 * 1024)
        );
        println!(
            "已用内存: {} bytes ({} GB)",
            used,
            used / (1024 * 1024 * 1024)
        );

        assert!(total > 0, "总内存应大于0");
        assert!(used > 0, "已用内存应大于0");
    }

    #[test]
    fn test_disk_info() {
        let mut disks = Disks::new_with_refreshed_list();
        disks.refresh(true);

        println!("磁盘数量: {}", disks.iter().count());

        for disk in disks.iter() {
            let name = disk.name().to_str().unwrap_or("Unknown");
            let total = disk.total_space();
            let available = disk.available_space();

            println!(
                "磁盘: {}, 总空间: {} GB, 可用: {} GB",
                name,
                total / (1024 * 1024 * 1024),
                available / (1024 * 1024 * 1024)
            );
        }

        assert!(
            !disks.iter().next().is_none(),
            "应至少有一个磁盘"
        );
    }

    #[test]
    fn test_network_info() {
        let mut networks = Networks::new_with_refreshed_list();
        networks.refresh(true);

        println!("网络接口数量: {}", networks.iter().count());

        for (name, data) in networks.iter() {
            println!(
                "接口: {}, 已接收: {} bytes, 已发送: {} bytes",
                name,
                data.total_received(),
                data.total_transmitted()
            );
        }
    }

    #[test]
    fn test_gpu_info_macos() {
        let output = Command::new("system_profiler")
            .arg("SPDisplaysDataType")
            .output();

        match output {
            Ok(output) => {
                let stdout = String::from_utf8_lossy(&output.stdout);
                println!("GPU 信息输出长度: {} bytes", stdout.len());

                let preview = if stdout.len() > 500 {
                    &stdout[..500]
                } else {
                    &stdout
                };
                println!("GPU 信息预览:\n{}", preview);

                for line in stdout.lines() {
                    let line = line.trim();
                    if line.contains("Chipset Model:") {
                        let model = line
                            .split("Chipset Model:")
                            .nth(1)
                            .unwrap_or("")
                            .trim()
                            .to_string();
                        println!("解析到的 GPU 型号: {}", model);
                        assert!(!model.is_empty(), "GPU 型号不应为空");
                        return;
                    }
                }

                println!("未找到 'Chipset Model:'，所有行:");
                for line in stdout.lines().take(30) {
                    println!("  {}", line);
                }
            }
            Err(e) => {
                println!("执行 system_profiler 失败: {}", e);
            }
        }
    }
}
