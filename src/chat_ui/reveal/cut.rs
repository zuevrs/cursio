//! Where the shown part of an answer may end: at the end of a word, and never inside a grapheme cluster (a family of emoji, a flag, a letter
//! with its accents). The text is asked and the counts are `char`s, as `graphemes` counts them; the answer is a count of `char`s too, and its
//! byte place for the cut.
//!
//! A cut is a `Place`, which holds the count and the byte place together, so that the next cut is looked for from where the last one was and
//! what a frame walks is what came since, not the answer: looked for from the start, a cut late in an answer of 5,000 words cost 1.7 million
//! instructions a frame (a third of what the Thread's own frame costs there; the study's counts, `measure/frames_instr.py`). The plain ways
//! that look from the start are kept for the tests, which hold the quick ones to them.

use crate::graphemes;
#[cfg(test)]
use unicode_segmentation::UnicodeSegmentation;

/// A word longer than this is not waited for to its end: a line of 300 letters with no space in it (a path, a hash, a URL) would stand still
/// and then come all at once, which is what the pacing is there to prevent.
pub const MOST_WORD: usize = 40;

/// A place in a text, known in both counts: `chars` `char`s come before the byte place `bytes`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Place {
    pub chars: usize,
    pub bytes: usize,
}

impl Place {
    /// The start of a text.
    pub const START: Place = Place { chars: 0, bytes: 0 };
}

/// How many `char`s a text has.
pub fn chars_of(text: &str) -> usize {
    text.chars().count()
}

/// The place of the `chars`-th `char` of `text` (its end when it has fewer), looked for from `from`, which is a hint and not trusted: a place that
/// is not a `char` boundary of `text`, or is past `chars`, is left and the look is from the start.
pub fn place_of(text: &str, from: Place, chars: usize) -> Place {
    let from = if from.chars <= chars && from.bytes <= text.len() && text.is_char_boundary(from.bytes) { from } else { Place::START };
    match text[from.bytes..].char_indices().nth(chars - from.chars) {
        Some((at, _)) => Place { chars, bytes: from.bytes + at },
        None => Place { chars: from.chars + chars_of(&text[from.bytes..]), bytes: text.len() },
    }
}

/// The byte place of the `chars`-th `char` of `text` (its length when it has fewer), looked for from the start.
#[cfg(test)]
pub fn byte_of(text: &str, chars: usize) -> usize {
    text.char_indices().nth(chars).map_or(text.len(), |(at, _)| at)
}

/// Whether the text ends where a word may go on in the next piece of the stream: its last `char` is a letter, a digit or one of the marks that join the parts of a word or of a name.
/// A text that ends in a full stop, a comma, a bracket or a quote ends its word whole (what comes next begins with a space or a line), and a stop of the stream there is not waited at:
/// the last word of a sentence stood out of sight for as long as the pause before the call that followed it.
pub fn may_go_on(text: &str) -> bool {
    text.chars().next_back().is_some_and(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '-' | '\'' | '\u{2019}' | '/'))
}

/// The most `char`s, up to `at`, that make a start of `text` which is whole words: it ends where a word does, and a word is over when a
/// space comes after it IN THE TEXT (the end of the text is not the end of a word: the next piece may go on with it). So a half word is
/// never what comes into view while the answer is paced. A word that is longer than `MOST_WORD` is not waited for: it is cut where the count
/// is, at a whole cluster. It looks back from `at` for no more than `MOST_WORD` `char`s.
pub fn snap_place(text: &str, at: Place) -> Place {
    let mut next_is_space = text[at.bytes..].chars().next().is_some_and(char::is_whitespace);
    let mut here = at;
    for (start, ch) in text[..at.bytes].char_indices().rev().take(MOST_WORD + 1) {
        if !ch.is_whitespace() && next_is_space {
            return here;
        }
        next_is_space = ch.is_whitespace();
        here = Place { chars: here.chars.saturating_sub(1), bytes: start };
    }
    if at.chars > MOST_WORD { whole_place(text, at) } else { Place::START }
}

/// The most `char`s, up to `at`, that make a start of `text` that is whole clusters.
///
/// No cluster crosses a line break (a place after `\n` is always a boundary), so a cluster is looked for only in the line that the cut is in:
/// looking from the start of the answer cost 1.2 ms a frame late in an answer of 5,000 words (the study's profile of the pace: `graphemes::head`
/// was the top of the window's own work), and this costs what the last line does.
pub fn whole_place(text: &str, at: Place) -> Place {
    let line = text[..at.bytes].rfind('\n').map_or(0, |found| found + 1);
    let in_line = chars_of(&text[line..at.bytes]);
    let kept = graphemes::head(&text[line..], in_line);
    Place { chars: at.chars.saturating_sub(in_line) + chars_of(kept), bytes: line + kept.len() }
}

/// What `snap_place` finds, looked for from the start of the text by counting `char`s one by one: the plain way, for the tests.
#[cfg(test)]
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

/// What `whole_place` finds, looked for from the start of the text: the plain way, for the tests.
#[cfg(test)]
pub fn whole_clusters(text: &str, chars: usize) -> usize {
    chars_of(graphemes::head(text, chars))
}

/// Where a cut of `text` at `chars` ends, in bytes, looked for from the start: whole words, then whole clusters. The plain way, for the tests.
#[cfg(test)]
pub fn cut_at(text: &str, chars: usize) -> usize {
    let words = snap(text, chars);
    byte_of(text, whole_clusters(text, words))
}

/// Where a cut of `text` at `chars` ends, looked for from `from`: whole words, then whole clusters.
#[cfg(test)]
pub fn cut_place(text: &str, from: Place, chars: usize) -> Place {
    whole_place(text, snap_place(text, place_of(text, from, chars)))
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

    /// A small generator, so that the texts made at random are the same in every run.
    struct Dice(u64);

    impl Dice {
        fn below(&mut self, most: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % most as u64) as usize
        }
    }

    /// Texts made of the pieces that a cut finds hard, put together at random: letters of one and two bytes, spaces of several kinds, line ends,
    /// a mark that joins the char before it, a joiner, the halves of a flag, an emoji, and now and then a word too long to wait for.
    fn random_texts(count: usize) -> Vec<String> {
        const PIECES: [&str; 20] = ["a", "bc", "word", "x", "\u{43f}\u{440}", " ", " ", "  ", "\n", "\n\n", "\r\n", "\r", "\t", "\u{a0}", "\u{301}", "\u{200d}", "\u{1F468}", "\u{1F1F7}", "\u{1F1FA}", "e"];
        let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
        (0..count)
            .map(|_| {
                let mut text = String::new();
                for _ in 0..5 + dice.below(70) {
                    text.push_str(PIECES[dice.below(PIECES.len())]);
                    if dice.below(40) == 0 {
                        text.push_str(&"w".repeat(30 + dice.below(30)));
                    }
                }
                text
            })
            .collect()
    }

    /// Texts that the quick cut is held to the plain one on: prose with its lines, hostile clusters, a word that is too long to wait for, spaces of
    /// other kinds, a return and line feed, the ends (nothing, nothing but spaces), and sixty that are made at random.
    fn texts() -> Vec<String> {
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
        let flag = "\u{1F1F7}\u{1F1FA}";
        let accents = "e\u{301}\u{302}";
        let russian = "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}";
        let lines = [format!("a{family}b {flag}"), format!("{flag}{accents}"), String::new(), "\r".to_string(), format!("{family}{family}"), "x".repeat(70)];
        let mut all = vec![
            "Alpha beta, gamma.\n\n- delta epsilon\n- zeta eta theta iota kappa lambda mu nu xi omicron pi rho sigma tau upsilon phi chi psi omega. ".to_string(),
            format!("a{family}b {flag}{flag} {accents}{accents}x {russian} {family}{family} {flag}"),
            format!("{}\r\n{flag}{flag}{flag}\n{accents}{flag}", lines.join("\n")),
            format!("see {} now and {} too", "x".repeat(300), "y".repeat(MOST_WORD)),
            format!("{} {}\n{}", "w".repeat(MOST_WORD + 1), "v".repeat(MOST_WORD), "u".repeat(MOST_WORD - 1)),
            "tab\tand\u{a0}no-break\u{2003}and em space, then more words after them ".repeat(3),
            "one\r\ntwo\r\n\r\nthree".to_string(),
            "   ".to_string(),
            "\n\n".to_string(),
            String::new(),
            "a".to_string(),
        ];
        all.extend(random_texts(60));
        all
    }

    #[test]
    fn a_cut_looks_only_at_its_own_line_and_agrees_with_a_look_from_the_start_of_the_text() {
        for text in texts() {
            for chars in 0..=chars_of(&text) + 2 {
                let at = place_of(&text, Place::START, chars);
                let from_the_start = chars_of(graphemes::head(&text, chars));
                assert_eq!(whole_place(&text, at).chars, from_the_start, "{chars} in {text:?}: a look at the line and a look from the start of the text differ");
                assert_eq!(whole_clusters(&text, chars), from_the_start);
            }
        }
    }

    #[test]
    fn the_quick_cut_is_the_plain_cut_at_every_count_of_every_text() {
        for text in texts() {
            let mut from = Place::START;
            for chars in 0..=chars_of(&text) + 3 {
                let plain = cut_at(&text, chars);
                // Looked for from the start, and from the place that the last count ended at, as a Thread's frames do.
                for hint in [Place::START, from] {
                    let got = cut_place(&text, hint, chars);
                    assert_eq!(got.bytes, plain, "{chars} in {text:?}: the cut is at byte {} and the plain one at {plain}", got.bytes);
                    assert_eq!(got.chars, chars_of(&text[..plain]), "{chars} in {text:?}: the count and the byte place disagree");
                }
                from = cut_place(&text, from, chars);
            }
        }
    }

    #[test]
    fn the_quick_cut_of_a_text_that_grows_is_the_plain_cut_of_what_has_been_heard() {
        for text in texts() {
            let total = chars_of(&text);
            let mut from = Place::START;
            // A piece of 1 to 7 chars at a time, and the cut asked for at what the pace is due to show: a few chars behind what came.
            let mut heard = 0;
            let mut step = 1;
            while heard < total {
                heard = (heard + step).min(total);
                step = step % 7 + 1;
                let so_far = &text[..byte_of(&text, heard)];
                for due in [heard.saturating_sub(5), heard.saturating_sub(1), heard] {
                    let got = cut_place(so_far, from, due);
                    assert_eq!(got.bytes, cut_at(so_far, due), "{heard} heard, {due} due, in {text:?}");
                }
                from = cut_place(so_far, from, heard.saturating_sub(2));
            }
        }
    }

    #[test]
    fn a_place_that_does_not_fit_the_text_is_not_trusted() {
        let text = "caf\u{e9} au lait, s'il vous pla\u{ee}t";
        let at = place_of(text, Place::START, 12);
        for from in [
            Place { chars: 3, bytes: 4 },   // inside the two bytes of the accent
            Place { chars: 5, bytes: 999 }, // past the end of the text
            Place { chars: 20, bytes: 3 },  // more chars than are asked for
        ] {
            assert_eq!(place_of(text, from, 12), at, "{from:?} is left and the look is from the start");
        }
        let hint = place_of(text, Place::START, 7);
        assert_eq!(place_of(text, hint, 12), at, "a place of the text is used, and gives the same");
        assert_eq!(place_of(text, Place::START, 400), Place { chars: chars_of(text), bytes: text.len() }, "past the end is the end");
    }

    #[test]
    fn a_text_that_may_go_on_in_the_next_piece_is_known() {
        assert!(may_go_on("one tw"));
        assert!(may_go_on("one 12"));
        assert!(may_go_on("src/client"));
        assert!(may_go_on("it's"));
        assert!(may_go_on("snake_"));
        assert!(!may_go_on("one two "));
        assert!(!may_go_on("one two\n"));
        assert!(!may_go_on("the end."), "a full stop ends its word whole");
        assert!(!may_go_on("one, two)"));
        assert!(!may_go_on("a `b`"));
        assert!(!may_go_on(""));
    }
}
