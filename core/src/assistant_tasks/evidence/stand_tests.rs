//! Whether a result still stands: it is current only when something says so, stale when something moved, unavailable where nothing can be looked at. Nothing is run to find out.

use super::scene::started;
use super::*;
use crate::assistant_tasks::record::{Kind, Link as ThreadLink, Report};
use std::path::Path;

fn task() -> Operation {
    started("s1", Path::new("/tmp/wt-s1"), "base")
}

fn reported(mut task: Operation, at: u64, thread: &str) -> Operation {
    task.report = Some(Report { kind: Kind::Result, cut: false, text: "done".into(), at, link: ThreadLink { host: String::new(), agent: "codex".into(), thread: thread.into() } });
    task
}

fn anchor(revision: &str, state: &str, touched: u64) -> Anchor {
    Anchor { revision: revision.into(), dirty: Dirty::default(), state: state.into(), touched }
}

fn seen_of(task: &Operation, now: u64, anchor: Anchor) -> Look {
    Look::Seen(Box::new(Seen { binding: Binding::of(task), at: now, anchor, changes: Changes::default(), patch: Patch::default() }))
}

fn kept(task: &Operation, at: u64, anchor: Anchor) -> Stamp {
    Stamp { binding: Binding::of(task), anchor, at }
}

#[test]
fn a_look_that_could_not_be_made_is_unavailable_with_the_reason() {
    let task = task();
    for why in [Why::Gone, Why::NoBase, Why::NoWitness, Why::Elsewhere { host: "box".into() }, Why::Revoked { words: "taken back".into() }] {
        assert_eq!(Standing::of(&Look::Unavailable(why.clone()), &task, None), Standing::Unavailable { why });
    }
}

#[test]
fn with_nothing_to_compare_it_with_a_result_is_unproven_and_never_current() {
    let task = task();
    let standing = Standing::of(&seen_of(&task, 1_000, anchor("abc", "s1", 10)), &task, None);
    assert_eq!(standing, Standing::Unproven);
    assert!(!standing.is_current());
}

#[test]
fn a_result_that_matches_what_was_kept_is_current() {
    let task = task();
    let stamp = kept(&task, 1_000, anchor("abc", "s1", 10));
    assert_eq!(Standing::of(&seen_of(&task, 2_000, anchor("abc", "s1", 10)), &task, Some(&stamp)), Standing::Current);
}

#[test]
fn another_commit_other_files_and_a_later_edit_each_make_it_stale_and_say_which() {
    let task = task();
    let stamp = kept(&task, 1_000, anchor("abc", "s1", 10));
    let stale = |anchor| Standing::of(&seen_of(&task, 2_000, anchor), &task, Some(&stamp));
    assert_eq!(stale(anchor("def", "s1", 10)), Standing::Stale { causes: vec![Cause::Revision { was: "abc".into(), now: "def".into() }] });
    assert_eq!(stale(anchor("abc", "s2", 10)), Standing::Stale { causes: vec![Cause::Files] });
    assert_eq!(stale(anchor("abc", "s1", 1_500)), Standing::Stale { causes: vec![Cause::Edited] });
    assert_eq!(stale(anchor("def", "s2", 1_500)), Standing::Stale { causes: vec![Cause::Revision { was: "abc".into(), now: "def".into() }, Cause::Edited] }, "a new commit says the commit, not that the files differ as well");
}

#[test]
fn a_result_of_another_task_thread_or_worktree_is_stale_whatever_the_files_say() {
    let task = task();
    let stamp = kept(&task, 1_000, anchor("abc", "s1", 10));
    let mut restarted = task.clone();
    restarted.child.as_mut().unwrap().native = "thread-again".into();
    assert_eq!(Standing::of(&seen_of(&restarted, 2_000, anchor("abc", "s1", 10)), &restarted, Some(&stamp)), Standing::Stale { causes: vec![Cause::Other { which: Mismatch::Thread }] });
    let mut moved = task.clone();
    moved.place.as_mut().unwrap().path = "/tmp/elsewhere".into();
    assert_eq!(Standing::of(&seen_of(&moved, 2_000, anchor("abc", "s1", 10)), &moved, Some(&stamp)), Standing::Stale { causes: vec![Cause::Other { which: Mismatch::Worktree }] });
    let mut rebased = task.clone();
    rebased.place.as_mut().unwrap().commit = "f".repeat(40);
    assert_eq!(Standing::of(&seen_of(&rebased, 2_000, anchor("abc", "s1", 10)), &rebased, Some(&stamp)), Standing::Stale { causes: vec![Cause::Other { which: Mismatch::Base }] });
    let other = started("s2", Path::new("/tmp/wt-s1"), "base");
    assert_eq!(Standing::of(&seen_of(&other, 2_000, anchor("abc", "s1", 10)), &other, Some(&stamp)), Standing::Stale { causes: vec![Cause::Other { which: Mismatch::Task }] });
}

#[test]
fn a_file_edited_after_the_report_makes_it_stale_and_one_that_was_not_keeps_it_current() {
    let task = reported(task(), 1_000, "thread-s1");
    assert_eq!(Standing::of(&seen_of(&task, 2_000, anchor("abc", "s1", 1_001)), &task, None), Standing::Stale { causes: vec![Cause::Edited] });
    assert_eq!(Standing::of(&seen_of(&task, 2_000, anchor("abc", "s1", 1_000)), &task, None), Standing::Current, "the newest file is not newer than the report");
    assert_eq!(Standing::of(&seen_of(&task, 2_000, anchor("abc", "s1", 0)), &task, None), Standing::Current);
}

#[test]
fn an_edit_that_both_the_report_and_the_kept_look_say_is_said_once() {
    let task = reported(task(), 1_000, "thread-s1");
    let stamp = kept(&task, 1_100, anchor("abc", "s1", 10));
    assert_eq!(Standing::of(&seen_of(&task, 3_000, anchor("abc", "s1", 2_000)), &task, Some(&stamp)), Standing::Stale { causes: vec![Cause::Edited] });
}

#[test]
fn a_report_that_came_from_another_thread_is_not_this_tasks() {
    let task = reported(task(), 1_000, "thread-s9");
    assert_eq!(Standing::of(&seen_of(&task, 2_000, anchor("abc", "s1", 10)), &task, None), Standing::Stale { causes: vec![Cause::Other { which: Mismatch::Thread }] });
    let unsaid = reported(self::task(), 1_000, "");
    assert_eq!(Standing::of(&seen_of(&unsaid, 2_000, anchor("abc", "s1", 10)), &unsaid, None), Standing::Current, "a report that names no Thread cannot be told from the task's");
}

#[test]
fn where_the_result_stands_serialises_for_what_is_kept() {
    for standing in [
        Standing::Current,
        Standing::Unproven,
        Standing::Stale { causes: vec![Cause::Files, Cause::Edited, Cause::Other { which: Mismatch::Task }, Cause::Revision { was: "a".into(), now: "b".into() }] },
        Standing::Unavailable { why: Why::Gone },
    ] {
        let text = serde_json::to_string(&standing).unwrap();
        assert_eq!(serde_json::from_str::<Standing>(&text).unwrap(), standing);
    }
}
