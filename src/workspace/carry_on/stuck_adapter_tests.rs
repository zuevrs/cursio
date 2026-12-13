//! A line that a Thread is carried on with may name the agent's adapter by a place, and the place is looked at when the person presses: a disk that does not answer must not hold the press, and a place that
//! did not answer is not known to be gone, so the Thread is not refused for it. The stand-in for such a disk is a question that is out for it and never comes back (`stuck_disk::hold_out`).

use super::*;
use crate::stuck_disk::place_of;
use crate::testkit::stuck_disk::{hold_out, until_back};
use std::time::{Duration, Instant};

#[test]
fn an_adapter_on_a_disk_that_does_not_answer_is_not_waited_for_and_is_not_known_to_be_gone() {
    let folder = crate::testkit::scratch::fresh("carry-adapter-stuck");
    let adapter = folder.join("adapter");
    std::fs::write(&adapter, "adapter\n").unwrap();
    let there = format!("{} --stdio", adapter.display());
    let gone = format!("{} --stdio", folder.join("missing").display());
    assert!(first_command_path_exists(&there), "the disk answers: the adapter is there");
    assert!(!first_command_path_exists(&gone), "the disk answers: this one is not");
    let place = place_of("adapter", &folder);
    let release = hold_out(&place);
    let began = Instant::now();
    assert!(first_command_path_exists(&there), "no answer: not known to be gone, so the Thread is not refused for it");
    assert!(first_command_path_exists(&gone), "no answer for this one either: nothing is known of it");
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "the press was held by a disk that does not answer");
    release.send(()).unwrap();
    until_back(&place);
    assert!(!first_command_path_exists(&gone), "the disk answers again: what is not there is gone");
}
