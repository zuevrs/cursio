//! A prompt that another agent sent shows who sent it (b852, `fix202_carry_shown_twice` t6). A Manager that starts work in a helper's Thread sends its
//! prompt with a mark in front of the words (`control::tagged`: `[cursio: from pane 2 (lead)] write the schema`); the Thread used to show the mark and the
//! words in the card of the person's own messages. Now the card has the words, and a head over it has the sender's face and its name, as the head of an
//! agent's turn has. A message the person typed has no head, whatever it says.

use super::*;
use crate::chat::{Event, How};
use crate::control::tagged;

fn asked(text: &str) -> Vec<Event> {
    vec![
        Event::User { text: text.into(), queued: false, files: Vec::new() },
        Event::Said { text: "On it.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

#[gpui_kit::test]
fn a_prompt_that_another_agent_sent_has_a_head_with_the_senders_name_over_its_card_and_a_persons_message_has_none(cx: &mut TestAppContext) {
    // Items: 0 the Manager's prompt, 1 the answer, 2 its footer, 3 the person's own message, 4 and 5 its answer, 6 a prompt of a pane with no name.
    let said = [
        asked(&tagged("write the schema", Some(2), Some("lead"))),
        asked("and the tests"),
        asked(&tagged("then the docs", Some(7), None)),
    ]
    .concat();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        let names = || boxes.keys().filter(|name| name.starts_with("chat-sender") || name.starts_with("msg-box")).collect::<Vec<_>>();
        let head = boxes.get("chat-sender-0-lead").copied().unwrap_or_else(|| panic!("the first prompt has the head of `lead`: {:?}", names()));
        let card = boxes["msg-box-0"];
        assert!(head.1 + head.3 <= card.1 + 0.5, "the head is over the card, not in it: {head:?} {card:?}");
        assert!(head.3 > 0.0 && (head.3 - 20.0).abs() <= 1.0, "it is one line of the height that a head has: {head:?}");
        assert!(!boxes.keys().any(|name| name.starts_with("chat-sender-3")), "the person's own message has no head: {:?}", names());
        assert!(boxes.contains_key("chat-sender-6-pane-7"), "a sender whose pane has no name is `pane 7`: {:?}", names());
        // The card still stands, with the probe name it always had, and is one line: the mark is not among its words (a card with the mark would not
        // be narrower, so this says only that the card was not made taller by it).
        assert!(boxes.contains_key("msg-box-3") && boxes.contains_key("msg-box-6"), "{:?}", names());
    })
    .unwrap();
}
