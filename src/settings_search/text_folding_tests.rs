//! What the search of the settings does with the words of other alphabets. It folds each character by itself (`lower`: the first character of
//! `char::to_lowercase`), reads a label as words and lets a word of six letters or more be a letter wrong (which is why `Müller` is found by
//! `muller` and `ΣΊΣΥΦΟΣ` by `σίσυφος` here and nowhere else: by the wrong letter, not by folding). Its marks are ranges of the characters of the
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
    let golden = "YYY--Y---YYYY--YYY--YY--YYYYY--Y--Y---YY-Y-YY-YYYYYYY--YYYY";
    let deviations = [
        "ru_short_i_two_in_text",
        "ru_short_i_two_in_query",
        "el_final_sigma_for_capital",
        "el_capital_for_final_sigma",
        "vi_stacked_apart_in_text",
        "vi_stacked_apart_in_query",
        "ko_jamo_query_for_syllables",
        "ko_syllable_query_for_jamo",
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
    ];
    pairs::run("settings search", &golden, &deviations, in_settings);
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
