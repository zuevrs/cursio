//! The events of a start that ended because the adapter of its agent could not be put on the computer for a cause that `npx` would meet again (`adapters::Ready::Stopped`): who
//! the Thread is with, the failure in a note of its own that the window reads back and says in its own words, what npm printed as the quiet note under it, and the end. The start
//! tells them in the shape of any start that ends before its agent is up (`spawn_failure_events`). Nothing is started: no program runs here.

use crate::acp::{Options, parse_args, stopped_events};
use crate::adapters::{Failed, Reason, Stopped, not_put_in_place_note};
use crate::chat::Event;

fn stopped_for(reason: Reason, printed: &[&str]) -> Stopped {
    Stopped {
        reason,
        failed: Failed { words: "npm could not install @agentclientprotocol/codex-acp: request failed".to_string(), reason: Some(reason), printed: printed.iter().map(|line| line.to_string()).collect() },
    }
}

fn codex_options(resume: Option<&str>) -> Options {
    let mut args: Vec<String> = ["--name", "Codex", "--cwd", "/tmp"].into_iter().map(str::to_string).collect();
    if let Some(session) = resume {
        args.extend(["--resume".to_string(), session.to_string()]);
    }
    args.extend(["--", "npx", "-y", "@agentclientprotocol/codex-acp"].into_iter().map(str::to_string));
    parse_args(&args, true, true, 80).expect("valid acp arguments")
}

#[test]
fn a_start_that_ends_for_its_adapter_tells_who_it_is_with_why_and_what_npm_printed_and_ends() {
    let (code, technical, events) = stopped_events(&codex_options(Some("s-1")), &stopped_for(Reason::Certificate, &["npm error code X", "npm error y"]));
    assert_eq!(code, 1, "the start ended and is not the program's own end");
    assert_eq!(technical, "cursio: acp: npm could not install @agentclientprotocol/codex-acp: request failed", "the line of the pane's own screen");
    match events.as_slice() {
        [Event::Hello { who, ready: false, session, .. }, Event::Note { text: said, bad: true }, Event::Note { text: printed, bad: false }, Event::Over] => {
            assert_eq!(who, "Codex");
            assert_eq!(session.as_deref(), Some("s-1"), "the card's `Try again` goes back to the session that was asked for");
            assert_eq!(said, &not_put_in_place_note(Reason::Certificate));
            assert_eq!(printed, "npm error code X\nnpm error y");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn where_npm_printed_nothing_what_stands_under_the_note_is_the_failures_own_words() {
    let (_, _, events) = stopped_events(&codex_options(None), &stopped_for(Reason::Offline, &[]));
    match events.as_slice() {
        [Event::Hello { session: None, .. }, Event::Note { bad: true, .. }, Event::Note { text, bad: false }, Event::Over] => {
            assert_eq!(text, "npm could not install @agentclientprotocol/codex-acp: request failed");
        }
        other => panic!("{other:?}"),
    }
}

/// `spawn_failure_events` is the window build's (the headless server has no Thread to tell), so the test that sets it beside this start is too.
#[cfg(feature = "gui")]
#[test]
fn the_hello_of_a_start_that_ended_is_the_one_a_program_that_was_not_there_tells() {
    let options = codex_options(None);
    let (_, _, not_there) = crate::acp::spawn_failure_events(&options, "/nonexistent/agent", &std::io::Error::from_raw_os_error(2));
    let (_, _, told_stopped) = stopped_events(&options, &stopped_for(Reason::Registry, &[]));
    assert_eq!(not_there[0], told_stopped[0], "who it is with and where it works are told the same way, whatever the start ended of");
}
