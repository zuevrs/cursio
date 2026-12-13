//! The data of the Subscriptions page (`build280_subscriptions_place`, the owner's A812): where the page stands in the list of pages and what the page's own words are. The plans are not drawn in Settings any
//! more (they are at the foot of the tab list and under the field of a Thread: `limits::at_hand`), so what a plan card was given and the order of the cards are gone from here. No window is drawn here
//! (`window_tests/subscriptions.rs` draws the page).

use super::*;

#[test]
fn the_page_of_usage_and_limits_has_no_row_in_the_list_because_the_accounts_page_draws_what_it_holds() {
    assert_eq!(
        (Page::Subscriptions.title(), Page::Subscriptions.name()),
        // Mended to the new fact (fix417, his A852, rule 8): the title is Usage and limits; the name that scripts open it by is the same. The group `Agents` that the page also had is gone with the groups.
        ("Usage and limits", "subscriptions".to_string())
    );
    // Mended to the new fact (the calm Accounts page, rule 8): the accounts and what follows them are ONE page, so this one has no row of its own, as the sheet of Customize has none.
    assert!(!Page::Subscriptions.listed() && Page::Accounts.listed(), "what the page holds is drawn on the page of the accounts");
    assert!(!Page::listed_pages().contains(&Page::Subscriptions));
}

#[test]
fn the_page_says_what_it_is_in_one_sentence() {
    // The pin that the lead says `resets` is DELETED (a word of the window, rule 8): the plans left Settings, and the page says what it holds now: what was used, and how limits are shown.
    assert!(subscriptions_page::WHAT_IT_IS.contains("used") && subscriptions_page::WHAT_IT_IS.contains("limits"));
    assert!(subscriptions_page::HERE_ONLY.contains("this computer"));
    assert!(subscriptions_page::AWAY.contains("not reached"));
}
