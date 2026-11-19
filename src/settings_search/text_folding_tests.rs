//! What the search of the settings does with the words of other alphabets. It folds each character by itself (`lower`, which is `fold::letter`: `char::to_lowercase`,
//! and the sigma that ends a word is the sigma of the middle, b2728), reads a label as words and lets a word of six letters or more be a letter wrong (which is why
//! `Müller` is found by `muller` here and nowhere else: by the wrong letter, not by folding). Its marks are ranges of the characters of the
//! label, which the window turns into bytes (`settings_ui`: `at[mark.start]..at[mark.end]`), and are held here as the shared test holds every
//! mark: between characters of the label, in order, not empty.
use super::*;
use crate::testkit::text_folding_pairs::{self as pairs, Outcome, Pair, byte_ranges};

fn entry(label: &str) -> Entry<'_> {
    Entry { page: "General", label, detail: "", keywords: "" }
}

fn in_settings(pair: &Pair) -> Outcome {
    let hits = rank(pair.query, &[entry(pair.text)]);
    match hits.first() {
        Some(hit) => Outcome::found(byte_ranges(pair.text, &hit.marks)),
        None => Outcome::not_found(),
    }
}

#[test]
fn the_search_of_the_settings_folds_each_letter_and_marks_what_it_found_between_characters() {
    let golden = "YYY--Y---YYYY--YYY--YYYYYYYYY--Y--Y---YY-Y-YY-YYYYYYY--YYYY";
    let deviations = [
        "ru_short_i_two_in_text",
        "ru_short_i_two_in_query",
        "vi_stacked_apart_in_text",
        "vi_stacked_apart_in_query",
        "ko_jamo_query_for_syllables",
        "ko_syllable_query_for_jamo",
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
    ];
    pairs::run("settings search", golden, &deviations, in_settings);
}

/// b2728: a sigma that ends a word is the sigma that stands in the middle of one, and the dotted capital of Turkish is the `i`, whichever way round. The two words of four letters
/// (`ΟΔΟΣ`, `οδος`) are shorter than the words that may have a letter wrong, so it is the fold that finds them and nothing else.
#[test]
fn the_search_of_the_settings_reads_a_final_sigma_as_a_sigma_and_the_dotted_capital_as_an_i() {
    let wanted = ["tr_dotted_capital_for_i", "tr_i_for_dotted_capital", "el_final_sigma_for_capital", "el_capital_for_final_sigma", "el_medial_and_final_sigma"];
    let missed: Vec<&str> = wanted.into_iter().filter(|name| !in_settings(pairs::PAIRS.iter().find(|pair| pair.name == *name).expect("a pair of the table")).found).collect();
    assert!(missed.is_empty(), "not found in the settings: {missed:?}");
}

#[test]
fn the_marks_of_every_hit_are_ranges_of_the_characters_of_the_label() {
    for pair in pairs::PAIRS {
        for hit in rank(pair.query, &[entry(pair.text)]) {
            let chars = pair.text.chars().count();
            for mark in &hit.marks {
                assert!(mark.start < mark.end && mark.end <= chars, "{}: {mark:?} in {chars} characters", pair.name);
            }
        }
    }
}

#[test]
fn ten_thousand_rows_are_looked_through_in_a_bounded_time() {
    let labels = pairs::entries(10_000);
    let entries: Vec<Entry> = labels.iter().map(|label| entry(label)).collect();
    pairs::within("settings search", 8, || {
        for query in pairs::QUERIES {
            let hits = rank(query, &entries);
            assert!(hits.windows(2).all(|two| two[0].score >= two[1].score), "{query:?}: best first");
        }
    });
}
