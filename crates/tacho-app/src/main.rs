mod app;
mod cadence;
mod draw;
mod gauge;
mod geometry;
mod history;
mod history_view;
mod language;
mod layout;
mod login_item;
mod panel;
mod power;
mod readout;
mod settings;
mod status_item;

use objc2::{MainThreadMarker, runtime::ProtocolObject};
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

fn main() {
    let mtm = MainThreadMarker::new().expect("main은 메인 스레드에서 실행된다");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    // NSApplication은 델리게이트를 약하게 참조하므로 run이 끝날 때까지 보관한다.
    let delegate = app::AppDelegate::new(mtm);
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    app.run();
}
