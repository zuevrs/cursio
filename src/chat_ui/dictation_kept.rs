//! The words of a dictation that could not go where the talk began, kept over the field of the Thread they were said for (`dictation_seat.rs`).
//!
//! One quiet line stands nearest the field, where the listening strip stood: the microphone, the words as they were recognized (a send word and all), `Dismiss` and `Insert`. Nothing in it
//! sends: `Insert` puts the words into the field at the caret (after what is selected: nothing is written over), as ONE step of undo, and `Dismiss` lets them go. The keyboard has both: Tab inserts and Escape dismisses,
//! while the keyboard is in the field and no letters of an input method are marked in it (those keys are the method's then). The words stay here until one of the two is pressed, in this
//! Thread and no other, whatever the person does in the meantime; a second phrase that is kept is added to the first, so that nothing that was said is lost to the one after it.

use super::foot_card::{FootCard, Sign, Way};
use super::*;

impl ChatView {
    /// The line over the field while words are kept, or nothing.
    pub(super) fn dictation_kept_strip(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        // The names of one frame: a line that is gone leaves none of them.
        for name in ["chat-dictation-kept", "chat-dictation-kept-words", "chat-dictation-kept-insert", "chat-dictation-kept-dismiss"] {
            crate::probe::forget_exact(name);
        }
        let words = self.dictation_kept.as_ref()?;
        // The family's one card (`foot_card.rs`): the microphone, the words as the sentence of the line, and the two words that do something, `Insert` the main one.
        let card = FootCard::new(self.theme, "chat-dictation-kept", Sign::Mic, words.clone())
            .one_line()
            .title_also_named("chat-dictation-kept-words")
            .ways([
                Way::new("chat-dictation-kept-dismiss", tr!("Dismiss"), cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.dismiss_kept_dictation(cx);
                })),
                Way::new("chat-dictation-kept-insert", tr!("Insert"), cx.listener(|this, _: &ClickEvent, window, cx| this.insert_kept_dictation(window, cx))).main(),
            ])
            .width(self.foot_width());
        Some(card.element())
    }

    /// Whether words are kept over the field, for the places that make room for the listening strip.
    pub(super) fn dictation_is_kept(&self) -> bool {
        self.dictation_kept.is_some()
    }

    /// `Insert`: the kept words go into the field at the caret (after what is selected, which is left as it is), with a space after them for what is written next (and one before them where a word
    /// stands just before the caret), as ONE step of undo, and the keyboard is in the field after them. Nothing is sent. Not while the input method has letters marked in the field: the words wait for the end of the composition.
    pub(crate) fn insert_kept_dictation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dictation_kept.is_none() || self.composer.update(cx, |input, cx| input.marked_text_range(window, cx)).is_some() {
            return;
        }
        let Some(words) = self.dictation_kept.take() else { return };
        // A space before them where a word stands just before the caret, so that they do not run into it.
        let lead = {
            let field = self.composer.read(cx);
            let (draft, at) = (field.value(), field.cursor());
            if draft.get(..at).and_then(|before| before.chars().next_back()).is_some_and(|last| !last.is_whitespace()) { " " } else { "" }
        };
        self.composer.update(cx, |input, cx| input.insert(format!("{lead}{words} "), window, cx));
        self.empty = self.composer.read(cx).value().trim().is_empty();
        self.draft_edited = true;
        self.draft_save_now(cx);
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// `Dismiss`: the kept words are let go. Whether there were some.
    pub(crate) fn dismiss_kept_dictation(&mut self, cx: &mut Context<Self>) -> bool {
        let had = self.dictation_kept.take().is_some();
        if had {
            cx.notify();
        }
        had
    }

    /// Tab with the keyboard in the field inserts the kept words, ahead of the prediction that Tab takes (`take_suggestion`): what the person said is what they asked for. Whether it did.
    pub(super) fn insert_kept_by_key(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.dictation_kept.is_none() || !self.focus.contains_focused(window, cx) || self.composing.get() {
            return false;
        }
        self.insert_kept_dictation(window, cx);
        self.dictation_kept.is_none()
    }

    /// Escape lets the kept words go, wherever the keyboard is in the Thread but not in the middle of a composition. Whether it did: with none kept it is what it always was.
    pub(super) fn dismiss_kept_by_key(&mut self, cx: &mut Context<Self>) -> bool {
        !self.composing.get() && self.dismiss_kept_dictation(cx)
    }
}

#[cfg(all(test, feature = "offscreen"))]
impl ChatView {
    /// The words that are kept over the field, for the tests of the window.
    pub(crate) fn kept_dictation_for_test(&self) -> Option<String> {
        self.dictation_kept.clone()
    }
}
