use ink_collector::PushPayload;
use std::{process::Command, time::Duration};
use tiny_http::{Method, Response, Server};

#[test]
fn collector_posts_one_sample_and_waits_for_acknowledgement() {
    let server = Server::http("127.0.0.1:0").unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ink-collector"))
        .arg(format!("--target={}", server.server_addr()))
        .arg("--once")
        .spawn()
        .unwrap();
    let request = server.recv_timeout(Duration::from_secs(30)).unwrap();
    let Some(mut request) = request else {
        let _ = child.kill();
        let _ = child.wait();
        panic!("collector did not send a sample");
    };
    assert_eq!(request.method(), &Method::Post);
    assert_eq!(request.url(), "/api/push");
    let sample: PushPayload = serde_json::from_reader(request.as_reader()).unwrap();
    request.respond(Response::from_string("OK")).unwrap();
    assert!(child.wait().unwrap().success());
    let data = sample.info;
    assert_ne!(data.cpu_cores, 0);
    assert_eq!(data.cpu_cores, data.cpu_usage.len());
    assert!(data.cpu_usage.iter().all(|v| v.is_finite()));
    assert!(data.memory_total > 0);
    assert!(data.memory_used <= data.memory_total);
    assert_eq!(data.memory_free, data.memory_total - data.memory_used);
    assert!(data.memory_pressure_percent.is_none_or(|v| v <= 100));
    #[cfg(not(target_os = "macos"))]
    assert!(data.memory_pressure.is_none() && data.memory_pressure_percent.is_none());
    assert!(data.disk_list.iter().all(|disk| disk.used <= disk.total));
    assert!((0.0..=100.0).contains(&data.gpu_usage));
    println!(
        "Received CPU, memory and {} volumes. GPU model present: {}, counter available: {}",
        data.disk_list.len(),
        !data.gpu_model.is_empty(),
        data.gpu_available.unwrap_or_default()
    );
}
