//! A Thread that was let go of while it was quiet and could not come back, because the agent no longer has its session: the card that stands where it was offers the three
//! ways on (`Try again`, `New Thread`, `Open in Terminal`), and `New Thread` carries a brief of the rows that the Thread kept, which are all that is left of the work.
//! What the window does with the brief (it keeps it back for the person's own first words) is `workspace::asleep_watch`; what is made here is the text and the offers.

use super::*;
use crate::chat::Event;
use crate::sessions::Product;

/// A Thread as the engine tells it after a wake that failed: the work was done and the agent let go (`Asleep`), the wake began (`Asleep { on: false }`, then a `Hello` that is not
/// ready and names the session that was asked for), and the agent said that it has no such session.
fn woke_to_nothing(who: &str, said_by_the_agent: &str) -> ChatLog {
    let mut log = ChatLog::default();
    for event in [
        Event::Wakeable { can: true },
        Event::Hello { who: who.into(), cwd: "/work/app".into(), ready: true, session: Some("sess-1".into()) },
        Event::User { text: "Fix the login bug in src/auth.rs".into(), queued: false, files: Vec::new() },
        Event::Said { text: "The token was compared before it was trimmed; trimming first fixes it.".into(), fresh: true },
        Event::Asleep { on: true },
        Event::Asleep { on: false },
        Event::Hello { who: who.into(), cwd: "/work/app".into(), ready: false, session: Some("sess-1".into()) },
        Event::Note { text: format!("no session: {said_by_the_agent}"), bad: true },
        Event::Over,
    ] {
        log.apply(event);
    }
    log
}

#[test]
fn a_wake_that_found_no_session_is_a_thread_that_did_not_open_and_offers_the_three_ways_on() {
    for (who, said) in [("Claude Code", "Resource not found"), ("Codex", "session not found"), ("omp", "no such session"), ("Cursor Agent", "Session not found")] {
        let log = woke_to_nothing(who, said);
        assert!(did_not_open(&log), "{who}: the Thread has its rows and its session and is over without having been ready again");
        assert!(log.items.iter().any(|item| matches!(item, Item::Said(_))), "{who}: its rows are still there");
        let (words, _) = failure_of(&log);
        assert!(says_session_gone(&words), "{who}: {words:?} is a session that is gone");
        let screen = Product::named(who).is_some_and(|product| product.has_screen(true));
        assert!(screen, "{who}: has a screen of its own to go to, or the row below says nothing");
        assert_eq!(
            dead_end_buttons(DeadEnd::DidNotOpen, who, &words, false, false, false, true),
            [DeadEndButton::TryAgain, DeadEndButton::NewThread, DeadEndButton::OpenInTerminal, DeadEndButton::CloseTab],
            "{who}: Try again, New Thread and Open in Terminal, and the way out that every dead end has"
        );
    }
}

#[test]
fn an_assistant_without_resume_can_start_over_without_claiming_the_session_was_deleted() {
    let words = crate::acp::ASSISTANT_RESUME_UNAVAILABLE;
    assert!(!super::super::says_session_gone(words));
    let buttons = dead_end_buttons(DeadEnd::DidNotOpen, "Claude Code", words, false, false, false, true);
    assert_eq!(buttons.first(), Some(&DeadEndButton::NewThread));
    assert!(buttons.contains(&DeadEndButton::TryAgain));
    assert!(!dead_end_buttons(DeadEnd::DidNotOpen, "Claude Code", words, false, false, true, true).contains(&DeadEndButton::NewThread));
}

#[test]
fn another_cause_offers_no_new_thread_and_no_brief() {
    for said in ["connection refused", "the agent did not answer in time"] {
        let log = woke_to_nothing("Claude Code", said);
        let (words, _) = failure_of(&log);
        assert!(!says_session_gone(&words), "{words:?}");
        assert!(!dead_end_buttons(DeadEnd::DidNotOpen, "Claude Code", &words, false, false, false, true).contains(&DeadEndButton::NewThread), "{said}");
        assert_eq!(new_thread_brief(&log, "/work/app"), None, "{said}: Try again is the way on, and nothing is carried");
    }
}

#[test]
fn new_thread_on_a_gone_session_carries_a_brief_of_what_the_thread_kept() {
    let log = woke_to_nothing("Claude Code", "Resource not found");
    let text = new_thread_brief(&log, "/work/app").expect("a Thread with a message of the person's in it has a brief");
    // It is the pointer that a switch of agent makes, in its second form: the brief is in the message, for the agent has no file of that session.
    let pointer = crate::handoff::carried_from(&text).expect("the window reads it as the pointer of carried work");
    assert_eq!((pointer.from.as_str(), pointer.folder.as_str(), pointer.file), ("Claude Code", "/work/app", None));
    assert!(text.contains("Fix the login bug in src/auth.rs"), "what was asked is in it:\n{text}");
    assert!(text.contains("trimming first fixes it"), "and where the agent stopped:\n{text}");
    assert_eq!(crate::handoff::session_of_brief(&text).as_deref(), Some("sess-1"), "and the session it came from, as a switch says it");
    // It goes in front of the person's own first words and is cut from them again where it is told.
    let prelude = crate::handoff::quiet_prelude(&text);
    assert_eq!(crate::handoff::pointer_of_prelude(&prelude), Some(text.as_str()));
}

#[test]
fn a_thread_with_nothing_asked_in_it_and_one_that_never_asked_for_a_session_carry_nothing() {
    // Nothing was said by the person or by the agent: the new Thread begins blank, as it always did.
    let mut empty = ChatLog::default();
    for event in [
        Event::Hello { who: "Claude Code".into(), cwd: "/work/app".into(), ready: false, session: Some("sess-1".into()) },
        Event::Note { text: "no session: Resource not found".into(), bad: true },
        Event::Over,
    ] {
        empty.apply(event);
    }
    assert!(did_not_open(&empty));
    assert_eq!(new_thread_brief(&empty, "/work/app"), None);
    // A Thread that was up and then ended is another card (`Resume Thread`), and a Thread that is up has none.
    let mut up = woke_to_nothing("Claude Code", "Resource not found");
    up.apply(Event::Hello { who: "Claude Code".into(), cwd: "/work/app".into(), ready: true, session: Some("sess-1".into()) });
    assert!(!did_not_open(&up));
    assert_eq!(new_thread_brief(&up, "/work/app"), None);
}

#[test]
fn a_long_thread_has_a_brief_that_fits_and_says_what_it_left_out() {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "Codex".into(), cwd: "/work/app".into(), ready: true, session: Some("sess-9".into()) });
    for turn in 0..60 {
        log.apply(Event::User { text: format!("Step {turn}: {}", "word ".repeat(80)), queued: false, files: Vec::new() });
        log.apply(Event::Said { text: format!("Done with step {turn}. {}", "text ".repeat(80)), fresh: true });
    }
    for event in [
        Event::Hello { who: "Codex".into(), cwd: "/work/app".into(), ready: false, session: Some("sess-9".into()) },
        Event::Note { text: "no session: session not found".into(), bad: true },
        Event::Over,
    ] {
        log.apply(event);
    }
    let text = new_thread_brief(&log, "/work/app").expect("a brief");
    assert!(text.len() < crate::handoff::DEFAULT_LIMIT + 1_200, "the brief is cut to its limit (the pointer's own sentences stand over it): {} bytes", text.len());
    assert!(text.contains("Step 0:"), "the first thing that was asked stays: it is what the work is for");
    assert!(text.contains("Step 59:"), "and the last");
}
