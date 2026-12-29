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
fn the_arms_that_start_an_agent_with_a_prompt_are_let_take_the_hold_of_the_command_and_five_seconds_over_it_and_follow_it() {
    // b119: one number for the time a Thread has to come up, `control::COMING_UP`. The tool's own (`COMING_UP`, which `agent_start` and
    // `worktree_new` add the margin to) is derived from it and is `OVER_THE_HOLD` over it, 5 s, as the two numbers were written (45 against
    // 40): a hold that is raised raises the limit with it, and not only up to the day it passes a second number that was left behind.
    let hold = crate::control::COMING_UP;
    let over = Duration::from_secs(5);
    assert_eq!(OVER_THE_HOLD, 5);
    assert_eq!(Duration::from_secs(COMING_UP), hold + over);
    let start = |given: Value| comes_to("agent_start", given, &Options::default()).unwrap().limit;
    let up = hold + over + Duration::from_secs(MARGIN);
    assert_eq!(start(json!({ "command": "claude", "prompt": "go" })), up);
    assert_eq!(start(json!({ "command": "claude", "model": "fast" })), up);
    // With a wait after it: the time asked for, and the margin of the wait.
    assert_eq!(start(json!({ "command": "claude", "prompt": "go", "wait": true, "timeout": 20 })), up + Duration::from_secs(20) + Duration::from_secs(MARGIN));
    // No prompt and no model: no Thread is waited for, and the number is not in it.
    assert_eq!(start(json!({ "command": "claude" })), Duration::from_secs(30));
    // The prompt tool's own limit is the hold and the margin, with no part of the 5 s (b105).
    assert_eq!(limit_of(json!({ "pane": 3, "prompt": "go" })), hold + Duration::from_secs(MARGIN));
    // A Worktree that is given an agent and a prompt brings a Thread up as well, over what making the Worktree takes (150 s, or 660 with a setup).
    let worktree = |given: Value| comes_to("worktree_new", given, &Options::default()).unwrap().limit;
    let without = worktree(json!({ "name": "fix", "agent": "claude" }));
    assert_eq!(worktree(json!({ "name": "fix", "agent": "claude", "prompt": "go" })), without + hold + over + Duration::from_secs(MARGIN));
}
