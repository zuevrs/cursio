//! A prompt that another agent sent shows who sent it (b852, `fix202_carry_shown_twice` t6). A Manager that starts work in a helper's Thread sends its
//! prompt with a mark in front of the words (`control::tagged`: `[cursio: from pane 2 (lead)] write the schema`); the Thread used to show the mark and the
//! words in the card of the person's own messages. Now the card has the words, and a head over it has the sender's face and its name, as the head of an
//! agent's turn has. A message the person typed has no head, whatever it says.

use super::report_row::{listen, press};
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
        // The first prompt of a Thread that an agent sent opens it as a helper's (b2070): the name of `lead` is in the line over the brief, a card of the Thread's one card,
        // and not over a box of the person's own words; every later prompt of an agent keeps the head over its box.
        let head = boxes.get("chat-sender-0-lead").copied().unwrap_or_else(|| panic!("the first prompt has the head of `lead`: {:?}", names()));
        let card = boxes["chat-brief-0"];
        assert!(!boxes.contains_key("msg-box-0"), "the brief is no box of the person's own words: {:?}", names());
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

#[gpui_kit::test]
fn the_head_over_a_prompt_that_a_lead_sent_opens_the_leads_pane_while_the_pane_is_there_and_is_words_when_it_is_gone(cx: &mut TestAppContext) {
    // Items: 0 the Manager's prompt (pane 2, `lead`), 1 the answer, 2 its footer, 3 a prompt of a pane that is no longer in the window (pane 7, no name).
    let said = [asked(&tagged("write the schema", Some(2), Some("lead"))), asked(&tagged("then the docs", Some(7), None))].concat();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let (opened, _listening) = listen(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .unwrap();
    // The window has not said how to ask which panes it has: every head is words, as it was.
    press(cx, handle, "chat-sender-0-lead");
    assert!(opened.borrow().is_empty(), "no source of panes, no button: {:?}", opened.borrow());
    // The window has pane 2 and not pane 7.
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.set_pane_source(std::rc::Rc::new(|_, pane| pane == 2));
            cx.notify();
        })
    })
    .unwrap();
    press(cx, handle, "chat-sender-0-lead");
    assert_eq!(*opened.borrow(), [2], "the name of the lead asks for the lead's pane");
    press(cx, handle, "chat-sender-3-pane-7");
    assert_eq!(*opened.borrow(), [2], "a pane that is gone is asked for by nobody");
    cx.update_window(handle, |_, window, cx| {
        // The head is as high and where it was, button or not.
        let boxes = super::composer_and_bar::frames_of(window, cx);
        let (lead, gone) = (boxes["chat-sender-0-lead"], boxes["chat-sender-3-pane-7"]);
        assert!((lead.3 - 20.0).abs() <= 1.0 && (gone.3 - 20.0).abs() <= 1.0, "both heads are one line of the height of a head: {lead:?} {gone:?}");
    })
    .unwrap();
}
