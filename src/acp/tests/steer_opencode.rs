//! OpenCode 2 takes a message INTO the turn that runs.
//!
//! OpenCode 2.2.7 (PR #54394; `service.ts` and `turn.ts` of its `packages/cli/src/acp`, read in the source: no wire of it is recorded here) says in `initialize`, at
//! the top of its answer, `_meta.steering.supported`, as Claude Code's adapter does (`steer_claude.rs`), and has the same request, `_session/steering`, with a
//! `sessionId` and a `prompt`: the blocks that a `session/prompt` of the message would carry. With a turn at work it answers `injected`; with none, `promptRequired`
//! with the reason `noRunningTurn`, and it needs no opt-in to say that, so the request is those two keys and nothing else (Claude's adapter wants
//! `_meta.steering.idleBehavior` besides). OpenCode 1.19.0 says nothing of steering, and the engine asks only an agent that said it takes a message into the turn,
//! so that version is asked to stop and the message is sent after, as it always was (`turns.rs`, the test of `OpenCode 0.3`). No real agent runs here.

use super::steer_claude::{cancels, log_of, notes_of, steers, users_in};
use super::*;

/// What `initialize` answers: the fact is a sibling of `agentCapabilities`, and only a version that has the request says it.
fn hello(version: &str, says_it_steers: bool) -> Value {
    let mut result = json!({
        "protocolVersion": 1,
        "agentCapabilities": {"promptCapabilities": {"image": true, "embeddedContext": true}, "loadSession": true},
        "agentInfo": {"name": "OpenCode", "version": version},
        "authMethods": [],
    });
    if says_it_steers {
        result["_meta"] = json!({"steering": {"supported": true}});
    }
    result
}

/// A Thread with OpenCode that was begun and said `first`: the turn is at work.
fn at_work(version: &str, says_it_steers: bool) -> Talk {
    let mut talk = Talk::new(Options { command: vec!["opencode".into(), "acp".into()], prompt: Some("first".into()), ..chatty() });
    talk.ev(Ev::Start);
    assert_eq!(talk.sent[0]["method"], "initialize");
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": hello(version, says_it_steers)}));
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    assert_eq!(prompts_sent(&talk), ["first"]);
    talk
}

/// What a window of the Thread has of the agent: its name, as `Hello` says it.
fn greeted(log: &mut chat::ChatLog) {
    log.apply(chat::Event::Hello { who: "OpenCode".into(), cwd: "/work/project".into(), ready: true, session: Some("s1".into()) });
}

/// The keys of an object, in order: what a request carries, with no value in it.
fn keys(value: &Value) -> Vec<String> {
    let mut keys: Vec<String> = value.as_object().map(|map| map.keys().cloned().collect()).unwrap_or_default();
    keys.sort();
    keys
}

fn turn_ends(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}})
}

fn no_turn_was_at_work(id: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {"outcome": "promptRequired", "reason": "noRunningTurn"}})
}

#[test]
fn send_now_puts_the_message_into_the_turn_of_an_opencode_that_says_it_takes_it_and_asks_with_the_session_and_the_prompt_only() {
    let mut talk = at_work("2.2.7", true);
    let mut log = chat::ChatLog::default();
    // The window is told that this agent takes a message into the turn, so the tip of Send now no longer says that it starts a new one.
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::TakesInTurn { can: true })), "{told:?}");
    log_of(told, &mut log);
    greeted(&mut log);
    assert_eq!(log.send_now_tip(), None);

    // Two messages wait behind the turn, and Send now is pressed on the second.
    talk.says(chat::Input::Say { text: "later".into(), files: vec![] });
    talk.says(chat::Input::Say { text: "also check Cargo.toml".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 1, text: "also check Cargo.toml".into() });
    log_of(talk.heard(), &mut log);

    // The agent is asked to take it into the turn: no `session/cancel`, which would end the turn, and a request of the two keys that OpenCode reads.
    assert_eq!(cancels(&talk), 0, "{:?}", talk.sent_methods());
    let sent = steers(&talk);
    assert_eq!(sent.len(), 1, "{:?}", talk.sent_methods());
    assert_eq!(sent[0]["method"], "_session/steering");
    assert_eq!(keys(&sent[0]["params"]), ["prompt", "sessionId"], "no `_meta`: OpenCode needs no opt-in to say that no turn is at work");
    assert_eq!(sent[0]["params"]["sessionId"], "s1");
    assert_eq!(sent[0]["params"]["prompt"], json!([{"type": "text", "text": "also check Cargo.toml"}]));

    // `injected`: the message is in the turn, which goes on. It left the strip and is told as begun, once, and no prompt is sent for it.
    talk.hears(json!({"jsonrpc": "2.0", "id": sent[0]["id"], "result": {"outcome": "injected"}}));
    let told = talk.heard();
    assert!(notes_of(&told).is_empty(), "a message that was taken is no fault: {told:?}");
    log_of(told, &mut log);
    assert_eq!(talk.engine.waiting(), ["later"]);
    assert_eq!(users_in(&log, true), ["later"]);
    assert_eq!(users_in(&log, false), ["first", "also check Cargo.toml"]);
    // The turn's one `session/prompt` is answered once, and only the message that waited begins the next turn.
    talk.hears(turn_ends(3));
    assert_eq!(prompts_sent(&talk), ["first", "later"]);
    assert_eq!(cancels(&talk), 0);
}

#[test]
fn an_opencode_that_does_not_say_it_takes_a_message_into_the_turn_is_still_asked_to_stop_and_the_message_is_sent_after() {
    // 1.19.0 says nothing of steering: the card has the request, and the engine does not ask an agent that did not say it takes one.
    let mut talk = at_work("1.19.0", false);
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::TakesInTurn { .. })), "an agent that says nothing is told as saying nothing: {told:?}");
    let mut log = chat::ChatLog::default();
    log_of(told, &mut log);
    greeted(&mut log);
    assert_eq!(log.send_now_tip(), Some(crate::vendors::SEND_NOW_NEW_TURN_TIP), "the honest line stays for this version");

    talk.says(chat::Input::Say { text: "queued".into(), files: vec![] });
    talk.heard();
    talk.says(chat::Input::SendNow { at: 0, text: "queued".into() });
    assert_eq!(cancels(&talk), 1, "it is asked to stop, as it was: {:?}", talk.sent_methods());
    assert!(steers(&talk).is_empty(), "{:?}", talk.sent_methods());
    assert_eq!(talk.engine.waiting(), ["queued"], "the message waits for the end of the turn");
    // And the message goes after the stop, as a turn of its own.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    assert_eq!(prompts_sent(&talk), ["first", "queued"]);
}

#[test]
fn a_steer_that_opencode_answers_with_no_turn_at_work_gives_the_message_back_quietly_whichever_answer_comes_first() {
    // The steer's answer is read first: the turn is still the engine's, the message is first in the strip again, and the turn's end begins it.
    let mut talk = at_work("2.2.7", true);
    talk.says(chat::Input::Say { text: "one more thing".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 0, text: "one more thing".into() });
    let id = steers(&talk)[0]["id"].clone();
    talk.heard();
    talk.hears(no_turn_was_at_work(id));
    let told = talk.heard();
    assert!(notes_of(&told).is_empty(), "the turn ended by itself, which is no fault of the person's or the agent's: {told:?}");
    assert_eq!(talk.engine.waiting(), ["one more thing"], "back at the front of the strip, waiting");
    assert_eq!(prompts_sent(&talk), ["first"]);
    talk.hears(turn_ends(3));
    assert_eq!(prompts_sent(&talk), ["first", "one more thing"]);

    // The turn's answer is read first: the message is the next turn at once, and the answer of the steer that comes behind it does not send it again.
    let mut talk = at_work("2.2.7", true);
    talk.says(chat::Input::Say { text: "one more thing".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 0, text: "one more thing".into() });
    let id = steers(&talk)[0]["id"].clone();
    talk.heard();
    talk.hears(turn_ends(3));
    assert_eq!(prompts_sent(&talk), ["first", "one more thing"]);
    talk.hears(no_turn_was_at_work(id));
    assert_eq!(prompts_sent(&talk), ["first", "one more thing"], "never twice");
    assert!(notes_of(&talk.heard()).is_empty());
    assert!(talk.engine.waiting().is_empty());
}

#[test]
fn the_card_of_opencode_makes_the_request_of_the_session_and_the_prompt_and_a_blank_one_is_never_made() {
    let blocks = json!([{"type": "text", "text": "x"}]);
    let card = crate::vendors::VendorId::OpenCode.spec().acp_quirks;
    let (method, params) = card.steer_into_turn_request("s1", &blocks).expect("the request");
    assert_eq!(method, "_session/steering");
    assert_eq!(params, json!({"sessionId": "s1", "prompt": blocks}));
    assert!(card.steer_into_turn_request("", &blocks).is_none(), "no session");
    assert!(card.steer_into_turn_request("  ", &blocks).is_none(), "a blank session");
    assert!(card.steer_into_turn_request("s1", &json!([])).is_none(), "nothing to say");
    assert!(card.steer_into_turn_request("s1", &json!("words")).is_none(), "a prompt that is no list");
}

/// The shell command of a turn, as 2.4.4 tells it (its recording `v2_2.4.4_steering`: the call is `pending` with the title `shell`, then `in_progress` with the command as its title).
fn command_runs(talk: &mut Talk, command: &str) {
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "call_1", "name": "shell", "title": "shell", "kind": "execute", "status": "pending"}));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "call_1", "title": command, "kind": "execute", "status": "in_progress", "rawInput": {"command": command}}));
    talk.heard();
}

/// A real OpenCode 2 reads a message that is taken into the turn at its next step: its own recording of 2.4.4 answers `injected` at 5 s and acts on the message after a `sleep 12`,
/// and a real 2.4.5 with a command of 91 seconds did not say the word it was asked for in a minute (the gate's cell `sendnow`). While a shell command runs, Send now stops the turn and
/// sends the message at once, as it does for an agent that cannot be steered, whatever the agent said of steering.
#[test]
fn send_now_while_a_shell_command_runs_stops_the_turn_of_an_opencode_that_takes_a_message_in_and_sends_it_after() {
    let mut talk = at_work("2.4.5", true);
    command_runs(&mut talk, "sleep 91");
    talk.says(chat::Input::Say { text: "Say BETA right now.".into(), files: vec![] });
    talk.heard();
    talk.says(chat::Input::SendNow { at: 0, text: "Say BETA right now.".into() });
    assert_eq!(cancels(&talk), 1, "the turn is asked to stop: {:?}", talk.sent_methods());
    assert!(steers(&talk).is_empty(), "no steer sits behind a command that runs: {:?}", talk.sent_methods());
    assert_eq!(talk.engine.waiting(), ["Say BETA right now."], "the message waits for the stop");
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    assert_eq!(prompts_sent(&talk), ["first", "Say BETA right now."], "and goes as a turn of its own the moment the turn is over");
}

/// Command and Return in the field (`Say`, and at once `Send now` of the message that was just said) steers nothing either while a command runs.
#[test]
fn a_message_said_while_a_command_runs_and_sent_now_in_the_same_press_stops_the_turn_too() {
    let mut talk = at_work("2.4.5", true);
    command_runs(&mut talk, "sleep 91");
    talk.says(chat::Input::Say { text: "Say BETA right now.".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 0, text: "Say BETA right now.".into() });
    assert_eq!(cancels(&talk), 1, "{:?}", talk.sent_methods());
    assert!(steers(&talk).is_empty(), "{:?}", talk.sent_methods());
}

/// Once the command is over (the call ended) the message is read at the next step, which is now: the steer is as it was.
#[test]
fn a_command_that_has_ended_no_longer_holds_a_steer_back() {
    let mut talk = at_work("2.4.5", true);
    command_runs(&mut talk, "sleep 91");
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "call_1", "status": "completed"}));
    talk.heard();
    talk.says(chat::Input::Say { text: "Say BETA right now.".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 0, text: "Say BETA right now.".into() });
    assert_eq!(cancels(&talk), 0, "{:?}", talk.sent_methods());
    assert_eq!(steers(&talk).len(), 1, "{:?}", talk.sent_methods());
}

/// A command that waits to be allowed (`pending`) has not run, so there is nothing for a steer to sit behind.
#[test]
fn a_command_that_waits_to_be_allowed_does_not_hold_a_steer_back() {
    let mut talk = at_work("2.4.5", true);
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "call_1", "name": "shell", "title": "shell", "kind": "execute", "status": "pending"}));
    talk.heard();
    talk.says(chat::Input::Say { text: "Say BETA right now.".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 0, text: "Say BETA right now.".into() });
    assert_eq!(cancels(&talk), 0, "{:?}", talk.sent_methods());
    assert_eq!(steers(&talk).len(), 1, "{:?}", talk.sent_methods());
}
