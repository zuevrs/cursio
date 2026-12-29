//! What the Thread says of a command that omp ran over `--mode rpc`, through the bridge that a Thread takes first: the lines that the command printed and its code, and none of the notices
//! that omp's `bash` writes behind them (the time it took, `Command exited with code N`) nor its line for no output. The frames are made by the test from the words of omp's `bash`
//! (`vendors::omp::rpc_shape_tests` has the shapes one by one); no recorded wire holds one of a command that took a second or failed.

use super::*;
use crate::acp::Detail;
use crate::acp::omp_rpc::{OmpRpcBridge, message_updates};
use crate::acp::wire::Message;

/// A Thread of omp that is in a turn.
fn in_a_turn() -> Talk {
    let mut talk = Talk::new(Options { omp_rpc: true, prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

/// The lines and the code that the row of a command has after omp ran it and said `result`, the way a call that went well or failed is said.
fn row_after(command: &str, result: Value, is_error: bool) -> Vec<Detail> {
    let (mut talk, mut bridge) = (in_a_turn(), OmpRpcBridge::new());
    let frames = [
        json!({"type": "tool_execution_start", "toolCallId": "t1", "toolName": "bash", "args": {"command": command}}),
        json!({"type": "tool_execution_end", "toolCallId": "t1", "toolName": "bash", "result": result, "isError": is_error}),
    ];
    for frame in frames {
        for message in bridge.from_rpc(&frame.to_string()).1 {
            let Message::Notice { params, .. } = message else { continue };
            talk.update(params["update"].clone());
        }
    }
    talk.heard()
        .into_iter()
        .find_map(|event| if let chat::Event::ToolEnded { details, .. } = event { Some(details) } else { None })
        .expect("the call ended")
}

/// The lines and the code that the row of a command has when the Thread goes back to the session and omp's own messages tell the call again: the call, and its result as omp stored it.
fn row_told_again(command: &str, result: Value, is_error: bool) -> Vec<Detail> {
    let mut talk = in_a_turn();
    let call = json!({"role": "assistant", "content": [{"type": "toolCall", "id": "t1", "name": "bash", "arguments": {"command": command}}]});
    let mut ended = json!({"role": "toolResult", "toolCallId": "t1", "toolName": "bash", "isError": is_error, "content": result["content"].clone()});
    ended["details"] = result["details"].clone();
    for message in [call, ended] {
        for update in message_updates(&message) {
            talk.update(update);
        }
    }
    talk.heard()
        .into_iter()
        .find_map(|event| if let chat::Event::ToolEnded { details, .. } = event { Some(details) } else { None })
        .expect("the call ended")
}

fn said(printed: &str, details: Value) -> Value {
    json!({"content": [{"type": "text", "text": printed}], "details": details})
}

fn lines(printed: &[&str]) -> Vec<Detail> {
    printed.iter().map(|line| Detail::Output(line.to_string())).collect()
}

#[test]
fn a_command_that_took_a_second_shows_its_lines_and_not_the_line_of_its_time() {
    let row = row_after("sleep 1; echo one", said("one\n\nWall time: 1.01 seconds", json!({"wallTimeMs": 1010})), false);
    assert_eq!(row, lines(&["one"]));
}

#[test]
fn a_command_that_failed_shows_its_lines_and_its_code_once() {
    let row = row_after("ls nope", said("ls: nope: No such file or directory\n\nCommand exited with code 1", json!({"exitCode": 1, "wallTimeMs": 12})), true);
    assert_eq!(row, [lines(&["ls: nope: No such file or directory"]), vec![Detail::Exit(1)]].concat());
}

#[test]
fn a_command_that_printed_nothing_shows_no_lines() {
    assert_eq!(row_after("true", said("(no output)", json!({"wallTimeMs": 3})), false), Vec::new());
    assert_eq!(row_after("false", said("(no output)\n\nCommand exited with code 1", json!({"exitCode": 1, "wallTimeMs": 3})), true), vec![Detail::Exit(1)]);
}

#[test]
fn a_command_whose_lines_are_long_keeps_its_end_and_loses_only_the_notice() {
    let long: String = (1..=400).map(|number| format!("line {number}\n")).collect();
    let row = row_after("seq 1 400", said(&format!("{long}\n\nWall time: 0.5 seconds"), json!({"wallTimeMs": 500})), false);
    assert!(row.contains(&Detail::Output("line 400".to_string())), "{row:?}");
    assert!(row.iter().all(|detail| !matches!(detail, Detail::Output(line) if line.starts_with("Wall time"))), "{row:?}");
}

#[test]
fn a_command_that_is_told_again_has_the_row_that_it_had_where_it_ran() {
    for (command, result, is_error, shown) in [
        ("sleep 1; echo one", said("one\n\nWall time: 1.01 seconds", json!({"wallTimeMs": 1010})), false, lines(&["one"])),
        (
            "ls nope",
            said("ls: nope: No such file or directory\n\nCommand exited with code 1", json!({"exitCode": 1, "wallTimeMs": 12})),
            true,
            [lines(&["ls: nope: No such file or directory"]), vec![Detail::Exit(1)]].concat(),
        ),
        ("true", said("(no output)", json!({"wallTimeMs": 3})), false, Vec::new()),
        ("false", said("(no output)\n\nCommand exited with code 1", json!({"exitCode": 1, "wallTimeMs": 3})), true, vec![Detail::Exit(1)]),
    ] {
        assert_eq!(row_after(command, result.clone(), is_error), shown, "{command}: where it ran");
        assert_eq!(row_told_again(command, result, is_error), shown, "{command}: told again");
    }
}

#[test]
fn the_result_of_a_call_that_is_no_command_is_told_again_as_it_was() {
    // `details` that say no time and no code are no command's: the update has the words and nothing besides them.
    let read = json!({"role": "toolResult", "toolCallId": "t2", "toolName": "read", "isError": false, "content": [{"type": "text", "text": "one"}], "details": {"truncated": false}});
    let updates = message_updates(&read);
    assert_eq!(updates.len(), 1);
    assert!(updates[0].get("rawOutput").is_none(), "{:?}", updates[0]);
    let bare = json!({"role": "toolResult", "toolCallId": "t3", "toolName": "bash", "isError": false, "content": "done"});
    assert!(message_updates(&bare)[0].get("rawOutput").is_none());
}
