//! On-device text from a single window picture. Coordinates are fractions of
//! that picture, measured from its top left, independent of display scale.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(all(windows, feature = "windows-automation"))]
mod windows;

#[derive(Debug)]
pub(crate) struct TextHit {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub confidence: f32,
}

pub(crate) fn recognize_png(png: &[u8], timeout_ms: u64) -> Result<Vec<TextHit>, String> {
    #[cfg(target_os = "macos")]
    { macos::recognize(png, timeout_ms.min(400)) }
    #[cfg(all(windows, feature = "windows-automation"))]
    { windows::recognize(png, timeout_ms) }
    #[cfg(not(any(target_os = "macos", all(windows, feature = "windows-automation"))))]
    {
        let _ = (png, timeout_ms);
        Err("Local OCR unavailable".into())
    }
}

/// Keep reading order among equally good matches, including duplicate labels.
#[allow(dead_code)]
pub(crate) fn find_label<'a>(hits: &'a [TextHit], query: &str) -> Vec<&'a TextHit> {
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
