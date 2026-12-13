//! What a window's ring of the context says through the turns of a real run of an agent, by the order of its updates. The rule is `chat::readout`; this is the engine's part of it: what a
//! Thread is told, what the engine keeps for a window that comes later, and what it leaves out. The shapes are those of the recorded runs (`captures/claude-2026-12-11-edit.jsonl`: a count of
//! nothing when each request begins, the count after it, and the cost only in the update that ends the turn; Gemini CLI says a count of nothing all the while); no agent runs here.

use super::*;

const MILLION: u64 = 1_000_000;

fn usage(used: u64, size: u64) -> Value {
    json!({"sessionUpdate": "usage_update", "used": used, "size": size})
}

fn paid(used: u64, size: u64, amount: f64) -> Value {
    json!({"sessionUpdate": "usage_update", "used": used, "size": size, "cost": {"amount": amount, "currency": "USD"}})
}

/// What a window says of the context after it was told what the engine said since it last looked: the count, the window and what it cost.
fn ring(talk: &mut Talk, log: &mut chat::ChatLog) -> Option<(u64, u64, Option<f64>)> {
    talk.heard().into_iter().for_each(|event| log.apply(event));
    log.usage.as_ref().map(|usage| (usage.used, usage.size, usage.cost.as_ref().map(|cost| cost.amount)))
}

/// The agent says `update`, and what the window says of the context after it.
fn says(talk: &mut Talk, log: &mut chat::ChatLog, update: Value) -> Option<(u64, u64, Option<f64>)> {
    talk.update(update);
    ring(talk, log)
}

/// A Thread that has had its first turn begun and a window that was told all of it.
fn begun() -> (Talk, chat::ChatLog) {
    let mut talk = Talk::new(Options { prompt: Some("fix it".into()), ..chatty() });
    talk.up();
    let mut log = chat::ChatLog::default();
    ring(&mut talk, &mut log);
    (talk, log)
}

#[test]
fn the_requests_of_a_turn_of_claude_code_leave_the_ring_at_the_last_count_and_the_cost_where_it_was_said() {
    let (mut talk, mut log) = begun();
    assert_eq!(says(&mut talk, &mut log, usage(0, MILLION)), Some((0, MILLION, None)), "a window and no count yet");
    assert_eq!(says(&mut talk, &mut log, usage(23_339, MILLION)), Some((23_339, MILLION, None)));
    assert_eq!(says(&mut talk, &mut log, usage(0, MILLION)), Some((23_339, MILLION, None)), "the next request begins");
    assert_eq!(says(&mut talk, &mut log, usage(24_717, MILLION)), Some((24_717, MILLION, None)));
    assert_eq!(says(&mut talk, &mut log, usage(0, MILLION)), Some((24_717, MILLION, None)));
    assert_eq!(says(&mut talk, &mut log, paid(24_828, MILLION, 0.325636)), Some((24_828, MILLION, Some(0.325636))), "the update that ends the turn has the cost");
    // The answer ends the turn; an update that comes late, and the first of the next turn, say a count of nothing and no cost.
    let prompt = last_prompt(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": {"stopReason": "end_turn"}}));
    assert_eq!(ring(&mut talk, &mut log), Some((24_828, MILLION, Some(0.325636))));
    assert_eq!(says(&mut talk, &mut log, usage(0, MILLION)), Some((24_828, MILLION, Some(0.325636))), "late, or the first of the next turn");
    assert_eq!(says(&mut talk, &mut log, usage(25_100, MILLION)), Some((25_100, MILLION, Some(0.325636))), "what the session cost stays while the turn runs");
    // A window that comes later is told the reading and not the last report.
    says(&mut talk, &mut log, usage(0, MILLION));
    talk.says(chat::Input::Resend);
    let mut later = chat::ChatLog::default();
    talk.heard().into_iter().for_each(|event| later.apply(event));
    assert_eq!(later.usage, log.usage, "the window that was there and the one that came say the same");
    assert_eq!(later.usage.as_ref().map(|usage| usage.used), Some(25_100));
}

#[test]
fn an_agent_that_says_a_count_of_nothing_all_the_while_has_a_window_and_no_count() {
    let (mut talk, mut log) = begun();
    for _ in 0..3 {
        assert_eq!(says(&mut talk, &mut log, usage(0, 1_048_576)), Some((0, 1_048_576, None)));
    }
    assert!(log.usage.as_ref().is_some_and(|usage| !usage.counted()), "no count was said, and none is made up");
}

#[test]
fn what_another_session_says_is_not_what_the_ring_says() {
    let (mut talk, mut log) = begun();
    assert_eq!(says(&mut talk, &mut log, usage(40_000, MILLION)), Some((40_000, MILLION, None)));
    // A helper that has a session of its own says the count of its own context.
    in_session(&mut talk, "helper-1", usage(3_000, 200_000));
    in_session(&mut talk, "helper-1", paid(0, 200_000, 9.0));
    assert!(!talk.heard().iter().any(|event| matches!(event, chat::Event::Usage { .. })), "nothing of it reaches the window");
    assert_eq!(ring(&mut talk, &mut log), Some((40_000, MILLION, None)));
}

#[test]
fn a_window_that_flips_inside_a_turn_is_held_and_one_that_stays_is_believed() {
    let (mut talk, mut log) = begun();
    let mut tell = |talk: &mut Talk, used: u64, size: u64| says(talk, &mut log, usage(used, size));
    assert_eq!(tell(&mut talk, 10_000, MILLION), Some((10_000, MILLION, None)));
    // The adapter names the window by the model it asked for, and says the other one for a request: one report of it is no change.
    assert_eq!(tell(&mut talk, 11_000, 200_000), Some((11_000, MILLION, None)));
    assert_eq!(tell(&mut talk, 12_000, MILLION), Some((12_000, MILLION, None)));
    assert_eq!(tell(&mut talk, 13_000, 200_000), Some((13_000, MILLION, None)));
    assert_eq!(tell(&mut talk, 14_000, 200_000), Some((14_000, 200_000, None)), "two in a row are what it says now");
}

#[test]
fn a_drop_of_the_count_is_believed_when_the_person_asked_to_compact_and_waits_for_a_second_report_when_not() {
    let (mut talk, mut log) = begun();
    assert_eq!(says(&mut talk, &mut log, usage(150_000, 200_000)), Some((150_000, 200_000, None)));
    let prompt = last_prompt(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": {"stopReason": "end_turn"}}));
    ring(&mut talk, &mut log);
    // A drop that nobody explains is held until a second report says it too.
    assert_eq!(says(&mut talk, &mut log, usage(30_000, 200_000)), Some((150_000, 200_000, None)));
    assert_eq!(says(&mut talk, &mut log, usage(31_000, 200_000)), Some((31_000, 200_000, None)), "a second in a row is believed");
    // A compaction that was asked for is told, and the count after it is what it is.
    says(&mut talk, &mut log, usage(160_000, 200_000));
    talk.says(chat::Input::Say { text: "/compact".into(), files: Vec::new() });
    ring(&mut talk, &mut log);
    assert_eq!(says(&mut talk, &mut log, usage(0, 200_000)), Some((160_000, 200_000, None)), "the request that begins it says nothing yet");
    assert_eq!(says(&mut talk, &mut log, usage(9_000, 200_000)), Some((9_000, 200_000, None)));
}

#[test]
fn the_window_that_the_agent_says_of_itself_is_believed_at_once() {
    let (mut talk, mut log) = begun();
    assert_eq!(says(&mut talk, &mut log, usage(29_149, MILLION)), Some((29_149, MILLION, None)));
    // The same count under the other window is the agent's own word for it (`/context`, `context_window.rs`) and not one more request of the adapter.
    assert_eq!(says(&mut talk, &mut log, usage(29_149, 270_000)), Some((29_149, 270_000, None)));
}

#[test]
fn a_clear_takes_the_reading_from_the_window_and_the_engine_and_the_one_said_after_it_stands_for_a_window_that_comes_later() {
    let (mut talk, mut log) = begun();
    assert_eq!(says(&mut talk, &mut log, usage(40_000, MILLION)), Some((40_000, MILLION, None)));
    let prompt = last_prompt(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": {"stopReason": "end_turn"}}));
    ring(&mut talk, &mut log);
    talk.says(chat::Input::Say { text: "/clear".into(), files: Vec::new() });
    assert_eq!(ring(&mut talk, &mut log), None, "what was said of the conversation that is over says nothing of the one that begins");
    // A window that comes now is told no reading, for the engine has none.
    talk.says(chat::Input::Resend);
    let mut now = chat::ChatLog::default();
    talk.heard().into_iter().for_each(|event| now.apply(event));
    assert_eq!(now.usage, None);
    // The conversation that it is told again has the clear in it, and the reading that the agent said after it is told last, so that the clear does not take it away.
    assert_eq!(says(&mut talk, &mut log, usage(7_000, MILLION)), Some((7_000, MILLION, None)));
    talk.says(chat::Input::Resend);
    let mut later = chat::ChatLog::default();
    talk.heard().into_iter().for_each(|event| later.apply(event));
    assert_eq!(later.usage, log.usage);
    assert_eq!(later.usage.as_ref().map(|usage| usage.used), Some(7_000));
}
