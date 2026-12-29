//! The workflow runs (`Request::Workflow`, `Reply::Workflow`; b2778): each verb of the request is written and read back as it was said, it waits at the word `workflow` of the welcome and at
//! no flag, the runs that the server tells are read back as they were, and a peer that leaves out what has a default is still read. The gate is pinned with the others in `gate_tests.rs`.

use super::*;
use crate::workflow_run::{State, Step};

fn verbs() -> Vec<WorkflowVerb> {
    vec![
        WorkflowVerb::Start { title: "Release".into(), phases: vec!["Plan".into(), "Build".into()] },
        WorkflowVerb::Start { title: "Alone".into(), phases: Vec::new() },
        WorkflowVerb::Phase { id: Some(2), to: Some("Ship".into()) },
        WorkflowVerb::Phase { id: None, to: None },
        WorkflowVerb::Done { id: None, said: Some("shipped".into()) },
        WorkflowVerb::Fail { id: Some(2), said: None },
        WorkflowVerb::Stop { id: Some(2) },
        WorkflowVerb::Resume { id: None },
        WorkflowVerb::Status { id: Some(1) },
        WorkflowVerb::List,
        WorkflowVerb::Watch,
    ]
}

fn told_run() -> WorkflowRun {
    WorkflowRun {
        id: 2,
        title: "Release".into(),
        state: State::Interrupted,
        pane: Some(3),
        phases: vec![WorkflowPhase { title: "Plan".into(), step: Step::Done }],
        calls: vec![WorkflowCall { pane: None, name: "builder".into(), agent: Some("Claude Code".into()), phase: Some(0), how: Some(crate::lineage::End::Lost), said: None }],
        began: 10,
        ended: None,
        said: None,
    }
}

#[test]
fn every_verb_of_a_workflow_request_is_read_back_as_it_was_said_and_waits_at_the_word_of_its_own() {
    for verb in verbs() {
        for pane in [None, Some(3)] {
            let request = Request::Workflow { verb: verb.clone(), pane };
            let bytes = control(&request);
            let Incoming::Request(read) = read_raw(&mut &bytes[..]).unwrap().into_incoming().unwrap() else { panic!("not a request") };
            assert_eq!(read, request);
            assert_eq!(request.needs_read(), Some(READS_WORKFLOW), "{request:?}");
            assert!(!request.is_plugin() && !request.needs_manager() && !request.needs_park(), "{request:?}: a word of the welcome and no flag");
        }
    }
    // A server that is out says the word as it is spelled here, so it is not taken from the constant.
    assert_eq!(READS_WORKFLOW, "workflow");
    assert!(reads().iter().any(|word| word == "workflow"));
}

#[test]
fn the_runs_that_the_server_tells_are_read_back_as_they_were_told() {
    for reply in [
        Reply::Workflow { runs: vec![told_run()], id: Some(2), now: 99 },
        Reply::Workflow { runs: vec![told_run(), WorkflowRun { id: 3, ..WorkflowRun::default() }], id: None, now: 100 },
        Reply::Workflow { runs: Vec::new(), id: None, now: 0 },
    ] {
        let bytes = control(&reply);
        let Outgoing::Reply(read) = read_raw(&mut &bytes[..]).unwrap().into_outgoing().unwrap() else { panic!("not a reply") };
        assert_eq!(read, reply);
    }
}

#[test]
fn a_peer_that_leaves_out_what_has_a_default_is_read_with_the_default() {
    let older: Reply = serde_json::from_str(r#"{"Workflow":{"runs":[{"id":4}]}}"#).unwrap();
    let Reply::Workflow { runs, id, now } = older else { panic!("not the runs") };
    assert_eq!((runs.len(), runs[0].id, runs[0].state, id, now), (1, 4, State::Running, None, 0));
    assert!(runs[0].phases.is_empty() && runs[0].calls.is_empty() && runs[0].pane.is_none());

    let bare: Request = serde_json::from_str(r#"{"Workflow":{"verb":{"Phase":{}},"pane":null}}"#).unwrap();
    assert_eq!(bare, Request::Workflow { verb: WorkflowVerb::Phase { id: None, to: None }, pane: None });
    let start: Request = serde_json::from_str(r#"{"Workflow":{"verb":{"Start":{"title":"Release"}},"pane":2}}"#).unwrap();
    assert_eq!(start, Request::Workflow { verb: WorkflowVerb::Start { title: "Release".into(), phases: Vec::new() }, pane: Some(2) });
}
