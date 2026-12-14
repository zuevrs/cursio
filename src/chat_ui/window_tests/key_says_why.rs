//! A key of the field that finds nothing to do says why, in a note of the Thread, and does not go quiet: Command-/ (Control-/ on a PC) where the chip of the model opens no menu.

use super::model_agent_tabs::press;
use super::*;

/// The keyboard in the field, as it is when a person presses a key in the Thread.
fn keyboard_in_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.focus(window, cx)))).unwrap();
}

/// What the Thread has said as notes, in order.
fn said(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    cx.update(|cx| notes(terminal, cx))
}

#[gpui_kit::test]
fn the_key_of_the_models_says_why_where_the_chip_opens_no_menu(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    assert!(!view.read_with(cx, |view, cx| view.foot_opens_a_menu(cx)), "a Thread whose agent told no settings has no menu to open");
    assert!(said(cx, &terminal).is_empty(), "nothing was said before the key: {:?}", said(cx, &terminal));
    keyboard_in_field(cx, handle, &view);
    press(cx, handle, if crate::keymap::windows::windows_keys() { "ctrl-/" } else { "cmd-/" });
    assert_eq!(said(cx, &terminal), ["There is no model menu to open here"], "the key was heard, and the Thread says why it did nothing");
}
