//! Check the actual composer, including content which can arrive asynchronously.
use super::*;

impl ChatView {
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn choose_mention_for_test(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let index = self.offering.as_ref().unwrap().rows.iter().position(|offer| {
            matches!(offer, crate::chat_offer::Offer::Assistant(row) if row.id == id)
        }).unwrap();
        self.offer_accept(Some(index), window, cx);
    }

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
