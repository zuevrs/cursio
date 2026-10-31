//! What the search of the model menu does with the words of other alphabets. The query is cut at white space into words, each word is made small as
//! a whole (`str::to_lowercase`: `İ` is `i` and a dot, a sigma that ends a word is `ς`), and a model stays when every word is in its title, its value
//! or the name of its group, made small as a whole too. A model is found as text: no letters in order, no accent taken off. The list has no marks.
use super::*;
use crate::testkit::text_folding_pairs::{self as pairs, Outcome, Pair};

fn row(title: &str) -> chat_options::ModelRow {
    chat_options::ModelRow { value: "~".into(), title: title.into(), tip: None, thinks: false, group: String::new(), current: false }
}

fn in_a_title(pair: &Pair) -> Outcome {
    if matches(&row(pair.text), &words_of(pair.query)) { Outcome::found(Vec::new()) } else { Outcome::not_found() }
}

#[test]
fn the_search_of_the_model_menu_folds_the_whole_text_and_finds_it_as_text() {
    let golden = "YYY--YYY-Y--Y--YYY--Y-YYYYYYYYYYYYY---YY-Y-YY-YYYYYYY--YYYY";
    let deviations = [
        "tr_dotted_capital_for_i",
        "tr_i_for_dotted_capital",
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
    ];
    pairs::run("model menu list", golden, &deviations, in_a_title);
}

#[test]
fn ten_thousand_models_are_looked_through_in_a_bounded_time() {
    let rows: Vec<chat_options::ModelRow> = pairs::entries(10_000).iter().map(|title| row(title)).collect();
    pairs::within("model menu list", 8, || {
        for query in pairs::QUERIES {
            let words = words_of(query);
            let kept = rows.iter().filter(|one| matches(one, &words)).count();
            assert!(kept <= rows.len(), "{query:?}");
        }
    });
}

#[test]
fn a_letter_and_its_mark_apart_are_one_letter_in_the_search_of_the_model_menu() {
    pairs::spellings("model menu list", in_a_title);
}
