//! The quiet line under a tab that has models and no Effort row (`foot_words_of`): the reason that the agent's card gives comes first, then that the agent offered no level the last time a Thread of it opened,
//! then that its settings are not known until one does. The line never says what is not known.

use super::foot_words_of;

#[test]
fn the_line_under_a_tab_with_no_effort_row_says_why_where_it_is_known_and_makes_nothing_up() {
    let reason = Some("It has no effort setting.");
    assert_eq!(foot_words_of(reason, false), "It has no effort setting.");
    assert_eq!(foot_words_of(reason, true), "It has no effort setting.", "the card's own words are the better ones, whatever a Thread heard");
    assert_eq!(foot_words_of(None, true), "It offered no effort setting last time.");
    assert_eq!(foot_words_of(None, false), "Settings appear when a Thread opens.");
}

/// Every agent whose card gives a reason says it in a sentence of its own, and none of the three sentences is the one that says nothing is known.
#[test]
fn the_cards_reasons_are_sentences_of_their_own() {
    for id in crate::testkit::vendors::all() {
        let Some(why) = id.spec().menu_notes().no_effort else { continue };
        let said = foot_words_of(Some(why), false);
        assert!(!said.is_empty() && said != foot_words_of(None, false) && said != foot_words_of(None, true), "{}: {said}", id.spec().display_name);
    }
}
