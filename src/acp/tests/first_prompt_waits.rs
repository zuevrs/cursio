//! The first message of a helper stands in its window at once (b1798): a Thread that is started with words to say (`--prompt` or `--prompt-file`, which is what a Manager's
//! `agent start --prompt` gives a helper) tells its window those words with its start, as the row of a message that waits, and no longer shows an empty Thread until the agent
//! is up and its turn begins. The turn that says them is that row and makes no second.

use super::*;
use crate::chat::{ChatLog, Early};

const TASK: &str = "Fix the build of the docs, then say what you changed";

fn helper(prompt: Option<&str>) -> Talk {
    Talk::new(Options { prompt: prompt.map(str::to_string), chat: true, name: Some("Helper".to_string()), ..options(true) })
}

/// What a window that was there from the start has made of what it was told so far.
fn window_of(talk: &Talk) -> ChatLog {
    let mut log = ChatLog::default();
    for event in &talk.chat {
        log.apply(event.clone());
    }
    log
}

/// What the window was told of a first message that waits.
fn early(talk: &Talk) -> Vec<&chat::Event> {
    talk.chat.iter().filter(|event| matches!(event, chat::Event::Early { .. })).collect()
}

#[test]
fn a_thread_that_holds_its_first_message_tells_it_to_its_window_with_its_start_before_the_agent_is_up() {
    let mut talk = helper(Some(TASK));
    talk.ev(Ev::Start);
    assert_eq!(early(&talk), [&chat::Event::Early { text: TASK.to_string() }], "told once: {:?}", talk.chat);
    assert!(matches!(talk.chat.first(), Some(chat::Event::Hello { ready: false, .. })), "a window takes what begins with Hello as the whole: {:?}", talk.chat);
    assert!(talk.sent.iter().all(|line| line["method"] != "session/prompt"), "the agent is not up and has been told nothing: {:?}", talk.sent_methods());
    let log = window_of(&talk);
    let at = log.early_row().expect("the message stands as a row before the agent is up");
    assert!(matches!(&log.items[at], chat::Item::User { text, queued: false, .. } if text == TASK), "{:?}", log.items);
    assert_eq!(log.early_mark(at), Some(Early::Waits), "it is marked as a message that waits");
}

#[test]
fn the_turn_that_says_the_first_message_is_the_row_that_waited_and_makes_no_second() {
    let mut talk = helper(Some(TASK));
    talk.up();
    assert!(talk.sent_methods().contains(&"session/prompt".to_string()), "the turn began: {:?}", talk.sent_methods());
    let log = window_of(&talk);
    let users = log.items.iter().filter(|item| matches!(item, chat::Item::User { .. })).count();
    assert_eq!(users, 1, "one row for the message: {:?}", log.items);
    assert_eq!(log.early_row(), None, "its wait is over once the agent has told it");
}

#[test]
fn a_thread_with_no_words_to_say_or_one_that_goes_back_to_a_session_tells_its_window_no_waiting_row() {
    for (prompt, resume) in [(None, None), (Some("  \n"), None), (Some(TASK), Some("s9"))] {
        let mut talk = Talk::new(Options {
            prompt: prompt.map(str::to_string),
            resume: resume.map(str::to_string),
            chat: true,
            name: Some("Helper".to_string()),
            ..options(true)
        });
        talk.ev(Ev::Start);
        assert!(early(&talk).is_empty(), "{prompt:?} {resume:?}: {:?}", talk.chat);
    }
}
