//! What a review that goes on does next, as data (item 3 of `build235_review_with_another_agent`): the brief goes once, when the reviewer is up and the brief is made; a
//! reviewer that failed ends the review with its reason; and the end of the reviewer's turn is an answer or a failure in words.

use super::run::{Move, answer_of, ended_with, next};
use crate::chat::{ChatLog, Event, How};
use crate::chat_ui::side::Phase;

fn log_of(events: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

fn hello() -> Event {
    Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("rev-1".into()) }
}

fn brief(queued: bool) -> Event {
    Event::User { text: "What the person asked:\nfix it".into(), queued, files: Vec::new() }
}

#[test]
fn the_brief_goes_once_when_the_reviewer_is_up_and_the_brief_is_made() {
    // Not before the reviewer is up, and not before the brief is made.
    assert_eq!(next(&Phase::Starting, true, false, None, ""), Move::Wait);
    assert_eq!(next(&Phase::Ready, false, false, None, ""), Move::Wait);
    // Up and made: it goes.
    assert_eq!(next(&Phase::Ready, true, false, None, ""), Move::SendBrief);
    // Once it was sent it is never sent again, whatever the phase says.
    for phase in [Phase::Ready, Phase::Asking] {
        assert_eq!(next(&phase, true, true, None, ""), Move::Wait);
    }
}

#[test]
fn a_reviewer_that_failed_ends_the_review_with_its_reason_whatever_was_sent() {
    for sent in [false, true] {
        assert_eq!(
            next(&Phase::Failed("it did not open within a minute.".into()), true, sent, None, ""),
            Move::Failed("it did not open within a minute".to_string())
        );
    }
}

#[test]
fn the_end_of_the_reviewers_turn_is_an_answer_where_it_said_something_and_a_failure_in_words_where_it_did_not() {
    let fine = (How::Fine, String::new());
    assert_eq!(next(&Phase::Ready, true, true, Some(&fine), "It misses a check."), Move::Answered);
    assert_eq!(next(&Phase::Ready, true, true, Some(&fine), "  \n"), Move::Failed("it said nothing".to_string()));
    let stopped = (How::Stopped, String::new());
    assert_eq!(next(&Phase::Ready, true, true, Some(&stopped), "half"), Move::Failed("it stopped before it was done".to_string()));
    let said = (How::Failed, "Usage limit reached.".to_string());
    assert_eq!(next(&Phase::Ready, true, true, Some(&said), ""), Move::Failed("Usage limit reached".to_string()));
    assert_eq!(next(&Phase::Ready, true, true, Some(&(How::Failed, String::new())), ""), Move::Failed("it failed".to_string()));
    // While its turn goes on there is nothing to do.
    assert_eq!(next(&Phase::Asking, true, true, None, "so far"), Move::Wait);
}

#[test]
fn the_reviewers_turn_ends_at_the_footer_after_the_brief_and_not_before_the_brief_was_taken() {
    // The brief waits for the mode (a queued message): the turn has not begun, and a footer cannot be of it.
    let waiting = log_of(vec![hello(), brief(true)]);
    assert_eq!(ended_with(&waiting), None);
    // Taken, answered, done.
    let done = log_of(vec![
        hello(),
        brief(false),
        Event::Started,
        Event::Said { text: "One finding.".into(), fresh: true },
        Event::Said { text: "Another.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]);
    assert_eq!(ended_with(&done), Some((How::Fine, "done".to_string())));
    assert_eq!(answer_of(&done), "One finding.\n\nAnother.", "the messages of the turn, a blank line between them");
    // Still writing: no footer yet.
    let writing = log_of(vec![hello(), brief(false), Event::Started, Event::Said { text: "So far".into(), fresh: true }]);
    assert_eq!(ended_with(&writing), None);
}
