//! The search of the plugin catalogues (`cursio plugin search`: `rank_catalog_entries`) holds a name with the sigma that ends a word as the window's palette holds it (b2728): the
//! letters of the title one character for one, where a capital `Σ`, `σ` and the `ς` that ends a word are one letter (`fold::letter`), and the second line and the keywords as whole
//! texts (`fold::lower`), where a sigma that ends a word is `ς` in the query and in the text, typed small or in capitals. The headless build once ranked with a copy of the palette's folds
//! (`headless_rank`, which the engine's `fuzzy` took the place of), and the copy folded each character by itself with `char::to_lowercase`, so that a name with a final sigma was not found by the word that a reader types.

use super::*;

/// `οδος`, `ΟΔΟΣ` and `οδοσ`: the word of the road with the sigma that ends it, in capitals, and with the sigma of the middle of a word typed at its end.
const FINAL: &str = "\u{3bf}\u{3b4}\u{3bf}\u{3c2}";
const CAPITALS: &str = "\u{39f}\u{394}\u{39f}\u{3a3}";
const MIDDLE: &str = "\u{3bf}\u{3b4}\u{3bf}\u{3c3}";

fn entry(id: &str, name: &str, description: &str) -> CatalogEntry {
    CatalogEntry {
        id: id.to_string(),
        name: name.to_string(),
        description: description.to_string(),
        source: String::new(),
        reference: None,
        tags: Vec::new(),
        catalog: String::new(),
    }
}

/// The ids of what `query` finds among `entries`, in the order of the ranking.
fn found(query: &str, entries: &[CatalogEntry]) -> Vec<String> {
    rank_catalog_entries(query, entries).into_iter().map(|entry| entry.id).collect()
}

#[test]
fn a_plugin_named_with_a_final_sigma_is_found_by_the_name_typed_with_either_sigma_or_in_capitals() {
    for (name, typed) in [(FINAL, CAPITALS), (CAPITALS, FINAL), (FINAL, MIDDLE), (MIDDLE, FINAL), (CAPITALS, MIDDLE), (MIDDLE, CAPITALS), (FINAL, FINAL), (CAPITALS, CAPITALS)] {
        let entries = [entry("odos", name, "")];
        assert_eq!(found(typed, &entries), ["odos"], "the name {name:?} typed as {typed:?}");
    }
}

#[test]
fn what_a_plugin_says_of_itself_is_found_by_a_word_with_a_final_sigma_typed_small_or_in_capitals() {
    for (said, typed) in [(FINAL, CAPITALS), (CAPITALS, FINAL), (FINAL, FINAL), (CAPITALS, CAPITALS)] {
        let entries = [entry("plain", "Plain", said)];
        assert_eq!(found(typed, &entries), ["plain"], "the description {said:?} typed as {typed:?}");
    }
}
