//! Gauge angle and window position calculations.

use objc2_foundation::{NSPoint, NSRect, NSSize};

const START_DEGREES: f64 = 135.0;
const SWEEP_DEGREES: f64 = 270.0;
const SCREEN_MARGIN: f64 = 24.0;

/// Angle for a percentage in a coordinate system whose y-axis points downward.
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

/// Returns a top-right position on the main screen if the window center is not on any screen.
/// The first element of `screens` is the main screen.
/// Coordinates use the AppKit convention (y-axis upward).
pub fn corrected_origin(window: NSRect, screens: &[NSRect]) -> Option<NSPoint> {
    let visible = screens.iter().any(|s| contains_center(s, window));
    if visible {
        return None;
    }
    screens.first().map(|main| top_right_origin(window, *main))
}

/// Resizes while anchoring the top-left corner,
/// then constrains the window to the screen that contained its center.
pub fn resized_frame(window: NSRect, size: NSSize, screens: &[NSRect]) -> NSRect {
    let top = window.origin.y + window.size.height;
    let mut origin = NSPoint::new(window.origin.x, top - size.height);
    if let Some(s) = screens.iter().find(|s| contains_center(s, window)) {
        // If the screen is smaller than the window, align to the bottom-left.
        origin.x = origin
            .x
            .min(s.origin.x + s.size.width - size.width)
            .max(s.origin.x);
        origin.y = origin
            .y
            .min(s.origin.y + s.size.height - size.height)
            .max(s.origin.y);
    }
    NSRect::new(origin, size)
}

fn contains_center(screen: &NSRect, window: NSRect) -> bool {
    let x = window.origin.x + window.size.width / 2.0;
    let y = window.origin.y + window.size.height / 2.0;
    (screen.origin.x..screen.origin.x + screen.size.width).contains(&x)
        && (screen.origin.y..screen.origin.y + screen.size.height).contains(&y)
}

pub fn top_right_origin(window: NSRect, screen: NSRect) -> NSPoint {
    NSPoint::new(
        screen.origin.x + screen.size.width - window.size.width - SCREEN_MARGIN,
        screen.origin.y + screen.size.height - window.size.height - SCREEN_MARGIN,
    )
}

pub fn format_origin(origin: NSPoint) -> String {
    format!("{} {}", origin.x, origin.y)
}

pub fn parse_origin(text: &str) -> Option<NSPoint> {
    let mut numbers = text
        .split(' ')
        .map(|n| n.parse::<f64>().ok().filter(|n| n.is_finite()));
    let origin = NSPoint::new(numbers.next()??, numbers.next()??);
    numbers.next().is_none().then_some(origin)
}

#[cfg(test)]
mod tests {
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

    #[test]
    fn resize_keeps_top_left_corner() {
        let screens = [rect(0.0, 0.0, 1920.0, 1080.0)];
        let frame = resized_frame(
            rect(100.0, 500.0, 360.0, 236.0),
            NSSize::new(420.0, 164.0),
            &screens,
        );
        assert_eq!(frame, rect(100.0, 572.0, 420.0, 164.0));
    }

    #[test]
    fn resize_stays_inside_the_screen() {
        let screens = [rect(0.0, 0.0, 1920.0, 1080.0)];
        let frame = resized_frame(
            rect(1536.0, 4.0, 360.0, 236.0),
            NSSize::new(420.0, 260.0),
            &screens,
        );
        assert_eq!(frame, rect(1500.0, 0.0, 420.0, 260.0));
    }

    #[test]
    fn origin_text_round_trips() {
        let origin = NSPoint::new(-2000.5, 1500.0);
        assert_eq!(parse_origin(&format_origin(origin)), Some(origin));
    }

    #[test]
    fn broken_origin_text_is_ignored() {
        for text in ["", "12", "a b", "1 2 3", "NaN 1", "inf 0"] {
            assert_eq!(parse_origin(text), None, "{text}");
        }
    }
}
