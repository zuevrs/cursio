//! The words of the Review menu where no agent is ready: they say what is missing and where to see which agents are, in a sentence that does not end in a full stop (a
//! note's last sentence has none), so that a person who opens the menu in the first hour is not left with a no.

use super::menu::NONE_READY;

#[test]
fn the_review_menu_with_no_agent_ready_says_where_to_see_which_are() {
    assert_eq!(NONE_READY, "No agent is ready to review; Settings, Agents shows which are installed and signed in");
    assert!(!NONE_READY.ends_with('.'), "a note's last sentence has no full stop");
}
