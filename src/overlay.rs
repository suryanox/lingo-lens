use std::cell::Cell;
use std::ptr::{self, NonNull};
use std::rc::Rc;

use anyhow::{Context, Result};
use block2::RcBlock;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSColor, NSEvent,
    NSEventMask, NSPanel, NSScreenSaverWindowLevel, NSWindowCollectionBehavior,
    NSWindowSharingType, NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSTimer};

const DEFAULT_SIZE: NSSize = NSSize::new(420.0, 120.0);
const MIN_SIZE: NSSize = NSSize::new(120.0, 40.0);
const MAX_SIZE: NSSize = NSSize::new(1400.0, 900.0);
const FRAME_INTERVAL: f64 = 1.0 / 120.0;
const RESIZE_SPEED: f64 = 2.0;

struct Lens {
    panel: Retained<NSPanel>,
    size: Cell<NSSize>,
}

impl Lens {
    fn new(mtm: MainThreadMarker) -> Self {
        let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
            NSPanel::alloc(mtm),
            NSRect::new(NSPoint::new(0.0, 0.0), DEFAULT_SIZE),
            NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
            NSBackingStoreType::Buffered,
            false,
        );
        unsafe { panel.setReleasedWhenClosed(false) };
        panel.setLevel(NSScreenSaverWindowLevel);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
        panel.setSharingType(NSWindowSharingType::None);
        panel.setHidesOnDeactivate(false);
        panel.setOpaque(false);
        panel.setHasShadow(true);
        panel.setBackgroundColor(Some(&NSColor::colorWithSRGBRed_green_blue_alpha(
            0.55, 0.75, 1.0, 0.22,
        )));
        Self {
            panel,
            size: Cell::new(DEFAULT_SIZE),
        }
    }

    fn show(&self) {
        self.follow_cursor();
        self.panel.orderFrontRegardless();
    }

    fn hide(&self) {
        self.panel.orderOut(None);
    }

    fn follow_cursor(&self) {
        let cursor = NSEvent::mouseLocation();
        let size = self.size.get();
        let origin = NSPoint::new(cursor.x - size.width / 2.0, cursor.y - size.height / 2.0);
        self.panel
            .setFrame_display(NSRect::new(origin, size), true);
    }

    fn resize(&self, width_delta: f64, height_delta: f64) {
        let size = self.size.get();
        self.size.set(NSSize::new(
            (size.width + width_delta * RESIZE_SPEED).clamp(MIN_SIZE.width, MAX_SIZE.width),
            (size.height + height_delta * RESIZE_SPEED).clamp(MIN_SIZE.height, MAX_SIZE.height),
        ));
        self.follow_cursor();
    }
}

pub fn run() -> Result<()> {
    let mtm = MainThreadMarker::new().context("the lens must run on the main thread")?;
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let hotkeys = GlobalHotKeyManager::new()?;
    let hotkey = HotKey::new(Some(Modifiers::ALT), Code::KeyL);
    hotkeys.register(hotkey)?;

    let lens = Rc::new(Lens::new(mtm));
    let _timer = start_frame_timer(Rc::clone(&lens), hotkey.id());
    let _scroll_monitor = start_scroll_monitor(lens)?;

    app.run();
    Ok(())
}

fn start_frame_timer(lens: Rc<Lens>, hotkey_id: u32) -> Retained<NSTimer> {
    let tick = RcBlock::new(move |_: NonNull<NSTimer>| {
        while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            if event.id != hotkey_id {
                continue;
            }
            match event.state {
                HotKeyState::Pressed => lens.show(),
                HotKeyState::Released => lens.hide(),
            }
        }
        if lens.panel.isVisible() {
            lens.follow_cursor();
        }
    });
    unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(FRAME_INTERVAL, true, &tick) }
}

fn start_scroll_monitor(lens: Rc<Lens>) -> Result<Retained<objc2::runtime::AnyObject>> {
    let on_scroll = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
        if !lens.panel.isVisible() {
            return event.as_ptr();
        }
        let scroll = unsafe { event.as_ref() };
        lens.resize(scroll.scrollingDeltaX(), scroll.scrollingDeltaY());
        ptr::null_mut()
    });
    unsafe {
        NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::ScrollWheel, &on_scroll)
    }
    .context("could not watch the scroll wheel")
}
