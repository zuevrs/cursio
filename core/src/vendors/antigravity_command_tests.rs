//! What the row of a command of Antigravity says: what the command printed and the code it ended with, and none of the header that the agent writes before them for its model. The words here are the
//! ones of its real runs (`src/acp/tests/captures/antigravity-*`): the same text is in the content of the call and in `rawOutput.output`, the code is in `rawOutput.exit_code`.

use super::VendorAcpQuirks;
use super::antigravity::ACP_QUIRKS;
use serde_json::{Value, json};

fn block(words: &str) -> Value {
    json!({"type": "content", "content": {"type": "text", "text": words}})
}

/// The result of a command as the agent says it: the header, the output behind it, the code, and the call's content that says the same words.
fn said(code: i32, printed: &str) -> (Vec<Value>, Value) {
    let words = format!("Created At: 2026-12-06T03:57:03+03:00\nCompleted At: 2026-12-06T03:57:05+03:00\nCommand exited with code {code}.\n\nCommand output:\n{printed}");
    (vec![block(&words)], json!({"output": words, "exit_code": code}))
}

fn normalized(content: &[Value], raw: &Value) -> Option<(Vec<Value>, Option<i32>)> {
    ACP_QUIRKS.normalize_shell_output(content, raw, None, "completed")
}

#[test]
fn a_command_that_printed_lines_says_the_lines_and_not_the_header_before_them() {
    let (content, raw) = said(0, "/tmp/work\r\nOK\r\n");
    let (kept, exit) = normalized(&content, &raw).expect("the header is read");
    assert_eq!(kept, vec![block("/tmp/work\r\nOK\r\n")], "what the command printed, as it printed it");
    assert_eq!(exit, Some(0));
}

#[test]
fn a_command_that_ended_with_a_code_says_it_and_prints_what_it_printed() {
    // SEEN: `ls` of a folder that is not there ends with 1 and the call is still `completed`.
    let (content, raw) = said(1, "total 0\r\n---\r\n");
    let (kept, exit) = normalized(&content, &raw).expect("the header is read");
    assert_eq!(kept, vec![block("total 0\r\n---\r\n")]);
    assert_eq!(exit, Some(1));
}

#[test]
fn a_command_that_printed_nothing_has_no_words_and_keeps_its_code() {
    for printed in ["", "\r\n"] {
        let (content, raw) = said(0, printed);
        let (kept, exit) = normalized(&content, &raw).expect("the header is read");
        assert!(kept.is_empty(), "{printed:?} is no output: {kept:?}");
        assert_eq!(exit, Some(0));
    }
    // The header with nothing at all behind the line that opens the output.
    let words = "Created At: 2026-12-06T03:57:03+03:00\nCompleted At: 2026-12-06T03:57:05+03:00\nCommand exited with code 3.\n\nCommand output:";
    let (kept, exit) = normalized(&[block(words)], &json!({"output": words, "exit_code": 3})).expect("the header is read");
    assert!(kept.is_empty(), "{kept:?}");
    assert_eq!(exit, Some(3));
}

#[test]
fn the_code_of_the_result_is_the_one_told_and_the_header_is_the_one_that_stands_in_when_there_is_none() {
    let (content, mut raw) = said(0, "x\r\n");
    raw["exit_code"] = json!(7);
    assert_eq!(normalized(&content, &raw).map(|(_, exit)| exit), Some(Some(7)), "the field of the result wins");
    raw.as_object_mut().unwrap().remove("exit_code");
    assert_eq!(normalized(&content, &raw).map(|(_, exit)| exit), Some(Some(0)), "the header says it where the field does not");
    // A result with no content of its own is read from `output`.
    assert_eq!(normalized(&[], &raw).map(|(kept, _)| kept), Some(vec![block("x\r\n")]));
}

#[test]
fn words_that_only_begin_like_the_header_are_left_as_they_are() {
    let (content, raw) = said(0, "x\r\n");
    let words = raw["output"].as_str().unwrap().to_string();
    // The command ended before it said anything.
    assert_eq!(normalized(&[block("")], &json!({"output": ""})), None);
    // No empty line, no `Command output:`, no code, a code that is no number, a header that is cut off.
    for broken in [
        words.replace("\n\nCommand output:", "\nCommand output:"),
        words.replace("Command output:", "Output:"),
        words.replace("code 0.", "code zero."),
        words.replace("Completed At: ", "Finished At: "),
        words.replace("Created At: ", "Started: "),
        words.lines().take(3).collect::<Vec<_>>().join("\n"),
        words.replace("Command output:\n", "Command output: "),
    ] {
        assert_eq!(normalized(&[block(&broken)], &json!({"output": broken, "exit_code": 0})), None, "{broken:?}");
    }
    // A result of another shape: other keys than the two, a content that is not the same words, a block that is not text.
    assert_eq!(normalized(&content, &json!({"output": words, "exit_code": 0, "stdout": "x"})), None);
    assert_eq!(normalized(&content, &json!({"stdout": words})), None);
    assert_eq!(normalized(&[block("something else")], &raw), None);
    assert_eq!(normalized(&[json!({"type": "diff", "path": "a", "newText": "b"})], &raw), None);
    // Another agent's result that a command made up of the same lines is not read: the header has to open the result's own words.
    let other = format!("$ cat log\n{words}");
    assert_eq!(normalized(&[block(&other)], &json!({"output": other, "exit_code": 0})), None);
}
