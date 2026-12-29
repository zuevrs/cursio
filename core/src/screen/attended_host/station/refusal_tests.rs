//! A Go in a Thread that no person began: the window says so (`a_person_is_at_it` is false for the pane of an Automation or one that another agent started), and the Go is refused in words on the
//! strip, with nothing opened, bound or asked of the Mac. What the window says decides it: the same Thread, told as a person's, is given the Go.

use super::tests::scene;
use super::*;
use crate::screen::attended_host::tests::{THREAD, initialize};

fn facts(a_person_is_at_it: bool) -> ThreadFacts {
    ThreadFacts { agent: "claude".to_string(), initialize: initialize(), a_person_is_at_it, pane: Some(11) }
}

#[test]
fn a_go_in_a_thread_that_no_person_began_is_refused_and_opens_nothing_and_the_same_thread_told_as_a_persons_is_given_it() {
    let scene = scene();
    scene.station.thread_began(THREAD, facts(false));
    scene.station.select(Some(THREAD));
    scene.go(THREAD);
    assert!(matches!(scene.step(), ui::Step::Ended(ref ended) if matches!(ended.why, ui::EndWhy::Refused(_))), "{:?}", scene.step());
    assert!(!scene.is_open() && !scene.station.is_open());
    assert_eq!(scene.asked_of_the_platform(), 0, "no agent was bound and no window was touched");

    scene.station.thread_began(THREAD, facts(true));
    scene.go(THREAD);
    assert!(scene.is_open() && matches!(scene.step(), ui::Step::Live(_)), "{:?}", scene.step());
}

#[test]
fn a_thread_that_stops_being_a_persons_while_it_is_lent_a_window_ends_the_task_and_a_new_go_is_refused() {
    let scene = scene();
    scene.station.thread_began(THREAD, facts(true));
    scene.station.select(Some(THREAD));
    scene.go(THREAD);
    assert!(scene.is_open(), "{:?}", scene.step());

    scene.station.thread_began(THREAD, facts(false));
    scene.settle();
    assert!(!scene.is_open() && !scene.station.is_open(), "what was lent to a Thread that no person is at any more is taken back");
    scene.go(THREAD);
    assert!(matches!(scene.step(), ui::Step::Ended(ref ended) if matches!(ended.why, ui::EndWhy::Refused(_))), "{:?}", scene.step());
    assert!(!scene.is_open());
}
