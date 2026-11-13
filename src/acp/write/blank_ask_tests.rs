//! A question with no words in it (b1443). A client never sends an empty prompt, and `session/prompt` with a block of nothing was what `ask_now` sent
//! for a blank question: the agent answered it or refused it, and whoever asked was told something that was not about their question. A blank question
//! stops the run with one sentence and nothing of it goes to the agent; the session that was made for it is let go of as any other.

use super::*;

fn heard(value: Value) -> Message {
    parse(&value.to_string()).expect("a message")
}

fn said_to_agent(lines: Vec<String>) -> Vec<Value> {
    lines.iter().map(|line| serde_json::from_str(line).expect("a line of JSON")).collect()
}

/// A scribe that is asked `ask`, taken through `initialize` and up to the answer of `session/new`: what it says next. The agent says that it can
/// delete a session where `can_delete`.
fn after_session(ask: &str, can_delete: bool) -> (Scribe, Vec<Value>) {
    let mut scribe = Scribe::new("/tmp/folder-of-its-own", ask);
    assert_eq!(said_to_agent(vec![scribe.begin()])[0]["method"], "initialize");
    let capabilities = if can_delete { json!({"sessionCapabilities": {"delete": {}}}) } else { json!({}) };
    let session = said_to_agent(scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentCapabilities": capabilities}}))));
    assert_eq!(session[0]["method"], "session/new");
    let next = said_to_agent(scribe.hear(heard(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}))));
    (scribe, next)
}

#[test]
fn a_question_with_no_words_is_not_sent_and_stops_the_run_with_one_sentence() {
    for ask in ["", "   ", " \n\t "] {
        // An agent that cannot delete a session is told nothing more once the session is made, and the run is over with the one sentence.
        let (scribe, next) = after_session(ask, false);
        assert!(next.is_empty(), "{ask:?}: nothing is said to the agent, and this was said: {next:?}");
        assert!(scribe.over(), "{ask:?}");
        assert_eq!(scribe.finish(), Err("there is nothing to ask".to_string()), "{ask:?}");
        // One that can delete it is asked to, as for any question that is done with, and still no question goes; its word to that ends the run.
        let (mut scribe, next) = after_session(ask, true);
        assert_eq!(next.iter().map(|line| line["method"].clone()).collect::<Vec<_>>(), [json!("session/delete")], "{ask:?}: {next:?}");
        assert_eq!(next[0]["params"], json!({"sessionId": "s1"}), "{ask:?}");
        assert!(scribe.deleting() && !scribe.over(), "{ask:?}");
        let id = next[0]["id"].as_u64().expect("an id");
        assert!(scribe.hear(heard(json!({"jsonrpc": "2.0", "id": id, "result": {}}))).is_empty(), "{ask:?}");
        assert!(scribe.over(), "{ask:?}");
        assert_eq!(scribe.finish(), Err("there is nothing to ask".to_string()), "{ask:?}");
    }
    // A question with words in it goes as it always did.
    let (scribe, next) = after_session("write a subject", false);
    assert_eq!(next[0]["method"], "session/prompt");
    assert_eq!(next[0]["params"], json!({"sessionId": "s1", "prompt": [{"type": "text", "text": "write a subject"}]}));
    assert!(!scribe.over());
}
