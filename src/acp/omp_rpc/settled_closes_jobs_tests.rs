//! omp says that no background work remains, by `session_settled` and by `sessionSettled: true` in the result of a prompt. A helper that it ran apart from its turn and
//! whose end the bridge was never told of (omp's own roster is known to invert or drop a terminal frame, and nothing asks it again) is over at that word: the row is
//! closed and the engine is told, so that no card, tray row or count of a Done outlives its job. A helper of a turn that is at work stays at work, one that said its own
//! end is not said twice, and a word of a closed helper's own that comes late is still taken. No agent runs: the frames are the shapes of the wire's saved copy.

use super::*;
use crate::acp::plan::{AgentStatus, Roster};

const SETTLED: &str = r#"{"type":"session_settled","status":"idle"}"#;

/// A `subagent_lifecycle` frame of helper `id` that began, or ended, under the call `call`; `apart` is what omp's frame says of running as a job of its own.
fn lifecycle(id: &str, status: &str, call: &str, apart: bool) -> String {
    json!({"type": "subagent_lifecycle", "payload": {"index": 0, "id": id, "agent": "task", "status": status, "description": format!("work of {id}"), "parentToolCallId": call, "detached": apart}})
        .to_string()
}

fn bridge() -> OmpRpcBridge {
    let mut bridge = OmpRpcBridge::new();
    bridge.session_id = "omp-s1".into();
    bridge
}

/// The statuses that the roster of the bridge holds, by id of the row.
fn statuses(bridge: &OmpRpcBridge) -> Vec<(String, AgentStatus)> {
    bridge.roster.agents().iter().map(|row| (row.id.clone(), row.status)).collect()
}

/// The `subagent_progress` notices among what the bridge told the engine: the call each is for and the rows it carries, with their words of status.
fn roster_notices(told: &[Message]) -> Vec<(String, Vec<(String, String)>)> {
    told.iter()
        .filter_map(|message| match message {
            Message::Notice { params, .. } if params["update"]["sessionUpdate"] == "subagent_progress" => {
                let call = params["update"]["toolCallId"].as_str()?.to_string();
                let rows = params["update"]["progress"]
                    .as_array()?
                    .iter()
                    .map(|row| (row["id"].as_str().unwrap_or_default().to_string(), row["status"].as_str().unwrap_or_default().to_string()))
                    .collect();
                Some((call, rows))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_session_that_settles_closes_a_job_whose_end_was_never_told_and_says_so_to_the_engine() {
    let mut bridge = bridge();
    bridge.from_rpc(&lifecycle("job-1", "started", "call_1", true));
    bridge.from_rpc(&lifecycle("job-2", "started", "call_2", true));
    bridge.from_rpc(&lifecycle("job-3", "started", "call_1", true));
    let (_, told) = bridge.from_rpc(SETTLED);
    assert!(statuses(&bridge).iter().all(|(_, status)| *status == AgentStatus::Aborted), "{:?}", statuses(&bridge));
    // One notice for each call that began helpers, with only the rows that it closed: the engine puts each card where it stands.
    assert_eq!(
        roster_notices(&told),
        [
            ("call_1".to_string(), vec![("job-1".to_string(), "aborted".to_string()), ("job-3".to_string(), "aborted".to_string())]),
            ("call_2".to_string(), vec![("job-2".to_string(), "aborted".to_string())]),
        ]
    );
}

#[test]
fn a_helper_of_the_turn_stays_at_work_and_a_job_that_said_its_end_is_not_said_twice() {
    let mut bridge = bridge();
    bridge.from_rpc(&lifecycle("part", "started", "call_1", false));
    bridge.from_rpc(&lifecycle("done", "started", "call_2", true));
    bridge.from_rpc(&lifecycle("done", "completed", "call_2", true));
    let (_, told) = bridge.from_rpc(SETTLED);
    assert_eq!(statuses(&bridge), [("part".to_string(), AgentStatus::Running), ("done".to_string(), AgentStatus::Completed)]);
    assert!(roster_notices(&told).is_empty(), "nothing was at work apart from the turn: {told:?}");
}

#[test]
fn a_session_with_no_helper_says_nothing_of_the_roster_when_it_settles() {
    let mut bridge = bridge();
    let (_, told) = bridge.from_rpc(SETTLED);
    assert!(told.is_empty(), "{told:?}");
    // And a second word of settling over a roster that is closed already says nothing either.
    bridge.from_rpc(&lifecycle("job-1", "started", "call_1", true));
    assert_eq!(roster_notices(&bridge.from_rpc(SETTLED).1).len(), 1);
    assert!(roster_notices(&bridge.from_rpc(SETTLED).1).is_empty());
}

#[test]
fn a_word_of_a_closed_helper_that_comes_late_is_still_taken() {
    let mut bridge = bridge();
    bridge.from_rpc(&lifecycle("job-1", "started", "call_1", true));
    bridge.from_rpc(SETTLED);
    assert_eq!(statuses(&bridge), [("job-1".to_string(), AgentStatus::Aborted)]);
    bridge.from_rpc(&lifecycle("job-1", "completed", "call_1", true));
    assert_eq!(statuses(&bridge), [("job-1".to_string(), AgentStatus::Completed)], "what the helper itself says is what it is");
}

#[test]
fn the_settling_still_ends_the_prompt_that_waits_and_closes_the_job_in_the_same_breath() {
    let mut bridge = bridge();
    let _ = bridge.from_engine(&request(5, "session/prompt", json!({"sessionId": "omp-s1", "prompt": [{"type": "text", "text": "start it"}]})));
    bridge.from_rpc(&lifecycle("job-1", "started", "call_1", true));
    let (_, told) = bridge.from_rpc(r#"{"type":"session_settled","status":"aborted"}"#);
    assert_eq!(roster_notices(&told).len(), 1, "{told:?}");
    assert!(
        told.iter().any(|message| matches!(message, Message::Response { result: Ok(done), .. } if done["stopReason"] == "cancelled")),
        "the prompt that waited ends as it did before: {told:?}"
    );
}

#[test]
fn a_result_that_says_the_session_is_settled_closes_the_job_before_the_turn_ends_and_one_that_says_it_is_not_leaves_it() {
    let prompt = |bridge: &mut OmpRpcBridge, call: u64| {
        let _ = bridge.from_engine(&request(call, "session/prompt", json!({"sessionId": "omp-s1", "prompt": [{"type": "text", "text": "go on"}]})));
    };
    let mut bridge = bridge();
    prompt(&mut bridge, 5);
    bridge.from_rpc(&lifecycle("job-1", "started", "call_1", true));
    // Work remains: the turn ends and the job goes on, which is what a job that runs apart is for.
    let (_, told) = bridge.from_rpc(r#"{"type":"prompt_result","id":"rpc_1","status":"completed","sessionSettled":false}"#);
    assert!(roster_notices(&told).is_empty(), "{told:?}");
    assert_eq!(statuses(&bridge), [("job-1".to_string(), AgentStatus::Running)]);
    // Nothing remains: the row is closed in what the engine is told BEFORE the end of the turn, so that the Done the engine makes of it does not wait for a job that is not there.
    prompt(&mut bridge, 6);
    let (_, told) = bridge.from_rpc(r#"{"type":"prompt_result","id":"rpc_2","status":"completed","sessionSettled":true}"#);
    let closing = told.iter().position(|message| matches!(message, Message::Notice { params, .. } if params["update"]["sessionUpdate"] == "subagent_progress"));
    let ending = told.iter().position(|message| matches!(message, Message::Response { .. }));
    assert!(closing.is_some() && ending.is_some() && closing < ending, "{told:?}");
    assert_eq!(statuses(&bridge), [("job-1".to_string(), AgentStatus::Aborted)]);
    // The frame that follows has nothing left to close.
    assert!(roster_notices(&bridge.from_rpc(SETTLED).1).is_empty());
}

#[test]
fn what_the_engine_reads_of_the_notice_closes_its_own_row_and_leaves_the_count_of_the_done_at_nothing() {
    // The engine keeps its own roster and learns it from these notices (`learn_plan_of`): a row that it holds as at work is closed by the very notice.
    let mut bridge = bridge();
    let (_, told) = bridge.from_rpc(&lifecycle("job-1", "started", "call_1", true));
    let mut engines = Roster::default();
    for update in told.iter().filter_map(|message| match message {
        Message::Notice { params, .. } => Some(params["update"].clone()),
        _ => None,
    }) {
        let (call, rows) = dialect::task_agents_of(&update, None).expect("the first notice carries the row");
        engines.told_by_task(&call, rows);
    }
    assert_eq!(engines.agents().iter().map(|row| (row.status, row.detached)).collect::<Vec<_>>(), [(AgentStatus::Running, true)], "omp's word that it runs apart reaches the engine");
    let (_, told) = bridge.from_rpc(SETTLED);
    for message in &told {
        let Message::Notice { params, .. } = message else { continue };
        let (call, rows) = dialect::task_agents_of(&params["update"], None).expect("the closing notice carries the row");
        assert!(engines.told_by_task(&call, rows), "the roster of the engine changed");
    }
    assert_eq!(engines.agents().iter().map(|row| row.status).collect::<Vec<_>>(), [AgentStatus::Aborted]);
    assert!(engines.agents()[0].detached, "the row is still the helper that ran apart: the closing does not lose that");
}
