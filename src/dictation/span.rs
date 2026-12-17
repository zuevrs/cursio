//! Where the words that a dictation wrote stand in a draft, and what stands there now, kept true while the person writes on.
//!
//! The same way as the place of words that are still to come (`place.rs`), each look at the draft is compared with the one before and what the two have in common at the front and at the
//! end did not change; the rest is the one edit, and it is read two ways, and the range is kept only where the two agree. What differs is the edit that lands IN the words: the person
//! mended a word that dictation typed, and that is the very thing that is looked for, so the range grows or shrinks with the edit and the words that stand in it are what a correction is
//! read from. An edit wholly before the range moves it and one wholly after it leaves it. Letters typed at the very end of the range go on with the word that stands there (a name that is
//! typed over a word one letter at a time), and the blank that dictation leaves after its words is outside, so what a person writes next, after the blank, is not part of them. An edit that
//! reaches over an edge, or that cannot be told from one, loses the range: the words are then no longer the ones that were written, and nothing is read from them. A range is never
//! regained by a guess; only a draft that is again what it was right after the words were written has the range where it was.

use super::place::{Edit, readings, snap};
use std::ops::Range;

/// The range of a draft that a dictation wrote into.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    /// The draft as it was right after the words were written, and the range in it: what a draft that comes back to it finds the range at.
    first: String,
    first_at: Range<usize>,
    /// The draft as it was at the last look, and the range in it.
    text: String,
    at: Range<usize>,
    /// An edit reached over the edge of the range, or one that cannot be told from it.
    lost: bool,
}

impl Span {
    /// The range `at` of `draft`, which dictation wrote into: a range that is past the end or inside a character is brought to the characters it falls in.
    pub fn begin(draft: &str, at: Range<usize>) -> Span {
        let end = snap(draft, at.end.min(draft.len()));
        let start = snap(draft, at.start.min(end));
        Span { first: draft.to_string(), first_at: start..end, text: draft.to_string(), at: start..end, lost: false }
    }

    /// Takes in the draft as it is now.
    pub fn follow(&mut self, draft: &str) {
        if draft == self.text {
            return;
        }
        if draft == self.first {
            // An edit that was undone: the draft is what it was, so the range is where it was.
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

    /// What stands in the range now, or none when it was lost.
    pub fn words(&self) -> Option<&str> {
        if self.lost { None } else { self.text.get(self.at.clone()) }
    }

    /// Whether an edit reached over the edge of the range, or one that cannot be told from it.
    #[cfg(test)]
    pub fn lost(&self) -> bool {
        self.lost
    }

    /// Carries the range over the edit that makes `draft` of the draft before.
    fn carry(&mut self, draft: &str) {
        let (first, second) = readings(&self.text, draft);
        match (self.past(first), self.past(second)) {
            (Some(one), Some(other)) if one == other => self.at = one,
            _ => self.lost = true,
        }
    }

    /// Where the range is after `edit`, or none when the edit reaches over its edge. An edit that ends where the range begins is before it, whatever it is (a word typed before the words);
    /// one that begins where it ends is after it, unless it only adds letters, which go on with the last word of the range; an edit inside it, its edges included, changes the words.
    fn past(&self, edit: Edit) -> Option<Range<usize>> {
        let (start, end) = (self.at.start, self.at.end);
        let ends = edit.at + edit.removed;
        if ends <= start {
            return Some((start + edit.added).checked_sub(edit.removed)?..(end + edit.added).checked_sub(edit.removed)?);
        }
        let goes_on = edit.removed == 0 && edit.at == end;
        if edit.at >= end && !goes_on {
            return Some(start..end);
        }
        if edit.at >= start && ends <= end {
            return Some(start..(end + edit.added).checked_sub(edit.removed)?);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The span of the words `wrote` in `draft`.
    fn span(draft: &str, wrote: &str) -> Span {
        let from = draft.find(wrote).expect("the words are in the draft");
        Span::begin(draft, from..from + wrote.len())
    }

    /// The draft as it is after each of `steps`, one at a time, as it is typed.
    fn typed(one: &mut Span, steps: &[&str]) {
        for step in steps {
            one.follow(step);
        }
    }

    #[test]
    fn typing_before_the_words_moves_the_range_and_typing_after_the_blank_that_follows_them_leaves_it() {
        let mut one = span("fix курсио now ", "fix курсио now");
        typed(&mut one, &["so fix курсио now "]);
        assert_eq!(one.words(), Some("fix курсио now"), "three letters went in before it");
        typed(&mut one, &["so fix курсио now a", "so fix курсио now an", "so fix курсио now and then"]);
        assert_eq!(one.words(), Some("fix курсио now"), "what is written after the blank is a sentence that goes on");
        assert!(!one.lost());
    }

    #[test]
    fn a_word_put_right_by_hand_changes_what_stands_in_the_range() {
        let mut one = span("open курсио and run it ", "open курсио and run it");
        typed(&mut one, &["open Cursio and run it "]);
        assert_eq!(one.words(), Some("open Cursio and run it"));
        // A name typed over the whole of the words, a letter at a time, from the first letter: what is typed at the end goes on with the word.
        let mut each = span("курсио ", "курсио");
        typed(&mut each, &["C ", "Cu ", "Cur ", "Curs ", "Cursi ", "Cursio "]);
        assert_eq!(each.words(), Some("Cursio"));
        typed(&mut each, &["Cursio a", "Cursio an", "Cursio and"]);
        assert_eq!(each.words(), Some("Cursio"), "what is typed after the blank that follows is not in it");
    }

    #[test]
    fn an_edit_that_reaches_over_an_edge_loses_the_range_and_it_is_not_regained_by_a_guess() {
        let mut over = span("a курсио b ", "курсио b");
        typed(&mut over, &["a курсио"]);
        assert!(over.lost() && over.words().is_none(), "the words were cut at their end together with the blank that follows");
        typed(&mut over, &["a курсио b "]);
        assert!(!over.lost(), "a draft that is what it was right after the words were written has the range where it was");
        let mut sent = span("a курсио b ", "курсио b");
        typed(&mut sent, &["a Cursio b "]);
        assert!(!sent.lost());
        typed(&mut sent, &[""]);
        assert!(sent.lost(), "a draft that was sent and emptied holds none of them");
        typed(&mut sent, &["a Cursio b "]);
        assert!(sent.lost(), "...and typing the same words again is no regaining of it");
    }

    #[test]
    fn an_edit_that_could_as_well_be_in_the_words_as_before_them_is_a_lost_range_and_not_a_guess() {
        // A `C` typed before the `C` that begins the words: before them, or inside them.
        let mut one = span("Cursio ", "Cursio");
        typed(&mut one, &["CCursio "]);
        assert!(one.lost());
        // A blank typed beside the blank that follows them: at their end, or after it.
        let mut beside = span("so Cursio ", "Cursio");
        typed(&mut beside, &["so Cursio  "]);
        assert!(beside.lost());
        // A mark that is not beside an equal one is not ambiguous.
        let mut apart = span("so Cursio ", "Cursio");
        typed(&mut apart, &["so, Cursio "]);
        assert_eq!(apart.words(), Some("Cursio"), "a mark typed before them is before them and nothing else");
    }

    #[test]
    fn the_range_is_whole_characters_whatever_is_typed_round_it() {
        let draft = "\u{1f600} caf\u{e9} \u{65e5}\u{672c} ";
        let wrote = "caf\u{e9} \u{65e5}\u{672c}";
        let mut one = span(draft, wrote);
        typed(&mut one, &[format!("\u{1f468}\u{200d}\u{1f469} {draft}").as_str()]);
        assert_eq!(one.words(), Some(wrote));
        typed(&mut one, &[format!("\u{1f468}\u{200d}\u{1f469} {}", draft.replace("caf\u{e9}", "cafe")).as_str()]);
        assert_eq!(one.words(), Some("cafe \u{65e5}\u{672c}"));
        assert_eq!(Span::begin("a\u{e9}", 0..2).words(), Some("a"), "a range that falls inside a letter is brought to the letters it falls in");
    }
}
