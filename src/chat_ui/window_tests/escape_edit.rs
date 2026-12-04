//! Escape twice on the empty field of a Thread of an agent that is not omp: the last message of the person that can be edited opens as the box that edits it, as the double Escape
//! of Claude Code and of Cursor goes back to a message. The first Escape stays what it was, and omp's Thread keeps its rewind. No agent runs: what it says is told to the Thread's
//! log as the program tells it.

use super::*;
use std::time::Duration;

/// The Thread of an agent called `who`, ready, in the folder `/w`, with a finished turn for each of `texts`.
fn thread(cx: &mut TestAppContext, who: &str, texts: &[&str]) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut events = vec![Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("live-0001".into()) }];
    for text in texts {
        events.push(Event::User { text: (*text).into(), queued: false, files: Vec::new() });
        events.push(Event::Said { text: "An answer.".into(), fresh: true });
        events.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    let (guard, handle, terminal, view) = slash_window(cx, events);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from("/w"))));
    cx.update(crate::app::bind_keys);
    (guard, handle, terminal, view)
}

/// A key pressed with the keyboard in the field of the Thread, as a person does it.
fn press_in_the_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.focus(window, cx)));
        window.press(keys, cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// What the box that edits a message holds, as the place of its message in the Thread's items and its words: none where no box is open.
fn open_box(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<(usize, String)> {
    cx.update(|cx| view.read(cx).editing.as_ref().map(|edit| (edit.ix, edit.field.read(cx).value().to_string())))
}

/// The place in the Thread's items of its n-th message of the person.
fn message_at(cx: &mut TestAppContext, terminal: &Entity<Terminal>, n: usize) -> usize {
    cx.update(|cx| {
        let log = terminal.read(cx).chat().expect("a conversation");
        log.items.iter().enumerate().filter(|(_, item)| matches!(item, Item::User { queued: false, .. })).nth(n).map(|(at, _)| at).expect("that message")
    })
}

#[gpui_kit::test]
fn escape_twice_on_an_empty_field_opens_the_edit_of_the_last_message_and_one_alone_does_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = thread(cx, "Claude Code", &["first", "second", "third"]);
    press_in_the_field(cx, handle, &view, "escape");
    assert_eq!(open_box(cx, &view), None, "the first Escape stays what it was");
    press_in_the_field(cx, handle, &view, "escape");
    let last = message_at(cx, &terminal, 2);
    assert_eq!(open_box(cx, &view), Some((last, "third".to_string())), "the second one opens the last message, with its words");
    // The box is open now: Escape closes it, as it does for a box opened by a press, and the next two open it again.
    press_in_the_field(cx, handle, &view, "escape");
    assert_eq!(open_box(cx, &view), None);
}

#[gpui_kit::test]
fn two_escapes_that_are_far_apart_open_no_box_but_the_second_is_the_first_of_a_new_pair(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = thread(cx, "Claude Code", &["first"]);
    press_in_the_field(cx, handle, &view, "escape");
    crate::widgets::advance_clock(Duration::from_millis(900));
    press_in_the_field(cx, handle, &view, "escape");
    assert_eq!(open_box(cx, &view), None, "the second came too late to be a double one");
    press_in_the_field(cx, handle, &view, "escape");
    assert!(open_box(cx, &view).is_some(), "but it began a new pair");
}

// One window to a test: the window lock is taken once for a test, and a second window opened while the first one's guard is alive waits for a lock that its own test holds.
#[gpui_kit::test]
fn escape_twice_does_nothing_where_there_are_words_in_the_field(cx: &mut TestAppContext) {
    // Words in the field: Escape is not the way back.
    let (_guard, handle, _terminal, view) = thread(cx, "Claude Code", &["first"]);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text("some words", window, cx))).unwrap();
    press_in_the_field(cx, handle, &view, "escape");
    press_in_the_field(cx, handle, &view, "escape");
    assert_eq!(open_box(cx, &view), None);
}

#[gpui_kit::test]
fn escape_twice_does_nothing_while_the_agent_works(cx: &mut TestAppContext) {
    // The agent works: the first Escape stops it and is not the first of a pair, and no message can be taken back while it works.
    let (_guard, handle, terminal, view) = thread(cx, "Claude Code", &["first"]);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 1 }], cx);
            cx.notify();
        })
    });
    cx.run_until_parked();
    press_in_the_field(cx, handle, &view, "escape");
    press_in_the_field(cx, handle, &view, "escape");
    assert_eq!(open_box(cx, &view), None, "an Escape that stops the agent is not the first of a pair");
}

#[gpui_kit::test]
fn the_key_is_not_taken_where_nothing_was_said(cx: &mut TestAppContext) {
    // Nothing was said: there is no message to edit, and the key is not taken.
    let (_guard, handle, _terminal, view) = thread(cx, "Claude Code", &[]);
    let taken = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_edit_by_key(window, cx))).unwrap();
    assert!(!taken, "no message, no box");
    press_in_the_field(cx, handle, &view, "escape");
    press_in_the_field(cx, handle, &view, "escape");
    assert_eq!(open_box(cx, &view), None);
}

#[gpui_kit::test]
fn the_key_opens_the_box_of_the_last_message_once_and_not_again_where_it_is_open(cx: &mut TestAppContext) {
    // A message was said: the key opens its box once, and not again where it is open.
    let (_guard, handle, _terminal, view) = thread(cx, "Claude Code", &["first", "second"]);
    let taken = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_edit_by_key(window, cx))).unwrap();
    assert!(taken && open_box(cx, &view).is_some_and(|(_, words)| words == "second"));
    let again = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_edit_by_key(window, cx))).unwrap();
    assert!(!again, "the box of that message is open already");
}

#[gpui_kit::test]
fn omp_keeps_its_rewind_and_opens_no_box(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = thread(cx, "omp", &["first", "second"]);
    press_in_the_field(cx, handle, &view, "escape");
    press_in_the_field(cx, handle, &view, "escape");
    assert_eq!(open_box(cx, &view), None, "omp's double Escape is its rewind window, not the edit of a message");
    assert!(cx.update(|cx| view.read(cx).picker_sheet_report(cx).is_some()), "the rewind window is open");
}
