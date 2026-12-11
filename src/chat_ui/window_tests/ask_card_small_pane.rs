//! A card of two questions that was open while its pane was too small to show it (b6022): the person had begun an answer of their own in it, the pane shrank, and what they typed went on
//! while the card was not drawn; then the pane is big again. The card must be whole again and answer: the arrow goes on and says the step, the second question is answered with its
//! own place, and Stop stops. (A pane that gives the card up is `give_up`'s own; these look at what the card is when it comes back, and where the keyboard is while it is not drawn.)

use super::ask_attach::asked;
use super::*;
use crate::chat_ui::ask_card::Act;

const WORDS: &str = "my own answer";

/// A window that is drawn for ever is ended here after two minutes of drawing and says so, and does not hold the lock of the windows against every other test for the ten
/// that the general bound gives it.
fn bounded() -> crate::testkit::wall::Moved {
    crate::testkit::wall::move_bound(std::time::Duration::from_secs(120), std::time::Duration::ZERO)
}

/// Question `at` of a set of two that the program keeps, with a row for words of the person's own (the third row of the card).
fn set_at(at: usize) -> Event {
    Event::Ask {
        id: 31,
        what: AskKind::Question,
        title: if at == 0 { "Which license?" } else { "Which branch?" }.into(),
        details: vec![],
        offers: vec!["MIT".into(), "Apache".into()],
        shape: chat::Shape { free: Some("Other (type your own)".into()), kept: true, step: Some((at, 2)), ..chat::Shape::default() },
    }
}

/// The window at this size, drawn until it settles, and the boxes of what is named in it.
fn drawn_in(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(height)));
    window.bounds_changed(cx);
    for _ in 0..3 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// Whether what the window said last is a step of the set from question `from` to question `to`.
fn is_a_step(told: &[chat::Input], from: usize, to: usize) -> bool {
    matches!(told.last(), Some(chat::Input::Placed { at, input }) if *at == from && matches!(&**input, chat::Input::Step { ask: 31, to: went, .. } if *went == to))
}

/// A card of two questions with the keyboard in its row for words, a pane of `width` by `height` points that has no room for it (too narrow, too short, or both), the words
/// that the person goes on typing there, and the pane big again. What is wrong with the card after that, one line for each thing: nothing, when it answers.
fn walk(cx: &mut TestAppContext, width: f32, height: f32) -> Vec<String> {
    let _bound = bounded();
    let mut found: Vec<String> = Vec::new();
    let (_guard, handle, terminal, view) = asked(cx, set_at(0));
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 900.0, 820.0);
        view.update(cx, |view, cx| view.ask_act(Act::Row(2), window, cx));
        drawn_in(window, cx, 900.0, 820.0);
        drawn_in(window, cx, width, height);
    })
    .unwrap();
    // The window has drawn the small pane; what it asked to be done after the frame is done.
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, width, height);
        view.update(cx, |view, cx| view.type_text(WORDS, window, cx));
        drawn_in(window, cx, width, height);
    })
    .unwrap();

    // The pane is big again: the card has its pager, and what was typed is in the card's row or in the message, and nowhere else.
    let big = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0, 820.0)).unwrap();
    if !big.contains_key("chat-ask-31-next") {
        found.push(format!("the arrow is not drawn again: {:?}", names_with(&big, "chat-ask")));
    }
    let (in_the_card, in_the_message) = cx.update(|cx| (view.read(cx).ask.field.read(cx).text().to_string(), view.read(cx).draft(cx)));
    if format!("{in_the_card}{in_the_message}") != WORDS {
        found.push(format!("the words that were typed are lost: in the card {in_the_card:?}, in the message {in_the_message:?}"));
    }

    // A row is picked and the arrow goes on, said by its name as the harness clicks it.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask_act(Act::Row(0), window, cx));
        drawn_in(window, cx, 900.0, 820.0);
        forget_told();
        click_on(window, cx, "chat-ask-31-next");
    })
    .unwrap();
    let told = said_so();
    if !is_a_step(&told, 0, 1) {
        found.push(format!("the arrow does not say the step to the second question: {told:?}"));
    }

    // The program tells the second question; the card is the second question's, and an answer to it goes with its place.
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[set_at(1)], cx));
        view.update(cx, |view, cx| view.ask_sync(window, cx));
        let drawn = drawn_in(window, cx, 900.0, 820.0);
        if !drawn.contains_key("chat-ask-31-prev") {
            found.push(format!("the second question has no way back: {:?}", names_with(&drawn, "chat-ask")));
        }
        view.update(cx, |view, cx| view.ask_act(Act::Row(1), window, cx));
        drawn_in(window, cx, 900.0, 820.0);
        view.update(cx, |view, cx| view.ask_act(Act::Send, window, cx));
    })
    .unwrap();
    let told = said_so();
    if !matches!(told.last(), Some(chat::Input::Placed { at: 1, input }) if matches!(&**input, chat::Input::Answer { ask: 31, choice: Some(1) } | chat::Input::Pick { ask: 31, .. })) {
        found.push(format!("the second question is not answered with its own place: {told:?}"));
    }

    // Stop stops, whatever the card was through.
    forget_told();
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.stop_for_test(cx))).unwrap();
    let told = said_so();
    if !told.contains(&chat::Input::Cancel) {
        found.push(format!("Stop is not heard: {told:?}"));
    }
    found
}

#[gpui_kit::test]
fn a_card_of_two_questions_answers_when_the_pane_that_was_too_narrow_for_it_is_wide_again(cx: &mut TestAppContext) {
    let found = walk(cx, 150.0, 820.0);
    assert!(found.is_empty(), "{found:#?}");
}

#[gpui_kit::test]
fn a_card_of_two_questions_answers_when_the_pane_that_was_too_short_for_it_is_tall_again(cx: &mut TestAppContext) {
    let found = walk(cx, 900.0, 60.0);
    assert!(found.is_empty(), "{found:#?}");
}

#[gpui_kit::test]
fn a_card_of_two_questions_answers_when_the_pane_that_was_too_narrow_and_too_short_for_it_is_big_again(cx: &mut TestAppContext) {
    let found = walk(cx, 150.0, 60.0);
    assert!(found.is_empty(), "{found:#?}");
}

/// Where the keyboard is in the window: in the field of the Thread's message, and in the card of the question or its row for words or another field of the Thread.
fn keyboard_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> (bool, bool) {
    cx.update_window(handle, |_, window, cx| {
        let view = view.read(cx);
        (view.focus.is_focused(window), view.ask.field.read(cx).focus.is_focused(window) || view.keyboard_in_a_field(window, cx))
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_keyboard_that_was_in_the_row_for_words_of_a_card_comes_to_what_the_pane_draws_when_it_has_no_room_for_the_card(cx: &mut TestAppContext) {
    let _bound = bounded();
    let (_guard, handle, _terminal, view) = asked(cx, set_at(0));
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 900.0, 820.0);
        view.update(cx, |view, cx| view.ask_act(Act::Row(2), window, cx));
        drawn_in(window, cx, 900.0, 820.0);
    })
    .unwrap();
    assert_eq!(keyboard_of(cx, handle, &view), (false, true), "the keyboard is in the card that is drawn, and not in the field of the message");
    // The pane has no room for the card, and is drawn so; then the window has moved the keyboard, after the frame.
    cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 150.0, 820.0)).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 150.0, 820.0)).unwrap();
    assert_eq!(keyboard_of(cx, handle, &view), (true, false), "the keyboard is in what the pane draws, and not in the card that it does not");
    // And the pane that has room again draws the card whole, with the words that it kept.
    let big = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0, 820.0)).unwrap();
    assert!(big.contains_key("chat-ask-31-next"), "the card is drawn again: {:?}", names_with(&big, "chat-ask"));
}

/// A pane that shrinks below the room that it needs while the agent works (a split, a shorter window, the interface made larger): the frame that is laid out for the new size moves the
/// foot of the list, and the frames after it draw the card that says there is no room and must leave nothing for the canvas of the pane to ask a frame for. A window that asks for a frame
/// at each frame never comes back from a step of a script's clock, and keeps a processor busy for as long as the pane stays small.
#[gpui_kit::test]
fn a_pane_that_shrinks_below_its_room_while_the_agent_works_asks_for_no_frame_after_the_one_that_says_so(cx: &mut TestAppContext) {
    let _bound = bounded();
    for asking in [false, true] {
        let (_guard, handle, _terminal, view) = if asking {
            asked(cx, set_at(0))
        } else {
            let said = vec![
                Event::User { text: "go".into(), queued: false, files: Vec::new() },
                Event::Working { doing: Some("thinking".into()), secs: 0 },
                Event::Said { text: "The first part of what I found.".into(), fresh: true },
            ];
            chat_window(cx, true, said)
        };
        let when = format!("(a question is open: {asking})");
        cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0, 820.0)).unwrap();
        cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 150.0, 820.0)).unwrap();
        // What the frames asked for is done: a window that asks for one more at each of them does not come back from this.
        cx.run_until_parked();
        let (class, left) = cx.update(|cx| (view.read(cx).narrow_class(), view.read(cx).rest.marks.foot_shift()));
        assert_eq!(class, crate::chat_ui::narrow::Class::Tiny, "the pane drew the card that says it has no room {when}");
        assert_eq!(left, 0.0, "nothing is left for the canvas of the pane to ask a frame for {when}");
        // The pane that has room again has its field, and the list with it, as before.
        let big = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0, 820.0)).unwrap();
        assert!(big.contains_key("chat-field"), "the field is drawn again {when}: {:?}", names_with(&big, "chat"));
        let class = cx.update(|cx| view.read(cx).narrow_class());
        assert_eq!(class, crate::chat_ui::narrow::Class::Wide, "the pane is wide again {when}");
    }
}
