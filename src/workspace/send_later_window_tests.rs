//! `Send later…` from the Send button to the agent (`send_later.rs`, `chat_ui/later_send.rs`): the Thread asks the window for the moment, the palette asks for it in one line, the answer sets the
//! words of the field, and the window's tick says them at the moment, once. A real window of GPUI's test platform; the Thread is a stand-in pane whose program was told what an agent tells (nothing
//! real is started), and the clock is the number that the test hands to the window's look, as its tick does.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::chat::{Event, Input};
use crate::chat_ui::{ChatEvent, ChatView};
use crate::testkit::steps::settle;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The pane of the Thread, and its conversation.
const PANE: PaneId = 701;
const SESSION: &str = "later-window-1";

/// A window with the app's keys and one tab: the Thread of `PANE`, whose agent said that it is up.
fn thread_window(cx: &mut TestAppContext) -> Opened {
    let opened = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[PANE], "thread", window, cx);
        ws.active = 0;
        ws
    });
    let terminal = cx.update(|cx| opened.2.read(cx).panes[&PANE].terminal.clone());
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/w/later".into(), ready: true, session: Some(SESSION.into()) }], cx);
            cx.notify();
        })
    });
    cx.run_until_parked();
    ChatView::forget_told();
    opened
}

fn chat_of(cx: &mut TestAppContext, (_, _, ws): &Opened) -> Entity<ChatView> {
    cx.update(|cx| ws.read(cx).panes[&PANE].chat.clone().expect("the Thread's view"))
}

/// The person types `words` in the field of the Thread.
fn types(cx: &mut TestAppContext, (_, handle, _): &Opened, chat: &Entity<ChatView>, words: &str) {
    cx.update_window(*handle, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text(words, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// `Send later…` is chosen on the Send button: the Thread asks the window.
fn chooses_send_later(cx: &mut TestAppContext, chat: &Entity<ChatView>) {
    cx.update(|cx| chat.update(cx, |_, cx| cx.emit(ChatEvent::SendLater)));
    cx.run_until_parked();
}

/// The palette's line is typed, a letter at a time, and answered with Return.
fn answers(cx: &mut TestAppContext, (_, handle, _): &Opened, words: &str) {
    let keys: Vec<String> = words.chars().map(|letter| if letter == ' ' { "space".to_string() } else { letter.to_string() }).collect();
    cx.simulate_keystrokes(*handle, &keys.join(" "));
    settle(cx, *handle);
    cx.simulate_keystrokes(*handle, "enter");
    settle(cx, *handle);
}

fn palette_is_open(cx: &mut TestAppContext, (_, _, ws): &Opened) -> bool {
    cx.update(|cx| ws.read(cx).palette.is_some())
}

/// The window looks at what waits, at the moment `now`, as its tick does.
fn tick(cx: &mut TestAppContext, (_, _, ws): &Opened, now: i64) {
    cx.update(|cx| ws.update(cx, |ws, cx| ws.look_at_later(now, cx)));
    cx.run_until_parked();
}

/// What was said to the agents since the window was made: the words of each message.
fn said() -> Vec<String> {
    ChatView::said_by_threads()
        .into_iter()
        .filter_map(|(_, input)| match input {
            Input::Say { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

#[gpui_kit::test]
fn the_menu_asks_the_palette_for_the_moment_and_the_answer_sets_the_message_which_the_tick_says_once_at_its_moment(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("later-window");
    let opened = thread_window(cx);
    let chat = chat_of(cx, &opened);
    types(cx, &opened, &chat, "run the migration");

    chooses_send_later(cx, &chat);
    assert!(palette_is_open(cx, &opened), "the window asks for the moment in the palette's one line");
    assert!(cx.update(|cx| chat.read(cx).later_item().is_none()), "nothing is set by asking");

    // A line that is no moment is asked again, with the words still in the Thread's field.
    answers(cx, &opened, "soonish");
    assert!(palette_is_open(cx, &opened), "the question stays, with what is wrong said");
    assert!(cx.update(|cx| chat.read(cx).later_item().is_none()));
    assert_eq!(cx.update(|cx| chat.read(cx).draft(cx)), "run the migration");

    // Answered with a moment (the line that was wrong is selected, so what is typed takes its place), it is set: the field is empty again, and the palette is gone.
    answers(cx, &opened, "in 2h");
    assert!(!palette_is_open(cx, &opened));
    let later = cx.update(|cx| chat.read(cx).later_item().cloned()).expect("the message is set");
    assert_eq!(cx.update(|cx| chat.read(cx).draft(cx)), "", "the field is empty again, as after a send");
    assert_eq!(later.words, "run the migration");
    assert!(said().is_empty(), "nothing is said by setting it");

    // The window's ticks: nothing before the moment, one message at it, and none after.
    for now in (later.made..later.due).step_by(60) {
        tick(cx, &opened, now);
    }
    tick(cx, &opened, later.due - 1);
    assert!(said().is_empty());
    tick(cx, &opened, later.due);
    assert_eq!(said(), ["run the migration"]);
    tick(cx, &opened, later.due);
    tick(cx, &opened, later.due + 1);
    assert_eq!(said().len(), 1, "once");
}

#[gpui_kit::test]
fn a_press_with_nothing_written_asks_nothing_and_a_thread_with_a_message_set_is_not_asked_again(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("later-window-refused");
    let opened = thread_window(cx);
    let chat = chat_of(cx, &opened);
    chooses_send_later(cx, &chat);
    assert!(!palette_is_open(cx, &opened), "an empty field has nothing to set for later");

    types(cx, &opened, &chat, "first");
    chooses_send_later(cx, &chat);
    answers(cx, &opened, "in 1h");
    assert!(cx.update(|cx| chat.read(cx).later_item().is_some()));
    types(cx, &opened, &chat, "second");
    chooses_send_later(cx, &chat);
    assert!(!palette_is_open(cx, &opened), "one message waits at a time: the second is not asked for");
    assert_eq!(cx.update(|cx| chat.read(cx).draft(cx)), "second", "and what is written stays");
}
