//! What the page of tiles has kept for the agent that is chosen next. A letter goes to the agent that has the ring or the light (`StartPage::typed`); where there is none (none is lit and
//! no key has put the ring on one, or the lit tile is the Terminal's) it is not lost: the page tells its host to keep it (`PageEvent::Kept`: the field of the Thread, or the window with
//! no tab) and keeps a record of its own of what it told. Backspace takes the last of it back (`PageEvent::TakenBack`) by that record, so it never reaches a draft that the field held
//! before the page was there, nor a long text that the host folded into a chip.

use crate::graphemes;

/// The words that the page told its host to keep, in the order that they came, since the last choice.
#[derive(Debug, Default)]
pub(super) struct Kept {
    words: String,
}

impl Kept {
    /// Words that no agent could take: what the host is to keep, or none where there is nothing to keep. Words that are only space are no letters, as they start nothing on a page that has an
    /// agent, but for a space between letters (a field takes one there). `presses` says that a tile or the chip has the keyboard, where a space presses it and is no letter at all.
    pub(super) fn keep(&mut self, words: &str, presses: bool) -> Option<String> {
        if words.is_empty() || (words.trim().is_empty() && (self.words.is_empty() || presses)) {
            return None;
        }
        // A long text is folded into a chip by the host (`chip_of_long_words`): it is no letters that Backspace could take back, and what came before it is behind it.
        if super::super::paste_chip::is_long(words) {
            self.words.clear();
        } else {
            self.words.push_str(words);
        }
        Some(words.to_string())
    }

    /// The last whole letter that was kept, taken back: what the host is to take from the end of what it holds. A letter with its accents, a flag and a family of emoji are each ONE letter.
    /// None where nothing is kept.
    pub(super) fn take_back(&mut self) -> Option<String> {
        let (at, _) = graphemes::clusters(&self.words).last()?;
        Some(self.words.split_off(at))
    }

    /// A choice was made: the host has what was kept, with the choice.
    pub(super) fn clear(&mut self) {
        self.words.clear();
    }

    /// What was kept and not taken back, for a test.
    #[cfg(test)]
    fn words(&self) -> &str {
        &self.words
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The letters of `typed`, one key at a time, as the page keeps them where no agent can take them: the words that the host is told to keep, one entry for each key.
    fn pressed(kept: &mut Kept, typed: &[&str]) -> Vec<String> {
        typed.iter().filter_map(|letter| kept.keep(letter, false)).collect()
    }

    #[test]
    fn letters_are_kept_in_the_order_they_came_and_each_is_told_to_the_host() {
        let mut kept = Kept::default();
        assert_eq!(pressed(&mut kept, &["f", "i", "x"]), ["f", "i", "x"]);
        assert_eq!(kept.words(), "fix");
    }

    #[test]
    fn backspace_takes_back_the_last_letter_and_one_more_each_time_until_nothing_is_left() {
        let mut kept = Kept::default();
        pressed(&mut kept, &["f", "i", "x"]);
        assert_eq!(kept.take_back().as_deref(), Some("x"));
        assert_eq!(kept.take_back().as_deref(), Some("i"));
        assert_eq!(kept.words(), "f");
        assert_eq!(kept.take_back().as_deref(), Some("f"));
        assert_eq!(kept.take_back(), None, "nothing is kept: the key is not the page's");
    }

    #[test]
    fn a_letter_that_is_several_chars_is_taken_back_whole() {
        // An `e` and its accent, a flag (two regional letters) and a family of emoji (seven chars joined) are each one letter to a person.
        for letter in ["e\u{301}", "\u{1f1e9}\u{1f1ea}", "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}"] {
            let mut kept = Kept::default();
            pressed(&mut kept, &["a", letter]);
            assert_eq!(kept.take_back().as_deref(), Some(letter), "one Backspace takes the whole of it");
            assert_eq!(kept.words(), "a");
        }
    }

    #[test]
    fn what_an_input_method_committed_joins_what_was_kept_and_does_not_take_its_place() {
        let mut kept = Kept::default();
        pressed(&mut kept, &["h", "i"]);
        assert_eq!(kept.keep(" \u{4e16}\u{754c}", false).as_deref(), Some(" \u{4e16}\u{754c}"), "the commit is told as it came");
        assert_eq!(kept.keep("\u{4f60}\u{597d}", false).as_deref(), Some("\u{4f60}\u{597d}"), "a second commit is told too: it takes nothing from the first");
        assert_eq!(kept.words(), "hi \u{4e16}\u{754c}\u{4f60}\u{597d}");
        assert_eq!(kept.take_back().as_deref(), Some("\u{597d}"), "Backspace takes one letter of a commit, not all of it");
    }

    #[test]
    fn a_space_is_a_letter_only_between_letters() {
        let mut kept = Kept::default();
        assert_eq!(kept.keep(" ", false), None, "the first space starts nothing");
        assert_eq!(kept.keep("   ", false), None, "nor do words that are only space");
        pressed(&mut kept, &["a"]);
        assert_eq!(kept.keep(" ", false).as_deref(), Some(" "), "after a letter a space is one");
        assert_eq!(kept.take_back().as_deref(), Some(" "));
        assert_eq!(kept.keep(" ", true), None, "where a tile or the chip has the keyboard the space presses it and is no letter");
        assert_eq!(kept.words(), "a");
    }

    #[test]
    fn nothing_is_told_for_words_that_are_empty() {
        let mut kept = Kept::default();
        assert_eq!(kept.keep("", false), None);
        assert_eq!(kept.take_back(), None);
    }

    #[test]
    fn a_long_text_is_a_chip_of_the_host_and_no_letters_to_take_back() {
        let mut kept = Kept::default();
        pressed(&mut kept, &["a", "b"]);
        let long = "x".repeat(crate::chat_ui::paste_chip::MOST_CHARS + 1);
        assert_eq!(kept.keep(&long, false).as_deref(), Some(long.as_str()), "the host is told the whole of it, to fold it");
        assert_eq!(kept.take_back(), None, "Backspace takes no part of a chip, and not the letters behind it either");
        pressed(&mut kept, &["c"]);
        assert_eq!(kept.take_back().as_deref(), Some("c"), "letters after the chip are letters again");
    }

    #[test]
    fn a_choice_clears_what_was_kept() {
        let mut kept = Kept::default();
        pressed(&mut kept, &["f", "i", "x"]);
        kept.clear();
        assert_eq!(kept.take_back(), None);
        assert_eq!(kept.keep(" ", false), None, "the first space of the next page starts nothing again");
    }
}
