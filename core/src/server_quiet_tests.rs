//! The watch for a helper that has shown nothing for 15 minutes (`server_quiet`, b27). The panes are the server's test panes (no program, no
//! terminal) and the quarter of an hour is passed by taking `printed` back in time: nothing waits and nothing sleeps.

use super::*;

const AFTER: Duration = quiet::HELPER_QUIET_AFTER;

/// A Terminal Manager (pane 1) that is done and idle, and its helper (pane 2) that works. The Manager's inputs are what it was typed.
fn family(server: &Server) -> mpsc::Receiver<Vec<u8>> {
    let manager = server.add_test_pane(1, None, "claude", None);
    server.say_test_pane(1, AgentState::Done, Some("claude"), None);
    let _helper = server.add_test_pane(2, Some(1), "codex", None);
    server.say_test_pane(2, AgentState::Working, Some("codex"), None);
    // What it was told while it came up is not what these tests are about.
    while manager.try_recv().is_ok() {}
    manager
}

/// The helper last printed `minutes` ago.
fn printed_ago(server: &Server, pane: u32, secs: u64) {
    lock(&server.pane(pane).expect("the pane").inner).printed = crate::testkit::past::ago(Duration::from_secs(secs));
}

fn watch(server: &Server, pane: u32) {
    server.watch_quiet(&server.pane(pane).expect("the pane"), AFTER);
}

fn said_to(rx: &mpsc::Receiver<Vec<u8>>) -> Vec<String> {
    rx.try_iter().map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).collect()
}

#[test]
fn a_helper_is_quiet_after_the_limit_and_not_before() {
    let at = |working, exited, secs| quiet::minutes_quiet(working, exited, Duration::from_secs(secs), AFTER);
    assert_eq!(at(true, false, 15 * 60 - 1), None, "a second short of it");
    assert_eq!(at(true, false, 15 * 60), Some(15), "at it, shown from 15");
    assert_eq!(at(true, false, 15 * 60 + 59), Some(15), "whole minutes, rounded down");
    assert_eq!(at(true, false, 16 * 60), Some(16));
    assert_eq!(at(false, false, 3600), None, "a helper that is not at work is not quiet");
    assert_eq!(at(true, true, 3600), None, "nor one whose program ended");
}

#[test]
fn the_words_say_what_is_known_and_no_more() {
    assert_eq!(quiet::silence_words(15 * 60), "15 minutes");
    assert_eq!(quiet::silence_words(60), "1 minute");
    assert_eq!(quiet::silence_words(1), "1 second");
    assert_eq!(quiet::silence_words(5), "5 seconds");
    assert_eq!(quiet::note_words("builder", 15 * 60, None), "builder has shown nothing for 15 minutes");
    assert_eq!(
        quiet::note_words("builder", 16 * 60, Some("Ran cargo test")),
        "builder has shown nothing for 16 minutes; it last said it was doing: Ran cargo test"
    );
    for words in [quiet::note_words("builder", 900, Some("Ran cargo test")), quiet::silence_words(900)] {
        assert!(!words.contains("hung") && !words.contains("stuck"), "{words}");
    }
    // The last step of several, one line, with a secret taken out and a long one cut.
    assert_eq!(quiet::last_step(Some("Read a.rs\nEdited a.rs\n\n")).as_deref(), Some("Edited a.rs"));
    assert_eq!(quiet::last_step(Some("  \n ")), None);
    assert_eq!(quiet::last_step(None), None);
    assert!(quiet::last_step(Some(&"x".repeat(500))).unwrap().chars().count() <= 120);
}

#[test]
fn a_terminal_manager_is_told_once_for_a_spell_and_again_for_the_next() {
    let server = Server::new_test_server();
    let manager = family(&server);
    lock(&server.pane(2).unwrap().inner).status.as_mut().unwrap().activity = Some("Ran cargo test".into());

    printed_ago(&server, 2, 15 * 60 - 5);
    watch(&server, 2);
    assert!(said_to(&manager).is_empty(), "not told before the limit");

    printed_ago(&server, 2, 15 * 60 + 5);
    watch(&server, 2);
    let first = said_to(&manager).concat();
    assert!(
        first.starts_with("[cursio] pane 2 (pane-2) has shown nothing for 15 minutes; it last said it was doing: \"Ran cargo test\""),
        "unexpected report: {first:?}"
    );
    for _tick in 0..5 {
        printed_ago(&server, 2, 20 * 60);
        watch(&server, 2);
    }
    assert!(said_to(&manager).is_empty(), "never twice for one spell, however long it lasts");

    // It prints: the spell is over. Silent again for the whole limit, it is a new spell and told again.
    server.feed_test_pane(2, "building\r\n");
    watch(&server, 2);
    assert_eq!(lock(&server.pane(2).unwrap().inner).quiet.shown, None);
    assert!(said_to(&manager).is_empty());
    // The report that was told is rate limited to one in 15 s: the next spell comes later than that.
    let later = Instant::now() + Duration::from_secs(60);
    printed_ago(&server, 2, 16 * 60);
    watch(&server, 2);
    server.flush_parent_inbox(1, later);
    let second = said_to(&manager).concat();
    assert!(second.contains("has shown nothing for 16 minutes"), "told again for the next spell: {second:?}");
}

#[test]
fn a_spell_ends_when_the_helper_leaves_work_and_a_helper_of_nobody_or_one_that_asks_is_never_told() {
    let server = Server::new_test_server();
    let manager = family(&server);
    // It asks for a person: that has its own report, and it is not quiet.
    server.say_test_pane(2, AgentState::Waiting, Some("codex"), Some("Run it?"));
    while manager.try_recv().is_ok() {}
    printed_ago(&server, 2, 3600);
    watch(&server, 2);
    assert!(said_to(&manager).is_empty(), "a helper that waits for a person is not told of as quiet");
    assert_eq!(lock(&server.pane(2).unwrap().inner).quiet.shown, None);
    // Done.
    server.say_test_pane(2, AgentState::Done, Some("codex"), Some("it is done"));
    while manager.try_recv().is_ok() {}
    printed_ago(&server, 2, 3600);
    watch(&server, 2);
    assert!(said_to(&manager).is_empty(), "nor one that is done");
    // A pane with no parent, working and silent for an hour: nobody to tell and nothing shown.
    let _lone = server.add_test_pane(3, None, "claude", None);
    server.say_test_pane(3, AgentState::Working, Some("claude"), None);
    printed_ago(&server, 3, 3600);
    watch(&server, 3);
    assert_eq!(lock(&server.pane(3).unwrap().inner).quiet.shown, None, "a pane with no parent is not looked at");
    assert!(said_to(&manager).is_empty());
}

#[test]
fn the_windows_are_told_how_long_once_for_each_whole_minute_and_nothing_when_it_prints() {
    let server = Server::new_test_server();
    let _manager = family(&server);
    let quiet_of = |server: &Server| lock(&server.pane(2).unwrap().inner).quiet.shown;
    let info_quiet = |server: &Server| {
        let pane = server.pane(2).unwrap();
        let reply = pane.info_reply(&lock(&pane.inner));
        match reply {
            Reply::Info { quiet, .. } => quiet,
            other => panic!("not an info: {other:?}"),
        }
    };
    assert_eq!(info_quiet(&server), None);
    printed_ago(&server, 2, 15 * 60 + 1);
    watch(&server, 2);
    assert_eq!((quiet_of(&server), info_quiet(&server)), (Some(15), Some(15)));
    printed_ago(&server, 2, 16 * 60 + 1);
    watch(&server, 2);
    assert_eq!(info_quiet(&server), Some(16), "the word moves on by a minute");
    server.feed_test_pane(2, "tick\r\n");
    watch(&server, 2);
    assert_eq!(info_quiet(&server), None, "and is gone when the helper prints again");
}

#[test]
fn a_thread_manager_is_told_by_a_wake_that_carries_a_report_and_no_change_of_state() {
    let server = Server::new_test_server();
    let manager = server.add_test_pane(1, None, "cursio", Some("claude"));
    let _helper = server.add_test_pane(2, Some(1), "codex", None);
    server.say_test_pane(2, AgentState::Working, Some("codex"), None);
    while manager.try_recv().is_ok() {}
    printed_ago(&server, 2, 15 * 60 + 30);
    for _tick in 0..3 {
        watch(&server, 2);
    }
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
    assert_eq!(wakes.len(), 1, "one wake for the spell, however many ticks: {wakes:?}");
    let wake = &wakes[0];
    assert_eq!((wake.parent_pane, wake.child_pane, wake.state, wake.waited), (1, 2, AgentState::Working, false));
    assert_eq!(wake.message.as_deref(), Some("pane-2 has shown nothing for 15 minutes"));
    assert!(wake.report.as_deref().is_some_and(|report| report.starts_with("[cursio] pane 2 (pane-2) has shown nothing for 15 minutes")));
}

#[test]
fn the_watch_of_a_server_with_no_helper_reads_no_screen_and_tells_no_window() {
    let server = Server::new_test_server();
    for id in 1..=40u32 {
        let _rx = server.add_test_pane(id, None, if id % 2 == 0 { "claude" } else { "zsh" }, None);
        server.feed_test_pane(id, "me@host project % ls\r\nCargo.toml  src\r\n");
        if id % 2 == 0 {
            server.say_test_pane(id, AgentState::Working, Some("claude"), None);
        }
    }
    SCREEN_READS.with(|reads| reads.set(0));
    for id in 1..=40u32 {
        printed_ago(&server, id, 3600);
        watch(&server, id);
        assert_eq!(lock(&server.pane(id).unwrap().inner).quiet.shown, None, "pane {id} has no parent, so it is let be");
    }
    assert_eq!(SCREEN_READS.with(std::cell::Cell::get), 0, "no screen is read");
}

#[test]
fn the_word_that_a_window_gets_is_the_one_a_window_of_the_build_before_ignores() {
    // A window of the build before this one sent no `quiet`, and one that reads a server of this build ignores a field it does not know.
    let said = wire::control(&Reply::Info {
        pane: 4,
        process: "zsh".into(),
        cwd: None,
        status: None,
        ports: Vec::new(),
        chat: None,
        pid: None,
        parent: Some(1),
        quiet: Some(15),
        same_file: None,
        closed: Vec::new(),
        password: false,
        wake_mode: None,
        front: None,
    });
    let text = String::from_utf8_lossy(&said).into_owned();
    assert!(text.contains(r#""quiet":15"#), "{text}");
    let old = br#"{"Info":{"pane":4,"process":"zsh","cwd":null,"parent":1}}"#;
    let Reply::Info { quiet, .. } = serde_json::from_slice(old).unwrap() else { panic!("not an info") };
    assert_eq!(quiet, None, "a server of the build before says none and the card then has no word");
    let new = br#"{"Info":{"pane":4,"process":"zsh","cwd":null,"parent":1,"quiet":15,"a_field_of_a_later_build":true}}"#;
    let Reply::Info { quiet, .. } = serde_json::from_slice(new).unwrap() else { panic!("not an info") };
    assert_eq!(quiet, Some(15));
}
