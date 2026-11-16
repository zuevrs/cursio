//! The goal's line of an agent that keeps its goal as the state of the session (AIR `_meta.jetbrains.air.goal`: Claude Code, Codex; `build317_air_extensions_first`).
//!
//! The line is the first of the plan's card, as it is for omp, and the same words. What differs is what the agent says it takes: a button stands for an action of `_session/goal`
//! that the agent listed in `initialize` (Claude Code: `set`, `clear`; Codex: `set`, `pause`, `resume`, `clear`), and a button for an action that is not listed is not drawn.
//! omp's goal lists nothing and has the three buttons it always had.

use super::*;
use crate::chat::Goal;
use strip::{GoalTone, GoalWay, GoalWords};

fn goal(status: &str, actions: Option<&[&str]>) -> Goal {
    Goal {
        id: "goal".into(),
        objective: "ship the release".into(),
        status: status.into(),
        actions: actions.map(|listed| listed.iter().map(|action| action.to_string()).collect()),
        ..Goal::default()
    }
}

const CLAUDE: &[&str] = &["set", "clear"];
const CODEX: &[&str] = &["set", "pause", "resume", "clear"];

#[test]
fn a_button_is_drawn_for_each_action_that_the_agent_listed_and_for_no_other() {
    // Codex lists the four: the buttons are omp's.
    assert_eq!(GoalWords::of(&goal("active", Some(CODEX))).ways, [GoalWay::Pause, GoalWay::Clear]);
    assert_eq!(GoalWords::of(&goal("paused", Some(CODEX))).ways, [GoalWay::Resume, GoalWay::Clear]);
    // Claude Code lists `set` and `clear`: it has no pause and no resume, so only the one that takes the goal away.
    assert_eq!(GoalWords::of(&goal("active", Some(CLAUDE))).ways, [GoalWay::Clear]);
    assert_eq!(GoalWords::of(&goal("paused", Some(CLAUDE))).ways, [GoalWay::Clear]);
    // An agent that lists neither of the three has no button.
    assert_eq!(GoalWords::of(&goal("active", Some(&["set"]))).ways, []);
    assert_eq!(GoalWords::of(&goal("active", Some(&[]))).ways, []);
}

#[test]
fn a_goal_that_is_done_blocked_or_limited_waits_in_its_own_tone_with_the_way_to_take_it_away() {
    let done = GoalWords::of(&goal("complete", Some(CODEX)));
    assert_eq!((done.tone, done.ways.as_slice(), done.head.as_str()), (GoalTone::Done, &[GoalWay::Clear][..], "Goal \u{b7} done"));
    for status in ["blocked", "limited"] {
        let stuck = GoalWords::of(&goal(status, Some(CODEX)));
        assert_eq!((stuck.tone, stuck.ways.as_slice()), (GoalTone::Paused, &[GoalWay::Clear][..]), "{status}: it is not at work and is not to be paused");
        assert_eq!(stuck.head, format!("Goal \u{b7} {status}"));
    }
    // The first line says the goal, as it does for omp.
    let words = GoalWords::of(&goal("active", Some(CODEX)));
    assert_eq!((words.head.as_str(), words.objective.as_str()), ("Goal \u{b7} active", "ship the release"));
}

#[test]
fn omps_goal_lists_nothing_and_has_the_three_buttons_it_always_had() {
    assert_eq!(GoalWords::of(&goal("active", None)).ways, [GoalWay::Pause, GoalWay::Clear]);
    assert_eq!(GoalWords::of(&goal("paused", None)).ways, [GoalWay::Resume, GoalWay::Clear]);
    assert_eq!(GoalWords::of(&goal("completed", None)).ways, [GoalWay::Clear]);
    // `blocked` is a word of the AIR goal only: for omp's goal it is a goal that goes on, as it was.
    assert_eq!(GoalWords::of(&goal("blocked", None)).ways, [GoalWay::Pause, GoalWay::Clear]);
}

#[test]
fn a_goal_that_lists_no_action_goes_over_the_wire_as_it_did_and_the_list_comes_back() {
    let omp = goal("active", None);
    let wire = serde_json::to_value(&omp).expect("JSON");
    assert!(wire.get("actions").is_none(), "an older window reads what it always read: {wire}");
    assert_eq!(serde_json::from_value::<Goal>(wire).expect("a goal"), omp);
    let codex = goal("active", Some(CODEX));
    let wire = serde_json::to_value(&codex).expect("JSON");
    assert_eq!(wire["actions"], serde_json::json!(["set", "pause", "resume", "clear"]));
    assert_eq!(serde_json::from_value::<Goal>(wire).expect("a goal"), codex);
}

#[test]
fn a_goal_of_the_session_is_no_work_that_goes_on_and_a_goal_of_omps_is() {
    assert!(!goal("active", Some(CODEX)).goes_on(), "the live line and Stop do not follow the goal of the session");
    assert!(goal("active", None).goes_on());
    assert!(goal("active", Some(CODEX)).takes("pause") && !goal("active", Some(CLAUDE)).takes("pause"));
    assert!(goal("active", None).takes("pause") && goal("active", None).takes("resume") && goal("active", None).takes("clear"));
}
