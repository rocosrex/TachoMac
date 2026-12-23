//! Menu bar update cadence.
//!
//! Changing the menu bar image causes macOS to redraw a copy on every monitor. This cost
//! is roughly 80% of total app CPU, so the menu bar is updated less often than measurements (2 s).

const TICKS_PER_UPDATE: u32 = 3;

#[derive(Default)]
pub struct MenuBarCadence {
    ticks: u32,
}

impl MenuBarCadence {
    /// Called on every measurement tick. Returns `true` when the menu bar
    /// is also due for an update.
    /// The first measurement has no CPU value,
    /// so the second measurement is also reflected immediately.
    pub fn tick(&mut self) -> bool {
        let due = self.ticks == 0 || self.ticks % TICKS_PER_UPDATE == 1;
        self.ticks = self.ticks.wrapping_add(1);
        due
    }

    pub fn restart(&mut self) {
        self.ticks = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_first_real_value_then_every_third_tick() {
        let mut cadence = MenuBarCadence::default();
        let due: Vec<bool> = (0..8).map(|_| cadence.tick()).collect();
        assert_eq!(due, [true, true, false, false, true, false, false, true]);
    }

    #[test]
    fn restart_begins_the_sequence_again() {
        let mut cadence = MenuBarCadence::default();
        for _ in 0..3 {
            cadence.tick();
        }
        cadence.restart();
        assert!(cadence.tick());
        assert!(cadence.tick());
        assert!(!cadence.tick());
    }
}
