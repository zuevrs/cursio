//! `wire::WakeMode` on the server: when a helper wakes the pane that started it (`cursio agent start --notify`, `Request::WakeMode`). A worker that is told to
//! wake only when it is stuck, or never, still makes its report (the Thread's row, the roster and the Board are the person's), and the report is marked as one the
//! Manager's agent is not given. The panes are the server's test panes: no program, no terminal.

use super::*;
use crate::testkit::{past, scratch};
use crate::wire::WakeMode;

/// A Manager whose Thread is the pane 1, and its helper, the pane 2, at work. What the Manager's Thread is typed from now on is its keyboard.
fn family(server: &Server) -> mpsc::Receiver<Vec<u8>> {
    let manager = server.add_test_pane(1, None, "cursio", Some("claude"));
    let _helper = server.add_test_pane(2, Some(1), "codex", None);
    server.say_test_pane(2, AgentState::Working, Some("codex"), None);
    while manager.try_recv().is_ok() {}
    manager
}

/// The wakes that the Manager's Thread was typed since the last look, in the order they came, as its engine would read them; a helper at work that has
/// no report to give is no news and is left out.
fn wakes(manager: &mpsc::Receiver<Vec<u8>>) -> Vec<wire::SubagentWake> {
    let mut decoder = crate::ttyio::Decoder::default();
    let mut wakes = Vec::new();
    while let Ok(chunk) = manager.try_recv() {
        for key in decoder.feed(&chunk) {
            if let crate::ttyio::Key::Chat(json) = key
                && let Ok(crate::chat::Input::SubagentWake(wake)) = serde_json::from_str(&json)
                && (wake.state != AgentState::Working || wake.report.is_some())
            {
                wakes.push(wake);
            }
        }
    }
    wakes
}

/// The helper goes to `state` as its own turn: it works first, as every turn begins.
fn turn(server: &Server, state: AgentState, said: &str) {
    server.say_test_pane(2, AgentState::Working, Some("codex"), None);
    server.say_test_pane(2, state, Some("codex"), Some(said));
}

#[test]
fn a_helper_wakes_its_manager_at_every_end_unless_it_was_told_otherwise() {
    let server = Server::new_test_server();
    let manager = family(&server);
    assert_eq!(server.pane(2).expect("the helper").wake_mode(), WakeMode::End, "the way it always was");
    turn(&server, AgentState::Done, "all green");
    let told = wakes(&manager);
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!((told[0].child_pane, told[0].state, told[0].waited), (2, AgentState::Done, false), "the Manager's agent is given this one");
}

#[test]
fn a_helper_that_wakes_only_when_stuck_is_not_waked_for_a_good_end_and_is_for_an_ask_and_a_failure() {
    let server = Server::new_test_server();
    let manager = family(&server);
    server.set_wake_mode(2, WakeMode::Stuck).expect("a helper has a Manager");

    turn(&server, AgentState::Done, "all green");
    let told = wakes(&manager);
    assert_eq!(told.len(), 1, "the report is still made, for the window to show: {told:?}");
    assert_eq!((told[0].state, told[0].waited), (AgentState::Done, true), "and marked as one that the Manager's agent is not given");

    turn(&server, AgentState::Waiting, "Run the migration?");
    let told = wakes(&manager);
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!((told[0].state, told[0].waited), (AgentState::Waiting, false), "an ask wakes it");

    turn(&server, AgentState::Error, "it broke");
    let told = wakes(&manager);
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!((told[0].state, told[0].waited), (AgentState::Error, false), "and so does a failure");
}

#[test]
fn a_helper_that_never_wakes_its_manager_is_not_waked_for_anything_and_the_windows_still_hear_it() {
    let server = Server::new_test_server();
    let manager = family(&server);
    server.set_wake_mode(2, WakeMode::Off).expect("a helper has a Manager");
    for (state, said) in [(AgentState::Done, "all green"), (AgentState::Waiting, "Run the migration?"), (AgentState::Error, "it broke")] {
        turn(&server, state, said);
        let told = wakes(&manager);
        assert_eq!(told.len(), 1, "{state:?}: the report is made for the window: {told:?}");
        assert!(told[0].waited, "{state:?}: the Manager's agent is not given it");
    }
    assert!(!server.feed_of(1).is_empty(), "the roster of the Manager still has what the helper did");

    // A quarter of an hour of silence is not told either.
    lock(&server.pane(2).expect("the helper").inner).printed = past::ago(Duration::from_secs(3600));
    server.say_test_pane(2, AgentState::Working, Some("codex"), None);
    lock(&server.pane(2).expect("the helper").inner).printed = past::ago(Duration::from_secs(3600));
    server.watch_quiet(&server.pane(2).expect("the helper"), quiet::HELPER_QUIET_AFTER);
    assert!(wakes(&manager).is_empty(), "it would have been told, in the way it always was");
}

#[test]
fn a_helper_with_no_word_is_told_of_its_quiet_spell_and_one_that_wakes_only_when_stuck_is_too() {
    for mode in [WakeMode::End, WakeMode::Stuck] {
        let server = Server::new_test_server();
        let manager = family(&server);
        server.set_wake_mode(2, mode).expect("a helper has a Manager");
        lock(&server.pane(2).expect("the helper").inner).printed = past::ago(Duration::from_secs(3600));
        server.watch_quiet(&server.pane(2).expect("the helper"), quiet::HELPER_QUIET_AFTER);
        let told = wakes(&manager);
        assert_eq!(told.len(), 1, "{mode:?}: {told:?}");
    }
}

#[test]
fn a_terminal_manager_has_no_report_put_in_its_inbox_for_a_helper_that_does_not_wake_it() {
    for (mode, queued) in [(WakeMode::End, 1), (WakeMode::Stuck, 0), (WakeMode::Off, 0)] {
        let server = Server::new_test_server();
        let _manager = server.add_test_pane(1, None, "claude", None);
        // At work, so that what the helper says waits in its inbox and is not typed at once.
        server.say_test_pane(1, AgentState::Working, Some("claude"), None);
        let _helper = server.add_test_pane(2, Some(1), "codex", None);
        server.set_wake_mode(2, mode).expect("a helper has a Manager");
        turn(&server, AgentState::Done, "all green");
        let waiting = lock(&server.parent_reports).get(&1).map_or(0, |inbox| inbox.pending.len());
        assert_eq!(waiting, queued, "{mode:?}");
    }
}

#[test]
fn a_pane_that_no_pane_started_cannot_be_told_to_wake_nobody_and_a_pane_that_is_not_there_is_refused_in_words() {
    let server = Server::new_test_server();
    let _manager = family(&server);
    let own = server.set_wake_mode(1, WakeMode::Off).expect_err("nobody started the Manager");
    assert!(own.contains("no pane started"), "{own}");
    let none = server.set_wake_mode(77, WakeMode::Off).expect_err("there is no such pane");
    assert_eq!(none, "no such pane");
    assert_eq!(server.pane(1).expect("the Manager").wake_mode(), WakeMode::End, "nothing was kept for it");
}

#[test]
fn a_helper_that_is_switched_to_another_pane_keeps_what_it_was_told_when_the_new_pane_is_there_and_when_it_comes_later() {
    // The new pane is there already: the word is moved at once. The old pane is marked over before it is replaced: ending one whose program runs
    // hangs up the process group that its number stands for, which is not this test's.
    let dir = scratch::fresh("wake-mode-replace-now");
    let server = Server::new_test_server();
    server.remember_in(&dir);
    let _manager = family(&server);
    let _new = server.add_test_pane(3, None, "codex", None);
    server.set_wake_mode(2, WakeMode::Stuck).expect("a helper has a Manager");
    lock(&server.pane(2).expect("the helper").inner).exited = Some(0);
    assert!(server.replace_pane_on_server(2, Some(3)));
    assert_eq!(server.pane(3).expect("the new pane").wake_mode(), WakeMode::Stuck);
    let _ = std::fs::remove_dir_all(&dir);

    // It comes later (a window starts it after the old one is ended): the word waits for it with the parent and the mark.
    let dir = scratch::fresh("wake-mode-replace-later");
    let server = Server::new_test_server();
    server.remember_in(&dir);
    let _manager = family(&server);
    server.set_wake_mode(2, WakeMode::Off).expect("a helper has a Manager");
    lock(&server.pane(2).expect("the helper").inner).exited = Some(0);
    assert!(server.replace_pane_on_server(2, Some(9)));
    let waiting = lock(&server.pending_replacements).get(&9).map(|replacement| replacement.wake_mode);
    assert_eq!(waiting, Some(WakeMode::Off));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_words_of_the_modes_are_read_in_any_case_and_name_what_each_wakes_for() {
    for mode in [WakeMode::End, WakeMode::Stuck, WakeMode::Off] {
        assert_eq!(WakeMode::parse(mode.word()), Some(mode));
        assert_eq!(WakeMode::parse(&format!("  {}\n", mode.word().to_uppercase())), Some(mode), "a typed word has room round it and any case");
        assert_eq!(WakeMode::from_u8(mode.as_u8()), mode, "the pane keeps it as one byte");
    }
    assert_eq!(WakeMode::parse("never"), None);
    assert_eq!(WakeMode::parse(""), None);
    assert_eq!(WakeMode::default(), WakeMode::End);
    let wakes = |mode: WakeMode| [AgentState::Done, AgentState::Waiting, AgentState::Error, AgentState::Working].map(|state| mode.wakes(state));
    assert_eq!(wakes(WakeMode::End), [true, true, true, true]);
    assert_eq!(wakes(WakeMode::Stuck), [false, true, true, true], "only a good end is held back");
    assert_eq!(wakes(WakeMode::Off), [false, false, false, false]);
}

#[test]
fn the_request_is_read_only_by_a_server_that_said_so_and_a_request_with_no_word_is_refused_in_words() {
    let ask = wire::Request::WakeMode { pane: 4, mode: WakeMode::Stuck };
    assert_eq!(ask.needs_read(), Some(wire::READS_WAKE_MODE), "a server of an older build would hang up on a word it does not know");
    assert!(wire::reads().iter().any(|word| word == wire::READS_WAKE_MODE), "this build says it reads it");
    let text = serde_json::to_string(&ask).expect("a request is JSON");
    assert_eq!(serde_json::from_str::<wire::Request>(&text).expect("read back"), ask);
    assert!(text.contains("\"stuck\""), "the mode is its word in the wire: {text}");
    assert!(serde_json::from_str::<wire::Request>(r#"{"WakeMode":{"pane":4,"mode":"sometimes"}}"#).is_err(), "a mode that is none of the three is no request");
}

#[test]
fn the_windows_are_told_the_mode_in_the_word_of_the_pane_only_where_it_is_not_the_usual_and_one_from_before_reads_none() {
    let server = Server::new_test_server();
    let _manager = family(&server);
    let told = |server: &Server| {
        let pane = server.pane(2).expect("the helper");
        let listed = pane.info().wake_mode;
        match pane.info_reply(&lock(&pane.inner)) {
            Reply::Info { wake_mode, .. } => (wake_mode, listed),
            other => panic!("not an info: {other:?}"),
        }
    };
    assert_eq!(told(&server), (None, None), "the usual is not said");
    server.set_wake_mode(2, WakeMode::Stuck).expect("a helper has a Manager");
    assert_eq!(told(&server), (Some(WakeMode::Stuck), Some(WakeMode::Stuck)), "the word of the pane and the list that a window that comes later is given say it");
    server.set_wake_mode(2, WakeMode::Off).expect("a helper has a Manager");
    assert_eq!(told(&server), (Some(WakeMode::Off), Some(WakeMode::Off)));
    server.set_wake_mode(2, WakeMode::End).expect("a helper has a Manager");
    assert_eq!(told(&server), (None, None), "and it says nothing again once it is back to the usual");

    // A server of the build before says nothing, and a window that reads a word of a later build passes over what it does not know.
    let said = wire::control(&Reply::Info {
        pane: 2,
        process: "codex".into(),
        cwd: None,
        status: None,
        ports: Vec::new(),
        chat: None,
        pid: None,
        parent: Some(1),
        quiet: None,
        same_file: None,
        closed: Vec::new(),
        password: false,
        wake_mode: Some(WakeMode::Stuck),
        front: None,
    });
    assert!(String::from_utf8_lossy(&said).contains(r#""wake_mode":"stuck""#));
    let old = br#"{"Info":{"pane":2,"process":"codex","cwd":null,"parent":1}}"#;
    let Reply::Info { wake_mode, .. } = serde_json::from_slice(old).expect("an old word is read") else { panic!("not an info") };
    assert_eq!(wake_mode, None, "read as every end");
    let new = br#"{"Info":{"pane":2,"process":"codex","cwd":null,"parent":1,"wake_mode":"off","a_field_of_a_later_build":true}}"#;
    let Reply::Info { wake_mode, .. } = serde_json::from_slice(new).expect("a newer word is read") else { panic!("not an info") };
    assert_eq!(wake_mode, Some(WakeMode::Off));
}
