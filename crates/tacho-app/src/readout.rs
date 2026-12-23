//! Converts raw measurements into values ready to display on screen.

use tacho_metrics::{MemoryUsage, Snapshot};

const GIB: f64 = (1u64 << 30) as f64;

/// Displayed memory value. Capacity is an integer in 0.1 GB units,
/// so equal display means equal value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryReadout {
    pub percent: u8,
    pub used_tenths: u32,
    pub total_tenths: u32,
}

impl MemoryReadout {
    pub fn from_usage(usage: MemoryUsage) -> Self {
        let tenths = |bytes: u64| (bytes as f64 / GIB * 10.0).round() as u32;
        Self {
            percent: round_percent(usage.percent()),
            used_tenths: tenths(usage.used_bytes),
            total_tenths: tenths(usage.total_bytes),
        }
    }

    pub fn used_text(self) -> String {
        format!("{:.1}", f64::from(self.used_tenths) / 10.0)
    }

    pub fn total_text(self) -> String {
        format!("{}GB", f64::from(self.total_tenths) / 10.0)
    }
}

/// Values shown on screen. Items that could not be read are `None`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Readout {
    pub cpu: Option<u8>,
    pub gpu: Option<u8>,
    pub mem: Option<MemoryReadout>,
}

impl Readout {
    pub fn from_snapshot(snapshot: &Snapshot) -> Self {
        Self {
            cpu: snapshot.cpu_percent.map(round_percent),
            gpu: snapshot.gpu_percent.map(round_percent),
            mem: snapshot.memory.map(MemoryReadout::from_usage),
        }
    }
}

fn round_percent(value: f32) -> u8 {
    value.round().clamp(0.0, 100.0) as u8
}

pub fn percent_text(value: Option<u8>) -> String {
    value.map_or_else(|| "--".to_owned(), |v| format!("{v}%"))
}

pub fn memory_text(memory: Option<MemoryReadout>) -> String {
    memory.map_or_else(
        || "--".to_owned(),
        |m| format!("{} / {}", m.used_text(), m.total_text()),
    )
}

/// Reports a read failure only once, when the status changes.
#[derive(Default)]
pub struct FailureLog {
    failed: [bool; 3],
}

impl FailureLog {
    /// Returns the names of newly failed items. While `cpu_warming`, the baseline is still being
    /// established, so a missing CPU value is not a failure.
    pub fn update(&mut self, readout: Readout, cpu_warming: bool) -> Vec<&'static str> {
        let now = [
            ("CPU", readout.cpu.is_none() && !cpu_warming),
            ("GPU", readout.gpu.is_none()),
            ("MEM", readout.mem.is_none()),
        ];
        let mut newly_failed = Vec::new();
        for (was, (name, is)) in self.failed.iter_mut().zip(now) {
            if is && !*was {
                newly_failed.push(name);
            }
            *was = is;
        }
        newly_failed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OK: Readout = Readout {
        cpu: Some(1),
        gpu: Some(2),
        mem: Some(MemoryReadout {
            percent: 3,
            used_tenths: 7,
            total_tenths: 240,
        }),
    };

    fn memory(used_gib: f64, total_gib: u64) -> MemoryUsage {
        MemoryUsage {
            used_bytes: (used_gib * GIB) as u64,
            total_bytes: total_gib << 30,
        }
    }

    #[test]
    fn snapshot_is_rounded_to_displayed_precision() {
        let snapshot = Snapshot {
            cpu_percent: Some(41.6),
            gpu_percent: None,
            memory: Some(memory(17.23, 24)),
        };
        let readout = Readout::from_snapshot(&snapshot);
        assert_eq!((readout.cpu, readout.gpu), (Some(42), None));
        assert_eq!(
            readout.mem,
            Some(MemoryReadout {
                percent: 72,
                used_tenths: 172,
                total_tenths: 240
            })
        );
    }

    #[test]
    fn percent_text_shows_dashes_when_unknown() {
        assert_eq!(percent_text(Some(42)), "42%");
        assert_eq!(percent_text(Some(100)), "100%");
        assert_eq!(percent_text(None), "--");
    }

    #[test]
    fn memory_text_shows_used_and_total() {
        let mem = MemoryReadout::from_usage(memory(17.2, 24));
        assert_eq!(mem.used_text(), "17.2");
        assert_eq!(mem.total_text(), "24GB");
        assert_eq!(memory_text(Some(mem)), "17.2 / 24GB");
        assert_eq!(memory_text(None), "--");
    }

    #[test]
    fn fractional_total_keeps_one_decimal() {
        let mem = MemoryReadout {
            percent: 50,
            used_tenths: 40,
            total_tenths: 75,
        };
        assert_eq!(memory_text(Some(mem)), "4.0 / 7.5GB");
    }

    #[test]
    fn failure_is_reported_once_until_recovery() {
        let mut log = FailureLog::default();
        let broken = Readout { gpu: None, ..OK };
        assert_eq!(log.update(broken, false), ["GPU"]);
        assert!(log.update(broken, false).is_empty());
        assert!(log.update(OK, false).is_empty());
        assert_eq!(log.update(broken, false), ["GPU"]);
    }

    #[test]
    fn warming_cpu_is_not_a_failure() {
        let mut log = FailureLog::default();
        let warming = Readout { cpu: None, ..OK };
        assert!(log.update(warming, true).is_empty());
        assert_eq!(log.update(warming, false), ["CPU"]);
    }
}
