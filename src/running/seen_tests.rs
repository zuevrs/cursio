//! What an agent left running is read the same way on every system (`scan`): a program that waits, started by the one that is asked of, is in the list with the name a person gives it
//! and the program that started it. On Windows the list was empty always: the line that began a program could not be read there (`procinfo::process_args`, the
//! system's own list of programs gives only the name of a file), and `read` leaves out a program that says nothing of what it is.

use super::*;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// A program that is left to wait, as an agent leaves a server it started: `ping.exe` to this computer on Windows, `sleep` elsewhere; it is ended when this goes.
struct Waits(Child);

impl Drop for Waits {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn waits() -> Waits {
    let mut command = if cfg!(windows) {
        let mut command = Command::new("ping.exe");
        command.args(["-n", "30", "127.0.0.1"]);
        command
    } else {
        let mut command = Command::new("sleep");
        command.arg("30");
        command
    };
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    Waits(command.spawn().expect("a program that waits starts"))
}

#[test]
fn a_scan_finds_a_program_that_was_left_by_its_name_and_the_program_that_started_it() {
    let child = waits();
    let (own, pid) = (std::process::id() as i32, child.0.id() as i32);
    let name = if cfg!(windows) { "ping" } else { "sleep" };
    // A program that has only been made may not be read yet (a fork is still the program that made it): it is asked after until it is, for a few seconds at most.
    let deadline = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    let mut found = scan(own);
    while !found.iter().any(|seen| seen.pid == pid && seen.name == name) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
        found = scan(own);
    }
    let mine = found.iter().find(|seen| seen.pid == pid).unwrap_or_else(|| panic!("the program that this one started is in the scan: {found:?}"));
    assert_eq!(mine.name, name, "what a person calls it");
    assert_eq!(mine.ppid, own, "the program that started it");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("a clock").as_secs();
    assert!(now.saturating_sub(mine.started) < crate::testkit::slack_for(Duration::from_secs(60)).as_secs(), "it began a moment ago: {}", mine.started);
    assert!(found.iter().all(|seen| seen.pid != own), "the program that is asked of is not one of its own");
}
