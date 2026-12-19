//! What the panel of a side question shows, state by state: each is data of the log and of what the panel remembers, so each is a test of logic.

use super::model::{Row, Shown, State, Ui, body};
use crate::chat::btw::{Log, Status, Turn};

fn turn(n: usize, question: &str, answer: &str, status: Status) -> Turn {
    Turn { n, question: question.to_string(), answer: answer.to_string(), status, why: None }
}

fn told(log: &mut Log, id: &str, at: u64, turns: Vec<Turn>) {
    for (place, turn) in turns.into_iter().enumerate() {
        log.turn(id, turn, (place == 0).then_some(at));
    }
}

fn states(log: &Log, ui: &Ui) -> Vec<State> {
    body(log, ui).turns.into_iter().map(|turn| turn.state).collect()
}

#[test]
fn the_state_of_a_question_is_what_omps_record_says_of_it() {
    let mut log = Log::default();
    let mut failed = turn(3, "d", "half", Status::Error);
    failed.why = Some("the model is gone".to_string());
    told(
        &mut log,
        "a1",
        10,
        vec![
            turn(0, "q0", "", Status::Running),
            turn(1, "q1", "words", Status::Running),
            turn(2, "q2", "whole", Status::Complete),
            failed,
            turn(4, "q4", "some", Status::Cancelled),
            turn(5, "q5", "less", Status::Interrupted),
        ],
    );
    let mut ui = Ui::default();
    ui.show("a1");
    assert_eq!(
        states(&log, &ui),
        [
            State::Waiting,
            State::Writing,
            State::Done,
            State::Failed(Some("the model is gone".to_string())),
            State::Stopped,
            State::Interrupted
        ],
        "an answer with no word is waited for, one with words is being written"
    );
}

#[test]
fn a_question_that_went_is_shown_at_once_and_its_topic_takes_its_place_when_the_record_comes() {
    let mut log = Log::default();
    told(&mut log, "old", 5, vec![turn(0, "before", "answered", Status::Complete)]);
    let mut ui = Ui::default();
    ui.asked(&log, "what is this".to_string(), None);
    let now = body(&log, &ui);
    assert_eq!(now.turns, [Shown { question: "what is this".to_string(), answer: String::new(), state: State::Waiting }], "the question is on screen from the press");
    assert!(now.busy && !now.settled, "the button is the Stop while the answer is to come");
    assert!(ui.shown.is_none(), "a new question takes the place of what was shown");
    // Something that is not this question's changes nothing.
    ui.settle(&log);
    assert!(ui.pending.is_some() && ui.shown.is_none());
    // omp's record of the topic: it takes the place of the question that was shown, with the question as omp has it.
    told(&mut log, "new1", 20, vec![turn(0, "what is this", "", Status::Running)]);
    ui.settle(&log);
    assert!(ui.pending.is_none());
    assert_eq!(ui.shown.as_deref(), Some("new1"), "the topic that began after the question went is the one that came of it, not the one that was there before");
    assert_eq!(states(&log, &ui), [State::Waiting]);
    log.delta("new1", "It is ");
    log.delta("new1", "a card.");
    let now = body(&log, &ui);
    assert_eq!(now.turns[0].answer, "It is a card.");
    assert_eq!(now.turns[0].state, State::Writing);
    assert!(now.busy);
    log.turn("new1", turn(0, "what is this", "It is a card.", Status::Complete), None);
    let now = body(&log, &ui);
    assert!(!now.busy && now.settled, "the answer is over: the arrow is back and the answer may be copied");
}

#[test]
fn a_follow_up_keeps_the_topic_on_screen_with_the_new_question_under_it_until_its_record_comes() {
    let mut log = Log::default();
    told(&mut log, "t1", 1, vec![turn(0, "first", "one", Status::Complete)]);
    let mut ui = Ui::default();
    ui.show("t1");
    assert_eq!(ui.goes_on_from(&log).as_deref(), Some("t1"), "a question written now goes on from the topic that is shown");
    ui.asked(&log, "and then".to_string(), Some("t1".to_string()));
    let now = body(&log, &ui);
    assert_eq!(now.turns.len(), 2);
    assert_eq!(now.turns[0].question, "first");
    assert_eq!(now.turns[1], Shown { question: "and then".to_string(), answer: String::new(), state: State::Waiting });
    assert_eq!(ui.shown.as_deref(), Some("t1"), "the topic stays");
    ui.settle(&log);
    assert!(ui.pending.is_some(), "a record that does not have the new question is not its record");
    log.turn("t1", turn(1, "and then", "", Status::Running), None);
    ui.settle(&log);
    assert!(ui.pending.is_none(), "the record has it: the row that waited is the row of the log now");
    assert_eq!(body(&log, &ui).turns.len(), 2, "and the question is not shown twice");
}

#[test]
fn a_question_that_omp_did_not_take_is_shown_with_why_and_can_be_asked_again() {
    let mut log = Log::default();
    // A refusal that came before is no answer to a question that goes now.
    log.refuse(None, "an old refusal".to_string());
    let mut ui = Ui::default();
    ui.asked(&log, "hello".to_string(), None);
    ui.settle(&log);
    assert!(ui.pending.is_some() && ui.failed.is_none(), "an earlier refusal is not this question's");
    log.refuse(None, "omp did not take the question.".to_string());
    ui.settle(&log);
    assert!(ui.pending.is_none());
    let now = body(&log, &ui);
    assert_eq!(now.turns, [Shown { question: "hello".to_string(), answer: String::new(), state: State::Refused("omp did not take the question.".to_string()) }]);
    assert!(now.can_retry && !now.busy && !now.settled, "the button is the arrow again, and Try again is offered");
    // Asked again, the failure goes and the question is waited for.
    let failed = ui.failed.clone().expect("the refusal is remembered with its question");
    ui.asked(&log, failed.question, failed.topic);
    assert!(ui.failed.is_none());
    assert_eq!(states(&log, &ui), [State::Waiting]);
}

#[test]
fn a_question_that_a_program_with_no_side_questions_did_not_take_has_no_try_again_and_the_next_one_that_is_taken_clears_it() {
    let mut log = Log::default();
    let mut ui = Ui::default();
    ui.asked(&log, "hello".to_string(), None);
    log.refuse_with(None, "This omp has no side questions.".to_string(), true);
    ui.settle(&log);
    let now = body(&log, &ui);
    assert_eq!(now.turns, [Shown { question: "hello".to_string(), answer: String::new(), state: State::Unavailable("This omp has no side questions.".to_string()) }]);
    assert!(!now.can_retry && !now.busy && !now.settled, "the same question asked of that program again is refused the same way: no Try again, and nothing is at work");
    // A person who asks another question (a program that began anew takes it) leaves the failure behind, and the question is waited for.
    ui.asked(&log, "and now?".to_string(), None);
    assert!(ui.failed.is_none());
    assert_eq!(states(&log, &ui), [State::Waiting]);
    log.turn("t9", turn(0, "and now?", "Because.", Status::Complete), Some(5));
    ui.settle(&log);
    assert_eq!(states(&log, &ui), [State::Done], "a program that has side questions answers in the same panel, and no word of the refusal stays");
}

#[test]
fn a_follow_up_that_a_program_with_no_side_questions_did_not_take_stays_under_its_topic_and_is_none_to_ask_again() {
    let mut log = Log::default();
    told(&mut log, "t1", 1, vec![turn(0, "first", "one", Status::Complete)]);
    let mut ui = Ui::default();
    ui.show("t1");
    ui.asked(&log, "more".to_string(), Some("t1".to_string()));
    log.refuse_with(Some("t1".to_string()), "This omp has no side questions.".to_string(), true);
    ui.settle(&log);
    let now = body(&log, &ui);
    assert_eq!(now.turns.len(), 2);
    assert_eq!(now.turns[0].state, State::Done);
    assert_eq!(now.turns[1].state, State::Unavailable("This omp has no side questions.".to_string()));
    assert!(!now.can_retry);
}

#[test]
fn a_refused_follow_up_stays_under_its_topic() {
    let mut log = Log::default();
    told(&mut log, "t1", 1, vec![turn(0, "first", "one", Status::Complete)]);
    let mut ui = Ui::default();
    ui.show("t1");
    ui.asked(&log, "more".to_string(), Some("t1".to_string()));
    log.refuse(Some("t1".to_string()), "That topic is gone.".to_string());
    ui.settle(&log);
    let now = body(&log, &ui);
    assert_eq!(now.turns.len(), 2);
    assert_eq!(now.turns[0].state, State::Done);
    assert_eq!(now.turns[1].state, State::Refused("That topic is gone.".to_string()));
}

#[test]
fn the_earlier_topics_are_listed_newest_first_without_the_one_that_is_shown() {
    let mut log = Log::default();
    told(&mut log, "a", 100, vec![turn(0, "oldest question", "x", Status::Complete)]);
    told(&mut log, "b", 300, vec![turn(0, "newest question", "", Status::Running)]);
    told(&mut log, "c", 200, vec![turn(0, "middle question", "y", Status::Error)]);
    let mut ui = Ui::default();
    let nothing_shown = body(&log, &ui);
    let ids: Vec<&str> = nothing_shown.earlier.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, ["b", "c", "a"], "by when each began, newest first");
    ui.show("b");
    let shown = body(&log, &ui);
    assert_eq!(
        shown.earlier,
        [
            Row { id: "c".to_string(), question: "middle question".to_string(), state: State::Failed(None) },
            Row { id: "a".to_string(), question: "oldest question".to_string(), state: State::Done }
        ],
        "the topic that is shown is not listed, and each row says how its newest question ended"
    );
}

#[test]
fn a_topic_that_omp_could_not_list_says_why_and_a_log_with_nothing_has_an_empty_body() {
    let mut log = Log::default();
    assert_eq!(body(&log, &Ui::default()), Default::default());
    log.listed(Vec::new(), Some("This omp has no side questions.".to_string()));
    assert_eq!(body(&log, &Ui::default()).why_no_list.as_deref(), Some("This omp has no side questions."));
}

#[test]
fn stop_is_for_the_topic_shown_or_the_one_a_question_that_has_no_record_goes_on_from() {
    let mut log = Log::default();
    told(&mut log, "t1", 1, vec![turn(0, "first", "", Status::Running)]);
    let mut ui = Ui::default();
    assert_eq!(ui.stop_topic(), None, "a new question that has no record yet has no topic to name: omp stops the one that is at work");
    ui.asked(&log, "new".to_string(), None);
    assert_eq!(ui.stop_topic(), None);
    ui.show("t1");
    assert_eq!(ui.stop_topic().as_deref(), Some("t1"));
    ui.start_over();
    assert_eq!(ui.stop_topic(), None);
    ui.show("t1");
    ui.asked(&log, "more".to_string(), Some("t1".to_string()));
    assert_eq!(ui.stop_topic().as_deref(), Some("t1"));
}

#[test]
fn a_topic_the_log_does_not_have_is_not_one_a_question_goes_on_from() {
    let log = Log::default();
    let mut ui = Ui::default();
    ui.show("gone");
    assert_eq!(ui.goes_on_from(&log), None, "the question begins a topic of its own");
    assert!(body(&log, &ui).turns.is_empty());
}

#[test]
fn a_new_question_puts_away_the_list_of_earlier_ones_and_what_failed() {
    let mut log = Log::default();
    told(&mut log, "t1", 1, vec![turn(0, "first", "one", Status::Complete)]);
    let mut ui = Ui { earlier: true, ..Ui::default() };
    ui.show("t1");
    assert!(!ui.earlier, "choosing a topic closes the list");
    ui.earlier = true;
    ui.asked(&log, "next".to_string(), Some("t1".to_string()));
    assert!(!ui.earlier);
    ui.failed = Some(super::model::Failed { question: "x".to_string(), topic: None, why: "y".to_string(), lasting: false });
    ui.start_over();
    assert_eq!(ui, Ui::default());
}
