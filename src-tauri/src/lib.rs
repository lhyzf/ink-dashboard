// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

pub mod collector_core;

use collector_core::{CollectorState, SystemInfo};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

/// 单条推送报文的体积上限（正常报文约 1~2 KB，256 KB 已留足余量）
const MAX_BODY_BYTES: usize = 256 * 1024;
/// 并发处理中的请求上限；超限直接拒绝，避免异常客户端堆积线程
const MAX_INFLIGHT_REQUESTS: usize = 16;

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

/// 接收器运行状态，供前端在源列表里提示"仅本地可用"
#[derive(Serialize)]
struct ReceiverStatus {
    ready: bool,
    port: u16,
    error: Option<String>,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// 取锁但不传播中毒：任一线程 panic 后其余线程仍可继续工作
fn lock_or_recover<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

struct AppState {
    collector: Mutex<CollectorState>,
    remote_sources: Mutex<HashMap<String, SourceEntry>>,
    active_source: Mutex<String>,
    receiver_ready: AtomicBool,
    receiver_error: Mutex<Option<String>>,
    receiver_port: u16,
}

/// 清理超过 TIMEOUT 秒未更新的远程源（本地源不清理）
fn cleanup_stale_sources(sources: &mut HashMap<String, SourceEntry>, timeout: u64) {
    let now = now_secs();
    sources.retain(|id, entry| id == "__local__" || now.saturating_sub(entry.last_seen) < timeout);
}

fn spawn_local_collector(app: AppHandle, state: Arc<AppState>) {
    {
        let mut c = lock_or_recover(&state.collector);
        c.warmup();
    }
    thread::sleep(Duration::from_secs(1));

    thread::spawn(move || loop {
        let info = {
            let mut c = lock_or_recover(&state.collector);
            c.collect()
        };
        {
            let mut sources = lock_or_recover(&state.remote_sources);
            sources.insert(
                "__local__".to_string(),
                SourceEntry {
                    id: "__local__".to_string(),
                    name: "本地".to_string(),
                    info: info.clone(),
                    last_seen: now_secs(),
                },
            );
            // 每轮清理超过 60 秒未更新的远程源
            cleanup_stale_sources(&mut sources, 60);
        }
        let active = lock_or_recover(&state.active_source).clone();
        if active == "__local__" {
            let _ = app.emit("sys-info", &info);
        }
        thread::sleep(Duration::from_secs(1));
    });
}

/// 统一附加 CORS 头，避免每个分支重复解析
fn with_cors<R>(resp: tiny_http::Response<R>) -> tiny_http::Response<R>
where
    R: Read,
{
    let mut resp = resp;
    for raw in [
        "Access-Control-Allow-Origin: *",
        "Access-Control-Allow-Methods: GET, POST, OPTIONS",
        "Access-Control-Allow-Headers: Content-Type",
    ] {
        if let Ok(h) = raw.parse::<tiny_http::Header>() {
            resp = resp.with_header(h);
        }
    }
    resp
}

fn respond(request: tiny_http::Request, status: u16, body: &str) {
    let _ = request.respond(with_cors(
        tiny_http::Response::from_string(body).with_status_code(status),
    ));
}

fn respond_json(request: tiny_http::Request, status: u16, body: String) {
    let mut resp = tiny_http::Response::from_string(body).with_status_code(status);
    if let Ok(h) = "Content-Type: application/json".parse::<tiny_http::Header>() {
        resp = resp.with_header(h);
    }
    let _ = request.respond(with_cors(resp));
}

fn handle_request(app: AppHandle, state: Arc<AppState>, mut request: tiny_http::Request) {
    let url = request.url().to_string();
    let method = request.method().clone();

    if url == "/api/push" && method == tiny_http::Method::Post {
        // 先按声明长度拦截，避免为超大报文分配内存
        if let Some(len) = request.body_length() {
            if len > MAX_BODY_BYTES {
                respond(request, 413, "Payload Too Large");
                return;
            }
        }

        // 只读取上限 + 1 字节：超出即判定为非法报文，同时不会无限等待
        let mut body = String::new();
        let read = request
            .as_reader()
            .take(MAX_BODY_BYTES as u64 + 1)
            .read_to_string(&mut body);

        match read {
            Err(_) => respond(request, 400, "Bad Request"),
            Ok(n) if n > MAX_BODY_BYTES => respond(request, 413, "Payload Too Large"),
            Ok(_) => match serde_json::from_str::<PushPayload>(&body) {
                Ok(payload) => {
                    let remote_ip = request
                        .remote_addr()
                        .map(|a| a.ip().to_string())
                        .unwrap_or_else(|| "unknown".to_string());
                    let hostname = payload.hostname.unwrap_or_else(|| remote_ip.clone());
                    let source_id = remote_ip.clone();

                    {
                        let mut sources = lock_or_recover(&state.remote_sources);
                        sources.insert(
                            source_id.clone(),
                            SourceEntry {
                                id: source_id.clone(),
                                name: hostname,
                                info: payload.info.clone(),
                                last_seen: now_secs(),
                            },
                        );
                    }

                    let active = lock_or_recover(&state.active_source).clone();
                    if active == source_id {
                        let _ = app.emit("sys-info", &payload.info);
                    }

                    respond(request, 200, "OK");
                }
                Err(_) => respond(request, 400, "Bad Request"),
            },
        }
    } else if url == "/api/sources" {
        let sources = lock_or_recover(&state.remote_sources);
        let list: Vec<serde_json::Value> = sources
            .values()
            .map(|s| serde_json::json!({"id": s.id, "name": s.name, "last_seen": s.last_seen}))
            .collect();
        respond_json(request, 200, serde_json::to_string(&list).unwrap_or_default());
    } else if method == tiny_http::Method::Options {
        respond(request, 200, "");
    } else {
        respond(request, 404, "Not Found");
    }
}

fn spawn_http_receiver(app: AppHandle, state: Arc<AppState>, port: u16) {
    // 绑定失败不再 panic：记录状态后直接返回，前端会提示"仅本地可用"
    let server = match tiny_http::Server::http(format!("0.0.0.0:{}", port)) {
        Ok(s) => s,
        Err(e) => {
            let msg = e.to_string();
            eprintln!("[receiver] 监听 0.0.0.0:{} 失败：{}（仅本地数据可用）", port, msg);
            state.receiver_ready.store(false, Ordering::SeqCst);
            *lock_or_recover(&state.receiver_error) = Some(msg);
            return;
        }
    };
    state.receiver_ready.store(true, Ordering::SeqCst);
    *lock_or_recover(&state.receiver_error) = None;
    eprintln!("[receiver] listening on 0.0.0.0:{}", port);

    // tiny_http 内部只有 8 条消息队列且无读超时：若在主循环里读 body，
    // 单个不发报文的连接就会堵死所有源。这里每个请求交给独立线程处理，
    // 主循环只负责快速取件，异常连接的影响被限制在它自己的线程里。
    let inflight = Arc::new(AtomicUsize::new(0));

    for request in server.incoming_requests() {
        let n = inflight.fetch_add(1, Ordering::SeqCst) + 1;
        if n > MAX_INFLIGHT_REQUESTS {
            inflight.fetch_sub(1, Ordering::SeqCst);
            respond(request, 503, "Too Many Requests");
            continue;
        }
        let app2 = app.clone();
        let state2 = state.clone();
        let inflight2 = inflight.clone();
        thread::spawn(move || {
            handle_request(app2, state2, request);
            inflight2.fetch_sub(1, Ordering::SeqCst);
        });
    }
}

// === 设置持久化 ===

fn fallback_settings_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
}

/// 设置目录：优先应用数据目录（重装/更新不丢配置），失败时回退到可执行文件同目录
fn get_settings_dir(app: &AppHandle) -> PathBuf {
    let dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| fallback_settings_dir());
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn get_settings_path(app: &AppHandle) -> PathBuf {
    get_settings_dir(app).join("ink-dashboard-settings.json")
}

/// 备份文件名：ink-dashboard-settings.json → ink-dashboard-settings.bak.json
fn backup_path(path: &Path) -> PathBuf {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("ink-dashboard-settings");
    path.with_file_name(format!("{}.bak.json", stem))
}

fn is_valid_settings_json(s: &str) -> bool {
    !s.trim().is_empty() && serde_json::from_str::<serde_json::Value>(s).is_ok()
}

#[tauri::command]
fn load_settings(app: AppHandle) -> Option<String> {
    let path = get_settings_path(&app);
    if let Ok(s) = std::fs::read_to_string(&path) {
        if is_valid_settings_json(&s) {
            return Some(s);
        }
        eprintln!("[settings] 主设置文件不可用，尝试回退备份");
    }
    // 始终保留两份：主文件损坏时自动回退到上一版
    let bak = backup_path(&path);
    if let Ok(s) = std::fs::read_to_string(&bak) {
        if is_valid_settings_json(&s) {
            eprintln!("[settings] 已回退到 {}", bak.display());
            return Some(s);
        }
    }
    None
}

/// 写入设置：先把现有文件改名为 .bak.json（覆盖上一次备份，始终保留两份），
/// 再写临时文件并改名，避免写一半崩溃导致设置损坏。
fn write_settings_file(path: &Path, content: &str) -> Result<(), String> {
    if path.is_file() {
        let bak = backup_path(path);
        let _ = std::fs::remove_file(&bak);
        if let Err(e) = std::fs::rename(path, &bak) {
            eprintln!("[settings] 备份失败：{}", e);
        }
    }

    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, content).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: String) -> Result<(), String> {
    let path = get_settings_path(&app);
    write_settings_file(&path, &settings)
}

#[tauri::command]
fn get_settings_dir_path(app: AppHandle) -> String {
    get_settings_dir(&app).to_string_lossy().to_string()
}

#[tauri::command]
fn open_settings_dir(app: AppHandle) -> Result<(), String> {
    let dir = get_settings_dir(&app);
    #[cfg(target_os = "macos")]
    let cmd = "open";
    #[cfg(target_os = "windows")]
    let cmd = "explorer";
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let cmd = "xdg-open";

    std::process::Command::new(cmd)
        .arg(&dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("打开失败：{}", e))
}

// === 数据源 ===

#[tauri::command]
fn get_sources(state: tauri::State<Arc<AppState>>) -> Vec<serde_json::Value> {
    let sources = lock_or_recover(&state.remote_sources);
    sources
        .values()
        .map(|s| serde_json::json!({"id": s.id, "name": s.name, "last_seen": s.last_seen}))
        .collect()
}

#[tauri::command]
fn get_receiver_status(state: tauri::State<Arc<AppState>>) -> ReceiverStatus {
    ReceiverStatus {
        ready: state.receiver_ready.load(Ordering::SeqCst),
        port: state.receiver_port,
        error: lock_or_recover(&state.receiver_error).clone(),
    }
}

#[tauri::command]
fn set_active_source(state: tauri::State<Arc<AppState>>, source_id: String) {
    let mut active = lock_or_recover(&state.active_source);
    *active = source_id;
}

#[tauri::command]
fn get_source_info(state: tauri::State<Arc<AppState>>, source_id: String) -> Option<SystemInfo> {
    let sources = lock_or_recover(&state.remote_sources);
    sources.get(&source_id).map(|s| s.info.clone())
}

// === DeepSeek 余额 ===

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
                    let (total, currency) = match json["balance_infos"].as_array().and_then(|a| a.first()) {
                        Some(first) => (
                            first["total_balance"].as_str().unwrap_or("0").to_string(),
                            first["currency"].as_str().unwrap_or("CNY").to_string(),
                        ),
                        None => ("0".into(), "CNY".into()),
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
        receiver_ready: AtomicBool::new(false),
        receiver_error: Mutex::new(None),
        receiver_port,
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
            get_sources,
            set_active_source,
            get_source_info,
            load_settings,
            save_settings,
            get_settings_dir_path,
            open_settings_dir,
            get_receiver_status,
            fetch_deepseek_balance
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("ink-dashboard-test-{}-{}", tag, now_secs()));
        let _ = std::fs::create_dir_all(&d);
        d
    }

    #[test]
    fn 备份文件名正确() {
        let p = Path::new("/x/ink-dashboard-settings.json");
        assert_eq!(
            backup_path(p),
            PathBuf::from("/x/ink-dashboard-settings.bak.json")
        );
    }

    #[test]
    fn 连续写入始终保留两份() {
        let dir = tmp_dir("two-copies");
        let path = dir.join("ink-dashboard-settings.json");
        let bak = dir.join("ink-dashboard-settings.bak.json");

        write_settings_file(&path, "v1").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "v1");
        assert!(!bak.exists(), "首次写入不应产生备份");

        write_settings_file(&path, "v2").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "v2");
        assert_eq!(std::fs::read_to_string(&bak).unwrap(), "v1");

        write_settings_file(&path, "v3").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "v3");
        assert_eq!(std::fs::read_to_string(&bak).unwrap(), "v2", "备份应始终为上一版");

        // 临时文件不应残留
        assert!(!dir.join("ink-dashboard-settings.tmp").exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn 主文件损坏时回退备份() {
        let dir = tmp_dir("fallback");
        let path = dir.join("ink-dashboard-settings.json");
        let bak = dir.join("ink-dashboard-settings.bak.json");

        write_settings_file(&path, "{\"ok\":1}").unwrap();
        write_settings_file(&path, "{\"better\":2}").unwrap();
        std::fs::write(&path, "{ 这不是 json").unwrap();

        assert!(!is_valid_settings_json(&std::fs::read_to_string(&path).unwrap()));
        assert!(is_valid_settings_json(&std::fs::read_to_string(&bak).unwrap()));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
