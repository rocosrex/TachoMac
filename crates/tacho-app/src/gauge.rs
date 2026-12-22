//! 원형 계기 하나를 그리는 뷰.

use std::cell::Cell;

use block2::RcBlock;
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, Bool},
};
use objc2_app_kit::{
    NSBezierPath, NSColor, NSCompositingOperation, NSFont, NSFontAttributeName, NSFontWeight,
    NSFontWeightMedium, NSFontWeightSemibold, NSForegroundColorAttributeName, NSImage,
    NSLineCapStyle, NSStringDrawing, NSView,
};
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};

use crate::{geometry::point_on_dial, readout::percent_text};

const RED_FROM: u32 = 85;

/// 큰 계기와 보조 계기의 치수 차이. 비율은 반지름 기준이다.
#[derive(Clone, Copy)]
pub struct Style {
    radius: f64,
    minor_step: usize,
    major_every: u32,
    label_every: u32,
    major_length: f64,
    red_width: f64,
    scale_inset: f64,
    scale_font: f64,
    needle_inset: f64,
    needle_width: f64,
    hub_radius: f64,
    value_font: f64,
    value_y: f64,
    name_font: f64,
    name_y: f64,
}

pub const LARGE: Style = Style {
    radius: 108.0,
    minor_step: 5,
    major_every: 10,
    label_every: 20,
    major_length: 11.0,
    red_width: 5.0,
    scale_inset: 29.0,
    scale_font: 12.0,
    needle_inset: 22.0,
    needle_width: 3.0,
    hub_radius: 7.0,
    value_font: 25.0,
    value_y: 0.44,
    name_font: 12.0,
    name_y: 0.68,
};

pub const SMALL: Style = Style {
    radius: 54.0,
    minor_step: 10,
    major_every: 50,
    label_every: 100,
    major_length: 6.0,
    red_width: 3.0,
    scale_inset: 18.0,
    scale_font: 8.0,
    needle_inset: 16.0,
    needle_width: 2.2,
    hub_radius: 4.5,
    value_font: 13.0,
    value_y: 0.32,
    name_font: 10.0,
    name_y: 0.77,
};

impl Style {
    /// 테두리 선이 잘리지 않도록 1pt 여유를 둔 정사각형 한 변.
    pub fn side(&self) -> f64 {
        self.radius * 2.0 + 2.0
    }

    fn center(&self) -> NSPoint {
        NSPoint::new(self.side() / 2.0, self.side() / 2.0)
    }
}

pub struct Ivars {
    style: Style,
    face: Retained<NSImage>,
    value: Cell<Option<u8>>,
}

define_class!(
    // SAFETY: NSView는 하위 클래스에 추가 요구사항이 없고, Drop을 구현하지 않는다.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    pub struct GaugeView;

    impl GaugeView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            let ivars = self.ivars();
            unsafe {
                ivars.face.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
                    self.bounds(),
                    NSRect::ZERO,
                    NSCompositingOperation::SourceOver,
                    1.0,
                    true,
                    None,
                );
            }
            draw_reading(&ivars.style, ivars.value.get());
        }
    }
);

impl GaugeView {
    pub fn new(
        mtm: MainThreadMarker,
        origin: NSPoint,
        name: &'static str,
        style: Style,
    ) -> Retained<Self> {
        let size = NSSize::new(style.side(), style.side());
        let this = Self::alloc(mtm).set_ivars(Ivars {
            style,
            face: face_image(name, style, size),
            value: Cell::new(None),
        });
        unsafe { msg_send![super(this), initWithFrame: NSRect::new(origin, size)] }
    }

    /// 표시 값이 바뀐 경우에만 다시 그린다.
    pub fn set_value(&self, value: Option<u8>) {
        if self.ivars().value.replace(value) != value {
            self.setNeedsDisplay(true);
        }
    }
}

/// 눈금판 이미지. AppKit이 화면 배율별 결과를 캐시하므로 블록은 배율마다 한 번만 실행된다.
fn face_image(name: &'static str, style: Style, size: NSSize) -> Retained<NSImage> {
    let draw = RcBlock::new(move |_rect: NSRect| {
        draw_face(name, &style);
        Bool::YES
    });
    NSImage::imageWithSize_flipped_drawingHandler(size, true, &draw)
}

fn draw_face(name: &str, style: &Style) {
    let center = style.center();
    let ink = rgb(0xF2EFE6);
    let dim = rgb(0x929B9F);
    let red = rgb(0xE5382E);

    let plate = circle(center, style.radius);
    rgb(0x14181B).setFill();
    plate.fill();
    rgb(0x48535A).setStroke();
    plate.setLineWidth(1.5);
    plate.stroke();

    let edge = style.radius - 6.0;
    let zone = NSBezierPath::bezierPath();
    zone.moveToPoint(point_on_dial(center, edge, f64::from(RED_FROM)));
    for percent in RED_FROM + 1..=100 {
        zone.lineToPoint(point_on_dial(center, edge, f64::from(percent)));
    }
    zone.setLineWidth(style.red_width);
    red.setStroke();
    zone.stroke();

    for percent in (0..=100u32).step_by(style.minor_step) {
        let at = f64::from(percent);
        let major = percent % style.major_every == 0;
        let (length, width) = if major {
            (style.major_length, 2.0)
        } else {
            (4.0, 1.0)
        };
        let color = if percent >= RED_FROM { &red } else { &ink };
        line(
            point_on_dial(center, edge, at),
            point_on_dial(center, edge - length, at),
            width,
            color,
        );
        if percent % style.label_every == 0 {
            let position = point_on_dial(center, style.radius - style.scale_inset, at);
            draw_text(
                &percent.to_string(),
                position,
                style.scale_font,
                medium(),
                &dim,
            );
        }
    }

    let name_at = NSPoint::new(center.x, center.y + style.radius * style.name_y);
    draw_text(name, name_at, style.name_font, semibold(), &dim);
}

fn draw_reading(style: &Style, value: Option<u8>) {
    let center = style.center();
    let orange = rgb(0xFF6A2B);

    if let Some(percent) = value.map(f64::from) {
        line(
            point_on_dial(center, -style.radius * 0.13, percent),
            point_on_dial(center, style.radius - style.needle_inset, percent),
            style.needle_width,
            &orange,
        );
    }
    let hub = circle(center, style.hub_radius);
    rgb(0x39434A).setFill();
    hub.fill();
    orange.setStroke();
    hub.setLineWidth(1.5);
    hub.stroke();

    let value_at = NSPoint::new(center.x, center.y + style.radius * style.value_y);
    draw_text(
        &percent_text(value),
        value_at,
        style.value_font,
        semibold(),
        &rgb(0xF2EFE6),
    );
}

fn circle(center: NSPoint, radius: f64) -> Retained<NSBezierPath> {
    NSBezierPath::bezierPathWithOvalInRect(NSRect::new(
        NSPoint::new(center.x - radius, center.y - radius),
        NSSize::new(radius * 2.0, radius * 2.0),
    ))
}

fn line(from: NSPoint, to: NSPoint, width: f64, color: &NSColor) {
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
    let font = NSFont::monospacedDigitSystemFontOfSize_weight(size, weight);
    let keys = unsafe { [NSFontAttributeName, NSForegroundColorAttributeName] };
    let values: [&AnyObject; 2] = [font.as_ref(), color.as_ref()];
    let attributes = NSDictionary::from_slices(&keys, &values);
    let text = NSString::from_str(text);
    unsafe {
        let bounds = text.sizeWithAttributes(Some(&attributes));
        let origin = NSPoint::new(
            center.x - bounds.width / 2.0,
            center.y - bounds.height / 2.0,
        );
        text.drawAtPoint_withAttributes(origin, Some(&attributes));
    }
}

pub fn semibold() -> NSFontWeight {
    unsafe { NSFontWeightSemibold }
}

fn medium() -> NSFontWeight {
    unsafe { NSFontWeightMedium }
}

fn rgb(hex: u32) -> Retained<NSColor> {
    let channel = |shift: u32| f64::from(hex >> shift & 0xFF) / 255.0;
    NSColor::colorWithSRGBRed_green_blue_alpha(channel(16), channel(8), channel(0), 1.0)
}
