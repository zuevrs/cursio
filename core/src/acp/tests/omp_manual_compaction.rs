//! omp 18.13.3 tells a manual compaction (the RPC `compact`, omp's own `/compact`, an extension's `ctx.compact()`) as `manual_compaction_start` and
//! `manual_compaction_end`. The decoder dropped both with no word: a compaction that omp began by itself, which takes the model a minute or two, showed
//! nothing in the Thread, and what was typed meanwhile was sent into it (`compaction.rs`). Now both are told as a compaction that omp starts by itself is:
//! the wait, the note at its end and the words of one that did not finish. The person's own `/compact` is the exception: the bridge already says it when
//! it sends the command and when omp answers it, and the events around the same compaction would tell it twice.
//!
//! The frames were made by the test from omp 18.16.0's own text (its changelog and its types, read with `strings`, not run); no recorded wire holds one.

use super::hostile::ends_turn;
use super::*;
use crate::acp::omp_rpc::{OmpRpcBridge, RpcEvent, RpcStdoutFrame, parse_stdout_frame, translate_event_to_acp, translate_event_to_chat};
use crate::acp::wire::Message;

const START: &str = r#"{"type":"manual_compaction_start"}"#;
const START_MODE: &str = r#"{"type":"manual_compaction_start","mode":"snapcompact"}"#;
const END: &str = r#"{"type":"manual_compaction_end","result":{"summary":"Short.","tokensBefore":52000,"tokensAfter":9000},"aborted":false}"#;
/// omp's three ends that have no result: skipped (nothing to compact), aborted, and failed. The words of each are in `errorMessage`.
const SKIPPED: &str = r#"{"type":"manual_compaction_end","aborted":false,"skipped":true,"errorMessage":"Nothing to compact (session too small)"}"#;
const ABORTED: &str = r#"{"type":"manual_compaction_end","aborted":true,"errorMessage":"Compaction cancelled"}"#;
const FAILED: &str = r#"{"type":"manual_compaction_end","aborted":false,"errorMessage":"No API key for anthropic"}"#;

/// A Thread of omp whose first turn has ended: it waits for what is said next, and the next request has the id 4.
fn idle() -> Talk {
    let command = ["omp", "--mode", "rpc"].iter().map(|word| word.to_string()).collect();
    let mut talk = Talk::new(Options { command, omp_rpc: true, prompt: Some("first".into()), ..chatty() });
    talk.up();
    assert_eq!(prompts_sent(&talk), ["first"]);
    ends_turn(&mut talk, 3);
    talk.heard();
    talk
}

/// What the bridge says to the engine of one line of omp's: the update of each notice.
fn updates_of(bridge: &mut OmpRpcBridge, line: &str) -> Vec<Value> {
    let (_, told) = bridge.from_rpc(line);
    told.into_iter()
        .map(|message| match message {
            Message::Notice { params, .. } => params["update"].clone(),
            other => panic!("{line}: a notice was wanted, not {other:?}"),
        })
        .collect()
}

fn told_by(talk: &mut Talk, bridge: &mut OmpRpcBridge, line: &str) {
    for update in updates_of(bridge, line) {
        talk.update(update);
    }
}

fn says(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: vec![] });
}

fn notes(told: &[chat::Event]) -> Vec<(String, bool)> {
    told.iter().filter_map(|event| match event { chat::Event::Note { text, bad } => Some((text.clone(), *bad)), _ => None }).collect()
}

fn waiting(told: &[chat::Event], text: &str) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::User { text: said, queued: true, .. } if said == text))
}

fn event(line: &str) -> RpcEvent {
    match parse_stdout_frame(line) {
        Some(RpcStdoutFrame::Event(event)) => event,
        other => panic!("{line} is an event of omp's and is read, not {other:?}"),
    }
}

#[test]
fn a_compaction_omp_starts_by_itself_shows_a_note_that_ends() {
    let (mut talk, mut bridge) = (idle(), OmpRpcBridge::new());
    told_by(&mut talk, &mut bridge, START);
    says(&mut talk, "next");
    let told = talk.heard();
    assert!(waiting(&told, "next"), "{told:?}");
    assert_eq!(prompts_sent(&talk), ["first"], "what is typed while omp compacts waits for its end");
    // The end says what it kept, and what waited goes, once.
    told_by(&mut talk, &mut bridge, END);
    let told = talk.heard();
    assert!(notes(&told).contains(&("compacted: 52k -> 9k".to_string(), false)), "{told:?}");
    assert_eq!(prompts_sent(&talk), ["first", "next"], "the message goes when the compaction has ended");
}

#[test]
fn an_end_that_was_skipped_or_aborted_is_no_failure_and_one_that_failed_is() {
    for (line, words, bad) in [
        (SKIPPED, "Compaction skipped", false),
        (ABORTED, "Compaction aborted", false),
        (FAILED, "Compaction failed: No API key for anthropic", true),
    ] {
        let (mut talk, mut bridge) = (idle(), OmpRpcBridge::new());
        told_by(&mut talk, &mut bridge, START);
        says(&mut talk, "next");
        assert_eq!(prompts_sent(&talk), ["first"], "{line}");
        talk.heard();
        told_by(&mut talk, &mut bridge, line);
        let told = talk.heard();
        assert!(notes(&told).contains(&(words.to_string(), bad)), "{line}: {told:?}");
        let raw = |text: &str| text.contains("Nothing to compact") || text.contains("Compaction cancelled");
        assert!(!notes(&told).iter().any(|(text, _)| raw(text)), "{line}: the words that omp puts in errorMessage are not shown as a failure: {told:?}");
        assert_eq!(prompts_sent(&talk), ["first", "next"], "{line}: whatever the end was, what waited goes");
    }
}

#[test]
fn the_persons_own_compact_is_told_by_its_answer_and_the_events_around_it_say_nothing_more() {
    let mut bridge = OmpRpcBridge::new();
    let ask = json!({"jsonrpc": "2.0", "id": 5, "method": "session/prompt", "params": {"sessionId": "s", "prompt": [{"type": "text", "text": "/compact"}]}});
    let (to_omp, _) = bridge.from_engine(&ask.to_string());
    assert!(to_omp[0].contains(r#""type":"compact""#), "{to_omp:?}");
    let command: Value = serde_json::from_str(&to_omp[0]).unwrap();
    // omp announces the compaction that it was asked for and ends it before it answers the command: the answer tells it, as it always did.
    assert!(updates_of(&mut bridge, START).is_empty());
    assert!(updates_of(&mut bridge, END).is_empty());
    let answer = json!({"id": command["id"], "type": "response", "command": "compact", "success": true, "data": {"summary": "Short.", "tokensBefore": 52000, "tokensAfter": 9000}});
    let (_, told) = bridge.from_rpc(&answer.to_string());
    assert_eq!(told.len(), 2, "the words of the answer and the end of the turn: {told:?}");
    // Once the command is answered, a compaction that omp starts by itself is told again.
    assert_eq!(updates_of(&mut bridge, START).len(), 1);
}

#[test]
fn both_events_are_read_and_the_mode_is_a_word_of_the_note() {
    assert!(matches!(event(START), RpcEvent::ManualCompactionStart { mode: None }));
    assert!(matches!(event(START_MODE), RpcEvent::ManualCompactionStart { mode: Some(_) }));
    assert!(matches!(event(END), RpcEvent::ManualCompactionEnd { aborted: false, .. }));
    // The Thread's own translation has the words of the compaction that omp starts by itself, with the way of compacting in them.
    assert_eq!(translate_event_to_chat(&event(START), 1), [chat::Event::Note { text: "Compacting context…".into(), bad: false }]);
    assert_eq!(translate_event_to_chat(&event(START_MODE), 1), [chat::Event::Note { text: "Compacting context (snapcompact)…".into(), bad: false }]);
    assert_eq!(translate_event_to_acp("s1", &event(START_MODE), 1).len(), 1);
    // And an end that failed is red there, one that was skipped or aborted is not.
    assert_eq!(translate_event_to_chat(&event(FAILED), 1), [chat::Event::Note { text: "Compaction failed: No API key for anthropic".into(), bad: true }]);
    assert_eq!(translate_event_to_chat(&event(SKIPPED), 1), [chat::Event::Note { text: "Compaction skipped".into(), bad: false }]);
    assert_eq!(translate_event_to_chat(&event(ABORTED), 1), [chat::Event::Note { text: "Compaction aborted".into(), bad: false }]);
}
