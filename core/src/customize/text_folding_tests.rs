//! How the rows of a pill of Customize are grouped and ordered by name. The key of a row is the name in the small letters of `str::to_lowercase`, and the rows go by the bytes of that key.
//! What that makes of capitals, of a letter kept whole or in two parts, and of the alphabets is pinned here as it is: another order or another grouping changes the rows a person sees,
//! so the better ones are for the owner to choose, and this holds the ones there are.

use super::*;

fn entry(name: &str) -> Entry {
    Entry {
        kind: Kind::Skills,
        name: name.to_string(),
        about: String::new(),
        scope: Scope::User,
        source: Source::Own,
        agent: None,
        readers: Vec::new(),
        file: None,
        stamp: (0, 0),
        reading: Reading::Read,
        note: String::new(),
        switch: ServerSwitch::None,
    }
}

/// The names of the rows that `names` make, in the order of the pill.
fn rows_of(names: &[&str]) -> Vec<String> {
    let mut list = Customize::default();
    list.entries[Kind::Skills.index()] = names.iter().map(|name| entry(name)).collect();
    list.rows(Kind::Skills).into_iter().map(|row| row.name).collect()
}

#[test]
fn the_rows_go_by_the_bytes_of_the_name_in_small_letters_whatever_order_the_things_were_found_in() {
    let found = ["zeta", "Beta", "alpha", "9 lives", "10 lives", "_private", "-dash"];
    let want = ["-dash", "10 lives", "9 lives", "_private", "alpha", "Beta", "zeta"];
    assert_eq!(rows_of(&found), want);
    let mut backwards = found;
    backwards.reverse();
    assert_eq!(rows_of(&backwards), want, "one order, whichever way the entries came");
}

#[test]
fn two_names_that_differ_only_in_case_are_one_row_that_has_the_name_of_the_first_found() {
    assert_eq!(rows_of(&["Deploy", "deploy", "DEPLOY"]), ["Deploy"]);
    assert_eq!(rows_of(&["deploy", "Deploy"]), ["deploy"]);
    // In any alphabet, and a Greek capital sigma is the small one at the end of a word too, as `to_lowercase` makes of it.
    assert_eq!(rows_of(&["\u{418}\u{43d}\u{438}\u{442}", "\u{438}\u{43d}\u{438}\u{442}"]), ["\u{418}\u{43d}\u{438}\u{442}"]);
    assert_eq!(rows_of(&["\u{39f}\u{394}\u{39f}\u{3a3}", "\u{3bf}\u{3b4}\u{3bf}\u{3c2}"]).len(), 1, "a capital and a small final sigma");
}

#[test]
fn the_capital_of_a_word_is_ordered_where_its_small_letter_is_and_the_alphabets_go_in_the_order_of_their_bytes() {
    // `ё` is after `я` by its bytes, where a Russian list has it after `е`: the order is the bytes' and it is pinned so (a better one is for the owner).
    let names = ["\u{44f}", "\u{451}", "\u{435}", "a", "\u{e4}", "z", "\u{e9}"];
    assert_eq!(rows_of(&names), ["a", "z", "\u{e4}", "\u{e9}", "\u{435}", "\u{44f}", "\u{451}"]);
    assert_eq!(rows_of(&["\u{401}", "\u{42f}"]), ["\u{42f}", "\u{401}"], "the capital `Ё` is after the capital `Я` as the small ones are");
}

#[test]
fn a_letter_kept_whole_and_the_same_letter_in_two_parts_are_two_rows_as_they_always_were() {
    // The key is not put in one form, so `é` and `e` with an acute are two things. Making them one changes what a person sees (a row that was two is one), so it is not done here.
    assert_eq!(rows_of(&["caf\u{e9}", "cafe\u{301}"]), ["cafe\u{301}", "caf\u{e9}"]);
    assert_eq!(rows_of(&["\u{419}\u{43e}\u{434}", "\u{418}\u{306}\u{43e}\u{434}"]).len(), 2);
}

#[test]
fn a_name_that_is_a_capital_sharp_s_a_dotted_capital_or_a_ligature_is_grouped_as_to_lowercase_makes_it() {
    // `ß` is its own letter, `ẞ` is `ß` in small letters, `İ` is `i` with a dot above, the ligature `ﬁ` is not `fi`, and a title case letter is its small one.
    assert_eq!(rows_of(&["Stra\u{df}e", "STRA\u{1e9e}E"]), ["Stra\u{df}e"], "the capital sharp s is the small one");
    assert_eq!(rows_of(&["Strasse", "Stra\u{df}e"]).len(), 2);
    assert_eq!(rows_of(&["\u{130}stanbul", "istanbul"]).len(), 2, "the dotted capital is not a plain i");
    assert_eq!(rows_of(&["\u{fb01}le", "file"]).len(), 2, "a ligature is not its letters");
    assert_eq!(rows_of(&["\u{1c5}", "\u{1c6}", "\u{1c4}"]).len(), 1, "a capital, a small and a title case of one letter");
}

#[test]
fn ten_thousand_names_are_grouped_and_ordered_in_a_bounded_time() {
    use crate::testkit::text_folding_pairs as pairs;
    let names = pairs::entries(10_000);
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    pairs::within("customize rows", 8, || {
        let rows = rows_of(&refs);
        assert!(!rows.is_empty() && rows.len() <= refs.len());
        assert!(rows.windows(2).all(|pair| pair[0].to_lowercase() < pair[1].to_lowercase()), "the rows are in the order of their keys");
    });
}
