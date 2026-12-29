//! Keep a bounded, cleaned prefix per turn. New deltas may arrive faster
//! than playback. Only advance the cursor when handing a sentence to TTS.
use super::clean;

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

    pub(crate) fn next(&mut self) -> Option<String> {
        let rest = self.text[self.sent..].trim_start();
        if rest.is_empty() { return None }
        let end = clean::sentence_ends(rest).first().copied().unwrap_or(rest.len());
        self.sent = self.text.len() - rest.len() + end;
        Some(rest[..end].to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
