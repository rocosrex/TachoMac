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
    let mtm = MainThreadMarker::new().expect("main runs on the main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    // NSApplication holds a weak reference to the delegate, so keep it alive until run() returns.
    let delegate = app::AppDelegate::new(mtm);
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    app.run();
}
