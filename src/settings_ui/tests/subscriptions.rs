//! The data of the Subscriptions page (`build280_subscriptions_place`, the owner's A812), which is no page of the list now: where it stands and what its own words are. The plans are not drawn in Settings any
//! more (they are at the foot of the tab list and under the field of a Thread: `limits::at_hand`), so what a plan card was given and the order of the cards are gone from here. No window is drawn here
//! (`window_tests/subscriptions.rs` draws the page).

use super::*;

#[test]
fn the_pages_of_usage_and_limits_and_of_the_accounts_have_no_row_in_the_list_because_the_card_of_each_agent_has_what_they_held() {
    assert_eq!(
        (Page::Subscriptions.title(), Page::Subscriptions.name()),
        // Mended to the new fact (fix417, his A852, rule 8): the title is Usage and limits; the name that scripts open it by is the same. The group `Agents` that the page also had is gone with the groups.
        ("Usage and limits", "subscriptions".to_string())
    );
    // Mended to the new fact (one card for each agent): the accounts are a part of the card of their agent and the plans are another, so neither page has a row of its own, as the sheet of Customize has none;
    // what they held is drawn on the page of the agents, and a door that opened one of them opens that page.
    assert!(!Page::Subscriptions.listed() && !Page::Accounts.listed(), "what the pages held is drawn on the page of the agents");
    assert!(!Page::listed_pages().contains(&Page::Subscriptions) && !Page::listed_pages().contains(&Page::Accounts));
}

#[test]
fn the_notes_of_the_plans_say_this_computer_and_a_computer_that_is_not_reached() {
    assert!(subscriptions_page::HERE_ONLY.contains("this computer"));
    assert!(subscriptions_page::AWAY.contains("not reached"));
}
