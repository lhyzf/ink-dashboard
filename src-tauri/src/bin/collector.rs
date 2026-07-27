use ink_dashboard_lib::collector_core::CollectorState;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

fn main() {
    let port: u16 = std::env::args()
        .find(|a| a.starts_with("--port="))
        .and_then(|a| a.strip_prefix("--port=").map(|p| p.to_string()))
        .and_then(|p| p.parse().ok())
        .unwrap_or(8420);

    let state = Arc::new(Mutex::new(CollectorState::new()));

    // 预热
    {
        let mut c = state.lock().unwrap();
        c.warmup();
    }
    thread::sleep(Duration::from_secs(1));

    // 后台线程每秒采集，缓存最新 JSON
    let latest_json = Arc::new(Mutex::new(String::new()));
    {
        let state = state.clone();
        let latest_json = latest_json.clone();
        thread::spawn(move || loop {
            let info = {
                let mut c = state.lock().unwrap();
                c.collect()
            };
            let json = serde_json::to_string(&info).unwrap_or_default();
            *latest_json.lock().unwrap() = json;
            thread::sleep(Duration::from_secs(1));
        });
    }

    let listener = TcpListener::bind(format!("0.0.0.0:{}", port)).unwrap();
    println!("[ink-collector] listening on 0.0.0.0:{}", port);

    for stream in listener.incoming() {
        let latest_json = latest_json.clone();
        thread::spawn(move || {
            let mut stream = match stream {
                Ok(s) => s,
                Err(_) => return,
            };

            let mut buf = [0u8; 4096];
            let n = match stream.read(&mut buf) {
                Ok(n) if n > 0 => n,
                _ => return,
            };
            let request = String::from_utf8_lossy(&buf[..n]);

            let (status, content_type, body) = if request.starts_with("GET /api/info") {
                let json = latest_json.lock().unwrap().clone();
                ("200 OK", "application/json", json)
            } else if request.starts_with("GET /api/interfaces") {
                // 只返回接口列表
                let json = latest_json.lock().unwrap().clone();
                if let Ok(info) = serde_json::from_str::<serde_json::Value>(&json) {
                    if let Some(list) = info.get("network_list") {
                        let interfaces = serde_json::to_string(list).unwrap_or_default();
                        ("200 OK", "application/json", interfaces)
                    } else {
                        ("200 OK", "application/json", "[]".to_string())
                    }
                } else {
                    ("200 OK", "application/json", "[]".to_string())
                }
            } else {
                ("404 Not Found", "text/plain", "Not Found".to_string())
            };

            let response = format!(
                "HTTP/1.1 {}\r\nContent-Type: {}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET\r\nContent-Length: {}\r\n\r\n{}",
                status, content_type, body.len(), body
            );
            let _ = stream.write_all(response.as_bytes());
        });
    }
}
