//! Keys that a document left out when a value had nothing to say (check 3 of the audit). The runs of `account`, `git` and `schedule history` over
//! different data found keys that came and went with the data (`exhausted_at`, a file's `worktree` and `untracked`, a run's `finished` and
//! `note`); each is said now, `null` or `false` for nothing, and a document that was written before still reads.

use super::shapes_tests::conforms;
use crate::accounts::{ProfileInfo, QuotaStatus};
use crate::gitops::File;
use crate::runs::{Run, Seat, Status};
use serde_json::{Value, json};

macro_rules! shape {
    ($name:literal) => {
        serde_json::from_str::<Value>(include_str!(concat!("shapes/", $name, ".json"))).expect($name)
    };
}

/// The documents against the shape file of their command: the same keys whatever the data.
fn holds(name: &str, shape: &Value, documents: &[Value]) {
    for document in documents {
        let faults = conforms(shape, document);
        assert!(faults.is_empty(), "cursio {name} --json against shapes/{name}.json: {faults:#?}\nthe document: {document:#}");
    }
}

fn keys(value: &Value) -> Vec<String> {
    let mut found: Vec<String> = value.as_object().expect("an object").keys().cloned().collect();
    found.sort();
    found
}

fn profile() -> ProfileInfo {
    ProfileInfo {
        product: "claude".into(),
        agent: "Claude Code".into(),
        profile: "work".into(),
        active: true,
        dir: "/tmp/work-profile".into(),
        env_var: "CLAUDE_CONFIG_DIR".into(),
        status: QuotaStatus::Ok,
        five_hour_pct: None,
        seven_day_pct: None,
        exhausted_at: None,
    }
}

#[test]
fn a_profile_says_every_key_whether_or_not_it_has_a_limit_to_report() {
    let bare = serde_json::to_value(profile()).unwrap();
    let full = serde_json::to_value(ProfileInfo { five_hour_pct: Some(40), seven_day_pct: Some(10), exhausted_at: Some(99), ..profile() }).unwrap();
    assert_eq!(keys(&bare), keys(&full));
    for key in ["five_hour_pct", "seven_day_pct", "exhausted_at"] {
        assert_eq!(bare.get(key), Some(&Value::Null), "{key}");
    }
    holds("account-list", &shape!("account-list"), &[json!([bare, full])]);
    holds("account-status", &shape!("account-status"), &[json!({ "profiles": [bare, full], "next_available": null })]);
}

#[test]
fn a_profile_written_before_the_keys_were_always_said_still_reads() {
    let before = json!({ "product": "claude", "agent": "Claude Code", "profile": "work", "active": false, "dir": "/tmp/p", "env_var": "X", "status": "ok" });
    let read: ProfileInfo = serde_json::from_value(before).unwrap();
    assert_eq!((read.five_hour_pct, read.seven_day_pct, read.exhausted_at), (None, None, None));
    let now: ProfileInfo = serde_json::from_value(serde_json::to_value(profile()).unwrap()).unwrap();
    assert_eq!(now, profile());
}

#[test]
fn a_changed_file_says_every_key_whether_it_is_staged_new_renamed_or_in_conflict() {
    let bare = serde_json::to_value(File { path: "a.txt".into(), ..File::default() }).unwrap();
    let new = serde_json::to_value(File { path: "b.txt".into(), untracked: true, ..File::default() }).unwrap();
    assert_eq!(keys(&bare), vec!["conflict", "from", "index", "path", "untracked", "worktree"]);
    assert_eq!(keys(&bare), keys(&new));
    assert_eq!(bare["untracked"], json!(false));
    holds("git-status", &shape!("git-status")["status"]["files"], &[json!([bare, new])]);
    // What a server of the older build said (no key for what was not there) is still read.
    let before: File = serde_json::from_value(json!({ "path": "c.txt", "untracked": true })).unwrap();
    assert_eq!((before.path.as_str(), before.untracked, before.index, before.worktree), ("c.txt", true, None, None));
}

#[test]
fn a_run_in_the_history_says_every_key_whether_it_ended_had_a_note_or_started_a_pane() {
    let running = Run { id: 1, schedule: "nightly".into(), started: 100, finished: None, status: Status::Running, why: "manual".into(), seats: vec![], note: None, read: false, finding: None, spent: None };
    let ended = Run {
        id: 2,
        finished: Some(160),
        status: Status::Done,
        seats: vec![Seat { pane: 7, name: "a".into(), machine: None, watch: true }, Seat { pane: 8, name: "b".into(), machine: Some("box".into()), watch: false }],
        note: Some("fine".into()),
        ..running.clone()
    };
    let (open, over) = (crate::schedule_cmd::run_json(&running), crate::schedule_cmd::run_json(&ended));
    assert_eq!(keys(&open), vec!["finished", "id", "note", "read", "schedule", "seats", "started", "status", "why"]);
    assert_eq!(keys(&open), keys(&over));
    assert_eq!((open["finished"].clone(), open["note"].clone(), open["seats"].clone()), (Value::Null, Value::Null, json!([])));
    // A seat that is on this computer has the key for the other one too.
    let seats = over["seats"].as_array().unwrap();
    assert_eq!(keys(&seats[0]), keys(&seats[1]));
    assert_eq!((seats[0]["machine"].clone(), seats[1]["machine"].clone()), (Value::Null, json!("box")));
    holds("schedule-history", &shape!("schedule-history"), &[json!([open, over])]);
    // The file of runs itself is not changed by it.
    assert!(!serde_json::to_string(&running).unwrap().contains("finished"));
}

#[test]
fn a_branch_cleanup_says_every_key_whether_it_deleted_kept_or_left_something_alone() {
    use crate::gitops::branches::{Cleaned, LeftAlone, Why};
    let nothing = serde_json::to_value(Cleaned::default()).unwrap();
    assert_eq!(keys(&nothing), vec!["batch", "deleted", "dry_run", "kept", "left_alone", "would_delete"]);
    assert_eq!((nothing["batch"].clone(), nothing["kept"].clone(), nothing["left_alone"].clone()), (Value::Null, json!([]), json!([])));
    let alone = LeftAlone { name: "wt".into(), why: Why::Worktree, path: Some("/work/wt".into()) };
    let plain = LeftAlone { name: "main".into(), why: Why::Default, path: None };
    let some = serde_json::to_value(Cleaned { dry_run: true, left_alone: vec![alone.clone(), plain.clone()], ..Cleaned::default() }).unwrap();
    assert_eq!(keys(&some), keys(&nothing));
    assert_eq!(keys(&serde_json::to_value(&alone).unwrap()), keys(&serde_json::to_value(&plain).unwrap()));
    holds("git-branches-delete", &shape!("git-branches-delete")["cleaned"], &[nothing, some]);
    // A document of the older build, which left what was empty out, is still read.
    let before: Cleaned = serde_json::from_value(json!({ "dry_run": true, "left_alone": [{ "name": "main", "why": "default" }] })).unwrap();
    assert_eq!((before.left_alone, before.kept.len(), before.batch), (vec![plain], 0, None));
}

