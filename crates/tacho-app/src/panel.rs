//! 계기 3개를 담은 플로팅 창.

use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained, runtime::ProtocolObject};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSFloatingWindowLevel, NSPanel, NSScreen, NSView,
    NSWindowCollectionBehavior, NSWindowDelegate, NSWindowLevel, NSWindowOcclusionState,
    NSWindowStyleMask,
};
use objc2_core_graphics::{CGWindowLevelForKey, CGWindowLevelKey};
use objc2_foundation::{NSPoint, NSRect, NSSize, ns_string};

use crate::{
    gauge::{GaugeView, LARGE, SMALL},
    geometry::{corrected_origin, top_right_origin},
    readout::Readout,
};

const SIZE: NSSize = NSSize::new(360.0, 236.0);

pub struct WidgetPanel {
    panel: Retained<NSPanel>,
    cpu: Retained<GaugeView>,
    gpu: Retained<GaugeView>,
    mem: Retained<GaugeView>,
}

impl WidgetPanel {
    pub fn new(mtm: MainThreadMarker, delegate: &ProtocolObject<dyn NSWindowDelegate>) -> Self {
        let frame = NSRect::new(NSPoint::ZERO, SIZE);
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

        // AppKit 좌표계(y축 위쪽)이므로 GPU가 위, MEM이 아래다.
        let cpu = GaugeView::new(mtm, NSPoint::new(13.0, 9.0), "CPU", LARGE);
        let gpu = GaugeView::new(mtm, NSPoint::new(237.0, 120.0), "GPU", SMALL);
        let mem = GaugeView::new(mtm, NSPoint::new(237.0, 6.0), "MEM", SMALL);
        let content = NSView::initWithFrame(NSView::alloc(mtm), frame);
        for gauge in [&cpu, &gpu, &mem] {
            content.addSubview(gauge);
        }
        panel.setContentView(Some(&content));

        let this = Self {
            panel,
            cpu,
            gpu,
            mem,
        };
        this.restore_position(mtm);
        this
    }

    fn restore_position(&self, mtm: MainThreadMarker) {
        let name = ns_string!("widget");
        if !self.panel.setFrameUsingName(name)
            && let Some(screen) = screens(mtm).first()
        {
            self.panel
                .setFrameOrigin(top_right_origin(self.panel.frame(), *screen));
        }
        // 이후 이동은 AppKit이 자동으로 저장한다.
        self.panel.setFrameAutosaveName(name);
        self.keep_on_screen(mtm);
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

    pub fn show(&self, readout: Readout) {
        self.cpu.set_value(readout.cpu);
        self.gpu.set_value(readout.gpu);
        self.mem.set_value(readout.mem);
    }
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
