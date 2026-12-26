//! OpenCode 2 waits before it asks its provider again and says each wait in a `session_info_update` (2.4.4, with the provider's address refused; the frames are the ones of a real run, with the
//! session shortened). The Thread says the wait on its working line, so that the minute and a half before the turn fails is not a silence. No real agent runs here.

use super::*;

/// The update that the real 2.4.4 sent for an attempt, with `next` as the time of the one after it.
fn waits(attempt: u64, next: &str) -> Value {
    json!({"sessionUpdate": "session_info_update", "_meta": {"opencode/retry": {
        "attempt": attempt, "nextRetryAt": next,
        "error": {"type": "provider.transport", "message": "ECONNREFUSED: Unable to connect. Is the computer able to access the url?"}
    }}})
}

/// A Thread of `program` that is at work on a message.
fn at_work(program: &str) -> Talk {
    let mut talk = Talk::new(Options { command: vec![program.into(), "acp".into()], ..chatty() });
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "hello".into(), files: vec![] });
    talk.heard();
    talk
}

/// The thoughts among what the window was told: where an agent's wait is carried to it.
fn thoughts(told: &[chat::Event]) -> Vec<&str> {
    told.iter().filter_map(|event| if let chat::Event::Thought { text } = event { Some(text.as_str()) } else { None }).collect()
}

/// The log of a turn that is at work, after it was told `told`.
fn log_after(told: &[chat::Event]) -> chat::ChatLog {
    let mut log = chat::ChatLog::default();
    let begun = [chat::Event::User { text: "hello".into(), queued: false, files: Vec::new() }, chat::Event::Started, chat::Event::Working { doing: None, secs: 0 }];
    for event in begun.iter().chain(told) {
        log.apply(event.clone());
    }
    log
}

#[test]
fn the_wait_of_opencode_2_is_told_to_the_window_and_the_thread_says_it_on_its_working_line() {
    let mut talk = at_work("opencode");
    talk.update(waits(2, "2999-01-01T00:00:00Z"));
    let told = talk.heard();
    assert_eq!(
        thoughts(&told),
        ["[Retrying (2/0) in 600000ms: ECONNREFUSED: Unable to connect. Is the computer able to access the url?]"],
        "{told:?}"
    );
    let log = log_after(&told);
    let notice = log.retry.as_ref().unwrap_or_else(|| panic!("the log holds the wait: {:?}", log.describe()));
    assert_eq!(notice.line(), "The provider did not answer. Trying again in 600 s (attempt 2).");
    assert_eq!(notice.why().as_deref(), Some("ECONNREFUSED: Unable to connect. Is the computer able to access the url?"), "the tooltip");
    assert!(!log.items.iter().any(|item| matches!(item, chat::Item::Thought(_))), "no row of thought: {:?}", log.items);

    // The next attempt takes the place of that one, and a time that is already past is told as the shortest wait.
    talk.update(waits(3, "2020-01-01T00:00:00Z"));
    let later = talk.heard();
    let both: Vec<chat::Event> = told.into_iter().chain(later).collect();
    let log = log_after(&both);
    assert_eq!(log.retry.as_ref().map(|notice| notice.line()).as_deref(), Some("The provider did not answer. Trying again in 1 s (attempt 3)."));
}

#[test]
fn the_end_of_a_wait_and_the_same_words_from_another_agent_tell_the_window_nothing() {
    let mut talk = at_work("opencode");
    talk.update(json!({"sessionUpdate": "session_info_update", "_meta": {"opencode/retry": null}}));
    talk.update(json!({"sessionUpdate": "session_info_update", "title": "A title"}));
    let told = talk.heard();
    assert!(thoughts(&told).is_empty(), "the end of a wait is no news, the next word of the agent takes the line away: {told:?}");
    assert_eq!(log_after(&told).retry, None);

    let mut other = at_work("hermes");
    other.update(waits(2, "2999-01-01T00:00:00Z"));
    let told = other.heard();
    assert!(thoughts(&told).is_empty(), "the words are OpenCode's and nobody else's: {told:?}");
}

#[test]
fn provider_backoff_does_not_start_a_second_retry_loop() {
    let mut talk = at_work("opencode");
    talk.engine.tries_again_by(|| true, None);
    talk.update(waits(2, "2020-01-01T00:00:00Z"));
    talk.update(json!({"sessionUpdate":"session_info_update","_meta":{"opencode/retry":null}}));
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc":"2.0","id":id,"error":{"code":-32603,"message":"fetch failed"}}));
    assert!(talk.engine.is_at_rest());
    assert_eq!(prompts_sent(&talk).len(), 1);
}
