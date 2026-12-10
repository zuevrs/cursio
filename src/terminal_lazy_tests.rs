//! The shell of a pane that no one is looking at is not asked for with the window (`Terminal::hold_until_wanted`, `workspace/lazy_shells`): it waits past the grace that starts a pane that is
//! never drawn, and starts when it is drawn, when it is asked for, or never for a pane that is an agent's. The Terminal alone, with the session closed, as in `terminal_held_tests`.

use super::*;
use crate::theme::{Appearance, Theme};
use gpui_kit::{AppContext as _, Entity, TestAppContext};

fn waiting(cx: &mut TestAppContext, id: u32, input: Option<&str>) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let palette = Theme::new(Appearance::Dark).term;
    let input = input.map(str::to_string);
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::spawn(&session, id, None, input, 100, palette, cx)));
    session.unregister(id);
    (session, terminal)
}

/// What a person typed into the pane before its shell was asked for: it goes out with the start, so it says when the start came.
fn type_ahead(cx: &mut TestAppContext, terminal: &Entity<Terminal>) {
    cx.update(|cx| terminal.read(cx).write(b"ls\r".as_slice()));
}

fn started(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> bool {
    cx.update(|cx| !terminal.read(cx).handed_on_at_start().is_empty())
}

#[gpui_kit::test]
fn a_held_shell_is_not_started_by_the_grace_and_starts_when_it_is_asked_for(cx: &mut TestAppContext) {
    let (_session, terminal) = waiting(cx, 71, None);
    assert!(cx.update(|cx| terminal.update(cx, |terminal, _| terminal.hold_until_wanted())), "a plain shell that waits to be asked for is held");
    type_ahead(cx, &terminal);
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    assert!(!started(cx, &terminal), "the grace that starts a pane that is never drawn did not start it");
    assert!(cx.update(|cx| terminal.read(cx).is_held_until_wanted()));
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.start_when_wanted(cx)));
    assert!(started(cx, &terminal), "asked for, it starts and hands on what was typed");
    assert!(!cx.update(|cx| terminal.read(cx).is_held_until_wanted()));
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.start_when_wanted(cx)));
    assert_eq!(cx.update(|cx| terminal.read(cx).handed_on_at_start().len()), 1, "and it starts once");
}

#[gpui_kit::test]
fn a_held_shell_starts_when_it_is_drawn(cx: &mut TestAppContext) {
    let (_session, terminal) = waiting(cx, 72, None);
    assert!(cx.update(|cx| terminal.update(cx, |terminal, _| terminal.hold_until_wanted())));
    type_ahead(cx, &terminal);
    assert!(!started(cx, &terminal));
    // The first frame that draws the pane tells it its size, as it does for any pane.
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.set_size(100, 30, 8.0, 16.0)));
    assert!(started(cx, &terminal), "a pane that is drawn is looked at, and its shell is asked for");
}

#[gpui_kit::test]
fn a_pane_that_is_an_agents_or_started_already_is_never_held(cx: &mut TestAppContext) {
    let (_session, agent) = waiting(cx, 73, Some("claude --resume x\r"));
    assert!(!cx.update(|cx| agent.update(cx, |terminal, _| terminal.hold_until_wanted())), "a pane that starts with a line to run has its own line (`carry_on`)");
    let (_session, staggered) = waiting(cx, 74, None);
    cx.update(|cx| staggered.update(cx, |terminal, _| terminal.hold_for_switch_lookup()));
    assert!(!cx.update(|cx| staggered.update(cx, |terminal, _| terminal.hold_until_wanted())), "a pane that is held for something else is held by that");
    let (_session, running) = waiting(cx, 75, None);
    cx.update(|cx| running.update(cx, |terminal, _| terminal.set_size(100, 30, 8.0, 16.0)));
    assert!(!cx.update(|cx| running.update(cx, |terminal, _| terminal.hold_until_wanted())), "a shell that was started is no longer waiting for it");
}
