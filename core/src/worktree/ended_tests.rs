//! `wait_gone`: what the panes of a task ran is waited for, within a time, before Archive Task asks git for the folder (`b218`). The programs
//! here are `sleep`, started and ended by the test, and never a shell or an agent.

use super::*;

/// A program of the test's own that runs for a while.
#[cfg(unix)]
fn sleeping() -> std::process::Child {
    let mut command = Command::new("sleep");
    command.arg("60");
    crate::catalogue::spawn_until(&mut command, Instant::now() + crate::testkit::slack_for(Duration::from_secs(10))).expect("sleep starts")
}

#[test]
fn nothing_to_wait_for_is_over_at_once() {
    let started = Instant::now();
    assert!(wait_gone(&[], Duration::from_secs(30)));
    assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(30)), "the wait did not wait: {:?}", started.elapsed());
}

#[cfg(unix)]
#[test]
fn a_program_that_runs_on_is_waited_for_until_the_time_is_over_and_not_longer() {
    let mut child = sleeping();
    let started = Instant::now();
    assert!(!wait_gone(&[child.id()], Duration::from_millis(300)), "it ran on, so the wait says that it did not end");
    let waited = started.elapsed();
    assert!(waited >= Duration::from_millis(300), "it was given its time: {waited:?}");
    assert!(waited < crate::testkit::slack_below(Duration::from_secs(20), Duration::from_secs(60)), "and not much more: {waited:?}");
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(unix)]
#[test]
fn a_program_that_ends_while_it_is_waited_for_ends_the_wait() {
    let mut child = sleeping();
    let pid = child.id();
    // A process that has ended is gone for good when its parent has taken its end: the test is the parent, as the server is of a pane's.
    let ender = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        let _ = child.kill();
        let _ = child.wait();
    });
    let started = Instant::now();
    assert!(wait_gone(&[pid], Duration::from_secs(60)), "the program ended, and the wait said so");
    assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(30), Duration::from_secs(60)), "and it did not wait out its time: {:?}", started.elapsed());
    ender.join().expect("the ender ran");
    assert!(!running(pid), "it is not there any more");
}

#[test]
fn a_number_that_is_no_process_to_look_at_is_never_waited_for_and_never_signalled() {
    assert!(running(std::process::id()), "this very process is there");
    // 0 and 1 are the caller's group and init, and a number that a `pid_t` cannot hold would be turned into a group by `kill`.
    for pid in [0, 1, i32::MAX as u32 + 1, u32::MAX] {
        assert!(!running(pid), "{pid} is no process to wait for");
    }
    assert!(wait_gone(&[0, 1, u32::MAX], Duration::from_secs(60)));
}
