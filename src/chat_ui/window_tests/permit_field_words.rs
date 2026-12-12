//! What the empty field says under a permission that waits (`ask_dock::permit_words`): which keys answer the card, until the keyboard has been used in it. The words are all that
//! changed: Return in the field answers nothing, so that a stray key never runs a command. No agent runs.

use super::*;
use crate::chat_ui::ask_card::Act;
use gpui_kit::{KeyBinding, NoAction};

/// A key, and the frame that follows it.
fn press(window: &mut Window, cx: &mut App, keys: &str) {
    window.press(keys, cx);
    window.render_frame(cx);
}

/// What the field of the Thread says after the frames that settle it.
fn says(view: &Entity<ChatView>, window: &mut Window, cx: &mut App) -> String {
    drawn_at(window, cx, 900.0);
    view.read(cx).says.clone()
}

/// A window whose field had the keyboard when the agent asked: `ask` is what the agent said to ask it, in a turn that is at work.
fn window_asking(cx: &mut TestAppContext, ask: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let said = vec![Event::User { text: "run the tests".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }];
    let (guard, handle, terminal, view) = chat_window(cx, true, said);
    // What the app binds after the library's keys: a chat with a permission waiting keeps Tab for itself.
    cx.update(|cx| cx.bind_keys([KeyBinding::new("tab", NoAction, Some("Permit")), KeyBinding::new("shift-tab", NoAction, Some("Permit"))]));
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
        terminal.update(cx, |terminal, cx| terminal.hears(&ask, cx));
        view.update(cx, |view, cx| view.ask_sync(window, cx));
    })
    .unwrap();
    forget_told();
    (guard, handle, view)
}

/// A call that the agent asks leave to make, as a command or as anything else.
fn call(title: &str, kind: &str) -> Vec<Event> {
    permission(1, title, kind, vec![Detail::Output(format!("$ {title}"))])
}

/// A question that has rows to pick and no button that answers by Return from the field.
fn question() -> Vec<Event> {
    vec![Event::Ask {
        id: 2,
        what: AskKind::Question,
        title: "Which parser?".into(),
        details: vec![],
        offers: vec!["Hand-written".into(), "nom".into()],
        shape: chat::Shape::default(),
    }]
}

/// What the field says of the same turn while nothing is asked: the words that the field has when it has nothing to say of keys.
fn ordinary(cx: &mut TestAppContext) -> String {
    let (_guard, handle, view) = window_asking(cx, Vec::new());
    cx.update_window(handle, |_, window, cx| says(&view, window, cx)).unwrap()
}

#[gpui_kit::test]
fn a_permission_that_waits_says_which_keys_answer_it_until_the_keyboard_has_been_used_in_its_card(cx: &mut TestAppContext) {
    let plain = ordinary(cx);
    let (_guard, handle, view) = window_asking(cx, call("cargo test", "execute"));
    cx.update_window(handle, |_, window, cx| {
        let waiting = says(&view, window, cx);
        assert!(waiting.contains("Tab") && waiting.contains("Return"), "the field names the keys that answer the card: {waiting:?}");
        assert_ne!(waiting, plain, "and they are not the words of a field that asks nothing");
        // The first Tab puts the keyboard in the card and the buttons say their own keys: the field has its own words again.
        press(window, cx, "tab");
        assert_eq!(says(&view, window, cx), plain, "the buttons say their keys now, and the field is the field's again");
    })
    .unwrap();
}

#[gpui_kit::test]
fn return_in_the_field_still_answers_nothing_and_a_click_back_into_it_brings_the_words_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window_asking(cx, call("cargo test", "execute"));
    cx.update_window(handle, |_, window, cx| {
        let waiting = says(&view, window, cx);
        press(window, cx, "tab");
        assert_ne!(says(&view, window, cx), waiting, "the keyboard is in the card");
        // The person goes back into the field: the buttons are no longer the ring's, so the field says the way again.
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        assert_eq!(says(&view, window, cx), waiting, "back in the field, the way to the buttons is said again");
        // And a Return there is what it was: it runs nothing, whatever the field says of the way.
        press(window, cx, "enter");
        assert!(said_so().is_empty(), "Return in the field answered the card: {:?}", said_so());
        assert!(view.read(cx).composer.read(cx).value().trim().is_empty(), "and wrote nothing");
    })
    .unwrap();
    assert!(said_so().is_empty(), "nothing was told to the agent: {:?}", said_so());
}

#[gpui_kit::test]
fn a_card_that_is_no_permission_or_is_put_away_says_nothing_of_keys(cx: &mut TestAppContext) {
    let plain = ordinary(cx);
    {
        let (_guard, handle, view) = window_asking(cx, question());
        let said = cx.update_window(handle, |_, window, cx| says(&view, window, cx)).unwrap();
        assert_eq!(said, plain, "a question is answered by its rows, and the field is the field's");
    }
    let (_guard, handle, view) = window_asking(cx, call("cargo test", "execute"));
    cx.update_window(handle, |_, window, cx| {
        assert_ne!(says(&view, window, cx), plain, "the permission says the way");
        // Put away to its pill, the card is not the keyboard's to be reached by Tab, so the field does not say that it is.
        view.update(cx, |view, cx| view.ask_act(Act::Shut(true), window, cx));
        assert_eq!(says(&view, window, cx), plain, "a card that is shut is not answered from the keyboard");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_permission_for_something_other_than_a_command_names_the_keys_in_the_words_of_its_own_button(cx: &mut TestAppContext) {
    let run = {
        let (_guard, handle, view) = window_asking(cx, call("cargo test", "execute"));
        cx.update_window(handle, |_, window, cx| says(&view, window, cx)).unwrap()
    };
    let (_guard, handle, view) = window_asking(cx, call("Edit main.rs", "edit"));
    cx.update_window(handle, |_, window, cx| {
        let edit = says(&view, window, cx);
        assert!(edit.contains("Tab") && edit.contains("Return"), "the keys are the same for every permission: {edit:?}");
        assert_ne!(edit, run, "a command card has `Run` and any other has `Allow`, and the field says the one the card has");
    })
    .unwrap();
}
