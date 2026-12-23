//! 메뉴바 갱신 주기.
//!
//! 메뉴바 이미지를 바꾸면 macOS가 모니터마다 복제본을 다시 그린다. 이 비용이
//! 앱 전체의 약 80%라서 측정(2초)보다 드물게 갱신한다.

const TICKS_PER_UPDATE: u32 = 3;

#[derive(Default)]
pub struct MenuBarCadence {
    ticks: u32,
}

impl MenuBarCadence {
    /// 측정할 때마다 호출한다. 메뉴바도 갱신할 차례면 `true`를 돌려준다.
    /// 첫 측정에는 CPU 값이 없으므로 두 번째 측정도 바로 반영한다.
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
