use ink_dashboard_lib::collector_core::CollectorState;
use std::io::Write;
use std::net::TcpStream;
use std::thread;
use std::time::Duration;

fn main() {
    let target = std::env::args()
        .find(|a| a.starts_with("--target="))
        .and_then(|a| a.strip_prefix("--target=").map(|s| s.to_string()))
        .unwrap_or_else(|| {
            eprintln!("用法: ink-collector --target=<展示端地址:端口>");
            eprintln!("示例: ink-collector --target=192.168.1.100:8420");
            std::process::exit(1);
        });

    let hostname = hostname::get()
        .map(|h| h.to_string_lossy().to_string())
        .unwrap_or_else(|_| "unknown".to_string());

    let mut state = CollectorState::new();
    state.warmup();
    thread::sleep(Duration::from_secs(1));

    println!("[ink-collector] pushing to {} as '{}'", target, hostname);

    loop {
        let info = state.collect();
        let mut payload = serde_json::json!({
            "hostname": hostname,
            "info": info,
        });
        // 用 serde_json 直接序列化整个 payload
        let body = serde_json::to_string(&payload).unwrap_or_default();

        match TcpStream::connect(&target) {
            Ok(mut stream) => {
                let request = format!(
                    "POST /api/push HTTP/1.1\r\n\
                     Host: {}\r\n\
                     Content-Type: application/json\r\n\
                     Content-Length: {}\r\n\
                     \r\n\
                     {}",
                    target, body.len(), body
                );
                let _ = stream.write_all(request.as_bytes());
                // 读响应（简单处理）
                let _ = stream.flush();
            }
            Err(e) => {
                eprintln!("[ink-collector] connect error: {}", e);
            }
        }

        thread::sleep(Duration::from_secs(1));
    }
}
