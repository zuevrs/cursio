//! The Diagnostics page of the settings (`diagnostics_page.rs`, b2609): its place in the list of pages, its name and picture, the sentence that says what it is for, and
//! the small rules of how it inks what it says. What it tells of the agents, the server, the logs and the plugins is in `doctor/standing_tests.rs`, and what it draws and
//! does is in `window_tests/diagnostics.rs`.

use super::*;
// The module of `page_leads.rs` among these tests is called `page_leads` too, and `use super::*` brings it in over the page's own: the page's module is named in full.
use crate::doctor::standing::Hooks;
use crate::settings_ui::page_leads;

#[test]
fn the_page_stands_just_before_about_which_stays_last_and_has_a_name_and_a_picture_of_its_own() {
    // The page is the last of the list of the enum, so that no page moved among the others when it came (`Page::ALL` keeps About last: a place that a person kept is a number).
    assert_eq!(Page::ALL[Page::ALL.len() - 2], Page::Diagnostics);
    assert_eq!(Page::ALL.last().copied(), Some(Page::About));
    assert!(Page::Diagnostics.listed(), "it has a row in the list");
    assert_eq!((Page::Diagnostics.title(), Page::Diagnostics.name().as_str()), ("Diagnostics", "diagnostics"));
    // It is listed with About, in the group that has no word over it.
    assert_eq!(Page::Diagnostics.group(), Page::About.group());
    assert_eq!(Page::Diagnostics.group_name(), None);
    let icon = Page::Diagnostics.icon();
    assert!(
        Page::listed_pages().into_iter().filter(|page| *page != Page::Diagnostics).all(|page| page.icon() != icon),
        "a picture that no other page wears: {icon}"
    );
}

#[test]
fn the_page_has_a_lead_that_fits_the_head_and_the_search_finds_the_page_by_a_word_of_it() {
    let lead = page_leads::lead_of(Page::Diagnostics);
    assert!(lead.ends_with('.') && !lead.is_empty(), "{lead:?}");
    assert!(lead.chars().count() <= page_leads::MOST, "{} letters: {lead}", lead.chars().count());
    let found = page_leads::found_by_lead("report", |_| false);
    assert!(found.iter().any(|hit| hit.page == Page::Diagnostics && hit.detail == lead), "the page is found by a word of its lead");
}

#[test]
fn what_is_in_place_is_inked_good_what_needs_a_look_is_care_and_the_rest_is_quiet() {
    use diagnostics_page::{Ink, hooks_ink};
    for care in [Hooks::Silent, Hooks::Stale, Hooks::Missing, Hooks::Unreadable] {
        assert_eq!(hooks_ink(care), Ink::Care, "{care:?}");
    }
    assert_eq!(hooks_ink(Hooks::Installed), Ink::Good);
    for quiet in [Hooks::Itself, Hooks::Absent] {
        assert_eq!(hooks_ink(quiet), Ink::Quiet, "{quiet:?}");
    }
}

#[test]
fn a_title_that_depends_on_what_was_found_is_kept_once_for_the_rows_that_ask_for_it_again() {
    let first = diagnostics_page::kept("a plugin of mine");
    let again = diagnostics_page::kept(&String::from("a plugin of mine"));
    assert!(std::ptr::eq(first, again), "the same text is the same string, so a page drawn each frame does not make a new one each time");
    assert_eq!(diagnostics_page::kept("another"), "another");
    assert_eq!(diagnostics_page::kept(""), "");
}
