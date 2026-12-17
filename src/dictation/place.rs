//! Where the words of a talk go in a draft, and whether that place is still there when the words come.
//!
//! A talk begins with the keyboard in the field of a Thread and its last words come seconds later, whatever the person has done meanwhile: typed before the place or after it, pasted,
//! moved the caret, undone a step. The field does not say what changed in it, only what it holds, so each look at the draft is compared with the one before. What the two have in
//! common at the front and at the end did not change, and the rest is the one edit; the place is carried over it when the edit lies wholly before the place (the place moves by what the
//! edit added or took away) or wholly after it (it stays), and the place is LOST when the edit touches it. The caret was never an edit, so a caret that moved changes nothing here.
//!
//! The same edit can often be read two ways (typing an `a` next to an `a`: before the first or after the second). Both readings are tried and the place is kept only when they agree, so
//! the edit that cannot be placed is a lost place and never a guess: the words are then kept for the person to put in (`chat_ui/dictation_kept.rs`), not written somewhere they did
//! not choose. The place is a range of bytes of the draft, always between two characters. A caret is touched by an edit that begins or ends at it (the next letter typed is where
//! the words were to go); a selected range is touched only by an edit that reaches into it, and the words that were selected must still be the words that stand there.
//!
//! Where the draft is what it was when the talk began (an edit that was undone) the place is where it began, even if it had been lost in between.

use std::ops::Range;

/// A place in a draft that is kept true while the draft changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// The draft as it was when the talk began, and the place in it: what a draft that comes back to it finds the place at.
    first: String,
    first_at: Range<usize>,
    /// The draft as it was at the last look, and the place in it.
    text: String,
    at: Range<usize>,
    /// An edit came where the words go, or one that cannot be told from it.
    lost: bool,
}

/// One edit between two drafts: the bytes `at..at + removed` of the old one are the `added` bytes that stand there in the new one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Edit {
    pub(super) at: usize,
    pub(super) removed: usize,
    pub(super) added: usize,
}

impl Place {
    /// The place of a talk that begins with `selection` selected in `draft` (a caret when the range is empty). A range that is past the end or inside a character is brought to the
    /// characters it falls in.
    pub fn begin(draft: &str, selection: Range<usize>) -> Place {
        let end = snap(draft, selection.end.min(draft.len()));
        let start = snap(draft, selection.start.min(end));
        Place { first: draft.to_string(), first_at: start..end, text: draft.to_string(), at: start..end, lost: false }
    }

    /// Takes in the draft as it is now.
    pub fn follow(&mut self, draft: &str) {
        if draft == self.text {
            return;
        }
        if draft == self.first {
            // An edit that was undone: the draft is what it was, so the place is where it was.
            self.text = self.first.clone();
            self.at = self.first_at.clone();
            self.lost = false;
            return;
        }
        if !self.lost {
            self.carry(draft);
        }
        self.text = draft.to_string();
    }

    /// Where the words go in the draft that was last looked at, or none when an edit came where they were to go.
    pub fn range(&self) -> Option<Range<usize>> {
        (!self.lost()).then(|| self.at.clone())
    }

    /// Whether an edit came where the words were to go, or one that cannot be told from it.
    pub fn lost(&self) -> bool {
        self.lost
    }

    /// Whether the draft is other than it was when the talk began: something was written, pasted or taken away, anywhere in it.
    pub fn edited(&self) -> bool {
        self.text != self.first
    }

    /// The words that were selected when the talk began, which are the words to be replaced (empty for a caret).
    pub fn selected(&self) -> &str {
        &self.first[self.first_at.clone()]
    }

    /// Whether the place stands where the words were selected and they are the very words that stand there still: the only case in which a selected range may be written over.
    pub fn holds_the_selection(&self) -> bool {
        !self.lost && self.text.get(self.at.clone()) == Some(self.selected())
    }

    /// Carries the place over the edit that makes `draft` of the draft before.
    fn carry(&mut self, draft: &str) {
        let (first, second) = readings(&self.text, draft);
        match (self.past(first), self.past(second)) {
            (Some(one), Some(other)) if one == other => self.at = one,
            _ => self.lost = true,
        }
    }

    /// Where the place is after `edit`, or none when the edit touches it.
    fn past(&self, edit: Edit) -> Option<Range<usize>> {
        let (start, end) = (self.at.start, self.at.end);
        let ends = edit.at + edit.removed;
        // A caret is touched by an edit that ends at it and by one that begins at it; a selected range is touched only by an edit that reaches into it.
        let caret = start == end;
        let before = if caret { ends < start } else { ends <= start };
        let after = if caret { edit.at > end } else { edit.at >= end };
        if before {
            // Wholly before the place: it goes by what the edit added or took away.
            return Some((start + edit.added).checked_sub(edit.removed)?..(end + edit.added).checked_sub(edit.removed)?);
        }
        // Wholly after it: it stays.
        after.then(|| start..end)
    }
}

/// The one edit that makes `new` of `old`, read two ways. Reading one: what is common at the front is kept as long as it can be, and then what is common at the end. Reading two: the
/// other way about, the end first. A run of equal letters is where the two readings part.
pub(super) fn readings(old: &str, new: &str) -> (Edit, Edit) {
    let front = common_front(old, new);
    let back = common_back(&old[front..], &new[front..]);
    let first = Edit { at: front, removed: old.len() - front - back, added: new.len() - front - back };
    let back = common_back(old, new);
    let front = common_front(&old[..old.len() - back], &new[..new.len() - back]);
    let second = Edit { at: front, removed: old.len() - front - back, added: new.len() - front - back };
    (first, second)
}

/// `at` or the character boundary before it.
pub(super) fn snap(text: &str, mut at: usize) -> usize {
    while at > 0 && !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// How many bytes of `old` and `new` are the same at their front, whole characters only.
fn common_front(old: &str, new: &str) -> usize {
    old.char_indices()
        .zip(new.chars())
        .find(|((_, left), right)| left != right)
        .map_or(old.len().min(new.len()), |((at, _), _)| at)
}

/// How many bytes of `old` and `new` are the same at their end, whole characters only.
fn common_back(old: &str, new: &str) -> usize {
    old.chars().rev().zip(new.chars().rev()).take_while(|(left, right)| left == right).map(|(letter, _)| letter.len_utf8()).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A place that begins with a caret at `at`.
    fn caret(draft: &str, at: usize) -> Place {
        Place::begin(draft, at..at)
    }

    #[test]
    fn typing_before_the_place_moves_it_with_the_words_and_typing_after_it_leaves_it() {
        let mut place = caret("hello world", 6);
        place.follow("oh hello world");
        assert_eq!(place.range(), Some(9..9), "three letters went in before it");
        place.follow("oh hello world, then");
        assert_eq!(place.range(), Some(9..9), "words added after it leave it where it was");
        place.follow("o hello world, then");
        assert_eq!(place.range(), Some(8..8), "a letter taken away before it moves it back");
        assert!(place.edited() && !place.lost());
    }

    #[test]
    fn an_edit_that_begins_or_ends_at_a_caret_is_where_the_words_were_to_go_and_loses_it() {
        let mut typed_at_it = caret("hello ", 6);
        typed_at_it.follow("hello w");
        assert!(typed_at_it.lost() && typed_at_it.range().is_none(), "the next letter is typed where the words were to go");
        let mut deleted_to_it = caret("hello world", 6);
        deleted_to_it.follow("helloworld");
        assert!(deleted_to_it.lost(), "a space taken away that ended at the place touches it");
        let mut deleted_after = caret("hello world", 6);
        deleted_after.follow("hello orld");
        assert!(deleted_after.lost(), "the letter right after it was taken away: an edit that begins at the place");
        let mut far = caret("hello world", 6);
        far.follow("hello wor");
        assert_eq!(far.range(), Some(6..6), "words taken from the end, away from it, leave it");
    }

    #[test]
    fn an_edit_that_could_as_well_have_been_before_the_place_as_after_it_is_a_lost_place_and_not_a_guess() {
        // A letter `a` typed beside an `a`: before the caret, or after it.
        let mut place = caret("ab", 1);
        place.follow("aab");
        assert!(place.lost(), "one reading moves the place and the other leaves it");
        // The same edit away from the equal letters is not ambiguous.
        let mut clear = caret("ab cd", 5);
        clear.follow("aab cd");
        assert_eq!(clear.range(), Some(6..6));
    }

    #[test]
    fn the_place_is_a_boundary_between_characters_whatever_is_typed_round_it() {
        // Multi-byte letters before it, a letter with a combining accent, an emoji family and a letter of a script that goes by its own width.
        let draft = "caf\u{e9} \u{1f468}\u{200d}\u{1f469} \u{65e5}\u{672c}";
        let mut place = caret(draft, draft.len());
        place.follow(&format!("\u{1f600}{draft}"));
        assert_eq!(place.range(), Some(draft.len() + 4..draft.len() + 4), "an emoji is four bytes");
        let now = format!("\u{1f600}{draft}");
        assert!(now.is_char_boundary(place.range().unwrap().start));
        // A caret in the middle of the text, with a combining accent typed after the letter before it: an edit that begins at the caret, so the place is lost, never split.
        let mut accent = caret("cafe tea", 4);
        accent.follow("cafe\u{301} tea");
        assert!(accent.lost(), "an accent that joins the letter before the caret is typed AT the caret");
        // A place asked for inside a character is the character before it.
        let inside = Place::begin("\u{e9}", 1..1);
        assert_eq!(inside.range(), Some(0..0));
        // And one past the end is the end.
        assert_eq!(Place::begin("ab", 9..12).range(), Some(2..2));
    }

    #[test]
    fn a_paste_before_the_place_and_one_after_it_are_each_one_edit() {
        let big = "line of what was pasted\n".repeat(400);
        let mut place = caret("start middle end", 6);
        place.follow(&format!("{big}start middle end"));
        assert_eq!(place.range(), Some(big.len() + 6..big.len() + 6));
        let mut after = caret("start middle end", 6);
        after.follow(&format!("start middle end{big}"));
        assert_eq!(after.range(), Some(6..6));
        let mut two_edits = caret("start middle end", 6);
        two_edits.follow(&format!("X start middle end{big}"));
        assert!(two_edits.lost(), "two edits in one look, with the place between them, are not told apart from one that covers it");
    }

    #[test]
    fn a_selected_range_that_stands_unchanged_may_be_written_over_and_one_that_was_touched_may_not() {
        let mut place = Place::begin("keep this part, replace that one, keep the rest", 16..32);
        assert_eq!(place.selected(), "replace that one");
        place.follow("Please keep this part, replace that one, keep the rest");
        assert_eq!(place.range(), Some(23..39));
        assert!(place.holds_the_selection());
        place.follow("Please keep this part, replace that one, keep the rest and more");
        assert!(place.holds_the_selection(), "words after the range leave it");
        let mut inside = Place::begin("keep this part, replace that one, keep the rest", 16..32);
        inside.follow("keep this part, replace the one, keep the rest");
        assert!(inside.lost() && !inside.holds_the_selection(), "a word of the selected words was changed");
        let mut gone = Place::begin("keep this part, replace that one, keep the rest", 16..32);
        gone.follow("keep this part, , keep the rest");
        assert!(gone.lost(), "the selected words were deleted");
        let mut over = Place::begin("keep this part, replace that one, keep the rest", 16..32);
        over.follow("keep this part, replace that one, keep");
        assert!(over.holds_the_selection(), "the end that was cut is after the range");
    }

    #[test]
    fn an_edit_at_the_edge_of_a_selected_range_is_outside_it() {
        let mut place = Place::begin("abc DEF ghi", 4..7);
        place.follow("abc xDEF ghi");
        assert_eq!(place.range(), Some(5..8), "typed just before the selected words");
        assert!(place.holds_the_selection());
        place.follow("abc xDEFy ghi");
        assert_eq!(place.range(), Some(5..8), "typed just after them");
        assert!(place.holds_the_selection());
    }

    #[test]
    fn a_draft_that_is_put_in_place_of_the_whole_loses_the_place_and_an_edit_that_is_undone_gives_it_back() {
        let mut place = caret("fix the login", 13);
        place.follow("");
        assert!(place.lost(), "the field was emptied (a message that was sent)");
        let mut undone = caret("fix the login", 13);
        undone.follow("fix the login now");
        assert!(undone.lost());
        assert!(undone.edited());
        undone.follow("fix the login");
        assert_eq!(undone.range(), Some(13..13), "the draft is what it was, so the place is where it was");
        assert!(!undone.edited() && !undone.lost());
        let mut moved = caret("fix the login", 13);
        moved.follow("so fix the login");
        moved.follow("fix the login");
        assert_eq!(moved.range(), Some(13..13));
    }

    #[test]
    fn what_the_caret_does_is_no_edit_and_looking_twice_changes_nothing() {
        let mut place = caret("one two", 3);
        place.follow("one two");
        place.follow("one two");
        assert_eq!(place.range(), Some(3..3));
        assert!(!place.edited(), "no edit was made: the caret may have moved, and the place did not");
    }

    #[test]
    fn a_lost_place_stays_lost_whatever_comes_after() {
        let mut place = caret("ab", 1);
        place.follow("a-b");
        assert!(place.lost());
        place.follow("a-b and more");
        assert!(place.lost(), "an edit away from where it was does not find it again");
    }
}
