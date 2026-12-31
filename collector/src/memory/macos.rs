use super::MemoryPressure;

struct VmPages {
    active: u32,
    inactive: u32,
    speculative: u32,
    wired: u32,
    compressed: u32,
    purgeable: u32,
    external: u32,
}

impl VmPages {
    // Match Stats: include inactive anonymous pages and exclude reclaimable
    // cache. The compressor's physical footprint counts, not its logical size.
    fn used_bytes(&self, page_size: u64) -> u64 {
        let resident = u64::from(self.active)
            + u64::from(self.inactive)
            + u64::from(self.speculative)
            + u64::from(self.wired)
            + u64::from(self.compressed);
        let cache = u64::from(self.purgeable) + u64::from(self.external);
        resident.saturating_sub(cache).saturating_mul(page_size)
    }
}

#[cfg(target_os = "macos")]
pub(super) fn used_bytes() -> Option<u64> {
    use mach2::{
        mach_init::mach_host_self, mach_port::mach_port_deallocate, traps::mach_task_self,
    };
    use std::mem::{offset_of, zeroed};

    // HOST_VM_INFO64_REV1_COUNT, in integer_t units. Later fields vary by OS.
    const COUNT: u32 =
        (offset_of!(libc::vm_statistics64, swapped_count) / size_of::<libc::integer_t>()) as u32;
    let mut count = COUNT;
    // SAFETY: the integer-only buffer holds at least COUNT words. Release our
    // host send right on both success and failure before inspecting the result.
    let (stats, page_size) = unsafe {
        let mut stats = zeroed::<libc::vm_statistics64>();
        let host = mach_host_self();
        let result = libc::host_statistics64(
            host,
            libc::HOST_VM_INFO64,
            (&raw mut stats).cast(),
            &mut count,
        );
        mach_port_deallocate(mach_task_self(), host);
        if result != libc::KERN_SUCCESS || count < COUNT {
            return None;
        }
        (stats, mach2::vm_page_size::vm_page_size as u64)
    };
    let pages = VmPages {
        active: stats.active_count,
        inactive: stats.inactive_count,
        speculative: stats.speculative_count,
        wired: stats.wire_count,
        compressed: stats.compressor_page_count,
        purgeable: stats.purgeable_count,
        external: stats.external_page_count,
    };
    (page_size > 0).then(|| pages.used_bytes(page_size))
}

#[cfg(target_os = "macos")]
fn sysctl_u32(name: &std::ffi::CStr) -> Option<u32> {
    let mut value = 0u32;
    let mut size = size_of::<u32>();
    // SAFETY: name is terminated, the output buffer matches size, and no new value is supplied.
    let result = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            (&raw mut value).cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    (result == 0 && size == size_of::<u32>()).then_some(value)
}

#[cfg(target_os = "macos")]
pub(super) fn pressure() -> (Option<MemoryPressure>, Option<u8>) {
    decode_pressure(
        sysctl_u32(c"kern.memorystatus_vm_pressure_level"),
        sysctl_u32(c"kern.memorystatus_level"),
    )
}

fn decode_pressure(
    level: Option<u32>,
    available: Option<u32>,
) -> (Option<MemoryPressure>, Option<u8>) {
    // The kernel reports dispatch pressure flags independently of the percentage.
    let pressure = match level {
        Some(1) => Some(MemoryPressure::Normal),
        Some(2) => Some(MemoryPressure::Warning),
        Some(4) => Some(MemoryPressure::Critical),
        _ => None,
    };
    let percent = available.filter(|&v| v <= 100).map(|v| (100 - v) as u8);
    (pressure, percent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accounts_for_cache_and_native_page_size() {
        let pages = VmPages {
            active: 100,
            inactive: 70,
            speculative: 5,
            wired: 40,
            compressed: 50,
            purgeable: 15,
            external: 60,
        };
        assert_eq!(pages.used_bytes(4096), 190 * 4096);
        assert_eq!(pages.used_bytes(16384), 190 * 16384);
        let inconsistent = VmPages {
            external: u32::MAX,
            ..pages
        };
        assert_eq!(inconsistent.used_bytes(16384), 0);
    }

    #[test]
    fn pressure_fields_can_be_unavailable_independently() {
        use MemoryPressure::*;
        assert_eq!(decode_pressure(Some(1), Some(100)), (Some(Normal), Some(0)));
        assert_eq!(
            decode_pressure(Some(2), Some(37)),
            (Some(Warning), Some(63))
        );
        assert_eq!(decode_pressure(Some(4), None), (Some(Critical), None));
        assert_eq!(decode_pressure(None, Some(0)), (None, Some(100)));
        assert_eq!(decode_pressure(Some(0), Some(101)), (None, None));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn reads_native_vm_counters() {
        assert!(used_bytes().is_some_and(|bytes| bytes > 0));
    }
}
