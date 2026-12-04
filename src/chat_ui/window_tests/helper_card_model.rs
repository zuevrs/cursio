//! The card of a Codex helper in a window: its id is the child's whole session (`s1:subagent:THREAD`) and the roster says the same id, where omp's card is `CALL:NAME` and its roster
//! says `NAME`. The card looked for its roster row by the part after the last colon and found none, so the model that the engine keeps for a Codex helper never reached the label.
//! The Thread is told by hand, and no agent runs.

use super::live_waits::{Boxes, drawn};
use super::*;
use serde_json::json;

const CHILD: &str = "s1:subagent:019a1b2c-7d3e";

/// The names of the boxes of a card, for a message.
fn names(boxes: &Boxes) -> Vec<&String> {
    boxes.keys().filter(|name| name.starts_with("chat-subagent")).collect()
}

/// A Thread with a Codex helper's card and, where `glance` is given, the roster row that says what the engine kept of it.
fn thread_with(glance: Option<serde_json::Value>) -> Vec<Event> {
    let mut told = vec![
        Event::User { text: "look at the tests with a helper".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: CHILD.into(), title: "hubble".into(), kind: "subagent".into(), parent: None, agent: Some("explorer".into()), args: None },
    ];
    if let Some(glance) = glance {
        let row = serde_json::from_value(json!({"id": CHILD, "index": 0, "agent": "explorer", "description": "hubble", "status": "running", "glance": glance})).expect("a helper");
        told.push(Event::Subagents { items: vec![row] });
    }
    told
}

#[gpui_kit::test]
fn the_card_of_a_codex_helper_has_a_label_of_the_model_that_its_roster_row_says(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (guard, handle, _terminal, view) = chat_window(cx, true, thread_with(Some(json!({"tool_count": 0, "tokens": 0, "millis": 0, "model": "gpt-5.4"}))));
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(boxes.contains_key("chat-subagent-model-1"), "the model of the helper is a label on its card: {:?}", names(&boxes));
    drop(guard);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, thread_with(None));
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(!boxes.contains_key("chat-subagent-model-1"), "a helper whose model nobody said has none: {:?}", names(&boxes));
}
