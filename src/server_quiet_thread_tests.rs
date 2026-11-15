//! What a Thread Manager is told of a helper that has shown nothing and whose Thread has not come up (`server_quiet`): how far its start got, so that a
//! start that is slow can be told from one that never began. The panes are the server's test panes (no program, no terminal), the quarter of an hour is
//! passed by taking `printed` back in time, and the notes of the start are written into the folder of the process (`switch_timeline::notes`), so each test
//! has panes of its own.

use super::*;
use crate::switch_timeline::{self, Stage};

const AFTER: Duration = quiet::HELPER_QUIET_AFTER;

/// A Thread Manager (pane `first`, which a Thread's key makes one) and its helper (pane `first + 1`), a Thread or a Terminal, that works. What the
/// Manager is typed comes out of the receiver.
fn family(server: &Server, first: u32, helper_is_a_thread: bool) -> mpsc::Receiver<Vec<u8>> {
    let manager = server.add_test_pane(first, None, "cursio", Some("omp"));
    let _helper = server.add_test_pane(first + 1, Some(first), if helper_is_a_thread { "cursio" } else { "codex" }, helper_is_a_thread.then_some("omp"));
    server.say_test_pane(first + 1, AgentState::Working, Some("omp"), None);
    // What it was told while it came up is not what these tests are about.
    while manager.try_recv().is_ok() {}
    manager
}

fn quiet_for_a_quarter_of_an_hour(server: &Server, pane: u32) {
    let pane = server.pane(pane).expect("the pane");
    lock(&pane.inner).printed = Instant::now() - AFTER - Duration::from_secs(5);
    server.watch_quiet(&pane, AFTER);
}

fn typed_to(manager: &mpsc::Receiver<Vec<u8>>) -> String {
    manager.try_iter().map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).collect()
}

/// Notes of a start whose stages came `ago` ms before now.
fn start_that_got_to(pane: u32, stages: &[(Stage, u64)]) {
    let now = switch_timeline::unix_ms();
    let noted: Vec<(Stage, u64)> = stages.iter().map(|(stage, ago)| (*stage, now - ago)).collect();
    switch_timeline::notes(pane, &noted);
}

#[test]
fn the_words_say_how_far_the_start_got_and_when_and_a_stage_after_ready_is_up() {
    assert_eq!(
        quiet::not_up_note("omp", 15 * 60, Stage::AdapterSpawned, 14 * 60),
        "omp has shown nothing for 15 minutes; its Thread has not come up: it got as far as adapter spawned (14 minutes ago)"
    );
    assert_eq!(
        quiet::not_up_clause(2, "omp", 15 * 60, Stage::Hello, 60),
        "pane 2 (omp) has shown nothing for 15 minutes; its Thread has not come up: it got as far as Thread said hello (1 minute ago) (read it: cursio read 2)"
    );
    let early = [Stage::ShellSlow, Stage::ShellUp, Stage::LineTyped, Stage::AcpStarted, Stage::AdapterSpawned, Stage::Hello, Stage::Initialized, Stage::LoadSent, Stage::FirstUpdate, Stage::ReplayQuiet];
    assert!(early.iter().all(|stage| !quiet::came_up(*stage)), "stages before the agent said it is ready are not up");
    let up = [Stage::Ready, Stage::SwapDone, Stage::FirstRow, Stage::ComposerReady];
    assert!(up.iter().all(|stage| quiet::came_up(*stage)), "ready, and what follows it, is up");
}

#[test]
fn a_thread_manager_is_told_where_the_start_of_a_helper_that_never_came_up_stopped() {
    let (manager_pane, helper) = (48_391, 48_392);
    let server = Server::new_test_server();
    let manager = family(&server, manager_pane, true);
    start_that_got_to(helper, &[(Stage::AcpStarted, 890_000), (Stage::AdapterSpawned, 870_000)]);
    quiet_for_a_quarter_of_an_hour(&server, helper);
    let told = typed_to(&manager);
    assert!(
        told.contains("pane 48392 (pane-48392) has shown nothing for 15 minutes; its Thread has not come up: it got as far as adapter spawned (14 minutes ago)"),
        "the Manager's report does not say where the start stopped: {told:?}"
    );
    assert!(
        told.contains("\"message\":\"pane-48392 has shown nothing for 15 minutes; its Thread has not come up: it got as far as adapter spawned (14 minutes ago)\""),
        "the note the Manager's Thread keeps does not say it: {told:?}"
    );
    assert!(!told.contains("hung") && !told.contains("stuck"), "the words say what is known and no more: {told:?}");
    let _ = switch_timeline::take(helper);
}

#[test]
fn a_helper_whose_thread_came_up_or_whose_stage_is_not_known_is_not_said_to_have_failed_to() {
    // The agent said it is ready: the silence is the work's, as it always was said.
    let server = Server::new_test_server();
    let manager = family(&server, 48_393, true);
    start_that_got_to(48_394, &[(Stage::AdapterSpawned, 900_000), (Stage::Ready, 600_000)]);
    quiet_for_a_quarter_of_an_hour(&server, 48_394);
    let told = typed_to(&manager);
    assert!(told.contains("has shown nothing for 15 minutes"), "{told:?}");
    assert!(!told.contains("has not come up"), "a Thread that was ready is said to be one that never came up: {told:?}");
    let _ = switch_timeline::take(48_394);

    // Nothing is known of how its start went (a server that was restarted, notes that were taken away): no claim is made.
    let server = Server::new_test_server();
    let manager = family(&server, 48_395, true);
    quiet_for_a_quarter_of_an_hour(&server, 48_396);
    let told = typed_to(&manager);
    assert!(told.contains("has shown nothing for 15 minutes") && !told.contains("has not come up"), "{told:?}");

    // It said what it was doing: it came up, whatever the notes of its start say.
    let server = Server::new_test_server();
    let manager = family(&server, 48_397, true);
    lock(&server.pane(48_398).unwrap().inner).status.as_mut().unwrap().activity = Some("Ran cargo test".into());
    start_that_got_to(48_398, &[(Stage::AdapterSpawned, 900_000)]);
    quiet_for_a_quarter_of_an_hour(&server, 48_398);
    let told = typed_to(&manager);
    assert!(told.contains("it last said it was doing: Ran cargo test") && !told.contains("has not come up"), "{told:?}");
    let _ = switch_timeline::take(48_398);
}

#[test]
fn a_terminal_helper_has_no_start_to_tell_of() {
    let server = Server::new_test_server();
    let manager = family(&server, 48_399, false);
    start_that_got_to(48_400, &[(Stage::AdapterSpawned, 900_000)]);
    quiet_for_a_quarter_of_an_hour(&server, 48_400);
    let told = typed_to(&manager);
    assert!(told.contains("has shown nothing for 15 minutes") && !told.contains("has not come up"), "{told:?}");
    let _ = switch_timeline::take(48_400);
}
