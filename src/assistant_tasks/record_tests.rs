//! The id of a task, the row that is kept of it, and what a yes is bound to.

use super::evidence::WorktreeId;
use super::fixtures::{draft, empty_book, someone};
use super::id::OperationId;
use super::limits::Limits;
use super::record::{Access, Basis, Caller, Delivery, Executor, Operation};
use crate::assistants::id::ProjectId;
use serde_json::{Value, json};
use std::path::Path;

#[test]
fn an_id_is_the_word_and_thirty_two_hexadecimal_digits_and_nothing_else_is_one() {
    let id = OperationId::fresh(|_| false).unwrap();
    assert!(id.as_str().starts_with("task-") && id.as_str().len() == "task-".len() + 32, "{id}");
    assert_eq!(OperationId::parse(id.as_str()), Some(id.clone()));
    for not in ["", "task-", "task-ABCDEF0123456789abcdef0123456789", "task-0123456789abcdef0123456789abcde", "asst-0123456789abcdef0123456789abcdef", "task-0123456789abcdef0123456789abcdeg"] {
        assert_eq!(OperationId::parse(not), None, "{not}");
        assert!(serde_json::from_value::<OperationId>(json!(not)).is_err(), "{not}");
    }
    assert_eq!(serde_json::to_value(&id).unwrap(), json!(id.as_str()), "it is a plain string in the file");
}

#[test]
fn ids_are_different_every_time_and_one_that_is_taken_is_never_given_again() {
    let first = OperationId::fresh(|_| false).unwrap();
    let ids: Vec<OperationId> = (0..64).map(|_| OperationId::fresh(|_| false).unwrap()).collect();
    for (at, one) in ids.iter().enumerate() {
        assert!(!ids[..at].contains(one) && *one != first);
    }
    assert!(OperationId::fresh(|_| true).is_none(), "a generator that only gives taken ids is broken, and no task is made on it");
    let key = first.key(2);
    assert_eq!(key, format!("{first}-2"));
    assert_ne!(first.key(1), first.key(2), "a try that is made again is another key");
}

/// The row of a task that was written down and has been through a good deal.
fn row() -> Operation {
    let mut book = empty_book();
    let id = book.propose(draft("press-1"), &Limits::default(), 5).unwrap().id;
    book.get(&id).unwrap().clone()
}

#[test]
fn a_task_is_written_to_the_file_and_read_back_whole() {
    let one = row();
    let written = serde_json::to_value(&one).unwrap();
    assert_eq!(serde_json::from_value::<Operation>(written.clone()).unwrap(), one);
    assert_eq!(written["phase"], "proposed");
    assert_eq!(written["access"], "read");
    assert_eq!(written["origin"], json!({ "kind": "on_demand" }));
    assert_eq!(written["delivery"], json!({ "state": "owed" }));
    for left_out in ["outcome", "reason", "note", "start", "grant", "place", "child", "report", "tree", "asks"] {
        assert!(written.get(left_out).is_none(), "{left_out}: what is empty is not written");
    }
}

#[test]
fn the_folder_that_a_task_ended_in_is_kept_in_its_row_and_a_row_from_before_it_was_kept_is_read_and_written_back_as_it_was() {
    // A row that names the folder keeps it whole in the file, and reads it back as it was.
    let mut one = row();
    one.tree = Some(WorktreeId { device: 7, number: 42, born: 1_790_000_000_123_456_789 });
    let written = serde_json::to_value(&one).unwrap();
    assert_eq!(written["tree"], json!({ "device": 7, "number": 42, "born": 1_790_000_000_123_456_789_u64 }), "the device, the number and the moment, to the finest that the disk keeps");
    assert_eq!(serde_json::from_value::<Operation>(written).unwrap(), one);

    // A row that was written before the folder was kept has no such key: it is read as one that names none, and is written back without one, so that an older file is no different for being read.
    let older = serde_json::to_value(row()).unwrap();
    assert!(older.get("tree").is_none());
    let read = serde_json::from_value::<Operation>(older.clone()).unwrap();
    assert_eq!(read.tree, None);
    assert_eq!(serde_json::to_value(&read).unwrap(), older);
}

#[test]
fn a_key_of_a_row_that_this_build_does_not_know_comes_back_as_it_was() {
    let mut written = serde_json::to_value(row()).unwrap();
    written["added_later"] = json!({ "deep": [1, 2, 3] });
    let read = serde_json::from_value::<Operation>(written.clone()).unwrap();
    assert_eq!(read.other.get("added_later"), Some(&json!({ "deep": [1, 2, 3] })));
    assert_eq!(serde_json::to_value(&read).unwrap(), written);
    let mut broken = written;
    broken["phase"] = Value::from("on_the_moon");
    assert!(serde_json::from_value::<Operation>(broken).is_err(), "a place that is not one of the seven is a row that is kept unread, not a task");
}

#[test]
fn what_a_yes_is_bound_to_changes_with_every_part_of_it() {
    let one = row();
    let base = one.basis().digest();
    assert_eq!(base, one.digest, "the digest that was kept is the digest of the parts");
    assert_eq!(base.len(), 64);

    let other_caller = Caller { thread: "parent-2".into(), ..one.caller.clone() };
    let other_executor = Executor { model: Some("gpt-other".into()), ..one.executor.clone() };
    let other_project = ProjectId::of("", Path::new("/elsewhere"));
    let owner = crate::assistants::id::AssistantId::parse(&format!("asst-{:032x}", 2)).unwrap();
    let changed = [
        ("owner", Basis { owner: &owner, ..one.basis() }),
        ("the Thread it is handed out from", Basis { caller: &other_caller, ..one.basis() }),
        ("who does it", Basis { executor: &other_executor, ..one.basis() }),
        ("the Computer", Basis { host: "box", ..one.basis() }),
        ("the account", Basis { account: "home", ..one.basis() }),
        ("the project", Basis { project: &other_project, ..one.basis() }),
        ("the folder", Basis { folder: "/project/src", ..one.basis() }),
        ("the access", Basis { access: Access::Edit, ..one.basis() }),
        ("the title", Basis { title: "Another", ..one.basis() }),
        ("the brief", Basis { packet: "0000", ..one.basis() }),
    ];
    for (what, basis) in changed {
        assert_ne!(basis.digest(), base, "{what}");
    }
    assert_ne!(someone().as_str(), owner.as_str());
}

#[test]
fn parts_that_run_into_each_other_do_not_make_the_same_digest() {
    let one = row();
    let (left, right) = (Basis { account: "ab", title: "c", ..one.basis() }, Basis { account: "a", title: "bc", ..one.basis() });
    assert_ne!(left.digest(), right.digest());
}

#[test]
fn a_task_counts_against_the_caps_only_while_it_uses_a_place_and_is_let_go_of_only_when_nothing_is_owed() {
    use super::phase::Phase;
    use super::record::{Kind, Link, Report, Start};
    let mut one = row();
    assert!(!one.is_active() && !one.is_settled(), "written down: it uses no place and is not over");
    one.phase = Phase::Waiting;
    assert!(!one.is_active(), "waiting with no try marked");
    one.start = Some(Start { attempt: 1, key: one.id.key(1), run: "run".into(), at: 1 });
    assert!(one.is_active(), "a try is being made");
    for (phase, active) in [(Phase::Running, true), (Phase::NeedsAnswer, true), (Phase::Uncertain, true), (Phase::Interrupted, false), (Phase::Ended, false)] {
        one.phase = phase;
        assert_eq!(one.is_active(), active, "{phase:?}");
    }
    one.phase = Phase::Ended;
    assert!(one.is_settled(), "over, with no result owed to anyone");
    one.report = Some(Report { kind: Kind::Result, text: "done".into(), at: 9, link: Link { host: String::new(), agent: "codex".into(), thread: "child".into() }, cut: false });
    assert!(one.owes_delivery() && !one.is_settled(), "the parent has not been told yet");
    one.delivery = Delivery::Delivered { at: 10, receipt: "r".into() };
    assert!(!one.owes_delivery() && one.is_settled());
}
