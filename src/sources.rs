mod receiver;

use crate::config::LOCAL;
use ink_collector::{CollectorState, DiskInfo, SystemInfo};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, MutexGuard},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub const OFFLINE: Duration = Duration::from_secs(10);
const EXPIRE: Duration = Duration::from_secs(60);
const MAX_REMOTE: usize = 64;

#[derive(Clone, Serialize)]
pub struct Source {
    pub id: String,
    pub name: String,
    pub last_seen: u64,
    #[serde(skip)]
    pub seen: Instant,
    #[serde(skip)]
    pub info: Arc<SystemInfo>,
}

#[derive(Clone, Default)]
pub struct Sources(Arc<Mutex<BTreeMap<String, Source>>>);

impl Sources {
    pub fn start(port: Option<u16>, local_only: bool) -> (Self, String) {
        let sources = Self::default();
        let collector = sources.clone();
        thread::spawn(move || {
            let mut state = CollectorState::new();
            thread::sleep(Duration::from_secs(1));
            loop {
                let start = Instant::now();
                collector.insert(LOCAL.into(), "本地".into(), state.collect());
                thread::sleep(Duration::from_secs(1).saturating_sub(start.elapsed()));
            }
        });
        let status = match port {
            Some(port) => {
                let addr = if local_only { "127.0.0.1" } else { "0.0.0.0" };
                match receiver::start((addr, port), sources.clone()) {
                    Ok(port) => format!("接收地址  {addr}:{port}"),
                    Err(_) => format!("端口 {port} 监听失败，仅本地可用"),
                }
            }
            None => "接收器已关闭".into(),
        };
        (sources, status)
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<String, Source>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn get(&self, id: &str) -> Option<Source> {
        self.lock().get(id).cloned()
    }

    pub fn list(&self) -> Vec<Source> {
        let mut entries: Vec<_> = self.lock().values().cloned().collect();
        entries.sort_by_key(|source| source.id != LOCAL);
        entries
    }

    pub fn insert(&self, id: String, name: String, mut info: SystemInfo) -> bool {
        clean_info(&mut info);
        let name = clean(&name);
        let mut sources = self.lock();
        sources.retain(|_, entry| entry.id == LOCAL || entry.seen.elapsed() < EXPIRE);
        if id != LOCAL
            && !sources.contains_key(&id)
            && sources.len() >= MAX_REMOTE + usize::from(sources.contains_key(LOCAL))
        {
            return false;
        }
        let entry = Source {
            name: if name.is_empty() { id.clone() } else { name },
            id: id.clone(),
            last_seen: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            seen: Instant::now(),
            info: Arc::new(info),
        };
        sources.insert(id, entry);
        true
    }
}

fn clean(value: &str) -> String {
    value
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(160)
        .collect()
}

fn clean_info(info: &mut SystemInfo) {
    if info.disk_list.is_empty() && info.disk_total > 0 {
        info.disk_list.push(DiskInfo {
            name: info.disk_name.clone(),
            mount_point: String::new(),
            total: info.disk_total,
            used: info.disk_used,
        });
    }
    info.cpu_model = clean(&info.cpu_model);
    info.gpu_model = clean(&info.gpu_model);
    info.gpu_usage = info.gpu_usage.clamp(0., 100.);
    for value in &mut info.cpu_usage {
        *value = value.clamp(0., 100.);
    }
    for disk in &mut info.disk_list {
        disk.name = clean(&disk.name);
        disk.mount_point = clean(&disk.mount_point);
    }
    for net in &mut info.network_list {
        net.name = clean(&net.name);
        net.display = clean(&net.display);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evicts_inactive_remotes_and_keeps_local_source_first() {
        let sources = Sources::default();
        for id in ["192.0.2.2", LOCAL, "192.0.2.1"] {
            sources.insert(id.into(), " \nTest\t ".into(), SystemInfo::default());
        }
        for source in sources.lock().values_mut() {
            source.seen -= EXPIRE;
        }
        sources.insert(
            "192.0.2.2".into(),
            "test\nnode".into(),
            SystemInfo::default(),
        );
        let list = sources.list();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, LOCAL);
        assert_eq!(list[1].name, "testnode");
    }
}
