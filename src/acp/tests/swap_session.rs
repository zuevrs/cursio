//! Going to another session in a Thread that is up (`Input::OpenSession`, o3 of `build66_omp_overlays`): the agent is asked for the session at once,
//! the window is told nothing until the agent has answered, and then it is told the whole Thread of the new session from the beginning; when the agent
//! cannot open it, the Thread is as it was and says why.

use super::*;

const FILE: &str = "/home/p/.omp/agent/sessions/--work-project--/2026-10-27T01-00-00_beef.jsonl";

/// An omp Thread that is up, with one turn done in it ("hello", "Hi there.").
fn omp_thread() -> Talk {
    let mut talk = Talk::new(Options { omp_rpc: true, ..chatty() });
    up_with(&mut talk, omp_capabilities());
    assert_eq!(talk.sent_methods().last().map(String::as_str), Some("session/new"));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": omp_session("anthropic/claude-sonnet-4-5", "auto", &["low", "high"], "default")}));
    talk.update(json!({"sessionUpdate": "available_commands_update", "availableCommands": [{"name": "compact", "description": "Compact the context"}]}));
    talk.says(chat::Input::Say { text: "hello".into(), files: vec![] });
    talk.update(said("Hi there."));
    let turn = talk.sent.last().expect("the prompt")["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": turn, "result": {"stopReason": "end_turn"}}));
    talk.heard();
    talk
}

/// The id of the last request that went to the agent.
fn asked_id(talk: &Talk) -> Value {
    talk.sent.last().expect("a request")["id"].clone()
}

fn log_of(told: Vec<chat::Event>) -> chat::ChatLog {
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    log
}

fn load_answer(talk: &Talk, session: &str) -> Value {
    let mut result = omp_session("openai/gpt-5.2", "high", &["low", "high"], "default");
    result["sessionId"] = json!(session);
    json!({"jsonrpc": "2.0", "id": asked_id(talk), "result": result})
}

#[test]
fn a_session_is_asked_for_by_its_file_and_the_window_is_told_nothing_until_it_is_open() {
    let mut talk = omp_thread();
    talk.says(chat::Input::OpenSession { session: FILE.into() });
    let load = talk.sent.last().expect("it asks the agent").clone();
    assert_eq!(load["method"], "session/load");
    assert_eq!(load["params"]["sessionId"], FILE, "omp opens a session by its file");
    assert!(talk.heard().is_empty(), "the Thread stays as it is while the agent answers: {:?}", talk.chat);
    in_session(&mut talk, FILE, user_said("m1", "an old question"));
    in_session(&mut talk, FILE, said("An old answer."));
    assert!(talk.heard().is_empty(), "what the session says is not shown one piece at a time: {:?}", talk.chat);
}

#[test]
fn when_it_is_open_the_window_is_told_the_new_thread_from_the_beginning_and_none_of_the_old() {
    let mut talk = omp_thread();
    talk.says(chat::Input::OpenSession { session: FILE.into() });
    in_session(&mut talk, FILE, user_said("m1", "an old question"));
    in_session(&mut talk, FILE, said("An old answer."));
    let answer = load_answer(&talk, "beef");
    talk.hears(answer);
    let told = talk.heard();
    assert_eq!(told.first(), Some(&chat::Event::Reset), "what the window has is dropped first: {told:?}");
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session, .. } if session.as_deref() == Some("beef"))),
        "{told:?}"
    );
    assert!(told.iter().any(|event| matches!(event, chat::Event::Resumed { loaded: true, .. })), "it says how the going back went: {told:?}");
    let log = log_of(told);
    let words: Vec<String> = log.describe();
    let joined = words.join("\n");
    assert!(joined.contains("an old question") && joined.contains("An old answer."), "{joined}");
    assert!(!joined.contains("Hi there.") && !joined.contains("hello"), "nothing of the Thread that was left: {joined}");
    assert_eq!(log.history, log.items.len(), "all of it is history, as a session that is gone back to is");
}

#[test]
fn what_the_agent_can_do_and_the_settings_of_the_new_session_are_told_with_it() {
    let mut talk = omp_thread();
    talk.says(chat::Input::OpenSession { session: FILE.into() });
    let answer = load_answer(&talk, "beef");
    talk.hears(answer);
    let told = talk.heard();
    assert!(commands_told(&told).is_some_and(|commands| commands.iter().any(|command| command.name == "compact")), "the commands stay: {told:?}");
    assert_eq!(picked(&told, "model"), "openai/gpt-5.2", "the model is the session's own, not the one of the Thread that was left");
}

#[test]
fn a_session_that_cannot_be_opened_leaves_the_thread_as_it_was_and_says_why() {
    let mut talk = omp_thread();
    talk.says(chat::Input::OpenSession { session: FILE.into() });
    in_session(&mut talk, FILE, said("Half of an answer."));
    let id = asked_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "the file is gone"}}));
    let told = talk.heard();
    assert_eq!(told.len(), 1, "one line, and no Reset: {told:?}");
    assert!(matches!(&told[0], chat::Event::Note { text, bad: true } if text.contains("the file is gone")), "{told:?}");
    // What a window that came now would be given is the Thread that was left, in its own session.
    talk.says(chat::Input::Resend);
    let again = talk.heard();
    assert!(matches!(again.first(), Some(chat::Event::Reset)), "{again:?}");
    assert!(
        again.iter().any(|event| matches!(event, chat::Event::Hello { session, .. } if session.as_deref() == Some("s1"))),
        "the session that it was in: {again:?}"
    );
    let joined = log_of(again).describe().join("\n");
    assert!(joined.contains("Hi there.") && !joined.contains("Half of an answer."), "{joined}");
    // And it goes on being talked to, in the session that it was in.
    talk.says(chat::Input::Say { text: "again".into(), files: vec![] });
    let prompt = talk.sent.last().expect("a prompt").clone();
    assert_eq!(prompt["method"], "session/prompt");
    assert_eq!(prompt["params"]["sessionId"], "s1");
}

#[test]
fn a_turn_that_is_running_is_not_swapped_for_a_session() {
    let mut talk = omp_thread();
    talk.says(chat::Input::Say { text: "work".into(), files: vec![] });
    talk.heard();
    let before = talk.sent.len();
    talk.says(chat::Input::OpenSession { session: FILE.into() });
    assert_eq!(talk.sent.len(), before, "nothing goes to the agent");
    let told = talk.heard();
    assert!(matches!(told.as_slice(), [chat::Event::Note { text, bad: false }] if text.contains("Stop the turn")), "{told:?}");
}

#[test]
fn an_agent_that_is_not_omp_is_not_asked() {
    let mut talk = Talk::new(chatty());
    up_with(&mut talk, omp_capabilities());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    let before = talk.sent.len();
    talk.says(chat::Input::OpenSession { session: FILE.into() });
    assert_eq!(talk.sent.len(), before, "only omp's bridge opens a session in a Thread that is up");
    let told = talk.heard();
    assert!(matches!(told.as_slice(), [chat::Event::Note { text, bad: false }] if text.contains("cannot open another session")), "{told:?}");
}

#[test]
fn a_second_session_is_not_asked_for_while_the_first_is_opened() {
    let mut talk = omp_thread();
    talk.says(chat::Input::OpenSession { session: FILE.into() });
    let sent = talk.sent.len();
    talk.says(chat::Input::OpenSession { session: "/other.jsonl".into() });
    assert_eq!(talk.sent.len(), sent, "one at a time");
    assert!(talk.heard().is_empty(), "the Thread is still held back, and says nothing of it");
}

#[test]
fn an_empty_file_is_no_session() {
    let mut talk = omp_thread();
    let before = talk.sent.len();
    talk.says(chat::Input::OpenSession { session: "  ".into() });
    assert_eq!(talk.sent.len(), before);
    assert!(talk.heard().is_empty());
}
