//! The capsule of a question that the agent asks and does not wait for (`Event::Later`; the engine's side is `acp/engine/air_later.rs`, N12 of research105b).
//!
//! It stands at the end of the working line over the field, quiet: `? 2 questions`, and the agent goes on. The field stays free and nothing says that the turn waits
//! (`ChatLog::asked` does not see it, so the live line, the rail and the dot of the tab do not say `Needs you`). A press opens the question as the card of any ask
//! (`Input::OpenLater`: the engine answers with the ask, and the card says that the agent can keep working). The capsule goes when the turn ends or the program begins
//! again (`ChatLog::apply`) and when the agent takes the question back.

use super::*;

/// What the capsule says: that questions wait, and how many.
pub(super) fn words(count: usize) -> String {
    format!("? {}", tr_n!(count.max(1), "{n} question", "{n} questions"))
}

impl ChatView {
    /// The capsule for the questions that wait (`chat-later`): one for all of them, and a press opens the first. None where none waits.
    pub(super) fn later_capsule(&self, log: &chat::ChatLog, view: WeakEntity<ChatView>) -> Option<AnyElement> {
        let ask = log.later.first()?.0;
        let count: usize = log.later.iter().map(|(_, count, _)| (*count).max(1)).sum();
        // The size of the pill that it stands in, and of the words in it (`edge`).
        let button = widgets::button("chat-later", words(count), widgets::Kind::Quiet, self.theme)
            .h(px(CHIP))
            .px(px(S2))
            .text_size(px(META))
            .on_click(move |_: &ClickEvent, _, cx| {
                view.update(cx, |this, cx| this.open_later(ask, cx)).ok();
            });
        Some(named(button, || "chat-later".to_string()).into_any_element())
    }

    /// A press on the capsule: the question becomes the card of an ask, which the engine tells with the ask (`Event::Ask`).
    pub(super) fn open_later(&mut self, ask: u64, cx: &mut Context<Self>) {
        self.tell(&chat::Input::OpenLater { ask }, cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::words;

    #[test]
    fn the_capsule_counts_the_questions_and_a_capsule_that_stands_holds_at_least_one() {
        assert_eq!(words(1), "? 1 question");
        assert_eq!(words(2), "? 2 questions");
        assert_eq!(words(0), "? 1 question");
    }
}
