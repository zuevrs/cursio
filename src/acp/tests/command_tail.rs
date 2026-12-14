//! What a command that is at work tells of what it has printed so far (`fix186` t3, b765): the last lines of it, once for each change, and nothing from
//! the words that an agent puts in the call's content when it begins, nor from a call that is over or is no command. The row of the Thread shows them.

use super::hostile::at_work;
use super::*;

fn printed(lines: &[&str]) -> Value {
    json!([{"type": "content", "content": {"type": "text", "text": lines.join("\n")}}])
}

/// What the window was told of what call `c1` has printed, one list of lines for each telling.
fn tails(told: &[chat::Event]) -> Vec<Vec<String>> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Output { id, lines } if id == "c1" => Some(
                lines
                    .iter()
                    .map(|line| match line {
                        chat::Detail::Output(text) => text.clone(),
                        other => format!("{other:?}"),
                    })
                    .collect(),
            ),
            _ => None,
        })
        .collect()
}

fn begins(talk: &mut Talk, kind: &str, content: Value) {
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": "cargo build", "kind": kind, "status": "in_progress", "content": content}));
}

fn goes_on(talk: &mut Talk, content: Value) {
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "in_progress", "content": content}));
}

// MENDED to the new fact: what the window is told of a command at work is the last `chat::LIVE_LINES` lines of what it printed, which its open box follows and is read back through, and no longer
// the last five: the five are what the shut row shows of them (`chat::tail_of`, `window_tests/command_tail.rs`). MENDED again: where more were printed than that, the telling begins with how many
// lines are left out (`chat::live_told`), so that the box does not say that it holds all of what was printed.
#[test]
fn a_command_at_work_tells_the_last_hundred_lines_it_has_printed_each_time_they_change_and_not_the_words_it_began_with() {
    let mut talk = at_work();
    // What Claude Code's adapter puts in the content of a command when it begins is a description of it, and no print.
    begins(&mut talk, "execute", printed(&["Build the release binary"]));
    assert!(tails(&talk.heard()).is_empty(), "the words it began with are not what it printed");
    goes_on(&mut talk, printed(&["   Compiling a v1.0.0", "   Compiling b v2.0.0"]));
    assert_eq!(tails(&talk.heard()), [["   Compiling a v1.0.0", "   Compiling b v2.0.0"]], "what it has printed is told as it goes");
    let eight: Vec<String> = (1..=8).map(|n| format!("   Compiling crate{n}")).collect();
    let eight_lines: Vec<&str> = eight.iter().map(String::as_str).collect();
    goes_on(&mut talk, printed(&eight_lines));
    assert_eq!(tails(&talk.heard()), std::slice::from_ref(&eight), "eight lines are all told: the bound is a hundred");
    goes_on(&mut talk, printed(&eight_lines));
    assert!(tails(&talk.heard()).is_empty(), "the same lines are not told again");
    // More than the bound: the end of them is what is told.
    let many: Vec<String> = (1..=130).map(|n| format!("   Compiling crate{n}")).collect();
    goes_on(&mut talk, printed(&many.iter().map(String::as_str).collect::<Vec<_>>()));
    let told = tails(&talk.heard());
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].len(), chat::LIVE_LINES + 1, "the last hundred of a hundred and thirty, and the count of the thirty before them");
    assert_eq!((told[0].first().map(String::as_str), told[0].get(1).map(String::as_str), told[0].last().map(String::as_str)), (Some("Left(30)"), Some("   Compiling crate31"), Some("   Compiling crate130")));
    // It ends: the window is told how it ended, and no tail comes after the end.
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed", "content": printed(&eight_lines)}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::ToolEnded { id, ok: true, .. } if id == "c1")), "{told:?}");
    assert!(tails(&told).is_empty(), "a call that is over tells no tail: {told:?}");
}

#[test]
fn what_the_terminal_of_a_command_streams_is_its_tail_where_the_call_has_no_content() {
    let mut talk = at_work();
    begins(&mut talk, "execute", json!([]));
    assert!(tails(&talk.heard()).is_empty());
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "in_progress", "_meta": {"terminal_output_delta": "one\ntwo\n"}}));
    assert_eq!(tails(&talk.heard()), [["one", "two"]]);
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "in_progress", "_meta": {"terminal_output_delta": "three\n"}}));
    assert_eq!(tails(&talk.heard()), [["one", "two", "three"]], "the stream is told whole as far as the bound lets");
}

#[test]
fn a_call_that_is_no_command_tells_no_tail_however_much_it_prints() {
    let mut talk = at_work();
    begins(&mut talk, "read", json!([]));
    talk.heard();
    goes_on(&mut talk, printed(&["fn main() {}", "// more"]));
    assert!(tails(&talk.heard()).is_empty(), "only a command shows what it prints while it goes on");
}

/// Grok Build says what a command is for in a telling of its own, with no status, before the card that asks for leave to run it. The status of a call that was given
/// none is `pending`, and a call that has not run has printed nothing: those words are no tail, and the tail begins with the first telling that says the call runs.
#[test]
fn a_command_that_waits_for_leave_tells_no_tail_from_the_words_that_say_what_it_is_for() {
    let mut talk = at_work();
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": "run_terminal_command", "rawInput": {"command": "ls -la"}}));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "kind": "execute", "content": printed(&["List workspace contents"])}));
    assert!(tails(&talk.heard()).is_empty(), "a call with no status has not run, so its words say what it is for");
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "pending", "content": printed(&["List workspace contents, hidden files too"])}));
    assert!(tails(&talk.heard()).is_empty(), "nor has one that says `pending`");
    goes_on(&mut talk, printed(&["total 0", "drwxr-xr-x  2 user  wheel  64 ."]));
    assert_eq!(tails(&talk.heard()), [["total 0", "drwxr-xr-x  2 user  wheel  64 ."]], "what it prints once it runs is the tail");
}

/// Hostile: what the same words are when the call says it has run, or has nothing to say, or ends at once.
#[test]
fn the_words_of_a_command_that_has_begun_are_a_tail_and_those_of_one_that_never_ran_are_not() {
    // The command's own result in `rawOutput` says it ran, whatever its status says (or does not).
    let mut talk = at_work();
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": "run_terminal_command", "kind": "execute"}));
    talk.heard();
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "content": printed(&["one", "two"]), "rawOutput": "one\ntwo"}));
    assert_eq!(tails(&talk.heard()), [["one", "two"]], "a telling with the result is print");
    // A command whose content is empty says nothing, with a status or without.
    let mut talk = at_work();
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": "run_terminal_command", "kind": "execute"}));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "content": []}));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "in_progress", "content": []}));
    assert!(tails(&talk.heard()).is_empty(), "no words are no tail");
    // A command that fails at once, with its words only, ends the row and tells no tail.
    let mut talk = at_work();
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": "run_terminal_command", "kind": "execute"}));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "failed", "content": printed(&["sh: nope: command not found"])}));
    let told = talk.heard();
    assert!(tails(&told).is_empty(), "a call that is over tells no tail: {told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::ToolEnded { id, ok: false, .. } if id == "c1")), "{told:?}");
}
