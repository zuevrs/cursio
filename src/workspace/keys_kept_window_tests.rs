//! The keys of the window are never left without a place to go (`fix114`, q2). A control that took the keyboard with the Tab key and then
//! leaves the tree (a button of a card that closes, a row that is built again, a strip that another one replaces) leaves the keyboard on a
//! handle that is not in the frame, and a key pressed then is heard by nothing at all, shortcuts too: "I pressed Enter on Try again and now
//! nothing answers". `build46_pr_loop` mended it for the two switches of the Branch view and `night_focus_returns` for the panels, the
//! comment box and Find, each by knowing the one place; `keys_kept` is the net under all of them, and these tests are the places that no
//! mend of their own had: a Thread in a window of the Workspace, the keyboard on a button of it, the button gone.
//!
//! The path of the keyboard through the window (`context_stack`) is what is read, as `focus_returns_tests` reads it: it is empty when the
//! keyboard is on a handle that is not in the frame.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::chat::{Event, How};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

/// The pane that shows the Thread.
const PANE: PaneId = 93;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What a script says with `active yes`: the window is in front, as the keyboard's own window is (GPUI's test platform has none in front), so
/// that the window is looked after. It is given back when the test ends.
struct Front;

impl Front {
    fn window() -> Self {
        crate::notify::pretend_active(Some(true));
        Front
    }
}

impl Drop for Front {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// Tells the Thread of the pane what happened, the way its program would, and draws the window after it.
fn tell(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, events: &[Event]) {
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&PANE].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
    });
    settle(cx, handle);
}

/// A window of the Workspace with the app's own keys and one tab, whose pane shows a Thread that has said `said` (what a Thread has written is
/// kept under its session by the whole test process, so each test gives its own), with the keyboard in the pane.
fn a_thread(cx: &mut TestAppContext, session: &str, said: &[Event]) -> Scene {
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[PANE], "thread", window, cx);
        ws.active = 0;
        ws
    });
    let hello = Event::Hello { who: "omp".into(), cwd: format!("/w/{PANE}"), ready: true, session: Some(session.into()) };
    let mut events = vec![Event::Reset, hello];
    events.extend(said.iter().cloned());
    tell(cx, handle, &view, &events);
    assert!(cx.update(|cx| view.read(cx).panes[&PANE].shows_chat()), "the pane shows a Thread");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    settle(cx, handle);
    (guard, handle, view)
}

fn said(text: &str, queued: bool) -> Event {
    Event::User { text: text.into(), queued, files: Vec::new() }
}

/// A Thread whose turn ended in a failure, which is what puts `Try again` in it.
fn a_failed_thread(cx: &mut TestAppContext, session: &str) -> Scene {
    let failed = Event::Done { how: How::Failed, words: "it failed: Connection reset by peer".into(), secs: 1 };
    a_thread(cx, session, &[said("deploy to staging", false), Event::Started, failed])
}

/// A Thread at work on a turn, with a message of the person's that waits behind it: the line of the queue has `Send now`.
fn a_thread_with_a_message_that_waits(cx: &mut TestAppContext, session: &str) -> Scene {
    let scene = a_thread(cx, session, &[said("inspect src/main.rs", false), Event::Started, said("also check Cargo.toml", true)]);
    // The line of the queue is the card of the chip `Queue` over the field (build125): the card is opened, as a hand opens it, and the keyboard is where it was.
    super::popover_kit::press_chip(cx, scene.1, "chat-foot-chip-queue");
    scene
}

/// The name of the stop of the Tab key that has the keyboard, if one does.
fn stop(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Option<String> {
    cx.update_window(handle, |_, window, _| crate::controls::stop_here(window)).expect("the window is open")
}

/// What the keyboard's path holds, as the keymap sees it: empty when the keyboard is on a handle that is not in the frame.
fn path(cx: &mut TestAppContext, handle: AnyWindowHandle) -> String {
    cx.update_window(handle, |_, window, _| window.context_stack().iter().map(|context| format!("{context:?}")).collect::<Vec<_>>().join(" "))
        .expect("the window is open")
}

/// Tab, until the keyboard is on `name`; the walk of a window goes through the bar and the strip first, so a long way is allowed.
fn tab_to(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    let mut seen = Vec::new();
    for _ in 0..120 {
        if stop(cx, handle).as_deref() == Some(name) {
            return;
        }
        cx.simulate_keystrokes(handle, "tab");
        settle(cx, handle);
        seen.push(stop(cx, handle).unwrap_or_else(|| "-".into()));
    }
    panic!("Tab never reached {name}: it went through {seen:?}");
}

fn dark(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).theme.appearance == Appearance::Dark)
}

/// Shift-Cmd-L, which flips Light and Dark and starts nothing: a key of the window that a Thread's field does not use for itself, so it is
/// heard only when the keyboard is somewhere that the window's keys reach.
fn flips_the_look(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> bool {
    let before = dark(cx, view);
    cx.simulate_keystrokes(handle, "cmd-shift-l");
    settle(cx, handle);
    dark(cx, view) != before
}

#[gpui_kit::test]
fn the_keys_of_the_window_still_answer_when_the_button_that_has_the_keyboard_is_the_try_again_of_a_turn_that_is_not_failed_any_more(cx: &mut TestAppContext) {
    let _front = Front::window();
    let (_guard, handle, view) = a_failed_thread(cx, "keys-kept-retry");
    tab_to(cx, handle, "chat-retry");
    assert!(path(cx, handle).contains("Workspace"), "the keyboard is in the window while it is on Try again: [{}]", path(cx, handle));
    // The question is asked once more, as Enter on the button does: the new turn begins and the band with the button is not there any more.
    tell(cx, handle, &view, &[said("deploy to staging", false), Event::Started]);
    settle(cx, handle);
    assert_ne!(stop(cx, handle).as_deref(), Some("chat-retry"), "the button is gone from the frame, so it cannot have the keyboard in it");
    assert!(path(cx, handle).contains("Workspace"), "the keys of the window have a place to go after the button went: [{}]", path(cx, handle));
    assert!(flips_the_look(cx, handle, &view), "Shift-Cmd-L is heard after the button that had the keyboard went");
}

#[gpui_kit::test]
fn the_keys_of_the_window_still_answer_when_the_button_that_has_the_keyboard_is_the_send_now_of_a_message_that_the_agent_takes_up(cx: &mut TestAppContext) {
    let _front = Front::window();
    let (_guard, handle, view) = a_thread_with_a_message_that_waits(cx, "keys-kept-queue");
    tab_to(cx, handle, "queue-send-now-0");
    assert!(path(cx, handle).contains("Workspace"), "the keyboard is in the window while it is on Send now: [{}]", path(cx, handle));
    // The agent took up what waited, as it does when its turn is done: the line of the queue is not drawn any more.
    tell(cx, handle, &view, &[Event::Started]);
    settle(cx, handle);
    assert_ne!(stop(cx, handle).as_deref(), Some("queue-send-now-0"), "the button is gone from the frame, so it cannot have the keyboard in it");
    assert!(path(cx, handle).contains("Workspace"), "the keys of the window have a place to go after the button went: [{}]", path(cx, handle));
    assert!(flips_the_look(cx, handle, &view), "Shift-Cmd-L is heard after the button that had the keyboard went");
}
