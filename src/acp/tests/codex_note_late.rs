//! The note that a Codex Thread says first (`Codex asks in words, not with a card`, `door.rs`
//! `say_no_address`) is never lost to the time that the agent takes to answer `initialize` (fix234_codex_note_race: two golden pictures of a Codex Thread
//! differed by that note and it was taken for a race of the note and `Hello`). The engine says it in the frame the agent is up, AFTER
//! `Hello { ready: true }` (`session.rs`, `session_ready`), and the log drops an engine note only when it comes BEFORE that `Hello`, so a message said while
//! the answer is still awaited cannot take it. The engine and a real `ChatLog` are driven as the window drives them, the person's message first.

use super::*;

/// A Thread of Codex with the tools at the level `panes`, as the window starts it (`doors.rs`, `codex_with`).
fn codex_options() -> Options {
    Options { name: Some("codex".into()), tools: crate::config::ChatTools::Panes, mcp_servers: vec![cursio_server(&["mcp"])], ..chatty() }
}

/// What the stand-in of the scenes says in `initialize` (`effort_agent.py`): nothing of an address, so that the engine says the note.
fn initialize_answer() -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "fake-acp", "title": "Fake ACP", "version": "0.9"},
        "agentCapabilities": {"loadSession": false, "promptCapabilities": {}},
        "authMethods": [],
    }})
}

fn session_answer() -> Value {
    json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}})
}

fn is_the_note(item: &chat::Item) -> bool {
    matches!(item, chat::Item::Note { text, bad: false } if text.lines().nth(1).is_some_and(|reason| reason.starts_with("Codex does not take tools at an address")))
}

/// What the program told since the last look is heard by the log, in order, and kept for the test to read the order of.
fn apply_told(talk: &mut Talk, log: &mut chat::ChatLog, all: &mut Vec<chat::Event>) {
    for event in talk.heard() {
        all.push(event.clone());
        log.apply(event);
    }
}

#[test]
fn a_message_said_before_the_answer_to_initialize_leaves_the_note_of_codex_in_the_log_above_it() {
    let mut talk = Talk::new(codex_options());
    let mut log = chat::ChatLog::default();
    let mut all = Vec::new();
    talk.ev(Ev::Start);
    apply_told(&mut talk, &mut log, &mut all);
    // The window said its words before the agent answered (the window itself holds them until `Hello { ready: true }`, `held.rs`; a driver that does
    // not is told by the engine's own queue, which is what is read here: the harder way round for the note).
    talk.says(chat::Input::Say { text: "hello".into(), files: Vec::new() });
    apply_told(&mut talk, &mut log, &mut all);
    assert!(!log.items.iter().any(is_the_note), "the agent has not answered, so there is no note yet: {:?}", log.items);
    talk.hears(initialize_answer());
    apply_told(&mut talk, &mut log, &mut all);
    talk.hears(session_answer());
    apply_told(&mut talk, &mut log, &mut all);
    // The order of what the window was told: the agent is up first and the note after it, never before.
    let up_at = all.iter().position(|event| matches!(event, chat::Event::Hello { ready: true, .. })).expect("the agent said it is up");
    let note_at = all.iter().position(|event| matches!(event, chat::Event::Note { text, bad: false } if text.lines().nth(1).is_some_and(|reason| reason.starts_with("Codex does not take tools at an address")))).expect("the note was told");
    assert!(up_at < note_at, "the note is said after `Hello {{ ready: true }}`: {all:?}");
    // The log holds it, above the message that was said before it, which the agent is given once it is up.
    let note = log.items.iter().position(is_the_note).unwrap_or_else(|| panic!("the note is in the log: {:?}", log.items));
    let message = log.items.iter().position(|item| matches!(item, chat::Item::User { text, .. } if text == "hello")).expect("the message is in the log");
    assert!(note < message, "the note stands above the first message: {:?}", log.items);
    assert_eq!(prompts_sent(&talk), ["hello"], "the message went to the agent once, after the answer");
}
