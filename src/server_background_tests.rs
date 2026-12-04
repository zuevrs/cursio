//! A worker that is done for now (b4277): its Thread's engine ended the turn while background tasks of the helper still run, and said how many with the Done
//! (`Request::Status::background`). The server puts the count in the report that its Manager is given, a wake for a Thread and a typed `[cursio]` line for a terminal,
//! and says it in words (`done for now, 2 background tasks still run and will wake it`). A Done with none is the Done it always was, word for word, and a count that
//! comes with any other state is not kept. The panes are the server's test panes: no program, no terminal, no agent.

use super::*;
use crate::hooks::Told;

/// A Manager whose Thread is the pane 1, and its helper, the pane 2, at work. What the Manager's Thread is typed from now on is its keyboard.
fn family(server: &Server) -> mpsc::Receiver<Vec<u8>> {
    let manager = server.add_test_pane(1, None, "cursio", Some("claude"));
    let _helper = server.add_test_pane(2, Some(1), "codex", None);
    server.say_test_pane(2, AgentState::Working, Some("codex"), None);
    while manager.try_recv().is_ok() {}
    manager
}

/// A Manager that is an agent in a terminal, at work, so that what its helper says waits in its inbox and is not typed at once; and the helper at work.
fn terminal_family(server: &Server) -> (mpsc::Receiver<Vec<u8>>, mpsc::Receiver<Vec<u8>>) {
    let manager = server.add_test_pane(1, None, "claude", None);
    server.say_test_pane(1, AgentState::Working, Some("claude"), None);
    let helper = server.add_test_pane(2, Some(1), "codex", None);
    server.say_test_pane(2, AgentState::Working, Some("codex"), None);
    (manager, helper)
}

/// The wakes that the Manager's Thread was typed since the last look, in the order they came, as its engine would read them.
fn wakes(manager: &mpsc::Receiver<Vec<u8>>) -> Vec<wire::SubagentWake> {
    let mut decoder = crate::ttyio::Decoder::default();
    let mut wakes = Vec::new();
    while let Ok(chunk) = manager.try_recv() {
        for key in decoder.feed(&chunk) {
            if let crate::ttyio::Key::Chat(json) = key
                && let Ok(crate::chat::Input::SubagentWake(wake)) = serde_json::from_str(&json)
            {
                wakes.push(wake);
            }
        }
    }
    wakes
}

/// The helper ends its turn in `state` with `said`, and its engine says that `tasks` background tasks still run.
fn ends(server: &Server, state: AgentState, said: &str, tasks: Option<u32>) {
    let helper = server.pane(2).expect("the helper");
    let heard = Said { agent: Some("codex".to_string()), background: tasks, ..Said::of(state, Some(said)) };
    server.apply_said(&helper, &mut lock(&helper.inner), heard);
}

/// What the helper's Done said to the Thread of its Manager.
fn the_wake(tasks: Option<u32>) -> wire::SubagentWake {
    let server = Server::new_test_server();
    let manager = family(&server);
    ends(&server, AgentState::Done, "Built the server", tasks);
    let mut told = wakes(&manager);
    told.retain(|wake| wake.state == AgentState::Done);
    assert_eq!(told.len(), 1, "{told:?}");
    told.remove(0)
}

fn report(background: u32, state: AgentState) -> ChildReport {
    ChildReport {
        child_pane: 2,
        child_name: "builder".to_string(),
        state,
        duration: Duration::from_secs(95),
        detail: "all green".to_string(),
        at: Instant::now(),
        folder: None,
        said: None,
        wait: None,
        background,
    }
}

#[test]
fn a_helper_that_is_done_for_now_wakes_the_thread_of_its_manager_with_how_many_tasks_run() {
    for tasks in [1_u32, 2, 7] {
        let wake = the_wake(Some(tasks));
        assert_eq!((wake.child_pane, wake.state, wake.background), (2, AgentState::Done, tasks), "{wake:?}");
    }
}

#[test]
fn a_done_with_no_count_or_a_count_of_none_is_the_plain_done() {
    for tasks in [None, Some(0)] {
        let wake = the_wake(tasks);
        assert_eq!((wake.state, wake.background), (AgentState::Done, 0), "{tasks:?}: {wake:?}");
        assert_eq!(wake.message.as_deref(), Some("Built the server"), "the answer is told as it was");
    }
}

#[test]
fn a_count_that_comes_with_any_other_state_is_not_kept() {
    for state in [AgentState::Waiting, AgentState::Error] {
        let server = Server::new_test_server();
        let manager = family(&server);
        ends(&server, state, "it needs a word", Some(3));
        let told = wakes(&manager);
        assert!(!told.is_empty(), "{state:?}: the Manager is told");
        assert!(told.iter().all(|wake| wake.background == 0), "{state:?}: only a Done is done for now: {told:?}");
    }
}

#[test]
fn the_done_after_a_wake_with_nothing_left_is_plain_for_the_manager_too() {
    let server = Server::new_test_server();
    let manager = family(&server);
    ends(&server, AgentState::Done, "Started the server", Some(1));
    // The task ended and woke the helper: it works, and ends again with none left.
    server.say_test_pane(2, AgentState::Working, Some("codex"), None);
    ends(&server, AgentState::Done, "The server stopped, 12 passed", None);
    let told = wakes(&manager);
    let dones: Vec<(u32, Option<&str>)> = told.iter().filter(|wake| wake.state == AgentState::Done).map(|wake| (wake.background, wake.message.as_deref())).collect();
    assert_eq!(dones, [(1, Some("Started the server")), (0, Some("The server stopped, 12 passed"))], "{told:?}");
}

#[test]
fn a_terminal_manager_is_told_in_words_that_the_helper_is_done_for_now_and_how_many_tasks_run() {
    for (tasks, words) in [
        (2, "is done for now, 2 background tasks still run and will wake it"),
        (1, "is done for now, 1 background task still runs and will wake it"),
        (3, "is done for now, 3 background tasks still run and will wake it"),
    ] {
        let server = Server::new_test_server();
        let _panes = terminal_family(&server);
        ends(&server, AgentState::Done, "Built the server", Some(tasks));
        let inbox = lock(&server.parent_reports);
        let pending = &inbox.get(&1).expect("the Manager has an inbox").pending;
        assert_eq!(pending.len(), 1, "{pending:?}");
        assert_eq!(pending[0].background, tasks);
        let text = format_single_child_report(&pending[0], 0);
        assert!(text.starts_with("[cursio] pane 2 (pane-2) "), "{text}");
        assert!(text.contains(words), "{text}");
        assert!(text.contains("Its last answer so far: \"Built the server\""), "the answer of the turn that ended is still there: {text}");
        assert!(!text.contains("finished"), "it has not finished: {text}");
    }
}

#[test]
fn a_terminal_manager_is_told_a_plain_done_as_it_always_was_when_no_task_runs() {
    let server = Server::new_test_server();
    let _panes = terminal_family(&server);
    ends(&server, AgentState::Done, "Built the server", None);
    let inbox = lock(&server.parent_reports);
    let pending = &inbox.get(&1).expect("the Manager has an inbox").pending;
    assert_eq!(pending.len(), 1, "{pending:?}");
    assert_eq!(pending[0].background, 0);
    let text = format_single_child_report(&pending[0], 0);
    let took = format_report_duration(pending[0].duration);
    assert_eq!(text, format!("[cursio] pane 2 (pane-2) finished in {took}. Its last answer: \"Built the server\" (read all of it: cursio read 2)"));
}

#[test]
fn the_second_done_after_a_wake_with_nothing_left_is_plain_in_the_inbox() {
    let server = Server::new_test_server();
    let _panes = terminal_family(&server);
    ends(&server, AgentState::Done, "Started the server", Some(2));
    server.say_test_pane(2, AgentState::Working, Some("codex"), None);
    ends(&server, AgentState::Done, "The server stopped, 12 passed", None);
    let inbox = lock(&server.parent_reports);
    let pending = &inbox.get(&1).expect("the Manager has an inbox").pending;
    let counts: Vec<u32> = pending.iter().filter(|report| report.state == AgentState::Done).map(|report| report.background).collect();
    assert_eq!(counts, [2, 0], "{pending:?}");
}

#[test]
fn reports_merged_with_a_helper_that_is_done_for_now_do_not_say_that_all_finished() {
    let some = report(2, AgentState::Done);
    let other = ChildReport { child_pane: 3, child_name: "fixer".to_string(), ..report(0, AgentState::Done) };
    let merged = format_merged_child_reports(&[some.clone(), other.clone()], 0);
    assert!(merged.starts_with("[cursio] 2 agents reported: "), "{merged}");
    assert!(merged.contains(&background_clause(2)) && merged.contains("pane 3 (fixer) finished"), "{merged}");
    let plain = format_merged_child_reports(&[ChildReport { background: 0, ..some }, other], 0);
    assert!(plain.starts_with("[cursio] 2 agents finished: "), "two plain Dones are told as they were: {plain}");
}

#[test]
fn a_second_reporter_of_the_same_end_brings_the_longer_answer_and_keeps_the_count_that_was_told() {
    let mut inbox = ParentReportBox::default();
    inbox.enqueue(ChildReport { detail: "Done".to_string(), ..report(2, AgentState::Done) });
    // A hook says the same end with the whole answer, and knows nothing of tasks.
    inbox.upgrade_pending(ChildReport { detail: "Built the server and started it".to_string(), ..report(0, AgentState::Done) });
    let kept = &inbox.pending[0];
    assert_eq!((kept.detail.as_str(), kept.background), ("Built the server and started it", 2));
}

#[test]
fn the_words_of_the_wake_say_the_number_in_the_singular_and_the_plural_and_a_plain_done_is_as_it_was() {
    let wake = |tasks: u32| wire::SubagentWake {
        background: tasks,
        parent_pane: 1,
        child_pane: 2,
        child_name: Some("reviewer".to_string()),
        state: AgentState::Done,
        message: Some("Wrote the schema".to_string()),
        ask: None,
        report: None,
        waited: false,
    };
    assert_eq!(crate::manager::wake_text(&wake(2)), "reviewer is done for now, 2 background tasks still run and will wake it");
    assert_eq!(crate::manager::wake_text(&wake(1)), "reviewer is done for now, 1 background task still runs and will wake it");
    assert_eq!(crate::manager::wake_text(&wake(0)), "reviewer is done: \u{201c}Wrote the schema\u{201d}", "the notification of a plain Done");
    // The count is said for a Done only: the note of a failure is the note it was.
    let failed = wire::SubagentWake { state: AgentState::Error, message: Some("exit 1".to_string()), ..wake(2) };
    assert_eq!(crate::manager::wake_text(&failed), "reviewer failed: exit 1");
    // A long name is cut as the other notes cut it, and a Manager's agent is told the same count in English.
    assert!(crate::manager::background_note(&"x".repeat(200), 2).chars().count() < 200);
    assert_eq!(background_clause(1), "done for now, 1 background task still runs and will wake it");
    assert_eq!(background_clause(4), "done for now, 4 background tasks still run and will wake it");
}

#[test]
fn the_count_is_on_the_wire_only_when_there_is_one_and_a_word_from_before_reads_as_none() {
    let said = |background: Option<u32>| crate::hooks::status_request(5, Told { state: Some(AgentState::Done), background, ..Told::default() });
    let with = serde_json::to_string(&said(Some(2))).expect("a request is JSON");
    assert!(with.contains("\"background\":2"), "{with}");
    let without = serde_json::to_string(&said(None)).expect("a request is JSON");
    assert!(!without.contains("background"), "an older server never sees a word it does not know: {without}");
    let back: wire::Request = serde_json::from_str(&with).expect("read back");
    assert!(matches!(back, wire::Request::Status { background: Some(2), .. }), "{back:?}");
    let old: wire::Request = serde_json::from_str(&without).expect("a word with no count is read");
    assert!(matches!(old, wire::Request::Status { background: None, .. }), "{old:?}");

    let wake = |background: u32| wire::SubagentWake {
        background,
        parent_pane: 1,
        child_pane: 2,
        child_name: None,
        state: AgentState::Done,
        message: None,
        ask: None,
        report: None,
        waited: false,
    };
    let with = serde_json::to_string(&wake(3)).expect("a wake is JSON");
    assert!(with.contains("\"background\":3"), "{with}");
    let without = serde_json::to_string(&wake(0)).expect("a wake is JSON");
    assert!(!without.contains("background"), "{without}");
    let old: wire::SubagentWake = serde_json::from_str(&without).expect("a wake from before is read");
    assert_eq!(old.background, 0);
}
