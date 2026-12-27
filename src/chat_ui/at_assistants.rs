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

    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn start_reference_for_test(&mut self, path: String) {
        self.path_offers.push(path);
    }

    /// Compare the source only after references have settled, even if the visible paths still match.
    pub(crate) fn handover_source_ready(&self) -> bool {
        self.missing.is_empty() && self.mentions.reading.is_empty() && self.path_offers.is_empty()
    }

    pub(crate) fn handover_clear(&self, cx: &App) -> bool {
        self.draft(cx).is_empty() && self.files.is_empty() && self.editing.is_none()
            && self.handover_source_ready()
            && self.bar_words().is_none() && self.stash.is_none()
    }

    /// Inline addresses in the reviewed message are now content. A refusal leaves
    /// this same draft in the destination, where Return should retry it locally.
    pub(crate) fn stage_handover(&mut self, words: &str, paths: &[String], cx: &App) -> bool {
        if !self.handover_matches(words, paths, cx) {
            return false;
        }
        self.handover_words = words.contains('@').then(|| words.to_owned());
        true
    }

    pub(crate) fn handover_matches(&self, words: &str, paths: &[String], cx: &App) -> bool {
        let draft = self.draft(cx);
        let projected = self.said_now(&draft, cx);
        self.editing.is_none() && self.handover_source_ready()
            && self.bar_words().is_none() && self.stash.is_none()
            && crate::assistants::mentions::review::complete(paths, &projected.files, &projected.text, words)
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[gpui_kit::test]
fn refused_inline_handover_retries_in_place_until_the_person_edits(cx: &mut gpui_kit::TestAppContext) {
    let (_guard, handle, _terminal, view) = super::window_tests::chat_window(cx, false, Vec::new());
    let offered = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = offered.clone();
    view.update(cx, |chat, _| chat.set_assistants_source(std::rc::Rc::new(move |name, _| {
        seen.borrow_mut().push(name.to_owned());
        Vec::new()
    })));
    cx.update_window(handle, |_, window, cx| view.update(cx, |chat, cx| {
        let words = "compare @Lyra with @Finch again ";
        chat.add_text_apart(words, window, cx);
        assert!(!chat.stage_handover(words, &["missing.bin".into()], cx));
        assert!(chat.stage_handover(words, &[], cx));
        offered.borrow_mut().clear();
        chat.send_reviewed(window, cx);
        assert_eq!(chat.draft(cx), words);
        chat.send(window, cx);
        assert_eq!(chat.draft(cx), words);
        assert!(chat.assistant_rows("", cx).is_empty());
        assert!(offered.borrow().is_empty());
        chat.add_text("@Ibis ", window, cx);
        offered.borrow_mut().clear();
        assert!(!chat.review_mentions(window, cx));
        assert!(offered.borrow().iter().any(|name| name == "Ibis"));
    })).unwrap();
}
