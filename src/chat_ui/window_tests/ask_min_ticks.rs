//! A choice of several that the agent gave a least number of ticks for (`minItems` of the field of its form, `Shape::fewest`): `Continue` stays off while fewer are ticked, and is on when that many are,
//! and no key sends before. A card that has no such number is as `ask_empty_ticks` has it: nothing ticked is sent as the empty list.

use super::ask_attach::asked;
use super::*;
use crate::chat_ui::ask_card::Act;

/// A question of three offers and a row for words, to pick several of, where the agent says that `fewest` of them must be ticked (0 where it says none).
fn parts(fewest: u16) -> Event {
    Event::Ask {
        id: 53,
        what: AskKind::Question,
        title: "Which of these do you want?".into(),
        details: vec![],
        offers: vec!["ALPHA".into(), "BRAVO".into(), "CHARLIE".into()],
        shape: chat::Shape { multi: true, fewest, free: Some("Other (type your own)".into()), ..chat::Shape::default() },
    }
}

/// What the card of the question that asks says of what is ticked now, with `words` written in its field: whether `Continue` can send it, and whether the keys have an answer to send.
fn says(view: &Entity<ChatView>, words: &str, cx: &App) -> (bool, bool) {
    let (ask, ix) = view.read(cx).ask_now(cx).expect("the question that asks");
    let spec = view.read(cx).ask_spec(&ask, ix, cx);
    let draft = &view.read(cx).ask.draft;
    (draft.can_send(&spec, words), draft.has_answer(&spec, words))
}

#[gpui_kit::test]
fn continue_is_off_with_nothing_ticked_when_the_agent_asks_for_one_and_is_on_after_one_tick(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, parts(1));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        assert!(boxes.contains_key("chat-ask-53-send"), "the button is drawn, off: {:?}", boxes.keys().filter(|name| name.starts_with("chat-ask-53")).collect::<Vec<_>>());
        assert!(view.read(cx).ask.draft.picks.is_empty(), "nothing is ticked");
        assert_eq!(says(&view, "", cx), (false, false), "`Continue` is off, and the keys have nothing to send, while fewer are ticked than the agent asked for");
        // The button and the act that it is send nothing.
        click_named(window, cx, "chat-ask-53-send");
        view.update(cx, |view, cx| view.ask_act(Act::Send, window, cx));
        assert!(said_so().is_empty(), "no answer goes with fewer ticks than the agent asked for: {:?}", said_so());
        // One tick is what was asked: the button is on, and it sends that tick and nothing else.
        view.update(cx, |view, cx| view.ask_act(Act::Row(1), window, cx));
        assert_eq!(says(&view, "", cx), (true, true), "`Continue` is on with one ticked");
        click_named(window, cx, "chat-ask-53-send");
        assert!(
            matches!(said_so().as_slice(), [chat::Input::Pick { ask: 53, chosen, text: None }] if chosen == &[1]),
            "the one tick is the answer: {:?}",
            said_so()
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn continue_waits_for_the_second_tick_when_the_agent_asks_for_two_and_goes_off_again_with_a_tick_taken_off(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, parts(2));
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
        view.update(cx, |view, cx| view.ask_act(Act::Row(0), window, cx));
        assert_eq!(says(&view, "", cx), (false, false), "one of two that were asked for is off");
        // Return with one tick sends nothing.
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(said_so().is_empty(), "a key does not send what the button does not: {:?}", said_so());
        view.update(cx, |view, cx| view.ask_act(Act::Row(2), window, cx));
        assert_eq!(says(&view, "", cx), (true, true), "two ticked is on");
        // A tick taken off puts the button off again.
        view.update(cx, |view, cx| view.ask_act(Act::Row(2), window, cx));
        assert_eq!(says(&view, "", cx), (false, false), "one ticked again is off");
        view.update(cx, |view, cx| view.ask_act(Act::Row(2), window, cx));
        view.update(cx, |view, cx| view.ask_act(Act::Send, window, cx));
        assert!(
            matches!(said_so().as_slice(), [chat::Input::Pick { ask: 53, chosen, text: None }] if chosen == &[0, 2]),
            "the two ticks are the answer: {:?}",
            said_so()
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_least_that_is_more_than_the_card_has_to_tick_is_held_to_what_it_has_and_does_not_leave_the_button_off_for_good(cx: &mut TestAppContext) {
    // Three offers and the row for words are four things to tick, and 9 is asked for.
    let (_guard, handle, _terminal, view) = asked(cx, parts(9));
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
        for at in 0..3 {
            view.update(cx, |view, cx| view.ask_act(Act::Row(at), window, cx));
        }
        assert_eq!(says(&view, "", cx), (false, false), "the three offers are not the four things that 9 is held to");
        // The row for words ticked, with words in it: all that can be ticked is ticked.
        view.update(cx, |view, cx| view.ask_act(Act::Row(3), window, cx));
        assert_eq!(says(&view, "my own line", cx), (true, true), "every row ticked, and words of their own");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_card_that_has_no_least_is_as_it_was_and_sends_the_empty_list(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, parts(0));
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
        assert_eq!(says(&view, "", cx), (true, false), "nothing ticked can be sent by the button where the agent asks for none, and the keys have no answer");
        view.update(cx, |view, cx| view.ask_act(Act::Send, window, cx));
        assert!(matches!(said_so().as_slice(), [chat::Input::Pick { ask: 53, chosen, text: None }] if chosen.is_empty()), "the empty list: {:?}", said_so());
    })
    .unwrap();
}
