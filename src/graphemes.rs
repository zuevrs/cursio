//! Where a text may be cut so that nothing a person reads is torn: between whole grapheme clusters (UAX #29), never inside one. A family
//! of emoji is seven `char`s joined, a flag is two, a letter with its accents is as many as it has marks, and a cut made between `char`s
//! leaves half a family, one letter of a flag, or an `e` that lost its accent. Every cut of a person's text (a tab's name, a title, a chip,
//! a line of the rail) asks here where the last whole cluster within its count ends.
//!
//! The unit of a count stays the `char`, as it was (a cell is another matter: a wide letter is two); only the place of the cut moves, to the
//! edge of the last cluster that fits. A cluster that is longer than the count by itself (a family cut to six) leaves nothing: a bare
//! ellipsis is better than half a family.

use unicode_segmentation::UnicodeSegmentation;

/// The longest start of `text` that is whole clusters and has at most `most` chars; the text itself when it has no more than that.
/// It looks at no more than `most + 1` chars of the text, so a cut of a line of 20 MB costs what a cut of a short one does: one char past
/// the count is all a boundary needs from its right (whether the next char joins the cluster before it).
pub fn head(text: &str, most: usize) -> &str {
    if text.len() <= most {
        return text;
    }
    let probe = match text.char_indices().nth(most.saturating_add(1)) {
        Some((at, _)) => &text[..at],
        None => text,
    };
    let mut chars = 0;
    let mut end = 0;
    for (at, cluster) in probe.grapheme_indices(true) {
        chars += cluster.chars().count();
        if chars > most {
            break;
        }
        end = at + cluster.len();
    }
    &text[..end]
}

/// The longest end of `text` that is whole clusters and has at most `most` chars; the text itself when it has no more than that. What
/// comes before the end decides where a cluster begins (a flag is two letters from the start of its run, a family is joined from its first
/// member), so unlike `head` it reads the text from its right to as far as the count needs and no further.
pub fn tail(text: &str, most: usize) -> &str {
    if text.len() <= most {
        return text;
    }
    let mut chars = 0;
    let mut start = text.len();
    for (at, cluster) in text.grapheme_indices(true).rev() {
        chars += cluster.chars().count();
        if chars > most {
            break;
        }
        start = at;
    }
    &text[start..]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::hostile;

    const FAMILY: &str = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";

    #[test]
    fn a_text_that_is_not_longer_than_the_count_is_kept_whole() {
        for text in ["", "abc", "e\u{301}", FAMILY, "\u{1F1F7}\u{1F1FA}"] {
            let chars = text.chars().count();
            assert_eq!((head(text, chars), tail(text, chars)), (text, text), "{text:?}");
            assert_eq!((head(text, usize::MAX), tail(text, usize::MAX)), (text, text), "{text:?}");
        }
    }

    #[test]
    fn a_family_is_kept_whole_or_not_at_all() {
        assert_eq!(FAMILY.chars().count(), 7);
        let text = format!("{FAMILY} home");
        assert_eq!(head(&text, 7), FAMILY);
        assert_eq!(head(&text, 6), "", "half a family is not shown");
        assert_eq!(head(&text, 3), "");
        let text = format!("home {FAMILY}");
        assert_eq!(tail(&text, 7), FAMILY);
        assert_eq!(tail(&text, 6), "");
        assert_eq!(head(&text, 6), "home ");
    }

    #[test]
    fn a_flag_is_two_letters_and_a_run_of_flags_is_cut_between_pairs() {
        let flags = "\u{1F1F7}\u{1F1FA}\u{1F1FA}\u{1F1F8}\u{1F1EF}\u{1F1F5}";
        assert_eq!(head(flags, 4), "\u{1F1F7}\u{1F1FA}\u{1F1FA}\u{1F1F8}");
        assert_eq!(head(flags, 3), "\u{1F1F7}\u{1F1FA}", "a third letter would be the first of another flag");
        assert_eq!(head(flags, 1), "");
        assert_eq!(tail(flags, 3), "\u{1F1EF}\u{1F1F5}");
        // Where a run of letters has an odd one at its start, the pairs begin there: the text "a" then three letters.
        let odd = "a\u{1F1F7}\u{1F1FA}\u{1F1FA}";
        assert_eq!(tail(odd, 2), "\u{1F1FA}", "the last letter has no partner and is a cluster of its own");
    }

    #[test]
    fn a_letter_keeps_its_accents_and_a_skin_tone_and_a_keycap_their_parts() {
        let accents = "e\u{301}e\u{301}e\u{301}";
        assert_eq!(head(accents, 3), "e\u{301}");
        assert_eq!(head(accents, 4), "e\u{301}e\u{301}");
        assert_eq!(head(accents, 1), "");
        assert_eq!(tail(accents, 3), "e\u{301}");
        assert_eq!(head("a\u{300}\u{301}\u{302}\u{303}\u{304}b", 4), "", "a stack of marks is one letter");
        assert_eq!(head("\u{1F44D}\u{1F3FD}x", 1), "");
        assert_eq!(head("\u{1F44D}\u{1F3FD}x", 2), "\u{1F44D}\u{1F3FD}");
        assert_eq!(head("1\u{fe0f}\u{20e3}2", 2), "");
        assert_eq!(head("1\u{fe0f}\u{20e3}2", 3), "1\u{fe0f}\u{20e3}");
        assert_eq!(head("a\r\nb", 2), "a", "a line break of two bytes is one");
    }

    /// The whole table, at every count: what is kept is a start (an end) of the text that ends (begins) where a cluster does, is no longer than
    /// asked, and is as long as it can be: the next cluster would have been too much.
    #[test]
    fn every_hostile_text_is_cut_whole_and_as_long_as_the_count_allows() {
        let counts = (0..=40).chain([100, usize::MAX]);
        for (name, text) in hostile::texts() {
            let edges: Vec<usize> = text.grapheme_indices(true).map(|(at, _)| at).chain(std::iter::once(text.len())).collect();
            for most in counts.clone() {
                let kept = head(&text, most);
                assert!(text.starts_with(kept) && edges.contains(&kept.len()), "`{name}` at {most}: {kept:?} does not end where a cluster does");
                assert!(kept.chars().count() <= most, "`{name}` at {most}: {} chars", kept.chars().count());
                if let Some(next) = text[kept.len()..].graphemes(true).next() {
                    assert!(kept.chars().count() + next.chars().count() > most, "`{name}` at {most}: {kept:?} left room for {next:?}");
                }
                let kept = tail(&text, most);
                assert!(text.ends_with(kept) && edges.contains(&(text.len() - kept.len())), "`{name}` at {most}: {kept:?} does not begin where a cluster does");
                assert!(kept.chars().count() <= most, "`{name}` at {most}: {} chars", kept.chars().count());
                if let Some(before) = text[..text.len() - kept.len()].graphemes(true).next_back() {
                    assert!(kept.chars().count() + before.chars().count() > most, "`{name}` at {most}: {kept:?} left room for {before:?}");
                }
            }
        }
    }

    #[test]
    fn a_line_of_millions_of_marks_is_cut_with_a_look_at_a_few_of_them() {
        // One letter and then a mark after a mark: a cluster as long as the line. `head` reads `most + 1` chars of it and says that the
        // cluster does not fit; it does not read the rest to find where it ends (the same cut on 20 MB would take a long time, not a wrong answer).
        let line = format!("e{}", "\u{301}".repeat(5_000_000));
        assert_eq!(head(&line, 100), "");
        assert_eq!(head(&format!("ab{}", "\u{301}".repeat(1000)), 100), "a");
    }
}
