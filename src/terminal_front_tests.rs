//! When the program in front came in front (`Terminal::program_started`): a program that came after the prompt of the shell, and one that came in front of another program with no prompt between them
//! (`a; b`, `a && b`), which the server tells only by its name. The pane alone: nothing is started, and the test says what is in front.

use super::*;
use crate::testkit::wire::pane_info_for_test;
use crate::theme::{Appearance, Theme};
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

/// The server says that `process` is in front, in `folder` when it says where.
fn is_in_front(cx: &mut TestAppContext, terminal: &Entity<Terminal>, process: &str, folder: Option<&str>) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.apply_process(process.to_string(), folder.map(str::to_string), cx)));
}

/// The program in front came `ago` seconds ago, as one in a pane that was left alone for a while did (no test waits for a clock).
fn began_ago(cx: &mut TestAppContext, terminal: &Entity<Terminal>, ago: u64) {
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.began_running_ago(Duration::from_secs(ago))));
}

fn started(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Option<Instant> {
    cx.update(|cx| terminal.read(cx).program_started())
}

#[gpui_kit::test]
fn a_program_that_came_in_front_of_another_with_no_prompt_between_is_a_start_of_its_own(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7963, cx);
    assert_eq!(started(cx, &terminal), None, "a shell is in front: no program came");
    is_in_front(cx, &terminal, "sleep", None);
    assert!(started(cx, &terminal).is_some(), "a program came in front of the shell");
    began_ago(cx, &terminal, 5);
    let first = started(cx, &terminal);
    // The same program, said again or in another folder, is the one that began.
    is_in_front(cx, &terminal, "sleep", None);
    is_in_front(cx, &terminal, "sleep", Some("/tmp/elsewhere"));
    assert_eq!(started(cx, &terminal), first, "the same name is the same program, wherever it works");
    // Another one comes in front of it in the same line: the shell is not between them to say that it began.
    is_in_front(cx, &terminal, "vim", None);
    assert!(started(cx, &terminal) > first, "a name that is another is a program that came in front: {:?} after {first:?}", started(cx, &terminal));
    // Each program that follows is a start of its own, and a name that was in front before is another program again.
    for (ago, name) in [(4, "less"), (3, "sleep")] {
        began_ago(cx, &terminal, ago);
        let held = started(cx, &terminal);
        is_in_front(cx, &terminal, name, None);
        assert!(started(cx, &terminal) > held, "{name} came in front of the program before it");
    }
    // The shell is back: nothing runs, and the next program is a start of its own.
    is_in_front(cx, &terminal, "zsh", None);
    assert_eq!(started(cx, &terminal), None, "the shell is back in front");
    is_in_front(cx, &terminal, "vim", None);
    assert!(started(cx, &terminal).is_some(), "a program came in front of the shell again");
}

#[gpui_kit::test]
fn the_clock_of_the_first_program_goes_on_when_another_follows_it_in_the_line(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7964, cx);
    is_in_front(cx, &terminal, "sleep", None);
    began_ago(cx, &terminal, 5);
    is_in_front(cx, &terminal, "vim", None);
    let ran = cx.update(|cx| terminal.read(cx).running_for()).expect("a program runs");
    assert!(ran >= Duration::from_secs(5), "how long the line has run is not begun again by the program that follows in it: {ran:?}");
}
