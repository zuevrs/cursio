//! What the row of a Droid command says of its result: what the command printed and, where it failed, its code. Droid writes its result for its model, `done\n\n\n[Process exited with code 0]`, and the card says
//! what those words are (`VendorAcpQuirks::command_result`): the line that ends them is the command's code and no output of it, and `Command completed successfully` is the words for a command that printed
//! nothing. The frames are those of `droid-2026-12-10-history` (the call, and the update that tells its result), with the code and the words of a command that failed.

use super::*;
use crate::vendors::VendorId;

/// The call of a command as Droid tells it when it begins, and the update that ends it with `words` as its result, in `status`.
fn call(id: &str, command: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call", "toolCallId": id, "title": command, "kind": "execute", "name": "Execute", "status": "pending",
        "rawInput": {"command": command, "summary": "Run it", "riskLevel": "low"},
    })
}

fn result(id: &str, status: &str, words: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call_update", "toolCallId": id, "name": "Execute", "status": status,
        "rawOutput": words, "content": [{"type": "content", "content": {"type": "text", "text": words}}],
    })
}

/// A transcript that reads what Droid says as Droid's card says it.
fn droid() -> Transcript {
    let mut transcript = Transcript::default();
    transcript.quirks = Some(VendorId::Droid.spec().acp_quirks);
    transcript
}

/// What the window is told of the end of the call: whether it went well, the lines that it printed and the code that it ended with, if one.
fn end_of(draws: &[Draw]) -> (bool, Vec<String>, Option<i32>) {
    let ended: Vec<_> = draws
        .iter()
        .filter_map(|draw| match draw {
            Draw::Ended { ok, details, .. } => Some((*ok, details)),
            _ => None,
        })
        .collect();
    assert_eq!(ended.len(), 1, "one end: {draws:?}");
    let (ok, details) = ended[0];
    let lines = details
        .iter()
        .filter_map(|detail| match detail {
            Detail::Output(line) => Some(line.clone()),
            _ => None,
        })
        .collect();
    let code = details.iter().find_map(|detail| match detail {
        Detail::Exit(code) => Some(*code),
        _ => None,
    });
    (ok, lines, code)
}

/// A command that is run and ends with `words` in `status`: the end of its row.
fn runs(command: &str, status: &str, words: &str) -> (bool, Vec<String>, Option<i32>) {
    let mut transcript = droid();
    transcript.update(&call("T1", command));
    end_of(&transcript.update(&result("T1", status, words)))
}

#[test]
fn a_command_that_went_well_shows_what_it_printed_and_not_the_line_that_ends_the_words() {
    let (ok, lines, code) = runs("echo done", "completed", "done\n\n\n[Process exited with code 0]");
    assert!(ok);
    assert_eq!(lines, ["done"]);
    assert_eq!(code, None, "a code of nothing is not said");
    let (_, lines, _) = runs("ls", "completed", "hello.txt\nnotes.md\n\n\n[Process exited with code 0]");
    assert_eq!(lines, ["hello.txt", "notes.md"]);
}

#[test]
fn a_command_that_printed_nothing_shows_no_lines() {
    let (ok, lines, code) = runs("sleep 1", "completed", "Command completed successfully\n\n[Process exited with code 0]");
    assert!(ok);
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(code, None);
}

#[test]
fn a_command_that_failed_says_its_code_after_what_it_printed() {
    for status in ["completed", "failed"] {
        let (_, lines, code) = runs("ls nope", status, "ls: nope: No such file or directory\n\n\n[Process exited with code 1]");
        assert_eq!(lines, ["ls: nope: No such file or directory"], "{status}");
        assert_eq!(code, Some(1), "{status}");
    }
    let (_, lines, code) = runs("nope", "completed", "\n\n[Process exited with code 127]");
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(code, Some(127), "a code is said where nothing was printed");
}

#[test]
fn words_that_do_not_end_in_that_line_are_shown_as_they_came() {
    let (_, lines, code) = runs("echo done", "completed", "done\n[Process exited with code 0] and more");
    assert_eq!(lines, ["done", "[Process exited with code 0] and more"]);
    assert_eq!(code, None);
}

#[test]
fn a_command_that_a_loaded_session_tells_as_completed_before_its_result_gets_the_same_row() {
    let mut transcript = droid();
    let first = json!({
        "sessionUpdate": "tool_call", "toolCallId": "T2", "title": "echo done", "kind": "execute", "name": "Execute", "status": "completed",
        "rawInput": {"command": "echo done", "summary": "Print done to terminal", "riskLevel": "low"},
    });
    let (_, bare, _) = end_of(&transcript.update(&first));
    assert!(bare.is_empty(), "{bare:?}");
    let (ok, lines, code) = end_of(&transcript.update(&result("T2", "completed", "done\n\n\n[Process exited with code 0]")));
    assert!(ok);
    assert_eq!(lines, ["done"]);
    assert_eq!(code, None);
}

#[test]
fn an_agent_that_says_no_such_thing_is_shown_as_it_said_it() {
    let mut transcript = Transcript::default();
    transcript.quirks = Some(VendorId::Claude.spec().acp_quirks);
    transcript.update(&call("T1", "echo done"));
    let (_, lines, code) = end_of(&transcript.update(&result("T1", "completed", "done\n\n\n[Process exited with code 0]")));
    assert_eq!(lines, ["done", "[Process exited with code 0]"]);
    assert_eq!(code, None);
}
