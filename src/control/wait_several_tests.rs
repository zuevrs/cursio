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

// ---- what the polls of a wait cost the server (b4278) -----------------------------------------------------------------------------------------

use super::wait_pace::{POLL_SLOW, Pace, QUIET_FOR};

/// A helper row as the server tells it: the pane and its state.
fn row(pane: u32, state: AgentState) -> PaneExplain {
    PaneExplain { pane, state: Some(state), ..PaneExplain::default() }
}

/// How many looks a wait makes in the `window` seconds that begin `from` seconds after it began, while what its panes say stands still, by the pace it keeps and a clock that the test
/// moves by hand: no sleep.
fn looks_between(from: u64, window: u64, targets: &[u32], explained: &[PaneExplain]) -> u64 {
    let began = Instant::now();
    let mut pace = Pace::new(began);
    let (mut at, mut looks) = (Duration::ZERO, 0);
    while at < Duration::from_secs(from + window) {
        if at >= Duration::from_secs(from) {
            looks += 1;
        }
        at += pace.after(began + at, targets, explained);
    }
    looks
}

#[test]
fn a_wait_looks_four_times_a_second_while_its_panes_change_and_once_a_second_after_ten_quiet_seconds() {
    let steady = [row(2, AgentState::Working), row(3, AgentState::Working)];
    assert_eq!(looks_between(0, 1, &[2, 3], &steady), 4, "the first second: a look every quarter of a second");
    assert_eq!(looks_between(9, 1, &[2, 3], &steady), 4, "and so up to the tenth second");
    assert_eq!(looks_between(11, 1, &[2, 3], &steady), 1, "after ten quiet seconds: one look a second");
    assert_eq!(looks_between(600, 10, &[2, 3], &steady), 10, "and so for as long as it waits");
}

#[test]
fn what_a_pane_says_puts_the_quick_pace_back_and_the_figures_that_only_grow_do_not() {
    let began = Instant::now();
    let at = |seconds: u64| began + Duration::from_secs(seconds);
    let mut pace = Pace::new(began);
    let mut rows = [row(2, AgentState::Working), row(3, AgentState::Working), row(9, AgentState::Working)];
    for second in 0..15 {
        // How long the pane has been silent, how old its last hook is, which hook it was and which programs it runs move with every look: that is the pane at work and says nothing new.
        rows[0].silence_secs = second as f64;
        rows[0].last_hook_age_secs = Some(second as f64);
        rows[0].last_hook_event = Some(format!("PreToolUse {second}"));
        rows[0].child_pids = vec![100 + second as u32];
        pace.after(at(second), &[2, 3], &rows);
    }
    assert_eq!(pace.after(at(15), &[2, 3], &rows), POLL_SLOW, "a silence that grows and programs that come and go are not a change");
    // A pane that the wait is not on says something: not its business.
    rows[2].state = Some(AgentState::Waiting);
    assert_eq!(pace.after(at(16), &[2, 3], &rows), POLL_SLOW);
    // One it is on does: the quick pace is back at once, and stays for ten seconds from that moment.
    rows[1].state = Some(AgentState::Waiting);
    assert_eq!(pace.after(at(17), &[2, 3], &rows), POLL);
    assert_eq!(pace.after(at(17) + QUIET_FOR - Duration::from_millis(1), &[2, 3], &rows), POLL);
    assert_eq!(pace.after(at(17) + QUIET_FOR, &[2, 3], &rows), POLL_SLOW);
    // The words of a pane, an ask it holds and a prompt on its screen are what it says.
    rows[0].message = Some("Allow bash?".to_string());
    assert_eq!(pace.after(at(30), &[2, 3], &rows), POLL);
    rows[0].active_ask = Some("Allow bash?".to_string());
    assert_eq!(pace.after(at(31), &[2, 3], &rows), POLL);
    rows[0].screen_prompt_match = Some("(y/n)".to_string());
    assert_eq!(pace.after(at(32), &[2, 3], &rows), POLL);
    // A pane that is gone from the answer is a change too.
    assert_eq!(pace.after(at(40), &[2, 3], &rows[..1]), POLL, "pane 3 is no longer there to be looked at");
}

/// The measurement of b4278: a server of 31 panes (a Manager, its three helpers and 27 shells) and what one poll of a wait costs it, in panes looked into (`Server::explained_so_far`: each
/// is a lock of the pane, two copies of its screen and a walk of its processes).
#[test]
fn a_poll_on_three_helpers_of_thirty_one_panes_looks_into_the_three_and_keeps_the_wait_alive() {
    let (server, mut line, mut kept) = manager_with(&[2, 3, 4]);
    for id in 10..37 {
        kept.push(server.add_test_pane(id, None, "zsh", None));
    }
    let cost = |line: &mut Line, single: Option<u32>, caller: Option<u32>, on: Vec<u32>| {
        let before = server.explained_so_far();
        let rows = fetch_explained_waiting(line, single, caller, on).expect("the server explains");
        (server.explained_so_far() - before, rows)
    };
    // What every poll of a wait on several panes cost before: no one pane was named, so the whole server was looked into.
    let (whole, rows) = cost(&mut line, None, None, Vec::new());
    assert_eq!((whole, rows.len()), (31, 31));
    // What it costs now, and what a wait on one pane always cost.
    let (several, rows) = cost(&mut line, None, Some(1), vec![2, 3, 4]);
    assert_eq!(several, 3, "the poll of a wait on three helpers looks into the three");
    assert_eq!(rows.iter().map(|row| row.pane).collect::<Vec<_>>(), [2, 3, 4], "and answers for them, in the order of the panes");
    // The note that the call is alive is kept by the same poll, for each of the three.
    assert!([2, 3, 4].into_iter().all(|helper| server.is_waiting_on(1, helper)), "the wait is registered for the three");
    // A wait that is run in a plain terminal, from no pane, looks at the same three and registers nothing.
    let (outside, rows) = cost(&mut line, None, None, vec![2, 3, 4]);
    assert_eq!((outside, rows.len()), (3, 3));
    let (alone, _) = cost(&mut line, Some(2), Some(1), vec![2]);
    assert_eq!(alone, 1);
    // A target that is not there is no error and no row, as it was none of the whole list's.
    let (some, rows) = cost(&mut line, None, Some(1), vec![2, 999, 4]);
    assert_eq!((some, rows.iter().map(|row| row.pane).collect::<Vec<_>>()), (2, vec![2, 4]));

    // One second of looks of the three waits of a Manager (three helpers each, the panes standing still) by the pace of the wait, in panes looked into.
    let steady: Vec<PaneExplain> = [2, 3, 4].into_iter().map(|id| row(id, AgentState::Working)).collect();
    let (quick, slow) = (looks_between(0, 1, &[2, 3, 4], &steady), looks_between(60, 1, &[2, 3, 4], &steady));
    let (before, now_quick, now_slow) = (3 * quick * whole, 3 * quick * several, 3 * slow * several);
    eprintln!("b4278: three waits on three helpers of {whole} panes cost {before} panes looked into a second before; now {now_quick} a second while the panes change and {now_slow} a second after ten quiet seconds");
    assert_eq!((before, now_quick, now_slow), (372, 36, 9));
}
