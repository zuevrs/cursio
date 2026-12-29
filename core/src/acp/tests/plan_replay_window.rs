//! The plan as a document, read the way a window reads it (`ChatLog`): told by a session that is loaded and by a Thread that is in a turn. What a person finds of
//! the agent's plan after going back to a session is what was there while it was live. `plan_replay` holds the transcript alone to the same; this goes through the
//! engine, which tells the window an empty list for a removal of its own, and into the rows that a window makes of what it is told. The agent is a stand-in that
//! sends nothing but the updates of each test.

use super::*;
use crate::testkit::small::log_of;

const ONE: &str = "# Plan\n\n1. Read the parser\n";
const TWO: &str = "# Plan\n\n1. Read the parser\n2. Split it in two\n";

/// A plan of the kind `markdown`.
fn plan(id: &str, content: &str) -> Value {
    json!({"sessionUpdate": "plan_update", "plan": {"type": "markdown", "planId": id, "content": content}})
}

/// A plan of the kind `items`: the card of steps, with one step in it.
fn card(id: &str) -> Value {
    json!({"sessionUpdate": "plan_update", "plan": {"type": "items", "planId": id, "entries": [{"content": "Read the parser", "priority": "high", "status": "pending"}]}})
}

fn removed(id: &str) -> Value {
    json!({"sessionUpdate": "plan_removed", "planId": id})
}

/// A call of the agent's that is done.
fn read() -> Value {
    call("c1", "Read the parser", "read", "completed")
}

/// The messages of the agent that a window holds once it was told these updates: by a Thread that went back to its session (`session/load` tells them as the record
/// of what was said), and by one that was in a turn when they came. Returns the two.
fn messages(updates: &[Value]) -> (Vec<String>, Vec<String>) {
    let said = |told: Vec<chat::Event>| -> Vec<String> {
        let log = log_of(told);
        log.items.iter().filter_map(|item| if let chat::Item::Said(text) = item { Some(text.clone()) } else { None }).collect()
    };
    let mut loaded = Talk::new(Options { resume: Some("s1".into()), ..chatty() });
    up_with(&mut loaded, json!({"loadSession": true}));
    for update in updates {
        in_session(&mut loaded, "s1", update.clone());
    }
    loaded.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    let mut live = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    live.up();
    live.heard();
    for update in updates {
        live.update(update.clone());
    }
    (said(loaded.heard()), said(live.heard()))
}

/// Holds a script to the messages it leaves in a window, whether it is told live or by a load.
fn leaves(updates: &[Value], rows: &[&str]) {
    let (loaded, live) = messages(updates);
    assert_eq!(live, rows, "told live");
    assert_eq!(loaded, rows, "told by a load");
}

#[test]
fn a_plan_that_grows_leaves_one_message_whether_it_is_told_live_or_by_a_load() {
    leaves(&[plan("p", ONE), plan("p", TWO), plan("p", TWO)], &[TWO.trim_end()]);
}

#[test]
fn a_plan_that_comes_again_after_a_call_is_a_message_of_its_own_in_both() {
    leaves(&[plan("p", ONE), read(), plan("p", TWO)], &[ONE.trim_end(), TWO.trim_end()]);
}

#[test]
fn a_plan_that_is_what_is_left_of_the_one_before_it_is_drawn_after_a_call_in_both() {
    let before = "# Plan\n\nWhy: speed.\n\n1. one\n2. two\n";
    let after = "1. one\n2. two\n";
    leaves(&[plan("plan-mode", before), read(), plan("plan-mode", after)], &[before.trim_end(), after.trim_end()]);
}

#[test]
fn the_removal_of_a_helpers_list_leaves_the_message_of_a_plan_whole_in_both() {
    leaves(&[plan("p", ONE), removed("plan:toolu_1"), plan("p", TWO)], &[TWO.trim_end()]);
}

#[test]
fn a_removal_that_the_window_is_told_of_ends_the_message_of_a_plan_in_both() {
    leaves(&[plan("p", ONE), removed("nobody"), plan("p", TWO)], &[ONE.trim_end(), TWO.trim_end()]);
}

#[test]
fn a_card_of_steps_between_two_tellings_of_a_plan_ends_its_message_in_both() {
    leaves(&[plan("plan-mode", ONE), card("plan"), plan("plan-mode", TWO)], &[ONE.trim_end(), TWO.trim_end()]);
}
