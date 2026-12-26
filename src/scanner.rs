use std::sync::mpsc::Sender;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::AnyThread;
use objc2_core_graphics::CGImage;
use objc2_foundation::{NSArray, NSDictionary, NSError, NSPoint, NSRect, NSSize};
use objc2_screen_capture_kit::SCScreenshotManager;
use objc2_vision::{
    VNImageRequestHandler, VNRecognizeTextRequest, VNRequest, VNRequestTextRecognitionLevel,
};

use crate::text::{group_lines, TextBlock};

pub enum ScanEvent {
    Captured,
    Recognized(Vec<TextBlock>),
    Failed(String),
}

#[derive(Clone, Copy)]
pub struct ScanArea {
    pub screen: NSRect,
    pub capture: NSRect,
}

pub fn scan(area: ScanArea, events: Sender<ScanEvent>) {
    let handler = RcBlock::new(move |image: *mut CGImage, _: *mut NSError| {
        let Some(image) = (unsafe { image.as_ref() }) else {
            let message = "screen capture failed, allow Screen Recording in System Settings";
            let _ = events.send(ScanEvent::Failed(message.to_string()));
            return;
        };
        let _ = events.send(ScanEvent::Captured);
        let _ = events.send(match recognize(image, area.screen) {
            Ok(lines) => ScanEvent::Recognized(group_lines(lines)),
            Err(error) => ScanEvent::Failed(error.to_string()),
        });
    });
    unsafe {
        SCScreenshotManager::captureImageInRect_completionHandler(area.capture, Some(&handler))
    };
}

fn recognize(image: &CGImage, screen: NSRect) -> Result<Vec<TextBlock>, Retained<NSError>> {
    let request = VNRecognizeTextRequest::new();
    request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
    request.setAutomaticallyDetectsLanguage(true);

    let handler = unsafe {
        VNImageRequestHandler::initWithCGImage_options(
            VNImageRequestHandler::alloc(),
            image,
            &NSDictionary::new(),
        )
    };
    let requests: [&VNRequest; 1] = [&request];
    handler.performRequests_error(&NSArray::from_slice(&requests))?;

    let Some(observations) = request.results() else {
        return Ok(Vec::new());
    };
    Ok(observations
        .iter()
        .filter_map(|observation| {
            let candidate = observation.topCandidates(1).firstObject()?;
            let bounds = unsafe { observation.boundingBox() };
            Some(TextBlock {
                text: candidate.string().to_string(),
                frame: NSRect::new(
                    NSPoint::new(
                        screen.origin.x + bounds.origin.x * screen.size.width,
                        screen.origin.y + bounds.origin.y * screen.size.height,
                    ),
                    NSSize::new(
                        bounds.size.width * screen.size.width,
                        bounds.size.height * screen.size.height,
                    ),
                ),
                lines: 1,
            })
        })
        .collect())
}
