//! A Stop that comes while a goal goes on (b456, fix148). bb #6596 found that its Stop left a Codex goal active, so the goal began a turn again
//! at the next load. Cursio reads one goal, omp's (`goal_updated`): the Codex adapter's recorded wire has none (`wires/README.md`: no turn yet)
//! and the engine has no word of a Codex goal, so the question is put to the goal it has. omp runs the turns of a goal by itself and the
//! Thread says Working for them, with a Stop; the engine ended a Stop that came with no turn open before it sent anything, so the goal went
//! on and was active at the next load. A stand-in agent is a list of messages, never a real one.

use super::*;

/// A Thread whose first turn (the request with the id 3) has just ended, and what a window made of what it was told.
fn after_a_turn() -> (Talk, chat::ChatLog) {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    let mut log = chat::ChatLog::default();
    thread_of(&mut talk, &mut log);
    assert!(log.working.is_none());
    (talk, log)
}

fn thread_of(talk: &mut Talk, log: &mut chat::ChatLog) {
    for event in talk.heard() {
        log.apply(event);
    }
}

fn goal(status: &str) -> Value {
    json!({"sessionUpdate": "goal_updated", "goal": {"id": "g1", "objective": "ship it", "status": status}})
}

/// A goal that goes on, and a tool that it begins between turns: the Thread says Working.
fn at_work_on_a_goal() -> (Talk, chat::ChatLog) {
    let (mut talk, mut log) = after_a_turn();
    talk.update(goal("active"));
    talk.update(call("g-tool", "Working on the goal", "other", "in_progress"));
    thread_of(&mut talk, &mut log);
    assert!(log.working.is_some(), "a goal that goes on is work");
    (talk, log)
}

/// What the agent was asked of its goal, in the order it was asked: the `op` of each `omp/goal`.
fn goal_ops(talk: &Talk) -> Vec<String> {
    talk.sent.iter().filter(|sent| sent["method"] == "omp/goal").map(|sent| sent["params"]["op"].as_str().unwrap_or_default().to_string()).collect()
}

fn cancels(talk: &Talk) -> usize {
    talk.sent_methods().iter().filter(|method| *method == "session/cancel").count()
}

#[test]
fn stop_pauses_a_goal_that_goes_on_between_turns_so_the_next_load_starts_no_turn() {
    let (mut talk, mut log) = at_work_on_a_goal();
    talk.says(chat::Input::Cancel);
    let methods = talk.sent_methods();
    assert_eq!(goal_ops(&talk), ["pause"], "the goal is paused, as the strip's Pause does it: {methods:?}");
    assert_eq!(cancels(&talk), 1, "and what the agent does now is stopped, as any Stop stops it: {methods:?}");
    // Paused first: a goal that is told to stop and not to wait begins its next turn at once.
    let pause = methods.iter().position(|method| method == "omp/goal");
    let cancel = methods.iter().position(|method| method == "session/cancel");
    assert!(pause < cancel, "{methods:?}");
    // The Thread is at rest and says the goal is paused, whatever the agent answers and whenever.
    thread_of(&mut talk, &mut log);
    assert!(log.goal.as_ref().is_some_and(chat::Goal::is_paused), "the goal's line says paused: {:?}", log.goal);
    assert!(log.working.is_none(), "nothing is at work, and no Stop is offered for what is not");
    // A second Stop has nothing left to stop.
    talk.says(chat::Input::Cancel);
    assert_eq!(goal_ops(&talk), ["pause"]);
    assert_eq!(cancels(&talk), 1);
}

#[test]
fn a_goal_that_a_stop_paused_is_resumed_from_its_line_as_any_paused_goal_is() {
    let (mut talk, mut log) = at_work_on_a_goal();
    talk.says(chat::Input::Cancel);
    talk.says(chat::Input::Goal { op: "resume".into(), objective: None });
    assert_eq!(goal_ops(&talk), ["pause", "resume"]);
    thread_of(&mut talk, &mut log);
    assert!(log.goal.as_ref().is_some_and(chat::Goal::goes_on), "{:?}", log.goal);
}

#[test]
fn a_stop_with_no_goal_that_goes_on_sends_nothing_as_it_did() {
    for (how, said) in [
        ("none", None),
        ("paused", Some(goal("paused"))),
        ("done", Some(goal("completed"))),
        ("cleared", Some(json!({"sessionUpdate": "goal_updated", "goal": null}))),
    ] {
        let (mut talk, _) = after_a_turn();
        if let Some(said) = said {
            talk.update(said);
        }
        talk.says(chat::Input::Cancel);
        assert_eq!(cancels(&talk), 0, "{how}: {:?}", talk.sent_methods());
        assert!(goal_ops(&talk).is_empty(), "{how}");
    }
}

#[test]
fn a_stop_inside_a_turn_is_the_stop_it_was_and_leaves_the_goal_to_the_agent() {
    // bb pauses the goal here too. Whether Cursio should is the owner's word: this pins what a Stop in a turn does today, which is one cancel.
    let (mut talk, _) = after_a_turn();
    talk.update(goal("active"));
    talk.says(chat::Input::Say { text: "and then?".into(), files: vec![] });
    talk.says(chat::Input::Cancel);
    assert_eq!(cancels(&talk), 1);
    assert!(goal_ops(&talk).is_empty(), "{:?}", talk.sent_methods());
}
