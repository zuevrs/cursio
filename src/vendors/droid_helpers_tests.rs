//! What Droid's card reads of a helper from the frames of its `Task` call (`helper_frame`): the answer that says `Running in background` and the `completed` or `failed` end of the same call. The frames are the real ones of
//! `traces/droid/droid_helper.jsonl` (Droid 1.25.0, lines 276 to 279 and 306 of the recording) with the long words cut short; the rest are the shapes that only look like them, which must be left as they came, because the card
//! is asked for every frame of every call.

use super::reword::{Earlier, HelperFrame};
use super::VendorId;
use serde_json::{Value, json};

const CALL: &str = "call_d99e2d956e49e6d3_0";

/// What the call was given (the first frame, `tool_call`, `rawInput`): the kind of helper, what it is for, what it was sent to do, and a `complexity` of its own.
fn task_input() -> Value {
    json!({"subagent_type": "explorer", "description": "Read README.md first line", "prompt": "Read the file /work/project/README.md and report back its first line, verbatim.", "complexity": "light"})
}

/// The answer that says the helper runs in the background (the fourth frame of the call): `in_progress`, and the words in `rawOutput` and in the content.
fn running_apart() -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": CALL, "name": "Task", "status": "in_progress", "rawOutput": {"text": "Running in background"},
        "content": [{"type": "content", "content": {"type": "text", "text": "Running in background"}}]})
}

/// The end of the call, which carries the helper's report (the line after the silence): `status` is what the card reads.
fn ends(status: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": CALL, "name": "Task", "status": status, "rawOutput": {"text": "`Cursio check folder.`"},
        "content": [{"type": "content", "content": {"type": "text", "text": "`Cursio check folder.`"}}]})
}

/// What the card says of a frame of the call that the engine knows by `title` and `input`.
fn said(update: &Value, title: &str, input: Option<&Value>) -> Option<HelperFrame> {
    VendorId::Droid.spec().acp_quirks.helper_frame(update, Some(Earlier { title, input }))
}

#[test]
fn the_answer_that_says_the_helper_runs_in_the_background_is_the_helper_at_work_and_the_call_goes_on_as_it_came() {
    let input = task_input();
    let frame = running_apart();
    let Some(HelperFrame::Launched { update, helper, kind, title, task }) = said(&frame, "Explorer: Read README.md first line", Some(&input)) else {
        panic!("the launch of a helper was not read");
    };
    // The frame names no helper but the call, and what the call was given says the rest.
    assert_eq!(helper, CALL);
    assert_eq!(kind.as_deref(), Some("explorer"));
    assert_eq!(title.as_deref(), Some("Read README.md first line"));
    assert_eq!(task.as_deref(), Some("Read the file /work/project/README.md and report back its first line, verbatim."));
    assert_eq!(update, frame, "the call is at work already: its frame is not changed");
}

#[test]
fn the_end_of_a_call_that_asked_for_a_helper_is_the_end_of_the_helper_and_a_failed_one_says_it_did_not_go_well() {
    let input = task_input();
    assert_eq!(said(&ends("completed"), "Explorer: Read README.md first line", Some(&input)), Some(HelperFrame::CallEnded { ok: true }));
    assert_eq!(said(&ends("failed"), "Explorer: Read README.md first line", Some(&input)), Some(HelperFrame::CallEnded { ok: false }));
}

#[test]
fn a_frame_that_only_looks_like_the_launch_or_the_end_is_left_as_it_came() {
    let input = task_input();
    let launch = running_apart();
    // A call that asked for no helper: the words of another call's answer may be the same, and its end is no helper's.
    for other in [json!({"command": "echo Running in background"}), json!({}), json!({"subagent_type": "   "}), json!({"description": "no kind", "prompt": "no kind"})] {
        assert_eq!(said(&launch, "Shell", Some(&other)), None, "{other}");
        assert_eq!(said(&ends("completed"), "Shell", Some(&other)), None, "{other}");
    }
    assert_eq!(said(&launch, "Explorer: Read README.md first line", None), None, "a frame that comes with no call before it");
    assert_eq!(said(&ends("completed"), "Explorer: Read README.md first line", None), None, "an end that comes with no call before it");
    // Other words of the same status, an answer that says nothing, and a frame of another status.
    for words in ["Running", "running in the background", "Running in background, 2 left", "", "Started"] {
        let mut other = launch.clone();
        other["content"] = json!([{"type": "content", "content": {"type": "text", "text": words}}]);
        assert_eq!(said(&other, "Explorer: Read README.md first line", Some(&input)), None, "{words:?}");
    }
    let mut empty = launch.clone();
    empty.as_object_mut().unwrap().remove("content");
    assert_eq!(said(&empty, "Explorer: Read README.md first line", Some(&input)), None, "no words to read");
    for status in ["pending", "cancelled", ""] {
        let mut other = launch.clone();
        other["status"] = json!(status);
        assert_eq!(said(&other, "Explorer: Read README.md first line", Some(&input)), None, "the words of a launch on a call that is {status:?}");
    }
    // The same words on a call that has ended are the end of the call: it says what it says, and the launch is not read twice.
    let mut over = launch.clone();
    over["status"] = json!("completed");
    assert_eq!(said(&over, "Explorer: Read README.md first line", Some(&input)), Some(HelperFrame::CallEnded { ok: true }));
    // The frame that names the helper's own session says no state; the call's first frame is no `tool_call_update`; a call still at work and one with no status end nothing.
    let session = json!({"sessionUpdate": "tool_call_update", "toolCallId": CALL, "name": "Task", "_meta": {"subagent_session_info": {"session_id": "3da324de-2c7a-41e3-ba2c-cb4a6ff61c34", "message_start_index": 0}}});
    assert_eq!(said(&session, "Explorer: Read README.md first line", Some(&input)), None);
    let began = json!({"sessionUpdate": "tool_call", "toolCallId": CALL, "title": "Explorer: Read README.md first line", "kind": "other", "name": "Task", "status": "pending", "rawInput": input});
    assert_eq!(said(&began, "Explorer: Read README.md first line", Some(&input)), None);
    assert_eq!(said(&ends("in_progress"), "Explorer: Read README.md first line", Some(&input)), None, "a call at work ends nothing");
    assert_eq!(said(&ends("pending"), "Explorer: Read README.md first line", Some(&input)), None);
}

#[test]
fn no_other_card_reads_the_frames_of_droids_task_call() {
    let input = task_input();
    for vendor in [VendorId::Claude, VendorId::Codex, VendorId::Cursor, VendorId::Dsh, VendorId::Gemini, VendorId::Grok, VendorId::OpenCode] {
        for frame in [running_apart(), ends("completed")] {
            let read = vendor.spec().acp_quirks.helper_frame(&frame, Some(Earlier { title: "Explorer: Read README.md first line", input: Some(&input) }));
            assert!(!matches!(read, Some(HelperFrame::Launched { .. } | HelperFrame::CallEnded { .. })), "{vendor:?} read {frame}: {read:?}");
        }
    }
}
