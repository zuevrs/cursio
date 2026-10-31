//! The way back from a text in the one form (`super::lower`'s NFC) to the text that is shown: what a place that draws the letters it found
//! in the accent needs (`palette::fuzzy`, the marks of a file name). Only the window has them, so the headless build does not carry this file.
//!
//! The folding is made cluster by cluster (UAX #29, `graphemes::clusters`), so that a piece of the folded text can always be put back where it
//! came from: a stretch of the text that the fold did not touch is where it was, character for character (a search marks the letters that were
//! typed, as it always did), and a letter that the fold changed (`и` and its breve, which is `й` now) is marked as the whole of the cluster that
//! it came from, never the half of it. The same function is run over the query and over the text, so what it makes of a text that no program
//! writes (a mark with no letter) is the same on both sides.

use super::NFC;
use crate::graphemes;
use std::borrow::Cow;
use std::ops::Range;

/// A text in the one form, and where each piece of it that was changed came from.
#[derive(Clone, Debug)]
pub struct Folded<'a> {
    /// The text in NFC. It is the text itself, borrowed and not copied, when the text is plain ASCII or is NFC already (nearly every path and
    /// command), so folding what needs no folding costs one look at it.
    pub text: Cow<'a, str>,
    /// The clusters whose form changed, in the order of the text: where each stood in the folded text and in the original. Empty where the
    /// text is its own fold.
    seams: Vec<Seam>,
}

/// One cluster that the fold changed (`и` and the mark that was one letter after it), by its byte range in each of the two texts.
#[derive(Clone, Debug)]
struct Seam {
    folded: Range<usize>,
    original: Range<usize>,
}

/// `text` in the one form (NFC), with the way back.
pub fn fold(text: &str) -> Folded<'_> {
    if text.is_ascii() || NFC.is_normalized(text) {
        return Folded { text: Cow::Borrowed(text), seams: Vec::new() };
    }
    let mut folded = String::with_capacity(text.len());
    let mut seams = Vec::new();
    for (at, cluster) in graphemes::clusters(text) {
        match NFC.normalize(cluster) {
            Cow::Borrowed(same) => folded.push_str(same),
            Cow::Owned(changed) => {
                seams.push(Seam { folded: folded.len()..folded.len() + changed.len(), original: at..at + cluster.len() });
                folded.push_str(&changed);
            }
        }
    }
    Folded { text: Cow::Owned(folded), seams }
}

impl Folded<'_> {
    /// Whether the folded text is the text itself: no byte of it moved, and a range of one is a range of the other.
    pub fn is_same(&self) -> bool {
        self.seams.is_empty()
    }

    /// Where a byte of the folded text stands in the original: a byte inside a cluster that was changed is the edge of that cluster, the start
    /// of it for the beginning of a range (`end` is false) and its end for the end of one.
    fn back(&self, at: usize, end: bool) -> usize {
        let before = self.seams.partition_point(|seam| seam.folded.end <= at);
        if let Some(seam) = self.seams.get(before).filter(|seam| seam.folded.start < at) {
            return if end { seam.original.end } else { seam.original.start };
        }
        match before.checked_sub(1).map(|last| &self.seams[last]) {
            Some(seam) => seam.original.end + (at - seam.folded.end),
            None => at,
        }
    }

    /// The range of the original text that stands for `range` of the folded text: the same bytes where the fold changed nothing, and where it
    /// changed a cluster (a match of `й` that was `и` and a breve) the whole of that cluster, so that nothing it made is cut in the middle.
    fn original(&self, range: Range<usize>) -> Range<usize> {
        if self.is_same() { range } else { self.back(range.start, false)..self.back(range.end, true) }
    }

    /// The same for places counted in chars (what `palette::fuzzy` says it matched): each char of the folded text that was one of the places
    /// is the chars that it came from, every one of them (a letter that was two chars is two places). In order, once each.
    pub fn original_chars(&self, original: &str, places: &[usize]) -> Vec<usize> {
        if self.is_same() {
            return places.to_vec();
        }
        let starts: Vec<usize> = self.text.char_indices().map(|(at, _)| at).collect();
        let origin: Vec<usize> = original.char_indices().map(|(at, _)| at).collect();
        let mut found: Vec<usize> = Vec::with_capacity(places.len());
        for &place in places {
            let Some(&from) = starts.get(place) else { continue };
            let to = starts.get(place + 1).copied().unwrap_or(self.text.len());
            let bytes = self.original(from..to);
            // The bytes are on edges of characters (a seam is a whole cluster and the rest moves by whole characters), so a search finds each edge.
            let first = origin.partition_point(|at| *at < bytes.start);
            let last = origin.partition_point(|at| *at < bytes.end);
            for char_at in first..last {
                if found.last().is_none_or(|before| char_at > *before) {
                    found.push(char_at);
                }
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::super::SPELLINGS;
    use super::*;
    use crate::testkit::mutate::thread_cpu_time;

    /// Where `needle` first stands in `hay`, both in the one form, as a range of `hay` itself: what a place that draws the stretch it found asks
    /// of `Folded`.
    fn find(hay: &str, needle: &str) -> Option<Range<usize>> {
        if needle.is_empty() {
            return Some(0..0);
        }
        let (hay_folded, needle_folded) = (fold(hay), fold(needle));
        let at = hay_folded.text.find(&*needle_folded.text)?;
        Some(hay_folded.original(at..at + needle_folded.text.len()))
    }

    /// Whether `needle` stands in `hay`, both in the one form.
    fn contains(hay: &str, needle: &str) -> bool {
        fold(hay).text.contains(&*fold(needle).text)
    }

    /// Whether the two texts are the same text in the one form.
    fn same(one: &str, other: &str) -> bool {
        fold(one).text == fold(other).text
    }

    const FAMILY: &str = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    const FLAG: &str = "\u{1f1f7}\u{1f1fa}";

    #[test]
    fn two_spellings_of_one_letter_find_each_other_in_both_directions() {
        for (what, one, other) in SPELLINGS {
            let (hay_one, hay_other) = (format!("a{one}b"), format!("a{other}b"));
            assert_eq!(find(&hay_one, other), Some(1..1 + one.len()), "{what}: the letter and its mark are found in the one character");
            assert_eq!(find(&hay_other, one), Some(1..1 + other.len()), "{what}: the one character is found in the letter and its mark");
            assert!(contains(&hay_other, one) && contains(&hay_one, other), "{what}");
            assert!(same(one, other) && same(other, one), "{what}: the two are one text");
            assert!(!same(one, "x"), "{what}: and nothing else is");
        }
    }

    #[test]
    fn what_is_found_is_the_characters_of_the_original_text_whole() {
        let hay = "r\u{e9}sum\u{e9} et re\u{301}sume\u{301}";
        let found = find(hay, "re\u{301}sume\u{301}").expect("the two are one word");
        assert_eq!(&hay[found], "r\u{e9}sum\u{e9}", "the first spelling is found by the second, from where it begins");
        let tail = find("x re\u{301}sume\u{301} z", "\u{e9}").expect("the one character is found in the letter and its mark");
        assert_eq!(&"x re\u{301}sume\u{301} z"[tail], "e\u{301}", "and what is drawn is the letter and its mark, never the letter alone");
    }

    #[test]
    fn a_letter_that_the_fold_changed_is_marked_whole_and_what_it_left_alone_is_marked_as_it_was_matched() {
        // Nothing to fold: the places are the places, a family or a flag or a letter with its stress mark included.
        for text in [format!("a{FAMILY}b"), format!("x{FLAG}y"), "\u{434}\u{43e}\u{301}\u{43c}".to_string()] {
            let folded = fold(&text);
            assert!(folded.is_same(), "{text:?}");
            assert_eq!(folded.original_chars(&text, &[0, 2]), vec![0, 2], "{text:?}: a place is the character that was matched");
        }
        // A letter that was changed stands for the whole of what it was; the stress mark of the next letter is not a letter that was typed.
        let text = "x\u{438}\u{306}\u{43e}\u{301}y";
        let folded = fold(text);
        assert_eq!(&*folded.text, "x\u{439}\u{43e}\u{301}y");
        assert_eq!(folded.original_chars(text, &[1, 2]), vec![1, 2, 3], "the letter and its mark, then the next letter and not its stress mark");
        let lone = find("x\u{301}z", "\u{301}").expect("a mark that no letter takes up stays a character of its own");
        assert_eq!(lone, 1..3, "and a query that is that mark is the mark, as it always was");
    }

    #[test]
    fn an_empty_query_is_found_everywhere_and_a_mark_that_is_part_of_a_letter_is_not_found_alone() {
        assert_eq!(find("", ""), Some(0..0));
        assert_eq!(find("\u{439}", ""), Some(0..0));
        assert!(contains("e\u{301}", "") && contains("", ""));
        assert_eq!(find("e\u{301}", "\u{301}"), None, "the mark is the letter's now: there is no mark to find in an e with an acute");
        assert_eq!(find("", "\u{439}"), None);
        assert_eq!(find("", "\u{301}"), None, "a query of only a mark finds nothing in nothing, and does not fall over");
    }

    #[test]
    fn text_that_is_ascii_or_is_in_the_form_already_is_borrowed_and_not_copied() {
        for text in ["", "plain ascii 123 / path/to/file.rs", "\u{439}\u{438}\u{43e}", "\u{e9}t\u{e9}", "\u{d55c}\u{ad6d}", FAMILY, FLAG] {
            let folded = fold(text);
            assert!(matches!(folded.text, Cow::Borrowed(_)), "{text:?} was copied");
            assert_eq!(folded.text.as_ptr(), text.as_ptr(), "{text:?} is the text itself");
            assert!(folded.is_same());
        }
        let copied = fold("e\u{301}");
        assert!(matches!(copied.text, Cow::Owned(_)) && !copied.is_same(), "a text that is not in the form is made into it");
    }

    #[test]
    fn the_places_that_a_search_matched_are_the_places_of_the_original_text() {
        let text = "x\u{438}\u{306}y";
        let folded = fold(text);
        assert_eq!(&*folded.text, "x\u{439}y");
        assert_eq!(folded.original_chars(text, &[1]), vec![1, 2], "the letter that was two characters is two places");
        assert_eq!(folded.original_chars(text, &[0, 2]), vec![0, 3], "and the places round it move along");
        assert_eq!(folded.original_chars(text, &[0, 1, 2]), vec![0, 1, 2, 3]);
        let plain = fold("abc");
        assert_eq!(plain.original_chars("abc", &[0, 2]), vec![0, 2]);
        assert_eq!(folded.original_chars(text, &[9]), Vec::<usize>::new(), "a place that is not in the text is no place");
    }

    #[test]
    fn ten_thousand_names_are_searched_in_time_that_grows_with_their_number() {
        let names = |count: usize| -> Vec<String> {
            (0..count)
                .map(|n| if n % 2 == 0 { format!("\u{43e}\u{442}\u{447}\u{435}\u{442}-\u{438}\u{306}-{n}.md") } else { format!("notes-e\u{301}t\u{e9}-{n}.txt") })
                .collect()
        };
        let (small, large) = (names(1_000), names(10_000));
        let work = |all: &[String]| -> usize { all.iter().filter(|name| contains(name, "\u{439}") || contains(name, "\u{e9}t")).count() };
        let mut ratio = f64::INFINITY;
        for _ in 0..3 {
            let began = thread_cpu_time();
            std::hint::black_box(work(&small));
            let small_took = thread_cpu_time().saturating_sub(began).max(std::time::Duration::from_nanos(1));
            let began = thread_cpu_time();
            let found = work(&large);
            let took = thread_cpu_time().saturating_sub(began);
            assert_eq!(found, 10_000, "every one of the names has the letter, in either spelling");
            ratio = ratio.min(took.as_secs_f64() / small_took.as_secs_f64());
        }
        assert!(ratio < 45.0, "ten times the names took {ratio:.1} times the time: expected about 10, not more");
    }
}
