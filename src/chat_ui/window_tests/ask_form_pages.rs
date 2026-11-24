//! The fields of a form that the program pages through (`Shape::paged`, his A948f) have the pager of a kept set: `‹ 1 of 2 ›` at the foot, with
//! the arrows `chat-ask-N-prev` and `chat-ask-N-next` and the keys left and right. The first press on the arrow on needs an answer to the field,
//! as it does for a kept set, and what the card says when a field is left, and what it says at the last, go to the program, which holds the
//! answers and sends them to the agent once (`acp::tests::form_pages` is the other half of this pin).

use super::*;
use crate::chat_ui::ask_card::Act;

/// Field `at` of a form of two that the program pages through, as it tells it, with what it holds of that field. One id stands for the form.
fn field(at: usize, picked: &[usize], typed: Option<&str>) -> Event {
    Event::Ask {
        id: 31,
        what: AskKind::Question,
        title: if at == 0 { "Which license?" } else { "Which branch?" }.into(),
        details: vec![],
        offers: vec!["MIT".into(), "Apache".into()],
        shape: chat::Shape {
            free: Some("Other (type your own)".into()),
            step: Some((at, 2)),
            paged: true,
            picked: picked.to_vec(),
            typed: typed.map(str::to_string),
            ..chat::Shape::default()
        },
    }
}

/// A window over field `at` of the form, with the card up and drawn at the width of a dock.
fn asked(cx: &mut TestAppContext, at: usize) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let said = vec![
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
        field(at, &[], None),
    ];
    let (guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            window.focus(&view.focus, cx);
            view.ask_sync(window, cx);
        });
        drawn_at(window, cx, 900.0);
    })
    .unwrap();
    forget_told();
    (guard, handle, terminal, view)
}

/// The program tells field `at` of the form (what it does after a step, or after the answer of the field before), and the window takes it up.
fn goes_to(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, at: usize, picked: &[usize], typed: Option<&str>) {
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[field(at, picked, typed)], cx));
        view.update(cx, |view, cx| view.ask_sync(window, cx));
        drawn_again(window, cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_fields_of_a_form_that_is_paged_have_the_arrows_of_a_set_with_their_place_between_them(cx: &mut TestAppContext) {
    for at in [0, 1] {
        let (_guard, handle, _terminal, _view) = asked(cx, at);
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn_again(window, cx);
            let named = |name: &str| *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn at field {at}: {:?}", names_with(&boxes, "chat-ask-31")));
            let (prev, steps, next, send) = (named("chat-ask-31-prev"), named("chat-ask-31-steps"), named("chat-ask-31-next"), named("chat-ask-31-send"));
            assert!(prev.0 + prev.2 <= steps.0 + 0.5 && steps.0 + steps.2 <= next.0 + 0.5, "back, the place, on: {prev:?} {steps:?} {next:?}");
            assert!(next.0 + next.2 <= send.0, "and the button after them: {next:?} {send:?}");
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn the_first_press_of_the_arrow_on_needs_an_answer_and_each_field_is_left_with_what_it_has(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asked(cx, 0);
    cx.update_window(handle, |_, window, cx| {
        // Nothing is picked: the arrow on does nothing, and the first field has nothing before it.
        click_on(window, cx, "chat-ask-31-next");
        click_on(window, cx, "chat-ask-31-prev");
        assert!(said_so().is_empty(), "no step was asked for: {:?}", said_so());
        // A row is picked: a press on it only selects (a field of a form is not answered by its pick), and the arrow on says what is picked.
        view.update(cx, |view, cx| view.ask_act(Act::Row(1), window, cx));
        assert!(said_so().is_empty(), "a pick of a field of a set answers nothing: {:?}", said_so());
        drawn_again(window, cx);
        click_on(window, cx, "chat-ask-31-next");
        // Mended to the new fact (b4021): a step says which field it leaves, as an answer does.
        assert_eq!(said_so(), [chat::Input::Placed { at: 0, input: Box::new(chat::Input::Step { ask: 31, to: 1, chosen: vec![1], text: None }) }]);
        assert!(view.read(cx).ask.draft.sent, "the card waits for the field that comes");
    })
    .unwrap();
    // The program tells the second field under the same id: a card of its own, with nothing picked, that can go back and not on.
    goes_to(cx, handle, &terminal, &view, 1, &[], None);
    cx.update_window(handle, |_, window, cx| {
        let draft = view.read(cx).ask.draft.clone();
        assert_eq!((draft.picks.is_empty(), draft.other, draft.sent, draft.moved), (true, false, false, 1), "{draft:?}");
        click_on(window, cx, "chat-ask-31-next");
        assert_eq!(said_so().len(), 1, "it is the last field, and nothing is picked");
        click_on(window, cx, "chat-ask-31-prev");
        assert_eq!(
            said_so()[1],
            chat::Input::Placed { at: 1, input: Box::new(chat::Input::Step { ask: 31, to: 0, chosen: vec![], text: None }) },
            "going back says that nothing is given here"
        );
    })
    .unwrap();
    // The first field again, as the program held it: the pick is picked, and the arrow on is there for it.
    goes_to(cx, handle, &terminal, &view, 0, &[1], None);
    cx.update_window(handle, |_, window, cx| {
        let draft = view.read(cx).ask.draft.clone();
        assert_eq!((draft.picks.clone(), draft.sent, draft.moved), (vec![1], false, 2), "{draft:?}");
        window.press("right", cx);
        assert_eq!(
            said_so()[2],
            chat::Input::Placed { at: 0, input: Box::new(chat::Input::Step { ask: 31, to: 1, chosen: vec![1], text: None }) },
            "the key on does what the arrow does"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_last_field_sends_what_it_has_and_the_form_is_answered_there_and_not_before(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = asked(cx, 1);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask_act(Act::Row(0), window, cx));
        assert!(said_so().is_empty(), "the pick of the last field answers nothing by itself: {:?}", said_so());
        view.update(cx, |view, cx| view.ask_act(Act::Send, window, cx));
        // Mended to the new fact (b3928): the answer of a field of a paged form says which field it is for, the second.
        assert_eq!(said_so(), [chat::Input::Placed { at: 1, input: Box::new(chat::Input::Answer { ask: 31, choice: Some(0) }) }], "the last field is the answer of the form: told once, with its row");
        click_on(window, cx, "chat-ask-31-prev");
        assert_eq!(said_so().len(), 1, "a card whose answer went takes no step");
    })
    .unwrap();
}

#[gpui_kit::test]
fn words_of_the_persons_own_in_a_field_of_a_form_go_with_the_step_and_stand_in_the_place_of_the_row(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = asked(cx, 0);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.ask_act(Act::Row(1), window, cx);
            view.ask_act(Act::Row(2), window, cx);
        });
        drawn_again(window, cx);
        window.input("my own", cx);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        let draft = view.read(cx).ask.draft.clone();
        assert_eq!((draft.picks.is_empty(), draft.other), (true, true), "the words took the place of the pick: {draft:?}");
        click_on(window, cx, "chat-ask-31-next");
        assert_eq!(said_so(), [chat::Input::Placed { at: 0, input: Box::new(chat::Input::Step { ask: 31, to: 1, chosen: vec![], text: Some("my own".into()) }) }]);
    })
    .unwrap();
    // The program tells the first field again, with the words that it held: they are in the field, and the card has them as its answer.
    goes_to(cx, handle, &terminal, &view, 1, &[], None);
    goes_to(cx, handle, &terminal, &view, 0, &[], Some("my own"));
    cx.update_window(handle, |_, _, cx| {
        let draft = view.read(cx).ask.draft.clone();
        assert_eq!((draft.picks.is_empty(), draft.other), (true, true), "{draft:?}");
        assert_eq!(view.read(cx).ask.field.read(cx).text(), "my own");
    })
    .unwrap();
}
