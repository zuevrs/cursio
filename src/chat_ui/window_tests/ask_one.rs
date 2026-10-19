//! A question that is asked ALONE, with choices to pick ONE of, is answered by the pick: a press on a row, or the key of a row, sends it by the
//! one way that `Continue` sends by, once. The card stays lit for a moment once the agent has taken the answer and then folds into the line
//! that the answer leaves (where motion is wanted: else it folds at once). What is not asked so is as it was: the row for words keeps its
//! `Continue`, the questions of a set and the fields of a form keep `Next` and `Continue`, several choices and the list of a permission that
//! the card cannot tell as buttons wait for their button.

use super::*;
use crate::chat_ui::ask_card::Act;

/// A question of three choices, asked alone unless the shape says it is one of several.
fn which_parser(shape: chat::Shape) -> Event {
    Event::Ask {
        id: 21,
        what: AskKind::Question,
        title: "Which parser?".into(),
        details: vec![],
        offers: vec!["Hand-written".into(), "nom".into(), "pest".into()],
        shape,
    }
}

/// A window whose field had the keyboard when the agent asked this: the card has taken it. `motion` is whether motion is wanted in it, which
/// is the window's own and no other test's.
fn asked(cx: &mut TestAppContext, ask: Event, motion: bool) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let said = vec![Event::User { text: "choose".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }, ask];
    let (guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.ask.motion = Some(motion);
            window.focus(&view.focus, cx);
            view.ask_sync(window, cx);
        });
    })
    .unwrap();
    forget_told();
    (guard, handle, terminal, view)
}

/// The offers that were told to the agent as the answer of ask 21, in order.
fn answers() -> Vec<usize> {
    said_so()
        .iter()
        .filter_map(|said| match said {
            chat::Input::Answer { ask: 21, choice: Some(at) } => Some(*at),
            _ => None,
        })
        .collect()
}

/// Whether no ask waits and the conversation holds ask 21 as an item: what is left of it is the line of its answer, which the list draws.
fn left_as_a_line(terminal: &Entity<Terminal>, cx: &App) -> bool {
    let Some(log) = terminal.read(cx).chat() else { return false };
    log.asked().is_none() && log.items.iter().any(|item| matches!(item, crate::chat::Item::Ask(ask) if ask.id == 21))
}

/// The agent says it took the answer of ask 21: the conversation has it, and the window follows.
fn taken(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Answered { id: 21, label: Some("nom".into()), ok: true }], cx));
        view.update(cx, |view, cx| view.ask_sync(window, cx));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_press_on_a_choice_of_a_question_asked_alone_answers_it_once(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, which_parser(chat::Shape::default()), true);
    cx.update_window(handle, |_, window, cx| {
        assert!(said_so().is_empty(), "nothing is told before a press");
        view.update(cx, |view, cx| view.ask_act(Act::Row(1), window, cx));
        assert_eq!(answers(), [1], "the press is the answer: the offer of the row, told at once, with no `Continue` after it");
        // A second press while the answer waits to be taken, on that row or on another, changes nothing: the answer went once.
        view.update(cx, |view, cx| {
            view.ask_act(Act::Row(1), window, cx);
            view.ask_act(Act::Row(2), window, cx);
        });
        assert_eq!(said_so().len(), 1, "told once: {:?}", said_so());
        assert_eq!(answers(), [1]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_key_of_a_row_answers_it_as_the_press_does_and_a_second_key_changes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, which_parser(chat::Shape::default()), true);
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).ask.focus.is_focused(window), "the card has the keyboard");
        window.press("c", cx);
        assert_eq!(answers(), [2], "the letter of the third row answers with it");
        window.press("c", cx);
        window.press("1", cx);
        assert_eq!(said_so().len(), 1, "told once: {:?}", said_so());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_digit_answers_too(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = asked(cx, which_parser(chat::Shape::default()), true);
    cx.update_window(handle, |_, window, cx| {
        window.press("2", cx);
        assert_eq!(answers(), [1], "the digit of the second row answers with it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_card_has_no_button_for_a_pick_that_answers_and_the_row_for_words_has_its_own(cx: &mut TestAppContext) {
    let shape = chat::Shape { free: Some("Other (type your own)".into()), ..chat::Shape::default() };
    let (_guard, handle, _terminal, view) = asked(cx, which_parser(shape), true);
    cx.update_window(handle, |_, window, cx| {
        let rest = drawn_at(window, cx, 900.0);
        assert!(rest.contains_key("chat-ask-21-skip"), "Skip stays: {:?}", names_with(&rest, "chat-ask-21"));
        assert!(!rest.contains_key("chat-ask-21-send"), "a pick is the answer, so there is no button to send it: {:?}", names_with(&rest, "chat-ask-21"));
        // A press on the row for words opens its field, and sends nothing: what is written there goes when it is done.
        view.update(cx, |view, cx| view.ask_act(Act::Row(3), window, cx));
        assert!(said_so().is_empty(), "the row for words answers nothing: {:?}", said_so());
        let open = drawn_again(window, cx);
        assert!(open.contains_key("chat-ask-21-send"), "the row for words has its `Continue` while it is open: {:?}", names_with(&open, "chat-ask-21"));
        window.input("my own", cx);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask_act(Act::Send, window, cx));
        assert!(matches!(said_so().as_slice(), [chat::Input::Reply { ask: 21, text }] if text == "my own"), "the words are the answer: {:?}", said_so());
    })
    .unwrap();
}

/// A press on the first row of this card sends nothing, and the card has its button for sending.
fn keeps_its_button(cx: &mut TestAppContext, ask: Event) {
    let (_guard, handle, _terminal, view) = asked(cx, ask, true);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask_act(Act::Row(0), window, cx));
        assert!(said_so().is_empty(), "a press on a row of this card only selects: {:?}", said_so());
        assert_eq!(view.read(cx).ask.draft.picks, [0], "the row is picked");
        let boxes = drawn_at(window, cx, 900.0);
        assert!(boxes.contains_key("chat-ask-21-send"), "and the card has its button: {:?}", names_with(&boxes, "chat-ask-21"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_question_of_a_set_keeps_its_next(cx: &mut TestAppContext) {
    keeps_its_button(cx, which_parser(chat::Shape { step: Some((0, 2)), kept: true, ..chat::Shape::default() }));
}

#[gpui_kit::test]
fn the_field_of_a_form_keeps_its_continue(cx: &mut TestAppContext) {
    keeps_its_button(cx, which_parser(chat::Shape { step: Some((0, 2)), ..chat::Shape::default() }));
}

#[gpui_kit::test]
fn several_choices_keep_their_continue(cx: &mut TestAppContext) {
    keeps_its_button(cx, which_parser(chat::Shape { multi: true, ..chat::Shape::default() }));
}

#[gpui_kit::test]
fn the_list_of_a_permission_that_has_no_buttons_keeps_its_continue(cx: &mut TestAppContext) {
    let list = Event::Ask {
        id: 21,
        what: AskKind::Permission,
        title: "Switch to the plan".into(),
        details: vec![],
        offers: vec!["Allow".into(), "Allow, and edit the command first".into(), "Reject".into()],
        shape: chat::Shape { ways: vec!["allow_once".into(), "other".into(), "reject_once".into()], ..chat::Shape::default() },
    };
    keeps_its_button(cx, list);
}

#[gpui_kit::test]
fn the_buttons_of_a_permission_answer_as_they_did(cx: &mut TestAppContext) {
    let mut said = vec![Event::User { text: "run the tests".into(), queued: false, files: Vec::new() }];
    said.extend(permission(21, "cargo test", "execute", vec![Detail::Output("$ cargo test --release".into())]));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask_sync(window, cx));
        forget_told();
        view.update(cx, |view, cx| view.ask_act(Act::Row(0), window, cx));
        assert!(said_so().is_empty(), "a permission has no rows to press: {:?}", said_so());
        view.update(cx, |view, cx| view.ask_act(Act::Allow, window, cx));
        assert_eq!(answers(), [0], "`Allow` sends at once, as it did");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_card_stays_lit_for_a_moment_after_the_agent_takes_the_answer_and_then_folds_into_its_line(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asked(cx, which_parser(chat::Shape::default()), true);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        view.update(cx, |view, cx| view.ask_act(Act::Row(1), window, cx));
    })
    .unwrap();
    taken(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(boxes.contains_key("chat-ask-21"), "the card is there once the agent has taken the answer: {:?}", names_with(&boxes, "chat-"));
        assert!(!boxes.contains_key("chat-ask-21-send"), "with no button of its own to send");
        let lit = view.read(cx).ask.lit.clone().expect("the card is kept lit");
        assert_eq!(lit.draft.picks, [1], "the row that was taken is the one that is picked");
        assert!(ask_card::settles(&lit.spec, &lit.draft), "so it is lit, and the other rows are quiet");
        // Nothing in it takes a press, and the answer went once.
        view.update(cx, |view, cx| view.ask_act(Act::Row(2), window, cx));
        assert_eq!(said_so().len(), 1, "told once: {:?}", said_so());
        // The keyboard is back in the field, where it goes when a card that had it is gone.
        assert!(view.read(cx).focus.is_focused(window), "the keyboard is in the field of the message");
    })
    .unwrap();
    // A little less than its time, it is still lit.
    cx.executor().advance_clock(Duration::from_millis(850));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(boxes.contains_key("chat-ask-21"), "still lit after 850 ms: {:?}", names_with(&boxes, "chat-"));
    })
    .unwrap();
    // Its time is up: the card folds into the line of the answer.
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("chat-ask-21"), "the card is gone after 950 ms: {:?}", names_with(&boxes, "chat-"));
        assert!(view.read(cx).ask.lit.is_none(), "nothing is kept");
        assert!(left_as_a_line(&terminal, cx), "the line of the answer is what is left");
        assert!(view.read(cx).focus.is_focused(window), "and the keyboard is in the field of the message");
    })
    .unwrap();
}

#[gpui_kit::test]
fn where_motion_is_not_wanted_the_card_folds_as_soon_as_the_agent_has_taken_the_answer(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asked(cx, which_parser(chat::Shape::default()), false);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        view.update(cx, |view, cx| view.ask_act(Act::Row(1), window, cx));
        assert_eq!(answers(), [1], "the press answers here too");
    })
    .unwrap();
    taken(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(view.read(cx).ask.lit.is_none(), "nothing is kept where there is no motion");
        assert!(!boxes.contains_key("chat-ask-21"), "the card is gone at once: {:?}", names_with(&boxes, "chat-"));
        assert!(left_as_a_line(&terminal, cx), "and the line of the answer is what is left");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_question_that_comes_while_the_card_is_lit_takes_its_place_at_once(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asked(cx, which_parser(chat::Shape::default()), true);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 900.0);
        view.update(cx, |view, cx| view.ask_act(Act::Row(1), window, cx));
    })
    .unwrap();
    taken(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| {
        assert!(drawn_again(window, cx).contains_key("chat-ask-21"), "the card is lit");
        let next = Event::Ask {
            id: 22,
            what: AskKind::Question,
            title: "And the lexer?".into(),
            details: vec![],
            offers: vec!["logos".into(), "by hand".into()],
            shape: chat::Shape::default(),
        };
        terminal.update(cx, |terminal, cx| terminal.hears(&[next], cx));
        view.update(cx, |view, cx| view.ask_sync(window, cx));
        let boxes = drawn_again(window, cx);
        assert!(boxes.contains_key("chat-ask-22"), "the new question is asked: {:?}", names_with(&boxes, "chat-"));
        assert!(!boxes.contains_key("chat-ask-21"), "and the card that was lit gives way to it: {:?}", names_with(&boxes, "chat-"));
        assert!(view.read(cx).ask.lit.is_none());
    })
    .unwrap();
}
