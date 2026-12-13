//! What the Thread has of the code that omp ran, through the bridge that a Thread takes first: a cell of its `eval` tool is a command that is named by its label (or by the first line of the code) and holds
//! its code, and a command that omp words by what it is for holds the command that ran. The frames are made by the test from the input of omp's tools (`eval`: `language`, `code`, an optional `title`;
//! `bash`: `command`, and the `intent` that its start frame carries where it traces one); no recorded wire holds one.

use super::*;
use crate::acp::omp_rpc::{OmpRpcBridge, message_updates};
use crate::acp::wire::Message;

/// A Thread of omp that is in a turn.
fn in_a_turn() -> Talk {
    let mut talk = Talk::new(Options { omp_rpc: true, prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

/// What the Thread is told of a call when omp starts `tool` with `args` (and the `intent` that the start frame carries, where it traces one): its title, its kind and what is told beside the title.
fn began(tool: &str, args: Value, intent: Option<&str>) -> (String, String, Option<String>) {
    let (mut talk, mut bridge) = (in_a_turn(), OmpRpcBridge::new());
    let mut frame = json!({"type": "tool_execution_start", "toolCallId": "t1", "toolName": tool, "args": args});
    if let Some(intent) = intent {
        frame["intent"] = json!(intent);
    }
    for message in bridge.from_rpc(&frame.to_string()).1 {
        let Message::Notice { params, .. } = message else { continue };
        talk.update(params["update"].clone());
    }
    talk.heard()
        .into_iter()
        .find_map(|event| if let chat::Event::ToolBegan { title, kind, args, .. } = event { Some((title, kind, args)) } else { None })
        .expect("the call began")
}

#[test]
fn a_cell_of_eval_is_a_command_that_holds_its_code_and_is_named_by_its_label() {
    let code = "import statistics\nprint(statistics.mean([1, 2, 3]))";
    let (title, kind, told) = began("eval", json!({"language": "py", "code": code, "title": "Mean of three"}), None);
    assert_eq!((title.as_str(), kind.as_str()), ("eval: Mean of three", "execute"));
    assert_eq!(told.as_deref(), Some(code), "the code that ran is what the card of the command holds");
}

#[test]
fn a_cell_with_no_label_is_named_by_the_first_line_of_its_code_and_a_long_cell_is_cut() {
    let (title, kind, told) = began("eval", json!({"language": "js", "code": "\n  const total = 1 + 2;\n  console.log(total);\n"}), None);
    assert_eq!((title.as_str(), kind.as_str()), ("eval: const total = 1 + 2;", "execute"));
    assert_eq!(told.as_deref(), Some("const total = 1 + 2;\n  console.log(total);"), "the space round the cell is taken off, and the lines of it stay");

    let long = format!("x = 1\n{}", "y".repeat(5000));
    let (title, _, told) = began("eval", json!({"language": "py", "code": long}), None);
    assert_eq!(title, "eval: x = 1");
    let told = told.expect("the code is told");
    assert!(told.starts_with("x = 1\nyyy") && told.ends_with('\u{2026}') && told.chars().count() < 5000, "a cell is told in a bound, with its end said: {} characters", told.chars().count());
}

#[test]
fn a_command_that_omp_words_by_what_it_is_for_is_told_with_the_command_and_one_that_is_not_is_not() {
    let (title, kind, told) = began("bash", json!({"command": "cargo test"}), Some("Run the tests"));
    assert_eq!((title.as_str(), kind.as_str()), ("Run the tests", "execute"));
    assert_eq!(told.as_deref(), Some("cargo test"), "the title says what it is for, so the command that ran is told beside it");

    // Without what it is for, the title is the command, and nothing is told twice.
    let (title, _, told) = began("bash", json!({"command": "cargo test"}), None);
    assert!(title.contains("cargo test"), "{title}");
    assert_eq!(told, None);
}

#[test]
fn a_cell_of_eval_that_is_told_again_from_the_session_is_named_and_kept_as_it_was_where_it_ran() {
    let call = json!({"role": "assistant", "content": [{"type": "toolCall", "id": "t1", "name": "eval", "arguments": {"language": "py", "code": "plot()", "title": "Plot"}}]});
    let told = message_updates(&call);
    assert_eq!((told[0]["title"].as_str(), told[0]["kind"].as_str()), (Some("eval: Plot"), Some("execute")));
    assert_eq!(told[0]["rawInput"]["code"], "plot()", "the code is in the input of the call, where the Thread reads what it was given");
}
