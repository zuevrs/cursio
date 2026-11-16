//! What a command printed with carriage returns in it (b1811): a line that it drew over, as a progress bar does, comes to its last state before anything reads it, so the
//! row of the call says `progress 100%` and not every state laid end to end. What an agent says in a message of its own keeps its way (a return that stands alone is
//! dropped, `wire::inert`).

use super::*;
use crate::acp::Detail;
use crate::escapes::{Fg, Inked, Style};

const ESC: &str = "\u{1b}";

/// A Thread begun, with what the window was told so far taken away.
fn thread() -> Talk {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

/// An update of a session as the reader makes it of the line that the agent sent.
fn read(update: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": update}}).to_string();
    let Some(Message::Notice { params, .. }) = parse(&line) else { panic!("a notice") };
    params["update"].clone()
}

/// The last word of a command that printed `output`.
fn ended(id: &str, output: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": output}}]})
}

/// The words of the first block of what a call printed, as the reader leaves them.
fn words_of_ended(output: &str) -> String {
    read(ended("k1", output))["content"][0]["content"]["text"].as_str().expect("words").to_string()
}

/// What the Thread was told that a call printed, line by line.
fn printed_by(told: &[chat::Event], id: &str) -> Vec<String> {
    let Some(chat::Event::ToolEnded { details, .. }) = told.iter().find(|event| matches!(event, chat::Event::ToolEnded { id: ended, .. } if ended == id)) else {
        panic!("the call {id} ended: {told:?}")
    };
    details.iter().filter_map(|detail| if let Detail::Output(line) = detail { Some(line.clone()) } else { None }).collect()
}

#[test]
fn a_bar_that_a_command_draws_over_with_returns_is_its_last_state_in_the_row_of_the_call() {
    let mut talk = thread();
    talk.update(call("k1", "curl -#", "execute", "in_progress"));
    talk.update(ended("k1", "progress 10%\rprogress 40%\rprogress 100%\ndone"));
    assert_eq!(printed_by(&talk.heard(), "k1"), ["progress 100%", "done"]);
}

#[test]
fn a_bar_of_a_hundred_states_is_cut_after_its_last_state_and_not_before_it() {
    // A row keeps 160 letters of a line (`MOST_LINE`). A bar that was drawn a hundred times is 2,800 letters of states that were written over: the cut must be made
    // of the one that stands, or the row would say state 5, cut short, for a download that is done.
    let bar = (1..=100).map(|n| format!("downloading {n:>3}% of 4.2 MiB")).collect::<Vec<_>>().join("\r");
    assert!(bar.len() > 2_000, "{}", bar.len());
    let mut talk = thread();
    talk.update(call("k1", "curl -#", "execute", "in_progress"));
    talk.update(ended("k1", &format!("{bar}\r\nsaved\n")));
    assert_eq!(printed_by(&talk.heard(), "k1"), ["downloading 100% of 4.2 MiB", "saved"]);
}

#[test]
fn what_a_result_says_apart_from_its_content_is_read_the_same_way() {
    // `rawOutput`, where Claude Code, OpenCode and the shared words say what a command printed.
    let update = read(json!({"sessionUpdate": "tool_call_update", "toolCallId": "k1", "status": "completed", "rawOutput": {"stdout": "a 10%\ra 100%\n", "exitCode": 0}}));
    assert_eq!(update["rawOutput"]["stdout"], "a 100%\n");
    let update = read(json!({"sessionUpdate": "tool_call", "toolCallId": "k1", "title": "x", "kind": "execute", "status": "completed", "rawOutput": "b 10%\rb 100%"}));
    assert_eq!(update["rawOutput"], "b 100%");
}

#[test]
fn a_return_that_writes_over_nothing_and_a_break_that_has_one_are_left_alone() {
    assert_eq!(words_of_ended("one\r\ntwo\r\n"), "one\r\ntwo\r\n", "a return before a break is a part of the break");
    assert_eq!(words_of_ended("two\r"), "two", "a return at the end of the words writes over none of them");
    assert_eq!(words_of_ended("a\r\rb"), "b", "two returns in a row write over once");
    assert_eq!(words_of_ended("a\nb\rc\nd"), "a\nc\nd", "a line is written over by its own returns and no other's");
    assert_eq!(words_of_ended("a\rb\r\nc"), "b\r\nc", "a line is written over up to the break that ends it, and the break stays");
    assert_eq!(words_of_ended("a\r\u{7}"), "a", "a bell writes over nothing");
    assert_eq!(words_of_ended("plain words\n"), "plain words\n");
}

#[test]
fn only_what_a_call_printed_is_read_by_its_returns_and_the_agents_own_words_keep_their_way() {
    // The message of the agent, its thought, and the title and the input of a call: a return that stands alone is dropped, as it was.
    assert_eq!(read(said("a\rb"))["content"]["text"], "ab");
    let update = read(json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "p\rq"}}));
    assert_eq!(update["content"]["text"], "pq");
    let update = read(json!({"sessionUpdate": "tool_call", "toolCallId": "k1", "title": "echo a\rb", "kind": "execute", "status": "in_progress", "rawInput": {"command": "x\ry"}}));
    assert_eq!((update["title"].as_str(), update["rawInput"]["command"].as_str()), (Some("echo ab"), Some("xy")));
}

#[test]
fn the_colours_of_a_bar_are_those_of_its_last_state_and_every_state_says_its_own() {
    let update = read(ended("k1", &format!("{ESC}[31m10%{ESC}[0m\r{ESC}[31m100%{ESC}[0m\ndone")));
    assert_eq!(update["content"][0]["content"]["text"], "100%\ndone");
    let table: Vec<Inked> = serde_json::from_value(update[crate::acp::wire::INK].clone()).expect("the table is beside the words");
    assert_eq!(table, vec![Inked { text: "100%".to_string(), runs: vec![(0, 4, Style { fg: Fg::Ansi(1), ..Style::default() })] }]);
}

/// An update of a call that says, as it goes, a piece of what it prints (`_meta.terminal_output`, the shape of the agents that stream a terminal).
fn streamed(id: &str, key: &str, piece: Value) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "_meta": {key: piece}})
}

#[test]
fn what_a_command_streams_keeps_its_returns_in_each_shape_that_agents_say_it_in() {
    // A bar is drawn across the pieces: the return that ends one and the one that begins the next write over the end of the line before them, so both stay; the escapes and the
    // other controls of a piece are still taken away.
    let piece = read(streamed("k1", "terminal_output", json!({"terminal_id": "t1", "data": "\rprogress 40%\r\u{7}"})));
    assert_eq!(piece["_meta"]["terminal_output"]["data"], "\rprogress 40%\r");
    assert_eq!(read(streamed("k1", "terminal_output_delta", json!("progress 10%\r")))["_meta"]["terminal_output_delta"], "progress 10%\r");
    assert_eq!(read(streamed("k1", "mcp_output_delta", json!({"output": format!("{ESC}[2Kdone\r")})))["_meta"]["mcp_output_delta"]["output"], "done\r");
    // What stands beside the pieces is read as it always was: the id of the terminal has no return in it to keep, and another key of `_meta` is not a piece.
    let beside = read(json!({"sessionUpdate": "tool_call_update", "toolCallId": "k1", "_meta": {"claudeCode": {"toolName": "Bash\r"}, "terminal_output": {"data": "a\r"}}}));
    assert_eq!((beside["_meta"]["claudeCode"]["toolName"].as_str(), beside["_meta"]["terminal_output"]["data"].as_str()), (Some("Bash"), Some("a\r")));
}

#[test]
fn the_pieces_of_a_bar_that_a_command_streams_make_one_line_that_the_row_reads_by_its_last_state() {
    let mut talk = thread();
    talk.update(call("k1", "curl -#", "execute", "in_progress"));
    for piece in ["progress 10%\r", "progress 40%\r", "progress 100%\n"] {
        talk.update(streamed("k1", "terminal_output", json!({"terminal_id": "t1", "data": piece})));
    }
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "k1", "status": "completed"}));
    // Mended to the new fact (a line is held by the state that stands on it, before it is cut, whichever way it came: `transcript::held_line`): the returns were in the line that the Thread was
    // told, and the row said the state that follows the last of them (`chat_tools::strip_ansi`) where it was drawn; the Thread is told that state now, and `streamed_bar_whole` holds the same for a
    // bar of a hundred states, which was cut before its returns were read.
    assert_eq!(printed_by(&talk.heard(), "k1"), ["progress 100%"]);
}
