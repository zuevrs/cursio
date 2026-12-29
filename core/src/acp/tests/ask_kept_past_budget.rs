//! A question that the agent still waits for is told to a window that comes late, however much was said after it. The program keeps what it said to tell it again to a window that
//! comes later (`Telling`), and keeps no more than a budget of events and bytes: the oldest go first. A question that stands is not old: it is what the agent waits for, and a window
//! that was opened after the budget was passed must still be asked it, or a person has a Thread that waits for him and a screen that does not say so. The telling begins with `Reset`,
//! so the window that was there is rebuilt from it as much as the one that asked: it must not lose the question either.

use super::*;
use crate::acp::engine::MOST_KEPT_EVENTS;

/// A Thread that has a permission standing, with the number the windows know it by, and a window that has heard it all.
fn waiting_for_permission() -> (Talk, chat::ChatLog, u64) {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.update(call("t1", "Write a file", "edit", "pending"));
    talk.hears(permission_request(40, "t1", &ALLOW_OR_NOT));
    let told = talk.heard();
    let mut window = chat::ChatLog::default();
    for event in &told {
        window.apply(event.clone());
    }
    let (ask, ..) = ask_of(&told);
    (talk, window, ask)
}

/// The agent goes on talking while the question stands (a helper of it, or a thought that comes behind the call): more words than the program keeps. Words and thoughts take turns, so
/// that none of them is joined to the one before it, and the program says how many it keeps.
fn more_than_the_program_keeps(talk: &mut Talk) {
    for n in 0..MOST_KEPT_EVENTS / 2 + 100 {
        talk.update(json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": format!("t{n}")}}));
        talk.update(said(&format!("w{n}")));
        talk.heard();
    }
    assert_eq!(talk.engine.chat.kept.len(), MOST_KEPT_EVENTS, "the flood fills all that the program keeps");
}

#[test]
fn a_question_that_stands_is_told_to_a_window_that_comes_after_more_events_than_the_program_keeps() {
    let (mut talk, mut window, ask) = waiting_for_permission();
    assert_eq!(window.asked().map(|asked| asked.id), Some(ask), "the window that was there has the question");
    more_than_the_program_keeps(&mut talk);
    talk.says(chat::Input::Resend);
    let again = talk.heard();
    let mut late = chat::ChatLog::default();
    for event in &again {
        late.apply(event.clone());
        window.apply(event.clone());
    }
    assert!(!talk.asks_is_empty(), "the agent still waits for the answer");
    assert_eq!(late.asked().map(|asked| asked.id), Some(ask), "the window that comes late is asked the question that stands");
    assert_eq!(window.asked().map(|asked| asked.id), Some(ask), "and the window that was there still is, after the telling again");
    // The answer of the late window is the answer: the agent is answered once.
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(talk.sent.last().unwrap()["id"], 40);
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"], json!({"outcome": "selected", "optionId": "once"}));
}

#[test]
fn a_question_that_was_answered_is_old_like_the_rest_and_goes_with_them() {
    let (mut talk, _window, ask) = waiting_for_permission();
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    talk.heard();
    more_than_the_program_keeps(&mut talk);
    talk.says(chat::Input::Resend);
    let again = talk.heard();
    assert!(!again.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "an answered question is kept no longer than the words that were said after it");
}
