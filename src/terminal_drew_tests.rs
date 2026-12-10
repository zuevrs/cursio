//! When a program that is no shell has drawn (`Terminal::drew_since_program_began`): the sign that an agent's own screen is up when the agent
//! neither takes the alternate screen nor puts the cursor away. The pane alone: nothing is started, and the test says what the program prints.

use super::*;
use crate::theme::{Appearance, Theme};
use crate::testkit::wire::pane_info_for_test;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::{AppContext as _, Entity, TestAppContext};

/// A terminal that is attached to nothing, with a shell in front of it.
fn pane(id: u32, cx: &mut TestAppContext) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &pane_info_for_test(id), palette, cx)));
    session.unregister(id);
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.process_is("zsh", cx)));
    (session, terminal)
}

/// What the program (or the shell) prints into the pane.
fn prints(cx: &mut TestAppContext, terminal: &Entity<Terminal>, bytes: &[u8]) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, _| {
            let mut term = terminal.term.lock();
            Processor::<StdSyncHandler>::new().advance(&mut *term, bytes);
        })
    });
}

fn process_is(cx: &mut TestAppContext, terminal: &Entity<Terminal>, process: &str) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.process_is(process, cx)));
}

fn drew(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> bool {
    cx.update(|cx| terminal.read(cx).drew_since_program_began())
}

#[gpui_kit::test]
fn a_program_has_drawn_when_the_screen_holds_ink_it_did_not_when_the_program_came_in_front(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7600, cx);
    // The shell's prompt and the line that starts the program are what the screen holds when the program comes in front.
    prints(cx, &terminal, b"cursio> omp --model m1 --resume s1\r\n");
    assert!(!drew(cx, &terminal), "a shell is in front: whatever it printed, no program has drawn");
    process_is(cx, &terminal, "omp");
    assert!(!drew(cx, &terminal), "the program is in front and has printed nothing: it is booting, and it may be so for seconds");
    prints(cx, &terminal, b"\x1b[?2004h\x1b]0;omp\x07");
    assert!(!drew(cx, &terminal), "modes and a title are no picture");
    prints(cx, &terminal, b"Loading the session...");
    assert!(drew(cx, &terminal), "a line of the program's own is drawn");
}

#[gpui_kit::test]
fn a_screen_that_the_program_has_only_cleared_is_not_drawn_yet_and_a_blank_that_stays_is_not_either(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7601, cx);
    prints(cx, &terminal, b"cursio> opencode\r\n");
    process_is(cx, &terminal, "opencode");
    prints(cx, &terminal, b"\x1b[2J\x1b[H");
    assert!(!drew(cx, &terminal), "the program cleared the shell's lines away and has put nothing in their place: that is a blank, and the card is to stay");
    prints(cx, &terminal, b"\x1b[3;5Hopencode");
    assert!(drew(cx, &terminal), "where it draws does not matter, that it did");
}

#[gpui_kit::test]
fn the_shell_back_in_front_is_no_program_that_drew(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7602, cx);
    prints(cx, &terminal, b"cursio> pi\r\n");
    process_is(cx, &terminal, "pi");
    prints(cx, &terminal, b"pi 0.4\r\n");
    assert!(drew(cx, &terminal));
    process_is(cx, &terminal, "zsh");
    assert!(!drew(cx, &terminal), "the program is gone, and what the screen holds is the shell's again");
}

#[gpui_kit::test]
fn a_pane_with_no_program_in_front_is_not_read_for_whether_a_program_drew(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7603, cx);
    prints(cx, &terminal, b"cursio> ls\r\nfile_a  file_b\r\n");
    let before = SCREEN_READS.with(|reads| reads.get());
    for _ in 0..50 {
        assert!(!drew(cx, &terminal), "a shell is in front: no program has drawn");
    }
    assert_eq!(SCREEN_READS.with(|reads| reads.get()), before, "the window asks every pane about once a second; a bare shell's screen is not read to answer");
    // A program in front is read, for that is how it is told that it drew.
    process_is(cx, &terminal, "omp");
    prints(cx, &terminal, b"Loading the session...");
    assert!(drew(cx, &terminal));
    assert!(SCREEN_READS.with(|reads| reads.get()) > before, "a program's screen is read");
}

#[test]
fn ink_is_the_visible_characters_in_order_and_nothing_for_a_screen_of_blanks() {
    assert_eq!(ink_of(""), 0);
    assert_eq!(ink_of("  \n \t \n"), 0);
    assert_ne!(ink_of("a"), 0);
    assert_eq!(ink_of("ab cd\n"), ink_of("  ab\n\n   cd"), "where the words stand does not matter");
    assert_ne!(ink_of("ab cd"), ink_of("ab ce"));
    assert_ne!(ink_of("ab"), ink_of("ba"), "the order does");
}
