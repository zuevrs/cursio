//! The reader of a pipe that Windows has (`drain_by_thread`), run here on a Unix pipe, where it is not used: it keeps what a program says up to a
//! bound, waits for the end of the pipe and no longer than it is given, and does not hold on to what a program left running with the pipe open.

use super::*;

/// A shell that runs `script`, with its output on a pipe and nothing else: what the tests read from.
#[cfg(unix)]
fn running(script: &str, args: &[&str]) -> std::process::Child {
    Command::new("sh")
        .arg("-c")
        .arg(script)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("sh starts")
}

#[cfg(unix)]
#[test]
fn what_a_program_says_is_kept_whole_and_the_end_of_the_pipe_is_waited_for() {
    let mut child = running("printf one; sleep 0.3; printf two", &[]);
    let said = drain_by_thread(child.stdout.take(), 1024).take(Instant::now() + crate::testkit::slack_for(Duration::from_secs(30)));
    child.wait().unwrap();
    assert_eq!((said.bytes.as_slice(), said.cut), (&b"onetwo"[..], false));
}

#[cfg(unix)]
#[test]
fn what_is_more_than_the_bound_is_read_and_let_go_and_said_to_be_cut() {
    let mut child = running("head -c 300000 /dev/zero", &[]);
    let said = drain_by_thread(child.stdout.take(), 10).take(Instant::now() + crate::testkit::slack_for(Duration::from_secs(30)));
    child.wait().unwrap();
    assert_eq!((said.bytes.len(), said.cut), (10, true), "the program was not left waiting to say the rest, or it would not have ended");
}

#[test]
fn nothing_to_read_is_at_its_end_at_once_and_says_nothing() {
    let began = Instant::now();
    let said = drain_by_thread(None::<std::io::Empty>, 1024).take(began + crate::testkit::slack_for(Duration::from_secs(30)));
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(5)), "{:?}", began.elapsed());
    assert_eq!((said.bytes.len(), said.cut), (0, false));
}

#[cfg(unix)]
#[test]
fn a_pipe_that_a_program_left_open_is_not_waited_for_past_the_time_given() {
    let folder = std::env::temp_dir().join(format!("cursio-drain-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let pid_file = folder.join("sleeper.pid");
    // The shell ends at once; the `sleep` that it started goes on with the pipe, as a server that a hook started does.
    let mut child = running("printf here; sleep 60 & echo $! > \"$0\"", &[pid_file.to_str().unwrap()]);
    let drain = drain_by_thread(child.stdout.take(), 1024);
    child.wait().unwrap();
    let began = Instant::now();
    let said = drain.take(began + Duration::from_millis(300));
    let waited = began.elapsed();
    let sleeper: crate::os_process::Pid = std::fs::read_to_string(&pid_file).unwrap().trim().parse().unwrap();
    let _ = crate::os_process::kill_hard(sleeper);
    let _ = std::fs::remove_dir_all(&folder);
    assert_eq!(said.bytes, b"here");
    // The program that was left sleeps 60 s: the bound is stretched for a slow machine but never up to that, or a wait for it would pass.
    assert!(waited < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(60)), "it waited for the program that is left: {waited:?}");
}
