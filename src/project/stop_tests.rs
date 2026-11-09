//! What Stop does to a real program. A child of this test stands in for what a pane's shell started: no shell and no terminal, only `sleep`,
//! and a `sleep` that was told to ignore SIGTERM before it began (a signal that is ignored stays ignored across an exec), as a server that
//! waits for its connections to close does.

#[cfg(unix)]
use super::pane_process_stats;
#[cfg(unix)]
use super::{is_running, stop_processes};
#[cfg(unix)]
use std::os::unix::process::{CommandExt, ExitStatusExt};
#[cfg(unix)]
use std::process::Child;
#[cfg(unix)]
use std::process::{Command, Stdio};
#[cfg(unix)]
use std::time::{Duration, Instant};

/// A program that runs for ten minutes unless it is ended. `ignores_term`: one that does not go when it is asked to.
#[cfg(unix)]
fn a_program(ignores_term: bool) -> Child {
    let mut command = Command::new("sleep");
    command.arg("600").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if ignores_term {
        // SAFETY: only `signal` runs between the fork and the exec, and it is async-signal-safe.
        unsafe {
            command.pre_exec(|| {
                libc::signal(libc::SIGTERM, libc::SIG_IGN);
                Ok(())
            });
        }
    }
    command.spawn().expect("sleep starts")
}

/// Waits until the system lists the program among what runs under this test, which is how a pane's programs are found. False when it never
/// does: a system that cannot list the children of a program (the test then says so and goes no further).
#[cfg(unix)]
fn listed(pid: u32) -> bool {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(3));
    while Instant::now() < until {
        if pane_process_stats(std::process::id()).iter().any(|proc| proc.pid == pid) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

#[cfg(unix)]
fn end(mut programs: Vec<Child>) {
    for program in &mut programs {
        let _ = program.kill();
        let _ = program.wait();
    }
}

#[cfg(unix)]
#[test]
fn a_program_that_is_told_to_stop_goes() {
    let mut child = a_program(false);
    if !listed(child.id()) {
        eprintln!("SKIPPED: this system does not list the children of a program");
        return end(vec![child]);
    }
    stop_processes(std::process::id(), &[child.id()], false).expect("the program is told");
    let status = child.wait().expect("it ends");
    assert_eq!(status.signal(), Some(libc::SIGTERM), "it was ended by the signal that asks");
    assert!(!is_running(child.id()), "and it is gone");
}

#[cfg(unix)]
#[test]
fn a_program_that_ignores_the_ask_goes_only_when_it_is_forced() {
    let mut child = a_program(true);
    if !listed(child.id()) {
        eprintln!("SKIPPED: this system does not list the children of a program");
        return end(vec![child]);
    }
    stop_processes(std::process::id(), &[child.id()], false).expect("the program is told");
    std::thread::sleep(Duration::from_millis(300));
    assert!(child.try_wait().expect("asked").is_none(), "a program that ignores SIGTERM is still there after the ask");
    assert!(is_running(child.id()));
    stop_processes(std::process::id(), &[child.id()], true).expect("the program is forced");
    let status = child.wait().expect("it ends");
    assert_eq!(status.signal(), Some(libc::SIGKILL), "Stop anyway is the signal that cannot be ignored");
    assert!(!is_running(child.id()));
}

#[cfg(unix)]
#[test]
fn the_panes_own_shell_and_what_is_not_under_it_are_not_touched() {
    let child = a_program(false);
    let other = a_program(false);
    if !listed(child.id()) {
        eprintln!("SKIPPED: this system does not list the children of a program");
        return end(vec![child, other]);
    }
    // The program that stands for the pane's shell is refused, and so is one that is not under it (`other` is a child of this test, not of
    // `child`): a number that another program took since the list was drawn is not what the person pressed.
    assert!(stop_processes(child.id(), &[child.id()], false).is_err());
    assert!(stop_processes(child.id(), &[other.id()], false).is_err());
    assert!(stop_processes(std::process::id(), &[1], false).is_err());
    let mut both = vec![child, other];
    assert!(both.iter_mut().all(|program| program.try_wait().expect("asked").is_none()), "nothing was ended");
    end(both);
}
