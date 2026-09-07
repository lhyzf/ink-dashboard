// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

pub mod collector_core;

use collector_core::{CollectorState, SystemInfo};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Deserialize)]
struct PushPayload {
    hostname: Option<String>,
    info: SystemInfo,
}

#[derive(Serialize, Clone)]
struct SourceEntry {
    id: String,
    name: String,
    info: SystemInfo,
    last_seen: u64,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

struct AppState {
    collector: Mutex<CollectorState>,
    remote_sources: Mutex<HashMap<String, SourceEntry>>,
    active_source: Mutex<String>,
}

/// 清理超过 TIMEOUT 秒未更新的远程源（本地源不清理）
fn cleanup_stale_sources(sources: &mut HashMap<String, SourceEntry>, timeout: u64) {
    let now = now_secs();
    sources.retain(|id, entry| {
        id == "__local__" || now.saturating_sub(entry.last_seen) < timeout
    });
}

fn spawn_local_collector(app: AppHandle, state: Arc<AppState>) {
    {
        let mut c = state.collector.lock().unwrap();
        c.warmup();
    }
    thread::sleep(Duration::from_secs(1));

    thread::spawn(move || loop {
        let info = {
            let mut c = state.collector.lock().unwrap();
            c.collect()
        };
        {
            let mut sources = state.remote_sources.lock().unwrap();
            sources.insert("__local__".to_string(), SourceEntry {
                id: "__local__".to_string(),
                name: "本地".to_string(),
                info: info.clone(),
                last_seen: now_secs(),
            });
            // 每轮清理超过 60 秒未更新的远程源
            cleanup_stale_sources(&mut sources, 60);
        }
        let active = state.active_source.lock().unwrap().clone();
        if active == "__local__" {
            let _ = app.emit("sys-info", &info);
        }
        thread::sleep(Duration::from_secs(1));
    });
}

fn spawn_http_receiver(app: AppHandle, state: Arc<AppState>, port: u16) {
    let server = tiny_http::Server::http(format!("0.0.0.0:{}", port)).unwrap();
    eprintln!("[receiver] listening on 0.0.0.0:{}", port);

    for mut request in server.incoming_requests() {
        let url = request.url().to_string();
        let method = request.method().clone();

        if url == "/api/push" && method == tiny_http::Method::Post {
            let mut body = String::new();
            let _ = request.as_reader().read_to_string(&mut body);

            if let Ok(payload) = serde_json::from_str::<PushPayload>(&body) {
                let remote_ip = request.remote_addr()
                    .map(|a| a.ip().to_string())
                    .unwrap_or_else(|| "unknown".to_string());
                let hostname = payload.hostname.unwrap_or_else(|| remote_ip.clone());
                let source_id = remote_ip.clone();

                {
                    let mut sources = state.remote_sources.lock().unwrap();
                    sources.insert(source_id.clone(), SourceEntry {
                        id: source_id.clone(),
                        name: hostname,
                        info: payload.info.clone(),
                        last_seen: now_secs(),
                    });
                }

                let active = state.active_source.lock().unwrap().clone();
                if active == source_id {
                    let _ = app.emit("sys-info", &payload.info);
                }

                let response = tiny_http::Response::from_string("OK").with_header(
                    "Access-Control-Allow-Origin: *".parse::<tiny_http::Header>().unwrap(),
                );
                let _ = request.respond(response);
            } else {
                let _ = request.respond(
                    tiny_http::Response::from_string("Bad Request").with_status_code(400),
                );
            }
        } else if url == "/api/sources" {
            let sources = state.remote_sources.lock().unwrap();
            let list: Vec<serde_json::Value> = sources.values().map(|s| {
                serde_json::json!({"id": s.id, "name": s.name, "last_seen": s.last_seen})
            }).collect();
            let body = serde_json::to_string(&list).unwrap_or_default();
            let response = tiny_http::Response::from_string(body)
                .with_header("Content-Type: application/json".parse::<tiny_http::Header>().unwrap())
                .with_header("Access-Control-Allow-Origin: *".parse::<tiny_http::Header>().unwrap());
            let _ = request.respond(response);
        } else if method == tiny_http::Method::Options {
            let response = tiny_http::Response::from_string("")
                .with_header("Access-Control-Allow-Origin: *".parse::<tiny_http::Header>().unwrap())
                .with_header("Access-Control-Allow-Methods: GET, POST, OPTIONS".parse::<tiny_http::Header>().unwrap())
                .with_header("Access-Control-Allow-Headers: Content-Type".parse::<tiny_http::Header>().unwrap());
            let _ = request.respond(response);
        } else {
            let _ = request.respond(
                tiny_http::Response::from_string("Not Found").with_status_code(404),
            );
        }
    }
}

fn get_settings_path(_app: &AppHandle) -> std::path::PathBuf {
    // 优先使用可执行文件所在目录
    let dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    dir.join("ink-dashboard-settings.json")
}

#[tauri::command]
fn load_settings(app: AppHandle) -> Option<String> {
    let path = get_settings_path(&app);
    std::fs::read_to_string(path).ok()
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: String) -> Result<(), String> {
    let path = get_settings_path(&app);
    std::fs::write(&path, &settings).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_sources(state: tauri::State<Arc<AppState>>) -> Vec<serde_json::Value> {
    let sources = state.remote_sources.lock().unwrap();
    sources.values().map(|s| {
        serde_json::json!({"id": s.id, "name": s.name, "last_seen": s.last_seen})
    }).collect()
}

#[tauri::command]
fn set_active_source(state: tauri::State<Arc<AppState>>, source_id: String) {
    let mut active = state.active_source.lock().unwrap();
    *active = source_id;
}

#[tauri::command]
fn get_source_info(state: tauri::State<Arc<AppState>>, source_id: String) -> Option<SystemInfo> {
    let sources = state.remote_sources.lock().unwrap();
    sources.get(&source_id).map(|s| s.info.clone())
}

#[derive(Serialize, Clone)]
struct DeepseekBalance {
    is_available: bool,
    total_balance: String,
    currency: String,
    error: Option<String>,
}

#[tauri::command]
fn fetch_deepseek_balance(api_key: String) -> DeepseekBalance {
    let client = reqwest::blocking::Client::new();
    match client
        .get("https://api.deepseek.com/user/balance")
        .header("Authorization", format!("Bearer {}", api_key))
        .header("Accept", "application/json")
        .timeout(std::time::Duration::from_secs(10))
        .send()
    {
        Ok(resp) => {
            if !resp.status().is_success() {
                return DeepseekBalance {
                    is_available: false,
                    total_balance: "0".into(),
                    currency: "CNY".into(),
                    error: Some(format!("HTTP {}", resp.status())),
                };
            }
            match resp.json::<serde_json::Value>() {
                Ok(json) => {
                    let is_available = json["is_available"].as_bool().unwrap_or(false);
                    let infos = json["balance_infos"].as_array();
                    let (total, currency) = if let Some(arr) = infos {
                        if let Some(first) = arr.first() {
                            (
                                first["total_balance"].as_str().unwrap_or("0").to_string(),
                                first["currency"].as_str().unwrap_or("CNY").to_string(),
                            )
                        } else {
                            ("0".into(), "CNY".into())
                        }
                    } else {
                        ("0".into(), "CNY".into())
                    };
                    DeepseekBalance {
                        is_available,
                        total_balance: total,
                        currency,
                        error: None,
                    }
                }
                Err(e) => DeepseekBalance {
                    is_available: false,
                    total_balance: "0".into(),
                    currency: "CNY".into(),
                    error: Some(e.to_string()),
                },
            }
        }
        Err(e) => DeepseekBalance {
            is_available: false,
            total_balance: "0".into(),
            currency: "CNY".into(),
            error: Some(e.to_string()),
        },
    }
}

pub fn main() {
    let receiver_port: u16 = std::env::args()
        .find(|a| a.starts_with("--receiver-port="))
        .and_then(|a| a.strip_prefix("--receiver-port=").map(|p| p.to_string()))
        .and_then(|p| p.parse().ok())
        .unwrap_or(8420);

    let state = Arc::new(AppState {
        collector: Mutex::new(CollectorState::new()),
        remote_sources: Mutex::new(HashMap::new()),
        active_source: Mutex::new("__local__".to_string()),
    });

    let state_clone = state.clone();

    tauri::Builder::default()
        .manage(state)
        .setup(move |app| {
            let app_handle = app.handle().clone();
            spawn_local_collector(app_handle.clone(), state_clone.clone());
            thread::spawn(move || {
                spawn_http_receiver(app_handle, state_clone, receiver_port);
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_sources, set_active_source, get_source_info, load_settings, save_settings,
            fetch_deepseek_balance
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
