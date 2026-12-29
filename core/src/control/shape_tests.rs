//! The JSON that the commands of the control family build, held to their shape files whatever the data (check 3 of the audit): a pane list with
//! no pane, a plain pane and a pane that has everything it can have all say the same keys, `null` for nothing to say. The files are
//! `src/cli_contract_tests/shapes/*.json` (their grammar is in `cli_contract_tests/shapes_tests.rs`). A key that a builder gains or loses on purpose
//! changes its file in the same commit; a key that appears only for some data fails here.

use super::*;
use crate::testkit::shapes::conforms;
use crate::wire::{PaneStatus, Subagent, pane_info_for_test};

macro_rules! shape {
    ($name:literal) => {
        serde_json::from_str::<Value>(include_str!(concat!("../../../src/cli_contract_tests/shapes/", $name, ".json"))).expect($name)
    };
}

fn holds(name: &str, shape: &Value, documents: &[Value]) {
    for document in documents {
        let faults = conforms(shape, document);
        assert!(faults.is_empty(), "cursio {name} --json against shapes/{name}.json: {faults:#?}\nthe document: {document:#}");
    }
}

fn working() -> PaneStatus {
    PaneStatus {
        state: AgentState::Working,
        message: Some("a message".into()),
        serial: 3,
        task: Some("the task".into()),
        activity: Some("what it did".into()),
        agent: Some("claude".into()),
        subagents: vec![
            Subagent { id: "s1".into(), name: "Explore".into(), task: Some("look".into()), activity: Some("looked".into()), done: true },
            Subagent { id: "s2".into(), name: "general".into(), task: None, activity: None, done: false },
        ],
        session: Some("abc".into()),
        doing: None,
    }
}

/// A pane with everything that a pane can have.
fn full_pane() -> PaneInfo {
    PaneInfo {
        cwd: Some("/work".into()),
        title: Some("a title".into()),
        exited: Some(3),
        status: Some(working()),
        name: Some("builder".into()),
        ports: vec![3000],
        parent: Some(1),
        children: vec![8, 9],
        manager: true,
        tab: Some(4),
        parked: true,
        mode: Some("plan".into()),
        floating: true,
        restarted_from: Some(2),
        ..pane_info_for_test(7)
    }
}

fn full_explain() -> PaneExplain {
    PaneExplain {
        pane: 7,
        name: Some("builder".into()),
        parent_pane: Some(1),
        child_panes: vec![8],
        process: "claude".into(),
        pid: 700,
        child_pids: vec![701],
        exited: Some(0),
        state: Some(AgentState::Waiting),
        message: Some("may I".into()),
        last_hook_event: Some("PreToolUse".into()),
        last_hook_age_secs: Some(1.5),
        screen_prompt_match: Some("Allow?".into()),
        active_turn: Some("fix it".into()),
        active_ask: Some("a question".into()),
        silence_secs: 4.0,
        thread_stage: Some("composer_ready".into()),
        thread_stage_secs: Some(2.5),
    }
}

#[test]
fn the_pane_list_says_the_same_keys_for_no_pane_a_plain_pane_and_a_pane_with_all_it_can_have() {
    let plain = pane_info_for_test(1);
    let exited = PaneInfo { exited: Some(0), ..pane_info_for_test(2) };
    // The CLI adds the server identity and retry capability after collecting the rows.
    for mut rows in [json(&[]), json(std::slice::from_ref(&plain)), json(&[full_pane()]), json(&[plain, exited, full_pane()])] {
        tell_server(&mut rows, 17);
        for once in [false, true] {
            tell_once(&mut rows, once);
            holds("ps", &shape!("ps"), std::slice::from_ref(&rows));
            for row in rows.as_array().unwrap() {
                assert_eq!(row["once"].as_bool(), Some(once));
            }
        }
    }
}

#[test]
fn whoami_says_the_same_keys_inside_a_pane_outside_one_and_for_a_pane_that_is_not_there() {
    let config = Config::default();
    let panes = [pane_info_for_test(1), full_pane()];
    holds(
        "whoami",
        &shape!("whoami"),
        &[
            whoami_value(&[], None, &config),
            whoami_value(&panes, None, &config),
            whoami_value(&panes, Some(1), &config),
            whoami_value(&panes, Some(7), &config),
            whoami_value(&panes, Some(999), &config),
        ],
    );
}

#[test]
fn explain_says_the_same_keys_for_a_pane_that_has_said_nothing_and_for_one_that_has_said_all() {
    holds("agent-explain", &shape!("agent-explain"), &[explain_json(&PaneExplain::default(), 30.0), explain_json(&full_explain(), 30.0)]);
}

#[test]
fn wait_says_the_same_keys_when_a_pane_matched_and_when_the_time_ran_out() {
    let explained = [full_explain()];
    holds(
        "wait",
        &shape!("wait"),
        &[
            wait_timeout_json(&[], &[], 30.0),
            wait_timeout_json(&[7], &[], 30.0),
            wait_timeout_json(&[7, 8], &explained, 30.0),
            wait_match_json(&[7], &explained, 30.0, (7, WaitState::Blocked), explained.first()),
            wait_match_json(&[7, 8], &[], 30.0, (8, WaitState::Exited), None),
        ],
    );
}

/// The fault that the audit found: the document of a wait that matched had seven keys and the one of a wait that ran out of time nine (`panes`
/// and `states` were only in the second), so a script that reads `states` found it only when the wait failed.
#[test]
fn the_document_of_a_wait_that_matched_has_every_key_of_the_one_that_ran_out_of_time() {
    let explained = [full_explain()];
    let matched = wait_match_json(&[7], &explained, 30.0, (7, WaitState::Idle), explained.first());
    let timed_out = wait_timeout_json(&[7], &explained, 30.0);
    let keys = |document: &Value| document.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    assert_eq!(keys(&matched), keys(&timed_out));
    assert_eq!((matched["pane"].clone(), matched["panes"].clone(), matched["timed_out"].clone()), (json!(7), json!([7]), json!(false)));
    assert_eq!(matched["exit_code"], json!(WaitState::Idle.exit_code()));
    assert_eq!(matched["states"][0]["pane"], json!(7));
    assert_eq!(timed_out["timed_out"], json!(true));
}

#[test]
fn the_small_documents_say_the_same_keys_whatever_they_are_about() {
    holds("restart", &shape!("restart"), &[restarted_json(1, 2)]);
    holds("tab-go", &shape!("tab-go"), &[front_json(3, Focus::Go), front_json(3, Focus::Ask)]);
    let bare = TabSummary { tab: 1, name: None, panes: vec![], folder: None };
    let full = TabSummary { tab: 2, name: Some("group".into()), panes: vec![7, 8], folder: Some("/work".into()) };
    holds("tab-ls", &shape!("tab-ls"), &[tab_ls_json(&[]), tab_ls_json(std::slice::from_ref(&bare)), tab_ls_json(&[bare, full])]);
    holds("agent-stop", &shape!("agent-stop"), &[stop_json(&pane_info_for_test(1)), stop_json(&full_pane())]);
    // `cursio notify --json` (build109, t5): a banner of a pane with a title that two windows were told, and one of no pane and no title that none was.
    holds("notify", &shape!("notify"), &[notified_json(Some(3), Some("Build done"), "tests passed", 2), notified_json(None, None, "tests passed", 0)]);
}

#[test]
fn the_agent_roster_says_the_same_keys_for_an_agent_that_is_there_and_one_that_is_not() {
    let entry = |installed: bool, version: Option<&str>, models: Option<Vec<String>>| crate::catalogue::RosterEntry {
        id: "claude".into(),
        name: "Claude Code".into(),
        command: "claude".into(),
        installed,
        version: version.map(str::to_string),
        opens: "thread",
        signed_in: "yes",
        models,
    };
    holds(
        "agent-list",
        &shape!("agent-list"),
        &[
            format_agent_roster_json(&[]),
            format_agent_roster_json(&[
                entry(true, Some("1.0"), Some(vec!["a".into()])),
                entry(false, None, None),
                entry(true, None, Some(vec![])),
            ]),
        ],
    );
}

/// `cursio agent dispatch list --json` prints the assignments of the ledger as a list, and `show ID --json` and `agent start --anywhere --json` print one of them alone: all three are made by
/// `dispatch::words::json_of`, so the file `agent-dispatch.json` is the list and its one element is the document of each of the others. The keys are the same in every state that an assignment can
/// be in, `null` where it has no Computer and no pane yet, and the list of reasons is empty once it is placed.
#[test]
fn an_assignment_says_the_same_keys_in_every_state_in_the_list_of_agent_dispatch_and_alone() {
    use crate::dispatch::drive::request;
    use crate::dispatch::judge::Why;
    use crate::dispatch::ledger::{Assignment, State as Assigned};
    use crate::dispatch::words;
    use crate::testkit::dispatch_sim::{Sim, ask, need, order, store};
    let devbox = || Some("devbox".to_string());
    let made = |id: &str, key: Option<&str>, state: Assigned, reasons: Vec<(Option<String>, Why)>| Assignment {
        id: id.to_string(),
        manager: 7,
        key: key.map(str::to_string),
        made: 1,
        updated: 2,
        need: need(),
        order: order("scout"),
        state,
        reasons,
        looked: 3,
        relay: None,
        manager_server: None,
        counted: None,
    };
    let mut items = vec![
        made("dsp-000000000001", Some("again"), Assigned::Waiting, vec![(None, Why::HostFull { working: 1, limit: 1 }), (devbox(), Why::Offline { said: "ssh: connect timed out".to_string() })]),
        made("dsp-000000000002", None, Assigned::Reserved { computer: devbox(), folder: Some("/work/app".to_string()), until: 9 }, vec![]),
        made("dsp-000000000003", None, Assigned::Sent { computer: None, folder: None, at: 9 }, vec![]),
        made("dsp-000000000004", Some("go"), Assigned::Started { computer: None, pane: 12, at: 9 }, vec![]),
        made("dsp-000000000005", None, Assigned::Started { computer: devbox(), pane: 3, at: 9 }, vec![]),
        made("dsp-000000000006", None, Assigned::Over { computer: devbox(), pane: 3, at: 9 }, vec![]),
        made("dsp-000000000007", None, Assigned::Refused { why: "refused: six workers are at work".to_string() }, vec![]),
        made("dsp-000000000008", None, Assigned::Cancelled { at: 9 }, vec![]),
        made("dsp-000000000009", None, Assigned::Unknown { computer: devbox(), why: "the connection broke".to_string(), at: 9 }, vec![]),
    ];
    // And two that the ledger made itself, through the stand-in Computers of the dispatch tests: one that began here and one that waits for the two Computers that cannot take it.
    let sim = Sim::new();
    sim.add("devbox", 1);
    items.push(request(&store(&sim, "shape-began"), &sim, ask("began")).unwrap().0);
    let full = Sim::new();
    full.add("devbox", 1);
    full.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    full.with(Some("devbox"), |host| {
        host.up = false;
        host.why_down = "ssh: connect timed out".to_string();
    });
    items.push(request(&store(&full, "shape-waits"), &full, ask("waits")).unwrap().0);
    let shape = shape!("agent-dispatch");
    let list: Vec<Value> = items.iter().map(words::json_of).collect();
    // `list --json`: every assignment of the ledger, in whatever state, and a ledger that holds none.
    holds("agent-dispatch", &shape, &[Value::Array(list.clone()), Value::Array(Vec::new())]);
    // `show ID --json` and `agent start --anywhere --json`: one assignment alone, as the element of the list; a start that was refused, taken back or cannot be told is an error and no document.
    for item in &items {
        let alone = words::report(item, true);
        let no_document = matches!(item.state, Assigned::Refused { .. } | Assigned::Cancelled { .. } | Assigned::Unknown { .. });
        assert_eq!(alone.is_err(), no_document, "{}: only a start that cannot go has no document: {alone:?}", item.id);
        if let Ok(text) = alone {
            let document: Value = serde_json::from_str(&text).expect("what is printed is one JSON document");
            let faults = conforms(&shape[0], &document);
            assert!(faults.is_empty(), "cursio agent dispatch show {} --json against the element of shapes/agent-dispatch.json: {faults:#?}\nthe document: {document:#}", item.id);
        }
    }
    // The kinds that the file names are the ones that the documents have: every state is there, a number where a pane began, a name where a Computer is named and one reason for each that did not fit.
    let states: std::collections::BTreeSet<&str> = list.iter().filter_map(|document| document["state"].as_str()).collect();
    assert_eq!(states.len(), 8, "one assignment of each state that a ledger holds: {states:?}");
    assert_eq!((list[0]["key"].as_str(), list[0]["manager"].as_u64(), list[1]["key"].is_null()), (Some("again"), Some(7), true));
    assert_eq!((list[3]["pane"].as_u64(), list[3]["computer"].is_null()), (Some(12), true));
    assert_eq!((list[4]["pane"].as_u64(), list[4]["computer"].as_str()), (Some(3), Some("devbox")));
    assert_eq!((list[0]["reasons"][0]["computer"].is_null(), list[0]["reasons"][1]["computer"].as_str()), (true, Some("devbox")));
    assert!(list[0]["reasons"][1]["why"].is_string() && list[3]["reasons"].as_array().is_some_and(Vec::is_empty), "{}", list[0]);
    assert_eq!(list[9]["state"].as_str(), Some("started"), "{}", list[9]);
    assert_eq!(list[10]["reasons"].as_array().map(Vec::len), Some(2), "one reason for each Computer that was looked at: {}", list[10]);
}

#[test]
fn the_document_of_a_machine_update_has_the_same_keys_whether_a_build_was_sent_was_there_already_or_the_computer_runs_its_own_program() {
    use crate::remote_update::{Outcome, Updated};
    let machine = MachineConfig { name: "mini".into(), host: "me@mini".into(), command: None, ssh_args: vec![], watch: false };
    let sent = Outcome { build: "abc123".into(), previous: Some("def456".into()), sent: true, nothing: false, rolled_back: false, pruned: 2 };
    let there = Outcome { build: "abc123".into(), previous: None, sent: false, nothing: true, rolled_back: false, pruned: 0 };
    // `message` is new in `fix129` (c3): `null` for a build that was put there or was there, the words for a Computer that runs its own program.
    let own = Updated::Own("mini runs /opt/cursio/bin/cursio: the update did not change it.".into());
    holds(
        "machine-update",
        &shape!("machine-update"),
        &[
            machine_update_json(&machine, &Updated::Put(sent)),
            machine_update_json(&machine, &Updated::Put(there)),
            machine_update_json(&machine, &own),
        ],
    );
}

