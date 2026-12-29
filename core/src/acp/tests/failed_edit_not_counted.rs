//! A call that failed made no change. The diff that an edit is first told with is the change that was asked for, and an agent that says only `failed` when it ends (no content with it) leaves that
//! diff on the call: it must not come out as lines of the finished row, which the card at the end of a turn counts and `Undo all` is asked to put back.

use super::*;

const LIB: &str = "/work/project/src/lib.rs";

/// The call as the adapter tells it before the file is touched: the diff, the file in `rawInput.file_path` and in `locations`.
fn pending_edit(id: &str, old: &str, new: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call", "toolCallId": id, "title": format!("Edit `{LIB}`"), "kind": "edit", "status": "pending",
        "rawInput": {"file_path": LIB, "old_string": old, "new_string": new},
        "content": [{"type": "diff", "path": LIB, "oldText": old, "newText": new}],
        "locations": [{"path": LIB}],
    })
}

/// How the call ends, as the window is told: whether it was made and what the finished row holds.
fn ended(transcript: &mut Transcript, update: Value) -> (bool, Vec<Detail>) {
    let ended: Vec<Draw> = transcript.update(&update).into_iter().filter(|draw| matches!(draw, Draw::Ended { .. })).collect();
    let [Draw::Ended { ok, details, .. }] = &ended[..] else { panic!("one end: {ended:?}") };
    (*ok, details.clone())
}

fn is_change(detail: &Detail) -> bool {
    matches!(detail, Detail::Added(_) | Detail::Removed(_))
}

#[test]
fn an_edit_that_failed_with_no_words_of_its_own_leaves_no_change_on_its_row_though_it_began_with_one() {
    let mut transcript = Transcript::default();
    transcript.update(&pending_edit("e1", "old line\n", "new line\n"));
    let (ok, details) = ended(&mut transcript, json!({"sessionUpdate": "tool_call_update", "toolCallId": "e1", "status": "failed"}));
    assert!(!ok);
    assert!(!details.iter().any(|detail| is_change(detail) || matches!(detail, Detail::File(_))), "a change that was not made is not on the row: {details:?}");
}

#[test]
fn an_edit_that_failed_says_its_own_words_and_no_change() {
    let mut transcript = Transcript::default();
    transcript.update(&pending_edit("e1", "old line\n", "new line\n"));
    let words = json!([{"type": "content", "content": {"type": "text", "text": "String to replace not found in file"}}]);
    let (ok, details) = ended(&mut transcript, json!({"sessionUpdate": "tool_call_update", "toolCallId": "e1", "status": "failed", "content": words}));
    assert!(!ok);
    assert!(details.iter().any(|detail| matches!(detail, Detail::Output(said) if said.contains("not found"))), "{details:?}");
    assert!(!details.iter().any(is_change), "{details:?}");
}

#[test]
fn an_edit_that_was_made_has_its_change_on_its_row_as_it_had() {
    let mut transcript = Transcript::default();
    transcript.update(&pending_edit("e1", "old line\n", "new line\n"));
    let (ok, details) = ended(&mut transcript, json!({"sessionUpdate": "tool_call_update", "toolCallId": "e1", "status": "completed"}));
    assert!(ok);
    assert_eq!(details, [Detail::File(LIB.into()), Detail::Removed("old line".into()), Detail::Added("new line".into())]);
}
