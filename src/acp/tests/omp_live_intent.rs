//! omp's intent tracing (omp 18.13.3) takes the model's short `i` out of a tool call's arguments and sends it as the top-level `intent` of the
//! `tool_execution_start` frame; the frames after it (`tool_execution_update`, `tool_execution_end`) carry the arguments with no `i` and no `intent`.
//! A live tool card keeps what the start frame said (`build153`, A9): its title is the intent for as long as the call lives, and the `i` goes into the
//! raw input, where the rest of the window reads it. The frames were made by the test from omp 18.16.0's own text (the agent loop that makes them, read with
//! `strings`, not run); no recorded wire holds one with an intent.

use super::*;
use crate::acp::omp_rpc::OmpRpcBridge;
use crate::acp::wire::Message;

const START: &str = r#"{"type":"tool_execution_start","toolCallId":"t1","toolName":"bash","args":{"command":"cargo test"},"intent":"Run the tests"}"#;
const UPDATE: &str = r#"{"type":"tool_execution_update","toolCallId":"t1","toolName":"bash","args":{"command":"cargo test"},"partialResult":{"content":[{"type":"text","text":"running 3 tests"}]}}"#;
const END: &str = r#"{"type":"tool_execution_end","toolCallId":"t1","toolName":"bash","result":{"content":[{"type":"text","text":"3 passed"}]},"isError":false}"#;
/// The same call from an omp that does not trace intent: nothing to keep.
const BARE: &str = r#"{"type":"tool_execution_start","toolCallId":"t2","toolName":"bash","args":{"command":"cargo test"}}"#;

/// A Thread of omp that is in a turn.
fn in_a_turn() -> Talk {
    let mut talk = Talk::new(Options { omp_rpc: true, prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

fn updates_of(bridge: &mut OmpRpcBridge, line: &str) -> Vec<Value> {
    let (_, told) = bridge.from_rpc(line);
    told.into_iter()
        .map(|message| match message {
            Message::Notice { params, .. } => params["update"].clone(),
            other => panic!("{line}: a notice was wanted, not {other:?}"),
        })
        .collect()
}

/// The titles of the tool rows that the Thread was told since it was last asked, in order.
fn told_by(talk: &mut Talk, bridge: &mut OmpRpcBridge, line: &str) -> Vec<String> {
    for update in updates_of(bridge, line) {
        talk.update(update);
    }
    talk.heard()
        .into_iter()
        .filter_map(|event| match event {
            chat::Event::ToolBegan { title, .. } | chat::Event::ToolEnded { title, .. } => Some(title),
            _ => None,
        })
        .collect()
}

#[test]
fn a_live_tool_card_keeps_the_intent_the_start_frame_dropped() {
    let (mut talk, mut bridge) = (in_a_turn(), OmpRpcBridge::new());
    // The start frame has the intent beside arguments that have none, and the raw input of the card gets it back as the `i` the window reads.
    let start = updates_of(&mut OmpRpcBridge::new(), START);
    assert_eq!(start[0]["title"], "Run the tests");
    assert_eq!(start[0]["rawInput"], json!({"command": "cargo test", "i": "Run the tests"}));
    let titles = told_by(&mut talk, &mut bridge, START);
    assert_eq!(titles, ["Run the tests"], "{titles:?}");
    // The frames that follow carry no intent: the card is not given the bare title of the command in its place.
    for line in [UPDATE, END] {
        let titles = told_by(&mut talk, &mut bridge, line);
        assert!(titles.iter().all(|title| title == "Run the tests"), "{line}: {titles:?}");
    }
}

#[test]
fn a_call_with_no_intent_is_titled_by_its_command_as_it_was() {
    let (mut talk, mut bridge) = (in_a_turn(), OmpRpcBridge::new());
    let titles = told_by(&mut talk, &mut bridge, BARE);
    assert!(titles.len() == 1 && titles[0].contains("cargo test"), "the command is what there is to name the card by: {titles:?}");
}
