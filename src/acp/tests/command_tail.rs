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

#[test]
fn a_command_at_work_tells_the_last_five_lines_it_has_printed_each_time_they_change_and_not_the_words_it_began_with() {
    let mut talk = at_work();
    // What Claude Code's adapter puts in the content of a command when it begins is a description of it, and no print.
    begins(&mut talk, "execute", printed(&["Build the release binary"]));
    assert!(tails(&talk.heard()).is_empty(), "the words it began with are not what it printed");
    goes_on(&mut talk, printed(&["   Compiling a v1.0.0", "   Compiling b v2.0.0"]));
    assert_eq!(tails(&talk.heard()), [["   Compiling a v1.0.0", "   Compiling b v2.0.0"]], "what it has printed is told as it goes");
    let eight: Vec<String> = (1..=8).map(|n| format!("   Compiling crate{n}")).collect();
    let eight: Vec<&str> = eight.iter().map(String::as_str).collect();
    goes_on(&mut talk, printed(&eight));
    assert_eq!(
        tails(&talk.heard()),
        [["   Compiling crate4", "   Compiling crate5", "   Compiling crate6", "   Compiling crate7", "   Compiling crate8"]],
        "only the last five lines"
    );
    goes_on(&mut talk, printed(&eight));
    assert!(tails(&talk.heard()).is_empty(), "the same lines are not told again");
    // It ends: the window is told how it ended, and no tail comes after the end.
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed", "content": printed(&eight)}));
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
