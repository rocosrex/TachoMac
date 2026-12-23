//! View that draws a single circular gauge.

use std::cell::RefCell;

use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained};
use objc2_app_kit::{NSBezierPath, NSImage, NSView};
use objc2_foundation::{NSPoint, NSRect, NSSize};

use crate::{
    draw::{cached_image, draw_background, draw_text, line, medium, rgb, semibold},
    geometry::point_on_dial,
    readout::{MemoryReadout, percent_text},
};

const RED_FROM: u32 = 85;

/// Dimensions that differ between the large and small gauges. Ratios are relative to the radius.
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

/// Triple gauges.
pub const MEDIUM: Style = Style {
    radius: 62.0,
    scale_font: 9.0,
    value_font: 15.0,
    name_font: 11.0,
    ..SMALL
};

/// Content to display in a single gauge.
#[derive(PartialEq)]
pub struct Reading {
    /// Needle position. If `None`, the needle is hidden.
    needle: Option<u8>,
    value: String,
    /// Small label drawn below the value.
    detail: Option<String>,
}

impl Reading {
    pub fn percent(value: Option<u8>) -> Self {
        Self {
            needle: value,
            value: percent_text(value),
            detail: None,
        }
    }

    pub fn memory(memory: Option<MemoryReadout>) -> Self {
        memory.map_or_else(
            || Self::percent(None),
            |m| Self {
                needle: Some(m.percent),
                value: m.used_text(),
                detail: Some(format!("/ {}", m.total_text())),
            },
        )
    }
}

impl Style {
    /// Side length of the square with 1 pt padding so the border stroke is not clipped.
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
    reading: RefCell<Reading>,
}

define_class!(
    // SAFETY: NSView has no subclassing requirements, and this type does not implement Drop.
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
            draw_background(&ivars.face, self.bounds());
            draw_reading(&ivars.style, &ivars.reading.borrow());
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
            face: cached_image(size, move || draw_face(name, &style)),
            reading: RefCell::new(Reading::percent(None)),
        });
        unsafe { msg_send![super(this), initWithFrame: NSRect::new(origin, size)] }
    }

    /// Redraws only when the displayed value has changed.
    pub fn set_reading(&self, reading: Reading) {
        if *self.ivars().reading.borrow() != reading {
            self.ivars().reading.replace(reading);
            self.setNeedsDisplay(true);
        }
    }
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

fn draw_reading(style: &Style, reading: &Reading) {
    let center = style.center();
    let orange = rgb(0xFF6A2B);

    if let Some(percent) = reading.needle.map(f64::from) {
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
        &reading.value,
        value_at,
        style.value_font,
        semibold(),
        &rgb(0xF2EFE6),
    );
    if let Some(detail) = &reading.detail {
        let detail_at = NSPoint::new(center.x, center.y + style.radius * 0.55);
        draw_text(
            detail,
            detail_at,
            style.scale_font,
            medium(),
            &rgb(0xF2EFE6),
        );
    }
}

fn circle(center: NSPoint, radius: f64) -> Retained<NSBezierPath> {
    NSBezierPath::bezierPathWithOvalInRect(NSRect::new(
        NSPoint::new(center.x - radius, center.y - radius),
        NSSize::new(radius * 2.0, radius * 2.0),
    ))
}
