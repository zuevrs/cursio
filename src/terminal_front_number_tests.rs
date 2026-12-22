//! What the server's number of the program in front of a pane does to the pane (`Reply::Info::front`, `Terminal::hear_front`): the first number that is heard is what the next is compared with and is no
//! change, each different one after it is a program that took the front, and nothing else moves the count: not the name that is said again, not another name, and not a server that says no number. The pane
//! alone: nothing is started, and the server says what the tests say it says, as in `terminal_info_tests`.

use super::*;
use crate::testkit::wire::pane_info_for_test;
use crate::theme::{Appearance, Theme};
use gpui_kit::{AppContext as _, Entity, TestAppContext};

/// A terminal that is attached to nothing.
fn pane(id: u32, cx: &mut TestAppContext) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &pane_info_for_test(id), palette, cx)));
    session.unregister(id);
    (session, terminal)
}

/// The server says what is in front of the pane, by its name.
fn named(cx: &mut TestAppContext, terminal: &Entity<Terminal>, process: &str) {
    let incoming = Incoming::Info { process: process.to_string(), cwd: None, status: None, ports: Vec::new(), password: false };
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.handle_events(vec![incoming], cx)));
    cx.run_until_parked();
}

/// The server says which program is in front of the pane, by its number.
fn numbered(cx: &mut TestAppContext, terminal: &Entity<Terminal>, run: u32) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.handle_events(vec![Incoming::Front(run)], cx)));
    cx.run_until_parked();
}

fn swaps(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> u32 {
    cx.update(|cx| terminal.read(cx).front_swaps())
}

#[gpui_kit::test]
fn the_first_number_is_no_change_and_each_other_one_after_it_is_a_program_that_took_the_front(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7691, cx);
    assert_eq!(swaps(cx, &terminal), 0, "a pane that was told no number has counted none");
    numbered(cx, &terminal, 4);
    assert_eq!(swaps(cx, &terminal), 0, "the first number is what the next is compared with, whatever it is");
    numbered(cx, &terminal, 4);
    numbered(cx, &terminal, 4);
    assert_eq!(swaps(cx, &terminal), 0, "the same program in front, said again, is the same program");
    numbered(cx, &terminal, 5);
    assert_eq!(swaps(cx, &terminal), 1, "another program took the front");
    numbered(cx, &terminal, 5);
    assert_eq!(swaps(cx, &terminal), 1);
    numbered(cx, &terminal, 6);
    numbered(cx, &terminal, 7);
    assert_eq!(swaps(cx, &terminal), 3, "each one that took the front counts, however fast the next came");
    // A number that goes back (a server that began anew) is a program that is not the one that was seen, and counts: more is asked, never less.
    numbered(cx, &terminal, 1);
    assert_eq!(swaps(cx, &terminal), 4);
}

#[gpui_kit::test]
fn a_word_of_nought_is_no_number_and_changes_nothing(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7692, cx);
    numbered(cx, &terminal, 0);
    numbered(cx, &terminal, 2);
    numbered(cx, &terminal, 0);
    numbered(cx, &terminal, 2);
    assert_eq!(swaps(cx, &terminal), 0, "nought says nothing, and the number that was heard is still the one that the next is compared with");
}

#[gpui_kit::test]
fn the_names_that_are_said_do_not_move_the_count_and_a_server_that_says_no_number_leaves_it_where_it_was(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7693, cx);
    for process in ["zsh", "sleep", "sleep", "vim", "zsh", "sleep"] {
        named(cx, &terminal, process);
    }
    assert_eq!(swaps(cx, &terminal), 0, "a server of the build before says no number: the pane is told by its names and the lines of its shell, as it was");
    numbered(cx, &terminal, 3);
    named(cx, &terminal, "make");
    named(cx, &terminal, "make");
    assert_eq!(swaps(cx, &terminal), 0, "a name that changes is the name's own news, and the number is what says the same name is another program");
    numbered(cx, &terminal, 4);
    assert_eq!(swaps(cx, &terminal), 1);
}
