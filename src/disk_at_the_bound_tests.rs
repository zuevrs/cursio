//! What git says to the panel is kept to `GIT_MOST`; a git that says more is ended at that moment, and its first part is what the panel has: the card that shows a part says that it is one.

use super::*;

/// The shell, asked to run `script` as git would be: its words are the standard output that `read_within` reads.
#[cfg(unix)]
fn shell(script: &str) -> std::process::Command {
    let mut command = std::process::Command::new("/bin/sh");
    command.args(["-c", script]);
    command
}

#[cfg(unix)]
#[test]
fn a_git_that_says_without_end_is_ended_where_its_words_are_cut_and_not_at_its_time() {
    let began = Instant::now();
    let (said, cut) = read_within(&mut shell("exec yes"), Duration::from_secs(120)).unwrap();
    assert!(cut, "it said more than is kept");
    assert_eq!(said.len() as u64, GIT_MOST);
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(20)), "ended at once, and not at its time of 120 s: {:?}", began.elapsed());
}

#[cfg(unix)]
#[test]
fn what_git_says_to_the_bound_exactly_is_whole_and_one_byte_more_is_cut() {
    for (bytes, cut) in [(0, false), (GIT_MOST - 1, false), (GIT_MOST, false), (GIT_MOST + 1, true)] {
        // The `head` of a Mac refuses a count of nothing as a fault of its own, so a git that says nothing is a program that ends well and says nothing.
        let script = if bytes == 0 { "true".to_string() } else { format!("head -c {bytes} /dev/zero") };
        let (said, was_cut) = read_within(&mut shell(&script), Duration::from_secs(60)).unwrap();
        assert_eq!((was_cut, said.len() as u64), (cut, bytes.min(GIT_MOST)), "{bytes} bytes said");
    }
}

#[cfg(unix)]
#[test]
fn a_git_that_fails_or_is_too_slow_does_not_say() {
    assert_eq!(read_within(&mut shell("echo some; exit 3"), Duration::from_secs(30)), Err("git did not say".to_string()));
    let began = Instant::now();
    assert_eq!(read_within(&mut shell("exec sleep 30"), Duration::from_millis(300)), Err("git did not say".to_string()));
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(20)), "the one that is too slow was ended at its time: {:?}", began.elapsed());
}
