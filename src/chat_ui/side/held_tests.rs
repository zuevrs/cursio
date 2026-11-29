//! The questions that wait for the answer that is on its way in the panel of omp's side question (b4311), as data: when one waits, in what order they go, and that none goes twice or
//! while an answer is still being written.

use super::held::{Arrival, Held};

#[test]
fn a_question_that_arrives_while_an_answer_is_on_its_way_waits_and_goes_when_it_is_over() {
    let mut held = Held::default();
    assert_eq!(held.arrives("and the second?", true), Arrival::Wait);
    assert!(held.is_waiting());
    assert_eq!(held.released(true), None, "the answer is still being written: nothing goes");
    assert_eq!(held.released(true), None, "and the log may be told many times meanwhile");
    assert_eq!(held.released(false).as_deref(), Some("and the second?"), "the answer is over: it goes");
    assert!(!held.is_waiting());
    assert_eq!(held.released(false), None, "once");
}

#[test]
fn a_question_that_arrives_when_nothing_is_on_its_way_goes_at_once() {
    let mut held = Held::default();
    assert_eq!(held.arrives("first", false), Arrival::Go);
    assert!(!held.is_waiting(), "a question that goes is not kept");
    assert_eq!(held.released(false), None);
}

#[test]
fn questions_that_wait_go_one_at_a_time_in_the_order_they_were_asked() {
    let mut held = Held::default();
    assert_eq!(held.arrives("second", true), Arrival::Wait);
    assert_eq!(held.arrives("third", true), Arrival::Wait);
    // The answer ends: the second goes, and its answer is on its way, which holds the third.
    assert_eq!(held.released(false).as_deref(), Some("second"));
    assert_eq!(held.released(true), None);
    assert!(held.is_waiting());
    assert_eq!(held.released(false).as_deref(), Some("third"));
    assert!(!held.is_waiting());
}

#[test]
fn a_question_behind_one_that_waits_waits_too_though_nothing_is_on_its_way() {
    // The answer ended but the question that waited has not gone yet (the link was down when it was let go of): a question that comes now is not asked before it.
    let mut held = Held::default();
    assert_eq!(held.arrives("second", true), Arrival::Wait);
    assert_eq!(held.arrives("third", false), Arrival::Wait, "behind the second, which was asked first");
    assert_eq!(held.released(false).as_deref(), Some("second"));
    assert_eq!(held.released(false).as_deref(), Some("third"));
}
