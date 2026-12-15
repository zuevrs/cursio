//! A word of the settings typed with the layout of the other language on (`еруьу` is `theme`, `ntvf` is `тема`): the search asks the same keys on the other layout where the words as they were
//! typed go with no row (`fuzzy::other_layout`), so that what a query finds as typed is what it always found.
use super::*;

fn entry(label: &str) -> Entry<'_> {
    Entry { page: "Appearance", label, detail: "", keywords: label }
}

fn order(query: &str, entries: &[Entry]) -> Vec<usize> {
    rank(query, entries).into_iter().map(|hit| hit.index).collect()
}

#[test]
fn a_word_typed_on_the_other_layout_finds_the_row_it_meant() {
    let entries = [entry("Color scheme"), entry("Theme"), entry("Tabs"), entry("Тема")];
    assert_eq!(order("еруьу", &entries), [1], "the keys of `theme` typed on the Russian layout");
    assert_eq!(order("ефиы", &entries), [2]);
    assert_eq!(order("ЕРУЬУ", &entries), [1], "a capital is the same keys");
    assert_eq!(order("ntvf", &entries), [3], "the keys of `тема` typed on the English layout");
    // The letters that were found are marked in the label, as for a query that was typed as it was meant.
    let whole = 0..5;
    assert_eq!(rank("еруьу", &entries)[0].marks, [whole]);
}

#[test]
fn what_a_query_finds_as_typed_is_what_it_finds_and_a_query_that_cannot_be_read_as_the_other_layout_is_left_alone() {
    // The words as typed go with a row, so the keys of the other layout are not asked: `Src` is not offered for `ыкс`, nor `ntvf` for `тема`.
    assert_eq!(order("ыкс", &[entry("ыкс tool"), entry("Src")]), [0]);
    assert_eq!(order("тема", &[entry("ntvf"), entry("Тема")]), [1]);
    let entries = [entry("Color scheme"), entry("Theme")];
    // The letters of both layouts, digits and marks alone, and nothing at all have no second form.
    for query in ["theme еруьу", "123", "[];',.", "", "   "] {
        assert!(order(query, &entries).is_empty(), "{query:?}");
    }
}
