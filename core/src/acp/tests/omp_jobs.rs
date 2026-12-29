//! The commands that omp runs in the background, as rows of the Thread's tray (`omp_jobs`, the update that the bridge tells after it read omp's `/jobs`): a row for each command that runs, apart from the turn and
//! with the Stop where omp takes one; the row ends when the list no longer has the command, completed, or stopped where the person pressed its Stop; and a press is the bridge's notice `omp/stop_job` and never the
//! request that another agent's task takes. What the bridge tells is made here by hand, in the words it uses. No agent runs.

use super::*;
use crate::acp::plan::{AgentStatus, Subagent};

const A: &str = "omp-job:bash_1";
const B: &str = "omp-job:bash_2";

/// The update with the commands that run (`ids` with their words) and whether omp takes a Stop for them.
fn listing(jobs: &[(&str, &str)], can_kill: bool) -> Value {
    json!({"sessionUpdate": "omp_jobs", "canKill": can_kill, "jobs": jobs.iter().map(|(id, command)| json!({"id": id, "command": command})).collect::<Vec<_>>()})
}

/// The row of the roster with this id, in the last roster that the window was told.
fn row(told: &[chat::Event], id: &str) -> Option<Subagent> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Subagents { items } => items.iter().find(|sub| sub.id == id).cloned(),
        _ => None,
    })
}

fn rosters(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::Subagents { .. })).count()
}

/// The Stops that were sent to omp's bridge.
fn stops(talk: &Talk) -> Vec<Value> {
    talk.sent.iter().filter(|line| line["method"] == "omp/stop_job").cloned().collect()
}

/// What else a press might have sent: the request that other agents' tasks take, and the cancelling of a session.
fn other_stops(talk: &Talk) -> usize {
    talk.sent.iter().filter(|line| line["method"] == "_session/async_task/stop" || line["method"] == "session/cancel").count()
}

/// Lets `by` pass, and the engine is ticked once.
fn pass(talk: &mut Talk, by: Duration) {
    talk.later(by);
    talk.ev(Ev::Tick);
}

fn with_two() -> Talk {
    let mut talk = omp_thread();
    talk.update(listing(&[("bash_1", "sleep 100"), ("bash_2", "npm run dev")], true));
    talk.heard();
    talk
}

#[test]
fn a_command_that_runs_is_a_row_of_the_tray_that_runs_apart_with_the_stop_that_omp_takes() {
    let mut talk = omp_thread();
    talk.update(listing(&[("bash_1", "sleep 100"), ("bash_2", "npm run dev")], true));
    let told = talk.heard();
    let first = row(&told, A).expect("a row for the first command");
    assert!(first.detached && first.can_stop && !first.stopping && !first.wakes_nobody, "{first:?}");
    assert_eq!((first.task_type.as_deref(), first.status, first.description.as_str()), (Some("shell"), AgentStatus::Running, "sleep 100"));
    assert!(row(&told, B).is_some_and(|second| second.description == "npm run dev"));
    // The same list again is no news, and a command that is new has a row beside the others.
    talk.update(listing(&[("bash_1", "sleep 100"), ("bash_2", "npm run dev")], true));
    assert_eq!(rosters(&talk.heard()), 0);
    talk.update(listing(&[("bash_1", "sleep 100"), ("bash_2", "npm run dev"), ("bash_3", "make")], true));
    assert!(row(&talk.heard(), "omp-job:bash_3").is_some());
}

#[test]
fn where_omp_names_no_kill_the_row_has_no_stop_and_a_press_sends_nothing_at_all() {
    let mut talk = omp_thread();
    talk.update(listing(&[("bash_1", "sleep 100")], false));
    let told = talk.heard();
    assert!(!row(&told, A).expect("a row").can_stop);
    talk.says(chat::Input::StopTask { id: A.into() });
    assert!(stops(&talk).is_empty() && other_stops(&talk) == 0, "{:?}", talk.sent);
    // omp's list of commands may come after the first list: the Stop is learned, and a row that has one does not lose it.
    talk.update(listing(&[("bash_1", "sleep 100")], true));
    assert!(row(&talk.heard(), A).expect("the row is told again").can_stop);
    talk.update(listing(&[("bash_1", "sleep 100")], false));
    assert!(row(&talk.heard(), A).is_none_or(|told| told.can_stop));
}

#[test]
fn a_command_that_the_list_no_longer_has_is_over_completed_by_itself_and_stopped_where_the_person_stopped_it() {
    let mut talk = with_two();
    talk.says(chat::Input::StopTask { id: B.into() });
    talk.heard();
    talk.update(listing(&[], true));
    let told = talk.heard();
    assert_eq!(row(&told, A).expect("told").status, AgentStatus::Completed);
    assert_eq!(row(&told, B).expect("told").status, AgentStatus::Aborted);
    // A late list that still has one of them does not bring it back.
    talk.update(listing(&[("bash_1", "sleep 100")], true));
    assert!(row(&talk.heard(), A).is_none_or(|told| told.status == AgentStatus::Completed));
}

#[test]
fn a_word_with_no_list_changes_no_row_and_an_id_that_is_not_an_ids_is_no_row() {
    let mut talk = with_two();
    talk.update(json!({"sessionUpdate": "omp_jobs", "canKill": true}));
    assert_eq!(rosters(&talk.heard()), 0, "no list says nothing of what runs");
    talk.update(listing(&[("a b", "x"), ("all", "y"), ("", "z"), ("bash_1", "sleep 100")], true));
    let told = talk.heard();
    assert_eq!(rosters(&told), 1, "the rows that do not name a command that runs ended, and nothing else began: {told:?}");
    assert_eq!(row(&told, A).expect("told").status, AgentStatus::Running);
    assert_eq!(row(&told, B).expect("told").status, AgentStatus::Completed);
    assert!(row(&told, "omp-job:a b").is_none() && row(&told, "omp-job:all").is_none() && row(&told, "omp-job:").is_none());
}

#[test]
fn the_stop_of_a_row_is_the_bridges_notice_once_and_never_the_request_that_other_agents_take() {
    let mut talk = with_two();
    talk.says(chat::Input::StopTask { id: A.into() });
    assert_eq!(stops(&talk).len(), 1, "{:?}", talk.sent);
    assert_eq!(stops(&talk)[0]["params"], json!({"jobId": "bash_1"}));
    assert_eq!(other_stops(&talk), 0, "{:?}", talk.sent);
    let told = talk.heard();
    assert!(row(&told, A).expect("told").stopping, "the row says that omp was asked");
    assert!(!row(&told, B).is_some_and(|other| other.stopping), "and no other row does");
    // A second press while the first waits sends nothing; a press for a row that is not there, or has no name, sends nothing either.
    talk.says(chat::Input::StopTask { id: A.into() });
    talk.says(chat::Input::StopTask { id: "omp-job:nobody".into() });
    talk.says(chat::Input::StopTask { id: "omp-job:".into() });
    assert_eq!(stops(&talk).len(), 1);
    assert_eq!(other_stops(&talk), 0, "{:?}", talk.sent);
}

#[test]
fn a_stop_that_omp_refused_or_that_the_next_list_shows_did_not_take_gives_the_stop_back_with_one_line() {
    let mut talk = with_two();
    // Refused, in omp's own words.
    talk.says(chat::Input::StopTask { id: A.into() });
    talk.heard();
    talk.update(json!({"sessionUpdate": "omp_jobs", "canKill": true, "failed": [{"id": "bash_1", "why": "No job bash_1"}]}));
    let told = talk.heard();
    let said = notes(&told);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].1 && said[0].0.contains("did not stop sleep 100: No job bash_1"), "{said:?}");
    assert!(!row(&told, A).expect("told").stopping, "the Stop can be pressed again");
    // Pressed again, and the list read after it still has the command.
    talk.says(chat::Input::StopTask { id: A.into() });
    assert_eq!(stops(&talk).len(), 2);
    talk.heard();
    let mut still = listing(&[("bash_1", "sleep 100"), ("bash_2", "npm run dev")], true);
    still["killed"] = json!(["bash_1"]);
    talk.update(still);
    let told = talk.heard();
    let said = notes(&told);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].1 && said[0].0.contains("did not stop sleep 100") && !said[0].0.contains(':'), "{said:?}");
    assert!(!row(&told, A).expect("told").stopping);
    // And one that the next list no longer has is stopped, with no line.
    talk.says(chat::Input::StopTask { id: A.into() });
    talk.heard();
    let mut gone = listing(&[("bash_2", "npm run dev")], true);
    gone["killed"] = json!(["bash_1"]);
    talk.update(gone);
    let told = talk.heard();
    assert!(notes(&told).is_empty(), "{told:?}");
    assert_eq!(row(&told, A).expect("told").status, AgentStatus::Aborted);
}

#[test]
fn a_stop_that_omp_does_not_answer_has_its_line_when_the_time_is_out_and_a_stop_that_took_has_none() {
    let mut talk = with_two();
    talk.says(chat::Input::StopTask { id: A.into() });
    talk.says(chat::Input::StopTask { id: B.into() });
    talk.heard();
    pass(&mut talk, Duration::from_secs(4));
    assert!(notes(&talk.heard()).is_empty(), "omp has its few seconds");
    // The second was stopped by the list; the first was not answered.
    let mut one = listing(&[("bash_1", "sleep 100")], true);
    one["killed"] = json!(["bash_2"]);
    talk.update(one);
    talk.heard();
    pass(&mut talk, Duration::from_secs(10));
    let told = talk.heard();
    let said = notes(&told);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].1 && said[0].0.contains("did not stop sleep 100"), "{said:?}");
    assert!(!row(&told, A).expect("told").stopping && row(&told, A).unwrap().status == AgentStatus::Running);
    pass(&mut talk, Duration::from_secs(60));
    assert!(notes(&talk.heard()).is_empty(), "said once");
}
