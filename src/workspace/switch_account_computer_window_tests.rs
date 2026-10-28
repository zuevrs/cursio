//! A Thread that runs on a Computer is not offered `Switch account` on the line of a limit (`fix114`, q6): the window of a Computer makes the
//! view of its Threads with `local` false (`chat_changed`: `self.machine.is_none()`), and the line takes it from there. The accounts that
//! Cursio keeps are the ones of the computer it runs on, so the button changed this Mac's store for an agent that reads another's, and
//! started the agent again as the same account. The line as the view draws it is `chat_ui::window_tests::switch_account_computer`; this is
//! the whole way from the window that is on another computer to the line.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::chat::{Event, How};
use crate::sessions::Product;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

/// The pane that shows the Thread.
const PANE: PaneId = 94;

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// A window with one tab whose pane runs a Thread of Claude Code that ended a turn in a rate limit, on this computer or on another one
/// (the window says which before the Thread is made, as the window of a Computer is made on it). Nothing is started.
fn a_thread_at_its_limit(cx: &mut TestAppContext, far: bool, session: &str) -> (crate::probe::WindowGuard, AnyWindowHandle) {
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        if far {
            ws.machine = Some("devbox".to_string());
        }
        tab_of(&mut ws, &[PANE], "thread", window, cx);
        ws.active = 0;
        ws
    });
    let hello = Event::Hello { who: "Claude Code".into(), cwd: format!("/w/{PANE}"), ready: true, session: Some(session.into()) };
    let limit = Event::Done { how: How::Failed, words: "rate_limit_error: 5-hour limit reached \u{b7} resets in 2h".into(), secs: 1 };
    let said = [Event::Reset, hello, Event::User { text: "Now the tests".into(), queued: false, files: Vec::new() }, Event::Started, limit];
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&PANE].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&said, cx));
    });
    settle(cx, handle);
    assert!(cx.update(|cx| view.read(cx).panes[&PANE].shows_chat()), "the pane shows a Thread");
    (guard, handle)
}

/// What the window draws, as the names of its controls.
fn controls(cx: &mut TestAppContext, handle: AnyWindowHandle) -> String {
    settle(cx, handle);
    crate::probe::forget();
    settle(cx, handle);
    crate::probe::all()
}

#[gpui_kit::test]
fn the_line_of_a_limit_in_the_window_of_a_computer_has_try_again_and_no_switch_account_where_the_window_of_this_one_has_the_switch(cx: &mut TestAppContext) {
    // The window's own store is the person's real one: this test names its own for its thread, so it never reads or writes the real one.
    let store = crate::testkit::scratch::fresh("switch-account-window");
    let _store = crate::accounts::accounts_dir_for_test(&store);
    let now = crate::limits::now();
    crate::accounts::add_in(&store, Product::Claude, "alpha", now).unwrap();
    crate::accounts::add_in(&store, Product::Claude, "beta", now).unwrap();
    crate::accounts::use_profile_in(&store, Product::Claude, "alpha", now).unwrap();

    // The window of this computer, as the control: the line offers the switch.
    let (guard, handle) = a_thread_at_its_limit(cx, false, "switch-account-here");
    let here = controls(cx, handle);
    assert!(here.contains("chat-error-switch-account:"), "a Thread of this computer is offered Switch account:\n{here}");
    drop(guard);

    // The window of a Computer: the retry, and no button for an account that its agent does not read.
    let (_guard, handle) = a_thread_at_its_limit(cx, true, "switch-account-far");
    let there = controls(cx, handle);
    assert!(!there.contains("chat-error-switch-account:"), "a Thread of a Computer is not offered Switch account:\n{there}");
    assert!(there.contains("chat-retry:"), "it is offered Try again, as an agent with one login is:\n{there}");
    assert_eq!(crate::accounts::active_profile_in(&store, Product::Claude, now).map(|info| info.profile).as_deref(), Some("alpha"), "and the store is as it was");
}
