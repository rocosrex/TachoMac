//! View that shows the current value and 60-second history graph in three rows.

use std::cell::RefCell;

use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained};
use objc2_app_kit::{NSBezierPath, NSImage, NSLineJoinStyle, NSView};
use objc2_foundation::{NSPoint, NSRect, NSSize};

use crate::{
    draw::{cached_image, draw_background, draw_text_left, line, medium, rgb, semibold},
    history::History,
    readout::{Readout, memory_text, percent_text},
};

const COLORS: [u32; 3] = [0xF08A4B, 0x6FC3B2, 0xD9C36A];
const ROW_TOP: f64 = 22.0;
const ROW_STEP: f64 = 80.0;
const GRAPH_LEFT: f64 = 142.0;
const GRAPH_WIDTH: f64 = 140.0;
const GRAPH_HEIGHT: f64 = 54.0;

pub struct Ivars {
    background: Retained<NSImage>,
    data: RefCell<(Readout, History)>,
}

define_class!(
    // SAFETY: NSView has no subclassing requirements, and this type does not implement Drop.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    pub struct HistoryView;

    impl HistoryView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            draw_background(&self.ivars().background, self.bounds());
            let (readout, history) = &*self.ivars().data.borrow();
            draw_data(*readout, history);
        }
    }
);

impl HistoryView {
    pub fn new(mtm: MainThreadMarker, size: NSSize, memory_name: &'static str) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars {
            background: cached_image(size, move || draw_plate(size, memory_name)),
            data: RefCell::default(),
        });
        unsafe { msg_send![super(this), initWithFrame: NSRect::new(NSPoint::ZERO, size)] }
    }

    /// Always redraws because the graph shifts left on every tick
    /// even when the values are unchanged.
    pub fn set_data(&self, readout: Readout, history: History) {
        self.ivars().data.replace((readout, history));
        self.setNeedsDisplay(true);
    }
}

fn row_top(row: usize) -> f64 {
    ROW_TOP + ROW_STEP * row as f64
}

fn draw_plate(size: NSSize, memory_name: &str) {
    let rect = NSRect::new(
        NSPoint::new(1.0, 1.0),
        NSSize::new(size.width - 2.0, size.height - 2.0),
    );
    let plate = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect, 20.0, 20.0);
    rgb(0x14181B).setFill();
    plate.fill();
    rgb(0x48535A).setStroke();
    plate.stroke();

    let dim = rgb(0x929B9F);
    for (row, name) in ["CPU", "GPU", memory_name].iter().enumerate() {
        let top = row_top(row);
        let bottom = top + GRAPH_HEIGHT;
        let right = GRAPH_LEFT + GRAPH_WIDTH;
        draw_text_left(name, NSPoint::new(18.0, top + 9.0), 12.0, semibold(), &dim);

        // 100% dashed line
        let mut x = GRAPH_LEFT;
        while x < right {
            let end = (x + 2.0).min(right);
            line(
                NSPoint::new(x, top),
                NSPoint::new(end, top),
                1.0,
                &rgb(0x7D878C),
            );
            x += 5.0;
        }
        line(
            NSPoint::new(GRAPH_LEFT, bottom),
            NSPoint::new(right, bottom),
            1.0,
            &rgb(0x48535A),
        );
        for (label, y) in [("100%", top), ("0", bottom)] {
            draw_text_left(label, NSPoint::new(right + 6.0, y), 10.0, medium(), &dim);
        }
    }
}

fn draw_data(readout: Readout, history: &History) {
    let ink = rgb(0xF2EFE6);
    let values = [
        (percent_text(readout.cpu), 25.0),
        (percent_text(readout.gpu), 25.0),
        (memory_text(readout.mem), 15.0),
    ];
    for (row, (value, font)) in values.iter().enumerate() {
        let top = row_top(row);
        draw_text_left(
            value,
            NSPoint::new(18.0, top + 36.0),
            *font,
            semibold(),
            &ink,
        );

        rgb(COLORS[row]).setStroke();
        for segment in history.segments(row) {
            let path = NSBezierPath::bezierPath();
            for (index, (x, percent)) in segment.iter().enumerate() {
                let point = NSPoint::new(
                    GRAPH_LEFT + GRAPH_WIDTH * x,
                    top + GRAPH_HEIGHT * (1.0 - f64::from(*percent) / 100.0),
                );
                if index == 0 {
                    path.moveToPoint(point);
                } else {
                    path.lineToPoint(point);
                }
            }
            path.setLineWidth(2.0);
            path.setLineJoinStyle(NSLineJoinStyle::Round);
            path.stroke();
        }
    }
}
