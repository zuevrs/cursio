//! Where the line of a plan that was decided, and the buttons under it, begin: on the text edge of the Thread, where the words of the person's message and of every other row begin. The line
//! stood 8 points in and its buttons, which have a padding of their own, 8 more than that, so under an answer the plan's record was a step to the right of the words around it.

use super::*;

#[gpui_kit::test]
fn the_words_of_a_decided_plans_line_and_of_the_first_button_under_it_begin_where_the_words_of_the_message_above_them_do(cx: &mut TestAppContext) {
    for answer in [(APPROVE, true), (KEEP, false)] {
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, asked(Some(answer), true));
        for width in [860.0, 420.0] {
            let boxes = drawn(cx, handle, width);
            let at = |name: &str| *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn at {width}: {:?}", names_with(&boxes, "chat-")));
            let (message, words, first) = (at("msg-box-0"), at("chat-answered-words-1"), at("chat-plan-copy-ask-1"));
            let edge = message.0 + crate::chat_ui::user_box::TEXT_IN;
            assert!((words.0 - edge).abs() < 0.5, "{answer:?} at {width}: the line's words begin at {} and the message's at {edge}", words.0);
            // (A named box of a button is the box inside its padding, where its words are: what the pointer lights stands outside it.)
            assert!((first.0 - edge).abs() < 0.5, "{answer:?} at {width}: the first button's words begin at {} and the message's at {edge}", first.0);
        }
    }
}

#[gpui_kit::test]
fn the_first_button_under_a_card_of_steps_begins_where_the_words_of_the_message_above_it_do_too(cx: &mut TestAppContext) {
    let steps = [("Read the parser", StepStatus::Done), ("Split it in two", StepStatus::Pending)];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, listed(&steps, true));
    for width in [860.0, 420.0] {
        let boxes = drawn(cx, handle, width);
        let at = |name: &str| *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn at {width}: {:?}", names_with(&boxes, "chat-")));
        let (message, first) = (at("msg-box-0"), at("chat-plan-copy-1"));
        let edge = message.0 + crate::chat_ui::user_box::TEXT_IN;
        assert!((first.0 - edge).abs() < 0.5, "at {width}: the first button's words begin at {} and the message's at {edge}", first.0);
    }
}
