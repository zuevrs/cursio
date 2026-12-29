//! A call that only looks is ended when what it says is more than a call keeps (`MOST`): git is not left to write the rest of a diff of hundreds of megabytes into the void until its time is out,
//! which ended as a call that did not answer.

use super::*;
use std::time::Instant;

/// Whether a program of this number is still there: the system says no such program once it was ended and waited for.
#[cfg(unix)]
fn is_running(pid: i32) -> bool {
    // SAFETY: signal 0 only asks whether the program exists.
    unsafe { libc::kill(pid, 0) == 0 }
}

#[cfg(unix)]
#[test]
fn a_looking_call_that_says_without_end_is_ended_where_its_words_are_cut_and_not_at_its_time() {
    let place = crate::testkit::scratch::Scratch::new("gitops-ends-at-the-bound");
    let dir = place.create().to_path_buf();
    let pid_file = dir.join("pid");
    // `yes` says `y` for ever; the shell writes its own number first, and is that program after the `exec`.
    let script = "echo $$ > \"$1\"; exec yes";
    let words = ["-c", script, "sh", pid_file.to_str().unwrap()];

    let began = Instant::now();
    let ran = run_ending(Path::new("/bin/sh"), &dir, &words, &[], None, Duration::from_secs(120), true).unwrap();
    let took = began.elapsed();
    assert!(ran.ok() && ran.cut, "it ended well, and its words are cut: {:?} {}", ran.code, ran.cut);
    assert_eq!(ran.stdout.len(), MOST, "what is kept is all that a call keeps");
    assert!(took < crate::testkit::slack_for(Duration::from_secs(20)), "ended at once, and not at its time of 120 s: {took:?}");
    let pid: i32 = std::fs::read_to_string(&pid_file).unwrap().trim().parse().unwrap();
    assert!(!is_running(pid), "the program that said it is ended, and not left to say it into the void");
}

#[cfg(unix)]
#[test]
fn a_call_that_is_not_one_that_looks_is_not_ended_where_its_words_are_cut() {
    let dir = std::env::temp_dir();
    let began = Instant::now();
    // Said over a pipe for as long as it is let: a hook or a push that says a great deal is still at its work.
    let answer = run_ending(Path::new("/bin/sh"), &dir, &["-c", "exec yes"], &[], None, Duration::from_millis(1500), false);
    assert_eq!(answer.unwrap_err(), Trouble::Timeout, "it was given its time to the end");
    assert!(began.elapsed() >= Duration::from_millis(1400), "{:?}", began.elapsed());
}

#[cfg(unix)]
#[test]
fn what_a_looking_call_says_to_the_bound_exactly_is_whole_and_one_byte_more_is_cut() {
    let dir = std::env::temp_dir();
    for (bytes, cut) in [(MOST - 1, false), (MOST, false), (MOST + 1, true)] {
        let script = format!("head -c {bytes} /dev/zero");
        let ran = run_ending(Path::new("/bin/sh"), &dir, &["-c", &script], &[], None, Duration::from_secs(60), true).unwrap();
        assert!(ran.ok(), "{bytes}: {:?}", ran.code);
        assert_eq!((ran.cut, ran.stdout.len()), (cut, bytes.min(MOST)), "{bytes} bytes said");
    }
}

#[cfg(unix)]
#[test]
fn a_looking_call_that_fails_after_saying_little_is_the_failure_it_is() {
    let dir = std::env::temp_dir();
    let ran = run_ending(Path::new("/bin/sh"), &dir, &["-c", "echo said; echo why >&2; exit 3"], &[], None, Duration::from_secs(30), true).unwrap();
    assert_eq!((ran.code, ran.cut, ran.said().as_str()), (Some(3), false, "said\nwhy"));
}
