//! The words of an answer that a question took with it when it went (b2079, N24): the agent took the question back, the turn ended or it was
//! answered somewhere else while the person was still writing. The card goes, and the field that held the words is wiped for the next card;
//! what was written is kept here and shown as ONE quiet line over the Thread's field, `Question gone, answer kept`,
//! with `Restore answer` (the words go into the field, as a quote does, the files that were attached to the card go on the field's own, and nothing is sent) and `Dismiss`
//! (they are let go).
//!
//! What is kept is only what a person wrote and attached and did not give: never a secret (it is not kept anywhere but the agent), never words that were sent
//! as an answer, and never after the person's own Stop (they ended it: nothing went away from under them). The line is as old as the
//! person's last message: one that is sent after it takes it away, and a card of another question that stands over the field hides it until
//! that one is done.

use super::*;
use crate::chat_ui::foot_card::{FootCard, Sign, Way};

/// What the strip holds.
pub(in crate::chat_ui) struct Lost {
    /// The words, as they were written: none where only files were attached.
    words: String,
    /// The files that were attached to the card, where they are, in the order they were attached.
    files: Vec<String>,
    /// How many messages the person had sent when the question went: a line is old once there are more.
    sent: usize,
}

/// Whether the question that a card stood at (`was`) went from under the person's hands: the card is gone now, or it is the card of another ask, or of an ask that the program put
/// in its place with the same number and the same place of its set and other words. The pager moving the card to another question of the same ask is no going.
pub(super) fn went_away(was: Option<Place>, now: Option<Place>) -> bool {
    match (was, now) {
        (Some((was, was_at, was_key)), Some((now, now_at, now_key))) => was != now || (was_at == now_at && was_key != now_key),
        (Some(_), None) => true,
        _ => false,
    }
}

/// The words and the files to give back, when there are some: what was written in the field of the card, as it was, with no blanks round it, and the files that were attached to it. An answer
/// that was only files is an answer too. Nothing for a line that hides what is typed (`secret`), for an answer that was given (`answered`: the person's own press or Return, the board's, a
/// banner's) and for a question that the person stopped (`stopped`).
pub(super) fn to_keep(written: &str, files: &[String], secret: bool, answered: bool, stopped: bool) -> Option<(String, Vec<String>)> {
    if secret || answered || stopped {
        return None;
    }
    let words = written.trim();
    (!words.is_empty() || !files.is_empty()).then(|| (words.to_string(), files.to_vec()))
}

impl ChatView {
    /// The question that stood at the place `was` is gone and its card has the field and its files still: what is written in it and attached to it is kept for the line, when there is
    /// some and it may be.
    pub(super) fn lost_keep(&mut self, was: Option<Place>, now: Option<Place>, cx: &mut Context<Self>) {
        if !went_away(was, now) {
            return;
        }
        let field = self.ask.field.read(cx);
        let Some((words, files)) = to_keep(field.text(), &self.ask.files.paths(), field.secret, self.ask.draft.sent, self.stop_stands(cx)) else { return };
        let sent = self.sent_messages(cx);
        self.ask.lost = Some(Lost { words, files, sent });
    }

    /// How many messages the person has sent in this Thread (the ones that went, not the ones that wait).
    fn sent_messages(&self, cx: &App) -> usize {
        self.terminal.read(cx).chat().map_or(0, |log| log.items.sent_users())
    }

    /// The line over the field, for this frame: a mark, the sentence, and the two words that do something. Nothing while a card of a question stands over the field (the
    /// line waits), once the person has sent another message, or when nothing is kept.
    pub(in crate::chat_ui) fn lost_strip(&mut self, asking: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        forget_named("chat-ask-lost");
        let sent = self.sent_messages(cx);
        if self.ask.lost.as_ref().is_some_and(|lost| sent > lost.sent) {
            self.ask.lost = None;
        }
        if asking || self.ask.lost.is_none() {
            return None;
        }
        // The family's one card (`foot_card.rs`): a warning, the one clause that says what happened, and the two words that do something, `Restore answer` the main one.
        let card = FootCard::new(self.theme, "chat-ask-lost", Sign::Warn, tr!("Question gone, answer kept"))
            .ways([
                Way::new("chat-ask-lost-dismiss", tr!("Dismiss"), cx.listener(|this, _: &ClickEvent, _, cx| this.lost_dismiss(cx))),
                Way::new("chat-ask-lost-restore", tr!("Restore answer"), cx.listener(|this, _: &ClickEvent, window, cx| this.lost_restore(window, cx))).main(),
            ])
            .width(self.foot_width());
        Some(card.element())
    }

    /// `Restore answer`: the words are put at the end of the field (a blank line stands between them and what is written there already) with the keyboard after
    /// them, and the files are attached to the field as a drop would attach them (a file that is gone since, or too big, is told in the Thread's own words). Nothing is sent,
    /// and the line goes.
    fn lost_restore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(lost) = self.ask.lost.take() else { return };
        if !lost.words.is_empty() {
            self.add_text(&lost.words, window, cx);
        }
        if !lost.files.is_empty() {
            let paths: Vec<std::path::PathBuf> = lost.files.iter().map(std::path::PathBuf::from).collect();
            self.attach(&paths, cx);
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// `Dismiss`: the words are let go.
    fn lost_dismiss(&mut self, cx: &mut Context<Self>) {
        if self.ask.lost.take().is_some() {
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_went_when_its_card_is_gone_or_is_another_asks_and_not_when_the_pager_moved() {
        // (Mended to the new fact, b4023: a place says what the ask says too, its third number; a question of a set has other words at each place of it.)
        assert!(went_away(Some((7, 0, 5)), None), "the card is gone");
        assert!(went_away(Some((7, 2, 5)), Some((8, 0, 5))), "another ask came in its place");
        assert!(!went_away(Some((7, 0, 5)), Some((7, 1, 6))), "the pager moved to another question of the same ask");
        assert!(went_away(Some((7, 0, 5)), Some((7, 0, 6))), "the program asked something else under the same number and at the same place");
        assert!(!went_away(Some((7, 0, 5)), Some((7, 0, 5))), "the same ask told again");
        assert!(!went_away(None, Some((7, 0, 5))), "a card that came is no card that went");
        assert!(!went_away(None, None));
    }

    fn words_alone(written: &str, secret: bool, answered: bool, stopped: bool) -> Option<String> {
        to_keep(written, &[], secret, answered, stopped).map(|(words, _)| words)
    }

    #[test]
    fn words_are_kept_when_there_are_some_and_not_when_they_were_a_secret_were_given_or_were_stopped() {
        assert_eq!(words_alone("fast enough for us", false, false, false).as_deref(), Some("fast enough for us"));
        assert_eq!(words_alone("  padded \n", false, false, false).as_deref(), Some("padded"), "no blanks round them");
        assert_eq!(words_alone("", false, false, false), None, "nothing was written");
        assert_eq!(words_alone(" \n\t", false, false, false), None, "blanks are no words");
        assert_eq!(words_alone("hunter2", true, false, false), None, "a secret is never kept");
        assert_eq!(words_alone("the answer", false, true, false), None, "it was given");
        assert_eq!(words_alone("the answer", false, false, true), None, "the person stopped it");
    }

    #[test]
    fn files_are_kept_with_the_words_and_alone_and_by_the_same_rules() {
        let files = vec!["/tmp/a.png".to_string(), "/tmp/b.png".to_string()];
        assert_eq!(to_keep("these two", &files, false, false, false), Some(("these two".to_string(), files.clone())), "words and files, in the order they were attached");
        assert_eq!(to_keep(" \n", &files, false, false, false), Some((String::new(), files.clone())), "files alone are an answer");
        assert_eq!(to_keep("", &[], false, false, false), None, "no words and no files");
        assert_eq!(to_keep("these two", &files, false, true, false), None, "they were given");
        assert_eq!(to_keep("these two", &files, false, false, true), None, "the person stopped it");
        assert_eq!(to_keep("", &files, true, false, false), None, "a card that hides what is typed keeps nothing");
    }
}
