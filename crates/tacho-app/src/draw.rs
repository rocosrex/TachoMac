//! 여러 뷰가 함께 쓰는 그리기 도구.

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

/// `center`를 중심으로 한 줄을 그린다.
pub fn draw_text(text: &str, center: NSPoint, size: f64, weight: NSFontWeight, color: &NSColor) {
    draw_aligned(text, center, 0.5, size, weight, color);
}

/// 왼쪽 끝이 `left`이고 세로로는 가운데가 되도록 한 줄을 그린다.
pub fn draw_text_left(text: &str, left: NSPoint, size: f64, weight: NSFontWeight, color: &NSColor) {
    draw_aligned(text, left, 0.0, size, weight, color);
}

/// `anchor`는 `at`이 글자 폭의 어느 지점인지 나타낸다(0 왼쪽, 0.5 가운데).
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

/// 바뀌지 않는 배경. AppKit이 화면 배율별 결과를 캐시하므로 `draw`는 배율마다 한 번만 실행된다.
pub fn cached_image(size: NSSize, draw: impl Fn() + 'static) -> Retained<NSImage> {
    let block = RcBlock::new(move |_rect: NSRect| {
        draw();
        Bool::YES
    });
    NSImage::imageWithSize_flipped_drawingHandler(size, true, &block)
}

/// y축이 아래로 향하는 뷰에 이미지를 채워 그린다.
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
