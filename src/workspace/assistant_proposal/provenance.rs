//! A title is untrusted even when the decision itself was accepted. Check it
//! both when saving a reply and when presenting an older record.
pub(in crate::workspace) fn public_title(raw: &str) -> Option<&str> {
    let title = raw.trim();
    if title.is_empty() || raw.chars().any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        || crate::typeahead::looks_secret(raw) || crate::elicit::says_secret(raw) || crate::report::redact(raw) != raw
    {
        return None;
    }
    Some(title)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_cannot_manufacture_another_row_or_reverse_the_source_label() {
        for title in [" ", "a\nb", "a\u{2028}b", "\tproject", "x\u{202e}y", "x\u{2067}y"] {
            assert!(public_title(title).is_none());
        }
        assert_eq!(public_title("  Δ / 木  "), Some("Δ / 木"));
    }
}
