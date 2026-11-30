//! A subagent that an agent runs by itself, as ONE card from the first one (his A1061a), in a window: no group card, a mark that says how it stands, a status line that says
//! what it does now, the subagents that it started as rows under its header, a label of the model, and the actions that the agent takes. What the words are and which source
//! speaks is data (`tests/native_subagent_card.rs`); here the Thread is told by hand, and no agent runs.

use super::live_waits::{Boxes, drawn, hear};
use super::mentions_and_drafts::click_on;
use super::*;
use crate::chat::{AskKind, Detail, Shape};
use serde_json::json;
use std::time::Duration;

fn told(extra: Vec<Event>) -> Vec<Event> {
    let mut told = vec![Event::User { text: "split the work".into(), queued: false, files: Vec::new() }];
    told.extend(extra);
    told
}

/// A call that begins a subagent, as the agent tells it.
fn begins(id: &str, title: &str, parent: Option<&str>, agent: Option<&str>) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: "subagent".into(), parent: parent.map(str::to_string), agent: agent.map(str::to_string), args: None }
}

/// A call of a subagent's own: a read that is at work.
fn reads(id: &str, title: &str, parent: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: "read".into(), parent: Some(parent.into()), agent: None, args: None }
}

/// The end of a call, well or not, with the lines that it printed.
fn ends(id: &str, title: &str, ok: bool, printed: &[&str]) -> Event {
    Event::ToolEnded { id: id.into(), title: title.into(), ok, details: printed.iter().map(|line| Detail::Output((*line).to_string())).collect(), stopped: false }
}

/// A helper of omp's roster with the glance that the keys say (`Glance`, as the wire writes it).
fn roster(glance: serde_json::Value) -> Event {
    let scout = serde_json::from_value(json!({"id": "Scout", "index": 0, "agent": "explore", "description": "Look at the loaders", "status": "running", "parent_call": "t1", "glance": glance}))
        .expect("a helper");
    Event::Subagents { items: vec![scout] }
}

/// The places of the cards that the Thread draws: the number in `chat-tool-N`, and not the names of the parts of a row, which have more after it.
fn cards(boxes: &Boxes) -> Vec<usize> {
    let mut found: Vec<usize> = boxes.keys().filter_map(|name| name.strip_prefix("chat-tool-")).filter_map(|rest| rest.parse().ok()).collect();
    found.sort_unstable();
    found
}

/// What the mark of the card at `ix` says, from the name of its box (`chat-subagent-mark-2-running`).
fn mark_of(boxes: &Boxes, ix: usize) -> Option<String> {
    let prefix = format!("chat-subagent-mark-{ix}-");
    boxes.keys().find_map(|name| name.strip_prefix(prefix.as_str()).map(str::to_string))
}

/// What the status line of the card at `ix` says, from the name of its box: the letters of its words.
fn says_of(boxes: &Boxes, ix: usize) -> Option<String> {
    let prefix = format!("chat-subagent-says-{ix}-");
    boxes.keys().find_map(|name| name.strip_prefix(prefix.as_str()).map(|rest| rest.trim_end_matches("-rolling").to_string()))
}

fn slug(words: &str) -> String {
    crate::probe::slug(words, || "none".to_string())
}

fn names(boxes: &Boxes) -> Vec<&String> {
    boxes.keys().collect()
}

#[gpui_kit::test]
fn three_subagents_are_three_cards_and_never_one_group(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let events = told(vec![begins("h1", "Helper 1", None, Some("explore")), begins("h2", "Helper 2", None, Some("explore")), begins("h3", "Helper 3", None, Some("explore"))]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, events);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(cards(&boxes), vec![1, 2, 3], "a card for each: {:?}", names(&boxes));
    for ix in 1..=3 {
        assert_eq!(mark_of(&boxes, ix).as_deref(), Some("running"), "card {ix}: {:?}", names(&boxes));
        assert!(says_of(&boxes, ix).is_some(), "card {ix} has a status line: {:?}", names(&boxes));
    }
    assert!(!boxes.keys().any(|name| name.starts_with("chat-helpers-") || name.starts_with("chat-helper-row-")), "no group of helpers any more: {:?}", names(&boxes));
}

#[gpui_kit::test]
fn the_first_subagent_is_a_card_and_so_is_the_sixth(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told(vec![begins("h1", "Look at the loaders", None, None)]));
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(cards(&boxes), vec![1]);
    assert_eq!(mark_of(&boxes, 1).as_deref(), Some("running"), "{:?}", names(&boxes));
    // The window lock is taken again by the next window, so the first guard goes before it.
    drop(_guard);
    let many = told((1..=6).map(|n| begins(&format!("h{n}"), &format!("Helper {n}"), None, None)).collect());
    let (_guard, handle, _terminal, view) = chat_window(cx, true, many);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(cards(&boxes), vec![1, 2, 3, 4, 5, 6], "{:?}", names(&boxes));
}

#[gpui_kit::test]
fn the_status_line_says_nothing_yet_until_a_step_is_at_work_and_then_the_step(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, told(vec![begins("h1", "Look at the loaders", None, None)]));
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(says_of(&boxes, 1), Some(slug(crate::chat_ui::subagent_card::nothing_yet())), "{:?}", names(&boxes));
    hear(cx, handle, &terminal, &view, vec![reads("r1", "Read src/a.rs", "h1")]);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    let says = says_of(&boxes, 1).expect("the status line stands");
    assert!(says.contains("a-rs") && says != slug(crate::chat_ui::subagent_card::nothing_yet()), "the step that is at work: {says}");
}

#[gpui_kit::test]
fn a_card_that_ended_is_unread_until_it_is_pressed_and_the_press_opens_it_to_its_steps(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let events = told(vec![
        begins("h1", "Look at the loaders", None, None),
        reads("r1", "Read src/a.rs", "h1"),
        ends("r1", "Read src/a.rs", true, &["fn load() {}"]),
        ends("h1", "Look at the loaders", true, &["Three loaders."]),
    ]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, events);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(mark_of(&boxes, 1).as_deref(), Some("unread"), "it ended while the window had it: {:?}", names(&boxes));
    assert!(!boxes.contains_key("chat-tool-body-1") && !boxes.contains_key("chat-tool-2"), "it is shut, and its steps are in it: {:?}", names(&boxes));
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-tool-1")).expect("the window is open");
    crate::widgets::advance_clock(Duration::from_millis(400));
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(mark_of(&boxes, 1).as_deref(), Some("done"), "opened, it is read: {:?}", names(&boxes));
    assert!(boxes.contains_key("chat-tool-body-1") && boxes.contains_key("chat-tool-2"), "it opened to its steps: {:?}", names(&boxes));
}

#[gpui_kit::test]
fn a_failed_subagent_has_the_failed_mark_and_says_why_it_printed(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let events = told(vec![begins("h1", "Look at the loaders", None, None), ends("h1", "Look at the loaders", false, &["rate limit hit", "retry at noon"])]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, events);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(mark_of(&boxes, 1).as_deref(), Some("failed"), "{:?}", names(&boxes));
    assert_eq!(says_of(&boxes, 1), Some(slug("rate limit hit")), "the first line that it printed: {:?}", names(&boxes));
}

#[gpui_kit::test]
fn a_subagent_that_stopped_with_the_turn_says_stopped_and_is_no_longer_at_work(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let events = told(vec![
        begins("h1", "Look at the loaders", None, None),
        Event::Done { how: crate::chat::How::Stopped, words: String::new(), secs: 1 },
    ]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, events);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(mark_of(&boxes, 1).as_deref(), Some("stopped"), "a turn that was stopped ends what it began: {:?}", names(&boxes));
}

#[gpui_kit::test]
fn a_question_about_one_of_its_calls_marks_the_card_as_waiting(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let ask = Event::Ask {
        id: 7,
        what: AskKind::Permission,
        title: "Run ls".into(),
        details: Vec::new(),
        offers: vec!["Allow".into(), "Reject".into()],
        shape: Shape { call: Some("c1".into()), ..Shape::default() },
    };
    let events = told(vec![begins("h1", "Look at the loaders", None, None), reads("c1", "Read src/a.rs", "h1"), ask]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, events);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(mark_of(&boxes, 1).as_deref(), Some("waiting"), "{:?}", names(&boxes));
}

#[gpui_kit::test]
fn the_subagent_that_a_subagent_started_is_a_row_under_its_header_with_no_press(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let events = told(vec![begins("t1", "Map the loaders", None, Some("explore")), begins("t1:Scout", "Look at the loaders", Some("t1"), Some("explore"))]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, events);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    let (parent, child) = (boxes.get("chat-tool-1"), boxes.get("chat-tool-2"));
    let (Some(parent), Some(child)) = (parent, child) else { panic!("both are drawn, the child without anyone opening its parent: {:?}", names(&boxes)) };
    assert!(child.1 >= parent.1 + parent.3 - 1.0, "under the header of its parent, not beside it: {parent:?} {child:?}");
    assert!(child.0 > parent.0, "in the room of the parent's title: {parent:?} {child:?}");
    assert_eq!(mark_of(&boxes, 2).as_deref(), Some("running"), "it has a mark of its own: {:?}", names(&boxes));
}

#[gpui_kit::test]
fn the_model_label_is_there_where_the_roster_says_the_model_and_the_kind_where_it_does_not(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let said = |roster: Option<Event>, title: &str, kinds: [&str; 2]| {
        let mut events = told(vec![begins("t1", "Map the loaders", None, Some(kinds[0])), begins("t1:Scout", title, Some("t1"), Some(kinds[1]))]);
        events.extend(roster);
        events
    };
    let two_kinds = ["general-purpose", "explore"];
    let model = roster(json!({"tool_count": 3, "tokens": 0, "millis": 0, "model": "anthropic/claude-sonnet-4-5"}));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said(Some(model), "Look at the loaders", two_kinds));
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(boxes.contains_key("chat-subagent-model-2"), "the roster's model is a label: {:?}", names(&boxes));
    assert!(!boxes.contains_key("chat-subagent-kind-2"), "and then the kind is not said beside it: {:?}", names(&boxes));
    assert!(boxes.contains_key("chat-subagent-kind-1"), "a card with no model says its kind where the cards of its turn are not all of one: {:?}", names(&boxes));
    drop(_guard);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said(None, "Explore the loaders", two_kinds));
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(!boxes.contains_key("chat-subagent-kind-2"), "a kind that the title says already is not said twice: {:?}", names(&boxes));
    drop(_guard);
    // Cards that are all of one kind say nothing by it: it does not tell them apart.
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said(None, "Look at the loaders", ["explore", "explore"]));
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(!boxes.contains_key("chat-subagent-kind-1") && !boxes.contains_key("chat-subagent-kind-2"), "two cards of one kind do not say it: {:?}", names(&boxes));
}

#[gpui_kit::test]
fn the_facts_of_the_record_are_the_first_line_of_what_the_card_opens_to_and_not_on_its_face(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let events = told(vec![
        begins("t1", "Map the loaders", None, Some("explore")),
        begins("t1:Scout", "Look at the loaders", Some("t1"), Some("explore")),
        roster(json!({"tool_count": 3, "tokens": 1400, "millis": 2500, "model": "anthropic/claude-sonnet-4-5", "cost_micros": 41_200})),
    ]);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, events);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(!boxes.keys().any(|name| name.starts_with("chat-subagent-facts-")), "shut, the card says them nowhere: {:?}", names(&boxes));
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-tool-2")).expect("the window is open");
    crate::widgets::advance_clock(Duration::from_millis(400));
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(boxes.keys().any(|name| name.starts_with("chat-subagent-facts-2-")), "open, it says them first: {:?}", names(&boxes));
}

#[gpui_kit::test]
fn stop_is_on_the_card_of_a_subagent_that_works_where_the_agent_takes_it_and_sends_the_stop_once(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let said = |steerable: bool, over: bool| {
        let mut events = told(vec![begins("t1", "Map the loaders", None, Some("explore")), begins("t1:Scout", "Look at the loaders", Some("t1"), Some("explore")), Event::Steerable { can: steerable }]);
        if over {
            events.push(ends("t1:Scout", "Look at the loaders", true, &["Done."]));
        }
        events
    };
    let stop = "chat-subagent-tree-stop-Scout";
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said(false, false));
    assert!(!drawn(cx, handle, &view, 860.0, 900.0).contains_key(stop), "an agent that takes no stop has none");
    drop(_guard);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said(true, true));
    assert!(!drawn(cx, handle, &view, 860.0, 900.0).contains_key(stop), "a subagent that is over has none");
    drop(_guard);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said(true, false));
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(boxes.contains_key(stop), "{:?}", names(&boxes));
    assert!(!boxes.contains_key("chat-subagent-tree-stop-t1"), "the card of the call that began the batch is no subagent of its own: {:?}", names(&boxes));
    forget_told();
    cx.update_window(handle, |_, window, cx| click_on(window, cx, stop)).expect("the window is open");
    assert_eq!(said_so(), vec![crate::chat::Input::CancelSubagent { id: "Scout".into() }], "the stop of that subagent, once, and not the turn's");
}

#[gpui_kit::test]
fn a_child_that_codex_tells_is_one_card_and_the_stages_of_its_life_are_what_it_opens_to(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let stage = |id: &str, title: &str| begins(id, title, None, Some("Ada"));
    let events = told(vec![
        begins("sp", "Audit the retry logic", None, None),
        ends("sp", "Audit the retry logic", true, &[]),
        stage("a1", "Start subagent Ada"),
    ]);
    let (_guard, handle, terminal, view) = chat_window(cx, true, events);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(cards(&boxes), vec![1], "the spawn and its start are ONE card, and the start is no row of the list: {:?}", names(&boxes));
    assert_eq!(mark_of(&boxes, 1).as_deref(), Some("running"), "the spawn has ended and the child is at work: {:?}", names(&boxes));
    let says = says_of(&boxes, 1).expect("the status line stands");
    assert!(says.contains("ada"), "it says what the child is at, in the words of the adapter: {says}");
    hear(
        cx,
        handle,
        &terminal,
        &view,
        vec![
            ends("a1", "Start subagent Ada", true, &[]),
            stage("a2", "Interact with subagent Ada"),
            ends("a2", "Interact with subagent Ada", true, &[]),
            stage("a3", "Complete subagent Ada"),
            ends("a3", "Complete subagent Ada", true, &[]),
        ],
    );
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(cards(&boxes), vec![1], "{:?}", names(&boxes));
    assert_eq!(mark_of(&boxes, 1).as_deref(), Some("unread"), "the completion ends the card: {:?}", names(&boxes));
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-tool-1")).expect("the window is open");
    crate::widgets::advance_clock(Duration::from_millis(400));
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(cards(&boxes), vec![1, 2, 3, 4], "opened, it has the three stages of the child as its rows: {:?}", names(&boxes));
}
