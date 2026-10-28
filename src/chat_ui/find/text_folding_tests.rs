//! What the find of a Thread does with the words of other alphabets: an item says what was typed when its text, made small as a whole
//! (`str::to_lowercase`: `İ` is `i` and a dot, a sigma that ends a word is `ς`), has the typed words, made small as a whole, in it. The find
//! marks the row and not the letters in it, so there are no marks to check; what is held here is what is found, that nothing panics, a text
//! that is exactly the query, and the bound of CPU for ten thousand items.
use super::*;
use crate::testkit::text_folding_pairs::{self as pairs, Outcome, Pair};

fn said(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn in_thread(pair: &Pair) -> Outcome {
    if matches(&[said(pair.text)], pair.query) == [0] { Outcome::found(Vec::new()) } else { Outcome::not_found() }
}

#[test]
fn the_find_of_a_thread_folds_the_whole_text_and_finds_what_a_reader_sees_in_it() {
    let golden = "YYY--Y---Y--Y--YYY--Y-YYYYYYY--Y--Y---YY-Y-YY-YYYYYYY--YY--";
    let deviations = [
        "ru_short_i_two_in_text",
        "ru_short_i_two_in_query",
        "tr_dotted_capital_for_i",
        "tr_i_for_dotted_capital",
        "vi_stacked_apart_in_text",
        "vi_stacked_apart_in_query",
        "ko_jamo_query_for_syllables",
        "ko_syllable_query_for_jamo",
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
        "no_break_space_typed_as_space",
    ];
    pairs::run("thread find", &golden, &deviations, in_thread);
}

#[test]
fn a_text_that_is_exactly_the_query_is_found_whatever_the_query_does_when_it_is_made_small() {
    // A capital that grows when it is made small (`İ` is two bytes and its small form is three) must not make the text shorter than the
    // query: the test that the text is long enough is for what is plain.
    for text in ["İ", "İstanbul", "Ⱥ", "ȺȾ", "AİB", "İİİİ"] {
        assert_eq!(matches(&[said(text)], text), [0], "{text:?} is not found by itself");
        assert_eq!(matches(&[said(&format!("a {text} b"))], text), [0], "{text:?} in a sentence");
    }
}

#[test]
fn ten_thousand_items_are_looked_through_in_a_bounded_time() {
    let items: Vec<Item> = pairs::entries(10_000).iter().map(|text| said(text)).collect();
    pairs::within("thread find", 6, || {
        for query in pairs::QUERIES {
            let found = matches(&items, query);
            assert!(found.windows(2).all(|two| two[0] < two[1]), "{query:?}: in order");
        }
    });
}
