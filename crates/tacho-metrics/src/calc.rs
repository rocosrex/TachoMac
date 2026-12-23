//! Pure calculations isolated from system calls.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CpuTicks {
    pub user: u32,
    pub system: u32,
    pub idle: u32,
    pub nice: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VmPages {
    pub internal: u64,
    pub purgeable: u64,
    pub wired: u64,
    pub compressor: u64,
}

/// CPU utilization between two measurements. Returns `None` if no ticks elapsed.
pub fn cpu_percent(prev: CpuTicks, now: CpuTicks) -> Option<f32> {
    // Kernel counters are 32-bit and can wrap around.
    let diff = |a: u32, b: u32| u64::from(b.wrapping_sub(a));
    let busy =
        diff(prev.user, now.user) + diff(prev.system, now.system) + diff(prev.nice, now.nice);
    let total = busy + diff(prev.idle, now.idle);
    (total > 0).then(|| clamp_percent(busy as f64 / total as f64 * 100.0))
}

pub fn used_bytes(pages: VmPages, page_size: u64) -> u64 {
    let app = pages.internal.saturating_sub(pages.purgeable);
    (app + pages.wired + pages.compressor) * page_size
}

pub fn clamp_percent(value: f64) -> f32 {
    value.clamp(0.0, 100.0) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ticks(user: u32, system: u32, idle: u32, nice: u32) -> CpuTicks {
        CpuTicks {
            user,
            system,
            idle,
            nice,
        }
    }

    #[test]
    fn cpu_counts_user_system_and_nice_as_busy() {
        let result = cpu_percent(ticks(100, 100, 100, 100), ticks(120, 110, 160, 110));
        assert_eq!(result, Some(40.0));
    }

    #[test]
    fn cpu_is_zero_when_only_idle_advances() {
        assert_eq!(
            cpu_percent(ticks(5, 5, 5, 5), ticks(5, 5, 105, 5)),
            Some(0.0)
        );
    }

    #[test]
    fn cpu_survives_counter_overflow() {
        let result = cpu_percent(ticks(u32::MAX - 9, 0, 0, 0), ticks(40, 0, 50, 0));
        assert_eq!(result, Some(50.0));
    }

    #[test]
    fn cpu_is_unknown_without_elapsed_ticks() {
        assert_eq!(cpu_percent(ticks(1, 2, 3, 4), ticks(1, 2, 3, 4)), None);
    }

    #[test]
    fn memory_excludes_purgeable_pages() {
        let pages = VmPages {
            internal: 100,
            purgeable: 10,
            wired: 20,
            compressor: 30,
        };
        assert_eq!(used_bytes(pages, 16384), 140 * 16384);
    }

    #[test]
    fn memory_does_not_underflow() {
        let pages = VmPages {
            internal: 1,
            purgeable: 5,
            wired: 2,
            compressor: 0,
        };
        assert_eq!(used_bytes(pages, 1), 2);
    }

    #[test]
    fn percent_is_clamped() {
        assert_eq!(clamp_percent(-1.0), 0.0);
        assert_eq!(clamp_percent(101.0), 100.0);
    }
}
