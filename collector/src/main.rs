use ink_collector::{CollectorState, PushPayload};
use std::io::{self, BufRead, BufReader, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::thread;
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(4);

fn send(target: &str, payload: &PushPayload) -> io::Result<()> {
    let mut stream = target
        .to_socket_addrs()?
        .find_map(|address| TcpStream::connect_timeout(&address, TIMEOUT).ok())
        .ok_or_else(|| io::Error::other("无法连接展示端"))?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    let body = serde_json::to_vec(payload)?;
    write!(
        stream,
        "POST /api/push HTTP/1.1\r\nHost: {target}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(&body)?;
    let mut status = String::new();
    use std::io::Read;
    BufReader::new(stream.take(1024)).read_line(&mut status)?;
    if status.split_whitespace().nth(1) == Some("200") {
        Ok(())
    } else {
        Err(io::Error::other("展示端未接受本次推送"))
    }
}

fn main() -> io::Result<()> {
    let mut once = false;
    let mut target = None;
    for arg in std::env::args().skip(1) {
        if let Some(address) = arg.strip_prefix("--target=") {
            target = Some(address.to_string());
        } else if arg == "--once" {
            once = true;
        } else if matches!(arg.as_str(), "--help" | "-h") {
            println!("ink-collector --target=<展示端地址:端口> [--once]");
            return Ok(());
        } else {
            return Err(io::Error::other("未知参数，请使用 --help"));
        }
    }
    let target = target
        .filter(|s| !s.is_empty() && !s.contains(char::is_whitespace))
        .ok_or_else(|| io::Error::other("请指定 --target=<展示端地址:端口>"))?;
    let hostname = hostname::get()
        .ok()
        .map(|host| host.to_string_lossy().into_owned());
    let mut state = CollectorState::new();
    thread::sleep(Duration::from_secs(1));
    loop {
        let start = Instant::now();
        let result = send(
            &target,
            &PushPayload {
                hostname: hostname.clone(),
                info: state.collect(),
            },
        );
        if once {
            return result;
        }
        if let Err(error) = result {
            eprintln!("[ink-collector] {error}");
        }
        thread::sleep(Duration::from_secs(1).saturating_sub(start.elapsed()));
    }
}
