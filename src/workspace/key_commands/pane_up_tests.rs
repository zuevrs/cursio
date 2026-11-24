//! When the next command of a key that runs several waits for the pane (b4015): it goes to the pane that has the keyboard once that pane is up, at once where no pane has it, and it waits where
//! the pane that has it is not up yet (a pane that a command has just made). A pane that does not have the keyboard is no matter, up or not.

use super::holder_is_up;

/// A pane as the test says it: whether it has the keyboard, and whether it is up.
type Pane = (bool, bool);

fn is_up(panes: &[Pane]) -> bool {
    holder_is_up(panes, |pane| pane.0, |pane| pane.1)
}

#[test]
fn the_commands_wait_for_the_pane_that_has_the_keyboard_and_for_no_other() {
    // The pane that has the keyboard is up: the next command goes; it is not: it waits, whatever the others are.
    assert!(is_up(&[(false, false), (true, true), (false, false)]), "the pane with the keyboard is up, the others are no matter");
    assert!(!is_up(&[(false, true), (true, false), (false, true)]), "the pane with the keyboard is not up: the others being up does not help");
    assert!(!is_up(&[(true, false)]), "the only pane is not up yet");
    assert!(is_up(&[(true, true)]));
}

#[test]
fn where_no_pane_has_the_keyboard_there_is_nothing_to_wait_for() {
    assert!(is_up(&[]), "no pane at all");
    assert!(is_up(&[(false, false), (false, true)]), "a field of the window has the keyboard, and no pane does");
}
