//! A Stop that answers a request which waits for the person (a permission) with `cancelled` ends the turn as stopped, even for an agent that ends its turn as one that went well after
//! it: what such an agent says after the cancelled request is no answer, and what the pane tells its Manager is the stop, not a finish. A Stop that cancelled nothing leaves an agent's
//! `end_turn` as the agent said it.

use super::steer_claude::log_of;
use super::*;

/// The lines of the log that end a turn, as `ChatLog::describe` words them.
fn footers(log: &chat::ChatLog) -> Vec<String> {
    log.describe().into_iter().filter(|line| line.starts_with("footer")).collect()
}

/// The agent ends the turn of the last prompt as one that went well.
fn ends_well(talk: &mut Talk) {
    let prompt = talk.sent.iter().rev().find(|line| line["method"] == "session/prompt").and_then(|line| line["id"].as_u64()).expect("a prompt went");
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": {"stopReason": "end_turn"}}));
}

#[test]
fn an_agent_that_ends_its_turn_well_after_a_stop_cancelled_its_request_was_stopped_and_its_words_are_no_answer() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.update(call("t1", "Long", "execute", "in_progress"));
    talk.hears(permission_request(42, "t1", &ALLOW_OR_NOT));
    talk.says(chat::Input::Cancel);
    talk.update(said("Answers: cancelled."));
    ends_well(&mut talk);
    let mut log = chat::ChatLog::default();
    log_of(talk.heard(), &mut log);
    let ends = footers(&log);
    assert_eq!(ends.len(), 1, "the turn ends once: {:?}", log.describe());
    assert!(ends[0].starts_with("footer stopped"), "a turn that the person stopped is not worded fine: {ends:?}");
    let last = talk.told.last().expect("the pane's state was told");
    assert_eq!((last.state, last.message.as_deref()), (Some(AgentState::Done), Some("Cancelled")), "what the Manager reads is the stop, not the agent's words after it");
}

#[test]
fn a_stop_that_cancelled_no_request_leaves_the_end_of_the_agents_turn_as_it_said_it() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.update(call("t1", "Long", "execute", "in_progress"));
    talk.says(chat::Input::Cancel);
    talk.update(said("The build had already finished."));
    ends_well(&mut talk);
    let mut log = chat::ChatLog::default();
    log_of(talk.heard(), &mut log);
    let ends = footers(&log);
    assert_eq!(ends.len(), 1, "the turn ends once: {:?}", log.describe());
    assert!(!ends[0].starts_with("footer stopped"), "an agent that ended its turn well with nothing cancelled is not worded as stopped: {ends:?}");
    let last = talk.told.last().expect("the pane's state was told");
    assert_eq!(last.message.as_deref(), Some("The build had already finished."));
}
