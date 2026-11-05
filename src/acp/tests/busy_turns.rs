//! An agent that answers a prompt with `session_busy` (`build140_switch_text_and_agent_faults` t4, b849): omp's adapter types the refusal of a prompt
//! that comes while a turn of omp's own still runs (an autonomous one, or one that has not settled) as JSON-RPC's `-32003` with
//! `data.reason = "session_busy"`, and the agent has taken nothing of the message. The engine waits 300 ms and sends the same message once more,
//! three times at the most, with nothing said to the window meanwhile; the fourth refusal is the turn's error, in the window's words. The message
//! is in the Thread once (one row, no `Started` for a try) and goes to the agent as often as it was refused, and the agent that did anything in the
//! turn is never sent it again. The wait is a quiet one of the same kind as the wait of `retry_turns`, with a clock of its own that the test moves.

use super::*;

fn on() -> bool {
    true
}

fn off() -> bool {
    false
}

/// A Thread, up and ready, whose engine sends a failed turn again as the setting `by` says (the busy wait does not ask it).
fn thread_with(by: fn() -> bool) -> Talk {
    let mut talk = Talk::new(chatty());
    talk.engine.tries_again_by(by, None);
    talk.up();
    talk.heard();
    talk
}

fn say(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: vec![] });
}

/// What omp says to a prompt that comes while its session is busy: the code, the reason beside it and its hint.
fn busy(talk: &mut Talk) {
    let id = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {
        "code": -32003,
        "message": "Agent is busy: cannot start a new prompt while a turn is running",
        "data": {"reason": "session_busy", "hint": "steer|followUp|wait"},
    }}));
}

fn finish(talk: &mut Talk) {
    let id = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
}

/// Lets `by` pass, and the engine is ticked once (each event that the harness hears is 50 ms of its clock).
fn pass(talk: &mut Talk, by: Duration) {
    talk.later(by);
    talk.ev(Ev::Tick);
}

fn dones(told: &[chat::Event]) -> Vec<(chat::How, String)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Done { how, words, .. } => Some((*how, words.clone())),
            _ => None,
        })
        .collect()
}

/// What a window would show of the wait: the tries, the notes and anything that starts or says a message.
fn is_quiet(told: &[chat::Event]) -> bool {
    !told.iter().any(|event| matches!(event, chat::Event::Retrying { .. } | chat::Event::Note { .. } | chat::Event::Started | chat::Event::User { .. } | chat::Event::Done { .. }))
}

const WORDS_END: &str = "is still busy with a turn of its own: try again in a moment";

#[test]
fn a_prompt_that_meets_a_busy_session_is_sent_again_after_300_ms_with_nothing_said_and_the_message_is_in_the_thread_once() {
    let mut talk = thread_with(on);
    let mut all = Vec::new();
    say(&mut talk, "fix the build");
    all.extend(talk.heard());
    assert_eq!(prompts_sent(&talk), ["fix the build"]);
    let first = last_id(&talk);

    busy(&mut talk);
    let told = talk.heard();
    assert!(is_quiet(&told), "nothing is said of a busy session while it is asked again: {told:?}");
    all.extend(told);
    assert!(talk.engine.waits_to_retry() && !talk.engine.is_at_rest(), "the turn is still at work, and waits");
    assert_eq!(prompts_sent(&talk), ["fix the build"], "nothing is sent while it waits");

    // Each event that the harness hears is 50 ms: 240 and the tick are 290 ms after the refusal, and 10 more and the tick are 350.
    pass(&mut talk, Duration::from_millis(240));
    assert_eq!(prompts_sent(&talk).len(), 1, "one try is not made before its time");
    pass(&mut talk, Duration::from_millis(10));
    assert_eq!(prompts_sent(&talk), ["fix the build", "fix the build"]);
    assert_ne!(last_id(&talk), first, "it is another request of the same turn");
    all.extend(talk.heard());

    finish(&mut talk);
    all.extend(talk.heard());
    assert_eq!(all.iter().filter(|event| matches!(event, chat::Event::User { .. })).count(), 1, "one row for the message, whatever the tries: {all:?}");
    assert_eq!(all.iter().filter(|event| matches!(event, chat::Event::Started)).count(), 1, "one start, not one for each try: {all:?}");
    assert_eq!(dones(&all).iter().map(|done| done.0).collect::<Vec<_>>(), [chat::How::Fine], "the turn ends as any does, with no word of the refusal: {all:?}");
    assert!(!all.iter().any(|event| matches!(event, chat::Event::Retrying { .. } | chat::Event::Note { .. })), "{all:?}");
    assert!(talk.engine.is_at_rest());
}

#[test]
fn the_tries_are_sent_as_they_were_and_the_fourth_refusal_ends_the_turn_in_the_windows_words_with_no_fifth_send() {
    let mut talk = thread_with(on);
    // The window has been told that the agent is ready (`thread_with` did not keep it) and then what follows.
    let mut log = chat::ChatLog::default();
    log.apply(chat::Event::Hello { who: "Fake Agent 1.2".into(), cwd: "/work/project".into(), ready: true, session: None });
    say(&mut talk, "fix the build");
    for event in talk.heard() {
        log.apply(event);
    }
    for sent in 1..=3 {
        busy(&mut talk);
        let told = talk.heard();
        assert!(is_quiet(&told), "refusal {sent}: {told:?}");
        pass(&mut talk, Duration::from_millis(300));
        assert_eq!(prompts_sent(&talk).len(), sent + 1, "after refusal {sent} the message goes again");
        assert!(talk.sent.last().unwrap()["params"]["prompt"] == talk.sent[talk.sent.len() - 2]["params"]["prompt"], "the same content");
        for event in talk.heard() {
            log.apply(event);
        }
    }
    // The fourth refusal is the last: the turn ends with the failure, and the line is the window's, not the agent's.
    busy(&mut talk);
    let told = talk.heard();
    let done = dones(&told);
    assert_eq!(done.len(), 1, "{told:?}");
    assert_eq!(done[0].0, chat::How::Failed, "{told:?}");
    let who = done[0].1.strip_suffix(WORDS_END).unwrap_or_else(|| panic!("the window's words: {:?}", done[0].1)).trim();
    assert!(!who.is_empty() && !done[0].1.contains("-32003") && !done[0].1.contains("session_busy"), "{:?}", done[0].1);
    pass(&mut talk, Duration::from_secs(60));
    assert_eq!(prompts_sent(&talk).len(), 4, "the message went four times in all and no more: {:?}", talk.sent_methods());
    assert!(talk.engine.is_at_rest() && !talk.engine.waits_to_retry());
    // It is the turn's failure as any is: the Thread can offer Try again, which says the message once more.
    for event in told {
        log.apply(event);
    }
    assert!(log.retry().is_some(), "the person can still press Try again");
}

#[test]
fn the_busy_tries_do_not_wait_for_the_setting_of_the_other_tries() {
    // The other tries are the person's setting; a message that the agent did not take at all is not one of them.
    let mut talk = thread_with(off);
    say(&mut talk, "fix the build");
    talk.heard();
    busy(&mut talk);
    assert!(talk.engine.waits_to_retry(), "it waits though the setting is off");
    pass(&mut talk, Duration::from_millis(300));
    assert_eq!(prompts_sent(&talk), ["fix the build", "fix the build"]);
}

#[test]
fn what_the_agent_streams_in_the_wait_is_its_own_turn_and_does_not_end_the_wait_or_count_as_an_answer() {
    let mut talk = thread_with(on);
    say(&mut talk, "fix the build");
    talk.heard();
    busy(&mut talk);
    talk.heard();
    // The turn that makes the session busy goes on telling what it does, which is not the answer to this message.
    talk.update(said("working on something of my own"));
    pass(&mut talk, Duration::from_millis(300));
    assert_eq!(prompts_sent(&talk), ["fix the build", "fix the build"], "the message is still sent again");
}

#[test]
fn an_agent_that_did_anything_before_it_said_busy_is_never_sent_the_message_again() {
    let mut talk = thread_with(on);
    say(&mut talk, "fix the build");
    talk.heard();
    talk.update(said("on it"));
    busy(&mut talk);
    let told = talk.heard();
    assert!(!talk.engine.waits_to_retry(), "{told:?}");
    assert_eq!(dones(&told).len(), 1, "{told:?}");
    pass(&mut talk, Duration::from_secs(5));
    assert_eq!(prompts_sent(&talk).len(), 1, "the message was not said a second time: {:?}", talk.sent_methods());
}

#[test]
fn a_code_that_is_not_busy_is_not_taken_for_it_and_ends_the_turn_as_it_did() {
    for (code, message, data) in [
        (-32003, "Resource unavailable", None),
        (-32003, "Permission denied", Some(json!({"reason": "permissions"}))),
        (-32603, "Internal error", None),
        (-32000, "Something else", Some(json!({"reason": "other"}))),
    ] {
        let mut talk = thread_with(off);
        say(&mut talk, "fix the build");
        talk.heard();
        let id = last_id(&talk);
        let mut error = json!({"code": code, "message": message});
        if let Some(data) = data {
            error["data"] = data;
        }
        talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": error}));
        let told = talk.heard();
        assert!(!talk.engine.waits_to_retry(), "{code} {message}: {told:?}");
        assert_eq!(dones(&told).len(), 1, "{code} {message}: {told:?}");
        assert_eq!(prompts_sent(&talk).len(), 1, "{code} {message}");
    }
}

#[test]
fn a_stop_in_the_wait_ends_it_and_sends_nothing_more() {
    let mut talk = thread_with(on);
    say(&mut talk, "fix the build");
    talk.heard();
    busy(&mut talk);
    talk.heard();
    talk.says(chat::Input::Cancel);
    let told = talk.heard();
    assert_eq!(dones(&told).len(), 1, "the turn ends: {told:?}");
    assert!(!talk.engine.waits_to_retry() && talk.engine.is_at_rest());
    pass(&mut talk, Duration::from_secs(5));
    assert_eq!(prompts_sent(&talk), ["fix the build"], "nothing is sent after a Stop");
}

#[test]
fn a_message_said_in_the_wait_goes_first_and_the_one_that_was_refused_is_not_sent_behind_it() {
    let mut talk = thread_with(on);
    say(&mut talk, "fix the build");
    talk.heard();
    busy(&mut talk);
    talk.heard();
    say(&mut talk, "never mind, run the tests");
    assert_eq!(prompts_sent(&talk), ["fix the build", "never mind, run the tests"], "the new message goes, and the refused one is not sent again");
    pass(&mut talk, Duration::from_secs(5));
    assert_eq!(prompts_sent(&talk).len(), 2, "{:?}", talk.sent_methods());
}

#[test]
fn the_busy_tries_are_counted_apart_from_the_waits_of_8_16_and_32_seconds() {
    let mut talk = thread_with(on);
    say(&mut talk, "fix the build");
    talk.heard();
    // Two refusals and their tries.
    for _ in 0..2 {
        busy(&mut talk);
        pass(&mut talk, Duration::from_millis(300));
        talk.heard();
    }
    // Then the service fails the third try the way that overloaded services do: the first of the table's waits, 8 s, which is told.
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "529 overloaded_error: Overloaded"}}));
    let told = talk.heard();
    let tries: Vec<(u32, u32, Option<u64>)> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::Retrying { attempt, of, left } => Some((*attempt, *of, *left)),
            _ => None,
        })
        .collect();
    assert_eq!(tries, [(1, 3, Some(8))], "the table starts from its first try: {told:?}");
}
