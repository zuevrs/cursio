//! What the block of corrected words holds of a change that went to the writer and has not been answered, and of the way back from the one before.
//!
//! The block says that a change was made, and offers `Undo` for it, once the file has taken it (`SettingsView::saved`), and not when the press is made. A write that is refused leaves the line open on the
//! entry as the file has it, the two fields as they were typed and the way back from the last change that did go through, so that the same press asks for the same change again and `Undo` still puts back
//! what it was shown to. An `Undo` is used up when the file has taken it, and not before.
//!
//! An `Undo` is also weighed against the file as it is now, before the writer is asked (`Held::put_back`): the writer finds an entry by its words and its place and writes over whatever words it says
//! to type, so a way back that was made right by the file as the change left it would put the old words over what another hand or another window wrote for the same words since. Where the file says
//! something else for them (or, where the change moved the entry to other words heard, for the words that it goes back to), the way back is not taken and the words heard are told for the note; the
//! file, the line and the way back stay as they are. Nothing here knows of a window, so the rule is held by tests that need none.

use crate::config::voice_terms::{TermEdit, VoiceTerm, same_place, same_words};

/// The way back from the last change that was written here.
pub(super) struct Undo {
    /// What the change was, in the words of the line over the list.
    pub(super) said: String,
    /// The change that puts the list back.
    back: TermEdit,
}

impl Undo {
    /// The words heard of the entry that another hand has written since, where the file does not say what the change left and the way back would write over it: other words to type for the entry that the
    /// change wrote, or the entry taken away, or (where the change moved the entry to other words heard) other words to type for the words that it goes back to. None where the way back may be asked of the
    /// writer: the entry as it was written, or, for an entry that was taken out, none, or the very same one (which the writer holds, so that nothing is lost).
    fn moved(&self, in_file: &[VoiceTerm]) -> Option<&str> {
        let there = |term: &VoiceTerm| in_file.iter().find(|one| same_words(one, term) && same_place(one, term));
        match &self.back {
            TermEdit::Replace { was, now } => {
                if !there(was).is_some_and(|one| one.text == was.text) {
                    return Some(was.heard.as_str());
                }
                let elsewhere = !(same_words(now, was) && same_place(now, was));
                (elsewhere && there(now).is_some_and(|one| one.text != now.text)).then_some(now.heard.as_str())
            }
            TermEdit::Add(term) | TermEdit::Remove(term) => there(term).filter(|one| one.text != term.text).map(|_| term.heard.as_str()),
        }
    }
}

/// What the press of `Undo` comes to.
#[derive(Debug, PartialEq)]
pub(super) enum Back {
    /// Nothing was changed here that can be put back.
    Nothing,
    /// The change that puts the list back, to be asked of the writer.
    Ask(TermEdit),
    /// The file says something else for these words (the words heard) than the change left: another hand wrote it since. Nothing is asked, and the way back stays.
    Moved(String),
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
    pub(super) fn add(&mut self, term: VoiceTerm, said: String) -> TermEdit {
        self.ask(TermEdit::Add(term.clone()), Some(term), Some(said))
    }

    /// `Use`: the entry that says `was` is asked to say `now`, which `said` tells in the words of the line over the list. Nothing of it is held until it is written. Whether it is written is
    /// told by `written` and `refused`; the change that is asked is what is returned.
    pub(super) fn change(&mut self, was: VoiceTerm, now: VoiceTerm, said: String) -> TermEdit {
        self.ask(TermEdit::Replace { was, now: now.clone() }, Some(now), Some(said))
    }

    /// `Remove`: the entry is asked to be taken out, and the line is shut once it is.
    pub(super) fn take_out(&mut self, term: VoiceTerm, said: String) -> TermEdit {
        self.ask(TermEdit::Remove(term), None, Some(said))
    }

    /// `Undo`: the change that puts the list back as it was before the last change that was written. `in_file` are the entries of the file as it is now, as the reader keeps them (none where the file cannot
    /// be read: the writer is asked then, and says why it cannot be written). A way back that would write over what another hand wrote for those words since is not taken: nothing is asked and nothing
    /// here changes. The way back stays until the file has taken it.
    pub(super) fn put_back(&mut self, in_file: Option<&[VoiceTerm]>) -> Back {
        let Some(undo) = &self.undo else { return Back::Nothing };
        if let Some(heard) = in_file.and_then(|in_file| undo.moved(in_file)) {
            return Back::Moved(heard.to_string());
        }
        let back = undo.back.clone();
        Back::Ask(self.ask(back, None, None))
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
        // Mended to the new fact: an Undo is weighed against the file, which here says what the earlier change left.
        let file = [term("z", "Z")];
        assert_eq!(held.put_back(Some(&file)), Back::Ask(back.clone()));
        assert_eq!(way_back(&held).map(|(said, _)| said), Some("Changed to Z for z"), "it stands while it waits");
        held.refused();
        assert_eq!(way_back(&held).map(|(said, _)| said), Some("Changed to Z for z"), "and when the writer refused");
        assert_eq!(held.open, Some(term("a", "A")), "the line that was open is the line that is open");
        assert_eq!(held.put_back(Some(&file)), Back::Ask(back.clone()), "the same press asks for the same change");
        assert!(held.written([&back]));
        assert_eq!((held.open.clone(), way_back(&held)), (None, None), "it is used up once the file has taken it, and the line that was open is shut");
        assert_eq!(held.put_back(Some(&file)), Back::Nothing, "with nothing to put back nothing is asked");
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

    #[test]
    fn an_undo_is_asked_where_the_file_says_what_the_change_left_and_entries_of_other_words_or_places_are_no_hindrance() {
        let mut held = after_a_change();
        let in_a_project = VoiceTerm { project: Some("/p".into()), ..term("z", "Q") };
        let file = [term("a", "A"), in_a_project, term("z", "Z"), term("b", "B")];
        assert_eq!(held.put_back(Some(&file)), Back::Ask(TermEdit::Replace { was: term("z", "Z"), now: term("z", "z") }));
        assert!(held.waits());
        assert!(way_back(&held).is_some(), "it stands until the file has taken it");
        // The words that are told apart by case and spacing only are the same words.
        held.refused();
        assert!(matches!(held.put_back(Some(&[term("Z ", "Z")])), Back::Ask(_)));
    }

    #[test]
    fn an_undo_is_not_asked_where_another_hand_wrote_other_words_for_the_same_words_and_place_or_took_the_entry_away() {
        let mut held = after_a_change();
        let before = way_back(&held).map(|(said, back)| (said.to_string(), back.clone()));
        for file in [vec![term("z", "mine")], vec![], vec![term("a", "A"), term("b", "B")]] {
            assert_eq!(held.put_back(Some(&file)), Back::Moved("z".into()), "{file:?}");
            assert!(!held.waits(), "nothing is asked of the writer");
            assert_eq!(way_back(&held).map(|(said, back)| (said.to_string(), back.clone())), before, "the way back stays");
            assert_eq!(held.open, Some(term("a", "A")), "and so does the line");
        }
        // Once the file says what the change left, the same press asks.
        assert!(matches!(held.put_back(Some(&[term("z", "Z")])), Back::Ask(_)));
    }

    #[test]
    fn the_way_back_of_a_removal_adds_the_entry_where_the_file_has_none_or_the_same_and_not_where_other_words_are_written() {
        let mut held = Held { open: Some(term("a", "A")), ..Held::default() };
        let asked = held.take_out(term("a", "A"), "Took out A for a".into());
        assert!(held.written([&asked]));
        let back = TermEdit::Add(term("a", "A"));
        assert_eq!(held.put_back(Some(&[term("b", "B")])), Back::Ask(back.clone()), "no entry for the words: it is added");
        held.refused();
        assert_eq!(held.put_back(Some(&[term("a", "A")])), Back::Ask(back.clone()), "the very same entry is there: the writer holds it and nothing is lost");
        held.refused();
        assert_eq!(held.put_back(Some(&[term("a", "Other")])), Back::Moved("a".into()), "other words are kept for them: not written over, and not left for the writer to refuse");
        assert!(!held.waits());
        assert!(way_back(&held).is_some());
    }

    #[test]
    fn the_way_back_of_a_change_of_the_words_heard_is_not_taken_either_where_other_words_are_kept_for_the_words_it_goes_back_to() {
        let mut held = Held { open: Some(term("a", "A")), ..Held::default() };
        let asked = held.change(term("a", "A"), term("a b", "A"), "Changed to A for a b".into());
        assert!(held.written([&asked]));
        // The entry moved to other words heard, and another hand wrote other words to type for the first ones.
        assert_eq!(held.put_back(Some(&[term("a b", "A"), term("a", "Other")])), Back::Moved("a".into()));
        assert!(!held.waits(), "nothing is asked of the writer");
        // The same words to type for them are no hindrance: the writer holds it, and the entry that was moved goes.
        assert!(matches!(held.put_back(Some(&[term("a b", "A"), term("a", "A")])), Back::Ask(_)));
        held.refused();
        // The entry that was written is another hand's to change, as before.
        assert_eq!(held.put_back(Some(&[term("a b", "B")])), Back::Moved("a b".into()));
    }

    #[test]
    fn a_file_that_cannot_be_read_is_not_weighed_and_the_writer_is_asked_to_say_why() {
        let mut held = after_a_change();
        assert!(matches!(held.put_back(None), Back::Ask(_)));
        assert!(held.waits());
    }
}

#[cfg(test)]
#[path = "voice_terms_page/add_tests.rs"]
mod add_tests;
