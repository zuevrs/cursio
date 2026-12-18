//! Where a keyboard that a sheet over the window took can go back to in a Thread that asks (`ChatView::card_keeps_the_place`, what `Workspace::give_the_keyboard_back` asks before it puts
//! the keyboard in the card): the card that asks while its question waits, and nothing once the question has gone, because a handle that no element holds would be a dead keyboard.

use super::ask_attach::asked;
use super::*;

/// The agent asks leave to run a command, with the three answers that a permission has.
fn leave_to_run() -> Event {
    Event::Ask {
        id: 5,
        what: AskKind::Permission,
        title: "cargo".into(),
        details: vec![crate::chat::Detail::Output("$ cargo test".into())],
        offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
        shape: chat::Shape::default(),
    }
}

#[gpui_kit::test]
fn the_card_that_asks_is_a_place_for_the_keyboard_to_go_back_to_while_its_question_waits(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, leave_to_run());
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        let view = view.read(cx);
        assert!(view.ask.focus.is_focused(window), "the keyboard is in the card when the sheet comes over the window");
        let card = view.ask.focus.clone();
        assert!(view.card_keeps_the_place(&card, window, cx), "the card that waits is a place to go back to");
        assert!(!view.card_keeps_the_place(&view.focus, window, cx), "the line to write in is the pane's own place, which the pane gives, not the card's");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_question_that_went_while_the_keyboard_was_away_leaves_no_place_to_go_back_to(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asked(cx, leave_to_run());
    let card = cx
        .update_window(handle, |_, window, cx| {
            drawn_at(window, cx, 900.0);
            view.read(cx).ask.focus.clone()
        })
        .unwrap();
    cx.update_window(handle, |_, window, cx| {
        // A sheet has the keyboard, and the question is answered somewhere else (the Board, the rail) while it does.
        view.update(cx, |view, cx| window.focus(&view.focus, cx));
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Answered { id: 5, label: Some("Allow once".into()), ok: true }], cx));
        view.update(cx, |view, cx| view.ask_sync(window, cx));
        drawn_at(window, cx, 900.0);
        let view = view.read(cx);
        assert!(view.ask_now(cx).is_none(), "nothing waits for an answer now");
        assert!(!view.card_keeps_the_place(&card, window, cx), "the handle of the card is still alive, and the card is not: the keyboard goes to the line to write in");
    })
    .unwrap();
}
