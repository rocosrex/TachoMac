//! 앱 델리게이트. 타이머로 측정해 위젯과 메뉴바에 전달한다.

use std::cell::{Cell, OnceCell, RefCell};

use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject},
    sel,
};
use objc2_app_kit::{
    NSAlert, NSApplication, NSApplicationDelegate, NSMenu, NSMenuDelegate, NSMenuItem,
    NSWindowDelegate, NSWorkspace, NSWorkspaceDidWakeNotification,
    NSWorkspaceScreensDidSleepNotification, NSWorkspaceScreensDidWakeNotification,
    NSWorkspaceWillSleepNotification,
};
use objc2_foundation::{
    NSNotification, NSRunLoop, NSRunLoopCommonModes, NSString, NSTimer, ns_string,
};
use tacho_metrics::Sampler;

use crate::{
    cadence::MenuBarCadence,
    history::History,
    language::Language,
    layout::WidgetLayout,
    login_item,
    panel::WidgetPanel,
    power::{PowerEvent, PowerState},
    readout::{FailureLog, Readout},
    settings,
    status_item::{Checks, StatusItem},
};

unsafe extern "C-unwind" {
    /// Foundation의 통합 로그 함수. 바인딩이 제공되지 않아 직접 선언한다.
    fn NSLog(format: &NSString, ...);
}

const INTERVAL_SECONDS: f64 = 2.0;
const TOLERANCE_SECONDS: f64 = 0.5;

struct Ui {
    panel: WidgetPanel,
    status: StatusItem,
}

pub struct Ivars {
    ui: OnceCell<Ui>,
    sampler: RefCell<Sampler>,
    timer: RefCell<Option<Retained<NSTimer>>>,
    power: RefCell<PowerState>,
    failures: RefCell<FailureLog>,
    latest: Cell<Readout>,
    history: RefCell<History>,
    menu_bar: RefCell<MenuBarCadence>,
    cpu_warming: Cell<bool>,
}

define_class!(
    // SAFETY: NSObject는 하위 클래스에 추가 요구사항이 없고, Drop을 구현하지 않는다.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    pub struct AppDelegate;

    unsafe impl NSObjectProtocol for AppDelegate {}

    unsafe impl NSApplicationDelegate for AppDelegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish_launching(&self, _: &NSNotification) {
            self.launch();
        }

        #[unsafe(method(applicationDidChangeScreenParameters:))]
        fn screens_changed(&self, _: &NSNotification) {
            if let Some(ui) = self.ivars().ui.get() {
                ui.panel.keep_on_screen(self.mtm());
            }
        }
    }

    unsafe impl NSWindowDelegate for AppDelegate {
        #[unsafe(method(windowDidMove:))]
        fn window_moved(&self, _: &NSNotification) {
            // 실행 중 복원하는 동안에는 `ui`가 아직 없어 저장하지 않는다.
            if let Some(ui) = self.ivars().ui.get() {
                settings::set_widget_origin(ui.panel.origin());
            }
        }

        #[unsafe(method(windowDidChangeOcclusionState:))]
        fn occlusion_changed(&self, _: &NSNotification) {
            self.refresh_panel();
        }
    }

    unsafe impl NSMenuDelegate for AppDelegate {
        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, _: &NSMenu) {
            // 자동 실행은 시스템 설정에서도 바뀔 수 있어 열 때마다 확인한다.
            self.refresh_checks();
            self.refresh_menu_bar();
        }
    }

    impl AppDelegate {
        #[unsafe(method(tick:))]
        fn tick(&self, _: &NSTimer) {
            self.update();
        }

        #[unsafe(method(willSleep:))]
        fn will_sleep(&self, _: &NSNotification) {
            self.power_changed(PowerEvent::WillSleep);
        }

        #[unsafe(method(didWake:))]
        fn did_wake(&self, _: &NSNotification) {
            self.power_changed(PowerEvent::DidWake);
        }

        #[unsafe(method(screensDidSleep:))]
        fn screens_did_sleep(&self, _: &NSNotification) {
            self.power_changed(PowerEvent::ScreensDidSleep);
        }

        #[unsafe(method(screensDidWake:))]
        fn screens_did_wake(&self, _: &NSNotification) {
            self.power_changed(PowerEvent::ScreensDidWake);
        }

        #[unsafe(method(toggleWidget:))]
        fn toggle_widget(&self, _: Option<&AnyObject>) {
            let visible = !settings::widget_visible();
            settings::set_widget_visible(visible);
            self.ui().panel.set_visible(visible);
        }

        #[unsafe(method(selectLayout:))]
        fn select_layout(&self, sender: &NSMenuItem) {
            let layout = WidgetLayout::from_index(sender.tag());
            settings::set_layout(layout);
            self.rebuild_panel();
        }

        #[unsafe(method(selectLanguage:))]
        fn select_language(&self, sender: &NSMenuItem) {
            let language = Language::from_index(sender.tag());
            settings::set_language(language);
            self.ui().status.set_text(language.text());
            self.rebuild_panel();
        }

        #[unsafe(method(toggleOnTop:))]
        fn toggle_on_top(&self, _: Option<&AnyObject>) {
            let on = !settings::always_on_top();
            settings::set_always_on_top(on);
            self.ui().panel.set_always_on_top(on);
        }

        #[unsafe(method(toggleLogin:))]
        fn toggle_login(&self, _: Option<&AnyObject>) {
            let text = settings::language().text();
            if let Err(message) = login_item::set_enabled(!login_item::is_enabled(), text) {
                self.alert(text.login_failed, &message, text.ok);
            }
        }

        #[unsafe(method(quit:))]
        fn quit(&self, _: Option<&AnyObject>) {
            NSApplication::sharedApplication(self.mtm()).terminate(None);
        }
    }
);

impl AppDelegate {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars {
            ui: OnceCell::new(),
            sampler: RefCell::new(Sampler::new()),
            timer: RefCell::default(),
            power: RefCell::default(),
            failures: RefCell::default(),
            latest: Cell::default(),
            history: RefCell::default(),
            menu_bar: RefCell::default(),
            cpu_warming: Cell::new(true),
        });
        unsafe { msg_send![super(this), init] }
    }

    fn ui(&self) -> &Ui {
        self.ivars().ui.get().expect("실행이 끝난 뒤에만 호출된다")
    }

    fn launch(&self) {
        let mtm = self.mtm();
        let ui = Ui {
            panel: WidgetPanel::new(
                mtm,
                ProtocolObject::from_ref(self),
                settings::layout(),
                settings::language().text(),
                settings::widget_origin(),
            ),
            status: StatusItem::new(
                mtm,
                self.as_ref(),
                ProtocolObject::from_ref(self),
                settings::language().text(),
            ),
        };
        ui.panel.set_always_on_top(settings::always_on_top());
        ui.panel.set_visible(settings::widget_visible());
        assert!(self.ivars().ui.set(ui).is_ok(), "launch는 한 번만 호출된다");

        self.observe_power();
        self.start();
    }

    fn observe_power(&self) {
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        unsafe {
            for (selector, name) in [
                (sel!(willSleep:), NSWorkspaceWillSleepNotification),
                (sel!(didWake:), NSWorkspaceDidWakeNotification),
                (
                    sel!(screensDidSleep:),
                    NSWorkspaceScreensDidSleepNotification,
                ),
                (sel!(screensDidWake:), NSWorkspaceScreensDidWakeNotification),
            ] {
                center.addObserver_selector_name_object(self, selector, Some(name), None);
            }
        }
    }

    fn power_changed(&self, event: PowerEvent) {
        let should_run = self.ivars().power.borrow_mut().apply(event);
        let running = self.ivars().timer.borrow().is_some();
        match (should_run, running) {
            (true, false) => self.start(),
            (false, true) => self.stop(),
            _ => {}
        }
    }

    fn start(&self) {
        self.ivars().sampler.borrow_mut().reset();
        self.ivars().cpu_warming.set(true);
        self.ivars().menu_bar.borrow_mut().restart();
        // 멈춘 동안의 공백을 이어진 것처럼 그리지 않도록 기록을 비운다.
        self.ivars().history.borrow_mut().clear();
        self.update();

        let timer = unsafe {
            NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(
                INTERVAL_SECONDS,
                self,
                sel!(tick:),
                None,
                true,
            )
        };
        timer.setTolerance(TOLERANCE_SECONDS);
        // common 모드여야 메뉴가 열려 있는 동안에도 갱신된다.
        unsafe { NSRunLoop::currentRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes) };
        self.ivars().timer.replace(Some(timer));
    }

    fn stop(&self) {
        if let Some(timer) = self.ivars().timer.take() {
            timer.invalidate();
        }
    }

    fn update(&self) {
        let ivars = self.ivars();
        let snapshot = ivars.sampler.borrow_mut().sample();
        let readout = Readout::from_snapshot(&snapshot);
        for name in ivars
            .failures
            .borrow_mut()
            .update(readout, ivars.cpu_warming.replace(false))
        {
            let message = NSString::from_str(&format!("Failed to read {name}"));
            unsafe { NSLog(ns_string!("%@"), &*message) };
        }
        ivars.latest.set(readout);
        ivars.history.borrow_mut().push(readout);
        if ivars.menu_bar.borrow_mut().tick() {
            self.refresh_menu_bar();
        }
        self.refresh_panel();
    }

    /// 현재 모양과 언어로 위젯을 다시 만든다.
    fn rebuild_panel(&self) {
        let panel = &self.ui().panel;
        let text = settings::language().text();
        panel.set_layout(self.mtm(), settings::layout(), text);
        // 크기가 바뀌며 옮겨진 경우에는 `windowDidMove:`가 오지 않는다.
        settings::set_widget_origin(panel.origin());
        self.refresh_panel();
    }

    fn refresh_menu_bar(&self) {
        self.ui().status.show(self.mtm(), self.ivars().latest.get());
    }

    /// 가려져 있으면 건너뛰고, 다시 보일 때 최신 값으로 그린다.
    fn refresh_panel(&self) {
        if let Some(ui) = self.ivars().ui.get()
            && ui.panel.is_exposed()
        {
            ui.panel
                .show(self.ivars().latest.get(), &self.ivars().history.borrow());
        }
    }

    fn refresh_checks(&self) {
        self.ui().status.set_checks(Checks {
            widget: settings::widget_visible(),
            on_top: settings::always_on_top(),
            login: login_item::is_enabled(),
            layout: settings::layout(),
            language: settings::language(),
        });
    }

    fn alert(&self, title: &str, message: &str, ok: &str) {
        let mtm = self.mtm();
        NSApplication::sharedApplication(mtm).activate();
        let alert = NSAlert::new(mtm);
        alert.setMessageText(&NSString::from_str(title));
        alert.setInformativeText(&NSString::from_str(message));
        alert.addButtonWithTitle(&NSString::from_str(ok));
        alert.runModal();
    }
}
