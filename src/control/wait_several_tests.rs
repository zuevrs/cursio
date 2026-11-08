//! `cursio wait` and the tool `pane_wait` for SEVERAL helpers (fix209, item 2), the way a Manager makes the call: one wait for all of them or for any
//! one, read through a real line to a real (test) server whose panes are stand-ins that say their state. The pure parts (`evaluate_wait_panes`,
//! `wait_match_text`) are pinned beside `control_orch_answers_tests.rs` with hand-made rows; these tests send the rows through the server's own
//! `explain`, so the word that a helper's state is told in and the word that the wait reads it by cannot drift apart.

use super::*;
use crate::server::Server;
use crate::os_socket::Stream as UnixStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;

/// What a wait with no `--state` waits for: the helper is done, needs the person, ended, or went quiet.
const SETTLED: [WaitState; 4] = [WaitState::Idle, WaitState::Blocked, WaitState::Exited, WaitState::Stalled];

/// A Manager (pane 1) with a helper under it for each number of `helpers`, each at work, and a line to the server as a Manager's tool has it. The
/// receivers are what the panes would have been typed to with: they stay alive as long as the test does.
fn manager_with(helpers: &[u32]) -> (Arc<Server>, Line, Vec<Receiver<Vec<u8>>>) {
    let server = Server::new_test_server();
    let mut kept = vec![server.add_test_pane(1, None, "cursio", Some("omp"))];
    server.say_test_pane(1, AgentState::Working, Some("omp"), None);
    for &id in helpers {
        kept.push(server.add_test_pane(id, Some(1), "codex", None));
        server.say_test_pane(id, AgentState::Working, Some("codex"), None);
    }
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let serving = server.clone();
    std::thread::spawn(move || serving.serve(server_stream));
    (server, Line::over(client_stream).unwrap(), kept)
}

/// The helpers say what they say, one after the other, `after` each pause: `(pane, state, words)`.
fn helpers_say(server: &Arc<Server>, says: Vec<(u64, u32, AgentState, &'static str)>) -> std::thread::JoinHandle<()> {
    let server = server.clone();
    std::thread::spawn(move || {
        let mut gone = 0;
        for (at_ms, pane, state, words) in says {
            std::thread::sleep(Duration::from_millis(at_ms.saturating_sub(gone)));
            gone = at_ms;
            server.say_test_pane(pane, state, Some("codex"), Some(words));
        }
    })
}

fn explained_now(line: &mut Line, targets: &[u32]) -> Vec<PaneExplain> {
    fetch_explained_waiting(line, None, Some(1), targets.to_vec()).expect("the server explains its panes")
}

#[test]
fn one_wait_for_three_helpers_returns_when_the_last_is_settled_and_says_what_became_of_each() {
    let (server, mut line, _panes) = manager_with(&[2, 3, 4]);
    let last_said = Arc::new(AtomicBool::new(false));
    let flag = last_said.clone();
    let talking = {
        let server = server.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(60));
            server.say_test_pane(2, AgentState::Done, Some("codex"), Some("wrote the docs"));
            std::thread::sleep(Duration::from_millis(80));
            server.say_test_pane(3, AgentState::Waiting, Some("codex"), Some("Allow bash?"));
            std::thread::sleep(Duration::from_millis(120));
            flag.store(true, Ordering::SeqCst);
            server.say_test_pane(4, AgentState::Done, Some("codex"), Some("tests are green"));
        })
    };
    let code = wait_rich_from(&mut line, Some(1), &[2, 3, 4], &SETTLED, false, Some(Duration::from_secs(10)), false).unwrap();
    assert!(last_said.load(Ordering::SeqCst), "the wait for all of them did not end while the last helper still worked");
    talking.join().unwrap();
    assert_eq!(code, EXIT_BLOCKED, "the most actionable of the three is the one that needs the person");

    // What it prints: one line for each pane, in the order that they were named, the words of each as it said them.
    let explained = explained_now(&mut line, &[2, 3, 4]);
    let third = explained.iter().find(|row| row.pane == 3);
    assert_eq!(
        wait_match_text(&[2, 3, 4], 3, WaitState::Blocked, third, &explained, DEFAULT_STALLED_AFTER_SECS),
        "pane 2 idle: wrote the docs\npane 3 blocked: Allow bash?\npane 4 idle: tests are green"
    );
    // And as JSON: the same three, as `states`.
    let body = wait_match_json(&[2, 3, 4], &explained, DEFAULT_STALLED_AFTER_SECS, (3, WaitState::Blocked), third);
    let states: Vec<(u64, &str)> = body["states"].as_array().unwrap().iter().map(|row| (row["pane"].as_u64().unwrap(), row["state"].as_str().unwrap())).collect();
    assert_eq!(states, [(2, "idle"), (3, "blocked"), (4, "idle")]);
    assert_eq!((body["pane"].as_u64(), body["exit_code"].as_i64(), body["timed_out"].as_bool()), (Some(3), Some(2), Some(false)));
}

#[test]
fn a_wait_for_any_of_three_helpers_returns_at_the_first_that_is_settled_while_the_others_still_work() {
    let (server, mut line, _panes) = manager_with(&[2, 3, 4]);
    // Only the second helper ever says it is done: a wait that wanted all of them would run out of its ten seconds.
    let talking = helpers_say(&server, vec![(60, 3, AgentState::Done, "found it")]);
    let started = Instant::now();
    let code = wait_rich_from(&mut line, Some(1), &[2, 3, 4], &SETTLED, true, Some(Duration::from_secs(10)), false).unwrap();
    talking.join().unwrap();
    assert_eq!(code, EXIT_IDLE, "it came back with the helper that was done, not with the time that ran out");
    // Under the ten seconds that the call was given, whatever the slack of the machine that runs this (`slack_below`).
    assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(5), Duration::from_secs(10)), "{:?}", started.elapsed());

    let explained = explained_now(&mut line, &[2, 3, 4]);
    let second = explained.iter().find(|row| row.pane == 3);
    assert_eq!(
        wait_match_text(&[2, 3, 4], 3, WaitState::Idle, second, &explained, DEFAULT_STALLED_AFTER_SECS),
        "pane 2 working\npane 3 idle: found it\npane 4 working",
        "the others are told as they are: still at work"
    );
}

#[test]
fn a_helper_that_asks_ends_a_wait_for_any_with_the_code_of_a_question() {
    let (server, mut line, _panes) = manager_with(&[2, 3]);
    let talking = helpers_say(&server, vec![(60, 2, AgentState::Waiting, "Allow rm -rf build?")]);
    let code = wait_rich_from(&mut line, Some(1), &[2, 3], &SETTLED, true, Some(Duration::from_secs(10)), false).unwrap();
    talking.join().unwrap();
    assert_eq!(code, EXIT_BLOCKED, "a question is a thing to come back for: exit 2, as for one helper");
}

#[test]
fn a_wait_that_runs_out_of_time_says_what_each_helper_is_doing_and_never_that_all_are_done() {
    let (server, mut line, _panes) = manager_with(&[2, 3, 4]);
    server.say_test_pane(2, AgentState::Done, Some("codex"), Some("wrote the docs"));
    // Two of the three still work, so the wait for all of them has nothing to say but the time.
    let code = wait_rich_from(&mut line, Some(1), &[2, 3, 4], &SETTLED, false, Some(Duration::from_millis(400)), false).unwrap();
    assert_eq!(code, EXIT_TIMEOUT);
    let explained = explained_now(&mut line, &[2, 3, 4]);
    assert_eq!(
        wait_timeout_text(&[2, 3, 4], &explained, DEFAULT_STALLED_AFTER_SECS),
        "cursio: not in time:\npane 2 idle: wrote the docs\npane 3 working\npane 4 working"
    );
    let body = wait_timeout_json(&[2, 3, 4], &explained, DEFAULT_STALLED_AFTER_SECS);
    let states: Vec<&str> = body["states"].as_array().unwrap().iter().map(|row| row["state"].as_str().unwrap()).collect();
    assert_eq!((states, body["timed_out"].as_bool(), body["exit_code"].as_i64()), (vec!["idle", "working", "working"], Some(true), Some(124)));
}
