//! `NSUserDefaults`에 저장하는 설정. 창 위치는 `panel`의 자동 저장 이름이 맡는다.

use objc2_foundation::{NSString, NSUserDefaults};

use crate::layout::WidgetLayout;

// 저장된 값이 없으면 `false`이므로, 기본값이 꺼짐이 되도록 이름을 정했다.
const WIDGET_HIDDEN: &str = "widgetHidden";
const ALWAYS_ON_TOP: &str = "alwaysOnTop";
const LAYOUT: &str = "widgetLayout";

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

fn get(key: &str) -> bool {
    NSUserDefaults::standardUserDefaults().boolForKey(&NSString::from_str(key))
}

fn set(key: &str, value: bool) {
    NSUserDefaults::standardUserDefaults().setBool_forKey(value, &NSString::from_str(key));
}
