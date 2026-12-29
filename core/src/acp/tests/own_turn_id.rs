//! Codex takes a message into the turn that runs (`turn/steer`) and names that turn: the id that the agent last gave for the turn of THIS session. The update of another session (one that is
//! none of this Thread's, or the session of a sub-agent of it) carries the id of a turn of its own, and was read for it before it was asked whose the update was, so a message sent now after
//! one of those named a turn that this Thread is not in, and Codex turned it away. A stand-in agent, never a real one.

use super::*;

/// A Thread of Codex at work on its first message.
fn codex() -> Talk {
    let mut talk = Talk::new(Options { command: vec!["npx".into(), "-y".into(), "@agentclientprotocol/codex-acp".into()], prompt: Some("first".into()), ..chatty() });
    talk.up();
    talk
}

/// Where an agent may put the id of the turn that an update belongs to: in the params of the notice, in the update, and in the update's `_meta`.
const PLACES: [&str; 3] = ["in the params", "in the update", "in the meta of the update"];

/// The notice of an update of `session` that says it is of the turn `turn`, in the place that `place` names of the three.
fn notice(session: &str, turn: &str, place: usize, mut update: Value) -> Value {
    let mut params = json!({"sessionId": session});
    match place {
        0 => params["turnId"] = json!(turn),
        1 => update["turnId"] = json!(turn),
        _ => update["_meta"] = json!({"turnId": turn}),
    }
    params["update"] = update;
    json!({"jsonrpc": "2.0", "method": "session/update", "params": params})
}

/// The turn that Codex is asked to take a message into when the person sends one now, as the request names it.
fn steered_turn(talk: &mut Talk) -> Value {
    talk.says(chat::Input::Say { text: "also".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 0, text: "also".into() });
    let steers: Vec<&Value> = talk.sent.iter().filter(|line| line["method"] == "turn/steer").collect();
    assert_eq!(steers.len(), 1, "{:?}", talk.sent_methods());
    steers[0]["params"]["expectedTurnId"].clone()
}

#[test]
fn the_turn_that_a_steer_names_is_the_one_that_this_session_last_gave_wherever_it_puts_it() {
    for (place, words) in PLACES.iter().enumerate() {
        let mut talk = codex();
        talk.hears(notice("s1", "turn-a", place, said("one")));
        assert_eq!(steered_turn(&mut talk), "turn-a", "{words}");
    }
}

#[test]
fn an_update_of_a_session_that_is_not_this_one_leaves_the_turn_that_a_steer_names_as_it_was() {
    for (place, words) in PLACES.iter().enumerate() {
        let mut talk = codex();
        talk.hears(notice("s1", "turn-a", 0, said("one")));
        talk.hears(notice("sess-b", "turn-b", place, said("elsewhere")));
        assert_eq!(steered_turn(&mut talk), "turn-a", "{words}");
    }
}

#[test]
fn an_update_of_a_sub_agent_of_this_session_leaves_the_turn_that_a_steer_names_as_it_was() {
    for (place, words) in PLACES.iter().enumerate() {
        let mut talk = codex();
        talk.hears(notice("s1", "turn-a", 0, said("one")));
        talk.hears(notice("s1:subagent:1", "turn-b", place, call("c1", "Read a.rs", "read", "in_progress")));
        assert_eq!(steered_turn(&mut talk), "turn-a", "{words}");
    }
}

#[test]
fn a_turn_that_this_session_gives_after_those_of_others_is_the_one_that_a_steer_names() {
    let mut talk = codex();
    talk.hears(notice("s1", "turn-a", 0, said("one")));
    talk.hears(notice("sess-b", "turn-b", 0, said("elsewhere")));
    talk.hears(notice("s1:subagent:1", "turn-d", 1, call("c1", "Read a.rs", "read", "in_progress")));
    talk.hears(notice("s1", "turn-c", 2, said("two")));
    assert_eq!(steered_turn(&mut talk), "turn-c");
}

#[test]
fn rejoined_reply_cannot_take_over_the_next_send() {
    let mut talk = Talk::new(Options { resume: Some("s1".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession":true}));
    let load = last_id(&talk);
    assert_eq!(talk.sent.last().unwrap()["method"], "session/load");
    in_session(&mut talk, "s1", user_said("prior", "apply patch"));
    talk.hears(notice("s1", "lost", 2, said("part")));
    let loaded = json!({"jsonrpc":"2.0","id":load,"result":{"sessionId":"s1"}});
    talk.hears(loaded.clone());
    talk.hears(loaded);
    assert!(prompts_sent(&talk).is_empty());
    talk.heard();

    for request in ["check state", "check again"] {
        talk.says(chat::Input::Say { text: request.into(), files: vec![] });
        talk.settle();
        let id = last_prompt(&talk);
        talk.hears(notice("s1", "lost", 0, said("orphan")));
        talk.hears(notice("s1", request, 1, said("echo")));
        talk.hears(notice("s1", "lost", 2, said("orphan")));
        talk.hears(notice("s1", request, 1, said("echo")));
        let events = talk.heard();
        let words: String = events.iter().filter_map(|event| match event {
            chat::Event::Said { text, .. } => Some(text.as_str()),
            _ => None,
        }).collect();
        assert_eq!(words, "echoecho");
        talk.says(chat::Input::Cancel);
        let stopped = json!({"jsonrpc":"2.0","id":id,"result":{"stopReason":"cancelled"}});
        talk.hears(stopped.clone());
        talk.hears(stopped);
        assert_eq!(talk.heard().iter().filter(|event| matches!(event, chat::Event::Done { .. })).count(), 1);
    }
    assert_eq!(prompts_sent(&talk), ["check state", "check again"]);
    assert_eq!(cancels(&talk), 2);
}
