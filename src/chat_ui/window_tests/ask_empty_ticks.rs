//! `Continue` of a choice of several with nothing ticked: the person says none of these. The button is there to press and sends the empty list as the answer, where it used to wait for a
//! tick; a choice of one has no such answer and its button waits as it did, and no key sends the empty list by chance (Return in the field or on the card needs a tick, as it did).

use super::ask_attach::asked;
use super::*;
use crate::chat_ui::ask_card::Act;

/// A question of two offers and a row for words, to pick several of or one of.
fn parts(multi: bool) -> Event {
    Event::Ask {
        id: 52,
        what: AskKind::Question,
        title: "Which of these do you want?".into(),
        details: vec![],
        offers: vec!["ALPHA".into(), "BRAVO".into()],
        shape: chat::Shape { multi, free: Some("Other (type your own)".into()), ..chat::Shape::default() },
    }
}

#[gpui_kit::test]
fn continue_on_a_choice_of_several_with_nothing_ticked_sends_the_empty_list(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, parts(true));
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).ask.draft.picks.is_empty(), "nothing is ticked");
        view.update(cx, |view, cx| view.ask_act(Act::Send, window, cx));
        assert!(
            matches!(said_so().as_slice(), [chat::Input::Pick { ask: 52, chosen, text: None }] if chosen.is_empty()),
            "the empty list is the answer: {:?}",
            said_so()
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn continue_on_a_choice_of_one_with_nothing_picked_sends_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, parts(false));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask_act(Act::Send, window, cx));
        assert!(said_so().is_empty(), "a choice of one has no empty answer: {:?}", said_so());
    })
    .unwrap();
}

#[gpui_kit::test]
fn return_on_a_choice_of_several_with_nothing_ticked_sends_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = asked(cx, parts(true));
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        window.press("down", cx);
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(said_so().is_empty(), "a key that is pressed by chance is no answer of none: {:?}", said_so());
    })
    .unwrap();
}
