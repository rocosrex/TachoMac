//! Two-line menu bar display and menu.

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
    language::{Language, Text},
    layout::WidgetLayout,
    readout::{MemoryReadout, Readout, memory_text, percent_text},
};

/// Fixed width that fits `100%`.
const CELL_WIDTH: f64 = 34.0;
const HEIGHT: f64 = 22.0;

/// Current settings shown with checkmarks in the menu.
pub struct Checks {
    pub widget: bool,
    pub on_top: bool,
    pub login: bool,
    pub layout: WidgetLayout,
    pub language: Language,
}

pub struct StatusItem {
    item: Retained<NSStatusItem>,
    memory: Retained<NSMenuItem>,
    widget: Retained<NSMenuItem>,
    layout: Retained<NSMenuItem>,
    layouts: [Retained<NSMenuItem>; 3],
    on_top: Retained<NSMenuItem>,
    login: Retained<NSMenuItem>,
    language: Retained<NSMenuItem>,
    languages: [Retained<NSMenuItem>; 3],
    quit: Retained<NSMenuItem>,
    text: Cell<&'static Text>,
    shown: Cell<Option<Readout>>,
}

impl StatusItem {
    /// `target` must implement all menu action selectors.
    pub fn new(
        mtm: MainThreadMarker,
        target: &AnyObject,
        delegate: &ProtocolObject<dyn NSMenuDelegate>,
        text: &'static Text,
    ) -> Self {
        let item = NSStatusBar::systemStatusBar()
            .statusItemWithLength(CELL_WIDTH * 2.0 + memory_width(None));
        let menu = NSMenu::new(mtm);
        menu.setDelegate(Some(delegate));

        // Text is populated by `set_text`. Items with no action are automatically disabled.
        let add = |menu: &NSMenu, action: Option<Sel>| {
            let empty = ns_string!("");
            let entry = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(mtm),
                    empty,
                    action,
                    empty,
                )
            };
            if action.is_some() {
                unsafe { entry.setTarget(Some(target)) };
            }
            menu.addItem(&entry);
            entry
        };
        let add_choices = |action: Sel| {
            let submenu = NSMenu::new(mtm);
            let choices = [0, 1, 2].map(|tag| {
                let entry = add(&submenu, Some(action));
                entry.setTag(tag);
                entry
            });
            let parent = add(&menu, None);
            parent.setSubmenu(Some(&submenu));
            (parent, choices)
        };

        let memory = add(&menu, None);
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        let widget = add(&menu, Some(sel!(toggleWidget:)));
        let (layout, layouts) = add_choices(sel!(selectLayout:));
        let on_top = add(&menu, Some(sel!(toggleOnTop:)));
        let login = add(&menu, Some(sel!(toggleLogin:)));
        let (language, languages) = add_choices(sel!(selectLanguage:));
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        let quit = add(&menu, Some(sel!(quit:)));
        quit.setKeyEquivalent(ns_string!("q"));
        item.setMenu(Some(&menu));

        let this = Self {
            item,
            memory,
            widget,
            layout,
            layouts,
            on_top,
            login,
            language,
            languages,
            quit,
            text: Cell::new(text),
            shown: Cell::new(None),
        };
        this.set_text(text);
        this
    }

    pub fn set_text(&self, text: &'static Text) {
        self.text.set(text);
        let single = [
            (&self.widget, text.show_widget),
            (&self.layout, text.widget_layout),
            (&self.on_top, text.always_on_top),
            (&self.login, text.launch_at_login),
            (&self.language, text.language),
            (&self.quit, text.quit),
        ];
        let layouts = self.layouts.iter().zip(text.layouts);
        let languages = self.languages.iter().zip(text.languages);
        for (item, title) in single.into_iter().chain(layouts).chain(languages) {
            item.setTitle(&NSString::from_str(title));
        }
        self.update_memory_title(self.shown.get().unwrap_or_default());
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
        self.update_memory_title(readout);
    }

    fn update_memory_title(&self, readout: Readout) {
        let name = self.text.get().memory;
        let title = match readout.mem {
            Some(m) => format!("{name} {} ({}%)", memory_text(readout.mem), m.percent),
            None => format!("{name} --"),
        };
        self.memory.setTitle(&NSString::from_str(&title));
    }

    pub fn set_checks(&self, checks: Checks) {
        let options = [
            (&self.widget, checks.widget),
            (&self.on_top, checks.on_top),
            (&self.login, checks.login),
        ];
        let layouts = self
            .layouts
            .iter()
            .zip(WidgetLayout::ALL.map(|l| l == checks.layout));
        let languages = self
            .languages
            .iter()
            .zip(Language::ALL.map(|l| l == checks.language));
        for (item, on) in options.into_iter().chain(layouts).chain(languages) {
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
    // Template images are colorized by the system to match the menu bar brightness.
    image.setTemplate(true);
    image.setAccessibilityDescription(Some(&NSString::from_str(&description)));
    image
}

/// Depends only on total capacity, so the width does not shift when usage changes.
fn memory_width(memory: Option<MemoryReadout>) -> f64 {
    match memory {
        Some(m) if m.total_tenths >= 1000 => 80.0,
        _ => 66.0,
    }
}
