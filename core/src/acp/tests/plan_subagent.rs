//! A helper's checklist is not the Thread's list. From 0.103.0 Claude's adapter sends the checklist of a subagent (its `TodoWrite`) as a typed `plan_update` of the
//! kind `items` with the id `plan:<toolUseId>`, and takes it away with `plan_removed` for that id (its release note #1558, `plans.js` of the tarball). The Thread has
//! ONE list of steps, the agent's own, which keeps the id `plan` (the plan that a person approved keeps `plan-mode`): a helper's list neither replaces it nor clears
//! it. Up to 0.102.0 every checklist shares the id `plan`, so none of this shows there. What was pinned before stays (`plan_document.rs`): the removal of an id that
//! no document of the Thread has clears the steps. No real agent runs here.

use super::*;

/// A Thread that is up and in a turn, and the log of the window, which is told what the Thread tells.
fn in_a_turn() -> (Talk, chat::ChatLog) {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    let mut log = chat::ChatLog::default();
    told_to(&mut log, talk.heard());
    (talk, log)
}

fn told_to(log: &mut chat::ChatLog, told: Vec<chat::Event>) {
    for event in told {
        log.apply(event);
    }
}

/// A checklist as the adapter sends it: the list whole, as an `items` plan with an id of its own.
fn checklist(id: &str, entries: &[(&str, &str)]) -> Value {
    let entries: Vec<Value> = entries.iter().map(|(what, status)| json!({"content": what, "priority": "medium", "status": status})).collect();
    json!({"sessionUpdate": "plan_update", "plan": {"type": "items", "planId": id, "entries": entries}})
}

fn removed(id: &str) -> Value {
    json!({"sessionUpdate": "plan_removed", "planId": id})
}

/// The cards of steps that the window's log holds, each as the words of its steps and how far each is. A turn has one card, and the log replaces it whole.
fn cards(log: &chat::ChatLog) -> Vec<Vec<(String, chat::StepStatus)>> {
    log.items
        .iter()
        .filter_map(|item| match item {
            chat::Item::Plan(steps) => Some(steps.iter().map(|step| (step.what.clone(), step.status)).collect()),
            _ => None,
        })
        .collect()
}

/// What of a list the window is told: the card of steps, and the Todos over the field.
fn of_a_list(told: &[chat::Event]) -> Vec<&chat::Event> {
    told.iter().filter(|event| matches!(event, chat::Event::Plan { .. } | chat::Event::Todos { .. })).collect()
}

fn step(what: &str, status: chat::StepStatus) -> (String, chat::StepStatus) {
    (what.to_string(), status)
}

#[test]
fn a_helpers_checklist_neither_replaces_nor_clears_the_one_list_of_the_thread() {
    use chat::StepStatus::{Doing, Done, Pending};
    let (mut talk, mut log) = in_a_turn();
    // The agent's own list, three steps, under the id `plan`.
    talk.update(checklist("plan", &[("Read the parser", "completed"), ("Split it in two", "in_progress"), ("Run the tests", "pending")]));
    told_to(&mut log, talk.heard());
    let three = vec![step("Read the parser", Done), step("Split it in two", Doing), step("Run the tests", Pending)];
    assert_eq!(cards(&log), std::slice::from_ref(&three));

    // A subagent writes a checklist of one step under an id of its own: the window is told nothing, and the list is the one it was.
    talk.update(checklist("plan:toolu_1", &[("Grep the callers", "in_progress")]));
    let told = talk.heard();
    assert!(of_a_list(&told).is_empty(), "a helper's list is told to no one: {told:?}");
    told_to(&mut log, told);
    assert_eq!(cards(&log), std::slice::from_ref(&three), "the helper's one step did not take the place of the three");

    // Its list changes and ends, and the adapter takes it away by the id it gave it: the list is the same still.
    talk.update(checklist("plan:toolu_1", &[("Grep the callers", "completed")]));
    talk.update(removed("plan:toolu_1"));
    let told = talk.heard();
    assert!(of_a_list(&told).is_empty(), "nor is the end of it: {told:?}");
    told_to(&mut log, told);
    assert_eq!(cards(&log), std::slice::from_ref(&three), "the removal of the helper's list did not clear the agent's");

    // The agent's own list was not forgotten in between: told again as it is, it is no news, and a step further it is drawn.
    talk.update(checklist("plan", &[("Read the parser", "completed"), ("Split it in two", "in_progress"), ("Run the tests", "pending")]));
    assert!(of_a_list(&talk.heard()).is_empty(), "the same list again is not drawn again");
    talk.update(checklist("plan", &[("Read the parser", "completed"), ("Split it in two", "completed"), ("Run the tests", "in_progress")]));
    let told = talk.heard();
    assert_eq!(told.iter().filter(|event| matches!(event, chat::Event::Plan { .. })).count(), 1, "{told:?}");
    told_to(&mut log, told);
    assert_eq!(cards(&log), [vec![step("Read the parser", Done), step("Split it in two", Done), step("Run the tests", Doing)]]);
}

#[test]
fn a_helpers_checklist_that_comes_before_any_list_of_the_agents_is_not_the_list_either() {
    let (mut talk, mut log) = in_a_turn();
    talk.update(checklist("plan:toolu_9", &[("Read the log", "pending"), ("Count the lines", "pending")]));
    talk.update(removed("plan:toolu_9"));
    let told = talk.heard();
    assert!(of_a_list(&told).is_empty(), "{told:?}");
    told_to(&mut log, told);
    assert!(cards(&log).is_empty(), "a Thread that has no list of its own is not given a helper's: {:?}", cards(&log));
}

#[test]
fn only_an_id_that_begins_with_plan_and_a_colon_is_a_helpers_and_any_other_list_is_the_list_as_before() {
    use chat::StepStatus::Pending;
    for id in ["plan", "plan-b", "planner", "plans:toolu_1", "a-plan:toolu_1", "Plan:toolu_1", "todo", ""] {
        let (mut talk, mut log) = in_a_turn();
        talk.update(checklist("plan", &[("First", "pending"), ("Second", "pending")]));
        told_to(&mut log, talk.heard());
        talk.update(checklist(id, &[("Only", "pending")]));
        told_to(&mut log, talk.heard());
        assert_eq!(cards(&log), [vec![step("Only", Pending)]], "id {id:?} is no helper's, so its list is the list");
    }
}
