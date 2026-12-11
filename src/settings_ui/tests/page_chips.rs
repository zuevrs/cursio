//! What the chip of a page says in the strip of a narrow window while a search runs: the number of settings found stands after the name only where something was found, as the wide list
//! says a page with nothing found by its dimmed row alone.

use super::*;

#[test]
fn a_page_with_nothing_found_has_its_name_alone_and_a_page_with_hits_says_how_many() {
    assert_eq!(chip_words("General", true, 0), "General", "no zero after the name of a page with nothing found");
    let found = chip_words("General", true, 3);
    assert!(found.starts_with("General") && found.contains('3'), "{found}");
    // Nothing is searched: the strip has the names alone, whatever the counts of the last search were.
    assert_eq!(chip_words("General", false, 3), "General");
    assert_eq!(chip_words("General", false, 0), "General");
}
