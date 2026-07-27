// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

pub mod collector_core;

use collector_core::{CollectorState, SystemInfo};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

struct AppState {
    collector: Mutex<CollectorState>,
}

fn spawn_collector(app: AppHandle, state: Arc<AppState>) {
    // 预热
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
        let _ = app.emit("sys-info", &info);
        thread::sleep(Duration::from_secs(1));
    });
}

#[tauri::command]
fn get_system_info(state: tauri::State<Arc<AppState>>) -> SystemInfo {
    let mut c = state.collector.lock().unwrap();
    c.collect()
}

pub fn main() {
    let state = Arc::new(AppState {
        collector: Mutex::new(CollectorState::new()),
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
