//! The line that the history saves for a run is what releases and programs share: an older Cursio reads what a newer one wrote and the reverse, `schedule history --json` is made from it, and a person may read
//! it. The names of its keys, the word of each status, what a line leaves out when a run has nothing to say there, and what started a run (a clock, a file, an agent, GitHub) are what these tests hold. A
//! deliberate change of the format is a change of these, with a line for the releases before it.

use super::*;

fn run(id: u64, status: Status, why: &str) -> Run {
    Run {
        id,
        schedule: "nightly".to_string(),
        started: 1_760_000_000,
        finished: status.over().then_some(1_760_000_030),
        status,
        why: why.to_string(),
        seats: Vec::new(),
        note: None,
        read: false,
        finding: None,
        spent: None,
    }
}

fn file(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(&format!("runs-saved-{name}")).join("history.jsonl")
}

/// The word that a status is saved as. No `_` arm: a status that is added is an error here until it has its word, and a word that is changed is a change of every file that was saved before it.
fn saved_word(status: Status) -> &'static str {
    match status {
        Status::Running => "running",
        Status::NeedsYou => "needs_you",
        Status::Done => "done",
        Status::Failed => "failed",
        Status::TimedOut => "timed_out",
        Status::Skipped => "skipped",
        Status::Quiet => "quiet",
    }
}

const EVERY_STATUS: [Status; 7] = [Status::Running, Status::NeedsYou, Status::Done, Status::Failed, Status::TimedOut, Status::Skipped, Status::Quiet];

#[test]
fn every_status_is_saved_as_its_own_word_and_a_line_with_that_word_is_read_as_that_status() {
    for status in EVERY_STATUS {
        let word = saved_word(status);
        let saved = serde_json::to_string(&run(1, status, "schedule")).unwrap();
        assert!(saved.contains(&format!("\"status\":\"{word}\"")), "{saved}");
        let said = format!("{{\"id\":1,\"schedule\":\"x\",\"started\":1760000000,\"status\":\"{word}\",\"why\":\"schedule\"}}");
        let read = runs_in(said.as_bytes());
        assert_eq!(read.len(), 1, "{said}");
        assert_eq!(read[0].status, status, "{said}");
    }
}

#[test]
fn a_line_that_an_older_release_wrote_with_fewer_keys_is_read_and_so_is_one_with_more() {
    let old = r#"{"id":4,"schedule":"nightly","started":1760000000,"status":"done","why":"schedule"}"#;
    let plain = Run {
        id: 4,
        schedule: "nightly".to_string(),
        started: 1_760_000_000,
        finished: None,
        status: Status::Done,
        why: "schedule".to_string(),
        seats: Vec::new(),
        note: None,
        read: false,
        finding: None,
        spent: None,
    };
    assert_eq!(runs_in(old.as_bytes()), vec![plain], "a run with none of the keys that are left out when empty");
    let seated = r#"{"id":5,"schedule":"x","started":1760000000,"status":"running","why":"manual","seats":[{"pane":7,"name":"x-5/run"}]}"#;
    let read = runs_in(seated.as_bytes());
    assert_eq!(read[0].seats, vec![Seat { pane: 7, name: "x-5/run".to_string(), machine: None, watch: true }], "a seat is one that the run waits for unless it says not");
    let newer = r#"{"id":6,"schedule":"x","started":1760000000,"status":"done","why":"schedule","later_key":{"a":[1,2]},"seats":[{"pane":7,"name":"x-6/run","later_key":true}]}"#;
    let read = runs_in(newer.as_bytes());
    assert_eq!((read.len(), read[0].id, read[0].seats.len()), (1, 6, 1), "a key that this release does not know is passed over, and the line is not");
}

#[test]
fn a_run_is_saved_with_only_the_keys_it_has_and_the_command_line_says_all_of_them() {
    let plain = run(1, Status::Running, "schedule");
    assert_eq!(serde_json::to_string(&plain).unwrap(), r#"{"id":1,"schedule":"nightly","started":1760000000,"status":"running","why":"schedule","read":false}"#);
    let mut full = run(2, Status::NeedsYou, "github pr_opened #12");
    full.finished = Some(1_760_000_030);
    full.seats = vec![Seat { pane: 9, name: "nightly-2/run".to_string(), machine: Some("devbox".to_string()), watch: false }];
    full.note = Some("which one?".to_string());
    full.read = true;
    assert_eq!(
        serde_json::to_string(&full).unwrap(),
        r#"{"id":2,"schedule":"nightly","started":1760000000,"finished":1760000030,"status":"needs_you","why":"github pr_opened #12","seats":[{"pane":9,"name":"nightly-2/run","machine":"devbox","watch":false}],"note":"which one?","read":true}"#
    );
    // The command line gives every run the same keys, and the file is as it was.
    let said = crate::schedule_cmd::run_json(&plain);
    for key in ["finished", "note"] {
        assert!(said[key].is_null(), "{key}: {said}");
    }
    assert_eq!(said["seats"], serde_json::json!([]));
    assert_eq!(crate::schedule_cmd::run_json(&full)["seats"][0]["machine"], "devbox");
    let seat_without_machine = Run { seats: vec![Seat { pane: 3, name: "a-1/run".to_string(), machine: None, watch: true }], ..plain.clone() };
    assert!(crate::schedule_cmd::run_json(&seat_without_machine)["seats"][0]["machine"].is_null());
    let path = file("keys");
    record(&path, &plain).unwrap();
    let line = std::fs::read_to_string(&path).unwrap();
    assert!(!line.contains("finished") && !line.contains("note") && !line.contains("seats"), "{line}");
}

#[test]
fn a_run_that_something_started_is_saved_and_read_back_with_what_started_it() {
    let path = file("why");
    let whys = ["schedule", "catch-up", "manual", "file_changed", "agent_done", "agent_failed", "github", "github pr_opened #12", "github review_requested #7", "github checks_failed #3"];
    let mut runs: Vec<Run> = whys.iter().enumerate().map(|(at, why)| run(at as u64 + 1, Status::Done, why)).collect();
    // The line that the guard writes when it switches an Automation off starts nothing and is read when it is written.
    let mut guard = run(whys.len() as u64 + 1, Status::Skipped, GUARD);
    guard.note = Some("switched off after 3 failures in a row".to_string());
    runs.push(guard);
    for one in &runs {
        record(&path, one).unwrap();
    }
    let history = load(&path);
    assert_eq!(history, runs);
    assert_eq!(history.iter().map(|run| run.why.as_str()).collect::<Vec<_>>(), [&whys[..], &[GUARD]].concat());
    assert_eq!(guarded(&history, "nightly").map(|run| run.id), Some(whys.len() as u64 + 1));
    assert_eq!(last_run(&history, "nightly").map(|run| run.id), Some(whys.len() as u64), "the guard's line is no run");
}
