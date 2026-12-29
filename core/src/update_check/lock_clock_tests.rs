//! The lock that makes two windows one download (`download::take`) when its time and the clock do not agree. A lock is a leftover when the process that wrote its number is gone or when it
//! is older than the time that a download may take, and the second of these asks the clock: the clock of a computer is put back (a person, a network time that corrects it, a machine
//! that wakes up) while a window downloads, and the time of its lock is then ahead of the clock. The age of such a lock was the longest there is, so the next window broke the lock of a window
//! that was alive and the two downloaded to one file.

use super::download::take;
use std::time::{Duration, SystemTime};

#[test]
fn a_lock_whose_time_is_ahead_of_the_clock_is_held_by_the_window_that_is_alive_and_is_a_leftover_without_one() {
    let now = SystemTime::now();
    let alive = format!("{}\n", std::process::id());
    let past = |secs: u64| now - Duration::from_secs(secs);
    let ahead = |secs: u64| now + Duration::from_secs(secs);
    // (what, what the file says, when it was written, whether the second window is told it is held)
    let table = [
        ("a window that is alive wrote it a minute ago", alive.as_str(), past(60), true),
        ("a window that is alive wrote it long past the time that a download takes", alive.as_str(), past(3 * 3600), false),
        ("a window that is alive wrote it, and the clock was put back an hour", alive.as_str(), ahead(3600), true),
        ("a window that is alive wrote it, and the clock was put back a year", alive.as_str(), ahead(365 * 86_400), true),
        ("a window that is gone wrote it, and the clock was put back an hour", "2147483000\n", ahead(3600), false),
        ("no number yet, made a second ago", "", past(1), true),
        ("no number, made a minute ago", "", past(60), false),
        ("no number, and the clock was put back an hour", "", ahead(3600), false),
    ];
    for (n, (what, text, written, held)) in table.into_iter().enumerate() {
        let dir = crate::testkit::scratch::dir(&format!("download-lock-clock-{n}"));
        let path = dir.join(".lock");
        std::fs::write(&path, text).unwrap();
        crate::os_fs::set_modified(&path, written).unwrap();
        let taken = take(&dir).unwrap();
        assert_eq!(taken.is_none(), held, "{what}");
    }
}

#[test]
fn a_lock_that_is_not_there_is_not_held() {
    let dir = crate::testkit::scratch::dir("download-lock-clock-none");
    assert!(take(&dir).unwrap().is_some());
}
