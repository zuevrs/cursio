//! The table of `--idem` keys holds the new pane after a REAL start (`fix94`, t4, backlog b284). The tests of `server_idem_pane_tests.rs` put the
//! entry into the table by hand, since a start that opens a pseudo-terminal is not run by the unit tests of every Mac, and so nothing looked at the
//! one place where `Server::launch` writes the key: after the start, with the pane that it made and the line that it typed. Here the stand-in is
//! `sh -c 'sleep 30'`, started under a Manager as `cursio agent start --idem` starts a helper, and the key is read back, used again, and used once
//! more after the pane was closed. These panes are real, so the test needs a real pseudo-terminal, which a Mac that cannot open one in a
//! test skips.

#[cfg(unix)]
use super::*;

/// A Manager that no pane stands for (the start is judged by the family that the server holds, and a parent that is not there only has children),
/// with an unusual number, since a pane's number is the key of stores that every test of the binary shares.
#[cfg(unix)]
const MANAGER: u32 = 4700;

#[cfg(unix)]
const KEY: &str = "review";

/// The stand-in helper: a program that stays for a while and says nothing, typed into the pane's shell as an agent's start line is.
#[cfg(unix)]
const COMMAND: &str = "sh -c 'sleep 30'\r";

#[cfg(unix)]
fn start(command: &str) -> Launch {
    Launch { cwd: None, name: None, input: Some(command.into()), parent_pane: Some(MANAGER), idem: Some(KEY.into()), tab: false }
}

/// What the table remembers for the key of the Manager.
#[cfg(unix)]
fn remembered(server: &Server) -> Option<IdemEntry> {
    lock(&server.idem).get(&(Some(MANAGER), KEY.to_string())).cloned()
}

/// How many panes the server holds.
#[cfg(unix)]
fn panes(server: &Server) -> usize {
    lock(&server.panes).len()
}

#[cfg(unix)]
#[test]
fn a_real_start_with_a_key_puts_its_pane_in_the_table_and_the_key_hands_it_back_until_it_is_closed() {
    // A start is judged by the caps of this computer first; that they are the usual ones is what this test counts on.
    if config::Config::load().0.orchestration != config::OrchestrationConfig::default() {
        println!("SKIPPED: the caps of this computer are not the usual ones, which this test counts on");
        return;
    }
    let server = Server::new_test_server();
    assert_eq!(remembered(&server), None, "nothing is remembered before a start");

    let first = server.launch(start(COMMAND)).expect("the helper is started");
    let entry = remembered(&server).expect("the key is in the table after a real start");
    assert_eq!((entry.pane, entry.input.as_deref()), (first, Some(COMMAND)), "with the pane that the start made and the line it was given");
    assert!(server.is_running(first), "and that pane runs");
    let held = panes(&server);

    // The same key with the same line is the same pane, and nothing is started.
    assert_eq!(server.launch(start(COMMAND)), Ok(first), "the key hands back the pane that it names");
    assert_eq!(panes(&server), held, "and starts no other");
    assert_eq!(remembered(&server).map(|entry| entry.pane), Some(first), "the table still names it");

    // Another line under the key of a helper that is still at work is refused, as it always was.
    let said = server.launch(start("sh -c 'sleep 31'\r")).expect_err("a key is not used for another command");
    assert!(said.contains("idempotence key") && said.contains(&format!("pane {first}")), "{said}");
    assert_eq!(panes(&server), held, "and nothing is started for it either");

    // A pane that was closed is gone, though the table names it still: the key starts a NEW pane and now names that one.
    server.close_subtree(first);
    assert!(server.pane(first).is_none(), "the pane is closed");
    let second = server.launch(start(COMMAND)).expect("the helper is started again");
    assert_ne!(second, first, "a pane that is gone is not what the start is answered with");
    assert_eq!(remembered(&server).map(|entry| entry.pane), Some(second), "the table names the new pane now");
    assert!(server.is_running(second));
    assert_eq!(server.launch(start(COMMAND)), Ok(second), "and hands that one back");

    server.close_subtree(second);
}
