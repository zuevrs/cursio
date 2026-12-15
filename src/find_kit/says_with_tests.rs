//! `Matcher::says_with` lets a bar that reads the same texts for each letter that is typed keep the text made small, and a plain ASCII text that cannot have a word with a letter of another script in it is
//! not made small at all. What it says is what `says` says, for every pair of the table of spellings under each of the ways the words are read, and for the texts that have a word the other way
//! round (an ASCII word in a text of another script, and a word of another script in a text of ASCII). The words that are looked for as letters one by one (`spans`, `count_places`) are asked
//! with the words made small once, and say what they said when each letter of them was made small for each text.

use super::*;
use crate::testkit::text_folding_pairs::{PAIRS, QUERIES};

const WAYS: [Options; 4] = [
    Options { case: false, word: false, regex: false },
    Options { case: true, word: false, regex: false },
    Options { case: false, word: true, regex: false },
    Options { case: false, word: false, regex: true },
];

/// The texts that a Thread has that a bar looks in: the ones of the table, and a few more that are of ASCII or not, with the words that are looked for in them.
fn texts() -> Vec<(&'static str, &'static str)> {
    let mut all: Vec<(&str, &str)> = PAIRS.iter().map(|pair| (pair.text, pair.query)).collect();
    for text in ["", "plain ASCII merge words", "Слияние веток: merge of the branches", "\u{412}\u{43a}\u{43b}\u{44e}\u{447}\u{438}\u{442}\u{44c} merge", "K\u{212a}elvin and kelvin", "\u{130}stanbul and istanbul", "\u{3a3}\u{391}\u{3a3} \u{3c3}\u{3b1}\u{3c2}"] {
        for query in ["merge", "Merge", "слияние", "СЛИЯНИЕ", "istanbul", "kelvin", "\u{3c3}\u{3b1}\u{3c2}", "x", "é"] {
            all.push((text, query));
        }
    }
    for &query in QUERIES {
        all.push(("a text with main, жираф, İstanbul and ß in it", query));
    }
    all
}

/// The matcher says the same through `says_with` as through `says`, whatever way the words are read, and the text that it makes small is the one that `fold::lower` makes.
#[test]
fn a_text_is_said_the_same_whether_the_small_form_is_made_by_the_matcher_or_kept_by_the_caller() {
    for (text, query) in texts() {
        for options in WAYS {
            let matcher = Matcher::new(query, options);
            let mut asked = 0;
            let kept = matcher.says_with(text, || {
                asked += 1;
                crate::fold::lower(text)
            });
            assert_eq!(kept, matcher.says(text), "{text:?} for {query:?} under {options:?}");
            assert!(asked <= 1, "the small form is made once: {asked}");
            if !matches!(matcher.how, How::Folded { .. }) || text.is_ascii() {
                assert_eq!(asked, 0, "{text:?} for {query:?} under {options:?} has no use for the small form of the text");
            }
        }
    }
}

/// A plain ASCII text has no letter of another script, so it cannot say a word that has one: it is not made small to be sure of that.
#[test]
fn a_word_with_a_letter_of_another_script_is_not_in_a_text_of_plain_ascii() {
    let matcher = Matcher::new("слияние", Options::default());
    assert!(!matcher.says("merge of the branches"));
    assert!(matcher.says("Слияние веток"));
    // The Kelvin sign is small as a `k`, and a text that has it says a word with a `k` though it is no ASCII; the word `K` made small is `k` and is plain ASCII.
    assert!(Matcher::new("kelvin", Options::default()).says("\u{212a}elvin"));
    assert!(Matcher::new("\u{212a}elvin", Options::default()).says("Kelvin"));
}

/// The places of a text are the same when the letters of the words are made small once for the matcher: a line that says the words with a capital, a Cyrillic one, a final sigma.
#[test]
fn the_places_of_the_words_in_a_line_are_where_they_were_with_the_words_made_small_once() {
    let matcher = Matcher::new("слияние", Options::default());
    let line = "Слияние веток и слияние тегов, СЛИЯНИЕ";
    let at = |needle: &str| line.match_indices(needle).map(|(start, found)| start..start + found.len()).collect::<Vec<_>>();
    assert_eq!(matcher.spans(line), [at("Слияние")[0].clone(), at("слияние")[0].clone(), at("СЛИЯНИЕ")[0].clone()]);
    assert_eq!(matcher.count_places(line), 3);
    let sigma = Matcher::new("\u{3c3}\u{3b1}\u{3c2}", Options::default());
    assert_eq!(sigma.count_places("\u{3a3}\u{391}\u{3a3} \u{3c3}\u{3b1}\u{3c2} \u{3c3}\u{3b1}\u{3c3}"), 3, "the sigma of the end of a word is the sigma of the middle");
}
