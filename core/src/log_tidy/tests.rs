//! The daemon's log is cut to its end between runs (`night_unbounded_growth`): what is cut, where, and that a log that nothing cuts would have
//! grown without a bound.
use super::*;

/// `count` lines of 41 bytes each ("line 000000007 and some words to fill it\n"), numbered from `from`.
fn lines(from: usize, count: usize) -> String {
    (from..from + count).map(|n| format!("line {n:09} and some words to fill it\n")).collect()
}

#[test]
fn a_log_within_the_bound_is_left_as_it_is() {
    let dir = crate::testkit::scratch::fresh("log-tidy-within");
    let path = dir.join("server.log");
    std::fs::write(&path, lines(0, 100)).unwrap();
    assert!(!tidy(&path, 4_100, 1_000).unwrap(), "a hundred lines of 41 bytes are 4,100 bytes, which is not more than 4,100");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), lines(0, 100));
}

#[test]
fn a_log_past_the_bound_is_cut_to_whole_lines_of_its_end() {
    let dir = crate::testkit::scratch::fresh("log-tidy-past");
    let path = dir.join("server.log");
    std::fs::write(&path, lines(0, 1000)).unwrap();
    assert!(tidy(&path, 4_000, 1_000).unwrap());
    let kept = std::fs::read_to_string(&path).unwrap();
    assert!(kept.len() <= 1_000 && !kept.is_empty(), "{} bytes kept", kept.len());
    assert!(kept.ends_with("line 000000999 and some words to fill it\n"), "the last line is the last one that was written");
    // Every line that is kept is a whole line of the log, and the lines are the last ones in their order.
    let first: usize = kept.lines().next().unwrap().trim_start_matches("line ").split(' ').next().unwrap().parse().unwrap();
    assert_eq!(kept, lines(first, 1000 - first), "no line is cut in the middle, none is missing at the end");
}

#[test]
fn a_log_that_is_not_there_is_an_error_and_no_file_is_made() {
    let dir = crate::testkit::scratch::fresh("log-tidy-none");
    let path = dir.join("server.log");
    assert!(tidy(&path, 100, 50).is_err());
    assert!(!path.exists());
}

#[test]
fn a_daemon_that_panics_every_few_seconds_for_months_leaves_a_log_within_the_bound() {
    // A thread that panics every 5 seconds, for a daemon that is started again each time it is told of a problem: 64 KiB of messages
    // between two starts is a thousand times what a quiet one prints. A thousand starts add 64 MB; the file that nothing cuts is 64 MB.
    let dir = crate::testkit::scratch::fresh("log-tidy-months");
    let path = dir.join("server.log");
    let (mut written, mut most_seen) = (0usize, 0u64);
    for start in 0..1000 {
        // The first start finds no file: that is an error that the daemon lets go.
        let _ = tidy(&path, MOST, KEEP);
        let burst = lines(start * 1600, 1600);
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&path).unwrap();
        file.write_all(burst.as_bytes()).unwrap();
        written += burst.len();
        most_seen = most_seen.max(std::fs::metadata(&path).unwrap().len());
    }
    assert!(written > 60_000_000, "{written} bytes were written");
    assert!(most_seen <= MOST + 70_000, "{most_seen} bytes at the largest, a run's own words past the bound at most");
    let last = std::fs::read_to_string(&path).unwrap();
    assert!(last.ends_with(&lines(999 * 1600 + 1599, 1)), "the last words are still there");
}
