//! The draft that Control-S puts aside in the field of a Thread of Claude Code (`chat_ui::draft_stash`): it goes into one slot and the field is empty, the next message that is sent brings it
//! back, so does Control-S on an empty field, a second draft joins the first, and the Thread of another agent leaves the key alone. No agent runs: what the window says to it is read with
//! `said_so`.

use super::menus_and_slash::{claude_settings, slash_window, write_and_send};
use super::*;

/// A window of the app's own keys with the agent `who` told and drawn, and the keyboard in the field to write in.
pub(super) fn in_the_field(cx: &mut TestAppContext, who: &str) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let hello = Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
    let (guard, handle, _terminal, view) = slash_window(cx, vec![hello, claude_settings("default")]);
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        let _ = frames_of(window, cx);
    })
    .unwrap();
    forget_told();
    (guard, handle, view)
}

/// A key, through the window's own input path, and what it began run before this returns.
pub(super) fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| window.press(keys, cx)).unwrap();
    cx.run_until_parked();
}

/// The words are in the field, as a person's typing leaves them, and the keyboard is where it was.
pub(super) fn write(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value(text, window, cx)))).unwrap();
    cx.run_until_parked();
}

pub(super) fn field(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    cx.update(|cx| view.read(cx).draft(cx))
}

/// The words in the slot, none where nothing is put aside.
fn aside(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<String> {
    cx.update(|cx| view.read(cx).stash.as_ref().map(|stash| stash.text.clone()))
}

#[gpui_kit::test]
fn control_s_puts_the_draft_aside_and_the_next_message_that_is_sent_brings_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = in_the_field(cx, "Claude Code");
    write(cx, handle, &view, "the long thought");
    key(cx, handle, "ctrl-s");
    assert_eq!(field(cx, &view), "", "the field is empty");
    assert_eq!(aside(cx, &view).as_deref(), Some("the long thought"), "and the words are in the slot");
    // What has to be said first is said, and nothing of the draft goes with it.
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "stop, one thing first", window, cx)).unwrap();
    cx.run_until_parked();
    assert_eq!(said_so(), [chat::Input::Say { text: "stop, one thing first".into(), files: Vec::new() }], "only the new message was said");
    assert_eq!(field(cx, &view), "the long thought", "the draft is back in the field once that message is sent");
    assert_eq!(aside(cx, &view), None, "and the slot is empty");
}

#[gpui_kit::test]
fn control_s_on_an_empty_field_brings_the_draft_back_and_with_nothing_aside_the_key_is_not_taken(cx: &mut TestAppContext) {
    let (_guard, handle, view) = in_the_field(cx, "Claude Code");
    let taken = |cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.stash_key(window, cx))).unwrap();
    assert!(!taken(cx), "nothing in the field and nothing aside: the key goes on");
    write(cx, handle, &view, "kept for later");
    key(cx, handle, "ctrl-s");
    assert_eq!(aside(cx, &view).as_deref(), Some("kept for later"));
    key(cx, handle, "ctrl-s");
    assert_eq!(field(cx, &view), "kept for later", "Control-S on the empty field brings it back");
    assert_eq!(aside(cx, &view), None);
    // With the draft in the field the key puts it aside again, and it is not an empty field's.
    assert!(taken(cx), "words in the field are put aside");
    assert_eq!(field(cx, &view), "");
}

#[gpui_kit::test]
fn a_second_draft_joins_the_first_in_the_one_slot_and_the_slot_is_part_of_the_saved_draft(cx: &mut TestAppContext) {
    let (_guard, handle, view) = in_the_field(cx, "Claude Code");
    write(cx, handle, &view, "one");
    key(cx, handle, "ctrl-s");
    write(cx, handle, &view, "two");
    key(cx, handle, "ctrl-s");
    assert_eq!(aside(cx, &view).as_deref(), Some("one\n\ntwo"), "one slot, the older words first");
    // A window that closes now finds them in the field again: the saved draft has the slot's words in front of the field's.
    let saved = cx.update(|cx| view.read(cx).with_stash("three".to_string(), Vec::new()));
    assert_eq!(saved, ("one\n\ntwo\n\nthree".to_string(), Vec::new()));
    key(cx, handle, "ctrl-s");
    assert_eq!(field(cx, &view), "one\n\ntwo");
}

#[gpui_kit::test]
fn the_thread_of_another_agent_leaves_control_s_alone(cx: &mut TestAppContext) {
    let (_guard, handle, view) = in_the_field(cx, "omp");
    write(cx, handle, &view, "some words");
    let taken = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.stash_key(window, cx))).unwrap();
    assert!(!taken, "the key is Claude Code's");
    key(cx, handle, "ctrl-s");
    assert_eq!(field(cx, &view), "some words");
    assert_eq!(aside(cx, &view), None);
}
