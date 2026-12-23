//! 플로팅 창. 고른 모양에 맞는 내용을 담는다.

use std::cell::RefCell;

use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained, runtime::ProtocolObject};
use objc2_app_kit::{
    NSBackingStoreType, NSBox, NSBoxType, NSColor, NSFloatingWindowLevel, NSPanel, NSScreen,
    NSView, NSWindowCollectionBehavior, NSWindowDelegate, NSWindowLevel, NSWindowOcclusionState,
    NSWindowStyleMask,
};
use objc2_core_graphics::{CGWindowLevelForKey, CGWindowLevelKey};
use objc2_foundation::{NSPoint, NSRect};

use crate::{
    draw::rgb,
    gauge::{GaugeView, LARGE, MEDIUM, Reading, SMALL},
    geometry::{corrected_origin, resized_frame, top_right_origin},
    history::History,
    history_view::HistoryView,
    language::Text,
    layout::WidgetLayout,
    readout::Readout,
};

enum Content {
    Gauges {
        cpu: Retained<GaugeView>,
        gpu: Retained<GaugeView>,
        mem: Retained<GaugeView>,
    },
    History(Retained<HistoryView>),
}

pub struct WidgetPanel {
    panel: Retained<NSPanel>,
    content: RefCell<Content>,
}

impl WidgetPanel {
    pub fn new(
        mtm: MainThreadMarker,
        delegate: &ProtocolObject<dyn NSWindowDelegate>,
        layout: WidgetLayout,
        text: &Text,
        saved_origin: Option<NSPoint>,
    ) -> Self {
        let frame = NSRect::new(NSPoint::ZERO, layout.size());
        let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
            NSPanel::alloc(mtm),
            frame,
            NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
            NSBackingStoreType::Buffered,
            false,
        );
        unsafe { panel.setReleasedWhenClosed(false) };
        // NSPanel은 기본적으로 앱이 비활성일 때 숨는다. 이 앱은 활성화되지 않으므로 꺼야 한다.
        panel.setHidesOnDeactivate(false);
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(false);
        panel.setMovableByWindowBackground(true);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        panel.setDelegate(Some(delegate));

        let (view, content) = build_content(mtm, layout, text);
        panel.setContentView(Some(&view));

        let this = Self {
            panel,
            content: RefCell::new(content),
        };
        this.restore_position(mtm, saved_origin);
        this
    }

    /// 저장된 위치의 모니터가 없으면 임시로 옮기고, 저장 값은 그대로 둔다.
    fn restore_position(&self, mtm: MainThreadMarker, saved: Option<NSPoint>) {
        if let Some(origin) = saved {
            self.panel.setFrameOrigin(origin);
            self.keep_on_screen(mtm);
        } else if let Some(screen) = screens(mtm).first() {
            self.panel
                .setFrameOrigin(top_right_origin(self.panel.frame(), *screen));
        }
    }

    pub fn origin(&self) -> NSPoint {
        self.panel.frame().origin
    }

    pub fn keep_on_screen(&self, mtm: MainThreadMarker) {
        if let Some(origin) = corrected_origin(self.panel.frame(), &screens(mtm)) {
            self.panel.setFrameOrigin(origin);
        }
    }

    pub fn set_visible(&self, visible: bool) {
        if visible {
            self.panel.orderFrontRegardless();
        } else {
            self.panel.orderOut(None);
        }
    }

    pub fn set_always_on_top(&self, on: bool) {
        self.panel.setLevel(if on {
            NSFloatingWindowLevel
        } else {
            desktop_level()
        });
    }

    /// 창의 일부라도 화면에 보이는지.
    pub fn is_exposed(&self) -> bool {
        self.panel
            .occlusionState()
            .contains(NSWindowOcclusionState::Visible)
    }

    pub fn set_layout(&self, mtm: MainThreadMarker, layout: WidgetLayout, text: &Text) {
        let (view, content) = build_content(mtm, layout, text);
        let frame = resized_frame(self.panel.frame(), layout.size(), &screens(mtm));
        self.panel.setContentView(Some(&view));
        self.panel.setFrame_display(frame, true);
        self.content.replace(content);
    }

    pub fn show(&self, readout: Readout, history: &History) {
        match &*self.content.borrow() {
            Content::Gauges { cpu, gpu, mem } => {
                cpu.set_reading(Reading::percent(readout.cpu));
                gpu.set_reading(Reading::percent(readout.gpu));
                mem.set_reading(Reading::memory(readout.mem));
            }
            Content::History(view) => view.set_data(readout, history.clone()),
        }
    }
}

/// 좌표는 AppKit 기준(y축 위쪽)이다.
fn build_content(
    mtm: MainThreadMarker,
    layout: WidgetLayout,
    text: &Text,
) -> (Retained<NSView>, Content) {
    let frame = NSRect::new(NSPoint::ZERO, layout.size());
    let [cpu, gpu, mem] = match layout {
        WidgetLayout::Cluster => [
            GaugeView::new(mtm, NSPoint::new(13.0, 9.0), "CPU", LARGE),
            GaugeView::new(mtm, NSPoint::new(237.0, 120.0), "GPU", SMALL),
            GaugeView::new(mtm, NSPoint::new(237.0, 6.0), "MEM", SMALL),
        ],
        WidgetLayout::Triple => [("CPU", 12.0), ("GPU", 147.0), ("MEM", 282.0)]
            .map(|(name, x)| GaugeView::new(mtm, NSPoint::new(x, 11.0), name, MEDIUM)),
        WidgetLayout::History => {
            let view = HistoryView::new(mtm, frame.size, text.memory);
            return (Retained::into_super(view.clone()), Content::History(view));
        }
    };

    let view = NSView::initWithFrame(NSView::alloc(mtm), frame);
    if layout == WidgetLayout::Triple {
        let plate = NSBox::initWithFrame(NSBox::alloc(mtm), frame);
        plate.setBoxType(NSBoxType::Custom);
        plate.setFillColor(&rgb(0x20272B));
        plate.setBorderColor(&rgb(0x48535A));
        plate.setBorderWidth(1.0);
        plate.setCornerRadius(24.0);
        view.addSubview(&plate);
    }
    for gauge in [&cpu, &gpu, &mem] {
        view.addSubview(gauge);
    }
    (view, Content::Gauges { cpu, gpu, mem })
}

/// 바탕화면 아이콘 바로 위, 일반 창 아래.
fn desktop_level() -> NSWindowLevel {
    CGWindowLevelForKey(CGWindowLevelKey::DesktopIconWindowLevelKey) as NSWindowLevel + 1
}

/// 메뉴바와 Dock을 뺀 영역. 첫 항목이 주 화면이다.
fn screens(mtm: MainThreadMarker) -> Vec<NSRect> {
    NSScreen::screens(mtm)
        .iter()
        .map(|screen| screen.visibleFrame())
        .collect()
}
