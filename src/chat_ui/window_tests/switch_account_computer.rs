//! `Switch account` on the line of a limit is for a Thread that runs on THIS computer (`fix114`, q6). An account is the folder that an agent is
//! given in its environment when it is started, and the accounts that Cursio keeps are the ones of the computer it runs on. The button
//! changes the store of this computer and asks the window to start the agent again in the pane's place, so for a Thread of another computer
//! it changed a store that the agent never reads and started it again as the same account: the limit came back at once. Such a Thread is
//! offered what an agent with one login is, `Try again`. (The rule is `chat_states::action_here`; this is the line as it is drawn.)

use super::*;
use crate::chat::{Event, How};
use crate::sessions::Product;

fn limit() -> Vec<Event> {
    vec![
        Event::User { text: "Now the tests".into(), queued: false, files: Vec::new() },
        Event::Done { how: How::Failed, words: "rate_limit_error: 5-hour limit reached \u{b7} resets in 2h".into(), secs: 1 },
    ]
}

/// What the window draws of the line, as names of controls: the window is drawn twice, so that what a probe says is of the last frame.
fn controls(cx: &mut TestAppContext, handle: AnyWindowHandle) -> String {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        crate::probe::all()
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn a_thread_of_another_computer_is_offered_try_again_where_a_thread_of_this_one_is_offered_switch_account(cx: &mut TestAppContext) {
    // The window's own store is the person's real one: this test names its own for its thread, so it never reads or writes the real one.
    let store = crate::testkit::scratch::fresh("switch-account-computer");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&store);
    let now = crate::limits::now();
    crate::accounts::add_in(&store, Product::Claude, "alpha", now).unwrap();
    crate::accounts::add_in(&store, Product::Claude, "beta", now).unwrap();
    crate::accounts::use_profile_in(&store, Product::Claude, "alpha", now).unwrap();

    let (_guard, handle, _terminal, view) = chat_window(cx, true, limit());
    let here = controls(cx, handle);
    assert!(here.contains("chat-error-switch-account:"), "a Thread of this computer is offered Switch account:\n{here}");
    assert!(!here.contains("chat-retry:"), "and that is its one thing to do:\n{here}");

    // The same Thread, run on another computer (the window of a computer says so when it makes the view: `Workspace::chat_changed`).
    cx.update(|cx| view.update(cx, |view, cx| {
        view.local = false;
        cx.notify();
    }));
    let there = controls(cx, handle);
    assert!(!there.contains("chat-error-switch-account:"), "a Thread of another computer is not offered a button that could not work there:\n{there}");
    assert!(there.contains("chat-retry:"), "it is offered the retry that a line of an agent with one login has:\n{there}");
    assert_eq!(crate::testkit::accounts::active_profile_in(&store, Product::Claude, now).map(|info| info.profile).as_deref(), Some("alpha"), "and the store is as it was");
}
