//! 进程内存采样：1 ms 轮询当前工作集，取每阶段峰值；
//! 另用 OS 记录的 PeakWorkingSetSize 做整进程峰值兜底（采样不会漏掉短尖峰）。
//!
//! 全部用 kernel32 / psapi 的公开接口，不引入额外 crate。

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::thread::{self, JoinHandle};
    use std::time::Duration;

    #[repr(C)]
    struct Pmc {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn K32GetProcessMemoryInfo(
            process: *mut c_void,
            counters: *mut Pmc,
            cb: u32,
        ) -> i32;
    }

    fn counters() -> Option<Pmc> {
        let mut c: Pmc = unsafe { std::mem::zeroed() };
        c.cb = std::mem::size_of::<Pmc>() as u32;
        let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
        (ok != 0).then_some(c)
    }

    pub fn working_set() -> usize {
        counters().map(|c| c.working_set_size).unwrap_or(0)
    }

    pub fn os_peak_working_set() -> usize {
        counters().map(|c| c.peak_working_set_size).unwrap_or(0)
    }

    pub struct Sampler {
        peak: Arc<AtomicUsize>,
        stop: Arc<AtomicBool>,
        handle: Option<JoinHandle<()>>,
    }

    impl Sampler {
        pub fn start() -> Self {
            let peak = Arc::new(AtomicUsize::new(working_set()));
            let stop = Arc::new(AtomicBool::new(false));
            let p = Arc::clone(&peak);
            let s = Arc::clone(&stop);
            let handle = thread::spawn(move || {
                while !s.load(Ordering::Relaxed) {
                    p.fetch_max(working_set(), Ordering::Relaxed);
                    thread::sleep(Duration::from_millis(1));
                }
            });
            Self {
                peak,
                stop,
                handle: Some(handle),
            }
        }

        /// 从"当前工作集"重新开始记录峰值，用于区分加载阶段 / 查询阶段。
        pub fn reset(&self) {
            self.peak.store(working_set(), Ordering::Relaxed);
        }

        pub fn peak(&self) -> usize {
            self.peak.load(Ordering::Relaxed)
        }
    }

    impl Drop for Sampler {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(h) = self.handle.take() {
                let _ = h.join();
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn working_set() -> usize {
        0
    }

    pub fn os_peak_working_set() -> usize {
        0
    }

    pub struct Sampler;

    impl Sampler {
        pub fn start() -> Self {
            Self
        }
        pub fn reset(&self) {}
        pub fn peak(&self) -> usize {
            0
        }
    }
}

pub use imp::{Sampler, os_peak_working_set, working_set};
