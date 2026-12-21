//! What the panel of a side question shows, state by state: each is data of the log and of what the panel remembers, so each is a test of logic.

use super::model::{GONE, LOST, Row, Shown, State, Ui, body};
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
    log.listed(Vec::new(), Some("This omp has no side questions.".to_string()), true);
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

/// omp's list of its topics, as the log keeps it (`Event::BtwHistory`).
fn listed(log: &mut Log, order: &[&str]) {
    log.listed(order.iter().map(|id| id.to_string()).collect(), None, false);
}

/// The list of a Thread that has no side questions at all, as the program tells it: its own word, and a sentence in whatever language it speaks.
fn listed_none(log: &mut Log, sentence: &str) {
    log.listed(Vec::new(), Some(sentence.to_string()), true);
}

/// A question that went into a break of the link: nothing says it is lost until omp lists its topics after the link was mended and the question is not among them; the question
/// is then shown as one omp did not take, with `Try again`, and asking it again is the person's to do.
#[test]
fn a_question_that_went_into_a_break_is_lost_only_when_omp_lists_its_topics_after_the_link_was_mended_without_it() {
    let mut log = Log::default();
    told(&mut log, "old", 5, vec![turn(0, "before", "answered", Status::Complete)]);
    listed(&mut log, &["old"]);
    let mut ui = Ui::default();
    ui.asked(&log, "what is this".to_string(), None);
    ui.link_broke();
    ui.settle(&log);
    assert!(ui.pending.is_some() && ui.failed.is_none(), "a break is no word on the question: it may be slow");
    assert_eq!(states(&log, &ui), [State::Waiting]);
    // The card asks omp for its topics when the Thread is told again; the list that was told before that is not what it asks for.
    ui.relisted(&log, false);
    ui.settle(&log);
    assert!(ui.pending.is_some() && ui.failed.is_none(), "the list that came before the ask says nothing of it");
    listed(&mut log, &["old"]);
    ui.settle(&log);
    assert!(ui.pending.is_none(), "omp's list after the mending does not have the question: it did not reach omp");
    let now = body(&log, &ui);
    assert_eq!(now.turns, [Shown { question: "what is this".to_string(), answer: String::new(), state: State::Refused(LOST.to_string()) }]);
    assert!(now.can_retry && !now.busy && !now.settled, "the arrow is back and Try again is offered: the square would stop nothing");
    // MENDED to the new fact: the lost question is told with what was said of it, so that a question that takes its place names it with the right words (`GONE` or `LOST`).
    assert_eq!(ui.lost_question(), Some(("what is this".to_string(), LOST.to_string())));
    assert!(ui.shown.is_none(), "no topic was made by it");
    // Asked again, by the person, the lost word goes and the question is waited for as any other.
    let failed = ui.failed.clone().expect("the lost question is remembered with its words");
    assert_eq!((failed.question.as_str(), failed.topic.as_deref(), failed.lasting), ("what is this", None, false));
    ui.asked(&log, failed.question, failed.topic);
    assert!(ui.failed.is_none() && ui.lost_question().is_none());
    assert_eq!(states(&log, &ui), [State::Waiting]);
}

/// How long an answer takes is no word on whether the question went: a Thread that is told again for another reason (a second window asked for it), a list that comes with no break, and
/// a list that omp could not give are all no proof.
#[test]
fn a_question_that_is_only_slow_is_never_called_lost() {
    let mut log = Log::default();
    let mut ui = Ui::default();
    ui.asked(&log, "what is this".to_string(), None);
    // The Thread was told again and the card asked for the topics, but the link never broke after the question went.
    ui.relisted(&log, false);
    listed(&mut log, &[]);
    ui.settle(&log);
    assert!(ui.pending.is_some() && ui.failed.is_none(), "a list that has not the question, with no break, is a question that omp has not answered yet");
    assert_eq!(states(&log, &ui), [State::Waiting]);
    // A break, and omp that could not list its topics: it said nothing of the question either.
    ui.link_broke();
    ui.relisted(&log, true);
    log.listed(Vec::new(), Some("Unknown command: get_btw_history".to_string()), false);
    ui.settle(&log);
    assert!(ui.pending.is_some() && ui.failed.is_none(), "a list that omp could not give has no word on the question");
    // The answer comes, slowly, and is the question's.
    told(&mut log, "t1", 10, vec![turn(0, "what is this", "", Status::Running)]);
    ui.settle(&log);
    assert!(ui.pending.is_none() && ui.failed.is_none());
    assert_eq!(ui.shown.as_deref(), Some("t1"));
}

/// The link was mended in one breath with its breaking (`mended` is what the Thread's own link says), so the card never saw it down: the list that omp gives after it is as good a word.
#[test]
fn a_break_that_the_card_did_not_see_is_told_by_the_link_that_was_mended() {
    let mut log = Log::default();
    let mut ui = Ui::default();
    ui.asked(&log, "what is this".to_string(), None);
    ui.relisted(&log, true);
    listed(&mut log, &[]);
    ui.settle(&log);
    assert!(ui.pending.is_none());
    assert_eq!(states(&log, &ui), [State::Refused(LOST.to_string())]);
}

/// A follow-up that was lost leaves its topic where it was: the topic's own questions and their answers stay on the card, the follow-up is the one that failed, and the person asks it
/// again of the same topic.
#[test]
fn a_follow_up_that_was_lost_keeps_its_topic_and_its_answers_and_is_asked_again_of_the_same_topic() {
    let mut log = Log::default();
    told(&mut log, "t1", 1, vec![turn(0, "first", "one", Status::Complete)]);
    listed(&mut log, &["t1"]);
    let mut ui = Ui::default();
    ui.show("t1");
    ui.asked(&log, "and then".to_string(), Some("t1".to_string()));
    ui.link_broke();
    ui.relisted(&log, false);
    listed(&mut log, &["t1"]);
    ui.settle(&log);
    assert_eq!(ui.shown.as_deref(), Some("t1"), "the topic that was shown is the one that is shown");
    let now = body(&log, &ui);
    assert_eq!(now.turns.len(), 2);
    assert_eq!(now.turns[0], Shown { question: "first".to_string(), answer: "one".to_string(), state: State::Done }, "what the topic had is as it was");
    assert_eq!(now.turns[1], Shown { question: "and then".to_string(), answer: String::new(), state: State::Refused(LOST.to_string()) });
    assert!(now.can_retry && !now.busy);
    let failed = ui.failed.clone().expect("remembered");
    assert_eq!(failed.topic.as_deref(), Some("t1"), "and asked of the topic it was asked of");
    ui.asked(&log, failed.question, failed.topic);
    assert_eq!(ui.stop_topic().as_deref(), Some("t1"));
    // Its record comes: it is the topic's next question.
    log.turn("t1", turn(1, "and then", "", Status::Running), None);
    ui.settle(&log);
    assert!(ui.pending.is_none() && ui.failed.is_none());
    assert_eq!(body(&log, &ui).turns.len(), 2, "and is not shown twice");
}

/// A list that omp gives after the question went has topics that began after it and are none of it: the first listed old topic is not the answer (the card opens with a question while
/// omp is yet to list the topics that it keeps for the session).
#[test]
fn a_topic_that_omp_lists_after_a_question_went_is_not_its_answer_unless_it_has_its_words() {
    let mut log = Log::default();
    let mut ui = Ui::default();
    ui.asked(&log, "what is this".to_string(), None);
    told(&mut log, "old-a", 1, vec![turn(0, "an old question", "an old answer", Status::Complete)]);
    told(&mut log, "old-b", 2, vec![turn(0, "another old one", "answered", Status::Cancelled)]);
    listed(&mut log, &["old-a", "old-b"]);
    ui.settle(&log);
    assert!(ui.pending.is_some() && ui.shown.is_none(), "the topics that omp kept before are not the question's: it is still waited for");
    assert_eq!(states(&log, &ui), [State::Waiting]);
    told(&mut log, "new-c", 3, vec![turn(0, "what is this", "", Status::Running)]);
    ui.settle(&log);
    assert_eq!(ui.shown.as_deref(), Some("new-c"), "the topic that has its words is the one");
    assert!(ui.pending.is_none());
}

/// The words of a record are what say it is the question's after a break; before one, an answer that is at work right after the question went is taken as well, whatever its words are.
#[test]
fn a_record_with_other_words_is_taken_for_the_question_only_while_the_link_has_not_broken() {
    let mut log = Log::default();
    let mut ui = Ui::default();
    ui.asked(&log, "what is this".to_string(), None);
    told(&mut log, "odd", 1, vec![turn(0, "what is this?!", "", Status::Running)]);
    ui.settle(&log);
    assert_eq!(ui.shown.as_deref(), Some("odd"), "no break: an answer that is at work and began after the question is the question's");

    let mut log = Log::default();
    let mut ui = Ui::default();
    ui.asked(&log, "what is this".to_string(), None);
    ui.link_broke();
    told(&mut log, "odd", 1, vec![turn(0, "somebody else's question", "", Status::Running)]);
    ui.settle(&log);
    assert!(ui.pending.is_some() && ui.shown.is_none(), "after a break a record that is not worded as the question may be an old one on its way");
    told(&mut log, "mine", 2, vec![turn(0, "what  is\nthis", "", Status::Running)]);
    ui.settle(&log);
    assert_eq!(ui.shown.as_deref(), Some("mine"), "the one with its words is, however the spaces lie");

    // What the panel saw of the link stays seen when a new question is begun.
    let mut ui = Ui::default();
    ui.asked(&log, "first".to_string(), None);
    ui.link_broke();
    ui.start_over();
    ui.asked(&log, "second".to_string(), None);
    told(&mut log, "stray", 3, vec![turn(0, "first", "", Status::Running)]);
    ui.settle(&log);
    assert!(ui.pending.is_some() && ui.shown.is_none(), "the record of the first question that was on its way is not the second's");
}

/// A question that was said to be lost and whose record comes after all (the list was early, or the link slow) is answered, and the word that it was lost goes with the failure.
#[test]
fn a_record_that_comes_after_the_question_was_said_to_be_lost_takes_the_word_back() {
    let mut log = Log::default();
    let mut ui = Ui::default();
    ui.asked(&log, "what is this".to_string(), None);
    ui.link_broke();
    ui.relisted(&log, false);
    listed(&mut log, &[]);
    ui.settle(&log);
    assert_eq!(states(&log, &ui), [State::Refused(LOST.to_string())]);
    // Somebody else's record is none of it.
    told(&mut log, "other", 1, vec![turn(0, "a question of another window", "", Status::Running)]);
    ui.settle(&log);
    assert_eq!(states(&log, &ui), [State::Refused(LOST.to_string())]);
    told(&mut log, "late", 2, vec![turn(0, "what is this", "", Status::Running)]);
    ui.settle(&log);
    assert!(ui.failed.is_none() && ui.lost_question().is_none(), "the question reached omp: nothing failed");
    assert_eq!(ui.shown.as_deref(), Some("late"));
    assert_eq!(states(&log, &ui), [State::Waiting]);
}

/// A record of the first try that comes after the person asked again is the answer to what was asked: it has the words, and it is shown once. The record of the second try is a topic of its own
/// and is among the earlier ones.
#[test]
fn a_stale_record_after_a_retry_is_shown_once_and_what_was_not_asked_is_not_taken() {
    let mut log = Log::default();
    let mut ui = Ui::default();
    ui.asked(&log, "what is this".to_string(), None);
    ui.link_broke();
    ui.relisted(&log, false);
    listed(&mut log, &[]);
    ui.settle(&log);
    let failed = ui.failed.clone().expect("lost");
    ui.asked(&log, failed.question, failed.topic);
    told(&mut log, "first-try", 2, vec![turn(0, "what is this", "It is a card.", Status::Complete)]);
    ui.settle(&log);
    assert_eq!(ui.shown.as_deref(), Some("first-try"));
    told(&mut log, "second-try", 3, vec![turn(0, "what is this", "It is a card.", Status::Complete)]);
    ui.settle(&log);
    let now = body(&log, &ui);
    assert_eq!(now.turns.len(), 1, "one question, one answer");
    assert_eq!(now.earlier.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(), ["second-try"]);

    // A different question that is asked after the loss is not answered by the stale record of the one before it.
    let mut log = Log::default();
    let mut ui = Ui::default();
    ui.asked(&log, "what is this".to_string(), None);
    ui.link_broke();
    ui.relisted(&log, false);
    listed(&mut log, &[]);
    ui.settle(&log);
    ui.start_over();
    ui.asked(&log, "and the tests?".to_string(), None);
    told(&mut log, "stale", 4, vec![turn(0, "what is this", "", Status::Running)]);
    ui.settle(&log);
    assert!(ui.pending.is_some() && ui.shown.is_none(), "the stale record is not the answer to the other question");
    told(&mut log, "fresh", 5, vec![turn(0, "and the tests?", "", Status::Running)]);
    ui.settle(&log);
    assert_eq!(ui.shown.as_deref(), Some("fresh"));
}

/// A refusal is omp's own word and wins over the list: a lasting one stays the one sentence it was, with no Try again.
#[test]
fn a_refusal_that_comes_with_the_list_after_a_break_is_the_refusal_and_not_a_lost_question() {
    let mut log = Log::default();
    let mut ui = Ui::default();
    ui.asked(&log, "what is this".to_string(), None);
    ui.link_broke();
    ui.relisted(&log, false);
    log.refuse_with(None, "This omp has no side questions.".to_string(), true);
    listed(&mut log, &[]);
    ui.settle(&log);
    assert_eq!(states(&log, &ui), [State::Unavailable("This omp has no side questions.".to_string())]);
    assert!(ui.lost_question().is_none() && !body(&log, &ui).can_retry);
}

/// A Thread that has no side questions at all says so in its list by a word of its own, in whatever language it speaks: the refusal of a question that the link lost is the same for good,
/// so the wait ends as one that lasts, with the sentence as it was told and no Try again. The sentence is shown and never compared.
#[test]
fn a_list_that_says_by_its_own_word_that_the_thread_has_no_side_questions_ends_the_wait_as_one_that_lasts() {
    let mut log = Log::default();
    let mut ui = Ui::default();
    ui.asked(&log, "what is this".to_string(), None);
    ui.link_broke();
    ui.relisted(&log, false);
    listed_none(&mut log, "Побочных вопросов в этом Треде нет.");
    ui.settle(&log);
    assert!(ui.pending.is_none(), "the wait is over");
    assert_eq!(states(&log, &ui), [State::Unavailable("Побочных вопросов в этом Треде нет.".to_string())]);
    let now = body(&log, &ui);
    assert!(!now.can_retry && !now.busy, "no Try again for what is refused for good, and the square would stop nothing");
    assert!(ui.lost_question().is_none(), "it is no lost question: nothing of it is to be rescued by a record");
    // A list that only says why omp could not give its topics is no such word, and a list with a sentence alone proves nothing: the wait goes on.
    let mut log = Log::default();
    let mut ui = Ui::default();
    ui.asked(&log, "what is this".to_string(), None);
    log.listed(Vec::new(), Some("Побочных вопросов в этом Треде нет.".to_string()), false);
    ui.settle(&log);
    assert!(ui.pending.is_some() && ui.failed.is_none(), "the sentence is not the word");
}

/// A list that was told before the question went says nothing of it: a callback that comes late with an old list does not end the wait of a question that was asked after, and the list that
/// is told after does.
#[test]
fn a_list_told_before_the_question_went_does_not_end_its_wait() {
    let mut log = Log::default();
    listed_none(&mut log, "no side questions here");
    let mut ui = Ui::default();
    ui.asked(&log, "what is this".to_string(), None);
    ui.settle(&log);
    assert!(ui.pending.is_some() && ui.failed.is_none(), "the list that was there when it went is not its word");
    listed_none(&mut log, "no side questions here");
    ui.settle(&log);
    assert!(ui.pending.is_none());
    assert_eq!(states(&log, &ui), [State::Unavailable("no side questions here".to_string())]);
}

/// A link that is lost for good ends the wait with its own words, as a failure that is not asked again for the person; the question is remembered with its topic, and when the Thread is back
/// and omp has it after all, its record takes the word back. A callback that comes again for the same loss, or after the question was answered, changes nothing.
#[test]
fn a_link_that_is_lost_for_good_ends_the_wait_and_a_record_that_comes_when_the_thread_is_back_takes_the_word_back() {
    let mut log = Log::default();
    told(&mut log, "t1", 1, vec![turn(0, "first", "It is a card.", Status::Complete)]);
    let mut ui = Ui::default();
    ui.show("t1");
    ui.asked(&log, "and then?".to_string(), Some("t1".to_string()));
    ui.link_broke();
    assert!(ui.pending.is_some(), "a break alone ends nothing");
    assert!(ui.link_gone(), "the wait ends");
    assert!(ui.pending.is_none());
    let now = body(&log, &ui);
    assert_eq!(now.turns.len(), 2, "the topic keeps its answer and the follow-up is the one that failed: {now:?}");
    assert_eq!(now.turns[0], Shown { question: "first".to_string(), answer: "It is a card.".to_string(), state: State::Done });
    assert_eq!(now.turns[1], Shown { question: "and then?".to_string(), answer: String::new(), state: State::Refused(GONE.to_string()) });
    assert!(now.can_retry && !now.busy, "Try again is the person's, and nothing was asked again");
    assert_eq!(ui.lost_question(), Some(("and then?".to_string(), GONE.to_string())));
    let held = ui.clone();
    assert!(!ui.link_gone() && ui == held, "the callback that comes again for the same loss changes nothing");
    // The Thread is back and omp had the question: its record is the answer, once.
    told(&mut log, "t1", 1, vec![turn(1, "and then?", "It is another.", Status::Complete)]);
    ui.settle(&log);
    assert!(ui.failed.is_none() && ui.lost_question().is_none());
    assert_eq!(states(&log, &ui), [State::Done, State::Done]);
    let answered = ui.clone();
    assert!(!ui.link_gone() && ui == answered, "a loss that is told after the question was answered changes nothing");
}

/// A press on Try again that comes from a frame that was drawn before the question was answered, or the failure was taken back, asks nothing: it is the failed question that is asked again, and
/// the newest question of the topic only when omp's record of it says it failed.
#[test]
fn a_press_on_try_again_that_comes_late_asks_nothing_for_a_question_that_has_its_answer() {
    let mut log = Log::default();
    told(&mut log, "t1", 1, vec![turn(0, "what is this", "It is a card.", Status::Complete)]);
    let mut ui = Ui::default();
    ui.show("t1");
    assert_eq!(ui.to_ask_again(&log), None, "an answered question is not asked again");
    // The failed question is what is asked again, of the topic that it went on from.
    ui.asked(&log, "and then?".to_string(), Some("t1".to_string()));
    assert!(ui.link_gone());
    assert_eq!(ui.to_ask_again(&log), Some(("and then?".to_string(), Some("t1".to_string()))));
    // Its record comes after all, and the press that was made on the frame before it asks nothing.
    told(&mut log, "t1", 1, vec![turn(1, "and then?", "It is another.", Status::Complete)]);
    ui.settle(&log);
    assert_eq!(ui.to_ask_again(&log), None, "the question has its answer now");
    // The record of a question that failed is the one that is asked again.
    told(&mut log, "t1", 1, vec![turn(2, "and why?", "", Status::Error)]);
    assert_eq!(ui.to_ask_again(&log), Some(("and why?".to_string(), Some("t1".to_string()))));
}
