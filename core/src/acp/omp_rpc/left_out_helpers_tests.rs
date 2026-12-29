//! The Thread is told how many helpers its roster had to let go of (b2673): the roster keeps the newest 200 of the helpers that omp starts, and the oldest went without a word. The bridge says it
//! as a note of its own where the count first passes one, ten and a hundred.

use super::*;

fn helper_started(at: usize) -> String {
    json!({"type": "subagent_lifecycle", "payload": {
        "index": at, "id": format!("sub-{at}"), "agent": "task", "status": "running", "description": "Check tests", "parentToolCallId": "call_9"
    }})
    .to_string()
}

/// The words of the notes that the bridge sent to the engine.
fn notes(to_engine: &[Message]) -> Vec<String> {
    to_engine
        .iter()
        .filter_map(|message| match message {
            Message::Notice { params, .. } if params["update"]["sessionUpdate"] == "notice" => params["update"]["message"].as_str().map(str::to_string),
            _ => None,
        })
        .collect()
}

#[test]
fn the_thread_is_told_how_many_helpers_the_list_let_go_of_at_one_ten_and_a_hundred() {
    let mut bridge = OmpRpcBridge::new();
    let mut told: Vec<String> = Vec::new();
    // Three hundred helpers over a roster that keeps two hundred: a hundred are left out.
    for at in 0..300 {
        let (_, to_engine) = bridge.from_rpc(&helper_started(at));
        told.extend(notes(&to_engine));
    }
    assert_eq!(told.len(), 3, "{told:?}");
    for (note, count) in told.iter().zip(["1", "10", "100"]) {
        assert!(note.contains(&format!("so far: {count}.")), "{note}");
        assert!(note.contains("newest 200"), "{note}");
    }
}

#[test]
fn a_session_with_few_helpers_says_nothing_of_the_list() {
    let mut bridge = OmpRpcBridge::new();
    for at in 0..20 {
        let (_, to_engine) = bridge.from_rpc(&helper_started(at));
        assert!(notes(&to_engine).is_empty(), "{:?}", notes(&to_engine));
    }
}
