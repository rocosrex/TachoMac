//! 60-second history used for the history graph.

use std::collections::VecDeque;

use crate::readout::Readout;

/// Drawing 60 seconds at 2-second intervals requires 31 samples including both endpoints.
pub const CAPACITY: usize = 31;

/// Percentages in CPU, GPU, memory order.
type Sample = [Option<u8>; 3];

#[derive(Clone, Default)]
pub struct History {
    samples: VecDeque<Sample>,
}

impl History {
    pub fn push(&mut self, readout: Readout) {
        if self.samples.len() == CAPACITY {
            self.samples.pop_front();
        }
        self.samples
            .push_back([readout.cpu, readout.gpu, readout.mem.map(|m| m.percent)]);
    }

    pub fn clear(&mut self) {
        self.samples.clear();
    }

    /// Segments split at gaps in the data. Each point is (horizontal position 0–1, percentage)
    /// where 1 is the most recent.
    pub fn segments(&self, metric: usize) -> Vec<Vec<(f64, u8)>> {
        let offset = CAPACITY - self.samples.len();
        let mut segments = vec![Vec::new()];
        for (index, sample) in self.samples.iter().enumerate() {
            match sample[metric] {
                Some(percent) => {
                    let x = (offset + index) as f64 / (CAPACITY - 1) as f64;
                    segments
                        .last_mut()
                        .expect("always contains at least one element")
                        .push((x, percent));
                }
                None => segments.push(Vec::new()),
            }
        }
        segments.retain(|segment| !segment.is_empty());
        segments
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cpu(value: Option<u8>) -> Readout {
        Readout {
            cpu: value,
            ..Readout::default()
        }
    }

    #[test]
    fn newest_sample_is_at_the_right_edge() {
        let mut history = History::default();
        history.push(cpu(Some(10)));
        history.push(cpu(Some(20)));
        assert_eq!(history.segments(0), [vec![(29.0 / 30.0, 10), (1.0, 20)]]);
    }

    #[test]
    fn old_samples_are_dropped() {
        let mut history = History::default();
        for value in 0..40 {
            history.push(cpu(Some(value)));
        }
        let segments = history.segments(0);
        assert_eq!(segments[0].len(), CAPACITY);
        assert_eq!(segments[0][0], (0.0, 9));
    }

    #[test]
    fn missing_value_breaks_the_line() {
        let mut history = History::default();
        for value in [Some(1), None, Some(3)] {
            history.push(cpu(value));
        }
        assert_eq!(history.segments(0).len(), 2);
        assert!(history.segments(1).is_empty());
    }
}
