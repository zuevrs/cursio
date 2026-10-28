//! A call of a tool that the agent has not got (build88 h7): the row ends with the agent's own `unknown tool` (it is folded in the Thread and says nothing more)
//! and the Thread says ONE quiet note under it, which tool it was and that the agent does not have it now, once for each tool. What is replayed from the
//! session's past is left as it was: it ended so then.

use super::*;

fn ended(told: &[chat::Event], id: &str) -> (bool, Vec<Detail>) {
    told.iter()
        .find_map(|event| match event {
            chat::Event::ToolEnded { id: ended, ok, details, .. } if ended == id => Some((*ok, details.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the call {id} did not end: {told:?}"))
}

/// The quiet notes of what was heard, in order.
fn notes(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad: false } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn call(talk: &mut Talk, id: &str, name: &str, status: &str, said: &str) {
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": name, "kind": "other", "status": "in_progress", "rawInput": {}}));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": status,
        "content": [{"type": "content", "content": {"type": "text", "text": said}}]}));
}

fn thread() -> Talk {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

#[test]
fn a_tool_that_the_agent_has_not_got_is_said_in_one_quiet_note_under_its_row_and_the_row_is_left_as_the_agent_made_it() {
    let mut talk = thread();
    // As dsh answers, whether it counts the call as done or as failed.
    for (id, status, ok) in [("c1", "completed", true), ("c2", "failed", false)] {
        let mut talk = thread();
        call(&mut talk, id, "ask_user_question", status, "unknown tool");
        let told = talk.heard();
        assert_eq!(ended(&told, id), (ok, vec![Detail::Output("unknown tool".into())]), "{id}: the row's state and words are the agent's");
        assert_eq!(notes(&told), ["`ask_user_question` is not a tool of this agent now"], "{id}");
        let (row, note) = (
            told.iter().position(|event| matches!(event, chat::Event::ToolEnded { .. })),
            told.iter().position(|event| matches!(event, chat::Event::Note { .. })),
        );
        assert!(row < note, "{id}: the note is under the row it speaks of: {told:?}");
    }
    // A Terminal's screen has what the tool printed and no note: it is not a Thread.
    call(&mut talk, "c3", "ask_user_question", "completed", "unknown tool");
    assert!(!talk.plain().contains("is not a tool of this agent now"), "{}", talk.plain());
}

#[test]
fn each_tool_is_told_once_and_another_tool_is_told_too() {
    let mut talk = thread();
    call(&mut talk, "c1", "ask_user_question", "failed", "unknown tool");
    assert_eq!(notes(&talk.heard()).len(), 1);
    // The model tries it again, and a third and a fourth time: the row of each ends as it did and nothing more is said.
    for id in ["c2", "c3", "c4"] {
        call(&mut talk, id, "ask_user_question", "failed", "unknown tool");
        let told = talk.heard();
        assert_eq!(ended(&told, id).1, vec![Detail::Output("unknown tool".into())]);
        assert_eq!(notes(&told), Vec::<String>::new(), "{id}: told once");
    }
    call(&mut talk, "c5", "pane_nope", "failed", "unknown tool");
    assert_eq!(notes(&talk.heard()), ["`pane_nope` is not a tool of this agent now"]);
}

#[test]
fn what_a_tool_prints_that_is_anything_else_is_left_as_it_is_and_has_no_note() {
    let mut talk = thread();
    call(&mut talk, "c3", "pane_list", "completed", "[]");
    let told = talk.heard();
    assert_eq!(ended(&told, "c3").1, vec![Detail::Output("[]".into())]);
    call(&mut talk, "c4", "pane_send", "failed", "pane 9 does not exist");
    let told = talk.heard();
    assert_eq!(ended(&told, "c4").1, vec![Detail::Output("pane 9 does not exist".into())]);
    assert_eq!(notes(&told), Vec::<String>::new());
}

/// What an agent says to a session that was asked for, as an update of it.
fn in_session(talk: &mut Talk, update: Value) {
    talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": update}}));
}

fn an_old_call(talk: &mut Talk, id: &str) {
    in_session(talk, json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": "ask_user_question", "kind": "other", "status": "in_progress", "rawInput": {}}));
    in_session(talk, json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed",
        "content": [{"type": "content", "content": {"type": "text", "text": "unknown tool"}}]}));
}

#[test]
fn a_row_that_is_replayed_says_no_note_and_a_call_made_after_the_replay_does() {
    let mut talk = Talk::new(Options { resume: Some("s1".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    // The agent tells what was done in the session before: a call that ended `unknown tool` then. It was true then, and may not be now.
    an_old_call(&mut talk, "old-1");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    let told = talk.heard();
    assert_eq!(ended(&told, "old-1").1, vec![Detail::Output("unknown tool".into())], "{told:?}");
    assert_eq!(notes(&told), Vec::<String>::new(), "a replayed row is history: {told:?}");
    // What is said next goes to that session, and a call of the same tool that ends the same way is a thing that happens now.
    talk.says(chat::Input::Say { text: "go on".into(), files: vec![] });
    talk.heard();
    an_old_call(&mut talk, "new-1");
    let told = talk.heard();
    assert_eq!(notes(&told), ["`ask_user_question` is not a tool of this agent now"], "{told:?}");
}
