//! What Claude Code's own hook says of the level that its last turn RAN at (`build203_claude_level_in_force`, item 1): the input of its `Stop` carries `effort.level`, the card reads it as one of
//! the words of its own levels or as none, and a hook that does not end a turn says nothing of it. The line is a recorded one (`fixtures/claude_stop_hook.json`: claude-agent-acp 0.99.0 on
//! Claude Code 2.1.295, a turn that ran at `max` while the pick asked for `low`).

use super::VendorHooks;
use super::claude::{HOOKS, claude};
use crate::hooks::Verdict;
use crate::wire::AgentState;
use serde_json::{Value, json};

const RECORDED: &str = include_str!("fixtures/claude_stop_hook.json");

fn recorded() -> Value {
    serde_json::from_str(RECORDED).expect("the recorded line is JSON")
}

/// The recorded line with its `effort` put as `effort`, or taken away where that is none.
fn stop_with(effort: Option<Value>) -> Value {
    let mut line = recorded();
    let object = line.as_object_mut().expect("a line is an object");
    match effort {
        Some(effort) => object.insert("effort".into(), effort),
        None => object.remove("effort"),
    };
    line
}

#[test]
fn a_stop_that_names_its_level_tells_the_level_it_ran() {
    assert_eq!(HOOKS.level_ran(&recorded()), Some(Some("max".to_string())), "the recorded turn ran at max: that is the word the pane keeps");
    // The words of its state are what they always were: the report of the level is no part of them.
    assert_eq!(claude(&recorded()), Verdict::state(AgentState::Done, Some("ok".to_string())));
}

#[test]
fn every_level_of_the_card_is_a_word_and_nothing_else_is() {
    for level in ["low", "medium", "high", "xhigh", "max"] {
        assert_eq!(HOOKS.level_ran(&stop_with(Some(json!({ "level": level })))), Some(Some(level.to_string())), "{level}");
    }
    // A turn that ended and said no level that the card knows says NONE: never a guess, and never the level of an earlier turn.
    for odd in [json!({ "level": "ultra" }), json!({ "level": "MAX" }), json!({ "level": " max" }), json!({ "level": "" }), json!({ "level": 5 }), json!({ "level": null }), json!({}), json!("max"), json!(null), json!(["max"])] {
        assert_eq!(HOOKS.level_ran(&stop_with(Some(odd.clone()))), Some(None), "{odd}");
    }
}

#[test]
fn a_stop_with_no_effort_at_all_ends_the_turn_and_says_none() {
    assert_eq!(HOOKS.level_ran(&stop_with(None)), Some(None), "an older Claude Code words no effort: the turn ended and the level is not known");
}

#[test]
fn a_hook_that_does_not_end_a_turn_says_nothing_of_a_level() {
    // The other hooks may carry an `effort` too (a helper's own, for one): only the `Stop` of the agent itself is a word about a turn that ended.
    for event in ["UserPromptSubmit", "PreToolUse", "PostToolUse", "Notification", "SubagentStop", "SessionStart", "StopFailure"] {
        let mut line = recorded();
        line["hook_event_name"] = json!(event);
        assert_eq!(HOOKS.level_ran(&line), None, "{event}");
    }
    // What Grok and Cursor run through the settings of Claude Code is worded their own way and is not this hook's.
    let mut other = recorded();
    other["hookEventName"] = json!("stop");
    assert_eq!(HOOKS.level_ran(&other), None, "Grok");
    let mut lower = recorded();
    lower["hook_event_name"] = json!("stop");
    assert_eq!(HOOKS.level_ran(&lower), None, "Cursor");
    assert_eq!(HOOKS.level_ran(&json!({})), None, "no event");
}

#[test]
fn an_agent_whose_hooks_do_not_tell_says_none_even_for_a_line_that_has_an_effort() {
    assert_eq!(super::codex::HOOKS.level_ran(&recorded()), None);
}
