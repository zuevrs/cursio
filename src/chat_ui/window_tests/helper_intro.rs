//! b2070 in a window: the Thread of a helper says whose helper it is. It opens with `Helper of Claude Code` over the brief
//! it was given, which is a card (`thread_card`) and not the person's own box, and each answer of it ends with `Delivered to Claude Code · 14:02`. A
//! Thread whose first words are a person's own has none of this. The helper is known by the mark that a prompt from another agent carries
//! (`control::tagged`); nothing is parsed from the words. No agent runs: the Thread is told by hand.

use super::live_waits::Boxes;
use super::*;
use crate::chat::{Event, How};

const BRIEF: &str = "Read the parser and list every function that touches the lexer, with the file and the line.";

fn user(text: String) -> Event {
    Event::User { text, queued: false, files: Vec::new() }
}

/// The Thread of a helper: the prompt that the Manager in pane 2 sent, a turn and its answer.
fn of_a_helper() -> Vec<Event> {
    vec![
        user(crate::control::tagged(BRIEF, Some(2), Some("Claude Code"))),
        Event::Started,
        Event::Said { text: "Found four functions.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]
}

/// The Thread of a person: his own words, a turn and its answer.
fn of_a_person() -> Vec<Event> {
    vec![user(BRIEF.into()), Event::Started, Event::Said { text: "Found four functions.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 3 }]
}

fn named_like<'a>(boxes: &'a Boxes, front: &str, back: &str) -> Option<&'a str> {
    boxes.keys().map(String::as_str).find(|name| name.starts_with(front) && name.ends_with(back))
}

/// The card of the brief, by its place (`chat-brief-0`), and not the words that its head says (`chat-brief-says-...`).
fn brief_card(boxes: &Boxes) -> Option<&str> {
    boxes.keys().map(String::as_str).find(|name| name.strip_prefix("chat-brief-").is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit())))
}

/// What the Thread draws of the helper's own words, for the message of a failure.
fn intro_names(boxes: &Boxes) -> Vec<&str> {
    boxes.keys().map(String::as_str).filter(|name| name.starts_with("chat-helper-of") || name.starts_with("chat-brief") || name.starts_with("chat-delivered") || name.starts_with("chat-sender") || name.starts_with("msg-box")).collect()
}

#[gpui_kit::test]
fn a_helper_thread_opens_with_whose_helper_it_is_over_the_brief_as_a_card(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, of_a_helper());
    let boxes = super::live_waits::drawn(cx, handle, &view, 860.0, 900.0);
    assert!(named_like(&boxes, "chat-helper-of-", "-claude-code").is_some(), "the chip says whose helper it is: {:?}", intro_names(&boxes));
    assert!(boxes.keys().any(|name| name.starts_with("chat-brief-says-brief-from-claude-code")), "the brief is a card that says who gave it: {:?}", intro_names(&boxes));
    assert!(brief_card(&boxes).is_some(), "the card itself is known by its place: {:?}", intro_names(&boxes));
    // The name in the line is the head that a prompt of that agent has always had, so a door that was built on it (the name opens the agent's pane) is the same door.
    assert!(boxes.contains_key("chat-sender-0-claude-code"), "the name of the agent is in the line: {:?}", intro_names(&boxes));
    let (line, name, card) = (boxes[named_like(&boxes, "chat-helper-of-", "-claude-code").unwrap()], boxes["chat-sender-0-claude-code"], boxes[brief_card(&boxes).unwrap()]);
    assert!(name.0 >= line.0 - 0.5 && name.0 + name.2 <= line.0 + line.2 + 0.5, "the name stands inside the line: {name:?} in {line:?}");
    assert!(line.1 + line.3 <= card.1 + 0.5, "the line is over the card: {line:?} {card:?}");
    assert!(!boxes.keys().any(|name| name.starts_with("msg-box-")), "the brief is no box of the person's own words: {:?}", intro_names(&boxes));
}

#[gpui_kit::test]
fn the_answer_of_a_helper_ends_with_who_it_was_delivered_to(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, of_a_helper());
    let boxes = super::live_waits::drawn(cx, handle, &view, 860.0, 900.0);
    assert!(named_like(&boxes, "chat-delivered-", "-claude-code").is_some(), "the line under the answer says where it went: {:?}", intro_names(&boxes));
}

#[gpui_kit::test]
fn a_thread_that_a_person_began_has_no_such_words(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, of_a_person());
    let boxes = super::live_waits::drawn(cx, handle, &view, 860.0, 900.0);
    assert!(!boxes.keys().any(|name| name.starts_with("chat-helper-of-") || name.starts_with("chat-brief-") || name.starts_with("chat-delivered-")), "nothing of a helper in a person's Thread: {:?}", intro_names(&boxes));
    assert!(boxes.keys().any(|name| name.starts_with("msg-box-")), "his words are in the box that they have always been in: {:?}", intro_names(&boxes));
}

#[gpui_kit::test]
fn the_second_prompt_of_the_manager_keeps_its_head_and_the_helper_is_said_once(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut told = of_a_helper();
    told.push(user(crate::control::tagged("And the printer, the same way.", Some(2), Some("Claude Code"))));
    told.push(Event::Started);
    told.push(Event::Said { text: "Found two more.".into(), fresh: true });
    told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 2 });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
    let boxes = super::live_waits::drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(boxes.keys().filter(|name| name.starts_with("chat-helper-of-")).count(), 1, "the Thread opens as a helper's once: {:?}", intro_names(&boxes));
    assert!(boxes.contains_key("chat-sender-3-claude-code") && boxes.contains_key("msg-box-3"), "a later word of the Manager is the head over a box as before: {:?}", intro_names(&boxes));
    assert_eq!(boxes.keys().filter(|name| name.starts_with("chat-delivered-")).count(), 2, "and each answer says where it went: {:?}", intro_names(&boxes));
}

/// b3793: the brief that is open is no taller than the words of a message of his that are open (`user_box::OPEN_MOST`), whatever its length: 200 lines of it make the card taller than its cut
/// by what the box holds more than the cut, and no more. The heights are the constants of `user_box`, not numbers of this test.
#[gpui_kit::test]
fn the_brief_of_a_helper_that_is_open_is_no_taller_than_the_room_of_an_open_message_whatever_its_length(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let brief = super::composer_and_bar::a_message_of_lines(200);
    let told = vec![
        user(crate::control::tagged(&brief, Some(2), Some("Claude Code"))),
        Event::Started,
        Event::Said { text: "Found four functions.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
    let shut = super::live_waits::drawn(cx, handle, &view, 860.0, 900.0);
    let cut = shut[brief_card(&shut).expect("the brief is a card")];
    cx.update(|cx| view.update(cx, |view, cx| view.toggle(&crate::chat_ui::user_box::key(0), 0, cx)));
    let open = super::live_waits::drawn(cx, handle, &view, 860.0, 900.0);
    let card = open[brief_card(&open).expect("the brief is a card")];
    let grew = card.3 - cut.3;
    let room = crate::chat_ui::user_box::OPEN_MOST - crate::chat_ui::user_box::CUT_HEIGHT;
    assert!(grew > 1.0, "open, the card shows more than it did cut: {card:?} was {cut:?}");
    assert!(grew <= room + 0.5, "the open card is {grew} taller than its cut, and the box of an open message holds {room} more than its cut: {card:?} was {cut:?}");
}
