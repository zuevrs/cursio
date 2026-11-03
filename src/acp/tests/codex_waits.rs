//! b727: Codex's own question never reaches the Thread. In the raw wire of 2026-11-03 (C63, `.par/ref/wire_codex_ask_2026-11-03.jsonl`, the updates of it
//! are copied here word for word) the adapter `@agentclientprotocol/codex-acp@2.3.0` sends NO ask, NO elicitation and NO call for the question that the
//! model asks the person with its `request_user_input` tool: only thoughts titled `Waiting for your response` and the like, over and over, and a count of
//! tokens; the prompt does not end. Nothing in the engine is wrong, and the Thread has to say what is true: that the agent may be waiting for an answer,
//! and what the field does at that moment. The line that says it is `chat_ui::live_line` (`waits_words`); what it says of the field is pinned here. No
//! real agent runs: the updates are the lines of the wire.

use super::*;

fn codex_command() -> Vec<String> {
    vec!["npx".into(), "-y".into(), "@agentclientprotocol/codex-acp".into()]
}

/// The updates of the real wire, in the order they came: the seconds from the prompt and the update. The question itself is nowhere in them.
fn the_wire() -> Vec<(f64, Value)> {
    let thought = |id: &str, text: &str| json!({"sessionUpdate": "agent_thought_chunk", "messageId": id, "content": {"type": "text", "text": text}});
    let (first, second, third) = (
        "rs_0f320f395eb8c444016aea01c9285c8197a34a9a0de1891799",
        "rs_0f320f395eb8c444016aea020cd6b08197afcb3504cac6be12",
        "rs_0f320f395eb8c444016aea025023688197a12dcf8b7b59770c",
    );
    vec![
        (1.62, json!({"sessionUpdate": "session_info_update", "_meta": {"codex": {"threadStatus": {"type": "active", "activeFlags": []}}}})),
        (9.15, json!({"sessionUpdate": "usage_update", "used": 17269, "size": 258400})),
        (14.77, thought(first, "\n\n")),
        (14.87, thought(first, "**Waiting for your response**")),
        (16.38, thought(first, "\n\n")),
        (16.42, thought(first, "**Waiting for your answer**")),
        (76.82, json!({"sessionUpdate": "usage_update", "used": 17550, "size": 258400})),
        (82.54, thought(second, "\n\n")),
        (82.63, thought(second, "**Waiting for user input**")),
        (84.01, thought(second, "\n\n")),
        (84.05, thought(second, "**Waiting for user input**")),
        (144.18, json!({"sessionUpdate": "usage_update", "used": 17803, "size": 258400})),
        (149.82, thought(third, "\n\n")),
        (149.9, thought(third, "**Waiting for user response**")),
    ]
}

/// A Codex Thread whose turn is at work (its prompt is the first thing sent after the session is made), and the log of what a window was told of it.
fn at_work() -> (Talk, chat::ChatLog) {
    let mut talk = Talk::new(Options { command: codex_command(), prompt: Some("ask me which of the two".into()), ..chatty() });
    talk.up();
    let mut log = chat::ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }
    (talk, log)
}

/// What the window was told since, kept in its log and returned.
fn heard(talk: &mut Talk, log: &mut chat::ChatLog) -> Vec<chat::Event> {
    let told = talk.heard();
    for event in &told {
        log.apply(event.clone());
    }
    told
}

#[test]
fn codex_that_asks_in_its_own_words_tells_the_thread_only_its_thoughts_and_its_turn_never_ends() {
    let (mut talk, mut log) = at_work();
    let mut told = Vec::new();
    for (_, update) in the_wire() {
        talk.update(update);
        told.extend(heard(&mut talk, &mut log));
    }
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Ask { .. } | chat::Event::ToolBegan { .. } | chat::Event::Done { .. })), "{told:?}");
    assert!(log.asked().is_none(), "no card asks anything: the question is not on the wire");
    assert!(log.working.is_some(), "the turn is at work, as it was left");
    // What the Thread has is one thought, with the titles in the order they came: the last word of the agent is a thought that says it waits.
    let thought = match log.items.last() {
        Some(chat::Item::Thought(thought)) => thought.clone(),
        other => panic!("the last item is a thought: {other:?}"),
    };
    let titles: Vec<&str> = thought.lines().map(str::trim).filter(|line| line.starts_with("**") && line.ends_with("**")).collect();
    assert_eq!(
        titles,
        [
            "**Waiting for your response**",
            "**Waiting for your answer**",
            "**Waiting for user input**",
            "**Waiting for user input**",
            "**Waiting for user response**"
        ]
    );
    assert_eq!(prompts_sent(&talk), ["ask me which of the two"], "and the turn was not ended or begun again");
}

#[test]
fn what_the_field_does_while_the_turn_waits_is_to_keep_the_words_under_it_and_a_stop_gives_them_back_and_ends_the_turn() {
    let (mut talk, mut log) = at_work();
    for (_, update) in the_wire() {
        talk.update(update);
    }
    heard(&mut talk, &mut log);
    // The person writes the answer in the field and presses Return: it is not sent. It is shown as a message that waits for the end of the turn,
    // which does not come.
    talk.says(chat::Input::Say { text: "the second one".into(), files: vec![] });
    let told = heard(&mut talk, &mut log);
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, queued: true, .. } if text == "the second one")), "{told:?}");
    assert_eq!(prompts_sent(&talk), ["ask me which of the two"], "not sent");
    assert!(!talk.sent_methods().iter().any(|method| method == "turn/steer"), "nor taken into the turn: that is the press of Send now, and Codex may refuse it");
    assert_eq!(talk.engine.waiting(), ["the second one"]);
    // A Stop ends the turn and gives the words back to the field.
    talk.says(chat::Input::Cancel);
    let told = heard(&mut talk, &mut log);
    assert!(talk.sent_methods().iter().any(|method| method == "session/cancel"), "{:?}", talk.sent_methods());
    assert!(told.iter().any(|event| matches!(event, chat::Event::QueueDropped { texts, .. } if texts == &["the second one".to_string()])), "{told:?}");
    assert!(talk.engine.waiting().is_empty());
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    talk.settle();
    let told = heard(&mut talk, &mut log);
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Stopped, .. })), "{told:?}");
    // Now the words are a message like any other: they go at once, as a new turn.
    talk.says(chat::Input::Say { text: "the second one".into(), files: vec![] });
    let told = heard(&mut talk, &mut log);
    assert_eq!(prompts_sent(&talk), ["ask me which of the two", "the second one"], "{:?}", talk.sent_methods());
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, queued: false, .. } if text == "the second one")), "{told:?}");
}

#[test]
fn a_prompt_that_is_silent_for_another_reason_tells_the_thread_nothing_new() {
    // A turn that is only quiet (the beat and the counts of tokens come, no thought at all) is what it was: the engine adds no word of its own.
    let (mut talk, mut log) = at_work();
    for (_, update) in the_wire().into_iter().filter(|(_, update)| update["sessionUpdate"] != "agent_thought_chunk") {
        talk.update(update);
    }
    let told = heard(&mut talk, &mut log);
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Thought { .. } | chat::Event::Note { .. } | chat::Event::Ask { .. })), "{told:?}");
    assert!(!log.items.iter().any(|item| matches!(item, chat::Item::Thought(_))), "{:?}", log.describe());
}
