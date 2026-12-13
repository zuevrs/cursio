//! A starter that takes long to open its first session (Hermes Agent: ten to forty-four seconds between the question for the session and its answer, though it answers `initialize` in about a
//! second). What the Thread tells and what the agent is sent while it waits. The stand-in prints two lines, answers `initialize` at once and `session/new` after twelve seconds of the test's own
//! clock (`Talk::later`); no program runs. How the line of the start reads, and when its clock and its Stop waiting come, is the Thread's (`chat_ui::cards`, `chat_ui::start_card`).

use super::dialect_helpers::{ends_turn, say, thread_of};
use super::*;
use crate::vendors::VendorId;

/// How late the session of the stand-in comes.
const SLOW: Duration = Duration::from_secs(12);

/// The stand-in as far as the wait: started, its first line printed, `initialize` answered at once, its second line printed, and the session asked for.
fn waiting() -> Talk {
    let mut talk = Talk::new(thread_of(VendorId::Hermes));
    talk.ev(Ev::Start);
    talk.ev(Ev::Log("Syncing 14 packages".to_string()));
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {
        "protocolVersion": 1, "agentInfo": {"name": "hermes-agent", "version": "0.23.6"}, "agentCapabilities": {}, "authMethods": [],
    }}));
    talk.ev(Ev::Log("Opening the session".to_string()));
    assert_eq!(asked(&talk, "session/new"), 1, "the session is asked for as soon as `initialize` is answered: {:?}", talk.sent_methods());
    talk
}

/// How many times the agent was sent `method`.
fn asked(talk: &Talk, method: &str) -> usize {
    talk.sent_methods().iter().filter(|sent| *sent == method).count()
}

/// The clock goes on by `by` and the engine is ticked once.
fn tick_after(talk: &mut Talk, by: Duration) {
    talk.later(by);
    talk.ev(Ev::Tick);
}

/// What the Thread was told of the last line that the agent printed, in the order it was told.
fn printing_told(talk: &Talk) -> Vec<Option<String>> {
    talk.chat.iter().filter_map(|event| if let chat::Event::Printing { line } = event { Some(line.clone()) } else { None }).collect()
}

/// The words of the first note that the Thread was told as a failure.
fn failure(talk: &Talk) -> Option<String> {
    talk.chat.iter().find_map(|event| match event {
        chat::Event::Note { text, bad: true } => Some(text.clone()),
        _ => None,
    })
}

/// The words of the messages that the Thread was told of as the person said them, each with whether it was shown as waiting.
fn said_by_the_person(talk: &Talk) -> Vec<(String, bool)> {
    talk.chat
        .iter()
        .filter_map(|event| match event {
            chat::Event::User { text, queued, .. } => Some((text.clone(), *queued)),
            _ => None,
        })
        .collect()
}

/// The stand-in answers the session at last.
fn opens_the_session(talk: &mut Talk) {
    let id = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"sessionId": "s1"}}));
}

#[test]
fn a_session_that_comes_after_twelve_seconds_is_waited_for_with_the_newest_line_told_once_and_nothing_asked_twice() {
    let mut talk = waiting();
    tick_after(&mut talk, Duration::from_secs(7));
    assert_eq!(printing_told(&talk), [Some("Opening the session".to_string())], "the newest line that the program printed, once the wait is past its sixth second");
    tick_after(&mut talk, SLOW - Duration::from_secs(7));
    assert_eq!(printing_told(&talk).len(), 1, "the same line is not told again: {:?}", printing_told(&talk));
    assert_eq!((talk.exit, failure(&talk)), (None, None), "twelve seconds for a session is no failure");
    assert_eq!((asked(&talk, "initialize"), asked(&talk, "session/new")), (1, 1), "nothing is asked of the agent again while it is slow: {:?}", talk.sent_methods());
    assert!(!talk.chat.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "the Thread is not ready before the session is open: {:?}", talk.chat);

    opens_the_session(&mut talk);
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "and it is ready when the session opens");
}

#[test]
fn the_slowest_session_that_hermes_was_seen_to_take_is_still_inside_the_wait() {
    // Forty-four seconds was the longest of the starts that were measured; the wait for a session is two minutes (`SESSION_WITHIN`) or what the card of the agent says where that is more.
    let mut talk = waiting();
    for _ in 0..4 {
        tick_after(&mut talk, Duration::from_secs(11));
    }
    assert_eq!((talk.exit, failure(&talk)), (None, None), "forty-four seconds in: {:?}", talk.chat);
    opens_the_session(&mut talk);
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })));
}

#[test]
fn words_said_while_the_session_is_asked_for_are_shown_waiting_and_go_once_each_in_order_when_it_opens() {
    let mut talk = waiting();
    say(&mut talk, "first");
    say(&mut talk, "second");
    assert_eq!(said_by_the_person(&talk), [("first".to_string(), true), ("second".to_string(), true)], "the field takes them at once, and the Thread shows them as waiting");
    tick_after(&mut talk, SLOW);
    assert_eq!(prompts_sent(&talk), Vec::<String>::new(), "an agent that has no session is sent nothing, however long it takes");

    opens_the_session(&mut talk);
    assert_eq!(prompts_sent(&talk), ["first"], "the first goes once, as the session opens");
    assert_eq!(talk.engine.waiting(), ["second"], "and the second waits for the end of the first turn");
    ends_turn(&mut talk, "end_turn");
    assert_eq!(prompts_sent(&talk), ["first", "second"], "then the second goes, once");
    ends_turn(&mut talk, "end_turn");
    tick_after(&mut talk, Duration::from_secs(30));
    assert_eq!(prompts_sent(&talk), ["first", "second"], "and nothing is said again after both turns");
}

#[test]
fn a_stop_while_the_session_is_awaited_ends_the_start_in_the_persons_words_and_sends_what_waited_nowhere() {
    let mut talk = waiting();
    say(&mut talk, "first");
    tick_after(&mut talk, Duration::from_secs(11));
    assert_eq!(talk.exit, None, "eleven seconds of a slow starter are no end");
    talk.says(chat::Input::StopWaiting);
    assert_eq!(talk.exit, Some(1), "the start ends at the press and not when its own time runs out");
    assert!(failure(&talk).is_some_and(|words| words.starts_with("you stopped waiting for")), "{:?}", talk.chat);
    assert!(talk.chat.iter().any(|event| matches!(event, chat::Event::Over)), "the Thread is over, with the card of a start that did not come up");
    assert_eq!(prompts_sent(&talk), Vec::<String>::new(), "what waited was never sent to an agent that has no session");
}
