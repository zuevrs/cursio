//! A turn that fails in a way that may pass is sent again by itself (`build53_retry_after_failure`): the engine's part, with a window that is
//! told. What may be sent again is `engine/retry.rs`'s own tests; this is what the engine does with the verdict: the wait and what is told
//! of it, the new send as it was, a Stop and a message in the wait, a window that comes late, the switch, and the turns that are never sent again.

use super::*;
use crate::acp::engine::Pace;

fn on() -> bool {
    true
}

fn off() -> bool {
    false
}

/// A Thread whose engine sends a failed turn again, up and ready.
fn thread() -> Talk {
    let mut talk = Talk::new(chatty());
    talk.engine.tries_again_by(on, None);
    talk.up();
    talk.heard();
    talk
}

fn say(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: vec![] });
}

/// The agent fails the request that is at work with `message`, as an internal error.
fn fail(talk: &mut Talk, message: &str) {
    let id = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": message}}));
}

/// The agent ends the request that is at work well.
fn finish(talk: &mut Talk) {
    let id = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
}

/// Lets `by` pass, and the engine is ticked once.
fn pass(talk: &mut Talk, by: Duration) {
    talk.later(by);
    talk.ev(Ev::Tick);
}

fn tries(told: &[chat::Event]) -> Vec<(u32, u32, Option<u64>)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Retrying { attempt, of, left } => Some((*attempt, *of, *left)),
            _ => None,
        })
        .collect()
}

const OVERLOADED: &str = "529 overloaded_error: Overloaded";

/// Enough time for the first wait to be over whatever the Thread's session moved it to: 8 s and a fifth of it, to whole seconds.
const FIRST_OVER: Duration = Duration::from_secs(10);

/// What the clock of a `Talk` goes forward by with every event it hears (`Talk::ev`), the tick that ends a `pass` among them.
const EVENT: Duration = Duration::from_millis(50);

/// A pass that ends one second short of a wait that was told as `wait` whole seconds, and no more: the tick that ends it adds `EVENT`, so that is taken off, or a wait that is a hair over the second before
/// (30.006 s, told as 31) would be over by the tick alone.
fn short_of(wait: u64) -> Duration {
    Duration::from_secs(wait - 1) - EVENT
}

/// The whole seconds that a window may be told for the wait before try `attempt` (from 1): the table's wait (8, 16 or 32 s) moved by up to a fifth either way for the Thread's session
/// (`retry::spread`), a part of a second counting for one.
fn told_span(attempt: u32) -> std::ops::RangeInclusive<u64> {
    match attempt {
        1 => 7..=10,
        2 => 13..=20,
        _ => 26..=39,
    }
}

/// The seconds that the one wait in `told` says it is, for try `attempt`: they lie within what the table allows (`told_span`). A wait that is `n` seconds told is over after `n` seconds and not
/// yet after `n - 1`, whatever the part of a second that it really is.
fn told_wait(told: &[chat::Event], attempt: u32) -> u64 {
    let tried = tries(told);
    assert_eq!(tried.len(), 1, "one wait is told: {told:?}");
    let (at, of, left) = tried[0];
    assert_eq!((at, of), (attempt, 3), "{told:?}");
    let left = left.unwrap_or_else(|| panic!("the wait has its seconds: {told:?}"));
    assert!(told_span(attempt).contains(&left), "try {attempt}: {left} s is not the table's wait moved by a fifth: {told:?}");
    left
}

#[test]
fn a_turn_that_fails_before_the_agent_said_anything_waits_and_is_then_sent_again_as_it_was() {
    let mut talk = thread();
    say(&mut talk, "fix the build");
    talk.heard();
    assert_eq!(prompts_sent(&talk), ["fix the build"]);
    let first = last_id(&talk);

    fail(&mut talk, OVERLOADED);
    let told = talk.heard();
    let wait = told_wait(&told, 1);
    assert!(dones(&told).is_empty(), "the turn is not over: no footer, no card: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Started | chat::Event::User { .. })), "no new row and no new start: {told:?}");
    assert_eq!(prompts_sent(&talk), ["fix the build"], "nothing is sent while it waits");
    assert!(talk.engine.waits_to_retry() && !talk.engine.is_at_rest(), "it is still at work, and waits");

    // Before its time nothing goes; at its time the same message goes, as a new request.
    pass(&mut talk, short_of(wait));
    assert_eq!(prompts_sent(&talk), ["fix the build"]);
    pass(&mut talk, Duration::from_secs(1));
    assert_eq!(prompts_sent(&talk), ["fix the build", "fix the build"]);
    assert_ne!(last_id(&talk), first, "it is another request of the turn");
    assert_eq!(talk.sent.last().unwrap()["params"]["prompt"], talk.sent[talk.sent.len() - 2]["params"]["prompt"], "the same content");
    let told = talk.heard();
    assert_eq!(tries(&told).last(), Some(&(1, 3, None)), "the try is at work: {told:?}");
    assert!(dones(&told).is_empty() && !told.iter().any(|event| matches!(event, chat::Event::Started)), "{told:?}");

    // It goes well: the turn ends as any does, with no word of the failure.
    finish(&mut talk);
    let told = talk.heard();
    assert_eq!(dones(&told).len(), 1, "{told:?}");
    assert_eq!(dones(&told)[0].0, chat::How::Fine, "{told:?}");
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    assert!(log.retrying.is_none() && log.working.is_none(), "nothing of the tries is left once the turn is over");
}

#[test]
fn the_waits_are_8_16_and_32_seconds_each_moved_by_a_fifth_at_the_most_and_then_the_card_of_today_stays() {
    // MENDED to the new fact: a Thread waits the table's 8, 16 and 32 s moved by up to a fifth either way for its session (`retry::spread`), so the seconds told are read, within what the table allows, and the
    // clock is let go by them: one second short of what was told nothing goes, and at it the message does.
    let mut talk = thread();
    // The window has been told that the agent is ready (`thread` did not keep it) and then what follows.
    let mut log = chat::ChatLog::default();
    log.apply(chat::Event::Hello { who: "Fake Agent 1.2".into(), cwd: "/work/project".into(), ready: true, session: None });
    say(&mut talk, "again and again");
    for event in talk.heard() {
        log.apply(event);
    }
    for attempt in 1..=3 {
        fail(&mut talk, "Connection reset by peer (ECONNRESET)");
        let told = talk.heard();
        let wait = told_wait(&told, attempt);
        // MENDED to the new fact: this Thread's third wait is 30.006 s (the table's 32 s moved by its session) and is told as 31, and the 50 ms that the tick of a pass adds was enough to end it one second short of
        // what was told; the pass takes the tick off (`short_of`).
        pass(&mut talk, short_of(wait));
        assert_eq!(prompts_sent(&talk).len(), attempt as usize, "one second short of {wait} s nothing goes");
        pass(&mut talk, Duration::from_secs(1));
        assert_eq!(prompts_sent(&talk).len(), attempt as usize + 1, "after {wait} s it goes");
        for event in talk.heard() {
            log.apply(event);
        }
    }
    // The third try fails too: the turn ends with the card that it would have ended with, and no fourth try is made.
    fail(&mut talk, "Connection reset by peer (ECONNRESET)");
    let told = talk.heard();
    assert!(tries(&told).is_empty(), "{told:?}");
    assert_eq!(dones(&told), [(chat::How::Failed, "it failed: Connection reset by peer (ECONNRESET)".to_string())], "{told:?}");
    pass(&mut talk, Duration::from_secs(120));
    assert_eq!(prompts_sent(&talk).len(), 4, "the message went four times in all and no more: {:?}", talk.sent_methods());
    assert!(talk.engine.is_at_rest());
    for event in told {
        log.apply(event);
    }
    assert!(log.retry().is_some(), "the person can still press Try again");
}

#[test]
fn the_wait_is_counted_down_one_whole_second_at_a_time_and_each_second_is_told_once() {
    let mut talk = thread();
    say(&mut talk, "count");
    talk.heard();
    fail(&mut talk, OVERLOADED);
    let mut left = tries(&talk.heard()).iter().filter_map(|(_, _, left)| *left).collect::<Vec<_>>();
    // MENDED to the new fact: the wait is the table's 8 s moved by the Thread's session (`retry::spread`), so the count begins at the seconds that were told first, within what the table allows, and goes down
    // by one to the last.
    let first = *left.first().expect("the wait says its seconds as it begins");
    assert!(told_span(1).contains(&first), "{left:?}");
    // Ticks every 250 ms for the whole wait (the engine is ticked about so often): the seconds that are left come once each, going down.
    for _ in 0..60 {
        pass(&mut talk, Duration::from_millis(200));
        left.extend(tries(&talk.heard()).iter().filter_map(|(_, _, left)| *left));
        if prompts_sent(&talk).len() > 1 {
            break;
        }
    }
    assert_eq!(left, (1..=first).rev().collect::<Vec<_>>(), "{left:?}");
    assert_eq!(prompts_sent(&talk).len(), 2);
}

/// The seconds that a window is told for the first wait of a Thread whose session is `session`, the Thread having just met the overload.
fn first_wait_of(session: &str) -> u64 {
    let mut talk = Talk::new(chatty());
    talk.engine.tries_again_by(on, None);
    talk.up_saying(json!({"sessionId": session}));
    talk.heard();
    say(&mut talk, "go");
    talk.heard();
    fail(&mut talk, OVERLOADED);
    told_wait(&talk.heard(), 1)
}

#[test]
fn threads_of_one_agent_that_fail_together_wait_different_times_and_one_thread_waits_the_same_each_time() {
    // What is read is whole seconds, four of them at the most (7 to 10), so the Threads are many; their sessions differ, and so their waits do. The same session in another engine is told the same.
    let sessions: Vec<String> = (0..24).map(|n| format!("session-{n}")).collect();
    let waits: Vec<u64> = sessions.iter().map(|id| first_wait_of(id)).collect();
    let distinct: std::collections::BTreeSet<u64> = waits.iter().copied().collect();
    assert!(distinct.len() >= 3, "twenty-four Threads that failed together are told {} different waits in whole seconds: {waits:?}", distinct.len());
    for (id, wait) in sessions.iter().zip(&waits).take(4) {
        assert_eq!(first_wait_of(id), *wait, "{id} waits the same each time");
    }
}

#[test]
fn a_turn_that_did_something_is_not_sent_again() {
    let beginnings = [
        ("a word", said("I will look at it")),
        ("a thought", json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "hmm"}})),
        ("a call of a tool", call("c1", "Read file", "read", "in_progress")),
        ("a plan", json!({"sessionUpdate": "plan", "entries": [{"content": "look", "priority": "medium", "status": "pending"}]})),
        // What an agent of an unknown kind says is work too: not to know it is the safe side.
        ("an update of a kind nobody knows", json!({"sessionUpdate": "something_new"})),
    ];
    for (what, update) in beginnings {
        let mut talk = thread();
        say(&mut talk, "go");
        talk.update(update);
        talk.heard();
        fail(&mut talk, OVERLOADED);
        let told = talk.heard();
        assert!(tries(&told).is_empty(), "after {what}: {told:?}");
        assert_eq!(dones(&told).len(), 1, "after {what}: it ended as it does: {told:?}");
        pass(&mut talk, Duration::from_secs(60));
        assert_eq!(prompts_sent(&talk).len(), 1, "after {what}: nothing was sent again");
    }
    // The agent asks the person something and the turn fails: asked is done.
    let mut talk = thread();
    say(&mut talk, "go");
    talk.hears(permission_request(7, "c1", &ALLOW_OR_NOT));
    talk.heard();
    fail(&mut talk, OVERLOADED);
    assert!(tries(&talk.heard()).is_empty());
    assert_eq!(prompts_sent(&talk).len(), 1);
}

#[test]
fn what_an_agent_only_says_of_how_things_are_is_not_something_it_did() {
    let bookkeeping = [
        json!({"sessionUpdate": "usage_update", "used": 10, "size": 1000}),
        json!({"sessionUpdate": "available_commands_update", "availableCommands": []}),
        json!({"sessionUpdate": "session_info_update", "title": "A title"}),
        json!({"sessionUpdate": "config_option_update", "configOptions": []}),
        json!({"sessionUpdate": "current_mode_update", "currentModeId": "plan"}),
    ];
    let mut talk = thread();
    say(&mut talk, "go");
    for update in bookkeeping {
        talk.update(update);
    }
    talk.heard();
    fail(&mut talk, OVERLOADED);
    told_wait(&talk.heard(), 1);
}

#[test]
fn a_failure_that_is_not_the_service_s_is_never_sent_again() {
    let never = [
        ("a limit", -32603, "rate_limit_error: 5-hour limit reached"),
        ("a sign-in", -32000, "Authentication required"),
        ("a key that is not taken", -32603, "authentication_error: invalid x-api-key"),
        ("a bad request", -32602, "Invalid params"),
        ("a prompt that is too long", -32603, "invalid_request_error: prompt is too long"),
        ("a model that is gone", -32603, "model_not_found: The model 'x' does not exist"),
        ("a session that is held", -32603, "the session is in use (s-1)"),
        ("a word nobody knows", -32603, "something went sideways"),
        ("nothing said", -32603, ""),
        ("a limit that says it is overloaded", -32603, "overloaded_error: you hit your usage limit"),
    ];
    for (what, code, message) in never {
        let mut talk = thread();
        say(&mut talk, "go");
        talk.heard();
        let id = last_id(&talk);
        talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}));
        let told = talk.heard();
        assert!(tries(&told).is_empty(), "{what}: {told:?}");
        assert_eq!(dones(&told).len(), 1, "{what}: {told:?}");
        assert_eq!(dones(&told)[0].0, chat::How::Failed, "{what}");
        pass(&mut talk, Duration::from_secs(60));
        assert_eq!(prompts_sent(&talk).len(), 1, "{what}: it went once");
    }
}

#[test]
fn a_turn_that_ends_well_or_is_stopped_by_the_agent_is_no_failure() {
    let mut talk = thread();
    say(&mut talk, "go");
    talk.heard();
    finish(&mut talk);
    assert!(tries(&talk.heard()).is_empty());
    say(&mut talk, "again");
    talk.heard();
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "refusal"}}));
    let told = talk.heard();
    assert!(tries(&told).is_empty() && dones(&told).len() == 1, "{told:?}");
}

#[test]
fn a_stop_in_the_wait_ends_it_with_the_card_of_today_and_sends_nothing() {
    for how in ["the window's Stop", "the Escape key"] {
        let mut talk = thread();
        say(&mut talk, "fix it");
        talk.heard();
        fail(&mut talk, OVERLOADED);
        talk.heard();
        if how == "the Escape key" {
            talk.ev(Ev::Key(Key::Esc));
        } else {
            talk.says(chat::Input::Cancel);
        }
        let told = talk.heard();
        assert_eq!(dones(&told), [(chat::How::Failed, format!("it failed: {OVERLOADED}"))], "{how}: the card that it would have ended with: {told:?}");
        assert!(tries(&told).is_empty(), "{how}: {told:?}");
        assert!(!talk.sent_methods().iter().any(|method| method == "session/cancel"), "{how}: nothing is at the agent to be stopped");
        pass(&mut talk, Duration::from_secs(120));
        assert_eq!(prompts_sent(&talk), ["fix it"], "{how}: it is not sent after the Stop");
        assert!(talk.engine.is_at_rest(), "{how}");
        // The person can press Try again on it, as on any failed turn.
        let mut log = chat::ChatLog::default();
        for event in told {
            log.apply(event);
        }
        assert!(log.working.is_none(), "{how}");
    }
}

#[test]
fn a_stop_in_the_wait_gives_what_waited_back_to_the_field_as_a_stop_of_a_turn_does() {
    let mut talk = thread();
    say(&mut talk, "one");
    say(&mut talk, "two");
    talk.heard();
    fail(&mut talk, OVERLOADED);
    talk.heard();
    talk.says(chat::Input::Cancel);
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::QueueDropped { texts, .. } if texts == &["two".to_string()])), "{told:?}");
    assert_eq!(prompts_sent(&talk), ["one"], "nothing goes after the Stop: not 'two' either");
}

#[test]
fn a_message_sent_in_the_wait_ends_it_and_goes_first_and_the_old_one_is_not_sent_again() {
    let mut talk = thread();
    say(&mut talk, "fix the build");
    talk.heard();
    fail(&mut talk, OVERLOADED);
    talk.heard();
    pass(&mut talk, Duration::from_secs(3));
    talk.heard();

    say(&mut talk, "never mind, look at the docs");
    let told = talk.heard();
    assert_eq!(dones(&told).len(), 1, "the wait ended as a failed turn does: {told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, queued: false, .. } if text == "never mind, look at the docs")), "{told:?}");
    assert_eq!(prompts_sent(&talk), ["fix the build", "never mind, look at the docs"], "the new message goes at once");
    pass(&mut talk, Duration::from_secs(120));
    assert_eq!(prompts_sent(&talk).len(), 2, "the old message is not sent again: {:?}", prompts_sent(&talk));
}

#[test]
fn a_message_that_waited_before_the_failure_keeps_its_place_before_one_sent_in_the_wait() {
    let mut talk = thread();
    say(&mut talk, "one");
    say(&mut talk, "two");
    talk.heard();
    fail(&mut talk, OVERLOADED);
    talk.heard();
    say(&mut talk, "three");
    assert_eq!(prompts_sent(&talk), ["one", "two"], "'two' was in line first: it is the turn that comes, and 'three' is behind it");
    assert_eq!(talk.engine.queued_words(), ["three"]);
}

#[test]
fn a_message_that_waited_is_not_taken_up_while_the_turn_waits_to_be_sent_again() {
    let mut talk = thread();
    say(&mut talk, "one");
    say(&mut talk, "two");
    talk.heard();
    fail(&mut talk, OVERLOADED);
    let wait = told_wait(&talk.heard(), 1);
    pass(&mut talk, short_of(wait));
    assert_eq!(prompts_sent(&talk), ["one"], "'one' is the turn that waits and 'two' waits for it");
    pass(&mut talk, Duration::from_secs(1));
    assert_eq!(prompts_sent(&talk), ["one", "one"]);
    finish(&mut talk);
    assert_eq!(prompts_sent(&talk), ["one", "one", "two"], "when 'one' ends well 'two' goes");
}

#[test]
fn with_the_switch_off_it_is_todays_card_and_no_wait() {
    for by in [Some(off as fn() -> bool), None] {
        let mut talk = Talk::new(chatty());
        if let Some(by) = by {
            talk.engine.tries_again_by(by, None);
        }
        talk.up();
        talk.heard();
        say(&mut talk, "fix it");
        talk.heard();
        fail(&mut talk, OVERLOADED);
        let told = talk.heard();
        assert!(tries(&told).is_empty(), "{told:?}");
        assert_eq!(dones(&told), [(chat::How::Failed, format!("it failed: {OVERLOADED}"))], "{told:?}");
        assert!(talk.engine.is_at_rest());
        pass(&mut talk, Duration::from_secs(120));
        assert_eq!(prompts_sent(&talk), ["fix it"], "nothing is sent again");
    }
}

#[test]
fn the_switch_is_asked_at_each_failure_so_that_a_change_reaches_a_thread_that_is_open() {
    use std::sync::atomic::{AtomicBool, Ordering};
    static ON: AtomicBool = AtomicBool::new(false);
    fn by() -> bool {
        ON.load(Ordering::SeqCst)
    }
    let mut talk = Talk::new(chatty());
    talk.engine.tries_again_by(by, None);
    talk.up();
    talk.heard();
    say(&mut talk, "one");
    talk.heard();
    fail(&mut talk, OVERLOADED);
    assert!(tries(&talk.heard()).is_empty(), "it was off");
    ON.store(true, Ordering::SeqCst);
    say(&mut talk, "two");
    talk.heard();
    fail(&mut talk, OVERLOADED);
    told_wait(&talk.heard(), 1); // it was turned on and the next failure is waited for
    ON.store(false, Ordering::SeqCst);
}

#[test]
fn a_program_with_no_window_does_not_send_a_failed_turn_again() {
    let mut talk = Talk::new(Options { chat: false, ..options(true) });
    talk.engine.tries_again_by(on, None);
    talk.up();
    talk.types(b"fix it\r");
    fail(&mut talk, OVERLOADED);
    assert_eq!(prompts_sent(&talk), ["fix it"]);
    pass(&mut talk, Duration::from_secs(120));
    assert_eq!(prompts_sent(&talk), ["fix it"], "no Stop to give and no line to say it in: nothing is sent again");
    assert!(talk.plain().contains("it failed"), "{}", talk.plain());
}

#[test]
fn a_window_that_comes_late_is_told_of_the_wait_and_of_the_try_and_not_of_one_that_is_over() {
    let mut talk = thread();
    say(&mut talk, "go");
    talk.heard();
    fail(&mut talk, OVERLOADED);
    let wait = told_wait(&talk.heard(), 1);
    pass(&mut talk, Duration::from_secs(2));
    talk.heard();
    talk.says(chat::Input::Resend);
    let told = talk.heard();
    assert_eq!(tries(&told).last(), Some(&(1, 3, Some(wait - 2))), "a window that has none of it is told how long is left: {told:?}");
    assert!(dones(&told).is_empty());
    let started = told.iter().position(|event| matches!(event, chat::Event::Started));
    let retrying = told.iter().position(|event| matches!(event, chat::Event::Retrying { .. }));
    assert!(started.is_some() && retrying > started, "after the start of the turn, which it takes for the turn: {told:?}");

    pass(&mut talk, Duration::from_secs(wait - 2));
    talk.heard();
    talk.says(chat::Input::Resend);
    assert_eq!(tries(&talk.heard()).last(), Some(&(1, 3, None)), "the try that was sent");

    talk.update(said("Looking now"));
    talk.heard();
    talk.says(chat::Input::Resend);
    assert!(tries(&talk.heard()).is_empty(), "the agent went on: the tries are over");
}

#[test]
fn the_try_that_went_is_told_no_more_once_the_agent_does_something_and_is_a_plain_turn_again() {
    let mut talk = thread();
    say(&mut talk, "go");
    talk.heard();
    fail(&mut talk, OVERLOADED);
    pass(&mut talk, FIRST_OVER);
    let mut log = chat::ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }
    assert_eq!(log.retrying, Some(chat::Retrying { attempt: 1, of: 3, left: None }));
    talk.update(said("Here is what I found"));
    for event in talk.heard() {
        log.apply(event);
    }
    assert_eq!(log.retrying, None, "a word of the agent takes it away");
    // From here a failure is one of a turn that did something.
    fail(&mut talk, OVERLOADED);
    let told = talk.heard();
    assert!(tries(&told).is_empty() && dones(&told).len() == 1, "{told:?}");
}

#[test]
fn the_agent_ending_in_the_wait_ends_the_turn_and_nothing_is_sent_after() {
    let mut talk = thread();
    say(&mut talk, "go");
    talk.heard();
    fail(&mut talk, OVERLOADED);
    talk.heard();
    talk.ev(Ev::Gone(Some(1)));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Over)), "{told:?}");
    pass(&mut talk, Duration::from_secs(120));
    assert_eq!(prompts_sent(&talk), ["go"]);
}

#[test]
fn the_agent_doing_something_in_the_wait_ends_it_when_its_time_comes_instead_of_a_send() {
    let mut talk = thread();
    say(&mut talk, "go");
    talk.heard();
    fail(&mut talk, OVERLOADED);
    talk.heard();
    // What it says after it failed is no reason to send the same message again over it.
    talk.update(said("late words"));
    talk.heard();
    pass(&mut talk, FIRST_OVER);
    let told = talk.heard();
    assert_eq!(dones(&told).len(), 1, "{told:?}");
    assert_eq!(prompts_sent(&talk), ["go"]);
}

#[test]
fn the_files_of_a_message_go_again_with_it() {
    let dir = std::env::temp_dir().join(format!("cursio-retry-files-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("notes.txt");
    std::fs::write(&file, "some notes").unwrap();
    let mut talk = thread();
    talk.says(chat::Input::Say { text: "read this".into(), files: vec![file.to_string_lossy().into_owned()] });
    talk.heard();
    let first = talk.sent.last().unwrap()["params"]["prompt"].clone();
    assert!(first.as_array().is_some_and(|blocks| blocks.len() == 2), "the words and the file: {first}");
    fail(&mut talk, OVERLOADED);
    pass(&mut talk, FIRST_OVER);
    assert_eq!(talk.sent.last().unwrap()["params"]["prompt"], first, "the same words and the same file");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn omp_s_own_words_are_the_services_for_omp_alone_and_its_own_retry_is_not_made_twice() {
    let omp = || Options { command: vec!["/usr/local/bin/omp".into(), "acp".into()], ..chatty() };
    let fails = |talk: &mut Talk| {
        let id = last_id(talk);
        talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "Internal error", "data": {"details": "the model is overloaded"}}}));
    };
    // The words of omp's trace, said by omp: sent again.
    let mut talk = Talk::new(omp());
    talk.engine.tries_again_by(on, None);
    talk.up();
    say(&mut talk, "go");
    talk.heard();
    fails(&mut talk);
    told_wait(&talk.heard(), 1);
    // The same words from an agent that is not omp are not known.
    let mut other = thread();
    say(&mut other, "go");
    other.heard();
    fails(&mut other);
    assert!(tries(&other.heard()).is_empty());
    // omp waits and asks the provider again by itself, and says so as a thought: the turn did something, and is not sent a second time on top.
    let mut talk = Talk::new(omp());
    talk.engine.tries_again_by(on, None);
    talk.up();
    say(&mut talk, "go");
    talk.update(json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "\n[Retrying (1/10) in 30000ms: 529 overloaded_error: Overloaded]\n"}}));
    talk.heard();
    fails(&mut talk);
    let told = talk.heard();
    assert!(tries(&told).is_empty() && dones(&told).len() == 1, "{told:?}");
}

#[test]
fn a_test_can_pace_the_waits_and_hold_the_first() {
    assert_eq!(Pace::of_env(None), Pace::Real);
    assert_eq!(Pace::of_env(Some("")), Pace::Real);
    assert_eq!(Pace::of_env(Some("soon")), Pace::Real);
    assert_eq!(Pace::of_env(Some("250")), Pace::Each(Duration::from_millis(250)));
    assert_eq!(Pace::of_env(Some(" 1500 ")), Pace::Each(Duration::from_millis(1500)));
    assert_eq!(Pace::of_env(Some("hold")), Pace::Held);
    assert_eq!(Pace::of_env(Some("off")), Pace::Off);

    // Each wait is as long as asked, and what a window is told is that long in whole seconds, a part of a second counting for one.
    let mut talk = Talk::new(chatty());
    talk.engine.tries_again_by(on, Some("1500"));
    talk.up();
    say(&mut talk, "go");
    talk.heard();
    fail(&mut talk, OVERLOADED);
    assert_eq!(tries(&talk.heard()), [(1, 3, Some(2))]);
    pass(&mut talk, Duration::from_millis(1500));
    assert_eq!(prompts_sent(&talk).len(), 2, "it went after 1.5 s");

    // Held: told as the table has it (8 s) and never over, until a Stop or a message ends it.
    let mut talk = Talk::new(chatty());
    talk.engine.tries_again_by(on, Some("hold"));
    talk.up();
    say(&mut talk, "go");
    talk.heard();
    fail(&mut talk, OVERLOADED);
    assert_eq!(tries(&talk.heard()), [(1, 3, Some(8))]);
    pass(&mut talk, Duration::from_secs(3600));
    assert_eq!(prompts_sent(&talk).len(), 1, "a held wait does not end by itself");
    assert!(tries(&talk.heard()).is_empty(), "and it says no other number than 8 s");
    talk.says(chat::Input::Cancel);
    assert_eq!(dones(&talk.heard()).len(), 1);
}

#[test]
fn a_run_of_the_suite_can_switch_the_retry_off_from_its_environment_whatever_the_setting_says() {
    // `CURSIO_RETRY_WAIT_MS=off`: the stand-ins of the suite that fail a turn on purpose to show its card are not waited for 8 s first.
    let mut talk = Talk::new(chatty());
    talk.engine.tries_again_by(on, Some("off"));
    talk.up();
    say(&mut talk, "go");
    talk.heard();
    fail(&mut talk, OVERLOADED);
    let told = talk.heard();
    assert!(tries(&told).is_empty(), "no wait is told: {told:?}");
    assert_eq!(dones(&told).len(), 1, "the card of today at once: {told:?}");
    assert!(talk.engine.is_at_rest() && !talk.engine.waits_to_retry());
    pass(&mut talk, Duration::from_secs(60));
    assert_eq!(prompts_sent(&talk).len(), 1, "and nothing is sent again");
}

#[test]
fn the_screen_of_the_terminal_says_why_it_waits_and_how_to_stop() {
    let mut talk = thread();
    say(&mut talk, "go");
    fail(&mut talk, "Connection reset by peer (ECONNRESET)");
    // MENDED to the new fact: the seconds are the Thread's own (`retry::spread`), so the line is read around them.
    assert!(talk.plain().contains("the connection failed; trying again in "), "{}", talk.plain());
    assert!(talk.plain().contains("s (1 of 3), Ctrl-C stops"), "{}", talk.plain());
    let mut talk = thread();
    say(&mut talk, "go");
    fail(&mut talk, OVERLOADED);
    assert!(talk.plain().contains("the service failed; trying again in "), "{}", talk.plain());
    assert!(talk.plain().contains("s (1 of 3)"), "{}", talk.plain());
}

#[test]
fn a_late_turn_id_during_backoff_preserves_the_queue_until_resumed() {
    let mut talk = thread();
    say(&mut talk, "one");
    say(&mut talk, "two");
    let id = last_prompt(&talk);
    fail(&mut talk, OVERLOADED);
    assert!(talk.engine.waits_to_retry());
    fail(&mut talk, OVERLOADED);
    assert_eq!(tries(&talk.heard()).len(), 1);
    talk.update(json!({"sessionUpdate":"session_info_update", "_meta":{"turnId":"accepted"}}));
    pass(&mut talk, FIRST_OVER);
    assert_eq!(prompts_sent(&talk), ["one"]);
    assert_eq!(talk.engine.queued_words(), ["two"]);
    say(&mut talk, "three");
    assert_eq!(prompts_sent(&talk), ["one", "two"]);
    talk.hears(json!({"jsonrpc":"2.0","id":id,"error":{"code":-32603,"message":OVERLOADED}}));
    finish(&mut talk);
    assert_eq!(prompts_sent(&talk), ["one", "two", "three"]);
    finish(&mut talk);
    pass(&mut talk, FIRST_OVER);
    assert!(talk.engine.is_at_rest());
    assert_eq!(prompts_sent(&talk), ["one", "two", "three"]);
}

#[test]
fn codex_response_loss_and_connect_failure_have_different_replay_boundaries() {
    let mut talk = Talk::new(Options { command: vec!["npx".into(), "-y".into(), "@agentclientprotocol/codex-acp".into()], ..chatty() });
    talk.engine.tries_again_by(on, None);
    talk.up();
    talk.heard();
    say(&mut talk, "one");
    let id = last_prompt(&talk);
    talk.hears(json!({"jsonrpc":"2.0","id":id,"error":{
        "code":-32603,"message":"stream disconnected before completion: stream closed before response.completed",
        "data":{"codexErrorInfo":"responseStreamDisconnected"}
    }}));
    assert!(talk.engine.is_at_rest());
    say(&mut talk, "two");
    let id = last_prompt(&talk);
    talk.hears(json!({"jsonrpc":"2.0","id":id,"error":{
        "code":-32603,"message":"Connection failed",
        "data":{"codexErrorInfo":{"httpConnectionFailed":{"httpStatusCode":null}}}
    }}));
    assert!(talk.engine.waits_to_retry());
    pass(&mut talk, FIRST_OVER);
    assert_eq!(prompts_sent(&talk), ["one", "two", "two"]);
    finish(&mut talk);
    assert!(talk.engine.is_at_rest());
}
