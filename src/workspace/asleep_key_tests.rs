//! The first key typed into the field of a Thread whose agent was let go of brings the agent back at once (`asleep_watch.rs`, b2409): the agent
//! takes seconds to load, and they pass while the person writes the message and not after it is sent. The rule as data (`wakes_at_a_key`, one fact
//! for each reason not to) and the window's look as the timer makes it (`let_idle_threads_sleep`): a typed letter wakes it, no key does not, the
//! words that stood in the field when it fell asleep do not, and a second key does not ask again. What the engine does with the request is
//! `acp::tests::asleep`. Time is the window's own clock (`widgets::advance_clock`), and the window is GPUI's test platform.
use crate::chat::{Event, Input};
use crate::workspace::asleep_watch::{KeyFacts, is_a_key, wakes_at_a_key};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use crate::workspace::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

/// Every fact that lets a key wake the agent, true: a test turns one off to see that it is the one that keeps it asleep.
const ALL_TRUE: KeyFacts = KeyFacts { asleep: true, over: false, session_known: true, keyboard: true, keyed: true, asked: false };

#[test]
fn a_key_wakes_a_thread_that_sleeps_when_the_person_is_there_and_every_other_fact_is_as_it_should_be() {
    assert!(wakes_at_a_key(&ALL_TRUE));
}

#[test]
fn each_reason_not_to_wake_the_agent_is_one_fact_that_keeps_it_asleep() {
    for (reason, facts) in [
        ("it is not asleep", KeyFacts { asleep: false, ..ALL_TRUE }),
        ("the Thread is over: there is no agent to bring back", KeyFacts { over: true, ..ALL_TRUE }),
        ("no session to go back to: a wake would start another conversation", KeyFacts { session_known: false, ..ALL_TRUE }),
        ("the pane has not the keyboard of the window in front", KeyFacts { keyboard: false, ..ALL_TRUE }),
        ("nothing was typed since the last look: the words stood there already", KeyFacts { keyed: false, ..ALL_TRUE }),
        ("it was asked for a key already in this sleep", KeyFacts { asked: true, ..ALL_TRUE }),
    ] {
        assert!(!wakes_at_a_key(&facts), "{reason}");
    }
}

#[test]
fn a_change_of_the_field_is_a_key_when_it_holds_words_and_a_field_that_was_emptied_is_none() {
    for (before, now, key) in [
        ("", "h", true),
        ("h", "he", true),
        ("hello", "hell", true),
        ("hello", "jello", true),
        ("hello", "hello", false),
        ("", "", false),
        // Sent, or thrown away: nothing is being written.
        ("hello", "", false),
        ("hello", "  ", false),
        // A lone space is no word yet.
        ("", " ", false),
        ("", "\n", false),
    ] {
        assert_eq!(is_a_key(before, now), key, "{before:?} to {now:?}");
    }
}

/// A window with one tab of the panes `ids` side by side (stand-ins: nothing runs in them), the keyboard in the first.
fn thread_window(cx: &mut TestAppContext, ids: &[PaneId]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let ids = ids.to_vec();
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &ids, "asleep-key", window, cx);
        ws.focus_current(window, cx);
        ws
    })
}

/// What the agent of the Claude Thread in `pane` says when a turn is behind it and it waits (`session`: the one it can go back to, if it has said).
fn a_thread(pane: PaneId, session: Option<&str>) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: session.map(str::to_string) },
        Event::Wakeable { can: true },
        Event::User { text: "Which file calls new()?".into(), queued: false, files: Vec::new() },
        Event::Said { text: "src/main.rs calls it twice.".into(), fresh: true },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// What the agent says when it is up again after a wake.
fn up_again(pane: PaneId) -> Vec<Event> {
    vec![Event::Asleep { on: false }, Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("key-{pane}")) }]
}

fn hear(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, events: &[Event]) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
    });
    cx.run_until_parked();
}

/// A Thread of `pane` that has a turn behind it and was let go of, as the engine tells it.
fn asleep(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) {
    hear(cx, workspace, pane, &a_thread(pane, Some(&format!("key-{pane}"))));
    hear(cx, workspace, pane, &[Event::Asleep { on: true }]);
}

/// The look that the timer makes at the Threads (`look_for_quiet`).
fn look(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.let_idle_threads_sleep(window, cx))).expect("the window is open");
}

/// Words typed into the field of the Thread in `pane`, as the input method would.
fn type_in(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, text: &str) {
    let chat = cx.update(|cx| workspace.read(cx).panes[&pane].chat.clone().expect("the Thread has its view"));
    cx.update_window(handle, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text(text, window, cx))).expect("the window is open");
}

/// How many times the pane was asked to bring its agent back, as the program in the pane reads it.
fn wakes(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> usize {
    let wake = crate::chat::input_command(&Input::Wake).into_bytes();
    cx.update(|cx| workspace.read(cx).panes[&pane].terminal.read(cx).written_bytes().iter().filter(|written| **written == wake).count())
}

fn minutes(count: u64) {
    widgets::advance_clock(Duration::from_secs(count * 60));
}

#[gpui_kit::test]
fn a_letter_typed_into_a_thread_that_sleeps_wakes_it_and_a_second_key_sends_no_second_wake(cx: &mut TestAppContext) {
    crate::notify::pretend_active(Some(true));
    let (_guard, handle, workspace) = thread_window(cx, &[91]);
    asleep(cx, &workspace, 91);
    look(cx, handle, &workspace);
    assert_eq!(wakes(cx, &workspace, 91), 0, "the first look only learns what is in the field");
    // No key: the Thread sleeps on, however long the person is there.
    for _ in 0..4 {
        minutes(10);
        look(cx, handle, &workspace);
    }
    assert_eq!(wakes(cx, &workspace, 91), 0, "no key, no wake");
    // The first letter.
    type_in(cx, handle, &workspace, 91, "w");
    look(cx, handle, &workspace);
    assert_eq!(wakes(cx, &workspace, 91), 1, "the letter wakes it");
    // More keys while the agent loads (it has not said yet that it is up): the request was made.
    type_in(cx, handle, &workspace, 91, "hy");
    look(cx, handle, &workspace);
    type_in(cx, handle, &workspace, 91, " does it");
    look(cx, handle, &workspace);
    assert_eq!(wakes(cx, &workspace, 91), 1, "a second key sends no second wake");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn each_sleep_has_its_own_first_key(cx: &mut TestAppContext) {
    crate::notify::pretend_active(Some(true));
    let (_guard, handle, workspace) = thread_window(cx, &[91]);
    asleep(cx, &workspace, 91);
    look(cx, handle, &workspace);
    type_in(cx, handle, &workspace, 91, "w");
    look(cx, handle, &workspace);
    assert_eq!(wakes(cx, &workspace, 91), 1);
    // The agent is up: keys in an awake Thread ask for nothing.
    hear(cx, &workspace, 91, &up_again(91));
    type_in(cx, handle, &workspace, 91, "hat");
    look(cx, handle, &workspace);
    assert_eq!(wakes(cx, &workspace, 91), 1, "an agent that is up needs no wake");
    // It is let go of again, and the person types once more.
    hear(cx, &workspace, 91, &[Event::Asleep { on: true }]);
    look(cx, handle, &workspace);
    type_in(cx, handle, &workspace, 91, "?");
    look(cx, handle, &workspace);
    assert_eq!(wakes(cx, &workspace, 91), 2, "the new sleep has its own first key");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn words_that_stood_in_the_field_when_the_thread_fell_asleep_do_not_wake_it_and_the_next_key_does(cx: &mut TestAppContext) {
    crate::notify::pretend_active(Some(true));
    let (_guard, handle, workspace) = thread_window(cx, &[91]);
    hear(cx, &workspace, 91, &a_thread(91, Some("key-91")));
    type_in(cx, handle, &workspace, 91, "which file");
    look(cx, handle, &workspace);
    // It falls asleep with the words still there.
    hear(cx, &workspace, 91, &[Event::Asleep { on: true }]);
    look(cx, handle, &workspace);
    minutes(40);
    look(cx, handle, &workspace);
    look(cx, handle, &workspace);
    assert_eq!(wakes(cx, &workspace, 91), 0, "the old draft is no key");
    type_in(cx, handle, &workspace, 91, "?");
    look(cx, handle, &workspace);
    assert_eq!(wakes(cx, &workspace, 91), 1, "the next key is");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn only_a_key_in_the_pane_that_has_the_keyboard_of_the_window_in_front_wakes_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = thread_window(cx, &[91, 92]);
    asleep(cx, &workspace, 91);
    asleep(cx, &workspace, 92);
    crate::notify::pretend_active(Some(true));
    look(cx, handle, &workspace);
    // The keyboard is in the first pane: words that appear in the other are not the person's key.
    type_in(cx, handle, &workspace, 92, "x");
    look(cx, handle, &workspace);
    assert_eq!((wakes(cx, &workspace, 91), wakes(cx, &workspace, 92)), (0, 0), "no key of the person's went there");
    // The window is behind: the person is not there at all.
    crate::notify::pretend_active(Some(false));
    type_in(cx, handle, &workspace, 91, "x");
    look(cx, handle, &workspace);
    assert_eq!((wakes(cx, &workspace, 91), wakes(cx, &workspace, 92)), (0, 0), "a window that is not in front has no key");
    // The window in front, the pane with the keyboard: the key.
    crate::notify::pretend_active(Some(true));
    type_in(cx, handle, &workspace, 91, "y");
    look(cx, handle, &workspace);
    assert_eq!((wakes(cx, &workspace, 91), wakes(cx, &workspace, 92)), (1, 0));
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_thread_that_is_over_is_not_woken_by_a_key(cx: &mut TestAppContext) {
    crate::notify::pretend_active(Some(true));
    let (_guard, handle, workspace) = thread_window(cx, &[91]);
    asleep(cx, &workspace, 91);
    look(cx, handle, &workspace);
    hear(cx, &workspace, 91, &[Event::Over]);
    type_in(cx, handle, &workspace, 91, "hello");
    look(cx, handle, &workspace);
    assert_eq!(wakes(cx, &workspace, 91), 0, "its program ended: there is no agent to bring back");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_thread_that_has_no_session_to_go_back_to_is_not_woken_by_a_key(cx: &mut TestAppContext) {
    crate::notify::pretend_active(Some(true));
    let (_guard, handle, workspace) = thread_window(cx, &[91]);
    hear(cx, &workspace, 91, &a_thread(91, None));
    hear(cx, &workspace, 91, &[Event::Asleep { on: true }]);
    look(cx, handle, &workspace);
    type_in(cx, handle, &workspace, 91, "hello");
    look(cx, handle, &workspace);
    assert_eq!(wakes(cx, &workspace, 91), 0, "a wake without a session would start another conversation");
    crate::notify::pretend_active(None);
}
