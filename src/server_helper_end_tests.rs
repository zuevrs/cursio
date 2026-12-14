//! What a Manager's agent is told when a helper ends in a way that is not its own word that it finished (`research60` I08): its pane is closed, its
//! program ends, the agent in its shell stops, the server that held it is lost, or it never came up. Each of the four reaches the Manager as ONE
//! line with the cause, by the door that the other reports of a helper use (a Thread gets a `SubagentWake`, a Terminal has the line typed when
//! it is idle), and none of them is worded as `finished`.
//!
//! The panes are the server's test panes (no program, no terminal), and each pane that a test closes is marked over first: closing one whose
//! program runs hangs up the process group that its number stands for, which is not this test's.
//!
//! `the_endings_as_each_kind_of_manager_hears_them` also PRINTS what each kind of Manager hears (`cargo test ... the_endings -- --nocapture`), so
//! that the words can be read as a person reads them.

use super::*;
use crate::testkit::scratch;
use crate::wire::{SubagentWake, WakeMode};
use std::path::Path;

/// Pane numbers key stores that every test of the binary shares (`asked::record_subagent_wake`), so these are unusual.
const THREAD: u32 = 8810;
const TERMINAL: u32 = 8820;

fn server_in(dir: &Path) -> Arc<Server> {
    let server = Server::new_test_server();
    server.remember_in(dir);
    server
}

/// A Manager and its helper `builder`, the pane after it, at work. A Thread Manager is typed what its engine reads, a Terminal Manager (done and
/// idle) what its agent is typed. What the Manager is typed from now on is the keyboard.
fn seat(server: &Server, thread: bool) -> (u32, u32, mpsc::Receiver<Vec<u8>>) {
    let manager = if thread { THREAD } else { TERMINAL };
    let keyboard = server.add_test_pane(manager, None, if thread { "cursio" } else { "claude" }, thread.then_some("claude"));
    server.say_test_pane(manager, AgentState::Done, Some("claude"), None);
    let helper = manager + 1;
    let _typed = server.add_test_pane(helper, Some(manager), "codex", None);
    let pane = server.pane(helper).expect("the helper");
    lock(&pane.inner).name = Some("builder".into());
    server.lineage_began(&pane, manager, Some("codex"));
    server.say_test_pane(helper, AgentState::Working, Some("codex"), None);
    while keyboard.try_recv().is_ok() {}
    (manager, helper, keyboard)
}

/// The wakes that a Thread Manager's engine was handed since the last look, in order. A helper at work with no report is no news.
fn wakes(keyboard: &mpsc::Receiver<Vec<u8>>) -> Vec<SubagentWake> {
    let mut decoder = crate::ttyio::Decoder::default();
    let mut told = Vec::new();
    while let Ok(chunk) = keyboard.try_recv() {
        for key in decoder.feed(&chunk) {
            if let crate::ttyio::Key::Chat(json) = key
                && let Ok(crate::chat::Input::SubagentWake(wake)) = serde_json::from_str(&json)
                && (wake.state != AgentState::Working || wake.report.is_some())
            {
                told.push(wake);
            }
        }
    }
    told
}

/// What a Terminal Manager's agent was typed since the last look, whole.
fn typed(keyboard: &mpsc::Receiver<Vec<u8>>) -> String {
    let text: String = keyboard.try_iter().map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).collect();
    text.trim_end().to_string()
}

/// What the Manager's agent was given since the last look, one string for each thing: for a Thread the report that its model reads, for a Terminal
/// what was typed to it.
fn heard(keyboard: &mpsc::Receiver<Vec<u8>>, thread: bool) -> Vec<String> {
    if thread {
        return wakes(keyboard).into_iter().map(|wake| wake.report.unwrap_or_default()).collect();
    }
    let text = typed(keyboard);
    if text.is_empty() { Vec::new() } else { vec![text] }
}

/// The pane's program is over as far as the server's test pane goes (it has no process to hang up).
fn over(server: &Server, id: u32) {
    lock(&server.pane(id).expect("the pane").inner).exited = Some(0);
}

/// The helper's pane is closed while it works.
fn close(server: &Server, helper: u32) {
    over(server, helper);
    assert!(server.close_one(helper));
}

/// The helper's program ends with `code`.
fn exits(server: &Server, helper: u32, code: i32) {
    server.pane_exited(&server.pane(helper).expect("the helper"), code);
}

fn says(server: &Server, helper: u32, step: &str) {
    server.say_test_pane(helper, AgentState::Working, Some("codex"), None);
    lock(&server.pane(helper).expect("the helper").inner).status.as_mut().expect("a status").activity = Some(step.into());
}

fn said(state: AgentState, agent: &str, session: Option<&str>, message: Option<&str>) -> Said {
    Said {
        state: Some(state),
        agent: Some(agent.into()),
        session: session.map(str::to_string),
        message: message.map(str::to_string),
        ..Said::nothing()
    }
}

fn hear(server: &Server, pane: u32, said: Said) {
    let pane = server.pane(pane).expect("the pane");
    server.apply_said(&pane, &mut lock(&pane.inner), said);
}

// ---- closed ---------------------------------------------------------------------------------------------------------------------

#[test]
fn a_helper_that_is_closed_while_it_works_is_told_to_each_kind_of_manager_in_one_line_that_says_it_did_not_finish() {
    for thread in [true, false] {
        let server = Server::new_test_server();
        server.remember_in(&scratch::fresh("helper-end-closed"));
        let (_manager, helper, keyboard) = seat(&server, thread);
        close(&server, helper);
        let told = heard(&keyboard, thread);
        assert_eq!(
            told,
            vec![format!("[cursio] pane {helper} (builder) was closed before it finished. It is gone: nothing more will come from it.")],
            "thread {thread}"
        );
        assert!(!told[0].contains("finished in") && !told[0].contains("Its last answer"), "it is never worded as a finish: {told:?}");
    }
}

#[test]
fn a_thread_manager_gets_the_ending_as_a_note_and_a_report_that_is_no_change_of_the_helpers_state() {
    let server = Server::new_test_server();
    server.remember_in(&scratch::fresh("helper-end-wake"));
    let (manager, helper, keyboard) = seat(&server, true);
    says(&server, helper, "Read a.rs\nRan cargo test");
    close(&server, helper);
    let told = wakes(&keyboard);
    assert_eq!(told.len(), 1, "{told:?}");
    let wake = &told[0];
    assert_eq!((wake.parent_pane, wake.child_pane, wake.state, wake.waited), (manager, helper, AgentState::Working, false), "{wake:?}");
    assert_eq!(wake.child_name.as_deref(), Some("builder"));
    assert_eq!(wake.message.as_deref(), Some("builder was closed before it finished"), "the note that the Thread keeps");
    assert_eq!(wake.ask, None);
    assert_eq!(
        wake.report.as_deref(),
        Some(
            &*format!(
                "[cursio] pane {helper} (builder) was closed before it finished; it last said it was doing: \"Ran cargo test\". It is gone: nothing more will come from it."
            )
        ),
        "what the model reads: the cause, the last step, and that nothing more will come"
    );
}

#[test]
fn a_helper_that_had_finished_or_failed_or_never_spoke_is_not_told_as_closed_and_neither_is_one_that_has_no_manager() {
    for thread in [true, false] {
        for case in ["done", "failed", "never spoke"] {
            let server = Server::new_test_server();
            server.remember_in(&scratch::fresh("helper-end-quiet"));
            let (manager, helper, keyboard) = seat(&server, thread);
            let closing = match case {
                // It said it was done or that it failed: its Manager was told so then, and a close after that is not an end of anything.
                "done" | "failed" => {
                    let state = if case == "done" { AgentState::Done } else { AgentState::Error };
                    server.say_test_pane(helper, state, Some("codex"), Some("said so"));
                    helper
                }
                // It never spoke: the start call of its Manager is what hears of a start that failed, and it closes the pane itself.
                _ => {
                    let silent = manager + 5;
                    let _typed = server.add_test_pane(silent, Some(manager), "zsh", None);
                    silent
                }
            };
            while keyboard.try_recv().is_ok() {}
            close(&server, closing);
            assert!(heard(&keyboard, thread).is_empty(), "thread {thread}, {case}: {:?}", heard(&keyboard, thread));
        }
    }
    // A pane with no Manager has nobody to tell, and no harm is done.
    let server = Server::new_test_server();
    let _typed = server.add_test_pane(8890, None, "claude", None);
    server.say_test_pane(8890, AgentState::Working, Some("claude"), None);
    close(&server, 8890);
}

#[test]
fn a_family_that_is_closed_together_tells_only_the_manager_that_stays() {
    for thread in [true, false] {
        let server = Server::new_test_server();
        server.remember_in(&scratch::fresh("helper-end-family"));
        let (_top, middle, keyboard) = seat(&server, thread);
        // The helper has a helper of its own, at work too: the family of the middle one goes with it.
        let leaf = middle + 1;
        let _typed = server.add_test_pane(leaf, Some(middle), "codex", None);
        server.say_test_pane(leaf, AgentState::Working, Some("codex"), None);
        for id in [middle, leaf] {
            over(&server, id);
        }
        while keyboard.try_recv().is_ok() {}
        assert_eq!(server.close_subtree(middle), vec![leaf, middle]);
        let told = heard(&keyboard, thread);
        assert_eq!(told.len(), 1, "thread {thread}: one line, for the pane that was asked to close: {told:?}");
        assert!(told[0].contains(&format!("pane {middle} (builder) was closed")), "{told:?}");
    }
}

#[test]
fn a_helper_that_its_manager_waits_for_is_heard_by_the_wait_and_one_that_wakes_it_never_is_not_told() {
    // A live `cursio wait` on the helper hears its end from the command itself.
    for thread in [true, false] {
        let server = Server::new_test_server();
        server.remember_in(&scratch::fresh("helper-end-waited"));
        let (manager, helper, keyboard) = seat(&server, thread);
        server.set_live_wait(1, manager, vec![helper]);
        close(&server, helper);
        if thread {
            let told = wakes(&keyboard);
            assert_eq!(told.len(), 1, "{told:?}");
            assert!(told[0].waited, "marked as one that the Manager's agent is not typed again: {told:?}");
        } else {
            assert!(heard(&keyboard, thread).is_empty(), "a Terminal Manager that waits is not typed a second time");
        }
    }
    // The helper's own wake mode is kept: never is never, and stuck still hears of a helper that did not finish.
    for (mode, told_at_all) in [(WakeMode::Off, false), (WakeMode::Stuck, true), (WakeMode::End, true)] {
        let server = Server::new_test_server();
        server.remember_in(&scratch::fresh("helper-end-mode"));
        let (_manager, helper, keyboard) = seat(&server, true);
        server.set_wake_mode(helper, mode).expect("a helper has a Manager");
        close(&server, helper);
        assert_eq!(!heard(&keyboard, true).is_empty(), told_at_all, "{mode:?}");
    }
}

// ---- the program ends -----------------------------------------------------------------------------------------------------------

#[test]
fn a_helper_whose_program_ends_while_it_works_is_told_with_its_exit_code() {
    for thread in [true, false] {
        for (code, words) in [
            (1, "exited with code 1 before it finished (read what it printed: cursio read"),
            (137, "exited with code 137 before it finished (read what it printed: cursio read"),
            (0, "exited with code 0 without saying it was done (read what it printed: cursio read"),
            (-1, "ended before it finished; its exit code is not known (read what it printed: cursio read"),
        ] {
            let server = Server::new_test_server();
            server.remember_in(&scratch::fresh("helper-end-exit"));
            let (_manager, helper, keyboard) = seat(&server, thread);
            exits(&server, helper, code);
            let told = heard(&keyboard, thread);
            assert_eq!(told, vec![format!("[cursio] pane {helper} (builder) {words} {helper})")], "thread {thread}, code {code}");
            assert!(!told[0].contains("finished in"), "never worded as a finish: {told:?}");
        }
    }
}

#[test]
fn a_program_that_ends_after_it_was_closed_or_after_it_was_done_says_nothing_more() {
    for thread in [true, false] {
        let server = Server::new_test_server();
        server.remember_in(&scratch::fresh("helper-end-once"));
        let (_manager, helper, keyboard) = seat(&server, thread);
        // Closed: told once, and the program that is hung up afterwards is not told a second time.
        let pane = server.pane(helper).expect("the helper");
        over(&server, helper);
        assert!(server.close_one(helper));
        assert_eq!(heard(&keyboard, thread).len(), 1, "thread {thread}");
        server.pane_exited(&pane, 143);
        assert!(heard(&keyboard, thread).is_empty(), "thread {thread}: the end of a program that was closed is not an end of its own");
    }
    // A helper that was done and whose program ends later says nothing.
    let server = Server::new_test_server();
    server.remember_in(&scratch::fresh("helper-end-done"));
    let (_manager, helper, keyboard) = seat(&server, false);
    server.say_test_pane(helper, AgentState::Done, Some("codex"), Some("all green"));
    while keyboard.try_recv().is_ok() {}
    exits(&server, helper, 0);
    assert!(heard(&keyboard, false).is_empty());
}

// ---- the agent stops and the shell is back --------------------------------------------------------------------------------------

/// The helper's agent stops at work with its shell in front again: what the watch of the panes sees, with the status gone.
fn shell_is_back(server: &Server, helper: u32) -> ends::Was {
    let pane = server.pane(helper).expect("the helper");
    let mut inner = lock(&pane.inner);
    let was = inner.at_work().expect("it was at work");
    inner.status = None;
    inner.shell_in_front_at = Some(Instant::now());
    was
}

#[test]
fn a_helper_whose_agent_stops_and_whose_shell_is_back_is_told_once_after_the_grace() {
    for thread in [true, false] {
        let server = Server::new_test_server();
        server.remember_in(&scratch::fresh("helper-end-back"));
        let (_manager, helper, keyboard) = seat(&server, thread);
        let was = shell_is_back(&server, helper);
        server.tell_shell_back_now(&server.pane(helper).expect("the helper"), was);
        assert_eq!(
            heard(&keyboard, thread),
            vec![format!(
                "[cursio] pane {helper} (builder) stopped before it finished: the agent is no longer running and its shell is back (read what it printed: cursio read {helper})"
            )],
            "thread {thread}"
        );
    }
}

#[test]
fn a_helper_that_speaks_again_or_starts_its_agent_again_in_the_grace_is_not_told() {
    let server = Server::new_test_server();
    server.remember_in(&scratch::fresh("helper-end-back-spoke"));
    let (_manager, helper, keyboard) = seat(&server, false);
    let pane = server.pane(helper).expect("the helper");
    // The word that ends its turn came in after the shell was back: that word was told as it came, and this says nothing.
    let was = shell_is_back(&server, helper);
    server.say_test_pane(helper, AgentState::Done, Some("codex"), Some("all green"));
    while keyboard.try_recv().is_ok() {}
    server.tell_shell_back_now(&pane, was);
    assert!(heard(&keyboard, false).is_empty(), "it spoke");
    // The person started the agent again in that time: the shell is no longer in front.
    server.say_test_pane(helper, AgentState::Working, Some("codex"), None);
    let was = shell_is_back(&server, helper);
    lock(&pane.inner).shell_in_front_at = None;
    server.tell_shell_back_now(&pane, was);
    assert!(heard(&keyboard, false).is_empty(), "its agent is in front again");
    // The pane was closed in that time.
    server.say_test_pane(helper, AgentState::Working, Some("codex"), None);
    let was = shell_is_back(&server, helper);
    close(&server, helper);
    while keyboard.try_recv().is_ok() {}
    server.tell_shell_back_now(&pane, was);
    assert!(heard(&keyboard, false).is_empty(), "the pane is gone");
}

// ---- the server is lost ---------------------------------------------------------------------------------------------------------

/// A server that held a Manager (session `mgr-0001`) and its helper `builder`, at work, and one that starts over the same folder: the Manager's
/// agent comes back in pane 7 and says its session. Gives the new server, the Manager's pane and its keyboard.
fn manager_back(thread: bool, helper_state: AgentState, dir: &Path) -> (Arc<Server>, Arc<Pane>, mpsc::Receiver<Vec<u8>>) {
    let first = server_in(dir);
    let _typed = first.add_test_pane(1, None, "claude", None);
    hear(&first, 1, said(AgentState::Done, "Claude Code", Some("mgr-0001"), None));
    first.set_manager(1, true).expect("marked");
    let _typed = first.add_test_pane(2, Some(1), "sh", None);
    let pane = first.pane(2).expect("the helper");
    lock(&pane.inner).name = Some("builder".into());
    first.lineage_began(&pane, 1, Some("codex resume bbbb-2222\r"));
    hear(&first, 2, said(AgentState::Working, "Codex", Some("bbbb-2222"), Some("Ran cargo test")));
    if helper_state != AgentState::Working {
        hear(&first, 2, said(helper_state, "Codex", Some("bbbb-2222"), Some("all green")));
    }
    first.lineage_flush().expect("written");
    // The server goes without a word; the one that starts next reads the file, and the person's tab is resumed in pane 7.
    let second = server_in(dir);
    let keyboard = second.add_test_pane(7, None, if thread { "cursio" } else { "claude" }, thread.then_some("claude"));
    second.pane(7).expect("the pane").manager.store(false, Ordering::Release);
    hear(&second, 7, said(AgentState::Done, "Claude Code", Some("mgr-0001"), None));
    while keyboard.try_recv().is_ok() {}
    let manager = second.pane(7).expect("the pane");
    assert!(manager.is_manager(), "the mark came back by the session");
    (second, manager, keyboard)
}

#[test]
fn a_helper_that_was_lost_at_work_is_told_once_when_its_manager_is_back_to_hear_it() {
    for thread in [true, false] {
        let dir = scratch::fresh("helper-end-lost");
        let (server, manager, keyboard) = manager_back(thread, AgentState::Working, &dir);
        server.tell_lost(&manager, Instant::now());
        assert_eq!(
            heard(&keyboard, thread),
            vec![
                "[cursio] pane 2 (builder) was lost before it finished: the server that held it stopped; its last words were \"Ran cargo test\". It is gone: the user can bring it back from the Board."
                    .to_string()
            ],
            "thread {thread}"
        );
        // Once for each worker: the next look, and the one after it, has nothing.
        server.tell_lost(&manager, Instant::now());
        assert!(heard(&keyboard, thread).is_empty(), "thread {thread}: told once");
        // And a server that starts again after this one does not tell it again either.
        server.lineage_flush().expect("written");
        let (third, third_manager, third_keyboard) = {
            let third = server_in(&dir);
            let keyboard = third.add_test_pane(9, None, "claude", None);
            third.pane(9).expect("the pane").manager.store(false, Ordering::Release);
            hear(&third, 9, said(AgentState::Done, "Claude Code", Some("mgr-0001"), None));
            while keyboard.try_recv().is_ok() {}
            let manager = third.pane(9).expect("the pane");
            (third, manager, keyboard)
        };
        third.tell_lost(&third_manager, Instant::now());
        assert!(typed(&third_keyboard).is_empty(), "thread {thread}: a later server does not tell what was told");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_helper_that_had_said_it_was_done_before_the_server_was_lost_is_not_told_as_lost() {
    let dir = scratch::fresh("helper-end-lost-done");
    let (server, manager, keyboard) = manager_back(false, AgentState::Done, &dir);
    server.tell_lost(&manager, Instant::now());
    assert!(heard(&keyboard, false).is_empty(), "it finished: its Manager was told so then");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_lost_helper_is_told_to_its_own_manager_and_to_no_other_and_not_before_the_agent_says_its_session() {
    let dir = scratch::fresh("helper-end-lost-other");
    let (server, _manager, _keyboard) = manager_back(false, AgentState::Working, &dir);
    // Another Manager in another session, in a pane of its own.
    let other = server.add_test_pane(8, None, "claude", None);
    server.pane(8).expect("the pane").manager.store(true, Ordering::Release);
    hear(&server, 8, said(AgentState::Done, "Claude Code", Some("someone-else"), None));
    while other.try_recv().is_ok() {}
    server.tell_lost(&server.pane(8).expect("the pane"), Instant::now());
    assert!(typed(&other).is_empty(), "the helper was not started by this Manager");
    // A pane that has not said its session cannot be found by it: nothing is told, and nothing is used up.
    let silent = server.add_test_pane(11, None, "claude", None);
    server.pane(11).expect("the pane").manager.store(true, Ordering::Release);
    server.tell_lost(&server.pane(11).expect("the pane"), Instant::now());
    assert!(typed(&silent).is_empty());
    assert_eq!(server.lineage_snapshot().lost_unheard(7, Some("mgr-0001")).len(), 1, "still owed to the Manager that is back");
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- a start that fails ---------------------------------------------------------------------------------------------------------

/// The Manager's own start call, for a helper whose shell said `line` and never ran its agent: what the call is told, and what the Manager is typed.
fn failed_start(thread: bool, line: &str) -> (Result<(), String>, Vec<String>) {
    let server = Server::new_test_server();
    server.remember_in(&scratch::fresh("helper-end-start"));
    let (manager, _helper, keyboard) = seat(&server, thread);
    let _dead = server.add_test_pane(manager + 2, Some(manager), "zsh", None);
    server.feed_test_pane(manager + 2, line);
    let (client_stream, server_stream) = UnixStream::pair().expect("a pair of sockets");
    let serving = server.clone();
    std::thread::spawn(move || serving.serve(server_stream));
    let mut call = Line::over(client_stream).expect("a line");
    let told = crate::control::wait_until_up_from(&mut call, Some(manager), manager + 2);
    // The command closed the dead pane: it did not come up, and what it was is no end for the Manager to be told of twice.
    assert!(server.pane(manager + 2).is_none(), "the failed start's pane is closed by the command");
    (told, heard(&keyboard, thread))
}

#[test]
fn a_helper_that_never_came_up_is_told_to_the_start_call_in_one_line_with_the_shells_words_and_to_nobody_else() {
    for thread in [true, false] {
        let (told, heard) = failed_start(thread, "zsh: command not found: nonexistent-agent\r\n");
        let told = told.expect_err("the start failed");
        assert!(told.contains("command not found") && told.contains("nonexistent-agent") && !told.contains('\n'), "{told:?}");
        assert!(heard.is_empty(), "thread {thread}: the Manager is not typed a second line for the same thing: {heard:?}");
    }
}

// ---- what is printed ----------------------------------------------------------------------------------------------------------

#[test]
fn the_endings_as_each_kind_of_manager_hears_them() {
    for thread in [true, false] {
        let kind = if thread { "Thread Manager  " } else { "Terminal Manager" };
        for ending in ["closed", "exits with 1", "agent stops", "lost"] {
            let told = match ending {
                "closed" | "exits with 1" | "agent stops" => {
                    let server = Server::new_test_server();
                    server.remember_in(&scratch::fresh("helper-end-print"));
                    let (_manager, helper, keyboard) = seat(&server, thread);
                    match ending {
                        "closed" => close(&server, helper),
                        "exits with 1" => exits(&server, helper, 1),
                        _ => {
                            let was = shell_is_back(&server, helper);
                            server.tell_shell_back_now(&server.pane(helper).expect("the helper"), was);
                        }
                    }
                    heard(&keyboard, thread)
                }
                _ => {
                    let dir = scratch::fresh("helper-end-print-lost");
                    let (server, manager, keyboard) = manager_back(thread, AgentState::Working, &dir);
                    server.tell_lost(&manager, Instant::now());
                    let _ = std::fs::remove_dir_all(&dir);
                    heard(&keyboard, thread)
                }
            };
            eprintln!("{kind} | {ending:<12} | {told:?}");
            assert_eq!(told.len(), 1, "{kind} {ending}: ONE line: {told:?}");
            assert!(!told[0].contains("finished in"), "{kind} {ending}: never worded as a finish: {told:?}");
        }
        let (told, heard) = failed_start(thread, "zsh: command not found: nonexistent-agent\r\n");
        eprintln!("{kind} | failed start | its own call: {told:?}; the Manager is typed: {heard:?}");
    }
}

#[test]
fn the_words_of_each_ending_say_the_cause_and_what_is_left_to_do() {
    use ends::{Ending, ending_note, ending_words};
    let words = |ending, last: Option<&str>| ending_words("builder", 9, ending, last);
    assert_eq!(words(Ending::Closed, None), "pane 9 (builder) was closed before it finished. It is gone: nothing more will come from it.");
    assert_eq!(
        words(Ending::Closed, Some("cargo build")),
        "pane 9 (builder) was closed before it finished; it last said it was doing: \"cargo build\". It is gone: nothing more will come from it."
    );
    assert_eq!(words(Ending::Exited(2), None), "pane 9 (builder) exited with code 2 before it finished (read what it printed: cursio read 9)");
    assert_eq!(words(Ending::Exited(0), None), "pane 9 (builder) exited with code 0 without saying it was done (read what it printed: cursio read 9)");
    assert_eq!(
        words(Ending::Exited(-1), None),
        "pane 9 (builder) ended before it finished; its exit code is not known (read what it printed: cursio read 9)"
    );
    assert_eq!(
        words(Ending::Back, Some("cargo build")),
        "pane 9 (builder) stopped before it finished: the agent is no longer running and its shell is back; it last said it was doing: \"cargo build\" (read what it printed: cursio read 9)"
    );
    assert_eq!(
        words(Ending::Lost, None),
        "pane 9 (builder) was lost before it finished: the server that held it stopped. It is gone: the user can bring it back from the Board."
    );
    // A helper with no name is `agent`, as in every other report.
    assert!(ending_words("  ", 9, Ending::Closed, None).starts_with("pane 9 (agent) was closed"));
    // The note that the Thread keeps is one short line.
    for ending in [Ending::Closed, Ending::Exited(1), Ending::Exited(0), Ending::Exited(-1), Ending::Back, Ending::Lost] {
        let note = ending_note("builder", ending);
        assert!(note.starts_with("builder ") && !note.contains('\n') && note.chars().count() < 80, "{note}");
    }
}

#[test]
fn a_helper_that_windows_ended_is_told_with_its_status_in_words_and_not_as_a_code_that_is_not_known() {
    use ends::{Ending, ending_note, ending_words};
    for (code, windows) in [(0xC000_0005_u32 as i32, "0xC0000005, access violation"), (0xC000_0135_u32 as i32, "0xC0000135, a library it needs was not found"), (0xC000_0374_u32 as i32, "0xC0000374")] {
        let (said, note) = (ending_words("builder", 9, Ending::Exited(code), None), ending_note("builder", Ending::Exited(code)));
        if cfg!(windows) {
            assert_eq!(said, format!("pane 9 (builder) ended before it finished (exit code {windows}) (read what it printed: cursio read 9)"));
            assert_eq!(note, format!("builder ended before it finished (exit code {windows})"));
        } else {
            // A system that ends no program with a status has none to say: a number that is none of a program's is not known, as it was.
            assert_eq!(said, "pane 9 (builder) ended before it finished; its exit code is not known (read what it printed: cursio read 9)");
            assert_eq!(note, "builder ended before it finished");
        }
    }
    // What a program chose is a number, on every system.
    assert_eq!(ending_words("builder", 9, Ending::Exited(3), Some("make")), "pane 9 (builder) exited with code 3 before it finished; it last said it was doing: \"make\" (read what it printed: cursio read 9)");
    assert_eq!(ending_note("builder", Ending::Exited(3)), "builder exited with code 3 before it finished");
}

#[test]
fn what_a_helper_said_is_taken_out_of_secrets_and_cut_before_it_is_told() {
    let server = Server::new_test_server();
    server.remember_in(&scratch::fresh("helper-end-secret"));
    let (_manager, helper, keyboard) = seat(&server, false);
    let secret = format!("sk-{}", "a".repeat(28));
    says(&server, helper, &format!("Read a.rs\nRan curl -H 'Authorization: {secret}' {}", "x".repeat(400)));
    close(&server, helper);
    let told = typed(&keyboard);
    assert!(told.contains("was closed before it finished; it last said it was doing: \"Ran curl"), "{told}");
    assert!(!told.contains(&secret), "{told}");
    assert!(told.contains('\u{2026}') && told.chars().count() < 400, "one line, cut: {} letters: {told}", told.chars().count());
    assert!(!told.contains('\n'), "{told}");
}
