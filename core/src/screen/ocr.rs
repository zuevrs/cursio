//! On-device text from a single window picture. Coordinates are fractions of
//! that picture, measured from its top left, independent of display scale.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(all(windows, feature = "windows-automation"))]
mod windows;

#[derive(Debug)]
pub struct TextHit {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub confidence: f32,
}

pub(super) fn available() -> bool {
    #[cfg(all(windows, feature = "windows-automation"))]
    { windows::available() }
    #[cfg(not(all(windows, feature = "windows-automation")))]
    { cfg!(target_os = "macos") }
}

const MAX_MS: u64 = 400;

pub fn recognize_png(png: &[u8], timeout_ms: u64) -> Result<Vec<TextHit>, String> {
    let timeout_ms = timeout_ms.min(MAX_MS);
    if timeout_ms == 0 { return Err("OCR timed out".into()); }
    #[cfg(target_os = "macos")]
    { macos::recognize(png, timeout_ms) }
    #[cfg(all(windows, feature = "windows-automation"))]
    { windows::recognize(png, timeout_ms) }
    #[cfg(not(any(target_os = "macos", all(windows, feature = "windows-automation"))))]
    {
        let _ = (png, timeout_ms);
        Err("Local OCR unavailable".into())
    }
}

#[cfg(any(test, all(windows, feature = "windows-automation")))]
impl TextHit {
    /// Windows measures from the top left of the decoded raster, in pixels.
    pub fn from_pixel_box(text: String, [x, y, width, height]: [f64; 4], (w, h): (u32, u32), confidence: f32) -> Option<Self> {
        let (w, h) = (f64::from(w), f64::from(h));
        let hit = Self { text, x: x / w, y: y / h, width: width / w, height: height / h, confidence };
        hit.center()?;
        Some(hit)
    }
}

#[cfg(any(test, all(windows, feature = "windows-automation")))]
mod local {
    use super::TextHit;
    use std::sync::{atomic::{AtomicBool, Ordering}, mpsc};
    use std::time::Instant;

    pub(super) const MAX_LINES: u32 = 32;
    // The host filters secrets before cutting to 200 characters. Drop an
    // oversized line whole so that a partial secret never reaches that filter.
    pub(super) const MAX_LINE_BYTES: usize = 200 * 4;

    #[derive(Default)]
    pub(super) struct Lines(Vec<TextHit>);

    impl Lines {
        pub(super) fn push(&mut self, text: &str, words: &[[f32; 4]], size: (u32, u32)) {
            let text = text.trim();
            if self.0.len() >= MAX_LINES as usize || words.is_empty() || text.is_empty() || text.len() > MAX_LINE_BYTES { return }
            let (mut left, mut top) = (f64::INFINITY, f64::INFINITY);
            let (mut right, mut bottom) = (0_f64, 0_f64);
            for &word in words {
                let [x, y, w, h] = word.map(f64::from);
                if !word.iter().all(|n| n.is_finite()) || w <= 0. || h <= 0. { return }
                left = left.min(x);
                top = top.min(y);
                right = right.max(x + w);
                bottom = bottom.max(y + h);
            }
            let (x, y) = (left.max(0.), top.max(0.));
            let bounds = [x, y, right.min(size.0.into()) - x, bottom.min(size.1.into()) - y];
            // WinRT gives no confidence score. Zero makes no accuracy claim.
            if let Some(hit) = TextHit::from_pixel_box(text.into(), bounds, size, 0.) { self.0.push(hit); }
        }

        pub(super) fn finish(self) -> Vec<TextHit> { self.0 }
    }

    /// The caller can stop waiting even inside a blocking factory or decoder.
    /// Keep the slot occupied until the native work has actually finished.
    pub(super) fn run<T: Send + 'static>(
        busy: &'static AtomicBool, deadline: Instant, work: impl FnOnce() -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        struct Slot(&'static AtomicBool);
        impl Drop for Slot {
            fn drop(&mut self) { self.0.store(false, Ordering::Release); }
        }
        if Instant::now() >= deadline { return Err("OCR timed out".into()) }
        if busy.swap(true, Ordering::AcqRel) { return Err("OCR busy".into()) }
        let slot = Slot(busy);
        let (send, receive) = mpsc::channel();
        std::thread::Builder::new().name("window-ocr".into()).spawn(move || {
            let result = work();
            drop(slot);
            let _ = send.send(result);
        }).map_err(|_| "OCR worker unavailable")?;
        collect(receive, deadline)
    }

    pub(super) fn collect<T>(receive: mpsc::Receiver<Result<T, String>>, deadline: Instant) -> Result<T, String> {
        // recv_timeout can return a queued value even with a zero budget.
        let result = receive.recv_timeout(deadline.saturating_duration_since(Instant::now())).map_err(|_| "OCR timed out")?;
        if Instant::now() >= deadline { return Err("OCR timed out".into()) }
        result
    }
}

/// Keep reading order among equally good matches, including duplicate labels.
#[allow(dead_code)]
pub fn find_label<'a>(hits: &'a [TextHit], query: &str) -> Vec<&'a TextHit> {
    let query = query.trim().to_lowercase();
    let mut exact = Vec::new();
    if query.is_empty() { return exact; }
    let mut partial = Vec::new();
    for hit in hits {
        let label = hit.text.trim().to_lowercase();
        if label == query {
            exact.push(hit);
        } else if label.contains(&query) {
            partial.push(hit);
        }
    }
    exact.extend(partial);
    exact
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str) -> TextHit {
        TextHit { text: text.into(), x: 0., y: 0., width: 1., height: 1., confidence: 1. }
    }

    #[test]
    fn windows_boxes_use_the_recognized_raster_and_cover_the_whole_line() {
        let hit = |size| TextHit::from_pixel_box("Open".into(), [20., 10., 40., 20.], size, 0.9);
        assert_eq!(hit((160, 40)).unwrap().center(), Some((0.25, 0.5)));
        assert!(hit((0, 40)).is_none());
        assert!(hit((160, 20)).is_none());
        let mut lines = local::Lines::default();
        lines.push("unused", &[], (80, 40));
        lines.push("invalid", &[[0., 0., f32::NAN, 1.]], (80, 40));
        lines.push("  Open file  ", &[[-1., 10., 20., 10.], [30., 5., 30., 10.]], (80, 40));
        let hits = lines.finish();
        assert_eq!(hits.len(), 1);
        let hit = &hits[0];
        assert_eq!(hit.text, "Open file");
        assert_eq!((hit.x, hit.y, hit.width, hit.height), (0., 0.125, 0.75, 0.375));
    }

    #[test]
    fn windows_lines_are_bounded_without_truncating_before_secret_filtering() {
        let mut lines = local::Lines::default();
        let mut push = |text: &str| lines.push(text, &[[1., 1., 2., 2.]], (8, 8));
        let full = "界".repeat(local::MAX_LINE_BYTES / 3);
        push(&format!("{full}界"));
        push(&full);
        for _ in 0..40 { push("label"); }
        let hits = lines.finish();
        assert_eq!(hits.len(), 32);
        assert_eq!(hits[0].text, full);
        assert!(hits.iter().all(|h| h.text.len() <= 800));
    }

    #[test]
    fn unavailable_is_distinct_from_no_matches() {
        assert!(recognize_png(&[], MAX_MS).is_err());
    }

    #[test]
    fn a_result_already_queued_at_the_deadline_is_discarded() {
        let (send, receive) = std::sync::mpsc::channel();
        send.send(Ok(vec![line("late")])).unwrap();
        assert!(local::collect(receive, std::time::Instant::now()).is_err());
    }

    #[test]
    fn zero_or_expired_budget_never_returns_text() {
        use std::sync::atomic::AtomicBool;
        static BUSY: AtomicBool = AtomicBool::new(false);
        assert!(recognize_png(&[], 0).is_err());
        let expired = std::time::Instant::now();
        assert!(local::run(&BUSY, expired, || Ok("late")).is_err());
    }

    #[test]
    fn exact_labels_precede_substrings_in_reading_order() {
        let hits = ["Save as", "SAVE", "Don't save", " Save ", "Open"].map(line);
        let labels: Vec<_> = find_label(&hits, " save ").iter().map(|h| h.text.as_str()).collect();
        assert_eq!(labels, ["SAVE", " Save ", "Save as", "Don't save"]);
    }

    #[test]
    fn labels_ignore_case_and_blank_queries_match_nothing() {
        let hits = [line("Öffnen")];
        assert_eq!(find_label(&hits, "ÖFFNEN").len(), 1);
        assert!(find_label(&hits, "   ").is_empty());
        assert!(find_label(&hits, "Close").is_empty());
    }
}
