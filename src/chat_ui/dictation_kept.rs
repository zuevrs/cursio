//! The words of a dictation that could not go where the talk began, kept over the field of the Thread they were said for (`dictation_seat.rs`), and the message that a spoken conversation with the
//! Thread had not sent when it ended (`keep_unsent_words`).
//!
//! One quiet line stands nearest the field, where the listening strip stood: the microphone, the words as they were recognized (a send word and all), `Dismiss` and `Insert`. Nothing in it
//! sends: `Insert` puts the words into the field at the caret (after what is selected: nothing is written over), as ONE step of undo, and `Dismiss` lets them go. The keyboard has both: Tab inserts and Escape dismisses,
//! while the keyboard is in the field and no letters of an input method are marked in it (those keys are the method's then). The words stay here until one of the two is pressed, in this
//! Thread and no other, whatever the person does in the meantime; a second phrase that is kept is added to the first, so that nothing that was said is lost to the one after it. They are held in
//! the window's memory alone: closing their pane or the window, and the restart for an update, would drop them, and each of those asks first (`Workspace::kept_words_in`).

use super::foot_card::{FootCard, Sign, Way};
use super::*;

/// The most letters of the kept words that the line shows: a message that was put together in a call may be a pasted log, and the line is a line. What `Insert` puts in is all of it.
const SHOWN: usize = 240;

/// The kept words as the line says them: on one line, and cut short with dots where they are longer than `SHOWN`.
fn shown(words: &str) -> String {
    let line = words.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= SHOWN {
        return line;
    }
    format!("{}\u{2026}", crate::graphemes::head(&line, SHOWN - 1).trim_end())
}

impl ChatView {
    /// The line over the field while words are kept, or nothing.
    pub(super) fn dictation_kept_strip(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        // The names of one frame: a line that is gone leaves none of them.
        for name in ["chat-dictation-kept", "chat-dictation-kept-words", "chat-dictation-kept-insert", "chat-dictation-kept-dismiss"] {
            crate::probe::forget_exact(name);
        }
        let words = self.dictation_kept.as_ref()?;
        // The family's one card (`foot_card.rs`): the microphone, the words as the sentence of the line, and the two words that do something, `Insert` the main one.
        let card = FootCard::new(self.theme, "chat-dictation-kept", Sign::Mic, shown(words))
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

    /// The words that a spoken conversation with this Thread had not sent when it ended (a message that the person put together in it, or words that the Thread refused) are kept over the field as
    /// the words of a talk that could not be written are, for the person to put in or let go of: the conversation's field is gone with it, and what was typed or pasted there is theirs. What stands in
    /// the field of the Thread is not touched and nothing is sent. Words that were kept before keep their place and these come after them, on a line of their own.
    pub(crate) fn keep_unsent_words(&mut self, words: &str, cx: &mut Context<Self>) {
        // As they were put together: the indent of a pasted block and its line breaks are the person's, and are not trimmed away here.
        if words.trim().is_empty() {
            return;
        }
        match self.dictation_kept.as_mut() {
            Some(kept) => {
                kept.push('\n');
                kept.push_str(words);
            }
            None => self.dictation_kept = Some(words.to_string()),
        }
        cx.notify();
    }

    /// Whether words are kept over the field, for the places that make room for the listening strip.
    pub(super) fn dictation_is_kept(&self) -> bool {
        self.dictation_kept.is_some()
    }

    /// The words that are kept over the field, as the window reads them before a way out that would let them go (`Workspace::kept_words_in`): nothing here inserts, sends or lets go of them.
    pub(crate) fn kept_words(&self) -> Option<&str> {
        self.dictation_kept.as_deref()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_words_of_many_lines_are_said_on_one_and_a_long_one_is_cut_short_with_dots() {
        assert_eq!(shown("first\n    second\n"), "first second");
        let said = shown(&"a line of a pasted log\n".repeat(SHOWN));
        assert!(!said.contains('\n'), "{said:?}");
        assert!(said.ends_with('\u{2026}'), "{said:?}");
        assert!(said.chars().count() <= SHOWN, "{} letters", said.chars().count());
    }
}
