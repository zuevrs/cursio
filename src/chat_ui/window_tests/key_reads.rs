//! What `Explain a shortcut` asks of a Thread (`key_reads.rs`) against what the same press then does, for each state that changes it: the three keys that switch what the footer shows hold the press
//! only where the agent lists the thing (and a layout that types a letter under Option leaves Option-O, Option-P and Option-T to the field), Shift-Tab is the mode's only where a mode is to be stepped
//! and no permission waits, a permission that waits has Tab and Shift-Tab for the card, a card that has the keyboard has its own keys and the field is given none of them, Control or Option with a digit
//! picks a row of a question, and Option-H shuts its card. The dry run is asked first and the press is made after it, in the same window: what the two say of the press is one fact. No agent runs.

use super::ask_attach::{asked, question};
use super::key_steps::{hello, in_the_field, key, set};
use super::menus_and_slash::{claude_settings, slash_setting};
use super::mentions_and_drafts::permission;
use super::model_keys::{claude_with, codex_with_fast};
use super::*;
use crate::actions::{CycleMode, ThreadNextModel, ThreadNextThinking, ThreadSwitchFast};
use crate::keymap::explain::{Place, Reads, Where};
use gpui_kit::Keystroke;

fn stroke(words: &str) -> Keystroke {
    crate::testkit::keys::parse(words).expect("a keystroke")
}

/// Whether the handler of `action` takes the press `keys`, as the Thread stands: what the explanation asks.
fn takes(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, action: &dyn gpui_kit::Action, keys: &str) -> bool {
    let keys = stroke(keys);
    cx.update_window(handle, |_, _, cx| view.read(cx).takes_the_key_of(action, &keys, cx)).expect("the window is open")
}

/// What the Thread says it does by itself with the press `keys`, as it stands.
fn reads(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, keys: &str) -> Option<Reads> {
    let keys = stroke(keys);
    cx.update_window(handle, |_, window, cx| view.read(cx).key_reads(&keys, window, cx)).expect("the window is open")
}

/// The press is made, and whether the agent was asked anything for it.
fn asks_the_agent(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) -> bool {
    forget_told();
    key(cx, handle, keys);
    !said_so().is_empty()
}

/// Where the keyboard is: the card that asks, the field of the message.
fn keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> (bool, bool) {
    let (card, _, field) = cx.update_window(handle, |_, window, cx| view.read(cx).keyboard_place(window)).expect("the window is open");
    (card, field)
}

/// The keyboard is given to the field of the message, where it is when a person writes.
fn into_the_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
    })
    .expect("the window is open");
}

/// A window whose field had the keyboard when the agent asked leave to run a command, with the app's own keys, and an agent that lists modes: the card has taken the keyboard.
fn a_permission_waits(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let said = vec![hello(), claude_settings("default"), Event::User { text: "run the tests".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }];
    let (guard, handle, terminal, view) = in_the_field(cx, said);
    cx.update_window(handle, |_, window, cx| {
        let ask = permission(1, "cargo test", "execute", vec![Detail::Output("$ cargo test --release".into())]);
        terminal.update(cx, |terminal, cx| terminal.hears(&ask, cx));
        view.update(cx, |view, cx| view.ask_sync(window, cx));
    })
    .expect("the window is open");
    forget_told();
    (guard, handle, terminal, view)
}

fn is_a_command_of_the_thread(reads: &Option<Reads>) -> bool {
    matches!(reads, Some(Reads::Command(_, Place::Thread)))
}

#[gpui_kit::test]
fn shift_tab_is_the_modes_key_where_a_mode_is_to_be_stepped_and_the_press_asks_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = in_the_field(cx, vec![hello(), claude_settings("default")]);
    assert!(takes(cx, handle, &view, &CycleMode, "shift-tab"), "the agent lists modes: the handler takes the press");
    assert!(asks_the_agent(cx, handle, "shift-tab"), "and the press asks the agent for the next mode: {:?}", said_so());
    assert_eq!(said_so(), vec![set("mode", "acceptEdits")]);
}

#[gpui_kit::test]
fn shift_tab_is_no_holders_press_where_the_agent_lists_no_mode_and_the_press_asks_nothing(cx: &mut TestAppContext) {
    let only_models = Event::Settings { items: vec![slash_setting("model", "Model", "model", "sonnet", &[("sonnet", "Claude Sonnet 4.5"), ("opus", "Claude Opus 4.1")])] };
    let (_guard, handle, _terminal, view) = in_the_field(cx, vec![hello(), only_models]);
    assert!(!takes(cx, handle, &view, &CycleMode, "shift-tab"), "no mode to step: the handler passes the press on");
    assert!(!asks_the_agent(cx, handle, "shift-tab"), "and the press asks the agent nothing: {:?}", said_so());
}

#[gpui_kit::test]
fn the_three_option_keys_are_the_holders_only_where_the_agent_lists_the_thing_and_the_press_asks_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = in_the_field(cx, vec![hello(), claude_with("sonnet", "high")]);
    assert!(takes(cx, handle, &view, &ThreadNextModel, "alt-p"), "models are listed: Option-P is the handler's");
    assert!(takes(cx, handle, &view, &ThreadNextThinking, "alt-t"), "levels are listed: Option-T is the handler's");
    assert!(!takes(cx, handle, &view, &ThreadSwitchFast, "alt-o"), "no fast mode is listed: Option-O is the field's");
    assert!(asks_the_agent(cx, handle, "alt-p"), "and the press of Option-P asks the agent");
    assert!(asks_the_agent(cx, handle, "alt-t"), "and so does the press of Option-T");
    assert!(!asks_the_agent(cx, handle, "alt-o"), "while Option-O asks it nothing: {:?}", said_so());

    // A layout that types a letter under Option on that key: the press is the person's words, and the handler passes it on whatever the agent lists.
    assert!(!takes(cx, handle, &view, &ThreadNextThinking, "alt-t->\u{fe}"), "Option-T types a letter on this layout: it is the field's");
    assert!(!asks_the_agent(cx, handle, "alt-t->\u{fe}"), "and the press asks nothing: {:?}", said_so());
    assert!(takes(cx, handle, &view, &ThreadNextThinking, "alt-t"), "the same key on a layout that types nothing there is the handler's again");
}

#[gpui_kit::test]
fn option_o_is_the_holder_where_the_agent_has_a_fast_mode_and_the_press_turns_it_on(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = in_the_field(cx, codex_with_fast(false));
    assert!(takes(cx, handle, &view, &ThreadSwitchFast, "alt-o"), "fast mode is listed: Option-O is the handler's");
    assert!(asks_the_agent(cx, handle, "alt-o"), "and the press asks the agent for it");
    assert_eq!(said_so(), vec![set("fast-mode", "true")]);
}

#[gpui_kit::test]
fn the_keys_of_the_footer_are_no_holders_where_the_agent_has_said_nothing_of_what_it_can_change(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = in_the_field(cx, vec![hello()]);
    let rows: [(&dyn gpui_kit::Action, &str); 4] = [(&ThreadNextModel, "alt-p"), (&ThreadNextThinking, "alt-t"), (&ThreadSwitchFast, "alt-o"), (&CycleMode, "shift-tab")];
    for (action, keys) in rows {
        assert!(!takes(cx, handle, &view, action, keys), "{keys}: nothing is listed");
    }
    for keys in ["alt-p", "alt-t", "alt-o", "shift-tab"] {
        assert!(!asks_the_agent(cx, handle, keys), "{keys} asks nothing: {:?}", said_so());
    }
}

#[gpui_kit::test]
fn a_permission_that_waits_has_tab_and_shift_tab_for_its_card_and_the_press_brings_the_keyboard_there_and_steps_no_mode(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = a_permission_waits(cx);
    // The card took the keyboard when it came up over the empty field: the person has gone back to the field since.
    into_the_field(cx, handle, &view);
    assert_eq!(keyboard(cx, handle, &view), (false, true), "the keyboard is in the field, and the card waits");
    assert!(!takes(cx, handle, &view, &CycleMode, "shift-tab"), "a mode is listed, and the handler of its key passes the press on to the card that waits");
    for keys in ["tab", "shift-tab"] {
        let said = reads(cx, handle, &view, keys);
        assert!(is_a_command_of_the_thread(&said), "{keys} is the Thread's own command while a permission waits: {said:?}");
    }
    assert_eq!(keyboard(cx, handle, &view), (false, true), "the answer moved nothing");
    key(cx, handle, "shift-tab");
    assert!(keyboard(cx, handle, &view).0, "the press brought the keyboard into the card, as the answer said");
    assert!(said_so().is_empty(), "and stepped no mode, answered nothing: {:?}", said_so());
}

#[gpui_kit::test]
fn a_card_that_has_the_keyboard_has_its_keys_and_the_field_is_given_none_of_them(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = a_permission_waits(cx);
    assert_eq!(keyboard(cx, handle, &view), (true, false), "the card has the keyboard");
    for keys in ["enter", "space", "tab", "shift-tab"] {
        assert_eq!(reads(cx, handle, &view, keys), Some(Reads::GivenTo(Where::Question)), "{keys} is the card's");
    }
    // A key that the card has no use for is a command's or the message's: the card does not have it.
    for keys in ["cmd-k", "f5", "backspace", "x"] {
        let said = reads(cx, handle, &view, keys);
        assert!(!matches!(said, Some(Reads::GivenTo(Where::Question))), "{keys} is not the card's: {said:?}");
    }
    // The keyboard is in the field: the card has none of them.
    into_the_field(cx, handle, &view);
    for keys in ["enter", "space"] {
        assert_eq!(reads(cx, handle, &view, keys), None, "{keys} goes to the field while the keyboard is there");
    }
    assert!(said_so().is_empty(), "the answers asked nothing of the agent: {:?}", said_so());
}

#[gpui_kit::test]
fn control_and_option_with_a_digit_pick_the_row_the_question_has_and_no_other(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, question(false, false, None));
    for keys in ["ctrl-1", "ctrl-2", "alt-1", "alt-2"] {
        let said = reads(cx, handle, &view, keys);
        assert!(is_a_command_of_the_thread(&said), "{keys} picks a row of the question that waits: {said:?}");
    }
    for keys in ["ctrl-3", "ctrl-9", "alt-3"] {
        assert_eq!(reads(cx, handle, &view, keys), None, "{keys} has no row to pick: the question has two");
    }
    assert!(said_so().is_empty(), "the answers asked nothing of the agent: {:?}", said_so());
    key(cx, handle, "ctrl-2");
    assert!(said_so().iter().any(|input| matches!(input, chat::Input::Answer { ask: 31, choice: Some(1) })), "the press picked the second row, as the answer said: {:?}", said_so());
}

#[gpui_kit::test]
fn option_h_is_the_key_that_shuts_the_card_of_a_question_that_waits(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, question(false, false, None));
    let said = reads(cx, handle, &view, "alt-h");
    assert!(is_a_command_of_the_thread(&said), "Option-H shuts the card of the question that waits: {said:?}");
    assert!(!cx.update_window(handle, |_, _, cx| view.read(cx).ask.draft.shut).expect("the window is open"), "the answer shut nothing");
    key(cx, handle, "alt-h");
    assert!(cx.update_window(handle, |_, _, cx| view.read(cx).ask.draft.shut).expect("the window is open"), "the press shut the card");
}

#[gpui_kit::test]
fn option_h_is_the_key_of_a_letter_where_no_question_waits(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = in_the_field(cx, vec![hello()]);
    assert_eq!(reads(cx, handle, &view, "alt-h"), None, "with no question Option-H is the key of a letter");
}
