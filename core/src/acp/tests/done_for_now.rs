//! A helper whose turn ends while background tasks of its own still run is done for now, not finished (b4277): they will wake it and it will report again. Its
//! engine knows them (the roster, the rows that run apart from a call) and says how many with the Done, so that the Manager is not told `finished` over an answer
//! that is not the last. A Done with none left is the Done it always was. What the Manager's Thread says of such a wake is tested on the Manager's side too. No
//! agent runs: the frames are the ones of `async_tasks`.

use super::async_tasks::{begin, claude_spawn, end, quiet_thread, state};
use super::hostile::{at_work, ends_turn};
use super::*;

/// The Done that the last turn ended with, as the window's server was told it.
fn the_done(talk: &Talk) -> Told {
    talk.told.iter().rev().find(|told| told.state == Some(AgentState::Done)).cloned().unwrap_or_else(|| panic!("a Done was told: {:?}", talk.told))
}

/// A Thread whose turn put `tasks` commands in the background and then ended.
fn thread_with_tasks(tasks: usize) -> Talk {
    let mut talk = quiet_thread();
    begin(&mut talk, "serve it");
    for n in 0..tasks {
        talk.update(claude_spawn(&format!("bx{n}"), &format!("toolu_{n}"), &format!("Run server {n}")));
    }
    end(&mut talk);
    talk
}

#[test]
fn a_turn_that_ends_with_background_tasks_running_is_told_done_with_how_many() {
    for tasks in [1_u32, 2, 5] {
        let talk = thread_with_tasks(tasks as usize);
        let done = the_done(&talk);
        assert_eq!(done.background, Some(tasks), "{tasks} tasks run: {done:?}");
        assert_eq!(done.message.as_deref(), Some("done"), "the answer of the turn is told as it was: {done:?}");
    }
}

#[test]
fn a_turn_that_ends_with_nothing_in_the_background_is_the_plain_done_it_always_was() {
    let talk = thread_with_tasks(0);
    let done = the_done(&talk);
    assert_eq!(done.background, None, "{done:?}");
    assert_eq!(done, Told { state: Some(AgentState::Done), message: Some("done".to_string()), agent: done.agent.clone(), ..Told::default() }, "nothing else came with it");
}

#[test]
fn a_task_that_ended_is_not_counted_whether_it_completed_failed_or_was_stopped() {
    let mut talk = quiet_thread();
    begin(&mut talk, "three things");
    for n in 0..4 {
        talk.update(claude_spawn(&format!("bx{n}"), &format!("toolu_{n}"), &format!("Run job {n}")));
    }
    talk.update(state("bx0", "completed", None));
    talk.update(state("bx1", "failed", Some("exit code 2")));
    talk.update(state("bx2", "stopped", None));
    end(&mut talk);
    assert_eq!(the_done(&talk).background, Some(1), "only the one that still runs is counted");
    // And with the last one ended before the turn does, the Done is plain.
    let mut talk = quiet_thread();
    begin(&mut talk, "one thing");
    talk.update(claude_spawn("bx9", "toolu_9", "Run the build"));
    talk.update(state("bx9", "completed", None));
    end(&mut talk);
    assert_eq!(the_done(&talk).background, None);
}

#[test]
fn the_done_after_a_wake_with_nothing_left_running_is_plain() {
    let mut talk = thread_with_tasks(2);
    assert_eq!(the_done(&talk).background, Some(2));
    // Both end; they wake the agent, which answers and ends its turn: that end is the last.
    talk.update(state("bx0", "completed", Some("12 passed")));
    talk.update(state("bx1", "completed", None));
    talk.heard();
    talk.told.clear();
    begin(&mut talk, "they ended");
    end(&mut talk);
    let done = the_done(&talk);
    assert_eq!(done.background, None, "nothing is left to wake it: {done:?}");
}

#[test]
fn a_wake_that_leaves_some_tasks_running_is_done_for_now_again_with_the_number_that_are_left() {
    let mut talk = thread_with_tasks(3);
    assert_eq!(the_done(&talk).background, Some(3));
    talk.update(state("bx0", "completed", None));
    talk.update(state("bx1", "completed", None));
    talk.heard();
    talk.told.clear();
    begin(&mut talk, "two ended");
    end(&mut talk);
    assert_eq!(the_done(&talk).background, Some(1), "{:?}", talk.told);
}

#[test]
fn the_rail_still_says_done_when_the_turn_ends_with_tasks_running_and_only_the_done_carries_a_number() {
    // `at_work` does not look at the roster on purpose: the person's rail says Done, and the number is for the Manager's report.
    let talk = thread_with_tasks(2);
    assert!(talk.told.iter().all(|told| told.state == Some(AgentState::Done) || told.background.is_none()), "only a Done says how many: {:?}", talk.told);
    assert_eq!(the_done(&talk).state, Some(AgentState::Done));
}

fn wake(state: AgentState, message: Option<&str>, background: u32) -> chat::Input {
    chat::Input::SubagentWake(crate::wire::SubagentWake {
        background,
        parent_pane: 1,
        child_pane: 2,
        child_name: Some("builder".into()),
        state,
        message: message.map(str::to_string),
        ask: None,
        report: None,
        waited: false,
    })
}

#[test]
fn a_manager_thread_notes_that_a_helper_is_done_for_now_and_tells_its_model_the_same_words() {
    let mut talk = at_work();
    ends_turn(&mut talk, 3);
    talk.heard();
    talk.says(wake(AgentState::Done, Some("Built the server"), 2));
    let told = talk.heard();
    let words = crate::manager::background_note("builder", 2);
    assert!(words.contains("done for now, 2 background tasks still run and will wake it"), "{words}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: false } if *text == words)), "the Thread's note: {told:?}");
    let sent = prompts_sent(&talk);
    let report = sent.last().expect("the model is told");
    assert!(report.contains("done for now, 2 background tasks still run and will wake it"), "{report}");
    assert!(!report.contains("finished"), "it has not finished: {report}");
}

#[test]
fn a_manager_thread_says_one_task_in_the_singular() {
    let mut talk = at_work();
    ends_turn(&mut talk, 3);
    talk.heard();
    talk.says(wake(AgentState::Done, Some("Built the server"), 1));
    let told = talk.heard();
    let words = crate::manager::background_note("builder", 1);
    assert!(words.contains("done for now, 1 background task still runs and will wake it"), "{words}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, .. } if *text == words)), "{told:?}");
    assert!(prompts_sent(&talk).last().is_some_and(|report| report.contains("1 background task still runs")), "{:?}", prompts_sent(&talk));
}

#[test]
fn a_plain_done_has_no_such_note_and_the_model_is_told_finished_as_before() {
    let mut talk = at_work();
    ends_turn(&mut talk, 3);
    talk.heard();
    talk.says(wake(AgentState::Done, Some("Built the server"), 0));
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { text, .. } if text.contains("done for now"))), "{told:?}");
    let sent = prompts_sent(&talk);
    let report = sent.last().expect("the model is told");
    assert!(report.contains("finished") && !report.contains("done for now"), "{report}");
}
