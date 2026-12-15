//! `Stop waiting` on the line of a start that goes on (`chat::Input::StopWaiting`, which the window's line of the start offers from the tenth second): the first start of the agent is given up
//! at the press, as it is when its own time runs out, and the Thread says that it was the person's doing. It ends only the wait for the agent's first answers, `initialize` and the first
//! session, and never a turn that is on, an agent that is up or a session that is opened in a Thread that is up.

use super::*;

fn hello() -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "fake"}, "agentCapabilities": {"loadSession": true}, "authMethods": []}})
}

/// The words of the first note that the Thread was told as a failure.
fn failure(talk: &Talk) -> Option<String> {
    talk.chat.iter().find_map(|event| match event {
        chat::Event::Note { text, bad: true } => Some(text.clone()),
        _ => None,
    })
}

#[test]
fn a_press_before_the_agent_has_answered_initialize_ends_the_start_in_the_persons_words() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.later(Duration::from_secs(12));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None, "twelve seconds is inside the wait of a program on the disk");
    assert_eq!(failure(&talk), None);
    talk.says(chat::Input::StopWaiting);
    assert_eq!(talk.exit, Some(1), "the start ends at the press and not at the thirtieth second");
    let words = failure(&talk).expect("the Thread says why it ended");
    assert!(words.starts_with("you stopped waiting for"), "{words}");
    assert!(talk.chat.iter().any(|event| matches!(event, chat::Event::Over)), "the Thread is over, with the card that a start that did not come up has");
}

/// The start of a Thread walked with the clock of the page that waits for it (`wait_ladder`), by an agent that never answers: the page has no door before `DOOR_AT` and has it from then, while the
/// engine still waits, and the press at it ends the start in the person's words, as the engine's own end, later, does in its own: both leave the Thread over, for the card with its ways.
#[test]
fn an_agent_that_never_answers_is_walked_on_the_clock_of_the_page_and_ends_by_the_door_as_it_ends_by_its_bound() {
    use crate::wait_ladder::{DOOR_AT, Wait, Way, wait_ladder};
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    for secs in 1..DOOR_AT.as_secs() {
        talk.later(Duration::from_secs(1));
        talk.ev(Ev::Tick);
        assert_eq!(talk.exit, None, "at {secs} s the engine still waits");
        assert!(wait_ladder(Wait::Loading, Duration::from_secs(secs)).ways.is_empty(), "at {secs} s the page has no door yet");
    }
    talk.later(Duration::from_secs(1));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None, "the door comes while the engine still waits");
    // Mended to the new fact: the door of a start is the way that gives a start up (`StopWaiting`), where it was the `Stop` of the ladder.
    assert_eq!(wait_ladder(Wait::Loading, DOOR_AT).ways, [Way::StopWaiting]);
    talk.says(chat::Input::StopWaiting);
    assert_eq!(talk.exit, Some(1));
    assert!(failure(&talk).is_some_and(|words| words.starts_with("you stopped waiting for")), "{:?}", talk.chat);
    assert!(talk.chat.iter().any(|event| matches!(event, chat::Event::Over)));
    // Nobody presses: the engine's own bound ends it in its own words, with the same card.
    let mut waited = Talk::new(chatty());
    waited.ev(Ev::Start);
    waited.later(Duration::from_secs(31));
    waited.ev(Ev::Tick);
    assert_eq!(waited.exit, Some(1));
    assert!(failure(&waited).is_some_and(|words| !words.starts_with("you stopped waiting for")), "{:?}", waited.chat);
    assert!(waited.chat.iter().any(|event| matches!(event, chat::Event::Over)));
}

#[test]
fn a_press_while_the_session_is_asked_for_ends_the_start_too() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(hello());
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    talk.later(Duration::from_secs(11));
    talk.says(chat::Input::StopWaiting);
    assert_eq!(talk.exit, Some(1));
    assert!(failure(&talk).is_some_and(|words| words.starts_with("you stopped waiting for")), "{:?}", talk.chat);
}

#[test]
fn a_press_in_a_thread_that_goes_back_to_a_session_says_it_and_leaves_the_program_for_the_card() {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(hello());
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"]);
    talk.says(chat::Input::StopWaiting);
    assert!(failure(&talk).is_some_and(|words| words.starts_with("you stopped waiting for")), "{:?}", talk.chat);
    assert_eq!(talk.exit, None, "a Thread that goes back to a session stays, so that its card can offer the ways on from it");
}

#[test]
fn a_press_after_the_agent_is_up_ends_nothing() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.says(chat::Input::StopWaiting);
    assert_eq!(talk.exit, None);
    assert_eq!(failure(&talk), None, "{:?}", talk.chat);
}

#[test]
fn a_press_in_the_middle_of_a_turn_ends_nothing() {
    let mut talk = thread();
    talk.says(chat::Input::StopWaiting);
    assert_eq!(talk.exit, None);
    assert_eq!(failure(&talk), None, "{:?}", talk.chat);
}

#[test]
fn the_word_is_one_that_an_older_program_reads_as_a_line_it_does_not_know() {
    let written = serde_json::to_string(&chat::Input::StopWaiting).unwrap();
    assert_eq!(written, r#"{"t":"stop_waiting"}"#);
    assert_eq!(serde_json::from_str::<chat::Input>(&written).unwrap(), chat::Input::StopWaiting);
}
