//! The question put to the person's login shell is answered in the time of the shell and not in the time of what its startup files left running. A `.zshrc` that starts a program
//! in the background (a tunnel, a watcher, an update check, a `nvm` that is slow to load) gives it the shell's own output, and the program holds that pipe open after the
//! shell has ended: the ask read to the end of the pipe, so a shell that had answered in a tenth of a second was waited for as long as the program ran, and the first screen
//! showed the person's agents as not found (or as being looked for) all that time. The shells here are programs of the test's own, named as the real ones are.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::{slack_below, stage};

/// A shell of the test's own, staged whole and run once with no word (as `other_shell_tests` does it: the system holds back the first run of a program it has not seen).
#[cfg(unix)]
fn staged(path: &Path, body: &str) -> PathBuf {
    let program = stage::executable(path, body);
    stage::first_run(&program);
    program
}

#[cfg(unix)]
#[test]
fn a_program_that_a_startup_file_left_running_does_not_hold_up_the_answer() {
    let scratch = Scratch::new("login-shell-holds-pipe");
    let dir = scratch.create().to_path_buf();
    // The program that the startup file left sleeps for twenty seconds on the shell's own output; the shell says what it has and ends.
    let shell = staged(&dir.join("sh"), "#!/bin/sh\nsleep 20 &\necho cursio-agent:agent-one\nexit 0\n");
    let started = Instant::now();
    let mut found: Vec<String> = ask_shell(&shell, &["agent-one".to_string(), "agent-two".to_string()]).into_iter().collect();
    found.sort();
    assert_eq!(found, ["agent-one"], "what the shell said is what is found");
    assert!(
        started.elapsed() < slack_below(Duration::from_secs(10), Duration::from_secs(20)),
        "the answer was held for what the shell left running: {:?}",
        started.elapsed()
    );
}

#[cfg(unix)]
#[test]
fn a_shell_out_of_time_that_has_a_program_of_its_own_at_work_is_ended_with_it_and_what_it_said_is_kept() {
    let scratch = Scratch::new("login-shell-times-out");
    let dir = scratch.create().to_path_buf();
    // It says its line and then waits for a program that it started and that is not done: ended for want of time, the shell leaves the program holding the pipe.
    let shell = staged(&dir.join("shell"), "#!/bin/sh\necho 'cursio-agent:agent-one'\nsleep 20 &\nwait\n");
    let started = Instant::now();
    let text = login_shell_output(&shell, "ignored", Duration::from_secs(2));
    assert!(text.contains("cursio-agent:agent-one"), "what was said before the time ran out is kept: {text:?}");
    assert!(
        started.elapsed() < slack_below(Duration::from_secs(10), Duration::from_secs(20)),
        "a shell that is ended is not read to the end of what it started: {:?}",
        started.elapsed()
    );
}
