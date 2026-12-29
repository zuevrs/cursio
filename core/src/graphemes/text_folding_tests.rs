//! Where a name or a title is cut for display, held against the four things that a cut by `char`s tears: a family of emoji, a flag, a letter with
//! its stacked marks, and the jamo of a Korean syllable (three `char`s, one letter, what a Mac gives a file name). The audit
//! `night_text_folding_and_unicode_search` found no cut of a name or a title that is drawn which does not go through `head`, `tail` or `middle`,
//! so this is the table that each of them is held against: at every count, the end of a cut is the edge of a cluster, and the cut is as long as the
//! count allows.
use super::*;
use unicode_segmentation::UnicodeSegmentation;

const FAMILY: &str = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";
/// Han, guk and eo as jamo: a lead, a vowel and a tail make a syllable of three `char`s, a lead and a vowel one of two.
const JAMO: &str = "\u{1112}\u{1161}\u{11ab}\u{1100}\u{116e}\u{11a8}\u{110b}\u{1165}";
/// Viet Nam with each mark apart from its letter, as a Vietnamese keyboard that types the marks one by one leaves it.
const STACKED: &str = "Vie\u{323}\u{302}t Nam";

fn hostile() -> Vec<(&'static str, String)> {
    vec![
        ("family", format!("{FAMILY} {FAMILY} {FAMILY}")),
        ("flags", "\u{1F1F7}\u{1F1FA}\u{1F1FA}\u{1F1F8}\u{1F1E9}\u{1F1EA}".to_string()),
        ("jamo", JAMO.repeat(3)),
        ("jamo_after_latin", format!("ab{JAMO}")),
        ("stacked_marks", STACKED.repeat(3)),
        ("a_name_with_an_extension", format!("{JAMO}-{FAMILY}-{STACKED}.md")),
        ("accents_on_cyrillic", "и\u{306}од е\u{308}лка".repeat(3)),
    ]
}

#[test]
fn a_cut_of_the_start_and_of_the_end_is_whole_clusters_and_as_long_as_the_count_allows() {
    for (name, text) in hostile() {
        let edges: Vec<usize> = text.grapheme_indices(true).map(|(at, _)| at).chain(Some(text.len())).collect();
        for most in (0..=text.chars().count() + 2).chain([usize::MAX]) {
            let kept = head(&text, most);
            assert!(text.starts_with(kept) && edges.contains(&kept.len()), "`{name}` at {most}: {kept:?} does not end where a cluster does");
            assert!(kept.chars().count() <= most, "`{name}` at {most}: {kept:?} is longer");
            if let Some(next) = text[kept.len()..].graphemes(true).next() {
                assert!(kept.chars().count() + next.chars().count() > most, "`{name}` at {most}: {kept:?} left room for {next:?}");
            }
            let kept = tail(&text, most);
            assert!(text.ends_with(kept) && edges.contains(&(text.len() - kept.len())), "`{name}` at {most}: {kept:?} does not begin where a cluster does");
            assert!(kept.chars().count() <= most, "`{name}` at {most}: {kept:?} is longer");
            if let Some(before) = text[..text.len() - kept.len()].graphemes(true).next_back() {
                assert!(kept.chars().count() + before.chars().count() > most, "`{name}` at {most}: {kept:?} left room for {before:?}");
            }
        }
    }
}

#[test]
fn a_name_cut_in_the_middle_keeps_both_ends_whole_whatever_the_count() {
    for (name, text) in hostile() {
        let edges: Vec<usize> = text.grapheme_indices(true).map(|(at, _)| at).chain(Some(text.len())).collect();
        for most in 0..=text.chars().count() + 2 {
            let cut = middle(&text, most);
            assert!(cut.chars().count() <= most, "`{name}` at {most}: {cut:?} is longer than the count");
            let Some((start, end)) = cut.split_once('\u{2026}') else {
                assert!(cut == text || cut.is_empty(), "`{name}` at {most}: {cut:?} is neither the name nor nothing");
                continue;
            };
            assert!(text.starts_with(start) && edges.contains(&start.len()), "`{name}` at {most}: the start {start:?} is torn");
            assert!(text.ends_with(end) && edges.contains(&(text.len() - end.len())), "`{name}` at {most}: the end {end:?} is torn");
        }
    }
}

#[test]
fn the_jamo_of_a_syllable_stay_together_and_half_a_syllable_is_not_shown() {
    // Three syllables of 3, 3 and 2 `char`s.
    assert_eq!(JAMO.chars().count(), 8);
    assert_eq!(head(JAMO, 8), JAMO);
    assert_eq!(head(JAMO, 7), &JAMO[..JAMO.char_indices().nth(6).map_or(JAMO.len(), |(at, _)| at)], "the third syllable has two `char`s and one is left");
    assert_eq!(head(JAMO, 5).chars().count(), 3, "the second syllable needs three and two are left");
    assert_eq!(head(JAMO, 2), "", "half a syllable is not shown");
    assert_eq!(tail(JAMO, 2), "\u{110b}\u{1165}");
    assert_eq!(tail(JAMO, 4).chars().count(), 2, "the syllable before it needs three and two are left");
}

#[test]
fn a_letter_that_is_a_letter_and_its_marks_is_cut_whole_or_not_at_all() {
    assert_eq!(head("е\u{308}лка", 1), "", "a Cyrillic `ё` that is `е` and a diaeresis is not cut to the `е`");
    assert_eq!(head("е\u{308}лка", 2), "е\u{308}");
    assert_eq!(head("и\u{306}од", 1), "", "a Cyrillic `й` that is `и` and a breve is not cut to the `и`");
    assert_eq!(tail("код и\u{306}", 1), "", "and not from the end either");
    assert_eq!(tail("код и\u{306}", 2), "и\u{306}");
    assert_eq!(tail("код и\u{306}", 3), " и\u{306}");
    assert_eq!(head(STACKED, 4), "Vi", "the `e` with its two marks is three `char`s and two are left");
    assert_eq!(head(STACKED, 5), "Vie\u{323}\u{302}");
}
