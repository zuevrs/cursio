//! `/fork` typed in a Thread (b4765). The backlog row said that the refusal "cannot branch a Thread from here" is the answer for Cursor Agent, OpenCode, pi, Antigravity and Devin, and names no way. At
//! this head it is the answer for an agent that Cursio does not know as a product, and for no other: `/fork` is the window's own command wherever the agent is one (`builtins`), and it branches the Thread into
//! a new tab, seeded with a brief where the agent has no fork of its own (`workspace::handoff::fork_pane_from`). These tests say that, so that the refusal is never drawn again for the five.

use super::screen_lists_tests::{ADVERTISED, thread_of};
use super::*;
use crate::vendors::VendorId;

#[test]
fn fork_is_the_windows_own_command_for_every_agent_that_cursio_knows_and_never_the_refusal() {
    for id in [VendorId::Cursor, VendorId::OpenCode, VendorId::Pi, VendorId::Antigravity, VendorId::Devin] {
        let who = id.spec().display_name;
        let talk = thread_of(id.spec(), &ADVERTISED);
        assert_eq!(said(&talk, &[], "/fork"), Said::Own(Builtin::Fork, String::new()), "{who}: /fork is run by the window");
        assert!(builtins(&talk).contains(&Builtin::Fork), "{who}: the menu lists it");
    }
}

#[test]
fn the_refusal_to_fork_is_for_a_thread_whose_agent_cursio_does_not_know() {
    let mut talk = thread_of(VendorId::Cursor.spec(), &ADVERTISED);
    talk.who = "An Agent Of Somebody Else".into();
    assert!(talk.terminal().is_none(), "the stand-in is no product of Cursio's");
    assert!(matches!(said(&talk, &[], "/fork"), Said::Cannot(_)), "{:?}", said(&talk, &[], "/fork"));
}
