//! Check the actual composer, including content which can arrive asynchronously.
use super::*;

impl ChatView {
    pub(crate) fn handover_clear(&self, cx: &App) -> bool {
        self.draft(cx).is_empty() && self.files.is_empty() && self.editing.is_none()
            && self.mentions.reading.is_empty() && self.path_offers.is_empty()
            && self.bar_words().is_none() && self.stash.is_none()
    }

    pub(crate) fn handover_matches(&self, words: &str, paths: &[String], cx: &App) -> bool {
        let draft = self.draft(cx);
        let projected = self.said_now(&draft, cx);
        self.editing.is_none() && self.mentions.reading.is_empty() && self.path_offers.is_empty()
            && self.bar_words().is_none() && self.stash.is_none()
            && crate::assistants::mentions::review::complete(paths, &projected.files, &projected.text, words)
    }
}
