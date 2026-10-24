//! What a hostile agent leaves behind in the rail and the Thread, bounded or said (build21, the pack `b149` to `b152`): the rail after
//! a late ask, a change of a setting that is never answered, a message of omp that is left out, a flood of notes and of asks. Each
//! test holds to what `hostile.rs` holds to: the turn that is at work can still be ended, and a prompt after it goes.

use super::hostile::{answers_to, at_work, dones, ends_turn, thread_of};
use super::*;

/// The state the rail was last told.
fn rail(talk: &Talk) -> Option<AgentState> {
    talk.told.last().and_then(|told| told.state)
}

fn elicits(id: u64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
        "mode": "form", "sessionId": "s1", "message": message,
        "requestedSchema": {"type": "object", "properties": {"value": {"type": "string", "enum": ["a", "b"]}}},
    }})
}

fn opens(id: u64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
        "mode": "url", "sessionId": "s1", "elicitationId": "e-1", "message": message, "url": "https://github.com/login/device?code=AB-12",
    }})
}

// ---- b150: the rail after a late ask

#[test]
fn an_ask_inside_a_turn_leaves_the_rail_working_until_the_turn_ends() {
    let mut talk = at_work();
    let mut log = chat::ChatLog::default();
    talk.hears(permission_request(81, "t1", &ALLOW_OR_NOT));
    let told = talk.heard();
    let (ask, ..) = ask_of(&told);
    for event in told {
        log.apply(event);
    }
    assert_eq!(rail(&talk), Some(AgentState::Waiting));
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    thread_of(&mut talk, &mut log);
    assert_eq!(answers_to(&talk, &json!(81)), 1);
    // The turn is open: what the rail says once the ask is answered is that it works, and only the end of the turn takes that away.
    assert!(log.working.is_some());
    assert_eq!(rail(&talk), Some(AgentState::Working));
    ends_turn(&mut talk, 3);
    thread_of(&mut talk, &mut log);
    assert!(log.working.is_none());
    assert_eq!(rail(&talk), Some(AgentState::Done));
}

#[test]
fn a_late_ask_while_omps_goal_goes_on_leaves_the_rail_working() {
    let mut talk = at_work();
    let mut log = chat::ChatLog::default();
    ends_turn(&mut talk, 3);
    // The goal is what omp goes on with when no turn is open: the agent is at work, and an ask in the middle of it is an ask inside work.
    talk.update(json!({"sessionUpdate": "goal_updated", "goal": {"id": "g1", "objective": "ship it", "status": "active"}}));
    thread_of(&mut talk, &mut log);
    assert_eq!(rail(&talk), Some(AgentState::Working));
    talk.hears(permission_request(81, "late", &ALLOW_OR_NOT));
    let (ask, ..) = ask_of(&talk.heard());
    assert_eq!(rail(&talk), Some(AgentState::Waiting));
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(answers_to(&talk, &json!(81)), 1);
    assert_eq!(rail(&talk), Some(AgentState::Working), "the goal goes on");
}

#[test]
fn a_late_ask_that_held_back_a_report_leaves_the_rail_working_when_the_report_begins_a_turn() {
    let mut talk = at_work();
    ends_turn(&mut talk, 3);
    talk.heard();
    talk.hears(permission_request(81, "late", &ALLOW_OR_NOT));
    let (ask, ..) = ask_of(&talk.heard());
    // A child pane finishes while the question is open: its report is held, for a turn that began under the question would be answered by it.
    let report = "[cursio] pane 2 (alpha) finished in 1s. Its last answer: \"done a\"";
    talk.says(chat::Input::SubagentWake(crate::wire::SubagentWake {
        parent_pane: 1,
        child_pane: 2,
        child_name: Some("alpha".into()),
        state: AgentState::Done,
        message: Some("done a".into()),
        ask: None,
        report: Some(report.into()),
        waited: false,
    }));
    assert_eq!(prompts_sent(&talk), ["go"], "held until the ask is answered");
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    // The answer lets the report go, it begins a turn, and a turn that is open is Working: the rail is not told Done under it.
    assert_eq!(prompts_sent(&talk), ["go", report]);
    assert_eq!(rail(&talk), Some(AgentState::Working));
    assert!(talk.told.iter().rev().take_while(|told| told.state != Some(AgentState::Waiting)).all(|told| told.state != Some(AgentState::Done)));
}

#[test]
fn a_late_ask_of_every_kind_that_is_answered_or_let_go_of_leaves_the_rail_done() {
    let kinds: [(&str, Value); 3] = [("a permission", permission_request(81, "late", &ALLOW_OR_NOT)), ("a form", elicits(82, "Pick one")), ("a link", opens(83, "Sign in"))];
    for (name, request) in kinds {
        for choice in [Some(0), None] {
            let mut talk = at_work();
            ends_turn(&mut talk, 3);
            talk.heard();
            talk.hears(request.clone());
            let (ask, ..) = ask_of(&talk.heard());
            assert_eq!(rail(&talk), Some(AgentState::Waiting), "{name}");
            talk.says(chat::Input::Answer { ask, choice });
            assert!(talk.asks_is_empty(), "{name}");
            assert_eq!(rail(&talk), Some(AgentState::Done), "{name} {choice:?}");
            // And a prompt after it goes, as any prompt does.
            talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
            assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt", "{name}");
            let id = last_id(&talk);
            ends_turn(&mut talk, id);
            assert_eq!(dones(&talk.heard()), 1, "{name}");
        }
    }
}
