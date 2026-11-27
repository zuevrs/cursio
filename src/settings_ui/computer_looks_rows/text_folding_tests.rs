//! What the field that narrows the list of computers does with a name that is typed in other letters than the list has it (the audit `night_text_folding_and_unicode_search`): a capital is its
//! small letter, a letter in one character is the same letter in two, a dotted capital `İ` is read as the `i` that a keyboard has.

use super::matches_filter;

const CAFE_ONE: &str = "Caf\u{e9}";
const CAFE_TWO: &str = "Cafe\u{301}";
const ISTANBUL_DOTTED: &str = "\u{130}stanbul";
const SHORT_I_ONE: &str = "\u{419}\u{43e}\u{434}";
const SHORT_I_TWO: &str = "\u{418}\u{306}\u{43e}\u{434}";

#[test]
fn a_computer_is_found_by_its_name_in_any_case_and_in_either_spelling_of_a_letter() {
    let mut missed = Vec::new();
    for (typed, name) in [
        ("istanbul", ISTANBUL_DOTTED),
        ("\u{130}stanbul", "istanbul"),
        ("\u{130}STANBUL", "Istanbul"),
        ("cafe\u{301}", CAFE_ONE),
        ("caf\u{e9}", CAFE_TWO),
        ("\u{439}\u{43e}\u{434}", SHORT_I_TWO),
        ("\u{438}\u{306}\u{43e}\u{434}", SHORT_I_ONE),
        ("\u{436}\u{438}\u{440}\u{430}\u{444}", "\u{416}\u{418}\u{420}\u{410}\u{424}"),
        ("\u{3bf}\u{3b4}\u{3bf}\u{3c2}", "\u{39f}\u{394}\u{39f}\u{3a3}"),
        ("\u{39f}\u{394}\u{39f}\u{3a3}", "\u{3bf}\u{3b4}\u{3bf}\u{3c2}"),
    ] {
        if !matches_filter(typed, name, "") {
            missed.push((typed, name));
        }
    }
    assert!(missed.is_empty(), "typed, and the name it did not find: {missed:?}");
}

#[test]
fn a_computer_is_found_by_where_ssh_goes_to_it_in_any_case_and_what_is_typed_may_have_blanks_round_it() {
    assert!(matches_filter("  EXAMPLE ", "build", "Build.Example.com"));
    assert!(matches_filter("", "build", "example.com"), "nothing typed names every computer");
    assert!(matches_filter("   ", "build", "example.com"));
    assert!(!matches_filter("zzz", "build", "example.com"));
}

/// A plain `e` does not name `é`, whichever way that letter is written, and `е` does not name `ё`: the filter reads letters, and a mark makes another letter.
#[test]
fn a_letter_with_a_mark_is_not_the_letter_without_it_in_either_spelling() {
    assert!(!matches_filter("cafe", CAFE_ONE, ""));
    assert!(!matches_filter("cafe", CAFE_TWO, ""), "a letter and its mark apart is the letter that one character is");
    assert!(!matches_filter("\u{435}\u{43b}\u{43a}\u{430}", "\u{401}\u{43b}\u{43a}\u{430}", ""));
}

/// Ten thousand computers named as a person names them (the table's texts, numbered, and four that are long and hostile) narrowed by each query of the time bound take no more than a few
/// seconds of the processor.
#[test]
fn ten_thousand_computers_are_narrowed_within_the_bound() {
    use crate::testkit::text_folding_pairs as pairs;
    let names = pairs::entries(10_000);
    pairs::within("computers filter", 10, || {
        let mut found = 0usize;
        for typed in pairs::QUERIES {
            for name in &names {
                found += usize::from(matches_filter(typed, name, name));
            }
        }
        std::hint::black_box(found);
    });
}