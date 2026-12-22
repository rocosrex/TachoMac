//! 잠자기와 화면 꺼짐 상태에 따라 측정을 멈출지 정한다.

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
    /// 이벤트를 반영하고, 이후 측정이 돌아야 하면 `true`를 돌려준다.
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
