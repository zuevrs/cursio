//! omp's goal that was dropped stays dropped (b164). `goal_updated` was read by `parse_goal(v).or_else(|| from_value(v))`: `parse_goal` says
//! none for a goal that was dropped, for one with no objective and for what is not a goal, and the fallback then made a goal of the same
//! value, because every field of `chat::Goal` has a default and no other field is refused. `{"dropped": true}` became a goal with no status,
//! which `Goal::goes_on` takes for a goal that goes on, and the Thread kept its Stop and its Working for a goal that was gone. The real
//! bridge words a dropped goal as `null`, so only an agent that is not the bridge could say it so. A stand-in agent is a list of
//! messages, never a real one.

use super::*;
use crate::wire::AgentState;

/// A Thread whose first turn (the request with the id 3) has ended, and what a window made of what it was told: the same setting as
/// `goal_end`, where a goal is what omp goes on with between turns.
fn after_a_turn() -> (Talk, chat::ChatLog) {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    let mut log = chat::ChatLog::default();
    thread_of(&mut talk, &mut log);
    (talk, log)
}

fn thread_of(talk: &mut Talk, log: &mut chat::ChatLog) {
    for event in talk.heard() {
        log.apply(event);
    }
}

fn goal_updated(goal: Value) -> Value {
    json!({"sessionUpdate": "goal_updated", "goal": goal})
}

/// What a window is told of the goal when the agent says `goal`: the goal of the last `Event::Goal` it is given, `None` when it is given none.
fn told_goal(goal: Value) -> Option<Option<chat::Goal>> {
    let (mut talk, _) = after_a_turn();
    talk.update(goal_updated(goal));
    talk.heard().into_iter().rev().find_map(|event| match event {
        chat::Event::Goal { goal } => Some(goal),
        _ => None,
    })
}

#[test]
fn a_goal_that_omp_dropped_is_none_in_whatever_words_the_agent_says_it() {
    let dropped: [(&str, Value); 6] = [
        ("dropped", json!({"dropped": true})),
        ("dropped, with what else a goal has", json!({"dropped": true, "id": "g1", "objective": "ship it", "status": "active"})),
        ("a status of dropped", json!({"status": "dropped", "objective": "x"})),
        ("a status of dropped, as the words come", json!({"id": "g1", "objective": "ship it", "status": " Dropped "})),
        ("dropped inside the wrapper", json!({"goal": {"id": "g1", "objective": "ship it", "status": "dropped"}})),
        ("a mode of dropped", json!({"state": {"mode": "dropped"}, "objective": "ship it"})),
    ];
    for (how, said) in dropped {
        // The goal goes on between turns and a tool begins in it: that is work, as `goal_end` says.
        let (mut talk, mut log) = after_a_turn();
        talk.update(goal_updated(json!({"id": "g1", "objective": "ship it", "status": "active"})));
        talk.update(call("g-tool", "Working on the goal", "other", "in_progress"));
        thread_of(&mut talk, &mut log);
        assert!(log.working.is_some() && log.goal.is_some(), "{how}: a goal that goes on is work");

        talk.update(goal_updated(said));
        let told = talk.heard();
        assert!(told.iter().any(|event| matches!(event, chat::Event::Goal { goal: None })), "{how}: the window is told the goal is gone: {told:?}");
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Goal { goal: Some(_) })), "{how}: and no goal that goes on: {told:?}");
        for event in told {
            log.apply(event);
        }
        assert!(log.goal.is_none(), "{how}: the goal line is gone");
        assert!(log.working.is_none(), "{how}: nothing is at work, and the Thread would offer a Stop that has no turn to stop");
        assert_eq!(talk.told.last().map(|told| told.state), Some(Some(AgentState::Done)), "{how}: the rail is told the agent is done and not at work");
    }
}

/// What `parse_goal` says no goal to is none to the window as well: a value with no objective is no goal, and a number, a list or an empty
/// object is not one either (the fallback made a goal with no status of each of them, and a goal with no status goes on).
#[test]
fn what_is_not_a_goal_is_none_and_null_is_still_none() {
    let none: [(&str, Value); 10] = [
        ("null", Value::Null),
        ("a string", json!("x")),
        ("a number", json!(5)),
        ("a bool", json!(true)),
        ("a list", json!([])),
        ("a list of what a goal is made of", json!(["g1", "ship it", "active"])),
        ("an empty object", json!({})),
        ("an objective of nothing", json!({"id": "g1", "objective": "", "status": "active"})),
        ("an objective of blanks", json!({"objective": "  \t "})),
        ("no objective and a status", json!({"status": "paused"})),
    ];
    for (how, said) in none {
        assert_eq!(told_goal(said), Some(None), "{how}");
    }
    // An update that has no goal in it at all is none too.
    let (mut talk, _) = after_a_turn();
    talk.update(json!({"sessionUpdate": "goal_updated"}));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Goal { goal: None })));
}

/// The two ways a goal reaches the engine are read as they were: Cursio's own shape, which the bridge says (every field of `chat::Goal`, the
/// budgets in snake case), and omp's own words (the budgets in camel case) which a plain agent may say. The first is why the fallback had
/// nothing to keep: `parse_goal` reads it, and what the fallback read that `parse_goal` did not was only what `parse_goal` had refused.
#[test]
fn a_goal_in_cursios_own_shape_or_in_omps_words_is_still_read() {
    let own = chat::Goal {
        id: "g1".into(),
        objective: "ship it".into(),
        status: "active".into(),
        tokens_used: Some(12_400),
        token_budget: Some(50_000),
        time_used_seconds: Some(75),
        time_budget_seconds: Some(600),
        actions: None,
    };
    for status in ["active", "paused", "completed", "failed", "stopped", "blocked"] {
        let goal = chat::Goal { status: status.into(), ..own.clone() };
        assert_eq!(told_goal(serde_json::to_value(&goal).unwrap()), Some(Some(goal)), "{status}");
    }
    // A goal with nothing of the budget in it, as the bridge says it (a field that is none is not said).
    let bare = chat::Goal { id: "g2".into(), objective: "tidy".into(), status: "active".into(), ..chat::Goal::default() };
    assert_eq!(told_goal(serde_json::to_value(&bare).unwrap()), Some(Some(bare)));
    // omp's words: camel case, and a goal in the wrapper that `get_state` has.
    let omps = json!({"id": "g1", "objective": "ship it", "status": "active", "tokensUsed": 12_400, "tokenBudget": 50_000, "timeUsedSeconds": 75, "timeBudgetSeconds": 600});
    assert_eq!(told_goal(omps.clone()), Some(Some(own.clone())));
    assert_eq!(told_goal(json!({"goal": omps})), Some(Some(own)));
}
