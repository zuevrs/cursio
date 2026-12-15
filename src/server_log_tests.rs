//! The daemon's log while the daemon runs (`server_log`): its size is looked at every few seconds, and a log that has grown past the bound that a
//! start puts on it is cut to its end, in place, under the handle that the daemon holds for appending (`b1608`).
//!
//! The daemon's standard error is stood in for by a handle of the same kind (`start_daemon` opens the file for appending and hands the handle on),
//! and the file is the test's own, in a folder of its own.

use super::daemon_log::{LOOK_EVERY, keep_within};
use crate::log_tidy;
use crate::testkit::scratch::fresh;
use std::io::Write as _;
use std::time::Duration;

/// One line of what a fault prints again and again: its number leads, so that the test can tell which lines are left in the file. About 120 bytes.
fn line(number: usize) -> String {
    format!("{number:08} thread 'scrollback saves' panicked at src/server.rs: the disk is full, and it is tried again {}\n", "-".repeat(20))
}

/// How many lines a fault prints between two looks: a hundred a second for `LOOK_EVERY`, as `server_log` reckons it.
fn between_looks() -> usize {
    100 * LOOK_EVERY.as_secs() as usize
}

#[test]
fn a_daemon_whose_thread_panics_all_day_keeps_its_log_within_the_bound_of_a_start() {
    let path = fresh("daemon-log-run").join("server.log");
    // The daemon's standard error: one handle, open for appending, that stays open for as long as the daemon lives.
    let mut stderr = std::fs::OpenOptions::new().create(true).append(true).open(&path).unwrap();
    let most = log_tidy::MOST;
    let step = between_looks();
    let (mut number, mut cuts, mut peak) = (0, 0, 0);
    // A hundred looks of a fault that never stops: about 12 MB of lines against a bound of 1 MiB.
    for _ in 0..100 {
        for _ in 0..step {
            number += 1;
            stderr.write_all(line(number).as_bytes()).unwrap();
        }
        peak = peak.max(std::fs::metadata(&path).unwrap().len());
        cuts += usize::from(keep_within(&path));
        let len = std::fs::metadata(&path).unwrap().len();
        assert!(len <= most, "after a look the log is {len} bytes and the bound is {most}");
    }
    let room = (step * line(0).len()) as u64;
    assert!(peak <= most + room, "between two looks the log held {peak} bytes: the bound and one look's lines are {}", most + room);
    assert!(cuts >= 5, "a fault of 12 MB was cut {cuts} times");
    // The handle went on writing into the file that a person reads: the last line is its last, and what is left are whole lines in order.
    let text = std::fs::read_to_string(&path).unwrap();
    let numbers: Vec<usize> = text.lines().map(|line| line[..8].parse().expect("a line that begins with its number")).collect();
    assert_eq!(numbers.last(), Some(&number), "the newest line is the last one in the file");
    assert!(numbers.windows(2).all(|pair| pair[1] == pair[0] + 1), "what is left is the end of the run, whole lines in order");
    assert!(numbers.len() > 1000, "a cut leaves the end of the log to read: {} lines", numbers.len());
}

#[test]
fn the_look_comes_often_enough_that_a_fault_cannot_run_far_past_the_bound() {
    // A fault that prints a line of 200 bytes every millisecond writes 12 MB a minute: a minute is the longest a look may wait.
    assert!(LOOK_EVERY <= Duration::from_secs(60), "the daemon looks at its log every {LOOK_EVERY:?}");
    let missing = fresh("daemon-log-missing").join("server.log");
    assert!(!keep_within(&missing), "a log that is not there is let go");
    assert!(!missing.exists(), "and it is not made");
}

#[test]
fn a_log_that_cannot_be_opened_is_no_reason_for_the_server_not_to_start() {
    use super::daemon_log::open_for_the_daemon;
    let dir = fresh("daemon-log-unopenable");
    // A folder in the place of the file: the daemon is given somewhere to write, and the folder is left as it is.
    let in_the_way = dir.join("server.log");
    std::fs::create_dir(&in_the_way).unwrap();
    open_for_the_daemon(&in_the_way).expect("a place to write to").write_all(b"said into nothing\n").unwrap();
    assert!(in_the_way.is_dir());
    // A file that is shut to this person: the daemon is given somewhere to write, and the file is not written into.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let shut = dir.join("shut.log");
        std::fs::write(&shut, "old\n").unwrap();
        std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o000)).unwrap();
        // (A program that runs as the owner of everything opens what is shut: there is nothing to tell apart then.)
        let is_shut = std::fs::OpenOptions::new().append(true).open(&shut).is_err();
        let said = open_for_the_daemon(&shut).expect("a place to write to").write_all(b"said into nothing\n");
        std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(said.is_ok());
        if is_shut {
            assert_eq!(std::fs::read_to_string(&shut).unwrap(), "old\n");
        }
    }
    // A place that is plain gets its log, and the words of the daemon go after what was in it.
    let plain = dir.join("plain.log");
    std::fs::write(&plain, "first\n").unwrap();
    open_for_the_daemon(&plain).unwrap().write_all(b"second\n").unwrap();
    assert_eq!(std::fs::read_to_string(&plain).unwrap(), "first\nsecond\n");
}

/// A log that is made is the person's alone to read: what the daemon prints may hold a path of theirs or a word that a program said, and a file made with the mask of the
/// process (0644 under the usual one) can be read by everybody who can reach the folder.
#[cfg(unix)]
#[test]
fn a_log_that_is_made_can_be_read_by_the_person_alone() {
    use super::daemon_log::open_for_the_daemon;
    use std::os::unix::fs::PermissionsExt as _;
    let path = fresh("daemon-log-mode").join("server.log");
    open_for_the_daemon(&path).unwrap().write_all(b"first\n").unwrap();
    assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
}
