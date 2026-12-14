//! What the head of the card of the helpers counts as at work (b1800): a helper whose Thread is still on its way up (`Bar::event_of`: `Starting`) is at work, as the dot of its own row
//! says, though its Thread has not said a word and so stands as nothing (`Look::Idle`). The head is a plain function of the bar, so no window is opened; what the window draws of it is
//! `window_tests/family_one_box.rs`'s.

use super::*;
use crate::rail::Look;

fn kin(pane: u32, name: &str, look: Look, said: Option<&str>) -> Kin {
    Kin { pane, name: name.into(), look, said: said.map(str::to_string), offers: None, how: None, mark: None, held: None }
}

#[test]
fn the_head_of_a_card_whose_only_helper_is_starting_says_one_working() {
    let bar = Bar::new(vec![kin(4, "builder", Look::Idle, None)], None).with_starting(vec![(4, None)]);
    assert_eq!(bar.head(), "1 worker started \u{b7} 1 working");
    // The folded head says the same where nothing asks.
    assert_eq!(bar.folded_head(), bar.head());
}

#[test]
fn a_helper_that_is_starting_is_counted_with_the_ones_at_work_and_never_with_the_ones_that_are_over() {
    // Two that are starting and one that asks: the head counts all three where each stands.
    let bar = Bar::new(vec![kin(4, "builder", Look::Idle, None), kin(5, "scout", Look::Idle, None), kin(6, "reviewer", Look::Waiting, Some("Run the tests?"))], None)
        .with_starting(vec![(4, Some("Getting omp ready".into())), (5, None)]);
    assert_eq!(bar.head(), "3 workers started \u{b7} 2 working, 1 needs you");
    // One that finished and one that is starting: nothing is over yet, so the head does not say `All done`.
    let bar = Bar::new(vec![kin(4, "builder", Look::Idle, None), kin(5, "scout", Look::Done, None)], None).with_starting(vec![(4, None)]);
    assert_eq!(bar.over_words(), None);
    assert_eq!(bar.head(), "2 workers started \u{b7} 1 working, 1 done");
}

#[test]
fn a_helper_that_stands_as_nothing_and_is_not_starting_is_still_no_one_at_work() {
    let bar = Bar::new(vec![kin(4, "builder", Look::Idle, None)], None);
    assert_eq!(bar.head(), "1 worker started");
    // A start that is told of another pane does not lend its word to this one.
    let bar = Bar::new(vec![kin(4, "builder", Look::Idle, None), kin(5, "scout", Look::Idle, None)], None).with_starting(vec![(5, None)]);
    assert_eq!(bar.head(), "2 workers started \u{b7} 1 working");
}
