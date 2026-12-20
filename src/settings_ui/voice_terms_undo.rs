//! What the block of corrected words holds of a change that went to the writer and has not been answered, and of the way back from the one before.
//!
//! The block says that a change was made, and offers `Undo` for it, once the file has taken it (`SettingsView::saved`), and not when the press is made. A write that is refused leaves the line open on the
//! entry as the file has it, the two fields as they were typed and the way back from the last change that did go through, so that the same press asks for the same change again and `Undo` still puts back
//! what it was shown to. An `Undo` is used up when the file has taken it, and not before. Nothing here knows of a window, so the rule is held by tests that need none.

use crate::config::voice_terms::{TermEdit, VoiceTerm};

/// The way back from the last change that was written here.
pub(super) struct Undo {
    /// What the change was, in the words of the line over the list.
    pub(super) said: String,
    /// The change that puts the list back.
    back: TermEdit,
}

/// A change that was asked of the writer and is not answered yet, with the block as it is once the writer has taken it.
struct Pending {
    asked: TermEdit,
    open: Option<VoiceTerm>,
    undo: Option<Undo>,
}

/// What the block holds besides its fields.
#[derive(Default)]
pub(super) struct Held {
    /// The entry whose line is open, as the file has it.
    pub(super) open: Option<VoiceTerm>,
    /// The way back from the last change that was written.
    pub(super) undo: Option<Undo>,
    pending: Option<Pending>,
}

impl Held {
    /// `Use`: the entry that says `was` is asked to say `now`, which `said` tells in the words of the line over the list. Nothing of it is held until it is written. Whether it is written is
    /// told by `written` and `refused`; the change that is asked is what is returned.
    pub(super) fn change(&mut self, was: VoiceTerm, now: VoiceTerm, said: String) -> TermEdit {
        self.ask(TermEdit::Replace { was, now: now.clone() }, Some(now), Some(said))
    }

    /// `Remove`: the entry is asked to be taken out, and the line is shut once it is.
    pub(super) fn take_out(&mut self, term: VoiceTerm, said: String) -> TermEdit {
        self.ask(TermEdit::Remove(term), None, Some(said))
    }

    /// `Undo`: the change that puts the list back as it was before the last change that was written, or none where there is none. The way back stays until the file has taken it.
    pub(super) fn put_back(&mut self) -> Option<TermEdit> {
        let back = self.undo.as_ref()?.back.clone();
        Some(self.ask(back, None, None))
    }

    /// A change is on its way to the writer, with what the block holds once the writer has taken it. One that was asked before and was not answered is not waited for any more.
    fn ask(&mut self, asked: TermEdit, open: Option<VoiceTerm>, said: Option<String>) -> TermEdit {
        let undo = said.map(|said| Undo { said, back: asked.undone() });
        self.pending = Some(Pending { asked: asked.clone(), open, undo });
        asked
    }

    /// The writer took these changes: if one of them is what was asked, the block is as it was to be, and this says so. Changes that are not what was asked leave the wait where it is.
    pub(super) fn written<'a>(&mut self, changes: impl IntoIterator<Item = &'a TermEdit>) -> bool {
        let Some(pending) = self.pending.take() else { return false };
        if !changes.into_iter().any(|change| *change == pending.asked) {
            self.pending = Some(pending);
            return false;
        }
        self.open = pending.open;
        self.undo = pending.undo;
        true
    }

    /// The writer refused: the line, the entry and the way back stay as they were.
    pub(super) fn refused(&mut self) {
        self.pending = None;
    }

    /// Whether a change was asked of the writer and is not answered.
    #[cfg(test)]
    pub(super) fn waits(&self) -> bool {
        self.pending.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn term(heard: &str, text: &str) -> VoiceTerm {
        VoiceTerm { heard: heard.into(), text: text.into(), project: None, machine: None }
    }

    /// A block with the line of `a` open and a way back from an earlier change that was written (`z` made `Z`).
    fn after_a_change() -> Held {
        let mut held = Held { open: Some(term("z", "z")), ..Held::default() };
        let earlier = held.change(term("z", "z"), term("z", "Z"), "Changed to Z for z".into());
        assert!(held.written([&earlier]));
        held.open = Some(term("a", "A"));
        held
    }

    fn way_back(held: &Held) -> Option<(&str, &TermEdit)> {
        held.undo.as_ref().map(|undo| (undo.said.as_str(), &undo.back))
    }

    #[test]
    fn a_change_is_held_only_once_the_writer_has_taken_it_and_then_it_has_a_way_back() {
        let mut held = Held { open: Some(term("a", "A")), ..Held::default() };
        let asked = held.change(term("a", "A"), term("a", "B"), "Changed to B for a".into());
        assert_eq!(asked, TermEdit::Replace { was: term("a", "A"), now: term("a", "B") });
        assert!(held.waits());
        assert_eq!((held.open.clone(), way_back(&held)), (Some(term("a", "A")), None), "nothing of it is held while the writer has not answered");
        assert!(held.written([&asked]));
        assert!(!held.waits());
        assert_eq!(held.open, Some(term("a", "B")), "the line is open on the entry as it is written now");
        assert_eq!(way_back(&held), Some(("Changed to B for a", &TermEdit::Replace { was: term("a", "B"), now: term("a", "A") })));
    }

    #[test]
    fn a_change_that_the_writer_refused_leaves_the_entry_and_the_way_back_from_the_change_before_and_the_same_press_asks_again() {
        let mut held = after_a_change();
        let before = way_back(&held).map(|(said, back)| (said.to_string(), back.clone()));
        let asked = held.change(term("a", "A"), term("a", "B"), "Changed to B for a".into());
        held.refused();
        assert!(!held.waits());
        assert_eq!(held.open, Some(term("a", "A")), "the line stays open on the entry as the file has it");
        assert_eq!(way_back(&held).map(|(said, back)| (said.to_string(), back.clone())), before, "the way back from the change before is the way back still");
        // The press that is made again asks for the very same change, and the writer taking it once makes it held once.
        let again = held.change(term("a", "A"), term("a", "B"), "Changed to B for a".into());
        assert_eq!(again, asked);
        assert!(held.written([&again]));
        assert!(!held.written([&again]), "an answer that comes twice is not another change");
        assert_eq!(held.open, Some(term("a", "B")));
        assert_eq!(way_back(&held).map(|(said, _)| said), Some("Changed to B for a"));
    }

    #[test]
    fn a_removal_that_the_writer_refused_leaves_the_line_open_and_the_way_back_and_when_it_is_written_the_line_shuts_and_undo_adds_the_entry() {
        let mut held = after_a_change();
        let before = way_back(&held).map(|(said, back)| (said.to_string(), back.clone()));
        let asked = held.take_out(term("a", "A"), "Took out A for a".into());
        assert_eq!(asked, TermEdit::Remove(term("a", "A")));
        assert_eq!(held.open, Some(term("a", "A")), "the line is not shut for an entry that is not taken out");
        held.refused();
        assert_eq!(held.open, Some(term("a", "A")));
        assert_eq!(way_back(&held).map(|(said, back)| (said.to_string(), back.clone())), before);
        let again = held.take_out(term("a", "A"), "Took out A for a".into());
        assert!(held.written([&again]));
        assert_eq!(held.open, None);
        assert_eq!(way_back(&held), Some(("Took out A for a", &TermEdit::Add(term("a", "A")))));
    }

    #[test]
    fn an_undo_that_the_writer_refused_is_not_used_up_and_the_same_press_asks_for_the_same_change_until_it_is_written() {
        let mut held = after_a_change();
        let back = way_back(&held).map(|(_, back)| back.clone()).expect("a way back");
        assert_eq!(held.put_back(), Some(back.clone()));
        assert_eq!(way_back(&held).map(|(said, _)| said), Some("Changed to Z for z"), "it stands while it waits");
        held.refused();
        assert_eq!(way_back(&held).map(|(said, _)| said), Some("Changed to Z for z"), "and when the writer refused");
        assert_eq!(held.open, Some(term("a", "A")), "the line that was open is the line that is open");
        assert_eq!(held.put_back(), Some(back.clone()), "the same press asks for the same change");
        assert!(held.written([&back]));
        assert_eq!((held.open.clone(), way_back(&held)), (None, None), "it is used up once the file has taken it, and the line that was open is shut");
        assert_eq!(held.put_back(), None, "with nothing to put back nothing is asked");
        assert!(!held.waits());
    }

    #[test]
    fn what_the_writer_took_that_is_not_what_was_asked_leaves_the_wait_and_what_was_held() {
        let mut held = after_a_change();
        let asked = held.take_out(term("a", "A"), "Took out A for a".into());
        let other = TermEdit::Remove(term("b", "B"));
        assert!(!held.written([&other]));
        assert!(held.waits());
        assert_eq!(held.open, Some(term("a", "A")));
        assert!(held.written([&other, &asked]), "one of several that were written is what was asked");
        assert_eq!(held.open, None);
    }

    #[test]
    fn a_change_asked_while_another_waits_is_the_one_that_is_waited_for_and_an_answer_with_nothing_asked_changes_nothing() {
        let mut held = Held::default();
        assert!(!held.written([&TermEdit::Add(term("a", "A"))]), "nothing was asked");
        held.refused();
        held.open = Some(term("a", "A"));
        let first = held.take_out(term("a", "A"), "Took out A for a".into());
        let second = held.change(term("a", "A"), term("a", "B"), "Changed to B for a".into());
        assert!(!held.written([&first]), "the first is not waited for any more");
        assert!(held.written([&second]));
        assert_eq!(held.open, Some(term("a", "B")));
    }
}
