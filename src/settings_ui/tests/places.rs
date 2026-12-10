//! The page `Places` of the settings (`places_page.rs`, b2703): its place in the list of pages, its name and picture, and the sentence that says what it is for. What it is made of is
//! in `places_page_tests.rs`, and what it draws and does is in `window_tests/places_page.rs`.

use super::*;
// The module of `page_leads.rs` among these tests is called `page_leads` too, and `use super::*` brings it in over the page's own: the page's module is named in full.
use crate::settings_ui::page_leads;

#[test]
fn the_page_stands_after_the_plugins_behind_the_fold_and_has_a_name_and_a_picture_of_its_own() {
    // The page is the last variant of the enum, so that no page moved its place in it (a place that a person kept, `last_page_idx`, is a number of the running program only), and
    // the list has it behind the fold, after the plugins.
    let at = |page: Page| Page::ALL.iter().position(|known| *known == page).expect("a page of the list");
    assert_eq!(at(Page::Places), at(Page::Plugins) + 1);
    assert_eq!(Page::ALL.last().copied(), Some(Page::About), "About stays the last row of the list");
    assert!(Page::Places.listed(), "it has a row in the list, on a Mac and on Windows");
    assert_eq!((Page::Places.title(), Page::Places.name().as_str()), ("Places", "places"));
    // MENDED to the NEW fact (the calm list has no groups with a name): the page is one of those behind the fold `Advanced`.
    assert_eq!(Page::Places.cluster(), calm::Cluster::Advanced);
    let icon = Page::Places.icon();
    assert!(
        Page::listed_pages().into_iter().filter(|page| *page != Page::Places).all(|page| page.icon() != icon),
        "a picture that no other page wears: {icon}"
    );
}

#[test]
fn the_page_has_a_lead_that_fits_the_head_and_the_search_finds_the_page_by_a_word_of_it() {
    let lead = page_leads::lead_of(Page::Places);
    assert!(lead.ends_with('.') && !lead.is_empty(), "{lead:?}");
    assert!(lead.chars().count() <= page_leads::MOST, "{} letters: {lead}", lead.chars().count());
    assert_eq!(lead.matches(". ").count(), 0, "one sentence: {lead}");
    let found = page_leads::found_by_lead("plugin", |_| false);
    assert!(found.iter().any(|hit| hit.page == Page::Places && hit.detail == lead), "the page is found by a word of its lead");
}
