// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use sysinfo::{Disks, Networks, System};
use std::collections::HashMap;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

#[derive(Serialize, Clone)]
pub struct NetInterface {
    pub name: String,
    pub upload: u64,   // 本秒上传字节
    pub download: u64, // 本秒下载字节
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

/// 存储每个接口的上一次累计值
struct NetState {
    prev: HashMap<String, (u64, u64)>, // name -> (total_up, total_down)
}

impl NetState {
    fn new() -> Self {
        Self {
            prev: HashMap::new(),
        }
    }

    /// 计算每个接口的每秒流量（delta）
    fn update(&mut self, networks: &Networks) -> Vec<NetInterface> {
        let mut result = Vec::new();

        for (name, data) in networks.iter() {
            let cur_up = data.transmitted();
            let cur_down = data.received();

            if let Some(&(prev_up, prev_down)) = self.prev.get(name) {
                let up = cur_up.saturating_sub(prev_up);
                let down = cur_down.saturating_sub(prev_down);
                result.push(NetInterface {
                    name: name.clone(),
                    upload: up,
                    download: down,
                });
            } else {
                // 首次读取，delta 为 0
                result.push(NetInterface {
                    name: name.clone(),
                    upload: 0,
                    download: 0,
                });
            }

            self.prev.insert(name.clone(), (cur_up, cur_down));
        }

        // 排序：物理接口（en*）优先，再按名称
        result.sort_by(|a, b| {
            let a_phys = a.name.starts_with("en");
            let b_phys = b.name.starts_with("en");
            b_phys.cmp(&a_phys).then_with(|| a.name.cmp(&b.name))
        });

        result
    }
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

fn collect_fast(state: &AppState, net_state: &mut NetState) -> (Vec<f32>, u64, u64, Vec<NetInterface>) {
    let mut sys = state.system.lock().unwrap();
    let mut networks = state.networks.lock().unwrap();

    sys.refresh_cpu_all();
    sys.refresh_memory();
    networks.refresh(true);

    let cpu_usage: Vec<f32> = sys.cpus().iter().map(|cpu| cpu.cpu_usage()).collect();
    let mem_total = sys.total_memory();
    let mem_used = sys.used_memory();

    let net_list = net_state.update(&networks);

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
    let mut net_state = NetState::new();

    // 首次读取初始化 net_state（丢弃首次 delta=0 的数据）
    {
        let mut networks = state.networks.lock().unwrap();
        networks.refresh(true);
        net_state.update(&networks);
    }
    thread::sleep(Duration::from_secs(1));

    thread::spawn(move || loop {
        let (cpu_usage, mem_total, mem_used, network_list) = collect_fast(&state, &mut net_state);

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
    let mut net_state = NetState::new();
    let (cpu_usage, mem_total, mem_used, network_list) = collect_fast(&state, &mut net_state);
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
