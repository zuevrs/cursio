//! A pick of a scene of a copy that is not on: written after the person's yes to that copy and the list's giving the scene, and at no other time.

use super::after_review::{Due, Pending};
use std::time::{Duration, Instant};

fn pick(now: Instant) -> Pending<&'static str> {
    Pending::new("demo-copy", "demo-copy/night", "the choice", now)
}

fn served(keys: &[&str]) -> Vec<String> {
    keys.iter().map(|key| key.to_string()).collect()
}

#[test]
fn a_pick_is_written_only_after_a_yes_to_its_copy_and_once_the_list_gives_the_scene() {
    let start = Instant::now();
    let mut pending = pick(start);
    let later = start + Duration::from_secs(5);
    assert_eq!(pending.due(&served(&[]), later), Due::Wait, "the review is not answered");
    assert_eq!(pending.due(&served(&["demo-copy/night"]), later), Due::Wait, "a list that gives the scene without a yes to this copy is no reason to write: nothing was chosen for it");

    pending.said_yes("another", later);
    assert_eq!(pending.due(&served(&["demo-copy/night"]), later), Due::Wait, "a yes to another plugin is not for this pick");

    pending.said_yes("demo-copy", later);
    assert_eq!(pending.due(&served(&["demo-copy/dusk"]), later), Due::Wait, "the yes was given and the list has not got to the scene yet");
    assert_eq!(pending.due(&served(&["demo-copy/night"]), later), Due::Write);
    assert_eq!(pending.into_held(), "the choice");
}

#[test]
fn a_pick_that_no_yes_follows_is_let_go_of_when_it_is_old() {
    let start = Instant::now();
    let mut pending = pick(start);
    assert_eq!(pending.due(&served(&["demo-copy/night"]), start + Duration::from_secs(9 * 60)), Due::Wait, "a review that stands open for minutes is still the person's");
    assert_eq!(pending.due(&served(&["demo-copy/night"]), start + Duration::from_secs(11 * 60)), Due::Drop, "a review that was left stands for no pick of hours ago");

    let mut said = pick(start);
    said.said_yes("demo-copy", start + Duration::from_secs(9 * 60));
    assert_eq!(said.due(&served(&["demo-copy/night"]), start + Duration::from_secs(11 * 60)), Due::Drop, "and neither does a yes that came when the pick was about to go");
}

#[test]
fn a_yes_that_did_not_turn_the_copy_on_is_not_kept_for_a_much_later_look_and_the_next_yes_writes_the_pick() {
    let start = Instant::now();
    let mut pending = pick(start);
    pending.said_yes("demo-copy", start + Duration::from_secs(2));
    assert_eq!(pending.due(&served(&[]), start + Duration::from_secs(10)), Due::Wait, "the host is still answering");
    assert_eq!(pending.due(&served(&[]), start + Duration::from_secs(60)), Due::Wait, "the yes was not taken (the folder was written again, so the person is asked again): the pick stays");
    assert_eq!(pending.due(&served(&["demo-copy/night"]), start + Duration::from_secs(61)), Due::Wait, "a yes of a minute ago that did not turn the copy on is no answer to a look that gives the scene");

    pending.said_yes("demo-copy", start + Duration::from_secs(62));
    assert_eq!(pending.due(&served(&["demo-copy/night"]), start + Duration::from_secs(63)), Due::Write);
}
