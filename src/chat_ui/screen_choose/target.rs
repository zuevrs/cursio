/// Window titles are supplied by other apps. Keep them on one line and prevent
/// bidirectional overrides from reordering the recipient or access label.
pub(crate) fn label(raw: &str) -> String {
    raw.split_whitespace()
        .map(|part| part.replace(['\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'], ""))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Window enumeration and permission checks can outlive the recipient or the
/// share being replaced. A retry must come from a newly opened list.
#[derive(Clone)]
pub(crate) struct Picker {
    pub agent: String,
    pub call: Option<u64>,
    pub session: u64,
    pub generation: u64,
}

impl Picker {
    pub(crate) fn current(&self, agent: Option<&str>, session: u64, call: Option<u64>, generation: u64) -> bool {
        agent == Some(self.agent.as_str()) && self.session == session && self.call == call && self.generation == generation
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_expires_with_its_recipient_call_or_share() {
        let mut picker = Picker { agent: "m".into(), call: None, session: 31, generation: 18 };
        assert!(picker.current(Some("m"), 31, None, 18));
        assert!(!picker.current(Some("n"), 31, None, 18));
        assert!(!picker.current(None, 31, None, 18));
        assert!(!picker.current(Some("m"), 31, Some(3), 18));
        assert!(!picker.current(Some("m"), 31, None, 20));
        assert!(!picker.current(Some("m"), 32, None, 18));
        picker.call = Some(3);
        assert!(!picker.current(Some("m"), 31, None, 18));
        assert!(!picker.current(Some("m"), 31, Some(4), 18));
        assert!(picker.current(Some("m"), 31, Some(3), 18));
    }

    #[test]
    fn external_titles_cannot_reorder_the_recipient() {
        let title = "文書 👩‍💻";
        assert_eq!(label(&format!("\u{202e}{title}\n\t\u{2066}")), title);
        assert!(label(" \r\n\u{2069}").is_empty());
    }
}
