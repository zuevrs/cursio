//! Where the shown part of an answer may end: at the end of a word, and never inside a grapheme cluster (a family of emoji, a flag, a letter
//! with its accents). The text is asked and the counts are `char`s, as `graphemes` counts them; the answer is a count of `char`s too, and its
//! byte place for the cut.

use crate::graphemes;
#[cfg(test)]
use unicode_segmentation::UnicodeSegmentation;

/// A word longer than this is not waited for to its end: a line of 300 letters with no space in it (a path, a hash, a URL) would stand still
/// and then come all at once, which is what the pacing is there to prevent.
pub const MOST_WORD: usize = 40;

/// How many `char`s a text has.
pub fn chars_of(text: &str) -> usize {
    text.chars().count()
}

/// The byte place of the `chars`-th `char` of `text` (its length when it has fewer).
pub fn byte_of(text: &str, chars: usize) -> usize {
    text.char_indices().nth(chars).map_or(text.len(), |(at, _)| at)
}

/// Whether the text ends in the middle of a word: its last `char` is not a space.
pub fn ends_in_a_word(text: &str) -> bool {
    text.chars().next_back().is_some_and(|ch| !ch.is_whitespace())
}

/// The most `char`s, up to `chars`, that make a start of `text` which is whole words: it ends where a word does, and a word is over when a
/// space comes after it IN THE TEXT (the end of the text is not the end of a word: the next piece may go on with it). So a half word is
/// never what comes into view while the answer is paced. A word that is longer than `MOST_WORD` is not waited for: it is cut where the count
/// is, at a whole cluster.
pub fn snap(text: &str, chars: usize) -> usize {
    let mut best = 0;
    let mut seen = 0;
    let mut rest = text.chars().peekable();
    while seen < chars {
        let Some(ch) = rest.next() else { break };
        seen += 1;
        if !ch.is_whitespace() && rest.peek().is_some_and(|next| next.is_whitespace()) {
            best = seen;
        }
    }
    if seen - best > MOST_WORD { whole_clusters(text, seen) } else { best }
}

/// The most `char`s, up to `chars`, that make a start of `text` that is whole clusters.
pub fn whole_clusters(text: &str, chars: usize) -> usize {
    chars_of(graphemes::head(text, chars))
}

/// Where a cut of `text` at `chars` ends, in bytes: whole words, then whole clusters.
#[cfg(test)]
pub fn cut_at(text: &str, chars: usize) -> usize {
    let words = snap(text, chars);
    byte_of(text, whole_clusters(text, words))
}

/// Whether `bytes` is a place where a cluster of `text` begins or the text ends: the only places where a cut does not tear one.
#[cfg(test)]
pub fn is_whole(text: &str, bytes: usize) -> bool {
    bytes == text.len() || bytes == 0 || text.grapheme_indices(true).any(|(at, _)| at == bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_ends_where_a_word_does() {
        let text = "the quick brown fox";
        assert_eq!(snap(text, 0), 0);
        assert_eq!(snap(text, 2), 0, "half of the first word is not shown");
        assert_eq!(snap(text, 3), 3, "the first word, whole, whatever follows it");
        assert_eq!(snap(text, 4), 3, "the space after it adds nothing to see");
        assert_eq!(snap(text, 8), 3);
        assert_eq!(snap(text, 9), 9);
        assert_eq!(snap(text, 19), 15, "the end of the text is not the end of a word: the next piece may go on with it");
        assert_eq!(snap(text, 400), 15);
        assert_eq!(snap("the quick brown fox ", 400), 19, "a space after it is");
    }

    #[test]
    fn the_cut_never_goes_back_as_the_count_grows_and_never_passes_it() {
        let text = "Alpha beta, gamma.\n\n- delta epsilon\n- zeta ";
        let mut last = 0;
        for chars in 0..=chars_of(text) + 3 {
            let now = snap(text, chars);
            assert!(now >= last, "{chars}: {now} after {last}");
            assert!(now <= chars, "{chars}: {now} is past the count");
            last = now;
        }
    }

    #[test]
    fn a_long_word_is_cut_where_the_count_is_and_not_waited_for() {
        let word = "x".repeat(300);
        let text = format!("see {word} now");
        assert_eq!(snap(&text, 3), 3);
        assert_eq!(snap(&text, 20), 3, "a word that is not far yet is waited for");
        assert_eq!(snap(&text, 4 + MOST_WORD + 10), 4 + MOST_WORD + 10, "a word that is long is let through as it comes");
    }

    #[test]
    fn hostile_text_is_never_torn_at_the_cut() {
        // A family of emoji (seven chars joined), a flag (two), a letter with its marks (three), and Russian words (two bytes a char).
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
        let flag = "\u{1F1F7}\u{1F1FA}";
        let accents = "e\u{301}\u{302}";
        let russian = "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}";
        let text = format!("a{family}b {flag}{flag} {accents}{accents}x {russian} {family}{family} {flag}");
        // Words with spaces: the cut is at a space, and a cluster is whole there.
        for chars in 0..=chars_of(&text) + 2 {
            let bytes = cut_at(&text, chars);
            assert!(text.is_char_boundary(bytes), "{chars}: not a char boundary");
            assert!(is_whole(&text, bytes), "{chars}: the cut at byte {bytes} tears a cluster of {text:?}");
            assert!(chars_of(&text[..bytes]) <= chars, "{chars}: past the count");
        }
        // One word so long that it is let through as it comes: the cut is at the count, and it is of whole clusters all the same.
        for piece in [family.to_string(), flag.to_string(), accents.to_string()] {
            let long = piece.repeat(120 / chars_of(&piece) + 1);
            let mut last = 0;
            for chars in 0..=chars_of(&long) + 2 {
                let bytes = cut_at(&long, chars);
                assert!(is_whole(&long, bytes), "{chars}: the cut at byte {bytes} tears a cluster ({piece:?} repeated)");
                assert!(chars_of(&long[..bytes]) <= chars, "{chars}: past the count");
                assert!(bytes >= last, "{chars}: the cut went back");
                last = bytes;
            }
            // And the cut does get past the long word's first MOST_WORD chars: it is not waited for to its end (which never comes).
            assert!(cut_at(&long, chars_of(&long)) > 0, "a long word of {piece:?} is shown as it comes");
        }
        // A cluster longer than the count is not shown by halves: seven chars are a family, and six are none.
        let family_word = family.repeat(10);
        assert_eq!(chars_of(&family_word[..cut_at(&family_word, 50)]) % 7, 0, "whole families only");
    }

    #[test]
    fn a_text_that_ends_in_a_word_is_known() {
        assert!(ends_in_a_word("one tw"));
        assert!(!ends_in_a_word("one two "));
        assert!(!ends_in_a_word("one two\n"));
        assert!(!ends_in_a_word(""));
    }
}
