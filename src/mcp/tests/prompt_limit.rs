//! b105: how long the tool `agent_prompt` is let take, against how long the command it runs holds a Thread that has said nothing yet.
//! `cursio agent prompt` waits for such a Thread to be up for as long as `control::COMING_UP` (b90) and types the prompt after that;
//! the runner stops a command at its limit and tells the agent that it failed, so a limit under the hold reports a failure for a prompt
//! that is then sent.

use super::*;

/// What the other arms give a command over what it is let wait for (`agent_start`: `COMING_UP + 15`, and the wait's `+ 15`).
const MARGIN: u64 = 15;

fn limit_of(given: Value) -> Duration {
    comes_to("agent_prompt", given, &Options::default()).unwrap().limit
}

#[test]
fn the_prompt_tool_is_let_take_longer_than_the_command_holds_a_thread_that_is_not_up_yet() {
    let hold = crate::control::COMING_UP;
    let limit = limit_of(json!({ "pane": 3, "prompt": "go" }));
    assert!(limit > hold, "the tool is stopped after {limit:?}, and the command holds a silent Thread for {hold:?}");
}

#[test]
fn the_limit_of_the_prompt_tool_is_the_hold_and_the_margin_of_the_other_arms_and_not_a_number_of_its_own() {
    let hold = crate::control::COMING_UP;
    let margin = Duration::from_secs(MARGIN);
    // Without `wait` the command ends when the prompt is typed, which is after the hold.
    assert_eq!(limit_of(json!({ "pane": 3, "prompt": "go" })), hold + margin);
    assert_eq!(limit_of(json!({ "pane": 3, "prompt": "go", "wait": false })), hold + margin);
    // With `wait` the turn is waited for after that: the time asked for (30 s when left out) and the margin of the wait.
    assert_eq!(limit_of(json!({ "pane": 3, "prompt": "go", "wait": true, "timeout": 20 })), hold + margin + Duration::from_secs(20) + margin);
    assert_eq!(limit_of(json!({ "pane": 3, "prompt": "go", "wait": true })), hold + margin + Duration::from_secs(WAITS) + margin);
    // A long wait is as long as it was asked, and no longer.
    assert_eq!(limit_of(json!({ "pane": 3, "prompt": "go", "wait": true, "timeout": 600 })), hold + margin + Duration::from_secs(600) + margin);
}

#[test]
fn the_arm_that_starts_an_agent_with_a_prompt_is_let_take_at_least_as_long_as_the_hold_of_the_command() {
    // `agent_start` has its own number for the same time (`COMING_UP`, 45 s): it must not be left under the command's hold if that is raised.
    assert!(Duration::from_secs(COMING_UP) >= crate::control::COMING_UP, "{COMING_UP} s of the tool, {:?} of the command", crate::control::COMING_UP);
    let limit = comes_to("agent_start", json!({ "command": "claude", "prompt": "go" }), &Options::default()).unwrap().limit;
    assert!(limit >= crate::control::COMING_UP + Duration::from_secs(MARGIN), "{limit:?}");
}
