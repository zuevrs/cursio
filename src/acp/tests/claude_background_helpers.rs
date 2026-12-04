//! A helper of Claude Code that goes on in the background after the turn's answer. Its adapter holds the prompt open until the model's follow-up to the helper's end when the client
//! does not name `backgroundSubagents` (the Thread said Working for a minute with the answer already given: 58 s of the prompt held, against 5.6 s with the name, seen with 0.113.0), and
//! with the name it answers the prompt at the turn's result: the helper's rows come after it, each stamped with the call that began the helper, and so do the words that the model says when
//! the helper has ended, which no prompt asked for and nothing says began or ended. The shapes are those of the adapter's own notes; no agent runs here.

use super::async_tasks::{begin, claude_spawn, state};
use super::*;
use crate::acp::plan::AgentStatus;

const ADAPTER: &str = "claude-agent-acp";

/// A Claude Code Thread that is up with nothing at work; `listed` is what the adapter says it has in `initialize` (`_meta.jetbrains.air.capabilities`).
fn up(listed: &[&str]) -> Talk {
    let mut talk = Talk::new(Options { command: vec![ADAPTER.into()], ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": ADAPTER, "version": "0.113.0"},
        "agentCapabilities": {"loadSession": true},
        "authMethods": [],
        "_meta": {"jetbrains": {"air": {"version": 1, "capabilities": listed}}, "steering": {"supported": true}},
    }}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    talk
}

/// What the adapter says with the name listed.
const WITH_THE_NAME: [&str; 3] = ["sessionFailure", "asyncTasks", "backgroundSubagents"];

fn works(told: &[chat::Event]) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Working { .. } | chat::Event::Started))
}

/// The last state that the rail was told.
fn rail_state(talk: &Talk) -> Option<AgentState> {
    talk.told.iter().rev().find_map(|told| told.state)
}

/// The turn of the person: a helper is begun in the background (its launch call ends at once, and the adapter says the helper's shell as a task), the model says that it
/// started, and the prompt is answered at that result.
fn answered_while_the_helper_goes_on(talk: &mut Talk) {
    begin(talk, "start a helper that counts the lines");
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "task1", "title": "Count the lines", "kind": "other", "status": "in_progress",
        "_meta": {"claudeCode": {"toolName": "Agent"}},
    }));
    talk.update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "task1", "status": "completed",
        "content": [{"type": "content", "content": {"type": "text", "text": "Async agent launched successfully."}}],
        "_meta": {"claudeCode": {"toolName": "Agent"}},
    }));
    talk.update(claude_spawn("shell1", "shell_call", "wc -l src/*"));
    talk.update(said("STARTED"));
    let id = talk.sent.iter().rev().find(|value| value["method"] == "session/prompt").and_then(|value| value["id"].as_u64()).expect("a prompt was sent");
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
}

/// A step of the helper, as the adapter stamps it: with the call that began the helper.
fn helper_step(update: Value) -> Value {
    let mut update = update;
    update["_meta"] = json!({"claudeCode": {"toolName": "Bash", "parentToolUseId": "task1"}});
    update
}

#[test]
fn a_prompt_that_is_answered_while_a_helper_goes_on_leaves_the_thread_at_rest_and_the_helper_s_rows_are_no_turn() {
    let mut talk = up(&WITH_THE_NAME);
    answered_while_the_helper_goes_on(&mut talk);
    let told = talk.heard();
    assert_eq!(dones(&told).len(), 1, "the turn is over at the answer, with the helper still at work: {told:?}");
    assert_eq!(rail_state(&talk), Some(AgentState::Done), "the rail hears the end");
    let heard_before = talk.told.len();

    // The helper's rows come after the answer, each stamped with the call that began the helper: they are rows, and no turn of the agent's.
    talk.update(helper_step(call("h1", "wc -l src/*", "execute", "in_progress")));
    talk.update(helper_step(json!({"sessionUpdate": "tool_call_update", "toolCallId": "h1", "status": "completed"})));
    let told = talk.heard();
    assert!(!works(&told), "a helper's step does not make the Thread work: {told:?}");
    assert!(!talk.engine.in_own_turn());
    assert!(told.iter().any(|event| matches!(event, chat::Event::ToolBegan { id, .. } if id == "h1")), "the row is shown: {told:?}");
    assert!(talk.told[heard_before..].iter().all(|told| told.state != Some(AgentState::Working)), "the rail is not told that the agent works: {:?}", &talk.told[heard_before..]);

    // The helper's shell ends later: its row of the roster ends, and nothing is at work in the Thread.
    talk.update(state("shell1", "completed", None));
    let told = talk.heard();
    let shell = told.iter().rev().find_map(|event| match event {
        chat::Event::Subagents { items } => items.iter().find(|sub| sub.id == "shell1").map(|sub| sub.status),
        _ => None,
    });
    assert_eq!(shell, Some(AgentStatus::Completed), "{told:?}");
    assert!(!works(&told) && !talk.engine.in_own_turn());
}

#[test]
fn the_words_that_the_model_says_when_the_helper_has_ended_are_a_turn_of_the_agent_s_own_that_ends_when_it_is_quiet() {
    let mut talk = up(&WITH_THE_NAME);
    answered_while_the_helper_goes_on(&mut talk);
    talk.heard();
    talk.update(helper_step(call("h1", "wc -l src/*", "execute", "in_progress")));
    talk.update(helper_step(json!({"sessionUpdate": "tool_call_update", "toolCallId": "h1", "status": "completed"})));
    talk.update(state("shell1", "completed", None));
    talk.heard();

    // The follow-up has no prompt: the first word of the model begins a turn, with the Thread's Working and its Stop.
    talk.update(said("The helper is done: src has 100 lines."));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Started)), "the Thread is told that the agent works: {told:?}");
    assert!(talk.engine.in_own_turn());
    assert_eq!(rail_state(&talk), Some(AgentState::Working), "the rail hears it");
    assert_eq!(prompts_sent(&talk).len(), 1, "no prompt was sent for it");

    // A step of another helper that comes meanwhile does not keep it open: only the agent's own words and calls do.
    talk.later(Duration::from_secs(8));
    talk.update(helper_step(call("h2", "ls", "execute", "completed")));
    talk.later(Duration::from_secs(5));
    talk.ev(Ev::Tick);
    let told = talk.heard();
    assert_eq!(dones(&told).len(), 1, "the quiet of the agent ends the turn: {told:?}");
    assert!(!talk.engine.in_own_turn());
    assert_eq!(rail_state(&talk), Some(AgentState::Done));
}

#[test]
fn an_adapter_that_does_not_list_the_name_has_no_turn_of_its_own_and_late_words_are_what_they_were() {
    let mut talk = up(&["sessionFailure", "asyncTasks"]);
    answered_while_the_helper_goes_on(&mut talk);
    talk.heard();
    talk.update(said("A word that nobody asked for."));
    let told = talk.heard();
    assert!(!works(&told) && !talk.engine.in_own_turn(), "{told:?}");
}

#[test]
fn the_card_names_the_extension_to_its_adapter_and_follows_the_turns_only_of_one_that_lists_it() {
    let card = crate::vendors::VendorId::Claude.spec();
    assert!(card.air.contains(&"backgroundSubagents"), "{:?}", card.air);
    let says = |names: &[&str]| json!({"_meta": {"jetbrains": {"air": {"version": 1, "capabilities": names}}}});
    assert!(card.acp_quirks.starts_own_turns(&says(&["asyncTasks", "backgroundSubagents"])));
    assert!(!card.acp_quirks.starts_own_turns(&says(&["asyncTasks"])));
    assert!(!card.acp_quirks.starts_own_turns(&json!({})), "an adapter that says nothing of the extensions");
    assert!(!card.acp_quirks.starts_own_turns(&json!({"_meta": {"jetbrains": {"air": {"capabilities": "backgroundSubagents"}}}})), "a list that is not one");
}
