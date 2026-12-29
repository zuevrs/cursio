//! The Stop of a program on Windows, with a stand-in that the test starts and always ends (`ping.exe` to this computer, as `seen_tests` has it): `end` touches the
//! program that was listed and no other, and a program that has gone is no failure of the stop. The tests of a Unix, in `tests.rs`, say the same words of another system.

use super::*;
use std::process::{Child, Command, Stdio};
use std::time::Instant;

/// A program that is left to wait, as an agent leaves a server it started. It is ended when the test is over.
struct Waits(Child);

impl Drop for Waits {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn waits() -> Waits {
    let mut command = Command::new("ping.exe");
    command.args(["-n", "60", "127.0.0.1"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    Waits(command.spawn().expect("a program that waits starts"))
}

/// Whether the stand-in has ended, within a few seconds.
fn ends_soon(program: &mut Waits) -> bool {
    let deadline = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    while Instant::now() < deadline {
        if program.0.try_wait().expect("the system answers").is_some() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

fn still_there(program: &mut Waits) -> bool {
    program.0.try_wait().expect("the system answers").is_none()
}

/// The number of the stand-in and when it began, as a listing would have them.
fn listed(program: &Waits) -> (i32, u64) {
    let pid = program.0.id() as i32;
    (pid, crate::procinfo::started_secs(pid).expect("it is there"))
}

#[test]
fn a_stop_ends_the_program_that_was_listed_and_not_its_neighbour() {
    let mut one = waits();
    let mut other = waits();
    let (pid, started) = listed(&one);
    end(&Do { pid, started, hard: true, also: Vec::new() }).expect("the hard stop is sent");
    assert!(ends_soon(&mut one), "the program that was listed ended");
    assert!(still_there(&mut other), "the one beside it was not touched");
}

#[test]
fn a_stop_never_touches_a_number_that_belongs_to_another_program_now() {
    let mut program = waits();
    let (pid, started) = listed(&program);
    // The listed program began a minute before this one: its number was given to this one since.
    end(&Do { pid, started: started - 60, hard: true, also: Vec::new() }).expect("nothing to do is not a failure");
    end(&Do { pid, started: started + 60, hard: true, also: Vec::new() }).expect("nor is a program that began after");
    std::thread::sleep(Duration::from_millis(300));
    assert!(still_there(&mut program), "a program that is not the listed one is left alone, even for a hard stop");
}

#[test]
fn a_scan_of_the_program_that_started_it_lists_a_program_it_started_by_its_name_and_its_start() {
    let program = waits();
    let (pid, started) = listed(&program);
    let me = std::process::id() as i32;
    let seen = scan(me);
    let Some(found) = seen.iter().find(|one| one.pid == pid) else { panic!("the scan of {me} does not list the program {pid} that it started") };
    assert_eq!(found.name, "ping");
    assert_eq!((found.ppid, found.started), (me, started));
    assert!(!seen.iter().any(|one| one.pid == me), "the program that is scanned is not one of those under it");
}

#[test]
fn a_program_that_is_gone_is_not_a_failure_of_the_stop() {
    let mut gone = waits();
    let (pid, started) = listed(&gone);
    gone.0.kill().expect("it is ended");
    let _ = gone.0.wait();
    assert_eq!(end(&Do { pid, started, hard: false, also: Vec::new() }), Ok(()));
    assert_eq!(end(&Do { pid, started, hard: true, also: Vec::new() }), Ok(()));
}
