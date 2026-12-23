//! Measures CPU, GPU, and memory usage on Mac.

mod calc;
mod sys;

use calc::CpuTicks;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryUsage {
    pub used_bytes: u64,
    pub total_bytes: u64,
}

impl MemoryUsage {
    pub fn percent(self) -> f32 {
        calc::clamp_percent(self.used_bytes as f64 / self.total_bytes as f64 * 100.0)
    }
}

/// Items that could not be read are `None`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub cpu_percent: Option<f32>,
    pub gpu_percent: Option<f32>,
    pub memory: Option<MemoryUsage>,
}

pub struct Sampler {
    host: sys::Host,
    gpu: Option<sys::Gpu>,
    last_ticks: Option<CpuTicks>,
}

impl Sampler {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self {
            host: sys::Host::new(),
            gpu: sys::Gpu::find(),
            last_ticks: None,
        }
    }

    pub fn sample(&mut self) -> Snapshot {
        Snapshot {
            cpu_percent: self.sample_cpu(),
            gpu_percent: self.sample_gpu(),
            memory: self.sample_memory(),
        }
    }

    /// Discards the CPU baseline after waking from sleep.
    pub fn reset(&mut self) {
        self.last_ticks = None;
    }

    fn sample_cpu(&mut self) -> Option<f32> {
        let now = self.host.cpu_ticks()?;
        let prev = self.last_ticks.replace(now)?;
        calc::cpu_percent(prev, now)
    }

    fn sample_gpu(&mut self) -> Option<f32> {
        if self.gpu.is_none() {
            self.gpu = sys::Gpu::find();
        }
        let value = self.gpu.as_ref()?.utilization();
        if value.is_none() {
            // Look up the service again on the next cycle.
            self.gpu = None;
        }
        value.map(calc::clamp_percent)
    }

    fn sample_memory(&self) -> Option<MemoryUsage> {
        Some(MemoryUsage {
            used_bytes: calc::used_bytes(self.host.vm_pages()?, sys::page_size()?),
            total_bytes: sys::total_memory()?,
        })
    }
}
