//! The words that omp says when a helper of its has ended. In a real check of 2026-12-08 (omp, a helper that runs `sleep 40`) the parent's turn was told Done at 49.5 s, and the helper's words, `HELPERDONE`,
//! came at 102 s as plain text: no Working, no Stop, no second Done, so the Thread showed text under a Done and the rail never heard that omp was at work again. omp hands the words of a helper that
//! ended back to its model as a run of its own, which comes with no prompt of ours open; the bridge tells it as the words of the session, and the engine took them for no turn at all, as it
//! did for OpenCode 2 before its card said it begins turns itself. omp over rpc is now followed as the others are (`own_turn`): the first word, thought or call with no turn open is the beginning of
//! one, and it is over when omp has been quiet for a while. A helper's progress and the late end of a call are not words of the model, and begin nothing. The frames are typed from what the wires
//! said; no real agent runs here.

use super::dialect_helpers::{ends_turn, say};
use super::*;

fn words(text: &str) -> Value {
    json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}})
}

/// A Thread of omp over rpc that is up in its session and has nothing to do.
fn at_rest() -> Talk {
    omp_thread()
}

/// Lets `by` pass, and the engine is ticked once.
fn pass(talk: &mut Talk, by: Duration) {
    talk.later(by);
    talk.ev(Ev::Tick);
}

fn started(told: &[chat::Event]) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Started))
}

/// What the Thread said as the agent's words, as the window would join it.
fn said(told: &[chat::Event]) -> String {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Said { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// The call of omp's `task` tool that starts a helper, as the bridge tells it.
fn the_task_call() -> Value {
    json!({
        "sessionUpdate": "tool_call", "toolCallId": "call-task-1", "title": "Task (explore): 1 task", "kind": "other", "status": "in_progress",
        "rawInput": {"agent": "explore", "tasks": [{"id": "Sleeper", "description": "Run sleep 40", "assignment": "Run the shell command `sleep 40`, then answer HELPERDONE."}]},
    })
}

/// The end of that call: omp's `task` tool answers when its helpers are done with their work or, where they go on, at once.
fn the_task_call_ends() -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": "call-task-1", "status": "completed", "rawOutput": {"content": [{"type": "text", "text": "1/1 succeeded"}]}})
}

/// What the bridge tells of the helper while it runs.
fn the_helper_runs() -> Value {
    json!({
        "sessionUpdate": "subagent_progress", "toolCallId": "call-task-1",
        "progress": [{"id": "Sleeper", "index": 0, "agent": "explore", "agentSource": "bundled", "status": "running", "task": "Sleeper", "description": "Run sleep 40", "currentTool": "bash", "toolCount": 1, "tokens": 900, "durationMs": 40_000}],
    })
}

#[test]
fn the_words_omp_says_when_a_helper_has_ended_are_a_turn_of_the_threads_own_with_working_and_a_second_done() {
    let mut talk = at_rest();
    say(&mut talk, "Start a helper that runs `sleep 40`, do not wait for it, and say STARTED.");
    talk.update(the_task_call());
    talk.update(the_task_call_ends());
    talk.update(words("STARTED"));
    ends_turn(&mut talk, "end_turn");
    let told = talk.heard();
    assert_eq!(dones(&told).len(), 1, "the turn that the person's message opened is over: {told:?}");
    assert!(!talk.engine.in_own_turn());

    // The helper goes on, and omp says so now and then. It begins no turn of the Thread's.
    pass(&mut talk, Duration::from_secs(40));
    talk.update(the_helper_runs());
    assert!(!started(&talk.heard()));

    // Fifty-three seconds after the Done the helper has ended, and omp hands its words back with no prompt of ours open.
    pass(&mut talk, Duration::from_secs(13));
    talk.update(words("HELPERDONE"));
    let told = talk.heard();
    assert!(started(&told), "the hand-back is work and not words from nowhere: {told:?}");
    assert!(talk.engine.in_own_turn(), "the Thread is at work, with its Stop");
    assert_eq!(said(&told), "HELPERDONE");

    // omp says no more, and the turn is over when it has been quiet for a while: a second Done, with the words that omp said.
    pass(&mut talk, Duration::from_secs(13));
    let told = talk.heard();
    let ended = dones(&told);
    assert_eq!(ended.len(), 1, "the hand-back ends with a Done of its own: {told:?}");
    assert!(!talk.engine.in_own_turn());
    assert_eq!(prompts_sent(&talk).len(), 1, "no prompt was sent for a run that nobody typed");
}

#[test]
fn a_turn_that_a_prompt_opened_is_not_taken_for_one_of_omps_own() {
    let mut talk = at_rest();
    say(&mut talk, "say hi");
    talk.update(words("hi"));
    assert!(!talk.engine.in_own_turn(), "the words belong to the prompt that is open");
    ends_turn(&mut talk, "end_turn");
    let told = talk.heard();
    assert_eq!(dones(&told).len(), 1, "{told:?}");
    assert_eq!(told.iter().filter(|event| matches!(event, chat::Event::Started)).count(), 1, "one Working, the person's: {told:?}");
    assert_eq!(said(&told), "hi");
    pass(&mut talk, Duration::from_secs(60));
    let later = talk.heard();
    assert!(!started(&later) && dones(&later).is_empty() && said(&later).is_empty(), "nothing begins, says or ends later: {later:?}");
    assert!(!talk.engine.in_own_turn(), "and no turn is at work");
}

#[test]
fn a_helpers_progress_and_the_late_end_of_the_call_that_started_it_begin_no_turn() {
    let mut talk = at_rest();
    say(&mut talk, "Start a helper that runs `sleep 40` and say STARTED.");
    talk.update(the_task_call());
    ends_turn(&mut talk, "end_turn");
    talk.heard();
    pass(&mut talk, Duration::from_secs(20));
    talk.update(the_helper_runs());
    talk.update(the_task_call_ends());
    let told = talk.heard();
    assert!(!started(&told), "a helper at work is not the main agent at work: {told:?}");
    assert!(!talk.engine.in_own_turn());
    pass(&mut talk, Duration::from_secs(60));
    assert!(dones(&talk.heard()).is_empty(), "and no Done is told for a turn that never began");
}
