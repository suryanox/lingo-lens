use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::ptr::{self, NonNull};
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver};

use anyhow::{Context, Result};
use block2::RcBlock;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSEvent, NSEventMask};
use objc2_foundation::{NSRect, NSTimer};

use crate::overlay::{Label, Lens};
use crate::scanner::{scan, ScanArea, ScanEvent};
use crate::text::TextBlock;
use crate::worker::TranslationWorker;

const FRAME_INTERVAL: f64 = 1.0 / 60.0;

struct Controller {
    lens: Lens,
    worker: TranslationWorker,
    scans: RefCell<Receiver<ScanEvent>>,
    blocks: RefCell<Vec<TextBlock>>,
    cache: RefCell<HashMap<String, String>>,
    held: Cell<bool>,
    drawn: Cell<Option<NSRect>>,
}

impl Controller {
    fn press(&self) {
        let (sender, receiver) = channel();
        self.scans.replace(receiver);
        self.blocks.borrow_mut().clear();
        self.held.set(true);
        self.drawn.set(None);
        if let Some((screen, capture)) = self.lens.screen_under_cursor() {
            scan(ScanArea { screen, capture }, sender);
        }
    }

    fn release(&self) {
        self.held.set(false);
        self.lens.hide();
        self.worker.submit(Vec::new());
    }

    fn tick(&self) {
        if !self.held.get() {
            return;
        }
        let mut dirty = false;
        let events: Vec<_> = self.scans.borrow().try_iter().collect();
        for event in events {
            match event {
                ScanEvent::Captured => {
                    self.lens.render(&[]);
                    self.lens.show();
                }
                ScanEvent::Recognized(blocks) => {
                    self.translate(blocks);
                    dirty = true;
                }
                ScanEvent::Failed(message) => eprintln!("{message}"),
            }
        }
        for translation in self.worker.poll() {
            self.cache
                .borrow_mut()
                .insert(translation.source, translation.english);
            dirty = true;
        }
        if self.lens.is_visible() {
            self.lens.follow_cursor();
            if dirty || self.drawn.get() != Some(self.lens.frame()) {
                self.draw();
            }
        }
    }

    fn translate(&self, blocks: Vec<TextBlock>) {
        let cursor = NSEvent::mouseLocation();
        let mut foreign: Vec<_> = blocks.into_iter().filter(TextBlock::is_foreign).collect();
        foreign.sort_by(|a, b| {
            let distance = |block: &TextBlock| {
                (block.frame.origin.x + block.frame.size.width / 2.0 - cursor.x)
                    .hypot(block.frame.origin.y + block.frame.size.height / 2.0 - cursor.y)
            };
            distance(a).total_cmp(&distance(b))
        });

        let cache = self.cache.borrow();
        let mut seen = HashSet::new();
        let missing = foreign
            .iter()
            .map(|block| block.text.clone())
            .filter(|text| !cache.contains_key(text) && seen.insert(text.clone()))
            .collect();
        self.worker.submit(missing);
        self.blocks.replace(foreign);
    }

    fn draw(&self) {
        let cache = self.cache.borrow();
        let labels: Vec<_> = self
            .blocks
            .borrow()
            .iter()
            .filter_map(|block| {
                Some(Label {
                    text: cache.get(&block.text)?.clone(),
                    frame: block.frame,
                    lines: block.lines,
                })
            })
            .collect();
        self.lens.render(&labels);
        self.drawn.set(Some(self.lens.frame()));
    }
}

pub fn run(model: PathBuf) -> Result<()> {
    let mtm = MainThreadMarker::new().context("the lens must run on the main thread")?;
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let hotkeys = GlobalHotKeyManager::new()?;
    let hotkey = HotKey::new(Some(Modifiers::ALT), Code::KeyL);
    hotkeys.register(hotkey)?;

    let (_, scans) = channel();
    let controller = Rc::new(Controller {
        lens: Lens::new(mtm),
        worker: TranslationWorker::spawn(model),
        scans: RefCell::new(scans),
        blocks: RefCell::default(),
        cache: RefCell::default(),
        held: Cell::new(false),
        drawn: Cell::new(None),
    });

    let _timer = start_frame_timer(Rc::clone(&controller), hotkey.id());
    let _scroll_monitor = start_scroll_monitor(controller)?;

    app.run();
    Ok(())
}

fn start_frame_timer(controller: Rc<Controller>, hotkey_id: u32) -> Retained<NSTimer> {
    let tick = RcBlock::new(move |_: NonNull<NSTimer>| {
        while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            if event.id != hotkey_id {
                continue;
            }
            match event.state {
                HotKeyState::Pressed => controller.press(),
                HotKeyState::Released => controller.release(),
            }
        }
        controller.tick();
    });
    unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(FRAME_INTERVAL, true, &tick) }
}

fn start_scroll_monitor(controller: Rc<Controller>) -> Result<Retained<AnyObject>> {
    let on_scroll = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
        if !controller.lens.is_visible() {
            return event.as_ptr();
        }
        let scroll = unsafe { event.as_ref() };
        controller
            .lens
            .resize(scroll.scrollingDeltaX(), scroll.scrollingDeltaY());
        ptr::null_mut()
    });
    unsafe {
        NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::ScrollWheel, &on_scroll)
    }
    .context("could not watch the scroll wheel")
}
