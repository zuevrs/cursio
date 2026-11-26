//! The card a row is in, for the rows whose own title does not say what they are about: "Size", "Family" and "Weight" are about the
//! terminal's font only because of the card they stand in, and a search for "font" lists them among rows of other pages, one of them
//! another "size". A result that was found by something else than its title (the card's words, the page's name) says its card in
//! small text beside the title (`P2-15`); a result whose title was looked for says nothing more, as the title is the answer.
//!
//! The list is by hand and short on purpose: a row that names what it is ("Fallback fonts", "Scrollback lines") needs no card, and a
//! card is listed when its rows are bare words. `the_cards_that_are_named_in_a_result_are_the_headings_the_rows_stand_under` keeps it
//! true to the pages: a heading that is renamed, or a row that moves out of its card, fails there and does not go on telling lies.

use super::Page;

/// A page, the heading of a card on it, and the titles of its rows that are bare words.
pub(super) const BARE_ROWS: &[(Page, &str, &[&str])] = &[
    (Page::Terminal, tr_const!("Terminal font"), &[tr_const!("Family"), tr_const!("Size"), tr_const!("Line height"), tr_const!("Ligatures"), tr_const!("Weight")]),
    // The calm Tools page (build6_settings_pages2) has no headings, so its two cards here are gone: "What they can do" is the three rows of
    // `What agents may do` and "Try it now" stands under the pointer row of `More`, which says what it is about.
];

/// The card that the row `title` of `page` stands in, if its title is a bare word.
pub(super) fn card_of(page: Page, title: &str) -> Option<&'static str> {
    // The titles listed are the English ones, and the row asked about may be drawn in the window's own words.
    let title = crate::i18n::source(title);
    BARE_ROWS.iter().find(|(of, _, titles)| *of == page && titles.contains(&title)).map(|(_, card, _)| tr!(*card))
}
