use crate::metrics::{History, POINTS};
use chrono::{NaiveDate, NaiveDateTime};
use ink_collector::{DiskInfo, MemoryPressure, NetInterface, SystemInfo};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

pub fn time() -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 12, 30)
        .unwrap()
        .and_hms_opt(10, 28, 36)
        .unwrap()
}

pub fn history() -> History {
    const GIB: u64 = 1 << 30;
    let mut history = History::default();
    let now = Instant::now();
    for i in 0..POINTS {
        let t = i as f32;
        let noise = ((i * 117 + i * i * 23) % 43) as f32 / 43.;
        let spike = |center: f32, w: f32| (-((t - center) / w).powi(2)).exp();
        let load =
            18. + 15. * noise + 34. * spike(14., 3.) + 49. * spike(34., 1.8) + 23. * spike(48., 6.);
        let gpu =
            10. + 8. * (t * 0.35).sin() + noise * 12. + 57. * spike(22., 4.) + 31. * spike(43., 2.);
        let download =
            1. + noise * 3. + 6. * spike(13., 7.) + 15. * spike(46., 2.8) + 8. * spike(58., 5.);
        let upload = 0.3 + 1.3 * noise + 5. * spike(18., 3.) + 8. * spike(36., 2.1);
        let sample = SystemInfo {
            cpu_usage: vec![load; 12],
            cpu_cores: 12,
            cpu_model: "Apple M4 Pro".into(),
            gpu_model: "Apple M4 Pro · 16 核".into(),
            gpu_usage: gpu,
            gpu_available: Some(true),
            memory_total: 32 * GIB,
            memory_used: 14 * GIB + GIB * 4 / 10,
            memory_pressure: Some(MemoryPressure::Normal),
            memory_pressure_percent: Some(32),
            disk_list: vec![
                DiskInfo {
                    name: "Macintosh HD".into(),
                    mount_point: "/".into(),
                    total: 512 * GIB,
                    used: 318 * GIB,
                },
                DiskInfo {
                    name: "Archive".into(),
                    mount_point: "/Volumes/Archive".into(),
                    total: 2 * 1024 * GIB,
                    used: 912 * GIB,
                },
            ],
            network_list: vec![
                NetInterface {
                    name: "en0".into(),
                    display: "Wi-Fi".into(),
                    download: (download * 1048576.) as u64,
                    upload: (upload * 1048576.) as u64,
                },
                NetInterface {
                    name: "en1".into(),
                    display: "Ethernet".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        history.update(
            now - Duration::from_secs((POINTS - i) as u64),
            Arc::new(sample),
        );
    }
    history
}
