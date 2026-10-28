//! A turn is its number in its session (`build87_thread_first_next`, t2). A Thread that goes on with another agent in its own pane is told by two
//! sessions, each with its own scope, and the numbers of a new session begin again at 1: the turn that an undo took back is the number under the
//! scope of the checkpoint it came from, and the same number in another scope is another turn. What was put back before a switch is still put back
//! after it (the rows of the old turns go on into the new pane with their lines under them).

use super::*;
use crate::chat::How;
use crate::chat_restart::seed_for_switch;

fn user(text: &str) -> Item {
    Item::User { text: text.to_string(), queued: false, files: Vec::new() }
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "done".into(), secs: 1 }
}

fn kept(turn: u32, scope: &str, files: usize) -> Item {
    Item::Checkpoint { turn, scope: scope.into(), root: "/r".into(), files }
}

fn undone(turn: u32, scope: &str) -> Item {
    Item::Undone { turn, scope: scope.into(), again: false, words: "2 files restored".into(), root: "/r".into(), around: None }
}

/// Alpha's two turns, the first of them taken back afterwards (the row of an undo goes where what is new goes, at the end).
fn alphas_turns() -> Vec<Item> {
    vec![user("one"), footer(), kept(1, "alpha", 2), user("two"), footer(), kept(2, "alpha", 1), undone(1, "alpha")]
}

#[test]
fn a_turn_that_was_put_back_is_that_turn_of_its_session_and_no_other() {
    let mut items = alphas_turns();
    assert!(put_back(&items, 1, "alpha"), "the turn that was undone");
    assert!(!put_back(&items, 1, "beta"), "turn 1 of another session is another turn");
    // Beta, the agent that the Thread went on with, has a turn 1 of its own, which was kept.
    items.extend([user("three"), footer(), kept(1, "beta", 3)]);
    assert!(!put_back(&items, 1, "beta"), "Beta's first turn was not put back because Alpha's was");
    assert!(put_back(&items, 1, "alpha"), "and Alpha's still was");
    assert!(!put_back(&items, 2, "alpha"), "Alpha's second turn was not");
}

#[test]
fn a_turn_that_was_put_back_before_a_switch_is_put_back_in_the_thread_that_goes_on() {
    let seed = seed_for_switch(&alphas_turns());
    assert!(put_back(&seed.items, 1, "alpha"), "the row of the undo goes on with the turns: the old turn is not offered again");
    assert!(!put_back(&seed.items, 2, "alpha"), "the turn that was not put back is still there to be");
    assert_eq!(seed.items.iter().filter(|item| matches!(item, Item::Checkpoint { .. })).count(), 2, "both lines of the old turns go on");
    // The window's rows of the old turns keep their order: the undo is after the turns it is of, as it was.
    assert!(matches!(seed.items.last(), Some(Item::Undone { turn: 1, .. })), "{:?}", seed.items.last());
}

#[test]
fn a_thread_that_was_told_again_from_a_cut_does_not_keep_the_rows_of_undos() {
    // The seed of a Thread taken back to before a message has no checkpoints (its agent is a new session), so it has no undo either.
    let seed = crate::chat_restart::seed(&alphas_turns(), 7);
    assert!(!seed.items.iter().any(|item| matches!(item, Item::Undone { .. } | Item::Checkpoint { .. })), "{:?}", seed.items);
}
