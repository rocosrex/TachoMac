//! 계기 각도와 창 위치 계산.

use objc2_foundation::{NSPoint, NSRect};

const START_DEGREES: f64 = 135.0;
const SWEEP_DEGREES: f64 = 270.0;
const SCREEN_MARGIN: f64 = 24.0;

/// y축이 아래로 향하는 좌표계에서 퍼센트에 해당하는 각도.
pub fn needle_degrees(percent: f64) -> f64 {
    START_DEGREES + SWEEP_DEGREES * percent.clamp(0.0, 100.0) / 100.0
}

pub fn point_on_dial(center: NSPoint, radius: f64, percent: f64) -> NSPoint {
    let angle = needle_degrees(percent).to_radians();
    NSPoint::new(
        center.x + radius * angle.cos(),
        center.y + radius * angle.sin(),
    )
}

/// 창 중심이 어느 화면에도 없으면 주 화면 오른쪽 위 좌표를 돌려준다.
/// `screens`의 첫 항목이 주 화면이다. 좌표계는 AppKit 기준(y축 위쪽)이다.
pub fn corrected_origin(window: NSRect, screens: &[NSRect]) -> Option<NSPoint> {
    let x = window.origin.x + window.size.width / 2.0;
    let y = window.origin.y + window.size.height / 2.0;
    let visible = screens.iter().any(|s| {
        (s.origin.x..s.origin.x + s.size.width).contains(&x)
            && (s.origin.y..s.origin.y + s.size.height).contains(&y)
    });
    if visible {
        return None;
    }
    screens.first().map(|main| top_right_origin(window, *main))
}

pub fn top_right_origin(window: NSRect, screen: NSRect) -> NSPoint {
    NSPoint::new(
        screen.origin.x + screen.size.width - window.size.width - SCREEN_MARGIN,
        screen.origin.y + screen.size.height - window.size.height - SCREEN_MARGIN,
    )
}

#[cfg(test)]
mod tests {
    use objc2_foundation::NSSize;

    use super::*;

    fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
        NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
    }

    #[test]
    fn needle_covers_270_degrees() {
        assert_eq!(needle_degrees(0.0), 135.0);
        assert_eq!(needle_degrees(50.0), 270.0);
        assert_eq!(needle_degrees(100.0), 405.0);
    }

    #[test]
    fn needle_stays_on_scale() {
        assert_eq!(needle_degrees(-5.0), 135.0);
        assert_eq!(needle_degrees(140.0), 405.0);
    }

    #[test]
    fn fifty_percent_points_up() {
        let p = point_on_dial(NSPoint::new(100.0, 100.0), 50.0, 50.0);
        assert!((p.x - 100.0).abs() < 1e-9);
        assert!((p.y - 50.0).abs() < 1e-9);
    }

    #[test]
    fn window_on_any_screen_is_kept() {
        let screens = [
            rect(0.0, 0.0, 1920.0, 1080.0),
            rect(1920.0, 0.0, 1920.0, 1080.0),
        ];
        assert_eq!(
            corrected_origin(rect(2000.0, 100.0, 360.0, 236.0), &screens),
            None
        );
    }

    #[test]
    fn lost_window_returns_to_main_screen() {
        let screens = [rect(0.0, 0.0, 1920.0, 1080.0)];
        let origin = corrected_origin(rect(2000.0, 100.0, 360.0, 236.0), &screens);
        assert_eq!(origin, Some(NSPoint::new(1536.0, 820.0)));
    }

    #[test]
    fn nothing_to_correct_without_screens() {
        assert_eq!(corrected_origin(rect(0.0, 0.0, 360.0, 236.0), &[]), None);
    }
}
