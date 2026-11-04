//! What the engine tells the Thread of a turn that the agent ended with nothing said (`fix193` t5, b820): the person's message and the end of
//! the turn, and no row between them. The window draws its quiet line `{agent} ended the turn without saying anything` for exactly that
//! shape, so the day the engine starts to put a note, a blank row or a step into such a turn, the window would stop saying it, and this
//! file is where that is seen. What the window counts as nothing, and where the line stands, is pinned in `chat_ui::tests::empty_turn`.

use super::*;

/// The id of the prompt that was sent last: what its end is told by.
fn last_prompt(talk: &Talk) -> u64 {
    talk.sent.iter().rev().find(|value| value["method"] == "session/prompt").and_then(|value| value["id"].as_u64()).expect("a prompt was sent")
}

/// One turn: the person says something, the agent sends `updates` and ends the turn the plain way. What the Thread holds then, from the
/// person's message on, one word for each item.
fn turn_of(updates: Vec<Value>) -> Vec<&'static str> {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.says(chat::Input::Say { text: "what is in this picture?".into(), files: Vec::new() });
    for update in updates {
        talk.update(update);
    }
    let id = last_prompt(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
    let mut log = chat::ChatLog::default();
    for event in talk.chat.iter().cloned() {
        log.apply(event);
    }
    log.items
        .iter()
        .skip_while(|item| !matches!(item, chat::Item::User { .. }))
        .map(|item| match item {
            chat::Item::User { .. } => "message",
            chat::Item::Said(_) => "words",
            chat::Item::Thought(_) => "thought",
            chat::Item::Tool(_) => "call",
            chat::Item::Plan(_) => "plan",
            chat::Item::Footer { how: chat::How::Fine, .. } => "end",
            _ => "something else",
        })
        .collect()
}

#[test]
fn a_turn_that_ends_with_no_update_at_all_is_a_message_and_its_end_and_nothing_between() {
    assert_eq!(turn_of(Vec::new()), ["message", "end"]);
}

#[test]
fn a_thought_a_call_and_words_are_each_a_row_of_the_turn_so_the_turn_is_not_one_that_said_nothing() {
    let thought = json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "Looking at the picture"}});
    assert_eq!(turn_of(vec![thought]), ["message", "thought", "end"]);
    assert_eq!(turn_of(vec![call("c1", "Read src/lib.rs", "read", "completed")]), ["message", "call", "end"]);
    assert_eq!(turn_of(vec![said("It is a cat.")]), ["message", "words", "end"]);
}
