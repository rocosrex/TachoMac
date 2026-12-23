//! 메뉴바의 두 줄 표시와 메뉴.

use std::cell::Cell;

use objc2::{
    MainThreadMarker, MainThreadOnly,
    rc::Retained,
    runtime::{AnyObject, ProtocolObject, Sel},
    sel,
};
use objc2_app_kit::{
    NSColor, NSControlStateValueOff, NSControlStateValueOn, NSImage, NSMenu, NSMenuDelegate,
    NSMenuItem, NSStatusBar, NSStatusItem,
};
use objc2_foundation::{NSPoint, NSSize, NSString, ns_string};

use crate::{
    draw::{cached_image, draw_text, semibold},
    layout::WidgetLayout,
    readout::{MemoryReadout, Readout, memory_text, percent_text},
};

/// `100%`가 들어가는 고정 폭.
const CELL_WIDTH: f64 = 34.0;
const HEIGHT: f64 = 22.0;

pub struct StatusItem {
    item: Retained<NSStatusItem>,
    memory: Retained<NSMenuItem>,
    widget: Retained<NSMenuItem>,
    on_top: Retained<NSMenuItem>,
    login: Retained<NSMenuItem>,
    layouts: [Retained<NSMenuItem>; 3],
    shown: Cell<Option<Readout>>,
}

impl StatusItem {
    /// `target`은 메뉴 동작 선택자를 모두 구현해야 한다.
    pub fn new(
        mtm: MainThreadMarker,
        target: &AnyObject,
        delegate: &ProtocolObject<dyn NSMenuDelegate>,
    ) -> Self {
        let item = NSStatusBar::systemStatusBar()
            .statusItemWithLength(CELL_WIDTH * 2.0 + memory_width(None));
        let menu = NSMenu::new(mtm);
        menu.setDelegate(Some(delegate));

        let add = |title: &str, action: Option<Sel>, key: &NSString| {
            let entry = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(mtm),
                    &NSString::from_str(title),
                    action,
                    key,
                )
            };
            if action.is_some() {
                unsafe { entry.setTarget(Some(target)) };
            }
            menu.addItem(&entry);
            entry
        };
        let none = ns_string!("");

        // 동작이 없는 항목은 자동으로 선택 불가가 된다.
        let memory = add("메모리 --", None, none);
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        let widget = add("위젯 보이기", Some(sel!(toggleWidget:)), none);
        let layout_menu = NSMenu::new(mtm);
        let layouts = WidgetLayout::ALL.map(|layout| {
            let entry = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(mtm),
                    &NSString::from_str(layout.title()),
                    Some(sel!(selectLayout:)),
                    none,
                )
            };
            unsafe { entry.setTarget(Some(target)) };
            entry.setTag(layout.index());
            layout_menu.addItem(&entry);
            entry
        });
        add("위젯 모양", None, none).setSubmenu(Some(&layout_menu));
        let on_top = add("항상 위에 표시", Some(sel!(toggleOnTop:)), none);
        let login = add("로그인 시 자동 실행", Some(sel!(toggleLogin:)), none);
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        add("TachoMac 종료", Some(sel!(quit:)), ns_string!("q"));
        item.setMenu(Some(&menu));

        Self {
            item,
            memory,
            widget,
            on_top,
            login,
            layouts,
            shown: Cell::new(None),
        }
    }

    pub fn show(&self, mtm: MainThreadMarker, readout: Readout) {
        if self.shown.replace(Some(readout)) == Some(readout) {
            return;
        }
        if let Some(button) = self.item.button(mtm) {
            let image = status_image(readout);
            let width = image.size().width;
            if self.item.length() != width {
                self.item.setLength(width);
            }
            button.setImage(Some(&image));
        }
        let title = match readout.mem {
            Some(m) => format!("메모리 {} ({}%)", memory_text(readout.mem), m.percent),
            None => "메모리 --".to_owned(),
        };
        self.memory.setTitle(&NSString::from_str(&title));
    }

    pub fn set_checks(&self, widget: bool, on_top: bool, login: bool, layout: WidgetLayout) {
        let options = [
            (&self.widget, widget),
            (&self.on_top, on_top),
            (&self.login, login),
        ];
        let layouts = self
            .layouts
            .iter()
            .zip(WidgetLayout::ALL.map(|l| l == layout));
        for (item, on) in options.into_iter().chain(layouts) {
            item.setState(if on {
                NSControlStateValueOn
            } else {
                NSControlStateValueOff
            });
        }
    }
}

fn status_image(readout: Readout) -> Retained<NSImage> {
    let cells = [
        ("CPU", percent_text(readout.cpu), CELL_WIDTH),
        ("GPU", percent_text(readout.gpu), CELL_WIDTH),
        (
            "MEM",
            memory_text(readout.mem).replace(' ', ""),
            memory_width(readout.mem),
        ),
    ];
    let description = cells
        .iter()
        .map(|(name, value, _)| format!("{name} {value}"))
        .collect::<Vec<_>>()
        .join(", ");
    let size = NSSize::new(cells.iter().map(|cell| cell.2).sum(), HEIGHT);

    let image = cached_image(size, move || {
        let black = NSColor::blackColor();
        let mut left = 0.0;
        for (name, value, width) in &cells {
            let x = left + width / 2.0;
            draw_text(name, NSPoint::new(x, 5.5), 8.0, semibold(), &black);
            draw_text(value, NSPoint::new(x, 15.5), 11.0, semibold(), &black);
            left += width;
        }
    });
    // 템플릿 이미지는 메뉴바 밝기에 맞춰 시스템이 색을 입힌다.
    image.setTemplate(true);
    image.setAccessibilityDescription(Some(&NSString::from_str(&description)));
    image
}

/// 전체 용량에만 따라 달라지므로 사용량이 바뀌어도 폭이 흔들리지 않는다.
fn memory_width(memory: Option<MemoryReadout>) -> f64 {
    match memory {
        Some(m) if m.total_tenths >= 1000 => 80.0,
        _ => 66.0,
    }
}
