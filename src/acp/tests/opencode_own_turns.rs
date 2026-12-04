//! OpenCode 2 begins turns by itself: the report of a helper that ended in the background reaches the main agent as a message of its own, and the agent answers it with no
//! prompt open. The words below are shortened from a recorded session of 2.4.4 (a `sleep` that was declined, and the helper that reported).
//! Nothing says that such a turn began, and nothing says that it ended, so the Thread takes the first word or call for the beginning, and a quiet for the end.
//! No real agent runs here.

use super::steer_claude::{log_of, users_in};
use super::*;

fn hello(version: &str) -> Value {
    json!({
        "protocolVersion": 1,
        "agentCapabilities": {"promptCapabilities": {"image": true, "embeddedContext": true}, "loadSession": true},
        "agentInfo": {"name": "OpenCode", "version": version},
        "authMethods": [],
        "_meta": {"steering": {"supported": true}},
    })
}

/// A Thread with OpenCode of this version that is up and has nothing to do.
fn at_rest(version: &str) -> Talk {
    let mut talk = Talk::new(Options { command: vec!["opencode".into(), "acp".into()], ..chatty() });
    talk.ev(Ev::Start);
    assert_eq!(talk.sent[0]["method"], "initialize");
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": hello(version)}));
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    talk
}

fn thought(text: &str) -> Value {
    json!({"sessionUpdate": "agent_thought_chunk", "messageId": "msg_2412cd493001cIbzLWkcK27v03:reasoning:0", "content": {"type": "text", "text": text}})
}

fn words(text: &str) -> Value {
    json!({"sessionUpdate": "agent_message_chunk", "messageId": "msg_2412cd493001cIbzLWkcK27v03", "content": {"type": "text", "text": text}})
}

/// What the agent says when it has finished what it was doing.
fn usage() -> Value {
    json!({"sessionUpdate": "usage_update", "used": 13924, "size": 200000})
}

/// The agent's own turn, as far as the recording goes: its thought, and what it said of the helper.
fn begins_a_turn_of_its_own(talk: &mut Talk) {
    talk.update(thought("The user declined the `sleep 12` command, but the subagent completed and reported."));
    talk.update(words("The `sleep 12` was declined, but the subagent has completed anyway. Here is what it reported: alpha one."));
}

/// What 2.4.4 answers a prompt that comes while the session has one that is at work (recorded with 2.4.4, the session's name changed).
fn refused(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "Internal error: Session already has an active ACP prompt: ses_dbecc99c4ffesSJ8VPQ1uagp0E", "data": {"service": "session"}}})
}

/// Lets `by` pass, and the engine is ticked once.
fn pass(talk: &mut Talk, by: Duration) {
    talk.later(by);
    talk.ev(Ev::Tick);
}

fn works(told: &[chat::Event]) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Working { .. } | chat::Event::Started))
}

#[test]
fn a_turn_that_opencode_2_begins_by_itself_is_work_with_a_stop_and_ends_when_the_agent_is_quiet() {
    let mut talk = at_rest("2.4.4");
    begins_a_turn_of_its_own(&mut talk);
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Started)), "the Thread says that a turn is at work: {told:?}");
    assert!(works(&told), "{told:?}");
    assert!(talk.told.iter().any(|told| told.state == Some(AgentState::Working)), "the rail hears that the agent works: {:?}", talk.told);
    assert!(talk.engine.in_own_turn());
    assert!(dones(&told).is_empty(), "the turn is not over because it began: {told:?}");

    // A few seconds of thought are no end of it.
    pass(&mut talk, Duration::from_secs(5));
    assert!(dones(&talk.heard()).is_empty(), "the turn goes on while the agent is only slow");

    // Nothing for the quiet that it takes: the turn is over, as the turns of a prompt are, with its footer and what the rail is told.
    pass(&mut talk, Duration::from_secs(8));
    let told = talk.heard();
    assert_eq!(dones(&told), [(chat::How::Fine, "done".to_string())], "{told:?}");
    assert!(!talk.engine.in_own_turn());
    let last = talk.told.last().expect("the rail was told");
    assert_eq!(last.state, Some(AgentState::Done));
    assert!(last.message.as_deref().is_some_and(|said| said.contains("subagent has completed")), "{last:?}");
    assert_eq!(prompts_sent(&talk), Vec::<String>::new(), "no prompt was sent for a turn that nobody asked for");
}

#[test]
fn a_usage_update_shortens_the_wait_for_the_end_of_a_turn_of_its_own_and_more_words_take_it_back() {
    let mut talk = at_rest("2.4.4");
    begins_a_turn_of_its_own(&mut talk);
    talk.heard();
    talk.update(usage());
    pass(&mut talk, Duration::from_millis(500));
    assert!(dones(&talk.heard()).is_empty(), "a moment is given for what comes after it");
    // The agent goes on: the wait begins again.
    talk.update(words(" And one more thing."));
    pass(&mut talk, Duration::from_secs(2));
    assert!(dones(&talk.heard()).is_empty(), "it said more after the usage: it was not done");
    talk.update(usage());
    pass(&mut talk, Duration::from_secs(2));
    assert_eq!(dones(&talk.heard()).len(), 1);
}

#[test]
fn a_call_that_is_open_or_a_question_that_waits_keeps_a_turn_of_its_own_open() {
    let mut talk = at_rest("2.4.4");
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "call_1", "title": "shell", "kind": "execute", "status": "pending"}));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "call_1", "title": "sleep 120", "kind": "execute", "status": "in_progress", "rawInput": {"command": "sleep 120"}}));
    talk.heard();
    // The command runs for longer than the quiet: the agent says nothing meanwhile, and the turn is at work.
    pass(&mut talk, Duration::from_secs(60));
    assert!(dones(&talk.heard()).is_empty(), "a call that has not ended is waited for");
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "call_1", "status": "completed"}));
    pass(&mut talk, Duration::from_secs(13));
    assert_eq!(dones(&talk.heard()).len(), 1, "and the turn is over a quiet after the call ended");
}

#[test]
fn a_message_said_during_a_turn_of_its_own_waits_and_goes_when_it_is_over() {
    let mut talk = at_rest("2.4.4");
    begins_a_turn_of_its_own(&mut talk);
    talk.heard();
    talk.says(chat::Input::Say { text: "also check Cargo.toml".into(), files: vec![] });
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::User { text, queued: true, .. } if text == "also check Cargo.toml")),
        "the message is told as waiting, as behind any turn: {told:?}"
    );
    assert_eq!(prompts_sent(&talk), Vec::<String>::new(), "the agent is not asked while it is at work: it would refuse");
    assert_eq!(talk.engine.waiting(), ["also check Cargo.toml"]);

    pass(&mut talk, Duration::from_secs(13));
    assert_eq!(prompts_sent(&talk), ["also check Cargo.toml"], "it goes as the next turn when the agent's own is over");
}

#[test]
fn send_now_in_a_turn_of_its_own_puts_the_message_into_it_by_the_steering_of_the_agent() {
    let mut talk = at_rest("2.4.4");
    begins_a_turn_of_its_own(&mut talk);
    talk.says(chat::Input::Say { text: "also check Cargo.toml".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 0, text: "also check Cargo.toml".into() });
    let steering: Vec<&Value> = talk.sent.iter().filter(|line| line["method"] == "_session/steering").collect();
    assert_eq!(steering.len(), 1, "{:?}", talk.sent_methods());
    assert_eq!(steering[0]["params"]["prompt"], json!([{"type": "text", "text": "also check Cargo.toml"}]));
    assert_eq!(cancels(&talk), 0, "the turn is not stopped for it");
    let id = steering[0]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"outcome": "injected"}}));
    let mut log = chat::ChatLog::default();
    log_of(talk.heard(), &mut log);
    assert!(users_in(&log, true).is_empty(), "it is in the turn now, and waits for nothing");
    assert_eq!(prompts_sent(&talk), Vec::<String>::new());
}

#[test]
fn a_stop_in_a_turn_of_its_own_asks_the_agent_to_cancel_and_ends_it_when_the_agent_has_wound_up() {
    let mut talk = at_rest("2.4.4");
    begins_a_turn_of_its_own(&mut talk);
    talk.heard();
    talk.says(chat::Input::Cancel);
    assert_eq!(cancels(&talk), 1, "{:?}", talk.sent_methods());
    let told = talk.heard();
    assert!(dones(&told).is_empty(), "it ends when the agent has said its last, not when the button is pressed: {told:?}");
    // The agent winds up: what it says meanwhile is not cut off, and a moment after the last word the turn is stopped.
    talk.update(words(" (stopped)"));
    pass(&mut talk, Duration::from_millis(500));
    assert!(dones(&talk.heard()).is_empty());
    pass(&mut talk, Duration::from_secs(2));
    let told = talk.heard();
    assert_eq!(dones(&told).len(), 1, "{told:?}");
    assert_eq!(dones(&told)[0].0, chat::How::Stopped, "{told:?}");
    assert!(!talk.engine.in_own_turn());
}

#[test]
fn an_agent_that_says_nothing_after_a_stop_is_not_waited_for_longer_than_a_few_seconds() {
    let mut talk = at_rest("2.4.4");
    begins_a_turn_of_its_own(&mut talk);
    talk.says(chat::Input::Cancel);
    talk.heard();
    // It goes on saying things for a while, which keeps the quiet from coming; the Stop still ends in a few seconds.
    for _ in 0..4 {
        talk.update(thought("still thinking"));
        pass(&mut talk, Duration::from_secs(1));
    }
    pass(&mut talk, Duration::from_secs(3));
    assert_eq!(dones(&talk.heard()).len(), 1);
}

#[test]
fn a_helper_that_works_under_the_main_agent_does_not_begin_a_turn_of_it() {
    let mut talk = at_rest("2.4.4");
    // The steps of a helper come on the main agent's session, marked with the helper's own (`opencode/child-session`): the helper is at work and the main agent may not be.
    let mut step = thought("Read the first line of notes.txt.");
    step["_meta"] = json!({"opencode/child-session": {"id": "ses_dbed34b32ffe43XSRhZgcHluc6", "parentID": "s1", "depth": 1}});
    talk.update(step);
    assert!(!talk.engine.in_own_turn());
    assert!(!works(&talk.heard()));
}

#[test]
fn an_opencode_of_the_1_line_does_not_begin_turns_by_itself_and_what_it_says_late_is_shown_as_it_was() {
    let mut talk = at_rest("1.19.6");
    begins_a_turn_of_its_own(&mut talk);
    let told = talk.heard();
    assert!(!talk.engine.in_own_turn());
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Started)), "{told:?}");
    pass(&mut talk, Duration::from_secs(30));
    assert!(dones(&talk.heard()).is_empty());
}

#[test]
fn a_message_that_opencode_2_refuses_for_a_turn_of_its_own_is_sent_again_until_it_is_taken_and_shows_no_red_card() {
    let mut talk = at_rest("2.4.4");
    // The turn of its own began a moment ago and has said nothing yet: the Thread is at rest, and the message goes as a prompt.
    talk.says(chat::Input::Say { text: "and the tests?".into(), files: vec![] });
    assert_eq!(prompts_sent(&talk), ["and the tests?"]);
    talk.heard();
    let first = last_prompt(&talk);
    talk.hears(refused(first));
    let told = talk.heard();
    assert!(dones(&told).is_empty(), "no end and no failure: {told:?}");
    assert!(notes(&told).iter().all(|(_, bad)| !bad), "no red note: {told:?}");

    // The agent's own turn goes on, and the message is tried again by itself, quietly, each second.
    talk.update(thought("The report of the helper came."));
    pass(&mut talk, Duration::from_secs(1));
    assert_eq!(prompts_sent(&talk), ["and the tests?", "and the tests?"], "{:?}", talk.sent_methods());
    let second = last_prompt(&talk);
    talk.hears(refused(second));
    assert!(dones(&talk.heard()).is_empty());
    pass(&mut talk, Duration::from_secs(1));
    assert_eq!(prompts_sent(&talk).len(), 3);

    // The turn of its own is over: the message is taken, and answered as any is.
    let third = last_prompt(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": third, "result": {"stopReason": "end_turn"}}));
    let told = talk.heard();
    assert_eq!(dones(&told), [(chat::How::Fine, "done".to_string())], "{told:?}");
    assert!(notes(&told).iter().all(|(_, bad)| !bad), "{told:?}");
}

/// What the model says after its turn has ended: OpenCode 2 starts a helper in the background and the model says so (`Launched one helper to count the files; I'll report the number
/// when it finishes`, a real 2.4.5 on 2026-12-05), and the number comes later, in one run inside the same turn and in another after the turn's end. After the end it is the words of a
/// turn of the agent's own, and the Thread shows them as it shows the first ones, with the turn at work and then over.
#[test]
fn the_number_that_a_helper_reports_after_the_turn_of_the_prompt_has_ended_is_said_in_the_thread() {
    let mut talk = Talk::new(Options { command: vec!["opencode".into(), "acp".into()], prompt: Some("Count the files with a helper.".into()), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": hello("2.4.5")}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    assert_eq!(prompts_sent(&talk), ["Count the files with a helper."]);
    talk.update(words("Launched one helper to count the files; I'll report the number when it finishes."));
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    let told = talk.heard();
    assert_eq!(dones(&told).len(), 1, "the turn of the prompt is over: {told:?}");

    // The helper ends and the model says the number: no prompt is open.
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "messageId": "msg_late", "content": {"type": "text", "text": "The helper counted 12 files."}}));
    let late = talk.heard();
    assert!(late.iter().any(|event| matches!(event, chat::Event::Started)), "the Thread says that the agent is at work again: {late:?}");
    let said: String = late
        .iter()
        .filter_map(|event| match event {
            chat::Event::Said { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(said.contains("The helper counted 12 files."), "the number is in the Thread: {late:?}");
    assert_eq!(prompts_sent(&talk).len(), 1, "no prompt was sent for it");

    pass(&mut talk, Duration::from_secs(13));
    let over = talk.heard();
    assert_eq!(dones(&over), [(chat::How::Fine, "done".to_string())], "and that turn ends as the others do: {over:?}");
}
