//! The turns that the server begins by itself (a round of a goal, a reminder's fire): the engine follows them as turns of the Thread's, and ends one a moment after the `usage_update` that an agent says when it has
//! finished. This is the bridge's part of that: where the use of a step is said, and the end of a turn that no message began.

use super::*;

/// A rig with a turn that runs: the prompt of id 3 was sent.
fn running() -> (Rig, String) {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "do it"));
    rig.forget();
    (rig, session)
}

/// One step of the model that used `total` tokens, as the server says it.
fn step(session: &str, id: &str, words: &str, total: u64) -> String {
    event(session, "assistant/message", json!({"message": {"id": id, "content": [{"type": "text", "text": words}]}, "usage": {"totalTokens": total}}))
}

/// What the engine was told of the session, one word for each update, in order.
fn kinds(rig: &Rig) -> Vec<String> {
    rig.told
        .iter()
        .filter_map(|message| match message {
            Message::Notice { method, params } if method == "session/update" => params["update"]["sessionUpdate"].as_str().map(str::to_string),
            _ => None,
        })
        .collect()
}

#[test]
fn the_use_of_the_context_comes_before_the_words_of_the_step_that_used_it() {
    let (mut rig, session) = running();
    rig.server_says(&event(&session, "request/context", json!({"contextWindow": 128000})));
    rig.forget();
    rig.server_says(&step(&session, "a1", "one", 3000));
    assert_eq!(kinds(&rig), ["usage_update", "agent_message_chunk"], "said first, a turn of the server's own that goes on is not taken for over by it: {:?}", rig.told);
}

#[test]
fn the_end_of_a_turn_that_the_server_began_itself_says_the_use_of_the_context_once_more() {
    let (mut rig, session) = open_rig(Server::new());
    rig.server_says(&event(&session, "request/context", json!({"contextWindow": 128000})));
    rig.server_says(&step(&session, "a2", "the second round", 4000));
    rig.forget();
    rig.server_says(&turn_end(&session, "completed"));
    let usage = rig.updates_of("usage_update");
    assert_eq!(usage.len(), 1, "{:?}", rig.told);
    assert_eq!((usage[0]["used"].as_u64(), usage[0]["size"].as_u64()), (Some(4000), Some(128000)));
}

#[test]
fn a_turn_that_answers_a_message_ends_with_its_answer_and_says_nothing_more() {
    let (mut rig, session) = running();
    rig.server_says(&event(&session, "request/context", json!({"contextWindow": 128000})));
    rig.server_says(&step(&session, "a1", "done", 4000));
    rig.forget();
    rig.server_says(&turn_end(&session, "completed"));
    assert!(rig.updates_of("usage_update").is_empty(), "{:?}", rig.told);
    assert_eq!(rig.responses().len(), 1, "the message is answered: {:?}", rig.told);
}

#[test]
fn where_the_use_of_the_context_is_not_known_the_end_of_a_turn_of_the_servers_own_says_nothing() {
    let (mut rig, session) = open_rig(Server::new());
    rig.server_says(&step(&session, "a2", "the second round", 4000));
    rig.forget();
    rig.server_says(&turn_end(&session, "completed"));
    assert!(rig.told.is_empty(), "no use is told out of nothing: {:?}", rig.told);
}
