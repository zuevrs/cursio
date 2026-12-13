//! The helper of the unified `cursor-agent` (2.0.9) as the program's own notices tell it: `_x.ai/session_notification` with `subagent_spawned` when a helper starts and `subagent_finished` when it ends.
//! The frames are those of the run that was recorded on 2026-12-04 (a prompt that hands "Compute 6 times 7" to a helper that the call waits for), with the ids as they were. A helper that runs in the
//! background is made up from the same two notices: the program's page says that `run_in_background` is true unless the call says otherwise, and that such a call ends at once, so the notices are all
//! that the Thread is told of its end. Nothing of a background helper was recorded, so what a real one shows is not claimed here.
//!
//! The call that starts a helper has its own row in the Thread (`cursor_unified_helper`), so a notice makes no row and ends no call: it is the roster and the note of the pane that it tells.

use super::dialect_helpers::{ends_turn, thread_of};
use super::*;
use crate::acp::Detail;
use crate::acp::plan::AgentStatus;
use crate::vendors::{VendorAcpQuirks, VendorId};

pub(super) const CALL: &str = "call-fdc9d4d3-5de9-44f7-832e-3651b09349d9-1\nfc_dd1f576c-5f38-4d9f-af6b-00abbf26cc59_0";
pub(super) const HELPER: &str = "ce09f86d-1d35-4e3d-9bcb-dadd269dbf66";
pub(super) const PARENT: &str = "50b519c6-a493-45a0-83cd-35e4c7657108";
pub(super) const PROMPT: &str = "Compute 6 times 7. Reply with only the integer result, nothing else.";

fn marked() -> Value {
    json!({"x.ai/tool": {"version": 1, "name": "spawn_subagent", "kind": "task", "namespace": "grok_build", "label": "Subagent", "read_only": false}})
}

/// A Thread of Cursor Agent, up and at work on one message, and a window that is told what it says.
pub(super) fn at_work() -> (Talk, chat::ChatLog) {
    let mut talk = Talk::new(thread_of(VendorId::Cursor));
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "ask a helper to compute 6 times 7".into(), files: vec![] });
    let mut window = chat::ChatLog::default();
    feed(&mut talk, &mut window);
    (talk, window)
}

/// What the window is told since it was told last, which it takes in, and the events themselves.
pub(super) fn feed(talk: &mut Talk, window: &mut chat::ChatLog) -> Vec<chat::Event> {
    let told = talk.heard();
    for event in told.clone() {
        window.apply(event);
    }
    told
}

/// The first frame of the call, as it was recorded: titled with the tool's name, with what the helper is to do as its input.
pub(super) fn begins() -> Value {
    json!({
        "sessionUpdate": "tool_call", "toolCallId": CALL, "title": "spawn_subagent",
        "rawInput": {"prompt": PROMPT, "description": "Compute 6 times 7"}, "_meta": marked(),
    })
}

/// The frame after it: the title is the description now, and the input says that the call waits (`run_in_background` is false).
pub(super) fn goes_on() -> Value {
    json!({
        "sessionUpdate": "tool_call_update", "toolCallId": CALL, "kind": "other", "title": "Compute 6 times 7", "locations": [],
        "rawInput": {"variant": "Task", "prompt": PROMPT, "description": "Compute 6 times 7", "run_in_background": false, "task_id": null}, "_meta": marked(),
    })
}

/// The frame that ends the call, with the text that the program wrote: the helper's answer, then the two blocks that are for the model.
pub(super) fn call_ends() -> Value {
    json!({
        "sessionUpdate": "tool_call_update", "toolCallId": CALL, "kind": "other", "status": "completed", "title": "Compute 6 times 7",
        "content": [{"type": "content", "content": {"type": "text", "text": format!(
            "42\n\n<subagent_meta>id={HELPER}, tool_calls=0, turns=1, duration_ms=2660</subagent_meta>\n\n<subagent_result>\nsubagent_id: {HELPER}\nTo continue this subagent's conversation, use resume_from=\"{HELPER}\".\n</subagent_result>"
        )}}],
        "rawInput": {"prompt": PROMPT, "description": "Compute 6 times 7", "run_in_background": false, "model": "grok-4.7-high", "task_id": null},
        "rawOutput": {
            "type": "SubagentCompleted", "output": "42", "subagent_id": HELPER, "subagent_type": "general-purpose", "tool_calls": 0, "turns": 1,
            "duration_ms": 2639, "worktree_path": null, "resume_from_hint": HELPER,
        },
        "_meta": marked(),
    })
}

/// A notice of the program, with no `id`, as it was recorded.
pub(super) fn notice(update: Value) -> Value {
    json!({"jsonrpc": "2.0", "method": "_x.ai/session_notification", "params": {"sessionId": PARENT, "update": update}})
}

pub(super) fn spawned(id: &str, description: &str) -> Value {
    notice(json!({
        "sessionUpdate": "subagent_spawned", "subagent_id": id, "parent_session_id": PARENT, "parent_prompt_id": "d7a5870d-2728-425d-a4ca-5fa0d552bd01", "child_session_id": id,
        "subagent_type": "general-purpose", "description": description, "effective_context_source": "new", "model": "grok-4.7-high", "agentAddress": id,
    }))
}

pub(super) fn finished(id: &str, status: &str, tool_calls: u64, duration_ms: u64, output: &str) -> Value {
    notice(json!({
        "sessionUpdate": "subagent_finished", "subagent_id": id, "child_session_id": id, "status": status, "tool_calls": tool_calls, "turns": 1,
        "duration_ms": duration_ms, "tokens_used": 0, "output": output, "will_wake": false,
    }))
}

/// The helpers that the roster was told, in the last list that it was told.
fn roster(told: &[chat::Event]) -> Vec<plan::Subagent> {
    told.iter().rev().find_map(|event| if let chat::Event::Subagents { items } = event { Some(items.clone()) } else { None }).unwrap_or_default()
}

/// One helper as the pane was told of it: the id, the name, what it is for, what it did last and whether it ended.
type HelperNote = (String, Option<String>, Option<String>, Option<String>, bool);

/// What the pane was told of its helpers, in order.
fn notes(talk: &Talk) -> Vec<HelperNote> {
    talk.told
        .iter()
        .filter_map(|told| told.subagent.as_ref())
        .map(|note| (note.id.clone(), note.name.clone(), note.task.clone(), note.activity.clone(), note.done))
        .collect()
}

/// The calls that the window was told began, each once.
fn rows_begun(told: &[chat::Event]) -> Vec<String> {
    let mut ids: Vec<String> = told.iter().filter_map(|event| if let chat::Event::ToolBegan { id, .. } = event { Some(id.clone()) } else { None }).collect();
    ids.dedup();
    ids
}

fn marks(window: &chat::ChatLog) -> Vec<AgentStatus> {
    window.subagents.iter().map(|sub| sub.status).collect()
}

#[test]
fn the_notices_and_the_end_of_the_call_of_a_helper_that_the_call_waited_for_are_one_completed_helper_with_the_programs_numbers() {
    let (mut talk, mut window) = at_work();
    talk.update(begins());
    talk.update(goes_on());
    let told = feed(&mut talk, &mut window);
    assert_eq!(rows_begun(&told), [CALL], "the call has its row: {told:?}");

    talk.hears(spawned(HELPER, "Compute 6 times 7"));
    let told = feed(&mut talk, &mut window);
    let helpers = roster(&told);
    assert_eq!(helpers.len(), 1, "{helpers:?}");
    let helper = &helpers[0];
    assert_eq!((helper.id.as_str(), helper.agent.as_str(), helper.description.as_str()), (HELPER, "general-purpose", "Compute 6 times 7"));
    assert_eq!(helper.status, AgentStatus::Running, "running at its start");
    assert_eq!(helper.parent_call, None, "no call named it yet, and the notice makes none its own");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::ToolBegan { .. } | chat::Event::ToolEnded { .. })), "a notice draws no row and ends no call: {told:?}");

    talk.hears(finished(HELPER, "completed", 0, 2660, "42"));
    let told = feed(&mut talk, &mut window);
    let helpers = roster(&told);
    assert_eq!(helpers.len(), 1, "still the one: {helpers:?}");
    assert_eq!(helpers[0].status, AgentStatus::Completed);
    let glance = helpers[0].glance.as_ref().expect("its numbers");
    assert_eq!((glance.tool_count, glance.millis), (0, 2660));
    assert_eq!(helpers[0].description, "Compute 6 times 7", "what it was for stays where the end names none");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::ToolBegan { .. } | chat::Event::ToolEnded { .. })), "{told:?}");

    talk.update(call_ends());
    let told = feed(&mut talk, &mut window);
    assert!(told.iter().any(|event| matches!(event, chat::Event::ToolEnded { id, ok: true, .. } if id == CALL)), "the call ends as it did: {told:?}");
    let helpers = roster(&told);
    assert_eq!(helpers.len(), 1, "the three tellings of one helper are one entry: {helpers:?}");
    assert_eq!(helpers[0].status, AgentStatus::Completed);
    assert_eq!(helpers[0].parent_call.as_deref(), Some(CALL), "the call that ends is the card of the helper");
    let glance = helpers[0].glance.as_ref().expect("its numbers");
    assert_eq!((glance.tool_count, glance.millis), (0, 2639), "what the call says last is what stands");
    assert_eq!(window.subagents.len(), 1, "the window holds one helper: {:?}", window.subagents);
    assert_eq!(marks(&window), [AgentStatus::Completed]);

    assert_eq!(
        notes(&talk),
        [
            (HELPER.to_string(), Some("general-purpose".to_string()), Some("Compute 6 times 7".to_string()), None, false),
            (HELPER.to_string(), None, None, Some("42".to_string()), true),
        ],
        "the pane is told the start and the end, and the end says what the helper answered"
    );
}

#[test]
fn notices_that_come_after_the_end_of_the_call_change_nothing_of_the_one_helper_but_its_numbers() {
    let (mut talk, mut window) = at_work();
    talk.update(begins());
    talk.update(goes_on());
    talk.update(call_ends());
    feed(&mut talk, &mut window);
    // A start that comes after the end does not bring the helper back.
    talk.hears(spawned(HELPER, "Compute 6 times 7"));
    let told = feed(&mut talk, &mut window);
    assert!(roster(&told).is_empty(), "the helper is over and nothing is told: {told:?}");
    assert_eq!(marks(&window), [AgentStatus::Completed]);
    // An end that comes after it is the same helper again.
    talk.hears(finished(HELPER, "completed", 0, 2660, "42"));
    let told = feed(&mut talk, &mut window);
    let helpers = roster(&told);
    assert_eq!(helpers.len(), 1, "{helpers:?}");
    assert_eq!(helpers[0].parent_call.as_deref(), Some(CALL));
    assert_eq!(marks(&window), [AgentStatus::Completed]);
}

#[test]
fn a_helper_in_the_background_is_told_by_the_two_notices_alone_and_ends_in_the_window_after_the_turn_that_began_it() {
    let (mut talk, mut window) = at_work();
    let background = "5e1c0d52-0e5f-4a8b-9f1d-1a2b3c4d5e6f";
    talk.hears(spawned(background, "Count the files"));
    feed(&mut talk, &mut window);
    assert_eq!(marks(&window), [AgentStatus::Running], "it runs");
    assert_eq!(window.subagents[0].description, "Count the files");

    // The turn of the parent is over while the helper still runs. Its own notice will say its end (a helper that the program started goes on by itself, `detached`), so the window keeps it at work; it
    // showed it stopped here before, which told the person that a helper had stopped that was running still.
    ends_turn(&mut talk, "end_turn");
    feed(&mut talk, &mut window);
    assert_eq!(marks(&window), [AgentStatus::Running]);

    // Its end comes, with the numbers and the words of its answer and the program's blocks after them.
    let output = format!("There are 7 files.\n\n<subagent_meta>id={background}, tool_calls=3, turns=2, duration_ms=61000</subagent_meta>\n\n<subagent_result>\nsubagent_id: {background}\n</subagent_result>");
    talk.hears(finished(background, "completed", 3, 61_000, &output));
    let told = feed(&mut talk, &mut window);
    let helpers = roster(&told);
    assert_eq!(helpers.len(), 1, "{helpers:?}");
    assert_eq!(helpers[0].status, AgentStatus::Completed);
    let glance = helpers[0].glance.as_ref().expect("its numbers");
    assert_eq!((glance.tool_count, glance.millis), (3, 61_000));
    assert_eq!(marks(&window), [AgentStatus::Completed], "it ends in the Thread");
    assert_eq!(window.subagents[0].description, "Count the files");
    let last = notes(&talk).pop().expect("the pane was told");
    assert_eq!(last, (background.to_string(), None, None, Some("There are 7 files.".to_string()), true), "the program's blocks are not what it did last");
    assert!(rows_begun(&told).is_empty(), "no row of the Thread is made for it: {told:?}");
}

#[test]
fn how_a_helper_ended_is_the_word_of_its_notice_and_a_word_that_was_not_seen_is_a_stop_and_no_completion() {
    for (word, wanted) in [
        ("completed", AgentStatus::Completed),
        ("success", AgentStatus::Completed),
        ("Completed", AgentStatus::Completed),
        ("failed", AgentStatus::Failed),
        ("error", AgentStatus::Failed),
        ("cancelled", AgentStatus::Aborted),
        ("killed", AgentStatus::Aborted),
        ("stopped", AgentStatus::Aborted),
        ("timed_out", AgentStatus::Aborted),
        ("", AgentStatus::Aborted),
    ] {
        let (mut talk, mut window) = at_work();
        talk.hears(spawned(HELPER, "Compute 6 times 7"));
        talk.hears(finished(HELPER, word, 1, 5, "what it said"));
        feed(&mut talk, &mut window);
        assert_eq!(marks(&window), [wanted], "{word:?}");
    }
    // A word that says it still runs is no end.
    let (mut talk, mut window) = at_work();
    talk.hears(spawned(HELPER, "Compute 6 times 7"));
    feed(&mut talk, &mut window);
    for word in ["running", "pending"] {
        talk.hears(finished(HELPER, word, 1, 5, ""));
        let told = feed(&mut talk, &mut window);
        assert!(roster(&told).is_empty(), "{word}: {told:?}");
        assert_eq!(marks(&window), [AgentStatus::Running], "{word}");
    }
}

#[test]
fn the_end_of_a_helper_that_was_never_seen_to_begin_comes_to_nothing() {
    let (mut talk, mut window) = at_work();
    talk.hears(finished(HELPER, "completed", 2, 900, "42"));
    let told = feed(&mut talk, &mut window);
    assert!(roster(&told).is_empty(), "{told:?}");
    assert!(window.subagents.is_empty(), "{:?}", window.subagents);
    assert!(notes(&talk).is_empty(), "the pane is told nothing: {:?}", notes(&talk));
}

#[test]
fn two_helpers_that_run_together_are_two_entries_and_each_ends_by_its_own_id() {
    let (mut talk, mut window) = at_work();
    let other = "0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d";
    talk.hears(spawned(HELPER, "Compute 6 times 7"));
    talk.hears(spawned(other, "Count the files"));
    feed(&mut talk, &mut window);
    assert_eq!(marks(&window), [AgentStatus::Running, AgentStatus::Running]);
    talk.hears(finished(other, "failed", 0, 300, "no such folder"));
    feed(&mut talk, &mut window);
    assert_eq!(marks(&window), [AgentStatus::Running, AgentStatus::Failed]);
    talk.hears(finished(HELPER, "completed", 0, 2660, "42"));
    feed(&mut talk, &mut window);
    assert_eq!(marks(&window), [AgentStatus::Completed, AgentStatus::Failed]);
}

#[test]
fn a_turn_with_no_notice_tells_no_helper() {
    let (mut talk, mut window) = at_work();
    talk.update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "The answer is 42."}}));
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "read-1", "title": "Read file", "kind": "read",
        "rawInput": {"path": "notes.txt"},
    }));
    ends_turn(&mut talk, "end_turn");
    let told = feed(&mut talk, &mut window);
    assert!(roster(&told).is_empty(), "{told:?}");
    assert!(window.subagents.is_empty());
    assert!(notes(&talk).is_empty(), "{:?}", notes(&talk));
}

#[test]
fn a_notice_or_a_method_of_the_program_that_is_not_read_changes_nothing() {
    let (mut talk, mut window) = at_work();
    // The other words of the notice that the program sends (none of them is a helper's start or end), and a helper's progress.
    for update in [
        json!({"sessionUpdate": "hook_execution", "hook": "pre_tool_use", "status": "completed"}),
        json!({"sessionUpdate": "interaction_resolved", "interaction_id": "i-1"}),
        json!({"sessionUpdate": "session_summary_generated", "summary": "a summary"}),
        json!({"sessionUpdate": "subagent_progress", "subagent_id": HELPER, "tokens_used": 120}),
        json!({"sessionUpdate": "subagent_spawned"}),
        json!({"sessionUpdate": "subagent_finished", "status": "completed"}),
        json!({"no_session_update": true}),
    ] {
        talk.hears(notice(update));
    }
    // The program's other methods, which begin with the same two words.
    for method in ["_x.ai/queue/changed", "_x.ai/sessions/changed", "_x.ai/session/prompt_complete", "_x.ai/mcp/servers_updated", "_x.ai/session_notification/extra"] {
        talk.hears(json!({"jsonrpc": "2.0", "method": method, "params": {"sessionId": PARENT, "update": {"sessionUpdate": "subagent_spawned", "subagent_id": HELPER}}}));
    }
    let told = feed(&mut talk, &mut window);
    assert!(roster(&told).is_empty(), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::ToolBegan { .. } | chat::Event::ToolEnded { .. } | chat::Event::Note { .. })), "{told:?}");
    assert!(window.subagents.is_empty());
    assert!(notes(&talk).is_empty(), "{:?}", notes(&talk));
    // The same method as a REQUEST (it has an id) is no notice: it is refused as every method that this client does not do.
    let before = talk.sent.len();
    talk.hears(json!({"jsonrpc": "2.0", "id": 77, "method": "_x.ai/session_notification", "params": {"sessionId": PARENT, "update": {"sessionUpdate": "subagent_spawned", "subagent_id": HELPER}}}));
    feed(&mut talk, &mut window);
    assert!(window.subagents.is_empty());
    let answer = talk.sent[before..].iter().find(|frame| frame["id"] == 77).expect("the request is answered");
    assert!(answer.get("error").is_some() && answer.get("result").is_none(), "{answer}");
}

#[test]
fn the_blocks_for_the_model_after_a_helpers_answer_are_not_lines_of_its_card_and_the_roster_still_reads_the_frame_as_it_was() {
    let (mut talk, mut window) = at_work();
    talk.update(begins());
    talk.update(goes_on());
    feed(&mut talk, &mut window);
    talk.update(call_ends());
    let told = feed(&mut talk, &mut window);
    let details = told
        .iter()
        .find_map(|event| match event {
            chat::Event::ToolEnded { id, details, .. } if id == CALL => Some(details.clone()),
            _ => None,
        })
        .expect("the call ended");
    assert!(details.contains(&Detail::Output("42".to_string())), "the helper's own words are on the card: {details:?}");
    assert!(!format!("{details:?}").contains("subagent_"), "the blocks for the model are not: {details:?}");
    assert_eq!(roster(&told)[0].glance.as_ref().map(|glance| glance.millis), Some(2639), "`rawOutput` is read as it was said");
}

#[test]
fn a_result_that_has_no_such_block_is_left_as_it_was_said_and_a_block_that_is_not_closed_is_not_taken_for_one() {
    let card = &crate::vendors::cursor::QUIRKS;
    let frame = |text: &str| json!({"sessionUpdate": "tool_call_update", "toolCallId": "t", "content": [{"type": "content", "content": {"type": "text", "text": text}}]});
    for text in ["42", "42\n\n", "", "<subagent_meta>id=1", "an answer that names <subagent_result> and goes on", "<subagent_metax>1</subagent_metax>"] {
        assert_eq!(card.result_without_marks(&frame(text)), None, "{text:?}");
    }
    // Both blocks, with words between them, go whole; the words of the answer stay as they were, line by line.
    let both = "first line\nsecond line\n<subagent_result>\nresume_from=\"x\"\n</subagent_result>\n\n<subagent_meta>id=1</subagent_meta>";
    let cleaned = card.result_without_marks(&frame(both)).expect("marks");
    assert_eq!(cleaned["content"][0]["content"]["text"], "first line\nsecond line");
    assert_eq!(cleaned["toolCallId"], "t", "nothing else of the frame is changed");
    // Nothing but blocks is nothing.
    let only = card.result_without_marks(&frame("<subagent_meta>id=1</subagent_meta>")).expect("marks");
    assert_eq!(only["content"][0]["content"]["text"], "");
    // A frame with no content, or content that is not text, has none to clean.
    assert_eq!(card.result_without_marks(&json!({"sessionUpdate": "tool_call_update"})), None);
    assert_eq!(card.result_without_marks(&json!({"content": [{"type": "diff", "path": "a"}]})), None);
}

#[test]
fn another_agents_card_leaves_the_words_of_a_result_alone() {
    // Only the unified Cursor Agent writes these blocks for its model, so only its card takes them out: a result on any other card is shown as it was said.
    let frame = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t", "content": [{"type": "content", "content": {"type": "text", "text": "42\n<subagent_meta>id=1</subagent_meta>"}}]});
    for vendor in VendorId::ALL.into_iter().filter(|vendor| *vendor != VendorId::Cursor) {
        assert_eq!(vendor.spec().acp_quirks.result_without_marks(&frame), None, "{}", vendor.spec().key);
    }
}
