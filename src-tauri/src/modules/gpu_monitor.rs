
#[cfg(target_os = "windows")]
mod windows_gpu {
    use std::mem::size_of;
    use std::ptr::null_mut;

    use windows_sys::Win32::System::Performance::{
        PdhAddEnglishCounterW,
        PdhCloseQuery,
        PdhCollectQueryData,
        PdhGetFormattedCounterArrayW,
        PdhOpenQueryW,
        PDH_FMT_COUNTERVALUE_ITEM_W,
        PDH_FMT_DOUBLE,
        PDH_HCOUNTER,
        PDH_HQUERY,
        PDH_MORE_DATA,
    };

    const ERROR_SUCCESS: u32 = 0;

    pub struct GpuMonitor {
        // Храним дескрипторы как usize, чтобы состояние
        // можно было безопасно передавать между потоками.
        query: usize,
        counter: usize,
    }

    impl GpuMonitor {
        pub fn new() -> Self {
            unsafe {
                let mut query: PDH_HQUERY = null_mut();

                if PdhOpenQueryW(
                    std::ptr::null(),
                    0,
                    &mut query,
                ) != ERROR_SUCCESS {
                    return Self {
                        query: 0,
                        counter: 0,
                    };
                }

                let path: Vec<u16> =
                    "\\GPU Engine(*)\\Utilization Percentage"
                        .encode_utf16()
                        .chain(std::iter::once(0))
                        .collect();

                let mut counter: PDH_HCOUNTER = null_mut();

                if PdhAddEnglishCounterW(
                    query,
                    path.as_ptr(),
                    0,
                    &mut counter,
                ) != ERROR_SUCCESS {
                    PdhCloseQuery(query);

                    return Self {
                        query: 0,
                        counter: 0,
                    };
                }

                // Первый сбор нужен для инициализации счётчика.
                PdhCollectQueryData(query);

                Self {
                    query: query as usize,
                    counter: counter as usize,
                }
            }
        }

        pub fn collect(&mut self) -> Option<f32> {
            if self.query == 0 || self.counter == 0 {
                return None;
            }

            unsafe {
                let query = self.query as PDH_HQUERY;
                let counter = self.counter as PDH_HCOUNTER;

                if PdhCollectQueryData(query) != ERROR_SUCCESS {
                    return None;
                }

                let mut buffer_size = 0u32;
                let mut item_count = 0u32;

                let first_result = PdhGetFormattedCounterArrayW(
                    counter,
                    PDH_FMT_DOUBLE,
                    &mut buffer_size,
                    &mut item_count,
                    null_mut(),
                );

                if first_result != PDH_MORE_DATA || buffer_size == 0 {
                    return None;
                }

                // Vec<usize> обеспечивает достаточное выравнивание.
                let words = (buffer_size as usize
                    + size_of::<usize>() - 1)
                    / size_of::<usize>();

                let mut buffer = vec![0usize; words];

                let result = PdhGetFormattedCounterArrayW(
                    counter,
                    PDH_FMT_DOUBLE,
                    &mut buffer_size,
                    &mut item_count,
                    buffer.as_mut_ptr()
                        as *mut PDH_FMT_COUNTERVALUE_ITEM_W,
                );

                if result != ERROR_SUCCESS {
                    return None;
                }

                let items = std::slice::from_raw_parts(
                    buffer.as_ptr()
                        as *const PDH_FMT_COUNTERVALUE_ITEM_W,
                    item_count as usize,
                );

                // Складываем загрузку разных процессов
                // внутри каждого отдельного GPU Engine.
                let mut engines: std::collections::HashMap<String, f64> =
                    std::collections::HashMap::new();

                for item in items {
                    if item.szName.is_null() {
                        continue;
                    }

                    if item.FmtValue.CStatus != 0 {
                        continue;
                    }

                    let instance = std::ffi::CStr::from_ptr(
                        item.szName as *const i8
                    );

                    let _ = instance;
                }

                // Имена PDH — UTF-16, поэтому читаем их отдельно.
                for item in items {
                    if item.szName.is_null()
                        || item.FmtValue.CStatus != 0
                    {
                        continue;
                    }

                    let mut length = 0usize;

                    while *item.szName.add(length) != 0 {
                        length += 1;
                    }

                    let name = String::from_utf16_lossy(
                        std::slice::from_raw_parts(
                            item.szName,
                            length,
                        ),
                    );

                    let Some(engine_start) = name.find("_phys_") else {
                        continue;
                    };

                    // Отбрасываем PID, оставляем физический GPU,
                    // номер Engine и тип Engine.
                    let engine_key = name[engine_start..].to_string();

                    let value =
                        item.FmtValue.Anonymous.doubleValue;

                    if value.is_finite() && value >= 0.0 {
                        *engines.entry(engine_key).or_insert(0.0) += value;
                    }
                }

                // Общая загрузка — наиболее загруженный Engine,
                // а не сумма всех Engine.
                let usage = engines
                    .values()
                    .copied()
                    .fold(0.0f64, f64::max);

                Some(usage.clamp(0.0, 100.0) as f32)
            }
        }
    }

    impl Drop for GpuMonitor {
        fn drop(&mut self) {
            if self.query != 0 {
                unsafe {
                    PdhCloseQuery(self.query as PDH_HQUERY);
                }
            }
        }
    }
}

#[cfg(target_os = "windows")]
pub use windows_gpu::GpuMonitor;

#[cfg(not(target_os = "windows"))]
pub struct GpuMonitor;

#[cfg(not(target_os = "windows"))]
impl GpuMonitor {
    pub fn new() -> Self {
        Self
    }

    pub fn collect(&mut self) -> Option<f32> {
        None
    }
}
