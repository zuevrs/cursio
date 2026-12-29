//! Restart shell on the server (`build81`, f6, `Request::Restart`, `server_restart.rs`): what the new screen is given, what is refused and what the
//! greeting says run everywhere; the two tests that start a REAL shell (a pseudo-terminal per pane, with a stand-in shell script and never an agent)
//! are the last two and need a real pseudo-terminal, which a Mac that cannot open one in a test skips:
//!
//! - `server::restart_tests::a_real_restart_starts_a_fresh_shell_in_the_folder_of_the_old_one_and_the_windows_hear_the_new_pane_before_the_old_one_is_gone`
//! - `server::restart_tests::a_real_restart_of_a_pane_whose_folder_is_gone_starts_the_shell_all_the_same_and_the_old_lines_are_kept`
//!
//! The window's part is `workspace/restart_tests.rs`, the command line's is `control_restart_tests.rs`.

use super::light_tests::window;
use super::*;
#[cfg(unix)]
use crate::testkit::{scratch, stage};
use super::light_tests::heard;

/// A Manager that no real pane stands for, with an unusual number, since a pane's number is the key of stores that every test of the binary shares.
#[cfg(unix)]
const MANAGER: u32 = 4730;

#[test]
fn what_the_new_screen_is_given_is_the_old_lines_a_line_end_and_the_mark_and_a_pane_with_nothing_to_keep_gets_the_mark_alone() {
    // What `snapshot::scrollback` draws has no line end after its last row.
    let kept = b"$ make\r\nerror: no rule";
    assert_eq!(
        String::from_utf8(restart::carried_on(Some(kept))).unwrap(),
        "\x1b[0m$ make\r\nerror: no rule\x1b[0m\r\n\x1b[2;3mShell restarted\x1b[0m\r\n",
        "the lines as they were, a line end, the mark dim and in italics, and a line end so that the first prompt stands on a line of its own"
    );
    assert_eq!(
        String::from_utf8(restart::carried_on(None)).unwrap(),
        "\x1b[0m\x1b[2;3mShell restarted\x1b[0m\r\n",
        "a pane that was on a screen of a program's own, or had nothing, has only the mark"
    );
    assert_eq!(restart::RESTARTED_WORDS, "Shell restarted");
}

#[test]
fn drawn_on_a_screen_the_carried_bytes_put_the_mark_on_a_line_of_its_own_under_the_old_lines() {
    let server = Server::new_test_server();
    let _old = server.add_test_shell(5);
    let _new = server.add_test_shell(6);
    {
        let pane = server.pane(5).expect("the old pane");
        let mut guard = lock(&pane.inner);
        let inner = &mut *guard;
        inner.parser.advance(&mut inner.term, b"$ make\r\n\x1b[31merror: no rule\x1b[0m");
    }
    let (kept, rows) = {
        let pane = server.pane(5).expect("the old pane");
        let inner = lock(&pane.inner);
        snapshot::scrollback(&inner.term, restart::kept_rows(inner.scrollback, inner.size.rows)).expect("there is something to keep")
    };
    assert_eq!(rows, 2, "two rows were printed, and the empty rows under them are left out");
    {
        let pane = server.pane(6).expect("the new pane");
        let mut guard = lock(&pane.inner);
        let inner = &mut *guard;
        inner.parser.advance(&mut inner.term, &restart::carried_on(Some(&kept)));
    }
    let text = server.read(6, 24, false).expect("the screen");
    let lines: Vec<&str> = text.lines().map(str::trim_end).filter(|line| !line.is_empty()).collect();
    assert_eq!(lines, ["$ make", "error: no rule", "Shell restarted"], "{text:?}");
}

#[test]
fn the_rows_that_are_kept_are_what_the_pane_holds_and_never_more_than_a_pane_keeps_on_disk() {
    assert_eq!(restart::kept_rows(10_000, 40), 10_040);
    assert_eq!(restart::kept_rows(0, 24), 24);
    assert_eq!(restart::kept_rows(usize::MAX / 2, 24), scrollsave::MOST_LINES + 24);
}

#[test]
fn a_pane_that_is_no_shell_is_refused_in_words_and_nothing_is_changed() {
    let server = Server::new_test_server();
    let _thread = server.add_test_pane(1, None, "zsh", Some("a-chat-key"));
    let _agent = server.add_test_pane(2, None, "claude", None);
    let before = server.infos().len();
    assert_eq!(server.restart_shell(1), Err("that pane shows a Thread, not a shell".to_string()));
    let said = server.restart_shell(2).expect_err("an agent is no shell");
    assert_eq!(said, "that pane runs an agent or a program that was started for it, not a shell");
    assert_eq!(server.restart_shell(99), Err("no such pane".to_string()), "a pane that is nobody's");
    assert!(server.pane(1).is_some() && server.pane(2).is_some(), "the panes go on");
    assert_eq!(server.infos().len(), before, "and none was made");
}

#[test]
fn a_refusal_is_told_to_the_one_who_asked_with_the_number_of_the_pane_and_the_connection_goes_on() {
    let server = Server::new_test_server();
    let _agent = server.add_test_pane(2, None, "claude", None);
    let (client, queue) = window(1);
    lock(&server.clients).push(client.clone());
    let _ = heard(&queue);
    assert!(server.handle(&client, Request::Restart { pane: 99 }));
    assert!(
        matches!(heard(&queue).as_slice(), [Reply::Error { pane: Some(99), message }] if message == "no such pane"),
        "with the pane's number, as the refusals of the other requests about a pane are: a number of none would be taken for the answer of a Bring back"
    );
    assert!(server.handle(&client, Request::Restart { pane: 2 }));
    assert!(matches!(heard(&queue).as_slice(), [Reply::Error { pane: Some(2), message }] if message.contains("not a shell")));
    assert!(server.handle(&client, Request::List), "the connection goes on");
}

#[test]
fn the_greeting_says_restart_the_request_needs_that_word_and_a_pane_that_was_restarted_says_where_it_came_from() {
    // Mended in build109 (t5) to the new fact: the list of words gained `notify` after `restart` (`server_banner_tests.rs` and `wire.rs` pin that word on its own);
    // and in build214 (t3) `wake_mode` after `notify` (`server_wake_mode_tests.rs`); and `plugin_remove` after `wake_mode` for taking a plugin away
    // (`plugin_cmd_remove_tests.rs`); and `away` after it for who else is attached (b3716: `wire/away_tests.rs`); and, mended in b2918 to the new fact, `plugin_prompts` after that for the questions that plugins ask;
    // and `read_at` after it for the screen of an earlier time (b1704: `server_read_at_tests.rs`); and, mended in b2778 to the new fact, `workflow` last for the runs that agents keep.
    // and `read_at` after that for the screen of an earlier time (b1704: `server_read_at_tests.rs`); mended in b1703 to the new fact, `tape_at` after that for the bar under a pane that goes back;
    // and, mended to the new fact, `events` after that for `cursio events` (`wire/events_tests.rs`);
    // and, mended to the NEW fact, `arrange` after that for the panes that a command line arranges (`wire/arrange_tests.rs`);
    // and `keep` after that, for a closed tab's programs that stay alive for a while (`server_keep_tests.rs` pins that word on its own);
    // and, mended to the NEW fact, `automation` after that, for an agent's ask of an Automation (`wire/automation_tests.rs`), and `queued` after it, for a start that waits for a place in the server (`wire/queued_tests.rs`), and `queued_apart` last, for the starts that a window has held in a thread of the server's own (`wire/queued_apart_tests.rs`).
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut words = vec![
            "float".to_string(),
            "restart".to_string(),
            "notify".to_string(),
            "wake_mode".to_string(),
            "plugin_remove".to_string(),
            "away".to_string(),
            "plugin_prompts".to_string(),
            "read_at".to_string(),
            "workflow".to_string(),
            "tape_at".to_string(),
            "events".to_string(),
            "arrange".to_string(),
            "keep".to_string(),
            "automation".to_string(),
            "arrange_more".to_string(),
            "events_more".to_string(),
            "queued".to_string(),
            "queued_apart".to_string(),
    ];
    // Mended to the NEW fact: a server of unix says `upgrade` last, for the turn into another build in place (`wire::READS_UPGRADE`; a server of Windows never says it).
    #[cfg(unix)]
    words.push("upgrade".to_string());
    // Mended to the NEW fact: `input_if` came after `upgrade` for the typed words and the keys that are held to what the agent said (`wire/input_if_tests.rs`), and `input_once` after it for the intent that such input
    // may carry (`server_typed_once_tests.rs`); both are said by a server of every system.
    words.push("input_if".to_string());
    words.push("input_once".to_string());
    assert_eq!(wire::reads(), words);
    assert_eq!(Request::Restart { pane: 1 }.needs_read(), Some(wire::READS_RESTART));
    assert_eq!(Request::Float { pane: 1, on: true }.needs_read(), Some(wire::READS_FLOAT), "the word before it is still asked for");
    let info = PaneInfo { restarted_from: Some(4), ..wire::pane_info_for_test(5) };
    let said = serde_json::to_string(&info).unwrap();
    assert!(said.contains("\"restarted_from\":4"), "{said}");
    assert_eq!(serde_json::from_str::<PaneInfo>(&said).unwrap(), info);
    let plain = serde_json::to_string(&wire::pane_info_for_test(5)).unwrap();
    assert!(!plain.contains("restarted_from"), "a pane that was not restarted says nothing of it: {plain}");
    // What a server from before sends has no such key, and reads as a pane that was not restarted.
    let before: PaneInfo = serde_json::from_str(&plain).unwrap();
    assert_eq!(before.restarted_from, None);
    // The request and its answer are read as they were written.
    let bytes = wire::control(&Request::Restart { pane: 7 });
    let wire::Incoming::Request(read) = wire::read_raw(&mut &bytes[..]).unwrap().into_incoming().unwrap() else { panic!("not a request") };
    assert_eq!(read, Request::Restart { pane: 7 });
    assert!(answers(&Request::Restart { pane: 7 }, &Reply::Restarted { pane: 7, into: 9 }), "it is the answer, not news");
    assert!(!answers(&Request::Restart { pane: 7 }, &Reply::Ok), "an Ok is the answer to other requests");
    assert!(answers(&Request::Restart { pane: 7 }, &Reply::Error { pane: Some(7), message: "no such pane".into() }));
}

// ---- the two that start a real shell ----------------------------------------------------------------------------------------------------

/// A stand-in shell: it says where it is and then stays, and it ends at once when it is not run on a terminal (which is how `first_run` pays the
/// system's first look at a new program before the test starts its clock).
#[cfg(unix)]
fn stand_in_shell(name: &str) -> String {
    let dir = scratch::fresh(&format!("restart-shell-{name}"));
    let path = stage::executable(&dir.join("standin"), "#!/bin/sh\n[ -t 0 ] || exit 0\necho \"standin shell in $(pwd)\"\nexec sleep 120\n");
    stage::first_run(&path);
    path.to_string_lossy().into_owned()
}

/// Runs `run` with panes that this thread starts given `shell` in place of the user's.
#[cfg(unix)]
fn with_shell<T>(shell: &str, run: impl FnOnce() -> T) -> T {
    TEST_SHELL.with(|slot| *slot.borrow_mut() = Some(shell.to_string()));
    let out = run();
    TEST_SHELL.with(|slot| *slot.borrow_mut() = None);
    out
}

/// What the pane shows, once it shows `word` `times` times: a count of looks, 50 ms apart, and not a stretch of the clock, so that a process that
/// is not run for seconds (a Mac mini under its load) does not run it out before the shell that is waited for has had its turn.
#[cfg(unix)]
fn screen_with(server: &Server, pane: u32, word: &str, times: usize) -> String {
    for _ in 0..600 * crate::testkit::slack() {
        let text = server.read(pane, 40, false).unwrap_or_default();
        if text.matches(word).count() >= times {
            return text;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("pane {pane} never showed {word:?} {times} times: {:?}", server.read(pane, 40, false));
}

#[cfg(unix)]
#[test]
fn a_real_restart_starts_a_fresh_shell_in_the_folder_of_the_old_one_and_the_windows_hear_the_new_pane_before_the_old_one_is_gone() {
    // A start is judged by the caps of this computer first; that they are the usual ones is what this test counts on.
    if config::Config::load().0.orchestration != config::OrchestrationConfig::default() {
        println!("SKIPPED: the caps of this computer are not the usual ones, which this test counts on");
        return;
    }
    let server = Server::new_test_server();
    let _manager = server.add_test_pane(MANAGER, None, "claude", None);
    let (client, queue) = window(1);
    lock(&server.clients).push(client.clone());
    let folder = scratch::fresh("restart-folder");
    let leaf = folder.file_name().expect("a leaf").to_string_lossy().into_owned();
    let shell = stand_in_shell("a");
    let launch = Launch { cwd: Some(folder.to_string_lossy().into_owned()), name: Some("build".into()), input: None, parent_pane: Some(MANAGER), idem: None };
    let old = with_shell(&shell, || server.launch(launch)).expect("the shell starts");
    screen_with(&server, old, "standin shell in", 1);
    let fed = server.feed_of(MANAGER).len();
    let _ = heard(&queue);

    let new = with_shell(&shell, || server.restart_shell(old)).expect("the shell is restarted");
    assert_ne!(new, old, "the new shell is a pane of its own");
    assert!(server.pane(old).is_none(), "the old pane is ended");
    assert!(server.is_running(new), "and the new one runs");

    // The windows hear of the new pane first, with where it came from, and then that the old one is gone.
    let told = heard(&queue);
    let appeared = told.iter().position(|reply| matches!(reply, Reply::Appeared(info) if info.id == new && info.restarted_from == Some(old)));
    let gone = told.iter().position(|reply| matches!(reply, Reply::Gone { pane } if *pane == old));
    assert!(
        matches!((appeared, gone), (Some(first), Some(second)) if first < second),
        "Appeared (with restarted_from) comes before Gone: {told:?}"
    );

    // Its place, its name and its Manager are the old one's, and the Manager's feed has no new line for it: it is the same helper.
    let fresh = server.pane(new).expect("the new pane");
    assert_eq!(fresh.parent(), Some(MANAGER));
    assert_eq!(lock(&fresh.inner).name.as_deref(), Some("build"));
    assert_eq!(server.feed_of(MANAGER).len(), fed, "a restart is not a new start of a helper");

    // The folder is the old one's, and the old lines are above the mark with the new shell's under it.
    let text = screen_with(&server, new, "standin shell in", 2);
    let mark = text.find("Shell restarted").expect("the mark");
    let first = text.find("standin shell in").expect("the old line");
    let last = text.rfind("standin shell in").expect("the new line");
    assert!(first < mark && mark < last, "the old lines, the mark, then the new shell: {text:?}");
    assert_eq!(text.matches(&leaf).count(), 2, "the folder of the old shell is the new one's too: {text:?}");
    server.close_subtree(new);
}

#[cfg(unix)]
#[test]
fn a_real_restart_of_a_pane_whose_folder_is_gone_starts_the_shell_all_the_same_and_the_old_lines_are_kept() {
    let server = Server::new_test_server();
    let folder = scratch::fresh("restart-gone");
    let leaf = folder.file_name().expect("a leaf").to_string_lossy().into_owned();
    let shell = stand_in_shell("b");
    let launch = Launch { cwd: Some(folder.to_string_lossy().into_owned()), name: None, input: None, parent_pane: None, idem: None };
    let old = with_shell(&shell, || server.launch(launch)).expect("the shell starts");
    screen_with(&server, old, "standin shell in", 1);
    std::fs::remove_dir_all(&folder).expect("the folder goes");

    let new = with_shell(&shell, || server.restart_shell(old)).expect("a folder that is gone does not stop the restart: the shell starts at home");
    let text = screen_with(&server, new, "standin shell in", 2);
    assert!(text.contains("Shell restarted"), "{text:?}");
    let below = &text[text.find("Shell restarted").unwrap()..];
    assert!(below.contains("standin shell in") && !below.contains(&leaf), "the new shell is not in the folder that is gone: {below:?}");
    server.close_subtree(new);
}
