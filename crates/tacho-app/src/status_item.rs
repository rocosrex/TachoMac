//! 메뉴바의 두 줄 표시와 메뉴.

use std::cell::{Cell, RefCell};

use block2::RcBlock;
use objc2::{
    MainThreadMarker, MainThreadOnly,
    rc::Retained,
    runtime::{AnyObject, Bool, ProtocolObject, Sel},
    sel,
};
use objc2_app_kit::{
    NSColor, NSControlStateValueOff, NSControlStateValueOn, NSImage, NSMenu, NSMenuDelegate,
    NSMenuItem, NSStatusBar, NSStatusItem,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, ns_string};

use crate::{
    gauge::{draw_text, semibold},
    readout::{Readout, percent_text},
};

/// `100%`가 들어가는 고정 폭.
const CELL_WIDTH: f64 = 32.0;
const HEIGHT: f64 = 22.0;

pub struct StatusItem {
    item: Retained<NSStatusItem>,
    memory: Retained<NSMenuItem>,
    widget: Retained<NSMenuItem>,
    on_top: Retained<NSMenuItem>,
    login: Retained<NSMenuItem>,
    shown: Cell<Option<Readout>>,
    memory_text: RefCell<String>,
}

impl StatusItem {
    /// `target`은 메뉴 동작 선택자를 모두 구현해야 한다.
    pub fn new(
        mtm: MainThreadMarker,
        target: &AnyObject,
        delegate: &ProtocolObject<dyn NSMenuDelegate>,
    ) -> Self {
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(CELL_WIDTH * 3.0);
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
            shown: Cell::new(None),
            memory_text: RefCell::default(),
        }
    }

    pub fn show(&self, mtm: MainThreadMarker, readout: Readout, memory_text: String) {
        if self.shown.replace(Some(readout)) != Some(readout)
            && let Some(button) = self.item.button(mtm)
        {
            button.setImage(Some(&status_image(readout)));
        }
        if *self.memory_text.borrow() != memory_text {
            self.memory.setTitle(&NSString::from_str(&memory_text));
            self.memory_text.replace(memory_text);
        }
    }

    pub fn set_checks(&self, widget: bool, on_top: bool, login: bool) {
        for (item, on) in [
            (&self.widget, widget),
            (&self.on_top, on_top),
            (&self.login, login),
        ] {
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
        ("CPU", readout.cpu),
        ("GPU", readout.gpu),
        ("MEM", readout.mem),
    ]
    .map(|(name, value)| (name, percent_text(value)));
    let description = cells
        .iter()
        .map(|(name, value)| format!("{name} {value}"))
        .collect::<Vec<_>>()
        .join(", ");

    let draw = RcBlock::new(move |_rect: NSRect| {
        let black = NSColor::blackColor();
        for (index, (name, value)) in cells.iter().enumerate() {
            let x = CELL_WIDTH * (index as f64 + 0.5);
            draw_text(name, NSPoint::new(x, 5.5), 8.0, semibold(), &black);
            draw_text(value, NSPoint::new(x, 15.5), 11.0, semibold(), &black);
        }
        Bool::YES
    });
    let size = NSSize::new(CELL_WIDTH * 3.0, HEIGHT);
    let image = NSImage::imageWithSize_flipped_drawingHandler(size, true, &draw);
    // 템플릿 이미지는 메뉴바 밝기에 맞춰 시스템이 색을 입힌다.
    image.setTemplate(true);
    image.setAccessibilityDescription(Some(&NSString::from_str(&description)));
    image
}
