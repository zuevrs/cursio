//! What the log keeps so that two questions in the same words can be told apart: whether a topic was heard begin, and the first list of topics that named it (`Topic::came_in_a_list_after`).

use super::*;

fn turn(n: usize, question: &str, answer: &str, status: Status) -> Turn {
    Turn { n, question: question.to_string(), answer: answer.to_string(), status, why: None }
}

fn list(log: &mut Log, order: &[&str]) {
    log.listed(order.iter().map(|id| id.to_string()).collect(), None, false);
}

#[test]
fn a_topic_first_told_at_work_was_heard_begin_and_one_first_told_over_was_not() {
    let mut log = Log::default();
    log.turn("begun", turn(0, "why?", "", Status::Running), Some(1));
    log.turn("begun", turn(0, "why?", "Because.", Status::Complete), None);
    log.turn("listed", turn(0, "why?", "Because.", Status::Complete), Some(2));
    log.turn("stopped", turn(0, "why?", "Bec", Status::Cancelled), Some(3));
    log.delta("words-first", "Because ");
    assert!(log.topic("begun").expect("told").began_live, "told again over, a topic that was heard begin still was");
    assert!(!log.topic("listed").expect("told").began_live);
    assert!(!log.topic("stopped").expect("told").began_live, "every end of an answer is an end, and none of them is a beginning");
    assert!(log.topic("words-first").expect("the words made it").began_live, "words that come before the record are an answer at work");
}

#[test]
fn the_first_list_that_names_a_topic_is_kept_and_a_later_list_does_not_move_it() {
    let mut log = Log::default();
    log.turn("a", turn(0, "q", "x", Status::Complete), Some(1));
    log.turn("b", turn(0, "q", "y", Status::Complete), Some(2));
    assert_eq!(log.topic("a").expect("told").first_listed, None, "no list has named it");
    list(&mut log, &["a"]);
    list(&mut log, &["b", "a", "never-told"]);
    assert_eq!(log.topic("a").expect("told").first_listed, Some(1));
    assert_eq!(log.topic("b").expect("told").first_listed, Some(2));
    assert_eq!(log.history.as_ref().map(|told| told.seq), Some(2));
}

#[test]
fn a_topic_that_a_later_list_named_and_that_was_not_heard_begin_was_there_before_a_question_that_went_earlier() {
    let mut log = Log::default();
    log.turn("old", turn(0, "why?", "Because.", Status::Complete), Some(1));
    log.turn("mine", turn(0, "why?", "", Status::Running), Some(2));
    log.turn("quiet", turn(0, "why?", "Because.", Status::Complete), Some(3));
    list(&mut log, &["mine", "old"]);
    let (old, mine, quiet) = (log.topic("old").expect("told"), log.topic("mine").expect("told"), log.topic("quiet").expect("told"));
    assert!(old.came_in_a_list_after(0), "named by the first list and not heard begin: it was there before a question that went before that list was told");
    assert!(!old.came_in_a_list_after(1), "a question that went after that list was told is not older than the list");
    assert!(!mine.came_in_a_list_after(0), "a topic that was heard begin is never one of these, whether a list names it or not");
    assert!(!quiet.came_in_a_list_after(0), "no list has named it");
}
