//! The turn to change the files of a folder (`install::hold`) is not asked for twice by the thread that has it: a writer that holds the
//! turn of a folder and then calls another writer of a file in that folder (the ledger of the Library beside an agent's file) would
//! otherwise wait for itself the whole of `HOLD_WAIT` and then go on without any turn at all. It says that it holds the turn
//! already, and does not wait (b47). A thread that does not have it still waits, as before. Every file is in a folder of the test's own.

use super::*;
use std::time::{Duration, Instant};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-hold-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_second_hold_of_a_folder_in_the_thread_that_has_it_does_not_wait_for_itself() {
    let dir = folder("itself");
    let file = dir.join("settings.json");
    let first = hold(&file);
    let started = Instant::now();
    let second = hold(&file);
    assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(1), Duration::from_secs(5)), "waited {:?} for the turn that this very thread has", started.elapsed());
    assert!(!first.by_itself() && second.by_itself(), "the second one does not say that the turn is its own thread's already");
    drop(second);
    drop(first);
    // Let go of both, the folder's turn is free for whoever asks.
    let started = Instant::now();
    let _again = hold(&dir.join("other.json"));
    assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(1), Duration::from_secs(5)), "the turn was not free after both were let go: {:?}", started.elapsed());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn another_thread_still_waits_for_the_turn_and_the_second_hold_that_ends_does_not_give_it_up() {
    let dir = folder("others");
    let file = dir.join("settings.json");
    let first = hold(&file);
    drop(hold(&file));
    let (told, heard) = std::sync::mpsc::channel();
    let (ready, going) = std::sync::mpsc::channel();
    let there = file.clone();
    let other = std::thread::spawn(move || {
        ready.send(()).unwrap();
        let _turn = hold(&there);
        told.send(()).unwrap();
    });
    // The 300 ms are counted from the moment the other thread is running, not from when it was asked for: a thread that is slow to start
    // on a busy machine must not make the wait look short.
    going.recv().unwrap();
    assert!(heard.recv_timeout(Duration::from_millis(300)).is_err(), "another thread had the turn while this one still held it");
    drop(first);
    heard.recv_timeout(crate::testkit::slack_for(Duration::from_secs(4))).expect("the turn was not given when the thread that had it let go");
    other.join().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn folders_that_are_not_the_same_are_not_the_same_turn() {
    let (a, b) = (folder("a"), folder("b"));
    let first = hold(&a.join("x.json"));
    let started = Instant::now();
    let second = hold(&b.join("x.json"));
    assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(1), Duration::from_secs(5)), "{:?}", started.elapsed());
    drop((first, second));
    let _ = std::fs::remove_dir_all(&a);
    let _ = std::fs::remove_dir_all(&b);
}
