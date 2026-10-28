//! What the Thread's log does with a question that is open when the program behind it ends (`Event::Over`), from the audit of the Thread's
//! states against the events that reach it. A turn that is stopped or fails answers every question that waits with no words (`Event::Done`);
//! the end of the program is the same for a question: nobody is left to hear the answer, so nothing waits for the person any more.

use super::*;

/// A Thread that is up, has been asked to run something and is asked a question of kind `what` (number 7) by the agent.
fn asked(what: AskKind) -> ChatLog {
    let mut log = ChatLog::default();
    let events = [
        Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Ask { id: 7, what, title: "Run cargo test?".into(), details: Vec::new(), offers: vec!["Allow once".into(), "Reject".into()], shape: Shape::default() },
    ];
    for event in events {
        log.apply(event);
    }
    assert!(log.asked().is_some(), "the question waits before anything ends");
    log
}

#[test]
fn a_question_that_waits_when_the_program_ends_is_answered_with_no_words_as_a_stopped_turn_answers_it() {
    for what in [AskKind::Permission, AskKind::Question, AskKind::Plan] {
        let mut log = asked(what);
        log.apply(Event::Over);
        assert!(log.over);
        assert!(log.asked().is_none(), "{what:?}: nothing waits for the person once the program is gone");
        let answer = log.items.iter().find_map(|item| match item {
            Item::Ask(ask) => Some(ask.answer.clone()),
            _ => None,
        });
        assert_eq!(answer, Some(Some(Answer { label: None, ok: false })), "{what:?}: the row is one that nobody answered");
        // The same end that a stopped turn has for it.
        let mut stopped = asked(what);
        stopped.apply(Event::Done { how: How::Stopped, words: "stopped".into(), secs: 1 });
        let stopped_answer = stopped.items.iter().find_map(|item| match item {
            Item::Ask(ask) => Some(ask.answer.clone()),
            _ => None,
        });
        assert_eq!(stopped_answer, Some(Some(Answer { label: None, ok: false })));
    }
}

#[test]
fn a_question_that_was_answered_keeps_its_words_when_the_program_ends() {
    let mut log = asked(AskKind::Permission);
    log.apply(Event::Answered { id: 7, label: Some("Allowed once".into()), ok: true });
    log.apply(Event::Over);
    let answer = log.items.iter().find_map(|item| match item {
        Item::Ask(ask) => ask.answer.clone(),
        _ => None,
    });
    assert_eq!(answer, Some(Answer { label: Some("Allowed once".into()), ok: true }), "the end of the program does not take back what the person said");
}

#[test]
fn the_end_told_again_to_a_window_that_comes_late_leaves_the_same_rows() {
    let events = vec![
        Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Ask { id: 7, what: AskKind::Question, title: "Which one?".into(), details: Vec::new(), offers: vec!["A".into(), "B".into()], shape: Shape::default() },
        Event::Note { text: "the agent ended (exit code 1)".into(), bad: true },
        Event::Over,
    ];
    let mut first = ChatLog::default();
    for event in events.clone() {
        first.apply(event);
    }
    // A window that comes later is told all of it again from the beginning, as `Event::Reset` says.
    let mut late = ChatLog::default();
    late.apply(Event::Reset);
    for event in events {
        late.apply(event);
    }
    assert_eq!(first.describe(), late.describe());
    assert!(late.asked().is_none());
}
