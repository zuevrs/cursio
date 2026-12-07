//! The lines of four gaps, put to the engine as the stand-ins of the e2e suite now say them (`fix185` t5, b748): Codex's question with the keys that
//! its adapter adds, a refusal to sign in at `session/prompt`, Cursor Agent's own sentences of a failure, and the agent that withdraws a request
//! with `$/cancel_request`. The stand-ins (`fake_acp_ask.py`, `fake_acp_errors.py`, `fake_cursor_agent.py`) and these tests carry the same lines,
//! so a script and a unit test can no longer disagree about what the wire looks like.
//!
//! Most of these pin what the engine already does right, so there is no red step for them. Two follow a gap that another item mends (b743: a card
//! is taken back when the agent withdraws its request, or when the time that the adapter gave it has passed):
//! `a_request_that_the_agent_withdraws_is_not_taken_back_yet` and
//! `a_card_that_the_adapter_would_answer_for_itself_is_not_taken_back_at_its_time_yet`. When b743 lands, those two are the tests to turn to the new
//! fact, and each says so over its line. The first part of b743 LANDED with fix184 t6 (the agent's withdrawal): the first of the two is now
//! `a_request_that_the_agent_withdraws_is_taken_back_and_an_answer_to_it_is_no_longer_sent` (with the one that says the cancelled answer, `a_withdrawn_request_is_answered_once_as_cancelled_...`),
//! and so is the pin of a refusal to sign in (b740, fix184 t2, the words now name the agent). The second, the time that the adapter gave, is still the gap.

use super::*;

fn on() -> bool {
    true
}

/// A Thread of the agent that `command` starts, up and ready, that sends a failed turn again as the window does.
fn thread(command: &[&str]) -> Talk {
    let mut talk = Talk::new(Options { command: command.iter().map(|word| word.to_string()).collect(), ..chatty() });
    talk.engine.tries_again_by(on, None);
    talk.up();
    talk.heard();
    talk
}

fn say(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: vec![] });
}

/// The agent fails the request that is at work.
fn fail(talk: &mut Talk, code: i64, message: &str) -> Vec<chat::Event> {
    let id = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}));
    talk.heard()
}

fn asks(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::Ask { .. })).count()
}

fn tries(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::Retrying { .. })).count()
}

fn notes(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

// The question of Codex, with the keys of its adapter ----------------------------------------------------------------------------------------

/// The question as the Plan mode of Codex asks it. With `keys` it carries what the adapter puts beside the fields: the row that is the way to
/// type words (`isOther`) on the choice, the companion that takes the words (`user_note`), and the time after which the adapter answers the
/// question by itself (`autoResolutionMs`).
fn codex_question(id: u64, keys: bool) -> Value {
    let mut word = json!({
        "type": "string",
        "title": "Which word should the file say?",
        "oneOf": [
            {"const": "ONE", "title": "ONE", "description": "The first word"},
            {"const": "TWO", "title": "TWO", "description": "The second word"},
            {"const": "None of the above", "title": "None of the above", "description": "Provide a different answer in the note field."},
        ],
    });
    let mut note = json!({"type": "string", "title": "Which word should the file say? (note)"});
    let mut params = json!({
        "mode": "form",
        "message": "Codex needs your input to continue.",
        "requestedSchema": {"type": "object", "properties": {}, "required": ["q_word"]},
    });
    if keys {
        word["_meta"] = json!({"codex": {"questionId": "q_word", "isOther": true}});
        note["_meta"] = json!({"codex": {"questionId": "q_word", "role": "user_note"}});
        params["_meta"] = json!({"codex": {"autoResolutionMs": 600_000}});
    }
    params["requestedSchema"]["properties"] = json!({"q_word": word, "q_word_note": note});
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": params})
}

fn asked_codex(keys: bool) -> (Talk, Vec<chat::Event>) {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    talk.hears(codex_question(31, keys));
    let told = talk.heard();
    (talk, told)
}

#[test]
fn the_keys_of_the_adapter_do_not_change_the_card_that_the_person_sees() {
    let (_, bare) = asked_codex(false);
    let (_, keyed) = asked_codex(true);
    assert_eq!(ask_of(&keyed).3, ["ONE", "TWO"], "the adapter's own row is taken out, and the person has the free row");
    assert_eq!(keyed, bare, "the same events, key for key, with the keys and without them");
}

#[test]
fn a_choice_goes_back_as_it_was_with_the_keys_beside_the_fields() {
    let (mut talk, told) = asked_codex(true);
    talk.says(chat::Input::Answer { ask: ask_of(&told).0, choice: Some(0) });
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["id"], 31);
    assert_eq!(answer["result"], json!({"action": "accept", "content": {"q_word": "ONE"}}));
}

#[test]
fn words_typed_for_the_free_row_go_back_in_the_note_field_with_the_keys_beside_the_fields() {
    let (mut talk, told) = asked_codex(true);
    talk.says(chat::Input::Reply { ask: ask_of(&told).0, text: "THREE".into() });
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["result"], json!({"action": "accept", "content": {"q_word": "None of the above", "q_word_note": "THREE"}}));
    assert!(talk.asks_is_empty());
}

#[test]
fn a_card_that_the_adapter_would_answer_for_itself_is_not_taken_back_at_its_time_yet() {
    // The gap of b743: the adapter says that it answers the question by itself after `autoResolutionMs`, and nothing here reads the key. Ten minutes
    // and a second on the engine's clock are past that limit, and the card stays until a person answers it or the turn ends. When the card is taken
    // back at its time, this test is the one to turn to the new fact: the card is gone, and the answer below is no longer sent.
    let (mut talk, told) = asked_codex(true);
    talk.later(Duration::from_secs(601));
    talk.ev(Ev::Tick);
    assert!(!talk.asks_is_empty());
    talk.says(chat::Input::Answer { ask: ask_of(&told).0, choice: Some(1) });
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept", "content": {"q_word": "TWO"}}));
}

// A refusal to sign in at the prompt ---------------------------------------------------------------------------------------------------------

const AUTHENTICATION_REQUIRED: &str = "Authentication required";

#[test]
fn a_refusal_to_sign_in_at_the_prompt_ends_the_turn_as_failed_and_is_not_sent_again() {
    // The adapter of Claude Code answers a turn this way when its login is gone; an adapter that has no card is the same wire.
    let agents: [(&[&str], &str); 2] =
        [(&["/opt/fake/agent"][..], "Fake Agent 1.2"), (&["npx", "-y", "@agentclientprotocol/claude-agent-acp"][..], "Claude Code")];
    for (command, name) in agents {
        let mut talk = thread(command);
        say(&mut talk, "go on");
        talk.heard();
        let told = fail(&mut talk, -32000, AUTHENTICATION_REQUIRED);
        // Turned to the new fact by fix184 t2 (b740): a login that ran out is told as `<the agent> is not signed in`, then the agent's own words; this said
        // `it failed: ...`, the bare sentence that the gap was. The name is the card's where the command is a known agent's (the adapter of Claude
        // Code is `Claude Code`) and else the one the agent gave in `initialize` (the stand-in's `Fake Agent 1.2`).
        assert_eq!(dones(&told), [(chat::How::Failed, format!("{name} is not signed in: {AUTHENTICATION_REQUIRED}"))], "{command:?}: {told:?}");
        assert_eq!(tries(&told), 0, "{command:?}: a sign-in is not the service's slip, and waiting does not mend it");
        talk.later(Duration::from_secs(60));
        talk.ev(Ev::Tick);
        assert_eq!(prompts_sent(&talk), ["go on"], "{command:?}: it went once");
    }
}

#[test]
fn a_refusal_to_sign_in_at_the_prompt_opens_no_question_and_the_next_message_goes() {
    // The sign-in that the window offers belongs to the start of a session. A login that goes in the middle of one ends the turn with the
    // adapter's words only, and the Thread takes the next message when the person has signed in elsewhere.
    let mut talk = thread(&["/opt/fake/agent"]);
    say(&mut talk, "go on");
    talk.heard();
    let told = fail(&mut talk, -32000, AUTHENTICATION_REQUIRED);
    assert_eq!(asks(&told), 0, "{told:?}");
    assert!(talk.asks_is_empty());
    say(&mut talk, "once more");
    assert_eq!(prompts_sent(&talk), ["go on", "once more"]);
}

// Cursor Agent's sentences of a failure ------------------------------------------------------------------------------------------------------

#[test]
fn the_sentences_of_cursor_agent_for_a_limit_end_the_turn_as_failed_with_its_own_words_and_are_not_sent_again() {
    for said in ["rpc error: code = ResourceExhausted desc = resource_exhausted", "You have reached your fast requests limit for the month."] {
        let mut talk = thread(&["cursor-agent", "acp"]);
        say(&mut talk, "go on");
        talk.heard();
        let told = fail(&mut talk, -32603, said);
        assert_eq!(dones(&told), [(chat::How::Failed, format!("it failed: {said}"))], "{said}: {told:?}");
        assert_eq!(tries(&told), 0, "{said}: a limit is not mended by waiting a minute");
        talk.later(Duration::from_secs(120));
        talk.ev(Ev::Tick);
        assert_eq!(prompts_sent(&talk), ["go on"], "{said}: it went once");
    }
}

// The agent that withdraws a request ---------------------------------------------------------------------------------------------------------

fn withdraw(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "method": "$/cancel_request", "params": {"requestId": id}})
}

/// A Thread with a permission card open: the id of the agent's request and the card's own.
fn card_open() -> (Talk, u64) {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "k9", "title": "Run cargo fmt", "kind": "execute", "status": "pending",
        "rawInput": {"command": "cargo fmt"},
    }));
    talk.hears(permission_request(77, "k9", &ALLOW_OR_NOT));
    let told = talk.heard();
    assert_eq!(asks(&told), 1, "{told:?}");
    let ask = ask_of(&told).0;
    (talk, ask)
}

#[test]
fn a_withdrawn_request_is_answered_once_as_cancelled_and_its_notification_is_not_answered() {
    // Turned to the new fact by fix184 t6 (b743). This test said that nothing goes back, because `$/cancel_request` is a notification and has no id. The
    // notification is still not answered, but the REQUEST that it names is: ACP says a receiver answers a request that was cancelled, with the code
    // -32800, once, with the request's own id (`src/acp/engine/withdrawn.rs`); an agent that is not answered waits for good.
    let (mut talk, _) = card_open();
    let sent = talk.sent.len();
    talk.hears(withdraw(77));
    let told = talk.heard();
    assert_eq!(talk.sent.len(), sent + 1, "one answer, to the request and not to the notification: {:?}", &talk.sent[sent..]);
    let reply = talk.sent.last().unwrap();
    assert_eq!((&reply["id"], reply["error"]["code"].as_i64()), (&json!(77), Some(-32800)), "{reply}");
    assert!(reply.get("result").is_none(), "it is the cancelled answer and not a choice: {reply}");
    assert!(notes(&told).is_empty(), "{told:?}");
    assert!(dones(&told).is_empty(), "the turn goes on: {told:?}");
}

#[test]
fn a_request_that_the_agent_withdraws_is_taken_back_and_an_answer_to_it_is_no_longer_sent() {
    // Turned to the new fact by fix184 t6 (b743), as the comment of this test said it would be: when the adapter's SDK names the request it no longer
    // wants, the card is gone, and nothing is sent to an agent that has gone on (the cancelled answer was sent when the request was withdrawn).
    let (mut talk, ask) = card_open();
    talk.hears(withdraw(77));
    talk.heard();
    assert!(talk.asks_is_empty());
    let sent = talk.sent.len();
    talk.says(chat::Input::Answer { ask, choice: Some(2) });
    assert_eq!(talk.sent.len(), sent, "the card is gone, so nothing goes to the agent: {:?}", &talk.sent[sent..]);
}

#[test]
fn a_withdrawn_request_that_is_not_one_of_ours_does_nothing() {
    let (mut talk, ask) = card_open();
    for odd in [json!({"requestId": 9999}), json!({}), json!({"requestId": "x"}), json!(null)] {
        let sent = talk.sent.len();
        talk.hears(json!({"jsonrpc": "2.0", "method": "$/cancel_request", "params": odd}));
        let told = talk.heard();
        assert!(notes(&told).is_empty() && dones(&told).is_empty(), "{odd}: {told:?}");
        assert_eq!(talk.sent.len(), sent, "{odd}");
    }
    assert!(!talk.asks_is_empty(), "the card that was asked is still there");
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"], json!({"outcome": "selected", "optionId": "once"}));
}

// The helper of Claude Code in the form of the RFD -------------------------------------------------------------------------------------------

/// What the adapter says of a helper when the client says `subagents`: the helper is a session of its own, the parent is told of it, and what
/// is said between them is `session_message` (`native-subagents.js`, adapter 0.99.0). The lines are the stand-in's `claudehelper`.
fn helper_lines(session: &str) -> Vec<(String, Value)> {
    let child = "sess-child-1";
    let prompt = "Read the tests and say what they check";
    let said = json!({
        "sessionUpdate": "session_message", "messageId": "toolu_task", "senderSessionId": session, "recipientSessionId": child,
        "content": [{"type": "text", "text": prompt}],
    });
    let mut to_parent = said.clone();
    to_parent["recipientMessageId"] = json!("toolu_task");
    let mut to_child = said;
    to_child["senderMessageId"] = json!("toolu_task");
    vec![
        (session.to_string(), json!({
            "sessionUpdate": "subagent_update", "sessionId": child, "title": "Read the tests", "description": prompt,
            "capabilities": {"cancel": {}}, "state": {"state": "running"},
        })),
        (session.to_string(), to_parent),
        (child.to_string(), to_child),
        (child.to_string(), json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Reading the tests. "}})),
        (session.to_string(), json!({"sessionUpdate": "subagent_update", "sessionId": child, "state": {"state": "idle"}})),
        (session.to_string(), json!({
            "sessionUpdate": "session_message", "messageId": "toolu_task:reply", "senderSessionId": child, "recipientSessionId": session,
            "content": [{"type": "text", "text": "The tests check the parser."}],
        })),
    ]
}

#[test]
fn the_form_of_the_rfd_leaves_no_words_of_the_helper_in_the_parents_answer() {
    // This form is read as far as the card of the helper, its place in the roster and its end (`engine::subagent_update`, b1518: MENDED to the new fact;
    // it was "not read" before), and the helper's own message chunks (MENDED to the new fact again, a helper of this form is read in full: they were left out,
    // and are now rows of the helper's card, `helper_text` with the card as `parent`); the `session_message` lines between the two are still left out. The card of Claude
    // Code no longer states `subagents` (t1), so its adapter does not send these lines, but an agent that is told `subagents` and speaks the form would.
    // What must hold, and is pinned now as it was meant, is that the helper's own words never become the parent's answer.
    let mut talk = thread(&["/opt/fake/agent"]);
    say(&mut talk, "ask a helper");
    talk.heard();
    for (session, update) in helper_lines("s1") {
        talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": session, "update": update}}));
    }
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "The helper says that the tests check the parser."}}));
    let told = talk.heard();
    let said: Vec<&str> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::Said { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(said, ["The helper says that the tests check the parser."], "the helper's words are the helper's, never the parent's answer: {told:?}");
    let rows: Vec<(&str, Option<&str>)> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::ToolBegan { kind, title, parent, .. } if kind == "helper_text" => Some((title.as_str(), parent.as_deref())),
            _ => None,
        })
        .collect();
    assert_eq!(rows, [("Reading the tests.", Some("sess-child-1"))], "the helper's words are a row of its own card: {told:?}");
    assert!(notes(&told).is_empty(), "{told:?}");
}
