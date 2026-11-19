//! What the finder of files (`@` in a Thread, `/` in the one search of the Files panel, the Files kind of a mention) does with the words of other
//! alphabets. `find` makes each word of the query small as a whole (`str::to_lowercase`) and each path small as a whole, and compares them as text
//! (a word that is the name, begins it, is in it, is in the folders, has its letters in the name in that order, or in the whole path), while
//! `marks`, which says which letters to write stronger, makes the path and the words small character by character (`plain`). The two agree
//! where a capital is one character when it is small, and only there: a capital that grows (`İ`) is found by what it grows into and marked as one letter.
use super::*;
use crate::testkit::text_folding_pairs::{self as pairs, Outcome, Pair};

/// The name of a file is the text, in a folder; the marks of the name are what the panel writes stronger in it.
fn in_files(pair: &Pair) -> Outcome {
    let path = format!("docs/{}", pair.text);
    if find(std::slice::from_ref(&path), pair.query, 10) != [0] {
        return Outcome::not_found();
    }
    let first = "docs/".chars().count();
    let places = marks(&path, pair.query);
    Outcome::found(marked_ranges(pair.text, first, &places))
}

#[test]
fn the_finder_of_files_folds_the_words_as_text_and_marks_the_letters_one_for_one() {
    let golden = "YYY--YYYYYYYY--YYY--Y-YYYYYYYYYYYYY---YY-Y-YY-YYYYYYYYYYYYY";
    let deviations = [
        "flag_across_two_flags",
    ];
    let outcomes = pairs::run("files finder", golden, &deviations, in_files);
    // What is marked is the letters of the words, each folded by itself, in the order of the path.
    for (pair, outcome) in pairs::PAIRS.iter().zip(&outcomes) {
        if outcome.marked.is_empty() {
            continue;
        }
        // fix153 t3: both are read in the one form (`crate::fold`): a letter that was two characters is marked whole.
        let one_form = |text: &str| crate::fold::fold(text).text.chars().map(plain).collect::<Vec<char>>();
        let mut typed: Vec<char> = pair.query.split_whitespace().flat_map(one_form).collect();
        let mut marked: Vec<char> = one_form(&outcome.marked_text(pair.text));
        typed.sort_unstable();
        marked.sort_unstable();
        assert_eq!(marked, typed, "{}: the marks are not the letters that were typed", pair.name);
    }
}

#[test]
fn ten_thousand_files_are_looked_through_in_a_bounded_time() {
    let names = pairs::entries(10_000);
    let paths: Vec<String> = names.iter().enumerate().map(|(n, name)| format!("src/{}/{name}", n % 40)).collect();
    pairs::within("files finder", 8, || {
        for query in pairs::QUERIES {
            let (found, total) = find_counted(&paths, query, 50);
            assert!(found.len() <= 50 && found.len() <= total, "{query:?}");
            for at in found.iter().take(5) {
                let places = marks(&paths[*at], query);
                assert!(places.windows(2).all(|two| two[0] < two[1]), "{query:?}: places in order");
            }
        }
    });
}

#[test]
fn a_letter_and_its_mark_apart_are_one_letter_in_the_finder_of_files() {
    pairs::spellings("files finder", in_files);
}

#[test]
fn the_letters_of_a_name_with_a_final_sigma_are_marked_whichever_way_the_sigma_is_typed() {
    // b2849: `marks` makes the path and the words small one character for one, and `plain` was `char::to_lowercase`, which keeps the sigma that ends a word (`ς`) apart from the capital one
    // (`Σ`) and from the one that stands in the middle of a word (`σ`). The finder found `ΟΔΟΣ` for `οδος` (it holds both whole, as `fold::lower`), and the row wrote no letter of it
    // stronger. `fold::letter` makes the three one letter, as the places that mark one for one have it.
    for name in ["el_final_sigma_for_capital", "el_capital_for_final_sigma", "el_medial_and_final_sigma"] {
        let pair = pairs::PAIRS.iter().find(|pair| pair.name == name).expect("the pair is in the table");
        let outcome = in_files(pair);
        assert!(outcome.found, "{name}: the finder does not find it");
        assert_eq!(outcome.marked_text(pair.text).chars().count(), pair.query.chars().count(), "{name}: every letter that was typed is marked in the name");
    }
    // The sigma of the middle of a word typed for the one that ends it, and the other way about: marked letter for letter too.
    let (final_sigma, middle_sigma) = ("\u{3bf}\u{3b4}\u{3bf}\u{3c2}", "\u{3bf}\u{3b4}\u{3bf}\u{3c3}");
    for (name, typed) in [(final_sigma, middle_sigma), (middle_sigma, final_sigma)] {
        let path = format!("docs/{name}");
        assert_eq!(marks(&path, typed).len(), typed.chars().count(), "{typed:?} in {path:?}");
    }
}
