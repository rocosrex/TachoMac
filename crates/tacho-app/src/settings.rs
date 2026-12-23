//! Settings stored in `NSUserDefaults`. Window position is also stored here.
//!
//! AppKit's automatic window position saving always restores borderless windows to the main screen,
//! so it is not used.

use objc2_foundation::{NSPoint, NSString, NSUserDefaults};

use crate::{
    geometry::{format_origin, parse_origin},
    language::Language,
    layout::WidgetLayout,
};

// A missing value reads as `false`, so keys are named to make `false` the default.
const WIDGET_HIDDEN: &str = "widgetHidden";
const ALWAYS_ON_TOP: &str = "alwaysOnTop";
const LAYOUT: &str = "widgetLayout";
const LANGUAGE: &str = "language";
const ORIGIN: &str = "widgetOrigin";

pub fn widget_visible() -> bool {
    !get(WIDGET_HIDDEN)
}

pub fn set_widget_visible(visible: bool) {
    set(WIDGET_HIDDEN, !visible);
}

pub fn always_on_top() -> bool {
    get(ALWAYS_ON_TOP)
}

pub fn set_always_on_top(on: bool) {
    set(ALWAYS_ON_TOP, on);
}

pub fn layout() -> WidgetLayout {
    let index = NSUserDefaults::standardUserDefaults().integerForKey(&NSString::from_str(LAYOUT));
    WidgetLayout::from_index(index)
}

pub fn set_layout(layout: WidgetLayout) {
    NSUserDefaults::standardUserDefaults()
        .setInteger_forKey(layout.index(), &NSString::from_str(LAYOUT));
}

pub fn language() -> Language {
    let index = NSUserDefaults::standardUserDefaults().integerForKey(&NSString::from_str(LANGUAGE));
    Language::from_index(index)
}

pub fn set_language(language: Language) {
    NSUserDefaults::standardUserDefaults()
        .setInteger_forKey(language.index(), &NSString::from_str(LANGUAGE));
}

pub fn widget_origin() -> Option<NSPoint> {
    let text = NSUserDefaults::standardUserDefaults().stringForKey(&NSString::from_str(ORIGIN))?;
    parse_origin(&text.to_string())
}

pub fn set_widget_origin(origin: NSPoint) {
    let text = NSString::from_str(&format_origin(origin));
    unsafe {
        NSUserDefaults::standardUserDefaults()
            .setObject_forKey(Some(&text), &NSString::from_str(ORIGIN));
    }
}

fn get(key: &str) -> bool {
    NSUserDefaults::standardUserDefaults().boolForKey(&NSString::from_str(key))
}

fn set(key: &str, value: bool) {
    NSUserDefaults::standardUserDefaults().setBool_forKey(value, &NSString::from_str(key));
}
