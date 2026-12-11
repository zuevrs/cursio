//! A call that ended with nothing under it and says what it printed in a telling AFTER its end is told to end once more, with the words. A session that an agent tells again says a command as
//! completed and what it printed in the update that follows (Codex's adapter: `_meta.terminal_output_delta` with the exit; Droid: the `content` of the next update), and the Thread had left the row
//! with no words of what it printed, as a live one has. The frames are those of `codex-2026-12-10-history-reopen` and `droid-2026-12-10-history-reopen`.

use super::*;

/// What a window is told of the ends in `draws`: the call, whether it went well, and the lines under it.
fn ends(draws: &[Draw]) -> Vec<(String, bool, Vec<Detail>)> {
    draws
        .iter()
        .filter_map(|draw| match draw {
            Draw::Ended { id, ok, details, .. } => Some((id.clone(), *ok, details.clone())),
            _ => None,
        })
        .collect()
}

/// The words of the lines that a call printed.
fn printed(details: &[Detail]) -> Vec<&str> {
    details
        .iter()
        .filter_map(|detail| match detail {
            Detail::Output(line) => Some(line.as_str()),
            _ => None,
        })
        .collect()
}

/// Codex's adapter tells a command of a loaded session as completed, with the block that names its terminal and no words.
fn codex_command(id: &str, status: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call", "toolCallId": id, "name": "exec_command", "kind": "execute", "title": "echo done", "status": status,
        "content": [{"type": "terminal", "terminalId": id}],
        "rawInput": {"command": "echo done", "cwd": "/tmp/work"},
        "_meta": {"terminal_info": {"cwd": "/tmp/work", "terminal_id": id}},
    })
}

/// What the same adapter tells right after it: the words, and how the command ended.
fn codex_output(id: &str, words: &str, code: i64) -> Value {
    json!({
        "sessionUpdate": "tool_call_update", "toolCallId": id,
        "_meta": {"terminal_output_delta": {"data": words, "terminal_id": id}, "terminal_exit": {"exit_code": code, "signal": null, "terminal_id": id}},
    })
}

#[test]
fn a_command_that_codex_tells_as_completed_before_its_output_is_told_to_end_again_with_the_output() {
    let mut transcript = Transcript::default();
    let first = ends(&transcript.update(&codex_command("T1", "completed")));
    assert_eq!(first.len(), 1, "{first:?}");
    assert!(first[0].1 && first[0].2.is_empty(), "the end that the call tells itself has no words: {first:?}");
    let later = ends(&transcript.update(&codex_output("T1", "done\n", 0)));
    assert_eq!(later.len(), 1, "what it printed ends the row once more: {later:?}");
    assert_eq!(later[0].0, "T1");
    assert!(later[0].1);
    assert_eq!(printed(&later[0].2), ["done"], "{later:?}");
}

#[test]
fn a_command_that_failed_is_told_again_as_one_that_failed_with_what_it_printed() {
    let mut transcript = Transcript::default();
    let first = ends(&transcript.update(&codex_command("T1", "failed")));
    assert_eq!(first.len(), 1, "{first:?}");
    let later = ends(&transcript.update(&codex_output("T1", "no such file\n", 1)));
    assert_eq!(later.len(), 1, "{later:?}");
    assert!(!later[0].1, "it did not go well and the second end says so: {later:?}");
    assert_eq!(printed(&later[0].2), ["no such file"]);
    assert!(later[0].2.iter().any(|detail| matches!(detail, Detail::Exit(1))), "{later:?}");
}

#[test]
fn a_command_that_a_job_of_the_roster_ended_is_told_again_with_the_exit_that_its_own_word_brings() {
    let mut transcript = Transcript::default();
    transcript.update(&codex_command("T1", "in_progress"));
    let first = ends(&transcript.end_call("T1", false));
    assert_eq!(first.len(), 1, "{first:?}");
    assert!(first[0].2.is_empty(), "the roster says no code: {first:?}");
    let own = json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "T1", "status": "failed",
        "_meta": {"terminal_exit": {"exit_code": 143, "signal": null, "terminal_id": "T1"}},
    });
    let later = ends(&transcript.update(&own));
    assert_eq!(later.len(), 1, "the code that comes after the end is told: {later:?}");
    assert!(later[0].2.iter().any(|detail| matches!(detail, Detail::Exit(143))), "{later:?}");
    assert!(ends(&transcript.update(&own)).is_empty(), "the same word again says nothing new");
}

#[test]
fn droid_tells_what_a_command_printed_in_the_update_after_the_call() {
    let mut transcript = Transcript::default();
    let call = json!({
        "sessionUpdate": "tool_call", "toolCallId": "T2", "title": "echo done", "kind": "execute", "name": "Execute", "status": "completed",
        "rawInput": {"command": "echo done", "summary": "Print done to terminal", "riskLevel": "low"},
    });
    let first = ends(&transcript.update(&call));
    assert_eq!(first.len(), 1, "{first:?}");
    assert!(first[0].2.is_empty(), "{first:?}");
    let words = "done\n\n\n[Process exited with code 0]";
    let after = json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "T2", "name": "Execute", "status": "completed",
        "rawOutput": words, "content": [{"type": "content", "content": {"type": "text", "text": words}}],
    });
    let later = ends(&transcript.update(&after));
    assert_eq!(later.len(), 1, "{later:?}");
    assert!(printed(&later[0].2).contains(&"done"), "{later:?}");
}

#[test]
fn a_telling_that_adds_nothing_to_a_bare_end_tells_no_end() {
    let mut transcript = Transcript::default();
    assert_eq!(ends(&transcript.update(&codex_command("T1", "completed"))).len(), 1);
    // The same block said again, and the input said again: nothing was printed, so there is nothing to say.
    assert!(ends(&transcript.update(&codex_command("T1", "completed"))).is_empty());
    let silent = json!({"sessionUpdate": "tool_call_update", "toolCallId": "T1", "status": "completed", "_meta": {"terminal_exit": {"exit_code": 0, "signal": null, "terminal_id": "T1"}}});
    assert!(ends(&transcript.update(&silent)).is_empty());
}

#[test]
fn a_call_that_ended_with_words_is_not_told_again_for_words_that_come_after() {
    let mut transcript = Transcript::default();
    let call = json!({
        "sessionUpdate": "tool_call", "toolCallId": "T1", "title": "Run ls", "kind": "execute", "status": "completed",
        "content": [{"type": "content", "content": {"type": "text", "text": "a.rs"}}],
    });
    let first = ends(&transcript.update(&call));
    assert_eq!(first.len(), 1);
    assert_eq!(printed(&first[0].2), ["a.rs"]);
    let more = json!({"sessionUpdate": "tool_call_update", "toolCallId": "T1", "content": [{"type": "content", "content": {"type": "text", "text": "b.rs"}}]});
    assert!(ends(&transcript.update(&more)).is_empty(), "the end that had words stands");
}

#[test]
fn output_that_comes_in_pieces_after_the_end_is_told_as_the_whole_of_what_has_come() {
    let mut transcript = Transcript::default();
    transcript.update(&codex_command("T1", "completed"));
    let one = ends(&transcript.update(&codex_output("T1", "one\n", 0)));
    assert_eq!(printed(&one[0].2), ["one"], "{one:?}");
    let two = ends(&transcript.update(&codex_output("T1", "two\n", 0)));
    assert_eq!(two.len(), 1, "{two:?}");
    assert_eq!(printed(&two[0].2), ["one", "two"], "{two:?}");
}
