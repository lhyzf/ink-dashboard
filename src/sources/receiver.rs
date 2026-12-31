use super::Sources;
use ink_collector::PushPayload;
use std::{io::Read, sync::Arc, thread};
use tiny_http::{Header, Method, Request, Response, Server};

const MAX_BODY: usize = 256 * 1024;

pub(super) fn start(address: (&str, u16), sources: Sources) -> Result<u16, ()> {
    let server = Arc::new(Server::http(address).map_err(|_| ())?);
    let port = server.server_addr().to_ip().ok_or(())?.port();
    // A fixed number of workers bounds concurrency even when a sender stalls on the body.
    for _ in 0..4 {
        let server = server.clone();
        let sources = sources.clone();
        thread::spawn(move || {
            for request in server.incoming_requests() {
                handle(request, &sources);
            }
        });
    }
    Ok(port)
}

fn respond(request: Request, code: u16, message: &str) {
    let _ = request.respond(Response::from_string(message).with_status_code(code));
}

fn handle(mut request: Request, sources: &Sources) {
    match (request.method(), request.url()) {
        (Method::Get, "/api/sources") => {
            let mut response =
                Response::from_data(serde_json::to_vec(&sources.list()).unwrap_or_default());
            if let Ok(header) = "Content-Type: application/json".parse::<Header>() {
                response.add_header(header);
            }
            let _ = request.respond(response);
        }
        (Method::Post, "/api/push") => {
            if request.body_length().is_some_and(|len| len > MAX_BODY) {
                return respond(request, 413, "Payload Too Large");
            }
            let mut body = Vec::new();
            if request
                .as_reader()
                .take(MAX_BODY as u64 + 1)
                .read_to_end(&mut body)
                .is_err()
            {
                return respond(request, 400, "Bad Request");
            }
            if body.len() > MAX_BODY {
                return respond(request, 413, "Payload Too Large");
            }
            let Ok(payload) = serde_json::from_slice::<PushPayload>(&body) else {
                return respond(request, 400, "Bad Request");
            };
            let Some(addr) = request.remote_addr() else {
                return respond(request, 400, "Missing address");
            };
            let id = addr.ip().to_string();
            if sources.insert(id.clone(), payload.hostname.unwrap_or(id), payload.info) {
                respond(request, 200, "OK");
            } else {
                respond(request, 503, "Source limit reached");
            }
        }
        (Method::Options, "/api/push" | "/api/sources") => respond(request, 200, ""),
        _ => respond(request, 404, "Not Found"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ink_collector::{MemoryPressure, SystemInfo};
    use std::time::Duration;

    #[test]
    fn loopback_push_and_list_keep_the_v1_wire_format() {
        let sources = Sources::default();
        let server = Server::http("127.0.0.1:0").unwrap();
        let base = format!("http://{}", server.server_addr());
        let book = sources.clone();
        let worker = thread::spawn(move || {
            for _ in 0..5 {
                handle(
                    server
                        .recv_timeout(Duration::from_secs(5))
                        .unwrap()
                        .unwrap(),
                    &book,
                );
            }
        });
        let client = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(5))
            .build();
        let url = format!("{base}/api/push");
        let mut body = PushPayload {
            hostname: Some("Sketchbook".into()),
            info: SystemInfo::default(),
        };
        assert_eq!(client.post(&url).send_json(&body).unwrap().status(), 200);
        assert_eq!(sources.get("127.0.0.1").unwrap().name, "Sketchbook");
        body.info.memory_pressure = Some(MemoryPressure::Warning);
        body.info.memory_pressure_percent = Some(62);
        assert_eq!(client.post(&url).send_json(&body).unwrap().status(), 200);
        let info = sources.get("127.0.0.1").unwrap().info;
        assert_eq!(info.memory_pressure, Some(MemoryPressure::Warning));
        assert_eq!(info.memory_pressure_percent, Some(62));
        let list: serde_json::Value = client
            .get(&format!("{base}/api/sources"))
            .call()
            .unwrap()
            .into_json()
            .unwrap();
        assert_eq!(list[0]["id"], "127.0.0.1");
        assert!(list[0]["last_seen"].is_number());
        assert!(list[0].get("info").is_none());
        assert_eq!(
            client
                .post(&url)
                .send_string("{}")
                .unwrap_err()
                .into_response()
                .unwrap()
                .status(),
            400
        );
        assert_eq!(
            client
                .post(&url)
                .send_bytes(&vec![b' '; MAX_BODY + 1])
                .unwrap_err()
                .into_response()
                .unwrap()
                .status(),
            413
        );
        worker.join().unwrap();
    }
}
