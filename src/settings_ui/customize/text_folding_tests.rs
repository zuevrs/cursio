//! What the search of the Customize page does with the words of other alphabets. A row is kept when its name, or what it says of itself, has what was typed, with the letters of
//! both in the one form of `fold::lower` that every search of the window reads a name in (a letter and its mark, typed, are the letter that is one character in a name). The
//! answer is the rows that stay, so there are no marks to check.
use super::*;
use crate::testkit::text_folding_pairs::{self as pairs, Outcome, Pair};

fn in_a_name(pair: &Pair) -> Outcome {
    if said_in(pair.text, "", pair.query) { Outcome::found(Vec::new()) } else { Outcome::not_found() }
}

#[test]
fn the_search_of_the_customize_page_folds_the_whole_name_and_takes_the_query_as_one_piece_of_text() {
    let golden = "YYY--YYY-Y--Y--YYY--Y-YYYYYYYYYYYYY---YY-Y-YY-YYYYYYY--YY--";
    let deviations = ["tr_dotted_capital_for_i", "tr_i_for_dotted_capital", "flag_across_two_flags", "zero_width_space_in_a_word", "no_break_space_typed_as_space"];
    pairs::run("customize search", golden, &deviations, in_a_name);
}

#[test]
fn what_a_row_says_of_itself_is_searched_as_its_name_is_and_nothing_typed_keeps_every_row() {
    assert!(said_in("deploy", "Pushes the \u{419}\u{43e}\u{434} build", "\u{438}\u{306}\u{43e}\u{434}"), "the words of the line are in the one form too");
    assert!(said_in("Caf\u{e9}", "", "cafe\u{301}") && said_in("cafe\u{301}", "", "CAF\u{c9}"));
    assert!(said_in("anything", "at all", "  "), "a query of blanks is no query");
    assert!(!said_in("deploy", "ships it", "review"));
}

#[test]
fn a_letter_and_its_mark_apart_are_one_letter_in_the_search_of_the_customize_page() {
    pairs::spellings("customize search", in_a_name);
}

#[test]
fn ten_thousand_rows_are_looked_through_in_a_bounded_time() {
    let names = pairs::entries(10_000);
    pairs::within("customize search", 8, || {
        for query in pairs::QUERIES {
            let kept = names.iter().filter(|name| said_in(name, "", query)).count();
            assert!(kept <= names.len(), "{query:?}");
        }
    });
}
