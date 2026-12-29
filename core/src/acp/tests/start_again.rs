//! A start that the agent fails once for want of its own services (`fix204_agents_and_thread_edges` t1, b888). The real gate met it once (C101, at a machine
//! load of about 40): a real Cursor Agent answered `session/new` with an internal error whose reason is `Failed to initialize session services`, the Thread
//! said `no session: Internal error (Failed to initialize session services)`, and the same start a minute later was fine. Nothing of the session was made, so
//! the request is asked once more after a short pause and nothing is said of it; what fails again is the failure of the start as it always was, and no other
//! failure of a start is asked again (a refused login, a program that is missing, a model that the agent does not have). The words are those of the card of Cursor Agent
//! (`VendorAcpQuirks::start_failed_for_services`), so no other agent is asked again by them.

use super::dialect_helpers::thread_of;
use super::*;
use crate::vendors::VendorId;

/// What the agent said: the message and, under it, the reason (`Failure::said` joins them as the Thread's words).
fn services_failed(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "Internal error", "data": {"details": "Failed to initialize session services"}}})
}

fn answered(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {"sessionId": "s1"}})
}

/// A Thread of Cursor Agent, whose card says the sentence of services, that has said hello and is asked for a session.
fn asking() -> Talk {
    asking_as(thread_of(VendorId::Cursor))
}

/// The same for the agent that `options` start.
fn asking_as(options: Options) -> Talk {
    let mut talk = Talk::new(options);
    up_with(&mut talk, json!({}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    talk
}

/// The words of every failure that a window is told.
fn failures(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad: true } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// What shows a start that went wrong or that goes on being said: any note, the end of the Thread, a session that is up already.
fn says_anything(told: &[chat::Event]) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Note { .. } | chat::Event::Over | chat::Event::Hello { ready: true, .. }))
}

/// Lets time pass and ticks the engine once.
fn pass(talk: &mut Talk, by: Duration) {
    talk.later(by);
    talk.ev(Ev::Tick);
}

#[test]
fn a_start_that_fails_once_for_want_of_its_services_is_asked_again_in_silence_and_the_thread_comes_up() {
    let mut talk = asking();
    talk.heard();
    talk.hears(services_failed(2));
    let told = talk.heard();
    assert!(!says_anything(&told), "nothing is said of the first failure: {told:?}");
    assert_eq!(talk.exit, None, "the Thread is not over");
    assert!(!talk.plain().contains("no session") && !talk.plain().contains('\u{2717}'), "{}", talk.plain());
    // A pause first: not at once.
    pass(&mut talk, Duration::from_millis(500));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "the same request is not sent the moment it failed");
    // Then the same request, as a request of its own.
    pass(&mut talk, Duration::from_secs(10));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/new"]);
    assert_eq!(talk.sent[1]["params"], talk.sent[2]["params"], "it asks for the same thing");
    let again = last_id(&talk);
    assert_ne!(again, 2, "it is another request, so that an answer to the first is never taken for it");
    assert!(!says_anything(&talk.heard()), "nothing is said of the second ask either");
    // It answers, and the Thread is up as one is after a start that went well.
    talk.hears(answered(again));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session, .. } if session.as_deref() == Some("s1"))), "{told:?}");
    assert!(failures(&told).is_empty() && !told.contains(&chat::Event::Over), "{told:?}");
    assert_eq!(talk.exit, None);
    // And it works: a message goes to the session that was made.
    talk.says(chat::Input::Say { text: "hello".into(), files: vec![] });
    assert_eq!(prompts_sent(&talk), ["hello"]);
}

#[test]
fn a_start_that_fails_twice_in_a_row_ends_with_the_second_failure_said_once_and_is_not_asked_a_third_time() {
    let mut talk = asking();
    talk.hears(services_failed(2));
    pass(&mut talk, Duration::from_secs(10));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/new"]);
    talk.heard();
    talk.hears(services_failed(last_id(&talk)));
    let told = talk.heard();
    // The failure is the start's own, as any is: said once, in the words the agent used, and the Thread is over.
    assert_eq!(failures(&told), ["no session: Internal error (Failed to initialize session services)"], "{told:?}");
    assert_eq!(told.iter().filter(|event| **event == chat::Event::Over).count(), 1, "{told:?}");
    assert_eq!(talk.exit, Some(1));
    // Nothing more is sent, whatever time goes by (a minute: the engine that has ended is still ticked here, and the two minutes that a silent `session/new` is
    // given would say their own words of an agent that has long been gone).
    pass(&mut talk, Duration::from_secs(60));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/new"], "no third ask");
    let later = talk.heard();
    assert!(failures(&later).is_empty(), "it is not said again: {later:?}");
}

/// What an agent says when it refuses a session: the code, the message and, under it, the reason.
fn said(code: i64, message: &str, details: Option<&str>) -> Value {
    let mut error = json!({"code": code, "message": message});
    if let Some(details) = details {
        error["data"] = json!({"details": details});
    }
    error
}

/// A start that the agent refuses with `error` is said at once, in the words that `words` begin with, and is never asked for again.
fn is_said_at_once(mut talk: Talk, what: &str, error: Value, words: &str) {
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": error}));
    let told = talk.heard();
    let said_now = failures(&told);
    assert_eq!(said_now.len(), 1, "{what}: said at once, with no pause: {told:?}");
    assert!(said_now[0].starts_with(words.split(';').next().unwrap()), "{what}: {said_now:?}");
    assert!(told.contains(&chat::Event::Over), "{what}: {told:?}");
    pass(&mut talk, Duration::from_secs(120));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "{what}: it is not asked again");
}

#[test]
fn a_start_that_fails_for_any_other_reason_is_not_asked_again_and_is_said_at_once() {
    for (what, error, words) in [
        ("a login that is refused", said(-32000, "Authentication required", None), "no session: Authentication required; Fake Agent 1.2 wants you signed in and offers no way: start it by hand"),
        ("a program that is missing", said(-32603, "Internal error", Some("spawn cursor-agent ENOENT")), "no session: Internal error (spawn cursor-agent ENOENT)"),
        ("a model that the agent does not have", said(-32603, "Internal error", Some("Unknown ACP model: anthropic/claude-sonnet-4-5")), "no session: Internal error (Unknown ACP model: anthropic/claude-sonnet-4-5)"),
        ("an internal error that says nothing of its services", said(-32603, "Internal error", None), "no session: Internal error"),
        ("services that failed for another reason", said(-32603, "Internal error", Some("Failed to start the sandbox services")), "no session: Internal error (Failed to start the sandbox services)"),
        ("another thing that failed to start", said(-32603, "Internal error", Some("Failed to initialize the sandbox")), "no session: Internal error (Failed to initialize the sandbox)"),
        ("services of the session that are busy and have not failed", said(-32603, "Internal error", Some("Session services are busy")), "no session: Internal error (Session services are busy)"),
        ("a bad request", said(-32602, "Invalid params", Some("cwd must be absolute")), "no session: Invalid params (cwd must be absolute)"),
        // The sentence of Cursor Agent's services is Cursor Agent's: an agent whose card does not say it has a failure like any other.
        ("the sentence of Cursor Agent's services, from an agent whose card does not say it", said(-32603, "Internal error", Some("Failed to initialize session services")), "no session: Internal error (Failed to initialize session services)"),
    ] {
        is_said_at_once(asking_as(chatty()), what, error, words);
    }
}

#[test]
fn cursor_agent_is_asked_again_for_its_own_sentence_and_for_no_near_one() {
    for (what, error, words) in [
        ("services that failed for another reason", said(-32603, "Internal error", Some("Failed to start the sandbox services")), "no session: Internal error (Failed to start the sandbox services)"),
        ("another thing that failed to start", said(-32603, "Internal error", Some("Failed to initialize the sandbox")), "no session: Internal error (Failed to initialize the sandbox)"),
        ("services of the session that are busy and have not failed", said(-32603, "Internal error", Some("Session services are busy")), "no session: Internal error (Session services are busy)"),
        ("an internal error that says nothing of its services", said(-32603, "Internal error", None), "no session: Internal error"),
    ] {
        is_said_at_once(asking(), what, error, words);
    }
}

#[test]
fn going_back_to_a_session_that_fails_the_same_way_is_said_as_it_was_for_this_asks_only_for_a_new_start() {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..thread_of(VendorId::Cursor) });
    up_with(&mut talk, json!({"loadSession": true}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"]);
    talk.heard();
    talk.hears(services_failed(2));
    let told = talk.heard();
    assert_eq!(failures(&told), ["no session: Internal error (Failed to initialize session services)"], "{told:?}");
    pass(&mut talk, Duration::from_secs(120));
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"], "a session that is gone back to is not made new");
}

#[test]
fn the_agent_that_ends_while_the_start_waits_is_said_to_have_ended_once_and_nothing_is_sent_to_it() {
    let mut talk = asking();
    talk.hears(services_failed(2));
    talk.heard();
    talk.ev(Ev::Gone(Some(1)));
    let told = talk.heard();
    assert_eq!(failures(&told).len(), 1, "{told:?}");
    assert!(failures(&told)[0].contains("the agent ended"), "{told:?}");
    pass(&mut talk, Duration::from_secs(120));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "a program that is gone is not asked for a session: {:?}", talk.sent_methods());
}
