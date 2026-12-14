//! A key of the field that finds nothing to do says why, in a quiet note of the Thread, and is not silent: Command-/ (Control-/ on a PC) where the chip of the model opens no menu, Shift-Command-/
//! where the agent has no level of how much it thinks, Command-. where it has no mode, and Shift-Command-I where no message can be taken back. The words are the ones that the typed command or the
//! arrow under a message already says (`chat_offer::refused_by_key`, `reasons`), so that a key and its twin never disagree; pressed twice, a key says it once (`quiet_once`).

use super::model_agent_tabs::press;
use super::*;

/// The keyboard in the field, as it is when a person presses a key in the Thread.
fn keyboard_in_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.focus(window, cx)))).unwrap();
}

/// What the Thread has said as quiet notes (the tone of a word of the window's own that is no failure), in order.
fn said(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    cx.update(|cx| {
        terminal
            .read(cx)
            .chat()
            .map(|log| {
                log.items
                    .iter()
                    .filter_map(|item| match item {
                        Item::Note { text, bad: false } => Some(text.clone()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// What the Thread said after `before` was read: the quiet notes that came since, with the ones that were there left as they were.
fn said_since(cx: &mut TestAppContext, terminal: &Entity<Terminal>, before: &[String]) -> Vec<String> {
    let after = said(cx, terminal);
    assert_eq!(&after[..before.len().min(after.len())], before, "what was said before the key stays as it was");
    after[before.len().min(after.len())..].to_vec()
}

/// The chord on a Mac, or its twin on a PC.
fn chord(mac: &'static str, pc: &'static str) -> &'static str {
    if crate::keymap::windows::windows_keys() { pc } else { mac }
}

#[gpui_kit::test]
fn the_key_of_the_models_says_why_where_the_chip_opens_no_menu(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    assert!(!view.read_with(cx, |view, cx| view.foot_opens_a_menu(cx)), "a Thread whose agent told no settings has no menu to open");
    let before = said(cx, &terminal);
    keyboard_in_field(cx, handle, &view);
    press(cx, handle, chord("cmd-/", "ctrl-/"));
    assert_eq!(said_since(cx, &terminal, &before), ["There is no model menu to open here"], "the key was heard, and the Thread says why it did nothing");
}

#[gpui_kit::test]
fn the_key_of_the_levels_and_the_key_of_the_access_say_what_the_typed_commands_say_and_say_it_once(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let before = said(cx, &terminal);
    keyboard_in_field(cx, handle, &view);
    press(cx, handle, chord("cmd-shift-/", "ctrl-shift-/"));
    let told = said_since(cx, &terminal, &before);
    assert!(told.len() == 1 && told[0].contains("has no thinking level to set"), "the key of the levels says there is none: {told:?}");
    press(cx, handle, chord("cmd-shift-/", "ctrl-shift-/"));
    assert_eq!(said_since(cx, &terminal, &before), told, "pressed again it does not fill the Thread with the same line");
    press(cx, handle, chord("cmd-.", "ctrl-."));
    let both = said_since(cx, &terminal, &before);
    assert!(both.len() == 2 && both[1].contains("has no mode to change"), "the key of the access says there is no mode: {both:?}");
}

#[gpui_kit::test]
fn the_key_that_edits_the_nearest_message_says_why_when_none_can_be_taken_back(cx: &mut TestAppContext) {
    // Nothing was said yet: there is no message of the person's to open.
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let before = said(cx, &terminal);
    keyboard_in_field(cx, handle, &view);
    press(cx, handle, chord("cmd-shift-i", "ctrl-alt-m"));
    assert_eq!(said_since(cx, &terminal, &before), ["There is no message of yours to edit here"], "no message, and the key says so");
    assert!(cx.update(|cx| view.read(cx).editing.is_none()), "and no box was opened");
}

#[gpui_kit::test]
fn the_key_that_edits_the_nearest_message_says_to_wait_or_stop_while_the_agent_is_at_work(cx: &mut TestAppContext) {
    let said_so = vec![Event::User { text: "dock it".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("Editing".into()), secs: 2 }];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said_so);
    let before = said(cx, &terminal);
    keyboard_in_field(cx, handle, &view);
    press(cx, handle, chord("cmd-shift-i", "ctrl-alt-m"));
    assert_eq!(said_since(cx, &terminal, &before), ["The agent is at work: wait or stop it first"], "the arrow back is not offered at work, and its key says why");
    assert!(cx.update(|cx| view.read(cx).editing.is_none()), "and no box was opened");
}
