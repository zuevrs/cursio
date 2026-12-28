//! The words of an answer that a question took with it when it went (b2079, N24): the agent took the question back, the turn ended or it was
//! answered somewhere else while the person was still writing. The card goes, and the field that held the words is wiped for the next card;
//! what was written is kept here and shown as ONE quiet line over the Thread's field, `Question gone, answer kept`,
//! with `Restore answer` (the words go into the field, as a quote does, the files that were attached to the card go on the field's own, and nothing is sent) and `Dismiss`
//! (they are let go). The line lets go of the answer only once the field holds it: a file whose folder does not answer, or more files than the field has room for, turn the press away
//! with nothing changed, and the press after the folder is back (or room is made) brings the words once and every file.
//!
//! What is kept is only what a person wrote and attached and did not give: never a secret (it is not kept anywhere but the agent), never words that were sent
//! as an answer, and never after the person's own Stop (they ended it: nothing went away from under them). The line is as old as the
//! person's last message: one that is sent after it takes it away, and a card of another question that stands over the field hides it until
//! that one is done.

use super::*;
use crate::chat_ui::foot_card::{FootCard, Sign, Way};

/// What the strip holds.
#[derive(Clone)]
pub(in crate::chat_ui) struct Lost {
    /// The words, as they were written: none where only files were attached.
    words: String,
    /// The files that were attached to the card, where they are, in the order they were attached.
    files: Vec<String>,
    /// How many messages the person had sent when the question went: a line is old once there are more.
    sent: usize,
    place: Place,
    pending: bool,
    revision: Rc<()>,
    earlier: Vec<HeldAnswer>,
}

#[derive(Clone)]
struct HeldAnswer {
    words: String,
    files: Vec<String>,
    place: Place,
    pending: bool,
    sent: usize,
}

impl Lost {
    fn keep(old: Option<Self>, place: Place, words: String, files: Vec<String>, sent: usize) -> Self {
        let mut earlier = Vec::new();
        if let Some(old) = old.filter(|old| old.sent >= sent) {
            earlier = old.earlier;
            if old.place != place || old.words != words || old.files != files {
                earlier.push(HeldAnswer { words: old.words, files: old.files, place: old.place, pending: old.pending, sent: old.sent });
            }
        }
        Self { words, files, place, sent, pending: false, revision: Rc::new(()), earlier }
    }

    fn advance(mut self, left: Vec<String>) -> Option<Self> {
        self.revision = Rc::new(());
        if left.is_empty() {
            let previous = self.earlier.pop()?;
            self.words = previous.words;
            self.files = previous.files;
            self.place = previous.place;
            self.sent = previous.sent;
            self.pending = previous.pending;
        } else {
            self.words.clear();
            self.files = left;
        }
        Some(self)
    }

    fn owns(&self, revision: &Rc<()>) -> bool {
        Rc::ptr_eq(&self.revision, revision)
    }
}

#[cfg(test)]
impl Lost {
    /// What the line holds now: the words, and the files in the order they were attached.
    pub(in crate::chat_ui) fn held(&self) -> (&str, &[String]) {
        (&self.words, &self.files)
    }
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

/// Whether the folder of a file does not answer now (`metadata_in_time`): the file is neither known to be there nor known to be gone, which is no reason to let go of it.
fn is_silent(path: &str) -> bool {
    crate::chat_ui::metadata_in_time(std::path::Path::new(path)).is_err_and(|error| error.kind() == std::io::ErrorKind::TimedOut)
}

fn answer_for(items: &[Item], place: Place) -> Option<&chat::Answer> {
    items.iter().rev().find_map(|item| match item {
        Item::Ask(ask) if ask.id == place.0 => Some(ask),
        _ => None,
    }).filter(|ask| place_of(ask) == place)?.answer.as_ref()
}

impl ChatView {
    // A replay can arrive after the card has already gone. Consult the latest
    // occurrence only, including when a new adapter recycled an ask number.
    fn lost_confirmed(&self, lost: &Lost, cx: &App) -> bool {
        lost.pending && self.terminal.read(cx).chat().is_some_and(|log| {
            *log.items.memo_for("lost-answer-confirmed", lost.place, |items| {
                answer_for(items, lost.place).is_some_and(|answer| answer.ok)
            })
        })
    }

    /// The question that stood at the place `was` is gone and its card has the field and its files still: what is written in it and attached to it is kept for the line, when there is
    /// some and it may be.
    pub(super) fn lost_keep(&mut self, was: Option<Place>, now: Option<Place>, cx: &mut Context<Self>) {
        if !went_away(was, now) {
            return;
        }
        let Some(place) = was else { return };
        let field = self.ask.field.read(cx);
        // A successful write to the link isn't an acknowledgement. After
        // a disconnect keep the draft until the matching answer arrives.
        let terminal = self.terminal.read(cx);
        let receipt = terminal.chat().and_then(|log| answer_for(&log.items, place));
        let answered = match receipt {
            Some(answer) => answer.ok && (self.ask.draft.sent || answer.label.as_deref() == Some(field.text().trim())),
            None => false,
        };
        let Some((words, files)) = to_keep(field.text(), &self.ask.files.paths(), field.secret, answered, self.stop_stands(cx)) else { return };
        let sent = self.sent_messages(cx);
        let mut lost = Lost::keep(self.ask.lost.take(), place, words, files, sent);
        lost.pending = self.ask.draft.sent && receipt.is_none();
        self.ask.lost = Some(lost);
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
        while self.ask.lost.as_ref().is_some_and(|lost| self.lost_confirmed(lost, cx)) {
            self.ask.lost = self.ask.lost.take().and_then(|lost| lost.advance(Vec::new()));
        }
        if asking || self.ask.lost.is_none() {
            return None;
        }
        // The family's one card (`foot_card.rs`): a warning, the one clause that says what happened, and the two words that do something, `Restore answer` the main one.
        let revision = self.ask.lost.as_ref()?.revision.clone();
        let dismiss = revision.clone();
        let card = FootCard::new(self.theme, "chat-ask-lost", Sign::Warn, tr!("Question gone, answer kept"))
            .ways([
                Way::new("chat-ask-lost-dismiss", tr!("Dismiss"), cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if this.lost_current(&dismiss, cx) {
                        this.lost_dismiss(cx);
                    }
                })),
                Way::new("chat-ask-lost-restore", tr!("Restore answer"), cx.listener(move |this, _: &ClickEvent, window, cx| {
                    if this.lost_current(&revision, cx) {
                        this.lost_restore(window, cx);
                    }
                })).main(),
            ])
            .width(self.foot_width());
        Some(card.element())
    }

    fn lost_current(&self, revision: &Rc<()>, cx: &App) -> bool {
        self.ask.lost.as_ref().is_some_and(|lost| lost.owns(revision) && self.sent_messages(cx) <= lost.sent && !self.lost_confirmed(lost, cx))
            && self.ask_now(cx).is_none()
    }

    /// `Restore answer`: the words are put at the end of the field (a blank line stands between them and what is written there already) with the keyboard after
    /// them, and the files are attached to the field as a drop would attach them (a file that is gone since, or too big, is told in the Thread's own words). Nothing is sent,
    /// and the line goes once the field holds the answer, and not before: the line is the only place that still holds the files, and attaching leaves a file out where its folder does not
    /// answer or the field has no room for it. So such a press is turned away before anything changes (`files_turned_away`): the Thread says which file, the field is as it was and the line
    /// keeps the words and every file, to be pressed again when the folder is back or room is made. That press brings all of it, once; one that comes after finds no line.
    pub(in crate::chat_ui) fn lost_restore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(lost) = self.ask.lost.clone() else { return };
        let fresh = self.fresh_files(&lost.files);
        if self.files_turned_away(&fresh, cx) {
            return;
        }
        self.lost_hand_over(lost, window, cx);
    }

    /// The answer that the line holds, put in the field (`lost_restore` asks whether the files can come before it comes here): the words once, the files attached, and the line lets go of what
    /// the field holds. A file that was left out because its folder stopped answering after it was asked about stays on the line, with no words, so that the press after the folder is back brings
    /// that file alone: the words are in the field and are not put there again. A file that is gone, too large or not taken by the agent is told as attaching tells it, and is let go of.
    pub(in crate::chat_ui) fn lost_hand_over(&mut self, lost: Lost, window: &mut Window, cx: &mut Context<Self>) {
        if !self.lost_current(&lost.revision, cx) {
            return;
        }
        if !lost.words.is_empty() {
            self.add_text(&lost.words, window, cx);
        }
        let mut left: Vec<String> = Vec::new();
        if !lost.files.is_empty() {
            let paths: Vec<std::path::PathBuf> = lost.files.iter().map(std::path::PathBuf::from).collect();
            self.attach(&paths, cx);
            left = lost.files.iter().filter(|path| !self.files.iter().any(|file| &file.path == *path) && is_silent(path)).cloned().collect();
        }
        self.ask.lost = lost.advance(left);
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// `Dismiss`: the words are let go.
    fn lost_dismiss(&mut self, cx: &mut Context<Self>) {
        if let Some(lost) = self.ask.lost.take() {
            self.ask.lost = lost.advance(Vec::new());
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

#[cfg(test)]
#[path = "reconnect_tests.rs"]
mod reconnect_tests;
