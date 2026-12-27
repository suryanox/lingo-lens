use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use objc2_natural_language::NLLanguageRecognizer;

#[derive(Clone)]
pub struct TextBlock {
    pub text: String,
    pub frame: NSRect,
    pub lines: usize,
    last_width: f64,
}

const MAX_HEIGHT_DIFFERENCE: f64 = 0.25;
const MAX_LINE_GAP: f64 = 0.6;
const MIN_WRAPPED_WIDTH: f64 = 0.85;

impl TextBlock {
    pub fn new(text: String, frame: NSRect) -> Self {
        Self {
            text,
            frame,
            lines: 1,
            last_width: frame.size.width,
        }
    }

    fn continues(&self, next: &TextBlock) -> bool {
        let line_height = next.frame.size.height;
        let gap = self.frame.origin.y - (next.frame.origin.y + line_height);
        let own_line_height = self.frame.size.height / self.lines as f64;
        (self.frame.origin.x - next.frame.origin.x).abs() < line_height
            && gap.abs() < line_height * MAX_LINE_GAP
            && (own_line_height - line_height).abs() < line_height * MAX_HEIGHT_DIFFERENCE
            && self.last_width >= next.frame.size.width * MIN_WRAPPED_WIDTH
    }

    fn append(&mut self, next: TextBlock) {
        let top = self.frame.origin.y + self.frame.size.height;
        let right = (self.frame.origin.x + self.frame.size.width)
            .max(next.frame.origin.x + next.frame.size.width);
        let origin = NSPoint::new(
            self.frame.origin.x.min(next.frame.origin.x),
            next.frame.origin.y,
        );
        self.frame = NSRect::new(origin, NSSize::new(right - origin.x, top - origin.y));
        self.text.push(' ');
        self.text.push_str(&next.text);
        self.lines += 1;
        self.last_width = next.frame.size.width;
    }

    pub fn is_foreign(&self) -> bool {
        let text = NSString::from_str(&self.text);
        unsafe { NLLanguageRecognizer::dominantLanguageForString(&text) }
            .is_some_and(|language| language.to_string() != "en")
    }
}

pub fn group_lines(mut lines: Vec<TextBlock>) -> Vec<TextBlock> {
    lines.sort_by(|a, b| b.frame.origin.y.total_cmp(&a.frame.origin.y));
    let mut blocks: Vec<TextBlock> = Vec::new();
    for line in lines {
        match blocks.iter_mut().find(|block| block.continues(&line)) {
            Some(block) => block.append(line),
            None => blocks.push(line),
        }
    }
    blocks
}
