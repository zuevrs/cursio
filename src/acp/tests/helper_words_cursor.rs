//! What a helper of the unified `cursor-agent` (2.0.9) says and thinks, in its card. The program runs a helper as a session of its own on the one connection: the helper's frames are `session/update`s with
//! its own session id, the first of them the brief (`user_message_chunk`, whose `_meta.taskCallId` is the call that waits for the helper), then its thoughts and its answer as chunks. The frames below
//! are the ones of the run that was recorded on 2026-12-04 (the same helper as `cursor_unified_background_helper`), with the ids as they were. The words were left out and are rows of the call's card now.

use super::cursor_unified_background_helper::{CALL, HELPER, PROMPT, at_work, begins, call_ends, feed, finished, goes_on, spawned};
use super::*;
use crate::chat::{Detail, Event, HELPER_TEXT, HELPER_THOUGHT};

/// A frame of the helper's own session, as the program tells it: the Thread's own kind of update, on the helper's session id.
fn child(update: Value) -> Value {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": HELPER, "update": update}})
}

/// The brief that the helper's session opens with, as the recorded one was: it says which call began the helper.
fn brief(call: &str) -> Value {
    child(json!({
        "sessionUpdate": "user_message_chunk", "content": {"type": "text", "text": PROMPT},
        "_meta": {"taskCallId": call, "messageId": format!("subagent-task-{call}")},
    }))
}

/// A thought or a piece of the answer of the helper, as the recorded frames tell them: no message id.
fn chunk(kind: &str, words: &str) -> Value {
    child(json!({"sessionUpdate": kind, "content": {"type": "text", "text": words}}))
}

/// A call that the helper makes, begun and ended, as the program tells a call on any session.
fn calls(id: &str) -> [Value; 2] {
    [
        child(json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": "Read notes.txt", "kind": "read", "status": "in_progress", "rawInput": {"path": "/work/notes.txt"}})),
        child(json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": "alpha one"}}]})),
    ]
}

/// The words that the card `card` was given as rows: the kind of each and what it says, by line, in the order that the window was told them.
pub(super) fn rows(told: &[Event], card: &str) -> Vec<(String, Vec<String>)> {
    let began: Vec<(&str, &str)> = told
        .iter()
        .filter_map(|event| match event {
            Event::ToolBegan { id, kind, parent: Some(parent), .. } if parent == card && (kind == HELPER_TEXT || kind == HELPER_THOUGHT) => Some((id.as_str(), kind.as_str())),
            _ => None,
        })
        .collect();
    told.iter()
        .filter_map(|event| match event {
            Event::ToolEnded { id, details, .. } => began.iter().find(|(row, _)| row == id).map(|(_, kind)| {
                let lines = details.iter().filter_map(|detail| if let Detail::Output(line) = detail { Some(line.clone()) } else { None }).collect();
                (kind.to_string(), lines)
            }),
            _ => None,
        })
        .collect()
}

fn words(kind: &str, text: &str) -> (String, Vec<String>) {
    (kind.to_string(), vec![text.to_string()])
}

/// Where in what the window was told the event is that `find` says it is, so that an order can be asserted.
fn at(told: &[Event], find: impl Fn(&Event) -> bool) -> Option<usize> {
    told.iter().position(find)
}

/// The end of the turn that the message of `at_work` began, as the agent says it.
pub(super) fn ends_the_turn(talk: &mut Talk) {
    let prompt = talk.sent.iter().rev().find(|sent| sent["method"] == "session/prompt").map(|sent| sent["id"].clone()).expect("the prompt that began the turn");
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": {"stopReason": "end_turn"}}));
}

#[test]
fn the_thoughts_and_the_answer_of_a_cursor_helper_are_rows_of_the_card_of_the_call_that_waits_for_it_in_the_order_it_said_them() {
    let (mut talk, mut window) = at_work();
    talk.update(begins());
    talk.update(goes_on());
    talk.hears(spawned(HELPER, "Compute 6 times 7"));
    talk.hears(brief(CALL));
    for piece in ["The user wants ", "me to multiply ", "six by seven."] {
        talk.hears(chunk("agent_thought_chunk", piece));
    }
    talk.hears(chunk("agent_message_chunk", "42"));
    let mut told = feed(&mut talk, &mut window);
    // The thoughts are told when the answer begins, which ends their block; the answer is held while its own block is open, and told when the helper is over.
    assert_eq!(rows(&told, CALL), vec![words(HELPER_THOUGHT, "The user wants me to multiply six by seven.")], "{told:?}");
    talk.hears(finished(HELPER, "completed", 0, 2660, "42"));
    talk.update(call_ends());
    told.extend(feed(&mut talk, &mut window));
    assert_eq!(
        rows(&told, CALL),
        vec![words(HELPER_THOUGHT, "The user wants me to multiply six by seven."), words(HELPER_TEXT, "42")],
        "the thoughts are one row, as the pieces of one block are, and the answer is the next: {told:?}"
    );
    assert!(
        !told.iter().any(|event| matches!(event, Event::Said { .. } | Event::Thought { .. })),
        "the helper's words are rows of its card and are not the agent's own: {told:?}"
    );
}

#[test]
fn what_a_cursor_helper_said_before_a_call_of_its_own_is_told_before_that_call_and_the_call_sits_under_the_card() {
    let (mut talk, mut window) = at_work();
    talk.update(begins());
    talk.update(goes_on());
    talk.hears(spawned(HELPER, "Compute 6 times 7"));
    talk.hears(brief(CALL));
    talk.hears(chunk("agent_thought_chunk", "I will read the notes first."));
    let [began, ended] = calls("child-read-1");
    talk.hears(began);
    talk.hears(ended);
    talk.hears(chunk("agent_message_chunk", "alpha one"));
    talk.hears(finished(HELPER, "completed", 1, 900, "alpha one"));
    let told = feed(&mut talk, &mut window);
    assert_eq!(rows(&told, CALL), vec![words(HELPER_THOUGHT, "I will read the notes first."), words(HELPER_TEXT, "alpha one")], "{told:?}");
    let thought_ended = at(&told, |event| matches!(event, Event::ToolEnded { details, .. } if details.iter().any(|detail| matches!(detail, Detail::Output(line) if line.contains("read the notes")))));
    let call_began = at(&told, |event| matches!(event, Event::ToolBegan { id, .. } if id == "child-read-1"));
    assert!(thought_ended.is_some() && call_began.is_some() && thought_ended < call_began, "the words come before the call that followed them: {told:?}");
    assert!(
        told.iter().any(|event| matches!(event, Event::ToolBegan { id, parent: Some(parent), .. } if id == "child-read-1" && parent == CALL)),
        "the helper's call is a step of the card of the call that waits for it, and not of the helper's session id: {told:?}"
    );
}

#[test]
fn a_cursor_helper_that_no_frame_ends_has_what_it_was_saying_told_when_the_turn_ends() {
    let (mut talk, mut window) = at_work();
    talk.update(begins());
    talk.update(goes_on());
    talk.hears(spawned(HELPER, "Compute 6 times 7"));
    talk.hears(brief(CALL));
    talk.hears(chunk("agent_message_chunk", "Still thinking about it"));
    let told = feed(&mut talk, &mut window);
    assert!(rows(&told, CALL).is_empty(), "{told:?}");
    ends_the_turn(&mut talk);
    let told = feed(&mut talk, &mut window);
    assert_eq!(rows(&told, CALL), vec![words(HELPER_TEXT, "Still thinking about it")], "a block that nothing ended is rows when the turn is over: {told:?}");
}

#[test]
fn a_cursor_helper_whose_brief_names_no_known_call_leaves_its_words_out_and_nothing_breaks() {
    // Hostile: a brief with no `taskCallId`, one that names a call this turn never saw, and one with an empty name: the helper has no card, and its words are not the agent's either.
    for meta in [json!({}), json!({"taskCallId": "call-that-was-never-told"}), json!({"taskCallId": "  "})] {
        let (mut talk, mut window) = at_work();
        talk.update(begins());
        talk.update(goes_on());
        talk.hears(spawned(HELPER, "Compute 6 times 7"));
        talk.hears(child(json!({"sessionUpdate": "user_message_chunk", "content": {"type": "text", "text": PROMPT}, "_meta": meta})));
        talk.hears(chunk("agent_thought_chunk", "The user wants a product."));
        talk.hears(chunk("agent_message_chunk", "42"));
        talk.hears(finished(HELPER, "completed", 0, 100, "42"));
        ends_the_turn(&mut talk);
        let told = feed(&mut talk, &mut window);
        assert!(told.iter().all(|event| !matches!(event, Event::ToolBegan { kind, .. } if kind == HELPER_TEXT || kind == HELPER_THOUGHT)), "{meta}: {told:?}");
        assert!(!told.iter().any(|event| matches!(event, Event::Said { .. } | Event::Thought { .. })), "{meta}: {told:?}");
    }
}

#[test]
fn the_words_of_a_session_that_is_no_helper_of_the_roster_are_left_out() {
    // Hostile: frames of a session that the roster never heard of are not the Thread's, whatever they say.
    let (mut talk, mut window) = at_work();
    talk.update(begins());
    talk.update(goes_on());
    talk.hears(brief(CALL));
    talk.hears(chunk("agent_thought_chunk", "Nobody spawned me."));
    ends_the_turn(&mut talk);
    let told = feed(&mut talk, &mut window);
    assert!(rows(&told, CALL).is_empty(), "{told:?}");
}

#[test]
fn two_cursor_helpers_each_have_the_words_in_the_card_of_the_call_that_began_it() {
    const SECOND_CALL: &str = "call-second-helper\nfc_0002";
    const SECOND: &str = "7a1d2e3f-0000-4000-8000-000000000002";
    let marks = json!({"x.ai/tool": {"version": 1, "name": "spawn_subagent", "kind": "task", "namespace": "grok_build", "label": "Subagent", "read_only": false}});
    let (mut talk, mut window) = at_work();
    talk.update(begins());
    talk.update(goes_on());
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": SECOND_CALL, "title": "spawn_subagent", "rawInput": {"prompt": "Compute 6 times 8", "description": "Compute 6 times 8"}, "_meta": marks}));
    talk.update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": SECOND_CALL, "kind": "other", "title": "Compute 6 times 8", "locations": [],
        "rawInput": {"variant": "Task", "prompt": "Compute 6 times 8", "description": "Compute 6 times 8", "run_in_background": false, "task_id": null}, "_meta": marks,
    }));
    talk.hears(spawned(HELPER, "Compute 6 times 7"));
    talk.hears(spawned(SECOND, "Compute 6 times 8"));
    talk.hears(brief(CALL));
    talk.hears(json!({
        "jsonrpc": "2.0", "method": "session/update",
        "params": {"sessionId": SECOND, "update": {"sessionUpdate": "user_message_chunk", "content": {"type": "text", "text": "Compute 6 times 8"}, "_meta": {"taskCallId": SECOND_CALL}}},
    }));
    talk.hears(chunk("agent_message_chunk", "42"));
    talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": SECOND, "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "48"}}}}));
    talk.hears(finished(HELPER, "completed", 0, 100, "42"));
    talk.hears(finished(SECOND, "completed", 0, 100, "48"));
    let told = feed(&mut talk, &mut window);
    assert_eq!(rows(&told, CALL), vec![words(HELPER_TEXT, "42")], "{told:?}");
    assert_eq!(rows(&told, SECOND_CALL), vec![words(HELPER_TEXT, "48")], "{told:?}");
}
