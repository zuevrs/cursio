//! b728: the plan that the person has seen is not taken away while the agent works. Cursor Agent tells its plan as a whole list each time it
//! changes, and while it works the count of the entries goes 1, 3, 1, 3 (an update that carries only the entries that changed is a list of its
//! own): the card of the plan, replaced by what came, jumped in height with each update and its counter (`1 of 3`) went back. A plan replaces the
//! one that was told only when it has at least as many entries and no fewer of them done; a smaller one is held and is told when the turn ends, so
//! the last plan of a turn is always what is left. Stand-in updates only, no real agent.

use super::*;

/// A plan as the agent tells it: the words of each entry and its status.
fn plan(entries: &[(&str, &str)]) -> Value {
    let entries: Vec<Value> = entries.iter().map(|(content, status)| json!({"content": content, "priority": "medium", "status": status})).collect();
    json!({"sessionUpdate": "plan", "entries": entries})
}

/// A Thread whose turn is at work, and the log of what a window was told, with what its counter said after each thing it was told.
struct Seen {
    talk: Talk,
    log: chat::ChatLog,
    counters: Vec<(usize, usize)>,
}

impl Seen {
    fn at_work() -> Seen {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
        talk.up();
        let mut seen = Seen { talk, log: chat::ChatLog::default(), counters: Vec::new() };
        seen.hear();
        seen
    }

    /// What a window was told since, applied to its log; what the counter of the plan said after each event is kept (done, of).
    fn hear(&mut self) {
        for event in self.talk.heard() {
            self.log.apply(event);
            if let Some(progress) = self.log.progress() {
                self.counters.push((progress.done, progress.of));
            }
        }
    }

    fn tells(&mut self, update: Value) {
        self.talk.update(update);
        self.hear();
    }

    /// The turn ends, as the agent says it.
    fn ends(&mut self, request: u64) {
        self.talk.hears(json!({"jsonrpc": "2.0", "id": request, "result": {"stopReason": "end_turn"}}));
        self.talk.settle();
        self.hear();
    }

    /// The plan that the Thread shows: how many steps are done and how many it has, in the last row of a plan.
    fn shows(&self) -> Option<(usize, usize)> {
        self.log.items.iter().rev().find_map(|item| match item {
            chat::Item::Plan(steps) => Some((steps.iter().filter(|step| step.status == chat::StepStatus::Done).count(), steps.len())),
            _ => None,
        })
    }

    /// How many rows of a plan the Thread has: one for each turn that told one.
    fn rows(&self) -> usize {
        self.log.items.iter().filter(|item| matches!(item, chat::Item::Plan(_))).count()
    }

    /// The counter never went back: the count of the steps and the count of the steps done only go up inside the turn.
    fn counter_never_went_back(&self) -> bool {
        self.counters.windows(2).all(|pair| pair[1].0 >= pair[0].0 && pair[1].1 >= pair[0].1)
    }
}

#[test]
fn the_plan_of_three_that_the_person_saw_stays_while_the_agent_tells_smaller_ones_and_the_last_plan_wins_at_the_end() {
    let mut seen = Seen::at_work();
    seen.tells(plan(&[("Read the code", "in_progress"), ("Change it", "pending"), ("Run the tests", "pending")]));
    assert_eq!(seen.shows(), Some((0, 3)));
    // One entry only (the one that changed): the card is not replaced by it.
    seen.tells(plan(&[("Read the code", "completed")]));
    assert_eq!(seen.shows(), Some((0, 3)), "a plan of one does not take the plan of three away");
    // The whole list again, a step further: it is told.
    seen.tells(plan(&[("Read the code", "completed"), ("Change it", "in_progress"), ("Run the tests", "pending")]));
    assert_eq!(seen.shows(), Some((1, 3)));
    // Two entries: held again.
    seen.tells(plan(&[("Read the code", "completed"), ("Change it", "completed")]));
    assert_eq!(seen.shows(), Some((1, 3)), "the card does not shrink while the agent works");
    assert_eq!(seen.rows(), 1, "and it is the same row all through");
    assert!(seen.counter_never_went_back(), "{:?}", seen.counters);
    // The turn ends: the last plan that the agent told is the one that is left.
    seen.ends(3);
    assert_eq!(seen.shows(), Some((2, 2)), "the last plan of a turn wins");
    assert_eq!(seen.rows(), 1);
}

#[test]
fn a_plan_with_the_same_steps_but_fewer_of_them_done_is_held_as_well() {
    let mut seen = Seen::at_work();
    seen.tells(plan(&[("Read", "completed"), ("Change", "in_progress"), ("Test", "pending")]));
    assert_eq!(seen.shows(), Some((1, 3)));
    // The counter would go from 1 of 3 to 0 of 3.
    seen.tells(plan(&[("Read", "in_progress"), ("Change", "pending"), ("Test", "pending")]));
    assert_eq!(seen.shows(), Some((1, 3)));
    assert!(seen.counter_never_went_back(), "{:?}", seen.counters);
    seen.ends(3);
    assert_eq!(seen.shows(), Some((0, 3)), "and it is what is left when the turn ends, as it is the last");
}

#[test]
fn a_plan_that_has_as_many_entries_or_more_and_no_fewer_done_is_told_at_once() {
    let mut seen = Seen::at_work();
    seen.tells(plan(&[("Read", "in_progress")]));
    assert_eq!(seen.shows(), Some((0, 1)));
    seen.tells(plan(&[("Read", "completed"), ("Change", "in_progress"), ("Test", "pending")]));
    assert_eq!(seen.shows(), Some((1, 3)), "more entries: at once");
    seen.tells(plan(&[("Read", "completed"), ("Change", "in_progress"), ("Test", "pending"), ("Ship", "pending")]));
    assert_eq!(seen.shows(), Some((1, 4)));
    seen.tells(plan(&[("Read", "completed"), ("Change", "completed"), ("Test", "in_progress"), ("Ship", "pending")]));
    assert_eq!(seen.shows(), Some((2, 4)), "as many, and one more done: at once");
    assert!(seen.counter_never_went_back(), "{:?}", seen.counters);
}

#[test]
fn a_turn_that_begins_has_no_memory_of_the_plan_of_the_one_before() {
    let mut seen = Seen::at_work();
    seen.tells(plan(&[("Read", "completed"), ("Change", "completed"), ("Test", "in_progress")]));
    seen.ends(3);
    assert_eq!(seen.shows(), Some((2, 3)));
    // The next turn tells a plan of one entry: it is the plan of that turn, as it is told.
    seen.talk.says(chat::Input::Say { text: "and one more thing".into(), files: vec![] });
    seen.hear();
    seen.tells(plan(&[("One more thing", "in_progress")]));
    assert_eq!(seen.shows(), Some((0, 1)));
    assert_eq!(seen.rows(), 2, "a row of a plan for each turn");
}

#[test]
fn a_plan_that_the_agent_takes_away_is_told_at_once_and_the_next_one_is_not_held_against_it() {
    let mut seen = Seen::at_work();
    seen.tells(plan(&[("Read", "completed"), ("Change", "in_progress"), ("Test", "pending")]));
    assert_eq!(seen.shows(), Some((1, 3)));
    seen.tells(plan(&[]));
    assert_eq!(seen.shows(), Some((0, 0)), "a list with nothing in it is a plan taken away, and it is told");
    seen.tells(plan(&[("A new start", "in_progress")]));
    assert_eq!(seen.shows(), Some((0, 1)), "what comes after it is told as it is");
}

#[test]
fn where_no_turn_is_at_work_every_plan_is_told_as_it_comes() {
    // A session that is loaded tells the plans that were made in it, one after another: nothing is held, and nothing waits for an end that does not come.
    let mut talk = Talk::new(chatty());
    talk.up();
    let mut seen = Seen { talk, log: chat::ChatLog::default(), counters: Vec::new() };
    seen.hear();
    seen.tells(plan(&[("Read", "in_progress"), ("Change", "pending"), ("Test", "pending")]));
    assert_eq!(seen.shows(), Some((0, 3)));
    seen.tells(plan(&[("Read", "completed")]));
    assert_eq!(seen.shows(), Some((1, 1)), "told as it came");
}

#[test]
fn a_list_that_comes_by_another_update_replaces_the_plan_as_it_always_did_and_the_next_plan_is_measured_against_it() {
    // omp's todo tool says its list whole in an update of its own: it is the agent's own list and is not held, however small it is. Only the ACP
    // `plan` update is the one that flickered (Cursor Agent), and the pin of `plans::clearing_plan_clears_chat_log_plan...` says that a todo list
    // replaces the plan that came before it.
    let mut seen = Seen::at_work();
    seen.tells(plan(&[("Read", "in_progress"), ("Change", "pending"), ("Test", "pending")]));
    assert_eq!(seen.shows(), Some((0, 3)));
    seen.tells(json!({"sessionUpdate": "todo_state", "todos": [{"content": "Step one", "status": "in_progress"}]}));
    assert_eq!(seen.shows(), Some((0, 1)), "the list of the todo tool is told as it came");
    seen.tells(plan(&[("Read", "completed"), ("Change", "pending")]));
    assert_eq!(seen.shows(), Some((1, 2)), "and a plan after it is measured against that list: two entries are more than one");
}
