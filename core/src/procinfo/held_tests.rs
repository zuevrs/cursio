//! A program that has ended and that the one that started it has not yet taken is listed by the system and runs nothing: it is a zombie (`is_zombie`), and a signal that does nothing still finds it
//! there. The macOS call that tells a process leaves such a program out unless it is asked for it, so a zombie was told as no zombie there, and the line of starts that wait for a place
//! (`control/place_line.rs`) kept the ticket of a start that was killed under a shell that did not look at it. A program whose end was taken is in no list.

use super::*;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn a_program_that_ended_and_is_held_is_a_zombie_and_one_whose_end_was_taken_is_nothing() {
    let mut child = Command::new("sleep").arg("60").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().expect("a program that waits starts");
    let pid = child.id() as Pid;
    assert!(!is_zombie(pid), "a program that runs is no zombie");
    child.kill().expect("it is ended");
    let end = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    while !is_zombie(pid) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(5));
    }
    let (held, found_by_a_signal) = (is_zombie(pid), crate::outside::is_alive(child.id()));
    child.wait().expect("its end is taken");
    assert!(held, "it ended and is held by the one that started it, which is what a zombie is");
    assert!(found_by_a_signal, "a signal that does nothing finds it, which is why the number alone cannot tell it from a program that runs");
    assert!(!is_zombie(pid), "once its end is taken nothing of it is listed");
}
