//! A prompt that is answered with the error `-32800` after a Stop ends as the turn that was stopped, and not as a failure (b3297). ACP lets an agent that was asked to stop answer the
//! request that it was asked to stop with that error (the schema's own words: "Error response with code `-32800` (Cancelled)") as well as with a result that says `cancelled`, and
//! some agents do. The person stopped the turn; a red footer that says the agent failed, with the words of the wire in it, is not what happened. The same error with no Stop to
//! answer is an error that the agent made, and is told as one. No agent runs: the test is the agent and answers the way that one does.

use super::steer_claude::log_of;
use super::*;

/// The lines of the log that end a turn, as `ChatLog::describe` words them.
fn footers(log: &chat::ChatLog) -> Vec<String> {
    log.describe().into_iter().filter(|line| line.starts_with("footer")).collect()
}

/// The agent answers the prompt it was sent last with the error that ACP has for a request that was cancelled.
fn answers_cancelled(talk: &mut Talk) {
    let prompt = talk.sent.iter().rev().find(|line| line["method"] == "session/prompt").and_then(|line| line["id"].as_u64()).expect("a prompt went");
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "error": {"code": -32800, "message": "Request cancelled"}}));
}

#[test]
fn a_prompt_answered_with_the_error_for_a_cancelled_request_ends_stopped_after_a_stop_and_failed_without_one() {
    // After a Stop: the turn ends as the one that the person stopped, once, with the words that a stopped turn has.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    let mut log = chat::ChatLog::default();
    log_of(talk.heard(), &mut log);
    talk.says(chat::Input::Cancel);
    answers_cancelled(&mut talk);
    log_of(talk.heard(), &mut log);
    let ends = footers(&log);
    assert_eq!(ends.len(), 1, "the turn ends once: {:?}", log.describe());
    assert!(ends[0].starts_with("footer stopped: cancelled"), "a turn that the person stopped is not a failure: {ends:?}");
    assert!(!log.describe().iter().any(|line| line.contains("it failed")), "{:?}", log.describe());

    // With no Stop to answer, the same error is a failure, as it was.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    let mut log = chat::ChatLog::default();
    log_of(talk.heard(), &mut log);
    answers_cancelled(&mut talk);
    log_of(talk.heard(), &mut log);
    let ends = footers(&log);
    assert_eq!(ends.len(), 1, "the turn ends once: {:?}", log.describe());
    assert!(ends[0].starts_with("footer failed"), "an error with no Stop to answer is a failure: {ends:?}");
}
