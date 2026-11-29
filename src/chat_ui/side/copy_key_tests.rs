//! What Control and C does in the card of a side question (b4310): the deciding function, with and without a selection, on a PC and on a Mac. Logic only: no window, no key.

use super::copy_key::{ControlC, control_c};

#[test]
fn on_a_pc_the_key_copies_what_is_selected_and_stops_the_answer_only_when_nothing_is() {
    assert_eq!(control_c(true, true), ControlC::Copy, "words are selected: Control and C is the copy, and the answer goes on");
    assert_eq!(control_c(true, false), ControlC::Stop, "nothing is selected: there is nothing to copy, and the key stops the answer");
}

#[test]
fn on_a_mac_control_and_c_stops_the_answer_whatever_is_selected() {
    // The copy of a Mac is Command and C, which the keymap binds to the copy itself; Control and C is the stop alone, with a selection or not.
    assert_eq!(control_c(false, true), ControlC::Stop);
    assert_eq!(control_c(false, false), ControlC::Stop);
}
