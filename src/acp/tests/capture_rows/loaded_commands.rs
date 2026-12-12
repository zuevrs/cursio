//! The two commands of a session that is loaded show what they printed, on the real wires of 2026-12-12 (`echo one`, then `echo two`, then `finished`): Droid 1.25.0, whose loaded session tells each command as a call
//! that has ended and the words in a second frame of the same call (the second start of `droid-2026-12-12-commands`), and codex-acp 2.13.0, which tells each as a call that has ended and puts the words and the exit in
//! the update after it (the frames of a real `session/load`, below). A loaded command whose row says nothing of what it printed was the fault of both.

use super::*;
use crate::acp::tests::command_result_words::{printed, row_after};
use serde_json::{Value, json};

/// The lines that the row of the call `id` says the command printed.
fn said_by(rig: &Rig, id: &str) -> Vec<String> {
    let rows = rows_of(&rig.log);
    let row = row_for(&rows, id).unwrap_or_else(|| panic!("{id} is a row of the Thread"));
    printed(row).into_iter().map(str::to_string).collect()
}

#[test]
fn both_commands_of_a_loaded_droid_session_show_what_they_printed() {
    let session = main_session(&steps_of(&read("droid-2026-12-12-commands")));
    let mut back = Rig::new(VendorId::Droid, Some(session));
    back.run(&steps_of(&read("droid-2026-12-12-commands-reopen")));
    assert_eq!(said_by(&back, "T1"), ["one"]);
    assert_eq!(said_by(&back, "T2"), ["two"]);
}

/// A command as `session/load` of codex-acp 2.13.0 tells it: ended, the program's terminal as its content and the command in its input.
fn codex_call(id: &str, command: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call", "toolCallId": id, "name": "exec_command", "kind": "execute", "title": command, "status": "completed",
        "content": [{"type": "terminal", "terminalId": id}],
        "rawInput": {"command": command, "cwd": "/tmp/work"},
        "_meta": {"terminal_info": {"cwd": "/tmp/work", "terminal_id": id}}
    })
}

/// What follows it: no status, no title, the words that the command printed and the code that it ended with.
fn codex_words(id: &str, words: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call_update", "toolCallId": id,
        "_meta": {
            "terminal_output_delta": {"data": words, "terminal_id": id},
            "terminal_exit": {"exit_code": 0, "signal": null, "terminal_id": id}
        }
    })
}

#[test]
fn both_commands_of_a_loaded_codex_session_show_what_they_printed() {
    let frames = [codex_call("T1", "echo one"), codex_words("T1", "one\n"), codex_call("T2", "echo two"), codex_words("T2", "two\n")];
    for (id, command, words) in [("T1", "echo one", "one"), ("T2", "echo two", "two")] {
        let row = row_after(VendorId::Codex, &frames, id);
        assert_eq!((row.title.as_str(), printed(&row), row.state.clone()), (command, vec![words], chat::ToolState::Done), "{:?}", row.details);
    }
}
