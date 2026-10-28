//! The file of the loop's tries: what it keeps, what it lets go, and that a restart reads the same.

use super::super::{Reason, Switches, Which};
use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

fn folder() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("cursio-pr-loop-test-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn on() -> Record {
    let mut record = Record::default();
    record.turn(Which::Fix, true);
    record
}

#[test]
fn a_record_goes_into_the_file_and_comes_back_whole() {
    let dir = folder();
    let path = dir.join("pr-loop.json");
    let mut record = on();
    record.tries.first_look(&[1, 2]);
    record.tries.asked_fix(Vec::new());
    record.merge_stop = Some(Reason::MergeRefused("a review is required".to_string()));
    let mut store = Store::default();
    store.put("https://github.com/o/r/pull/7", &record);
    store.write(&path).unwrap();
    let (read, unreadable) = Store::read(&path);
    assert!(!unreadable);
    assert_eq!(read.get("https://github.com/o/r/pull/7"), Some(&record));
    assert_eq!(read.get("https://github.com/o/r/pull/8"), None, "the next pull request starts with nothing");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_record_that_holds_nothing_is_not_kept_but_the_tries_outlive_the_switches() {
    let mut store = Store::default();
    store.put("a", &Record::default());
    assert_eq!(store, Store::default());
    // Both switches off again: what was tried stays, the cap is the pull request's.
    let mut record = on();
    record.tries.asked_fix(Vec::new());
    record.turn(Which::Fix, false);
    store.put("a", &record);
    assert_eq!(store.get("a").map(|kept| (kept.switches, kept.tries.sent)), Some((Switches::default(), 1)));
    // Off, nothing tried, and nothing stopped: let go.
    store.put("a", &Record::default());
    assert_eq!(store.get("a"), None);
}

#[test]
fn the_file_keeps_the_newest_hundred_and_what_is_touched_is_newest() {
    let mut store = Store::default();
    for number in 0..(MOST + 20) {
        store.put(&format!("pull/{number}"), &on());
    }
    assert_eq!(store.loops.len(), MOST);
    assert_eq!(store.get("pull/0"), None, "the oldest went");
    assert!(store.get("pull/119").is_some());
    store.put("pull/20", &on());
    store.put("pull/new", &on());
    assert!(store.get("pull/20").is_some(), "touched: it was moved to the end");
    assert_eq!(store.get("pull/21"), None, "and the one that was the oldest then went");
}

#[test]
fn a_file_that_is_not_ours_reads_as_nothing_and_says_so() {
    let dir = folder();
    let path = dir.join("pr-loop.json");
    assert_eq!(Store::read(&path), (Store::default(), false), "no file is no problem");
    std::fs::write(&path, b"{ this is not json").unwrap();
    assert_eq!(Store::read(&path), (Store::default(), true), "a file that cannot be read is told, so that it is kept aside before a write");
    std::fs::write(&path, br#"{"loops":[["u",{"switches":{"fix":true,"merge":false},"tries":{"sent":1}}]]}"#).unwrap();
    let (read, unreadable) = Store::read(&path);
    assert!(!unreadable && read.get("u").is_some_and(|record| record.switches.fix && record.tries.sent == 1), "a file of an older build with less in it reads");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn what_is_saved_for_a_pull_request_is_what_the_next_run_loads() {
    // The one test that uses the real place of the file (the home of this test process): its address is its own.
    let url = format!("https://github.com/o/r/pull/{}", std::process::id());
    let mut record = on();
    record.turn(Which::Merge, true);
    record.tries.asked_fix(Vec::new());
    save(&url, &record).unwrap();
    assert_eq!(load(&url), record);
    assert_eq!(load("https://github.com/o/r/pull/none"), Record::default());
    let mut off = record.clone();
    off.turn(Which::Fix, false);
    off.turn(Which::Merge, false);
    save(&url, &off).unwrap();
    assert_eq!(load(&url).tries.sent, 1, "off again: what was tried is still there");
}
