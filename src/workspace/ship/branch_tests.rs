//! The polls of the branches: each folder has the cadence of its own, nothing is asked while the window cannot be seen, a failure backs a
//! folder off and a look from the person brings it forward, and none of this needs a clock to wait on (the time comes in as a parameter).

use super::*;
use crate::gitops::watcher::{BUSY, LONGEST, QUIET};
use crate::gitops::{Check, CheckState, Checks, Mergeable, PrState};

fn pr(states: &[CheckState]) -> Pr {
    let items = states.iter().map(|state| Check { name: "build".into(), state: *state, workflow: None, url: None }).collect();
    Pr {
        number: 13,
        state: PrState::Open,
        url: "https://example.invalid/p/13".into(),
        title: "Rename".into(),
        draft: false,
        mergeable: Mergeable::Yes,
        review: None,
        head: "feature".into(),
        base: "main".into(),
        checks: Checks::of(items),
        head_sha: String::new(),
    }
}

/// A folder that was asked at `at` and heard `said`.
fn asked(at: Instant, said: Result<Option<Pr>, gitops::Error>) -> Folder {
    let mut folder = Folder::new(Some("feature".into()));
    folder.watcher.begin(at);
    folder.watcher.record(at, &said);
    folder.pr = Some(said);
    folder
}

#[test]
fn a_folder_that_was_never_asked_is_asked_and_one_that_was_is_asked_again_when_its_time_comes() {
    let t0 = Instant::now();
    let mut fresh = Folder::new(Some("feature".into()));
    assert_eq!(fresh.step(true, t0), Step::Ask);
    let mut quiet = asked(t0, Ok(Some(pr(&[CheckState::Passed]))));
    assert_eq!(quiet.step(true, t0 + Duration::from_secs(1)), Step::Wait(QUIET - Duration::from_secs(1)));
    assert_eq!(quiet.step(true, t0 + QUIET), Step::Ask);
}

#[test]
fn each_folder_follows_its_own_pull_request_every_15_seconds_while_the_checks_run_and_every_2_minutes_otherwise() {
    let t0 = Instant::now();
    let later = t0 + Duration::from_secs(5);
    let mut running = asked(t0, Ok(Some(pr(&[CheckState::Pending, CheckState::Passed]))));
    let mut done = asked(t0, Ok(Some(pr(&[CheckState::Passed]))));
    let mut none = asked(t0, Ok(None));
    assert_eq!(running.step(true, later), Step::Wait(BUSY - Duration::from_secs(5)));
    assert_eq!(done.step(true, later), Step::Wait(QUIET - Duration::from_secs(5)));
    assert_eq!(none.step(true, later), Step::Wait(QUIET - Duration::from_secs(5)));
    // Two folders at once: one is due while the other waits, and neither moves the other's time.
    assert_eq!(running.step(true, t0 + BUSY), Step::Ask);
    assert_eq!(done.step(true, t0 + BUSY), Step::Wait(QUIET - BUSY));
    // The one that ended its checks goes slow at the look that finds them over.
    running.watcher.begin(t0 + BUSY);
    running.watcher.record(t0 + BUSY, &Ok(Some(pr(&[CheckState::Passed, CheckState::Passed]))));
    assert_eq!(running.step(true, t0 + BUSY), Step::Wait(QUIET));
}

#[test]
fn nothing_is_asked_while_the_window_cannot_be_seen_and_what_was_due_is_asked_when_it_can() {
    let t0 = Instant::now();
    let mut folder = asked(t0, Ok(Some(pr(&[CheckState::Pending]))));
    assert_eq!(folder.step(false, t0 + Duration::from_secs(60)), Step::Nothing);
    assert_eq!(folder.step(false, t0 + Duration::from_secs(3600)), Step::Nothing, "however long it was hidden");
    assert_eq!(folder.step(true, t0 + Duration::from_secs(3600)), Step::Ask);
    // A folder that was never asked is not asked in a hidden window either.
    let mut fresh = Folder::new(None);
    assert_eq!(fresh.step(false, t0), Step::Nothing);
}

#[test]
fn a_failure_backs_the_folder_off_longer_each_time_and_one_that_waiting_cannot_mend_goes_to_the_longest_wait() {
    let t0 = Instant::now();
    let slow = Duration::from_secs(1);
    let mut folder = asked(t0, Err(gitops::Error::Offline { output: "down".into() }));
    assert_eq!(folder.step(true, t0 + slow), Step::Wait(QUIET * 2 - slow), "one failure: twice the quiet wait");
    folder.watcher.begin(t0 + QUIET * 2);
    folder.watcher.record(t0 + QUIET * 2, &Err(gitops::Error::Offline { output: "down".into() }));
    assert_eq!(folder.step(true, t0 + QUIET * 2 + slow), Step::Wait(QUIET * 4 - slow), "two failures: four times");
    // No `gh`, no login, no remote: a person has to do something, so it is not tried over and over.
    for error in [gitops::Error::GhMissing, gitops::Error::GhNotSignedIn, gitops::Error::NoGithubRemote] {
        let mut lasting = asked(t0, Err(error));
        assert_eq!(lasting.step(true, t0 + slow), Step::Wait(LONGEST - slow));
    }
    // And one answer that works puts it right again.
    folder.watcher.begin(t0 + QUIET * 6);
    folder.watcher.record(t0 + QUIET * 6, &Ok(None));
    assert_eq!(folder.step(true, t0 + QUIET * 6 + slow), Step::Wait(QUIET - slow));
}

#[test]
fn a_look_from_the_person_brings_the_next_ask_forward_but_never_closer_than_15_seconds_to_the_last() {
    let t0 = Instant::now();
    let mut folder = asked(t0, Ok(Some(pr(&[CheckState::Passed]))));
    folder.watcher.nudge();
    assert_eq!(folder.step(true, t0 + Duration::from_secs(2)), Step::Wait(BUSY - Duration::from_secs(2)));
    assert_eq!(folder.step(true, t0 + BUSY), Step::Ask);
    // Asking over and over changes nothing.
    for _ in 0..5 {
        folder.watcher.nudge();
    }
    assert_eq!(folder.step(true, t0 + Duration::from_secs(3)), Step::Wait(BUSY - Duration::from_secs(3)));
}

#[test]
fn a_look_that_is_out_is_not_asked_again_and_the_commits_the_probe_was_made_for_are_the_rows_of_the_graph() {
    // The key of the probe is the rows, newest first: the same rows are the same merge.
    let graph = |oids: &[&str]| -> Graph {
        let rows: Vec<serde_json::Value> = oids
            .iter()
            .map(|oid| serde_json::json!({ "oid": oid, "short": oid, "subject": "x", "author": "a", "time": 0, "lane": "branch", "parents": [], "refs": [] }))
            .collect();
        serde_json::from_value(serde_json::json!({ "base": "main", "branch": "feature", "rows": rows, "earlier": 0 })).unwrap()
    };
    assert_eq!(key_of(&graph(&["a", "b"])), key_of(&graph(&["a", "b"])));
    assert_ne!(key_of(&graph(&["a", "b"])), key_of(&graph(&["c", "a", "b"])), "a new commit is a merge to probe again");
    assert!(key_of(&graph(&[])).is_empty());
}

#[test]
fn what_the_cli_printed_is_read_as_a_graph_and_a_probe_and_what_it_could_not_say_is_an_error_not_a_blank() {
    let said = serde_json::json!({ "ok": true, "graph": { "base": "main", "branch": "feature", "rows": [], "earlier": 0 } });
    assert_eq!(graph_of(Ok(said)).unwrap().base, "main");
    let said = serde_json::json!({ "ok": true, "probe": { "state": "clean", "base": "main" } });
    assert_eq!(probe_of(Ok(said)).unwrap(), Probe::Clean { base: "main".into() });
    assert!(matches!(graph_of(Ok(serde_json::json!({ "ok": true }))), Err(gitops::Error::Failed { .. })));
    assert!(matches!(probe_of(Ok(serde_json::json!({ "ok": true, "probe": 3 }))), Err(gitops::Error::Failed { .. })));
    assert!(matches!(graph_of(Err(gitops::Error::NotARepo)), Err(gitops::Error::NotARepo)));
}

#[test]
fn the_words_of_the_two_new_asks_are_the_cli_words_and_a_base_that_begins_with_a_dash_is_never_a_flag() {
    assert_eq!(Do::Graph { base: None }.words(), ["graph"]);
    assert_eq!(Do::Graph { base: Some("main".into()) }.words(), ["graph", "--base", "main"]);
    assert_eq!(Do::Probe { base: "main".into() }.words(), ["probe", "--base", "main"]);
    assert_eq!(Do::Probe { base: "-x".into() }.words(), ["probe", "--base=-x"]);
}

#[test]
fn a_folder_made_after_the_panels_poll_takes_what_that_poll_heard_and_is_still_asked_for_its_graph_at_once() {
    let t0 = Instant::now();
    let heard: Result<Option<Pr>, gitops::Error> = Ok(Some(pr(&[CheckState::Failed])));
    let mut folder = Folder::new(Some("feature".into()));
    // Before the mend the pull request of a folder that no Thread wants arrived at the panel's next look, up to two minutes after the Branch
    // scope was chosen, and the view of a Task with no Thread stood empty until then.
    assert!(folder.seed(&heard, t0));
    assert_eq!(folder.pr, Some(heard.clone()));
    // Only the pull request is taken: the folder was never asked, so the graph and the probe are asked now.
    assert_eq!(folder.step(true, t0), Step::Ask);
    // What a folder heard for itself is newer than the poll's last word and is never replaced by it.
    let newer: Result<Option<Pr>, gitops::Error> = Ok(Some(pr(&[CheckState::Passed])));
    folder.pr = Some(newer.clone());
    assert!(!folder.seed(&heard, t0));
    assert_eq!(folder.pr, Some(newer));
}
