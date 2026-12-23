//! Decides whether to pause measurements based on sleep and display-off state.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerEvent {
    WillSleep,
    DidWake,
    ScreensDidSleep,
    ScreensDidWake,
}

#[derive(Default)]
pub struct PowerState {
    asleep: bool,
    screens_off: bool,
}

impl PowerState {
    /// Applies the event and returns `true` if measurements should continue afterward.
    pub fn apply(&mut self, event: PowerEvent) -> bool {
        match event {
            PowerEvent::WillSleep => self.asleep = true,
            PowerEvent::DidWake => self.asleep = false,
            PowerEvent::ScreensDidSleep => self.screens_off = true,
            PowerEvent::ScreensDidWake => self.screens_off = false,
        }
        !self.asleep && !self.screens_off
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_only_when_awake_with_screens_on() {
        let mut power = PowerState::default();
        assert!(!power.apply(PowerEvent::ScreensDidSleep));
        assert!(!power.apply(PowerEvent::WillSleep));
        assert!(!power.apply(PowerEvent::DidWake));
        assert!(power.apply(PowerEvent::ScreensDidWake));
    }
}
