//! 측정값을 화면에 표시할 값으로 바꾼다.

use tacho_metrics::{MemoryUsage, Snapshot};

const GIB: f64 = (1u64 << 30) as f64;

/// 화면에 보이는 정수 퍼센트. 읽지 못한 항목은 `None`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Readout {
    pub cpu: Option<u8>,
    pub gpu: Option<u8>,
    pub mem: Option<u8>,
}

impl Readout {
    pub fn from_snapshot(snapshot: &Snapshot) -> Self {
        let round = |value: f32| value.round().clamp(0.0, 100.0) as u8;
        Self {
            cpu: snapshot.cpu_percent.map(round),
            gpu: snapshot.gpu_percent.map(round),
            mem: snapshot.memory.map(|m| round(m.percent())),
        }
    }
}

pub fn percent_text(value: Option<u8>) -> String {
    value.map_or_else(|| "--".to_owned(), |v| format!("{v}%"))
}

pub fn memory_text(memory: Option<MemoryUsage>) -> String {
    match memory {
        Some(m) => format!(
            "메모리 {:.1} / {:.0}GB",
            m.used_bytes as f64 / GIB,
            m.total_bytes as f64 / GIB
        ),
        None => "메모리 --".to_owned(),
    }
}

/// 읽기 실패를 상태가 바뀔 때만 한 번 알린다.
#[derive(Default)]
pub struct FailureLog {
    failed: [bool; 3],
}

impl FailureLog {
    /// 새로 실패한 항목 이름을 돌려준다. `cpu_warming`이면 비교 기준을 만드는
    /// 중이므로 CPU 값이 없어도 실패가 아니다.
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
        mem: Some(3),
    };

    #[test]
    fn snapshot_is_rounded_to_whole_percent() {
        let snapshot = Snapshot {
            cpu_percent: Some(41.6),
            gpu_percent: None,
            memory: Some(MemoryUsage {
                used_bytes: 3,
                total_bytes: 4,
            }),
        };
        assert_eq!(
            Readout::from_snapshot(&snapshot),
            Readout {
                cpu: Some(42),
                gpu: None,
                mem: Some(75)
            }
        );
    }

    #[test]
    fn percent_text_shows_dashes_when_unknown() {
        assert_eq!(percent_text(Some(42)), "42%");
        assert_eq!(percent_text(Some(100)), "100%");
        assert_eq!(percent_text(None), "--");
    }

    #[test]
    fn memory_text_uses_binary_gigabytes() {
        let memory = MemoryUsage {
            used_bytes: (17.2 * GIB) as u64,
            total_bytes: 24 << 30,
        };
        assert_eq!(memory_text(Some(memory)), "메모리 17.2 / 24GB");
        assert_eq!(memory_text(None), "메모리 --");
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
