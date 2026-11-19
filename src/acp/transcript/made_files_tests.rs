//! The files that a call makes (b2595). The diff of a file that was not there says `oldText: null`, and so does the diff of one that an agent overwrites whole (Claude Code's `Write` does not read the file
//! first), so the diffs say nothing of which it was. A call is told of before the agent writes, and the engine runs where the agent does: what is on the disk when a file's diff is first told says whether the
//! file is a new one, and the window is told so (`Draw::Made`), to take it away when the turn is undone and not leave it empty.

use super::*;
use serde_json::{Value, json};

/// What the agent says of the call `id`, a write of `path` whose old text is `old`: `update` is what it is told with (`tool_call` or `tool_call_update`).
fn write(update: &str, id: &str, status: &str, path: &str, old: Value) -> Value {
    json!({
        "sessionUpdate": update, "toolCallId": id, "title": "Write", "kind": "edit", "status": status,
        "content": [{"type": "diff", "path": path, "oldText": old, "newText": "made by the agent\n"}],
    })
}

/// The files that the draws say a call made: the call and the path.
fn made_of(draws: &[Draw]) -> Vec<(String, String)> {
    draws.iter().filter_map(|draw| if let Draw::Made { id, path } = draw { Some((id.clone(), path.clone())) } else { None }).collect()
}

#[test]
fn a_file_that_is_not_there_when_its_diff_is_first_told_is_made_by_the_call_and_one_that_is_there_is_not() {
    let dir = crate::testkit::scratch::fresh("made-files-told");
    std::fs::write(dir.join("there.txt"), "what was there\n").unwrap();
    let (there, new) = (dir.join("there.txt").to_string_lossy().into_owned(), dir.join("new.txt").to_string_lossy().into_owned());
    let mut transcript = Transcript::default();
    // An overwrite of a file that is there says no old text, as the making of a new one does: the disk is what tells them apart.
    assert!(made_of(&transcript.update(&write("tool_call", "o1", "pending", &there, Value::Null))).is_empty(), "a file that is there is overwritten, and not made");
    let first = transcript.update(&write("tool_call", "m1", "pending", &new, Value::Null));
    assert_eq!(made_of(&first), [("m1".to_string(), new.clone())], "a file that is not there is made");
    // It is told once: the call is told of again when it ends, and the file may be there by then.
    std::fs::write(dir.join("new.txt"), "made by the agent\n").unwrap();
    assert!(made_of(&transcript.update(&write("tool_call_update", "m1", "completed", &new, Value::Null))).is_empty(), "and told once");
    assert!(made_of(&transcript.update(&write("tool_call_update", "o1", "completed", &there, Value::Null))).is_empty());
}

#[test]
fn what_is_not_told_as_a_file_that_is_not_there_is_not_told_as_made() {
    let dir = crate::testkit::scratch::fresh("made-files-shapes");
    let missing = dir.join("missing.txt").to_string_lossy().into_owned();
    let mut transcript = Transcript::default();
    // An edit says its old text, and an empty old text is the text of a file that is there and empty: neither is a file that was not there.
    assert!(made_of(&transcript.update(&write("tool_call", "e1", "pending", &missing, json!("old\n")))).is_empty(), "an edit has old text");
    assert!(made_of(&transcript.update(&write("tool_call", "e2", "pending", &missing, json!("")))).is_empty(), "an empty old text is the text of a file");
    // A path that is not whole is no place on this disk that can be looked at from here.
    assert!(made_of(&transcript.update(&write("tool_call", "r1", "pending", "NOTES.md", Value::Null))).is_empty(), "a path that names no folder is not looked for");
    // A call that is told of for the first time after the file was written has nothing to tell it by.
    std::fs::write(dir.join("late.txt"), "made by the agent\n").unwrap();
    let late = dir.join("late.txt").to_string_lossy().into_owned();
    assert!(made_of(&transcript.update(&write("tool_call", "l1", "completed", &late, Value::Null))).is_empty(), "a file that is there at the first telling is not told as made");
}
