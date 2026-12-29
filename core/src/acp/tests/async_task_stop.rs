//! The Stop of a background task (`asyncTasks`, b4762): the frame of a task says whether the agent can end it (`canStop`), a press asks the agent with its own request
//! (`_session/async_task/stop`, `sessionId` and `asyncTaskId`) and only for a task that the frame said it takes, and the row ends by the agent's own word. What the agent
//! cannot do it says in its words. The frames are the shapes of the pinned bridges (`async_tasks.rs`). No agent runs.

use super::async_tasks::{begin, claude_spawn, quiet_thread, state};
use super::*;
use crate::acp::plan::{AgentStatus, Subagent};
use std::time::Duration;

/// The row of the roster with this id, in the last roster that the window was told.
fn row(told: &[chat::Event], id: &str) -> Option<Subagent> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Subagents { items } => items.iter().find(|sub| sub.id == id).cloned(),
        _ => None,
    })
}

/// The requests to stop a task that were sent to the agent.
fn stops(talk: &Talk) -> Vec<Value> {
    talk.sent.iter().filter(|line| line["method"] == "_session/async_task/stop").cloned().collect()
}

/// The notes that were told, as their words and whether they are red.
fn notes(told: &[chat::Event]) -> Vec<(String, bool)> {
    told.iter().filter_map(|event| if let chat::Event::Note { text, bad } = event { Some((text.clone(), *bad)) } else { None }).collect()
}

fn with_a_task() -> Talk {
    let mut talk = quiet_thread();
    begin(&mut talk, "build it");
    talk.update(claude_spawn("bx1", "toolu_9", "Run the build"));
    talk.heard();
    talk
}

#[test]
fn the_frame_of_a_task_says_what_kind_it_is_and_whether_the_agent_can_end_it_and_what_it_said_stands_for_the_words_that_say_neither() {
    let mut talk = quiet_thread();
    begin(&mut talk, "build it");
    talk.update(claude_spawn("bx1", "toolu_9", "Run the build"));
    let spawned = row(&talk.heard(), "bx1").expect("the task is a row");
    assert!(spawned.detached && spawned.can_stop && !spawned.stopping, "{spawned:?}");
    assert_eq!(spawned.task_type.as_deref(), Some("shell"));
    // Progress and state carry neither: what the spawn said stands.
    talk.update(json!({"sessionUpdate": "async_task_progress", "asyncTaskId": "bx1", "description": "Run the build (3 of 5)"}));
    let progressed = row(&talk.heard(), "bx1").unwrap();
    assert!(progressed.can_stop && progressed.task_type.as_deref() == Some("shell") && progressed.description == "Run the build (3 of 5)", "{progressed:?}");
    // A frame that says nothing of a stop, or something that is not `true`, is a task that cannot be stopped from here; a frame with no kind is a `task`.
    for (id, said) in [("w1", None), ("w2", Some(json!(false))), ("w3", Some(json!("yes"))), ("w4", Some(json!(1)))] {
        let mut frame = json!({"sessionUpdate": "async_task_spawned", "asyncTaskId": id, "name": "Review the diff", "showInTranscript": true});
        if let Some(said) = said {
            frame["canStop"] = said;
        }
        talk.update(frame);
        let told = row(&talk.heard(), id).unwrap();
        assert!(!told.can_stop && told.task_type.as_deref() == Some("task"), "{id}: {told:?}");
    }
}

#[test]
fn the_stop_of_a_task_is_the_agents_own_request_once_and_the_row_says_it_was_asked_until_the_agent_says_the_end() {
    let mut talk = with_a_task();
    talk.says(chat::Input::StopTask { id: "bx1".into() });
    assert_eq!(stops(&talk).len(), 1, "one request: {:?}", talk.sent);
    assert_eq!(stops(&talk)[0]["params"], json!({"sessionId": "s1", "asyncTaskId": "bx1"}));
    assert!(row(&talk.heard(), "bx1").unwrap().stopping, "the row says that the agent was asked");
    // A second press while the first waits sends nothing.
    talk.says(chat::Input::StopTask { id: "bx1".into() });
    assert_eq!(stops(&talk).len(), 1);
    // The agent took it: nothing is said, and the row ends by the agent's own word.
    let id = stops(&talk)[0]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopped": true}}));
    assert!(notes(&talk.heard()).is_empty());
    talk.update(state("bx1", "stopped", None));
    assert_eq!(row(&talk.heard(), "bx1").unwrap().status, AgentStatus::Aborted);
}

#[test]
fn a_stop_that_the_agent_did_not_take_says_so_once_in_its_words_and_gives_the_stop_back() {
    let mut talk = with_a_task();
    // It had ended or was being stopped already: `stopped: false`.
    talk.says(chat::Input::StopTask { id: "bx1".into() });
    let id = stops(&talk)[0]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopped": false}}));
    let told = talk.heard();
    let said = notes(&told);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].1 && said[0].0.contains("did not stop Run the build"), "{said:?}");
    assert!(!row(&told, "bx1").unwrap().stopping, "the Stop is back: it can be pressed again");
    // A refusal says its own words.
    talk.says(chat::Input::StopTask { id: "bx1".into() });
    assert_eq!(stops(&talk).len(), 2, "the press that follows is asked again");
    let id = stops(&talk)[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": "not allowed"}}));
    let told = talk.heard();
    let said = notes(&told);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].1 && said[0].0.contains("did not stop Run the build: not allowed"), "{said:?}");
    assert!(!row(&told, "bx1").unwrap().stopping);
}

#[test]
fn a_stop_that_the_agent_never_answers_has_the_stop_back_when_the_time_is_out_with_one_line_and_the_next_press_asks_again() {
    let mut talk = with_a_task();
    talk.says(chat::Input::StopTask { id: "bx1".into() });
    assert!(row(&talk.heard(), "bx1").unwrap().stopping);
    // Not yet: the agent has its few seconds, and the row still says that it was asked.
    talk.later(Duration::from_secs(4));
    talk.ev(Ev::Tick);
    let told = talk.heard();
    assert!(notes(&told).is_empty(), "{told:?}");
    talk.later(Duration::from_secs(10));
    talk.ev(Ev::Tick);
    let told = talk.heard();
    let said = notes(&told);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].1 && said[0].0.contains("did not stop Run the build"), "{said:?}");
    assert!(!row(&told, "bx1").unwrap().stopping, "the Stop is back: it can be pressed again");
    // It says it once. The request that was never answered is not held against the press that follows, which asks again.
    talk.later(Duration::from_secs(60));
    talk.ev(Ev::Tick);
    assert!(notes(&talk.heard()).is_empty());
    talk.says(chat::Input::StopTask { id: "bx1".into() });
    assert_eq!(stops(&talk).len(), 2, "{:?}", talk.sent);
    // The answer to the first request, which comes late, changes nothing: no line, and the second press still waits for its own answer.
    let late = stops(&talk)[0]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": late, "result": {"stopped": false}}));
    let told = talk.heard();
    assert!(notes(&told).is_empty(), "{told:?}");
    talk.says(chat::Input::StopTask { id: "bx1".into() });
    assert_eq!(stops(&talk).len(), 2, "a press while the second request waits sends nothing: {:?}", talk.sent);
}

#[test]
fn a_stop_that_the_agent_took_is_not_given_back_when_the_time_runs_out_and_the_row_ends_by_the_agents_word() {
    let mut talk = with_a_task();
    talk.says(chat::Input::StopTask { id: "bx1".into() });
    let id = stops(&talk)[0]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopped": true}}));
    talk.heard();
    talk.later(Duration::from_secs(30));
    talk.ev(Ev::Tick);
    let told = talk.heard();
    assert!(notes(&told).is_empty(), "{told:?}");
    talk.update(state("bx1", "stopped", None));
    assert_eq!(row(&talk.heard(), "bx1").unwrap().status, AgentStatus::Aborted);
}

#[test]
fn no_request_goes_for_a_task_whose_frame_said_nothing_of_a_stop_one_that_is_over_or_a_word_that_is_none() {
    let mut talk = with_a_task();
    talk.update(json!({"sessionUpdate": "async_task_spawned", "asyncTaskId": "w1", "name": "Review the diff", "taskType": "workflow", "showInTranscript": true}));
    talk.update(claude_spawn("done1", "toolu_10", "Ran the tests"));
    talk.update(state("done1", "completed", None));
    talk.heard();
    for id in ["w1", "done1", "nobody", "", "  "] {
        talk.says(chat::Input::StopTask { id: id.into() });
    }
    assert!(stops(&talk).is_empty(), "nothing is asked for them: {:?}", stops(&talk));
    assert!(!row(&talk.heard(), "w1").is_some_and(|row| row.stopping), "and no row says that it was asked");
}

#[test]
fn a_helper_that_is_no_task_of_the_agent_is_asked_nothing() {
    // A helper (omp's, or a child of any agent) is no task of the agent's: it has no kind and no word of a stop, and the request is not sent for it.
    let mut talk = quiet_thread();
    begin(&mut talk, "scout it");
    talk.update(json!({"sessionUpdate": "subagent_spawned", "subagentId": "job", "title": "Scout", "toolCallId": "t1"}));
    talk.heard();
    talk.says(chat::Input::StopTask { id: "job".into() });
    assert!(stops(&talk).is_empty(), "{:?}", stops(&talk));
}
