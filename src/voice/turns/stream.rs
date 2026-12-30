//! Keep a bounded, cleaned prefix per turn. New deltas may arrive faster
//! than playback. Only advance the cursor when handing a sentence to TTS.
use super::clean;

/// Keep paths, decimals, abbreviations and quoted code inside their sentence.
pub(super) fn sentences(text: &str) -> impl Iterator<Item = &str> {
    let mut start = 0;
    clean::sentence_ends(text).into_iter().chain([text.len()]).filter_map(move |end| {
        if end != text.len() && text[start..end].matches('`').count() % 2 != 0 { return None }
        let sentence = text[start..end].trim();
        start = end;
        (!sentence.is_empty()).then_some(sentence)
    })
}

#[derive(Default)]
pub(crate) struct SentenceQueue {
    text: String,
    sent: usize,
}

impl SentenceQueue {
    /// Outside a live call the older first-phrase rule may group a short
    /// introduction with the sentence that follows it. Keep that unit intact.
    pub(super) fn whole_phrase(text: &str) -> Self {
        Self { text: text.to_owned(), sent: text.len() }
    }

    pub(crate) fn spoken(&self) -> &str {
        &self.text[..self.sent]
    }

    pub(crate) fn update(&mut self, text: String) -> bool {
        if !text.starts_with(self.spoken()) { return false }
        self.text = text;
        true
    }

    pub(super) fn peek(&self) -> Option<&str> {
        sentences(&self.text[self.sent..]).next()
    }

    pub(crate) fn next(&mut self) -> Option<String> {
        let sentence = self.peek()?.to_owned();
        self.sent = self.text.len() - self.text[self.sent..].trim_start().len() + sentence.len();
        Some(sentence)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefetch_does_not_commit_a_phrase_or_split_inline_code() {
        let mut queue = SentenceQueue::default();
        assert!(queue.update("Раз. Run `foo.bar(). baz()` now. Три.".into()));
        assert_eq!(queue.next().as_deref(), Some("Раз."));
        assert_eq!(queue.peek(), Some("Run `foo.bar(). baz()` now."));
        assert_eq!(queue.spoken(), "Раз.");
        assert!(queue.update("Раз. Open /tmp/foo.rs. Три.".into()));
        assert_eq!(queue.next().as_deref(), Some("Open /tmp/foo.rs."));
        assert_eq!(queue.next().as_deref(), Some("Три."));
    }

    #[test]
    fn new_deltas_and_a_repeated_final_only_queue_the_unsaid_tail() {
        let mut queue = SentenceQueue::default();
        for (text, expected) in [
            ("Готово.", "Готово."),
            ("Готово. Version 3.5 works. Checked twice.", "Version 3.5 works."),
            ("Готово. Version 3.5 works. Checked twice.", "Checked twice."),
        ] {
            assert!(queue.update(text.into()));
            assert_eq!(queue.next().as_deref(), Some(expected));
        }
        assert!(queue.next().is_none());
        assert!(!queue.update("A replacement.".into()));
    }
}
