//! Drawing utilities shared by multiple views.

use block2::RcBlock;
use objc2::{
    rc::Retained,
    runtime::{AnyObject, Bool},
};
use objc2_app_kit::{
    NSBezierPath, NSColor, NSCompositingOperation, NSFont, NSFontAttributeName, NSFontWeight,
    NSFontWeightMedium, NSFontWeightSemibold, NSForegroundColorAttributeName, NSImage,
    NSLineCapStyle, NSStringDrawing,
};
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};

pub fn line(from: NSPoint, to: NSPoint, width: f64, color: &NSColor) {
    let path = NSBezierPath::bezierPath();
    path.moveToPoint(from);
    path.lineToPoint(to);
    path.setLineWidth(width);
    path.setLineCapStyle(NSLineCapStyle::Round);
    color.setStroke();
    path.stroke();
}

/// Draws a single line of text centered on `center`.
pub fn draw_text(text: &str, center: NSPoint, size: f64, weight: NSFontWeight, color: &NSColor) {
    draw_aligned(text, center, 0.5, size, weight, color);
}

/// Draws a single line of text starting at `left`, vertically centered on it.
pub fn draw_text_left(text: &str, left: NSPoint, size: f64, weight: NSFontWeight, color: &NSColor) {
    draw_aligned(text, left, 0.0, size, weight, color);
}

/// `anchor` is the fraction of the text width that `at` refers to (0 = left, 0.5 = center).
fn draw_aligned(
    text: &str,
    at: NSPoint,
    anchor: f64,
    size: f64,
    weight: NSFontWeight,
    color: &NSColor,
) {
    let font = NSFont::monospacedDigitSystemFontOfSize_weight(size, weight);
    let keys = unsafe { [NSFontAttributeName, NSForegroundColorAttributeName] };
    let values: [&AnyObject; 2] = [font.as_ref(), color.as_ref()];
    let attributes = NSDictionary::from_slices(&keys, &values);
    let text = NSString::from_str(text);
    unsafe {
        let bounds = text.sizeWithAttributes(Some(&attributes));
        let origin = NSPoint::new(at.x - bounds.width * anchor, at.y - bounds.height / 2.0);
        text.drawAtPoint_withAttributes(origin, Some(&attributes));
    }
}

/// Static background. AppKit caches the result per display scale,
/// so `draw` runs only once per scale factor.
pub fn cached_image(size: NSSize, draw: impl Fn() + 'static) -> Retained<NSImage> {
    let block = RcBlock::new(move |_rect: NSRect| {
        draw();
        Bool::YES
    });
    NSImage::imageWithSize_flipped_drawingHandler(size, true, &block)
}

/// Fills a view whose y-axis points downward with an image.
pub fn draw_background(image: &NSImage, bounds: NSRect) {
    unsafe {
        image.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
            bounds,
            NSRect::ZERO,
            NSCompositingOperation::SourceOver,
            1.0,
            true,
            None,
        );
    }
}

pub fn semibold() -> NSFontWeight {
    unsafe { NSFontWeightSemibold }
}

pub fn medium() -> NSFontWeight {
    unsafe { NSFontWeightMedium }
}

pub fn rgb(hex: u32) -> Retained<NSColor> {
    let channel = |shift: u32| f64::from(hex >> shift & 0xFF) / 255.0;
    NSColor::colorWithSRGBRed_green_blue_alpha(channel(16), channel(8), channel(0), 1.0)
}
