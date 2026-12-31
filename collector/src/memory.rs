use serde::{Deserialize, Serialize};
use sysinfo::System;

#[cfg(any(target_os = "macos", test))]
mod macos;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MemoryPressure {
    Normal,
    Warning,
    Critical,
}

pub(super) struct Memory {
    pub total: u64,
    pub used: u64,
    pub pressure: Option<MemoryPressure>,
    pub pressure_percent: Option<u8>,
}

#[cfg(not(target_os = "macos"))]
pub(super) fn collect(system: &mut System) -> Memory {
    system.refresh_memory();
    Memory {
        total: system.total_memory(),
        used: system.used_memory(),
        pressure: None,
        pressure_percent: None,
    }
}

#[cfg(target_os = "macos")]
pub(super) fn collect(system: &mut System) -> Memory {
    let used = macos::used_bytes();
    // sysinfo caches physical memory. Avoid a second VM snapshot on every tick.
    if system.total_memory() == 0 || used.is_none() {
        system.refresh_memory();
    }
    let total = system.total_memory();
    let (pressure, pressure_percent) = macos::pressure();
    Memory {
        total,
        used: used.unwrap_or_else(|| system.used_memory()).min(total),
        pressure,
        pressure_percent,
    }
}
