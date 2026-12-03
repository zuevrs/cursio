//! Words typed in any order find the row that has them all: Rex Beta's search takes each word of the query on its own, and a row must have every one
//! (`tab new` is `New tab`). The query as typed still comes first, and a row that lacks one of the words is not found.

use super::*;

fn titles<'a>(query: &str, rows: &[Cand<'a>]) -> Vec<&'a str> {
    rank(query, rows.iter().copied(), 20).best.iter().map(|found| rows[found.at].title).collect()
}

#[test]
fn words_typed_in_the_other_order_find_the_row_that_has_them_all() {
    let rows = [
        Cand { title: "New tab", detail: "", keywords: "" },
        Cand { title: "Close tab", detail: "", keywords: "" },
        Cand { title: "Split right", detail: "", keywords: "" },
    ];
    assert_eq!(titles("tab new", &rows), ["New tab"]);
    assert_eq!(titles("right split", &rows), ["Split right"]);
}

#[test]
fn the_words_may_be_in_different_fields_of_the_row() {
    let rows = [
        Cand { title: "Reopen closed tab", detail: "", keywords: "undo restore bring back" },
        Cand { title: "Close tab", detail: "", keywords: "" },
    ];
    assert_eq!(titles("restore tab", &rows), ["Reopen closed tab"], "`restore` is a word of its keywords, `tab` of its title");
}

#[test]
fn a_row_that_lacks_one_of_the_words_is_not_found_and_the_query_as_typed_still_stands_first() {
    let rows = [
        Cand { title: "Close tab", detail: "", keywords: "" },
        Cand { title: "New tab", detail: "", keywords: "" },
        Cand { title: "Tab, new window", detail: "", keywords: "" },
    ];
    assert!(titles("tab zebra", &rows).is_empty());
    assert_eq!(titles("new tab", &rows).first(), Some(&"New tab"));
}

#[test]
fn the_english_name_of_a_row_that_wears_another_language_takes_the_words_in_any_order_too() {
    let rows = [(Cand { title: "Новая вкладка", detail: "", keywords: "" }, "New tab")];
    let found = rank_keyed("tab new", rows.iter().copied(), 20, Reach::Any);
    assert_eq!(found.best.len(), 1, "the title that is shown has none of the words, the name the code gave it has both");
}

#[test]
fn a_row_found_word_by_word_stands_after_a_title_that_has_the_query_even_when_only_its_letters_are_strewn() {
    let rows = [
        Cand { title: "Show the top buttons only on hover", detail: "", keywords: "always tab list" },
        Cand { title: "Always show the tab list", detail: "", keywords: "" },
    ];
    assert_eq!(titles("always show tab list", &rows), ["Always show the tab list", "Show the top buttons only on hover"]);
}

#[test]
fn a_list_of_what_is_meant_does_not_take_a_row_that_is_only_found_word_by_word() {
    // The words are in two fields of the row and none of them has the query: found word by word, and no more.
    let rows = [(Cand { title: "Tab", detail: "", keywords: "new" }, "")];
    assert_eq!(rank_keyed("tab new", rows.iter().copied(), 20, Reach::Any).best.len(), 1);
    assert!(rank_keyed("tab new", rows.iter().copied(), 20, Reach::Meant).best.is_empty());
    // MENDED to the new fact (b5158): a title that has every word of the query whole, in any order, is what is meant (`tab new` is `New tab`), as it stands above the strewn ones.
    let title = [(Cand { title: "New tab", detail: "", keywords: "" }, "")];
    assert_eq!(rank_keyed("tab new", title.iter().copied(), 20, Reach::Meant).best.len(), 1);
}
