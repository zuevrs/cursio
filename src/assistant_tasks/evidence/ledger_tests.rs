//! The results that were taken in: one for each task, the same one again taking in nothing, and nothing of a file in what is kept to tell a later look from it.

use super::scene::{Canned, Open, started};
use super::*;
use crate::assistant_tasks::record::{Kind, Link as ThreadLink, Report};
use crate::chat::{Detail, Item, Tool, ToolState};
use crate::gitops;
use std::path::Path;

fn ran(id: &str, command: &str, details: Vec<Detail>) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: format!("Run {command}"),
        kind: "execute".into(),
        state: ToolState::Done,
        details,
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

fn task(press: &str) -> Operation {
    let mut task = started(press, Path::new("/tmp/wt-ledger"), "base");
    task.report = Some(Report { kind: Kind::Result, cut: false, text: "All tests pass.".into(), at: 10, link: ThreadLink { host: String::new(), agent: "codex".into(), thread: format!("thread-{press}") } });
    task
}

fn change(path: &str) -> Change {
    Change { path: path.into(), was: None, kind: gitops::Kind::Modified, form: Form::Text, added: Some(1), removed: Some(1), held: Held::Uncommitted }
}

fn found(path: &str, text: &str) -> Found {
    Found {
        anchor: Anchor { revision: "abc".into(), dirty: Dirty { edited: 1, fresh: 0, partly: false }, state: "s1".into(), touched: 5 },
        changes: Changes { files: vec![change(path)], totals: Totals { files: 1, ..Totals::default() }, partly: false },
        patch: Patch { text: text.into(), whole: true },
    }
}

/// A result of `task` looked at when `now` was, from the rows of its Thread. Every task that is started has an id of its own, so the same task is the one value that is looked at again.
fn result(task: &Operation, now: u64, rows: &[Item]) -> Assessment {
    let thread = task.child.as_ref().map(|child| child.native.clone()).unwrap_or_default();
    let witness = Canned::new(Ok(found("src/lib.rs", "")));
    assess(task, now, &Open::default(), &witness, &Facts { thread: Some((thread.as_str(), rows)), ..Facts::default() })
}

#[test]
fn a_result_taken_in_twice_is_one_result() {
    let mut ledger = Ledger::default();
    let rows = [ran("a", "cargo test", vec![Detail::Exit(1)])];
    let first = result(&task("l1"), 100, &rows);
    assert_eq!(ledger.take(first.clone()), Taken::New);
    assert_eq!(ledger.take(first.clone()), Taken::Same);
    assert_eq!(ledger.len(), 1);
    assert_eq!(ledger.get(&first.binding.task), Some(&first));
}

#[test]
fn the_same_look_made_again_later_takes_in_nothing_and_leaves_the_held_result_as_it_was() {
    let mut ledger = Ledger::default();
    let rows = [ran("a", "cargo test", vec![Detail::Exit(1)])];
    let task = task("l2");
    let first = result(&task, 100, &rows);
    assert_eq!(ledger.take(first.clone()), Taken::New);
    let later = result(&task, 900, &rows);
    assert_eq!(ledger.take(later), Taken::Same, "when it was looked at is not what it says");
    assert_eq!(ledger.get(&first.binding.task).unwrap().at, 100, "the held result keeps the moment of its own look");
}

#[test]
fn a_thread_that_is_told_again_in_the_same_rows_gives_the_same_result() {
    let mut ledger = Ledger::default();
    let rows = vec![ran("a", "cargo test", vec![Detail::Exit(1)]), ran("b", "cargo clippy", vec![Detail::Exit(0)])];
    let task = task("l3");
    assert_eq!(ledger.take(result(&task, 100, &rows)), Taken::New);
    let replayed = rows.clone();
    assert_eq!(ledger.take(result(&task, 101, &replayed)), Taken::Same);
    assert_eq!(ledger.len(), 1);
}

#[test]
fn another_fact_replaces_the_held_result() {
    let mut ledger = Ledger::default();
    let task = task("l4");
    let before = result(&task, 100, &[]);
    assert_eq!(ledger.take(before.clone()), Taken::New);
    let after = result(&task, 101, &[ran("a", "cargo test", vec![Detail::Exit(2)])]);
    assert_eq!(ledger.take(after.clone()), Taken::Replaced);
    assert_eq!(ledger.get(&after.binding.task), Some(&after));
    assert_eq!(ledger.len(), 1);
}

#[test]
fn two_tasks_are_two_results_and_a_task_that_is_removed_is_let_go() {
    let mut ledger = Ledger::default();
    let (one, two) = (result(&task("l5"), 100, &[]), result(&task("l6"), 100, &[]));
    assert_eq!(ledger.take(one.clone()), Taken::New);
    assert_eq!(ledger.take(two.clone()), Taken::New);
    assert_eq!(ledger.len(), 2);
    assert!(ledger.forget(&one.binding.task));
    assert!(!ledger.forget(&one.binding.task));
    assert_eq!((ledger.get(&one.binding.task), ledger.get(&two.binding.task).is_some()), (None, true));
}

#[test]
fn the_oldest_result_is_let_go_beyond_the_bound() {
    let mut ledger = Ledger::default();
    let mut ids = Vec::new();
    for at in 0..(ledger::MOST_RESULTS as u64 + 3) {
        let made = result(&task(&format!("m{at}")), at + 1, &[]);
        ids.push(made.binding.task.clone());
        ledger.take(made);
    }
    assert_eq!(ledger.len(), ledger::MOST_RESULTS);
    assert!(ids[..3].iter().all(|id| ledger.get(id).is_none()), "the first three were the oldest");
    assert!(ledger.get(ids.last().unwrap()).is_some());
}

#[test]
fn what_is_kept_to_tell_a_later_look_holds_no_file_name_and_no_text() {
    let mut ledger = Ledger::default();
    let task = task("l7");
    let witness = Canned::new(Ok(found("secret/place.rs", "diff --git a/secret/place.rs b/secret/place.rs\n--- a/secret/place.rs\n+++ b/secret/place.rs\n@@ -1,0 +1,1 @@\n+TOPSECRETLINE\n")));
    let made = assess(&task, 100, &Open::default(), &witness, &Facts::default());
    ledger.take(made);
    let stamps = serde_json::to_string(&ledger.stamps()).unwrap();
    assert!(!stamps.contains("secret/place.rs") && !stamps.contains("TOPSECRETLINE"), "{stamps}");
    assert_eq!(ledger.stamps().len(), 1);
}

#[test]
fn the_ledger_serialises_and_reads_back_as_it_was() {
    let mut ledger = Ledger::default();
    ledger.take(result(&task("l8"), 100, &[ran("a", "cargo test", vec![Detail::Exit(1)])]));
    let text = serde_json::to_string(&ledger).unwrap();
    assert_eq!(serde_json::from_str::<Ledger>(&text).unwrap(), ledger);
}
