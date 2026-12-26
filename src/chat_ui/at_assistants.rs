//! Check the actual composer, including content which can arrive asynchronously.
use super::*;

impl ChatView {
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn mention_for_test(&self, id: &str) -> (usize, crate::chat_offer::Offer) {
        let menu = self.offering.as_ref().expect("typing the mention must open the menu");
        menu.rows.iter().enumerate().find(|(_, offer)| {
            matches!(offer, crate::chat_offer::Offer::Assistant(row) if row.id == id)
        }).map(|(index, offer)| (index, offer.clone())).expect("the requested assistant must be offered")
    }

    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn press_mention_for_test(&mut self, (index, row): (usize, crate::chat_offer::Offer), window: &mut Window, cx: &mut Context<Self>) {
        self.offer_press(index, &row, window, cx);
    }

    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn choose_mention_for_test(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.press_mention_for_test(self.mention_for_test(id), window, cx);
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
