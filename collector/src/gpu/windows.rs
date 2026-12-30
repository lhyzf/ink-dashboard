use std::collections::HashMap;
use windows::{
    Win32::{
        Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1},
        System::Performance::{
            PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE_ITEM_W,
            PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA, PdhAddEnglishCounterW,
            PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
        },
    },
    core::w,
};

pub struct Gpu {
    pub model: String,
    adapter: String,
    counters: Option<Counters>,
}

struct Counters {
    query: PDH_HQUERY,
    utilization: PDH_HCOUNTER,
}

impl Drop for Counters {
    fn drop(&mut self) {
        // Closing the query releases all counters added to it.
        unsafe { PdhCloseQuery(self.query) };
    }
}

fn primary_adapter() -> Option<(String, String)> {
    // SAFETY: the factory and adapters are owned COM objects local to the collector.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        for index in 0.. {
            let desc = factory.EnumAdapters1(index).ok()?.GetDesc1().ok()?;
            if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            let end = desc
                .Description
                .iter()
                .position(|c| *c == 0)
                .unwrap_or(desc.Description.len());
            let model = String::from_utf16_lossy(&desc.Description[..end]);
            let luid = desc.AdapterLuid;
            return Some((
                model,
                format!("luid_0x{:08x}_0x{:08x}_", luid.HighPart, luid.LowPart),
            ));
        }
        None
    }
}

impl Counters {
    fn open() -> Option<Self> {
        let mut query = PDH_HQUERY::default();
        // SAFETY: PDH writes live handles to the provided out-parameters.
        unsafe {
            if PdhOpenQueryW(None, 0, &mut query) != 0 {
                return None;
            }
            let mut counters = Self {
                query,
                utilization: PDH_HCOUNTER::default(),
            };
            if PdhAddEnglishCounterW(
                query,
                w!(r"\GPU Engine(*)\Utilization Percentage"),
                0,
                &mut counters.utilization,
            ) != 0
            {
                return None;
            }
            PdhCollectQueryData(query);
            Some(counters)
        }
    }

    fn read(&self, adapter: &str) -> Option<f32> {
        let (mut bytes, mut count) = (0, 0);
        // SAFETY: PDH reports bytes for an aligned array followed by UTF-16 names.
        // Keep the entire allocation alive until all names and values are consumed.
        unsafe {
            if PdhCollectQueryData(self.query) != 0
                || PdhGetFormattedCounterArrayW(
                    self.utilization,
                    PDH_FMT_DOUBLE,
                    &mut bytes,
                    &mut count,
                    None,
                ) != PDH_MORE_DATA
            {
                return None;
            }
            let slots = (bytes as usize).div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>());
            let mut data = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); slots];
            if PdhGetFormattedCounterArrayW(
                self.utilization,
                PDH_FMT_DOUBLE,
                &mut bytes,
                &mut count,
                Some(data.as_mut_ptr()),
            ) != 0
            {
                // Engine instances may change between calls. Retry on the next sample.
                return None;
            }
            let mut engines = HashMap::<&str, f64>::new();
            let names: Vec<_> = data
                .iter()
                .take(count as usize)
                .filter_map(|item| {
                    if item.szName.is_null()
                        || !matches!(
                            item.FmtValue.CStatus,
                            PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA
                        )
                    {
                        return None;
                    }
                    Some((
                        item.szName.to_string().ok()?.to_ascii_lowercase(),
                        item.FmtValue.Anonymous.doubleValue,
                    ))
                })
                .collect();
            // Counters are per process. Sum processes on each engine and report the busiest engine.
            for (name, value) in &names {
                if let Some((_, engine)) = name.split_once(adapter) {
                    *engines.entry(engine).or_default() += value;
                }
            }
            engines
                .into_values()
                .reduce(f64::max)
                .map(|v| v.clamp(0.0, 100.0) as f32)
        }
    }
}

impl Gpu {
    pub fn new() -> Self {
        let (model, adapter) = primary_adapter().unwrap_or_default();
        let counters = if adapter.is_empty() {
            None
        } else {
            Counters::open()
        };
        Self {
            model,
            adapter,
            counters,
        }
    }

    pub fn usage(&self) -> Option<f32> {
        self.counters.as_ref()?.read(&self.adapter)
    }
}
