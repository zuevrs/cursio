//! Two side questions in the same words: which topic, which reply and which refusal belongs to the one that went last. The words are the same, so what tells them apart is when each topic began
//! (heard begin, or first told in a list that came after the question went), the number of a question in its topic, and the topic that a refusal names (omp's `recordId`).

use super::model::{State, Ui, body};
use crate::chat::btw::{Log, Status, Turn};

fn turn(n: usize, question: &str, answer: &str, status: Status) -> Turn {
    Turn { n, question: question.to_string(), answer: answer.to_string(), status, why: None }
}

fn told(log: &mut Log, id: &str, at: u64, turns: Vec<Turn>) {
    for (place, turn) in turns.into_iter().enumerate() {
        log.turn(id, turn, (place == 0).then_some(at));
    }
}

fn listed(log: &mut Log, order: &[&str]) {
    log.listed(order.iter().map(|id| id.to_string()).collect(), None, false);
}

fn states(log: &Log, ui: &Ui) -> Vec<State> {
    body(log, ui).turns.into_iter().map(|turn| turn.state).collect()
}

const WORDS: &str = "what is the state?";

/// A window whose log has nothing yet asks omp for its topics when the card opens and then asks the question: omp serves them in that order, so its list, with the old topic that has the
/// question's words, is told after the question went. That topic began before the question, whatever its words are.
#[test]
fn an_old_topic_in_the_words_of_the_question_that_the_list_asked_for_before_it_brings_is_not_its_answer() {
    let mut log = Log::default();
    let mut ui = Ui::default();
    ui.asked(&log, WORDS.to_string(), None);
    told(&mut log, "old", 5, vec![turn(0, WORDS, "It is idle.", Status::Complete)]);
    listed(&mut log, &["old"]);
    ui.settle(&log);
    assert!(ui.pending.is_some() && ui.shown.is_none(), "an answer from before the question is not its answer: it is still waited for: {ui:?}");
    assert_eq!(states(&log, &ui), [State::Waiting]);
    // The record of the question that went is told as omp takes it, and is the one.
    told(&mut log, "new", 9, vec![turn(0, WORDS, "", Status::Running)]);
    ui.settle(&log);
    assert_eq!(ui.shown.as_deref(), Some("new"));
    assert!(ui.pending.is_none());
    let now = body(&log, &ui);
    assert_eq!(now.turns.len(), 1, "one question, and the old reply is not under it");
    assert_eq!(now.earlier.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(), ["old"], "the old topic is among the earlier ones, with its own reply");
}

/// The record of the question is heard as omp writes it, and the list comes in either order with it: the topic that was heard begin is the answer, and the old one that has the same words is
/// not, whichever of them the log was told first.
#[test]
fn of_two_topics_in_the_words_of_the_question_the_one_heard_begin_is_its_answer_in_whatever_order_they_were_told() {
    for oldest_first in [true, false] {
        let mut log = Log::default();
        let mut ui = Ui::default();
        ui.asked(&log, WORDS.to_string(), None);
        if oldest_first {
            told(&mut log, "old", 5, vec![turn(0, WORDS, "It is idle.", Status::Complete)]);
            told(&mut log, "new", 9, vec![turn(0, WORDS, "", Status::Running)]);
        } else {
            told(&mut log, "new", 9, vec![turn(0, WORDS, "", Status::Running)]);
            told(&mut log, "old", 5, vec![turn(0, WORDS, "It is idle.", Status::Complete)]);
        }
        listed(&mut log, &["new", "old"]);
        ui.settle(&log);
        assert_eq!(ui.shown.as_deref(), Some("new"), "the old topic first told: {oldest_first}");
        assert!(ui.pending.is_none());
        assert_eq!(states(&log, &ui), [State::Waiting], "its answer is not begun: {oldest_first}");
    }
}

/// A topic that the panel knew before the question went is never its answer, however often omp lists it again.
#[test]
fn a_topic_the_log_had_before_the_question_went_is_not_its_answer_whatever_a_list_says_of_it() {
    let mut log = Log::default();
    told(&mut log, "old", 5, vec![turn(0, WORDS, "It is idle.", Status::Complete)]);
    listed(&mut log, &["old"]);
    let mut ui = Ui::default();
    ui.asked(&log, WORDS.to_string(), None);
    told(&mut log, "old", 5, vec![turn(0, WORDS, "It is idle.", Status::Complete)]);
    listed(&mut log, &["old"]);
    ui.settle(&log);
    assert!(ui.pending.is_some() && ui.shown.is_none());
    told(&mut log, "new", 9, vec![turn(0, WORDS, "", Status::Running)]);
    ui.settle(&log);
    assert_eq!(ui.shown.as_deref(), Some("new"));
}

/// What is not known is not guessed against the question: a record that no list has named is taken by its words as before, and so is one that omp's list names after the link broke (there the
/// list is the only place the record of a question that went into the break can be heard, and `a_question_that_went_into_a_break...` says when it is called lost).
#[test]
fn a_record_that_no_list_named_and_one_that_a_list_names_after_a_break_are_taken_by_their_words() {
    let mut log = Log::default();
    let mut ui = Ui::default();
    ui.asked(&log, WORDS.to_string(), None);
    told(&mut log, "told", 5, vec![turn(0, WORDS, "It is idle.", Status::Complete)]);
    ui.settle(&log);
    assert_eq!(ui.shown.as_deref(), Some("told"), "no list says that it was there before the question went");

    let mut log = Log::default();
    let mut ui = Ui::default();
    ui.asked(&log, WORDS.to_string(), None);
    ui.link_broke();
    ui.relisted(&log, false);
    told(&mut log, "kept", 5, vec![turn(0, WORDS, "It is idle.", Status::Complete)]);
    listed(&mut log, &["kept"]);
    ui.settle(&log);
    assert_eq!(ui.shown.as_deref(), Some("kept"), "the link broke after the question went: omp's list is where its record is");
    assert!(ui.pending.is_none() && ui.failed.is_none());

    // A question that was lost, and asked again by the person, still finds the record of the first try that a list names late: the panel has seen the link break.
    let mut log = Log::default();
    let mut ui = Ui::default();
    ui.asked(&log, WORDS.to_string(), None);
    ui.link_broke();
    ui.relisted(&log, false);
    listed(&mut log, &[]);
    ui.settle(&log);
    let failed = ui.failed.clone().expect("lost");
    ui.asked(&log, failed.question, failed.topic);
    told(&mut log, "first-try", 5, vec![turn(0, WORDS, "It is idle.", Status::Complete)]);
    listed(&mut log, &["first-try"]);
    ui.settle(&log);
    assert_eq!(ui.shown.as_deref(), Some("first-try"));
}

/// A follow-up in the words of an older question of its topic is answered by the question that comes after those the topic had, not by the reply that was there.
#[test]
fn a_follow_up_in_the_words_of_an_older_question_of_its_topic_is_not_answered_by_the_older_reply() {
    let mut log = Log::default();
    told(&mut log, "t1", 1, vec![turn(0, WORDS, "It is idle.", Status::Complete), turn(1, WORDS, "It is busy.", Status::Complete)]);
    let mut ui = Ui::default();
    ui.show("t1");
    ui.asked(&log, WORDS.to_string(), Some("t1".to_string()));
    ui.settle(&log);
    assert!(ui.pending.is_some(), "the replies that the topic had are not the reply to the question that goes on from it");
    assert_eq!(states(&log, &ui), [State::Done, State::Done, State::Waiting]);
    log.turn("t1", turn(2, WORDS, "", Status::Running), None);
    ui.settle(&log);
    assert!(ui.pending.is_none());
    assert_eq!(states(&log, &ui), [State::Done, State::Done, State::Waiting], "the third question of the topic, shown once");
}

/// omp's refusal names the topic that the refused question went on from. The refusal of a question that went on from another topic, or began one, is not the refusal of this one, so this one
/// is not failed by it; one that names this question's topic is, and so is one that lasts, for the program has no side questions at all.
#[test]
fn a_refusal_that_names_another_topic_is_not_the_refusal_of_a_follow_up() {
    let mut log = Log::default();
    told(&mut log, "t1", 1, vec![turn(0, "first", "one", Status::Complete)]);
    told(&mut log, "t2", 2, vec![turn(0, "other", "two", Status::Complete)]);
    let mut ui = Ui::default();
    ui.show("t1");
    ui.asked(&log, "and then?".to_string(), Some("t1".to_string()));
    log.refuse(Some("t2".to_string()), "That topic is gone.".to_string());
    ui.settle(&log);
    assert!(ui.pending.is_some() && ui.failed.is_none(), "the refusal of a question of another topic: {ui:?}");
    log.refuse(None, "omp did not take the question: rate limited".to_string());
    ui.settle(&log);
    assert!(ui.pending.is_some() && ui.failed.is_none(), "the refusal of a question that began a topic: {ui:?}");
    assert_eq!(states(&log, &ui), [State::Done, State::Waiting]);

    log.refuse(Some("t1".to_string()), "That topic is gone.".to_string());
    ui.settle(&log);
    assert!(ui.pending.is_none());
    let failed = ui.failed.clone().expect("the refusal of this question");
    assert_eq!((failed.question.as_str(), failed.topic.as_deref(), failed.lasting), ("and then?", Some("t1"), false));
    assert_eq!(states(&log, &ui), [State::Done, State::Refused("That topic is gone.".to_string())]);
    assert!(body(&log, &ui).can_retry, "and it may be asked again, by the person");

    // A refusal that lasts is every question's, whichever topic it names.
    let mut ui = Ui::default();
    ui.show("t1");
    ui.asked(&log, "and then?".to_string(), Some("t1".to_string()));
    log.refuse_with(Some("t2".to_string()), "This omp has no side questions.".to_string(), true);
    ui.settle(&log);
    assert!(ui.pending.is_none());
    assert_eq!(states(&log, &ui), [State::Done, State::Unavailable("This omp has no side questions.".to_string())]);
    assert!(!body(&log, &ui).can_retry, "no Try again for what is refused for good");
}

/// A question that begins a topic is refused only by a refusal that names no topic: one that names a topic is a follow-up's, which another window asked.
#[test]
fn a_refusal_that_names_a_topic_is_not_the_refusal_of_a_question_that_begins_one() {
    let mut log = Log::default();
    let mut ui = Ui::default();
    ui.asked(&log, WORDS.to_string(), None);
    log.refuse(Some("t1".to_string()), "That topic is gone.".to_string());
    ui.settle(&log);
    assert!(ui.pending.is_some() && ui.failed.is_none(), "{ui:?}");
    assert_eq!(states(&log, &ui), [State::Waiting]);
    log.refuse(None, "omp did not take the question: rate limited".to_string());
    ui.settle(&log);
    assert!(ui.pending.is_none());
    assert_eq!(states(&log, &ui), [State::Refused("omp did not take the question: rate limited".to_string())]);
    let failed = ui.failed.clone().expect("the refusal of this question");
    assert_eq!((failed.question.as_str(), failed.topic.as_deref()), (WORDS, None), "the words are kept for the person to ask again");
}
