//! A question of a plugin that comes up while a person is writing (`controls::card_keys`): a field that holds words keeps the keyboard, so that the next letter and the Return that keeps or sends
//! what was written are the field's and not the answer of the card; Tab brings the keyboard into the card; and a card that has the keyboard is answered by a Return only once a key was used in it, and
//! never by one that is held down. The window is GPUI's test platform with stand-in panes; the field that is written in is the one that names a pane, and the keys are given to it as a person's are.

use super::float_window_tests::run;
use super::plugin_prompt_window_tests::{card, frames, line, list, open_window, sent, shown, told};
use super::*;
use crate::plugin_proto::prompt::{PromptAnswer, PromptSpec};
use gpui_kit::TestAppContext;

/// The name that the person is giving the pane, as the window has it.
fn given(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Option<String> {
    cx.update(|cx| workspace.read(cx).given_name(id).map(str::to_string))
}

/// The person is naming the first pane, and has written `d b` in the field of the name: it holds words and has the keyboard.
fn naming_a_pane(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = open_window(cx);
    run(cx, handle, &workspace, |ws, window, cx| ws.start_pane_rename(91, window, cx));
    cx.simulate_keystrokes(handle, "d b");
    frames(cx, handle);
    (guard, handle, workspace)
}

/// A question comes up while the field of a name holds words: the next letter and the Return are the field's. The letter would narrow a list, or replace a line, and the Return would answer
/// the question, were they the card's.
fn keys_stay_with_the_field(cx: &mut TestAppContext, prompt: u64, spec: PromptSpec) {
    let (_guard, handle, workspace) = naming_a_pane(cx);
    told(cx, handle, &workspace, prompt, spec);
    assert!(card(cx, &workspace).is_some(), "the question has its card");

    cx.simulate_keystrokes(handle, "a enter");
    cx.run_until_parked();
    assert!(sent(cx, &workspace).is_empty(), "nothing was answered to the plugin: {:?}", sent(cx, &workspace));
    assert_eq!(shown(cx, &workspace), Some(prompt), "the question is still open");
    assert_eq!(given(cx, &workspace, 91), Some("dba".to_string()), "the letter went into the field of the name, and the Return kept the name");
}

#[gpui_kit::test]
fn a_list_that_a_plugin_asks_while_a_field_holds_words_leaves_the_next_letter_and_the_return_to_the_field(cx: &mut TestAppContext) {
    keys_stay_with_the_field(cx, 8, list(false));
}

#[gpui_kit::test]
fn a_line_that_a_plugin_asks_while_a_field_holds_words_leaves_the_next_letter_and_the_return_to_the_field(cx: &mut TestAppContext) {
    keys_stay_with_the_field(cx, 7, line());
}

#[gpui_kit::test]
fn tab_gives_a_card_that_left_the_keyboard_the_keyboard_and_a_return_then_answers_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = naming_a_pane(cx);
    told(cx, handle, &workspace, 8, list(false));

    cx.simulate_keystrokes(handle, "tab");
    cx.run_until_parked();
    assert!(sent(cx, &workspace).is_empty(), "Tab brings the keyboard into the card and answers nothing");
    cx.simulate_keystrokes(handle, "enter");
    cx.run_until_parked();
    assert_eq!(sent(cx, &workspace), [(8, PromptAnswer::Picked { ids: vec!["a".into()], text: None })], "now the Return picks the row that is lit");
}

#[gpui_kit::test]
fn a_card_that_took_the_keyboard_is_answered_by_a_return_only_after_a_key_was_used_in_it_and_not_by_a_held_one(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_window(cx);
    // No field of the window holds words, so the card takes the keyboard.
    told(cx, handle, &workspace, 8, list(false));

    cx.simulate_keystrokes(handle, "enter");
    cx.run_until_parked();
    assert!(sent(cx, &workspace).is_empty(), "a Return that was there before any key was used in the card answers nothing");
    assert_eq!(shown(cx, &workspace), Some(8), "and the question is open");

    cx.simulate_keystrokes(handle, "down");
    let held = KeyDownEvent { keystroke: gpui_kit::Keystroke::parse("enter").expect("a key"), is_held: true, prefer_character_input: false };
    cx.update_window(handle, |_, window, cx| window.dispatch_event(gpui_kit::PlatformInput::KeyDown(held), cx)).expect("the window is open");
    cx.run_until_parked();
    assert!(sent(cx, &workspace).is_empty(), "a Return that is held down answers nothing either");

    cx.simulate_keystrokes(handle, "enter");
    cx.run_until_parked();
    assert_eq!(sent(cx, &workspace), [(8, PromptAnswer::Picked { ids: vec!["b".into()], text: None })], "a Return that is pressed picks the row that is lit");
}
