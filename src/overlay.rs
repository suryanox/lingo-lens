use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSEvent, NSFont, NSPanel, NSScreen, NSScreenSaverWindowLevel,
    NSTextField, NSView, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

const DEFAULT_SIZE: NSSize = NSSize::new(840.0, 300.0);
const MIN_SIZE: NSSize = NSSize::new(120.0, 40.0);
const MAX_SIZE: NSSize = NSSize::new(1400.0, 900.0);
const RESIZE_SPEED: f64 = 2.0;
const MIN_FONT_SIZE: f64 = 11.0;
const MAX_FONT_SIZE: f64 = 28.0;
const MAX_WIDENING: f64 = 1.5;
const UNBOUNDED: f64 = 10_000.0;

pub struct Label {
    pub id: usize,
    pub text: String,
    pub frame: NSRect,
    pub lines: usize,
}

pub struct Lens {
    panel: Retained<NSPanel>,
    size: Cell<NSSize>,
    canvas: Retained<NSView>,
    fields: RefCell<HashMap<usize, (String, Retained<NSTextField>)>>,
    mtm: MainThreadMarker,
}

impl Lens {
    pub fn new(mtm: MainThreadMarker) -> Self {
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
        panel.setHidesOnDeactivate(false);
        panel.setOpaque(false);
        panel.setHasShadow(true);
        panel.setBackgroundColor(Some(&NSColor::colorWithSRGBRed_green_blue_alpha(
            0.55, 0.75, 1.0, 0.22,
        )));
        let canvas = NSView::new(mtm);
        panel.setContentView(Some(&canvas));
        Self {
            panel,
            size: Cell::new(DEFAULT_SIZE),
            canvas,
            fields: RefCell::default(),
            mtm,
        }
    }

    pub fn screen_under_cursor(&self) -> Option<(NSRect, NSRect)> {
        let cursor = NSEvent::mouseLocation();
        let screens = NSScreen::screens(self.mtm);
        let primary_height = screens.firstObject()?.frame().size.height;
        let screen = screens.iter().map(|screen| screen.frame()).find(|frame| {
            (frame.origin.x..frame.origin.x + frame.size.width).contains(&cursor.x)
                && (frame.origin.y..=frame.origin.y + frame.size.height).contains(&cursor.y)
        })?;
        let flipped = NSPoint::new(
            screen.origin.x,
            primary_height - screen.origin.y - screen.size.height,
        );
        Some((screen, NSRect::new(flipped, screen.size)))
    }

    pub fn show(&self) {
        self.follow_cursor();
        self.panel.orderFrontRegardless();
    }

    pub fn hide(&self) {
        self.panel.orderOut(None);
    }

    pub fn is_visible(&self) -> bool {
        self.panel.isVisible()
    }

    pub fn frame(&self) -> NSRect {
        let cursor = NSEvent::mouseLocation();
        let size = self.size.get();
        let origin = NSPoint::new(cursor.x - size.width / 2.0, cursor.y - size.height / 2.0);
        NSRect::new(origin, size)
    }

    pub fn follow_cursor(&self) {
        let frame = self.frame();
        self.panel.setFrame_display(frame, false);
        self.canvas.setBoundsOrigin(frame.origin);
        self.canvas.setNeedsDisplay(true);
    }

    pub fn resize(&self, width_delta: f64, height_delta: f64) {
        let size = self.size.get();
        self.size.set(NSSize::new(
            (size.width + width_delta * RESIZE_SPEED).clamp(MIN_SIZE.width, MAX_SIZE.width),
            (size.height + height_delta * RESIZE_SPEED).clamp(MIN_SIZE.height, MAX_SIZE.height),
        ));
    }

    pub fn render(&self, labels: &[Label]) {
        let mut fields = self.fields.borrow_mut();
        for label in labels {
            let (text, field) = fields
                .entry(label.id)
                .or_insert_with(|| (String::new(), self.new_field()));
            if *text != label.text {
                text.clone_from(&label.text);
                Self::fit(field, label);
            }
        }
    }

    pub fn clear(&self) {
        for (_, (_, field)) in self.fields.borrow_mut().drain() {
            field.removeFromSuperview();
        }
    }

    fn new_field(&self) -> Retained<NSTextField> {
        let field = NSTextField::wrappingLabelWithString(&NSString::from_str(""), self.mtm);
        field.setDrawsBackground(true);
        field.setBackgroundColor(Some(&NSColor::windowBackgroundColor()));
        self.canvas.addSubview(&field);
        field
    }

    fn fit(field: &NSTextField, label: &Label) {
        field.setStringValue(&NSString::from_str(&label.text));

        let line_height = label.frame.size.height / label.lines as f64;
        let mut font_size = (line_height * 0.7).clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
        field.setFont(Some(&NSFont::systemFontOfSize(font_size)));

        let width = field
            .sizeThatFits(NSSize::new(UNBOUNDED, UNBOUNDED))
            .width
            .clamp(label.frame.size.width, label.frame.size.width * MAX_WIDENING);
        let mut height = field.sizeThatFits(NSSize::new(width, UNBOUNDED)).height;
        while height > label.frame.size.height && font_size > MIN_FONT_SIZE {
            font_size = (font_size - 1.0).max(MIN_FONT_SIZE);
            field.setFont(Some(&NSFont::systemFontOfSize(font_size)));
            height = field.sizeThatFits(NSSize::new(width, UNBOUNDED)).height;
        }

        let height = height.max(label.frame.size.height);
        let top = label.frame.origin.y + label.frame.size.height;
        field.setFrame(NSRect::new(
            NSPoint::new(label.frame.origin.x, top - height),
            NSSize::new(width, height),
        ));
    }
}
