//! The card of a helper in the Thread (a child of omp's `task` call, drawn inside the row of that call) says what omp's own card says of it and ours did
//! not: the facts of its progress, in ONE quiet line of the Thread's small ink under the row, and only the ones the progress record had. The helpers are
//! told to the window by hand, as `Event::Subagents` tells them; no agent runs here.

use super::*;
use serde_json::{Value, json};

/// A helper as the window is told it, with the glance that the keys say: the counts, and the facts where there are some (`Glance`, as the wire writes it).
fn helper(glance: Value, status: &str) -> crate::acp::plan::Subagent {
    serde_json::from_value(json!({"id": "Scout", "index": 0, "agent": "explore", "description": "Look at the loaders", "status": status, "parent_call": "t1", "glance": glance}))
        .expect("a helper")
}

/// A turn in which the agent called `task`, which began one helper: its own row is the call `t1:Scout`, the third item (`chat-subagent-facts-2-...`).
fn said(roster: Vec<crate::acp::plan::Subagent>) -> Vec<Event> {
    let mut said = vec![
        Event::User { text: "map the loaders".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "t1".into(), title: "Map the loaders".into(), kind: "subagent".into(), parent: None, agent: Some("explore".into()), args: None },
        Event::ToolBegan {
            id: "t1:Scout".into(),
            title: "Look at the loaders".into(),
            kind: "subagent".into(),
            parent: Some("t1".into()),
            agent: Some("explore".into()),
            args: Some("grep \u{b7} 3 tools \u{b7} 2.5s".into()),
        },
    ];
    if !roster.is_empty() {
        said.push(Event::Subagents { items: roster });
    }
    said
}

/// The window over `said`, with the row of the `task` call opened (a helper's card is inside it), and the names of the boxes that begin with `prefix`.
fn names_of(cx: &mut TestAppContext, said: Vec<Event>, prefix: &str) -> Vec<String> {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        view.update(cx, |view, cx| view.toggle("tool-1", 1, cx));
        window.render_frame(cx);
        let boxes = frames_of(window, cx);
        boxes.keys().filter(|name| name.starts_with(prefix)).cloned().collect()
    })
    .unwrap()
}

/// What the line of facts says, read from the name of its box (a name carries the letters of its words, as the name of a row's object does).
fn facts_line(cx: &mut TestAppContext, glance: Value, status: &str) -> Vec<String> {
    names_of(cx, said(vec![helper(glance, status)]), "chat-subagent-facts-")
}

fn named(words: &str) -> String {
    format!("chat-subagent-facts-2-{}", crate::probe::slug(words, || "none".into()))
}

#[gpui_kit::test]
fn a_helper_that_sent_every_fact_has_them_in_one_line_under_its_row(cx: &mut TestAppContext) {
    let glance = json!({
        "tool_count": 3, "tokens": 1400, "millis": 2500, "tool": "grep", "stage": "Reading the loaders", "model": "anthropic/claude-sonnet-4-5",
        "cost_micros": 41_200, "context": 12_000, "percent": 60, "retry": 2
    });
    let line = facts_line(cx, glance, "running");
    assert_eq!(line, [named("Reading the loaders \u{b7} claude-sonnet-4-5 \u{b7} $0.04 \u{b7} 12k tokens \u{b7} 60% \u{b7} retry 2")], "one line, and in this order");
}

#[gpui_kit::test]
fn a_helper_that_sent_some_has_those_and_no_dash_for_the_rest(cx: &mut TestAppContext) {
    let line = facts_line(cx, json!({"tool_count": 3, "tokens": 1400, "millis": 2500, "stage": "Reading the loaders", "cost_micros": 41_200}), "running");
    assert_eq!(line, [named("Reading the loaders \u{b7} $0.04")]);
    let line = facts_line(cx, json!({"tool_count": 3, "tokens": 0, "millis": 0, "model": "anthropic/claude-sonnet-4-5"}), "running");
    assert_eq!(line, [named("claude-sonnet-4-5")]);
}

#[gpui_kit::test]
fn a_helper_that_sent_none_has_no_line_and_its_card_is_as_it_was(cx: &mut TestAppContext) {
    // The counts of its work are no facts of this line: they are in the line that was there before it.
    let line = facts_line(cx, json!({"tool_count": 3, "tokens": 1400, "millis": 2500, "tool": "grep"}), "running");
    assert!(line.is_empty(), "the counts are said where they were said: {line:?}");
    // A Thread that was told no roster at all draws the card as it always did.
    let none = names_of(cx, said(Vec::new()), "chat-subagent-facts-");
    assert!(none.is_empty(), "{none:?}");
    // And its card is drawn, as it was, in the row of the call.
    let drawn = names_of(cx, said(Vec::new()), "chat-tool-2");
    assert!(!drawn.is_empty(), "the card of the helper stands: {drawn:?}");
}

#[gpui_kit::test]
fn a_helper_that_is_over_has_what_was_true_of_the_whole_of_it_and_not_the_step_it_was_at(cx: &mut TestAppContext) {
    let glance = json!({
        "tool_count": 9, "tokens": 9000, "millis": 9000, "stage": "Reading the loaders", "model": "anthropic/claude-sonnet-4-5",
        "cost_micros": 120_000, "context": 31_000, "percent": 80, "retry": 1
    });
    let line = facts_line(cx, glance, "completed");
    assert_eq!(line, [named("claude-sonnet-4-5 \u{b7} $0.12 \u{b7} 31k tokens")], "a finished helper is at no step, has no way to go and sleeps in no retry");
}
