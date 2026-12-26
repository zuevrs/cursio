/// Window titles are supplied by other apps. Keep them on one line and prevent
/// bidirectional overrides from reordering the recipient or access label.
pub(crate) fn label(raw: &str) -> String {
    raw.split_whitespace()
        .map(|part| part.replace(['\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'], ""))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_titles_cannot_reorder_the_recipient() {
        let title = "文書 👩‍💻";
        assert_eq!(label(&format!("\u{202e}{title}\n\t\u{2066}")), title);
        assert!(label(" \r\n\u{2069}").is_empty());
    }
}
