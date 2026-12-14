//! What a Thread says when the adapter of its agent could not be put on the computer for a cause that `npx` would meet again (`adapters::Reason`, `adapters::Ready::Stopped`): the
//! events that `cursio acp` tells of such a start are read back by the window as a Thread that never came up for that reason, whatever the Thread was started for, and the
//! words are the window's own, in the agent's name, with no code and no word of npm in them. Nothing here runs a program: the Thread is told what the program would tell. No
//! test here says a word of the window out loud (a word is a look: `words_test` has the rules that every line is held to); what is said is what the table's own function says.

use super::*;
use crate::testkit::acp::{parse_args as parse_acp_args, stopped_events};
use crate::testkit::thread_states::ended::end_thread;
use crate::adapters::{Failed, Reason, Stopped, not_put_in_place_note};
use crate::chat::{ChatLog, Event};

/// The reasons that end a start (`Reason::npx_meets_it`).
fn ending() -> Vec<Reason> {
    Reason::ALL.into_iter().filter(|reason| reason.npx_meets_it()).collect()
}

/// What `cursio acp` tells the window when the adapter of Codex could not be put on the computer, for a Thread that was asked for `session` or not.
pub(super) fn told_for(reason: Reason, session: Option<&str>) -> Vec<Event> {
    let mut args: Vec<String> = ["--name", "Codex", "--cwd", "/tmp"].into_iter().map(str::to_string).collect();
    if let Some(session) = session {
        args.extend(["--resume".to_string(), session.to_string()]);
    }
    args.extend(["--", "npx", "-y", "@agentclientprotocol/codex-acp"].into_iter().map(str::to_string));
    let options = parse_acp_args(&args, true, true, 80).expect("valid acp arguments");
    let failed = Failed {
        words: "npm could not install @agentclientprotocol/codex-acp: request to https://registry.npmjs.org/x failed".into(),
        reason: Some(reason),
        printed: vec!["npm error code UNABLE_TO_VERIFY_LEAF_SIGNATURE".into(), "npm error request to https://registry.npmjs.org/x failed".into()],
    };
    let (code, technical, events) = stopped_events(&options, &Stopped { reason, failed });
    assert_eq!(code, 1);
    assert!(technical.starts_with("cursio: acp: npm could not install"), "{technical}");
    events.to_vec()
}

fn told(events: &[Event]) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event.clone());
    }
    log
}

#[test]
fn a_start_that_ended_for_its_adapter_is_a_thread_that_never_came_up_with_the_reason_read_back() {
    for reason in ending() {
        let log = told(&told_for(reason, None));
        assert!(log.over && !log.ready, "{reason:?}: it never came up");
        assert!(!did_not_open(&log), "{reason:?}: it held no session, so it is the band of a new Thread and not the card of one that did not open");
        assert_eq!(ended_from_log(&log, None), Ended { code: None, why: Why::NotReady(reason) }, "{reason:?}");
        assert!(ended_from_log(&log, None).why.is_a_start(), "{reason:?}: nothing was said in it, so there is nothing to resume: its button asks again");
        // What npm printed is behind `Details`, as it printed it, and the note that tells the window the reason is not one of its lines.
        assert_eq!(
            ended_details_in(&log),
            vec!["npm error code UNABLE_TO_VERIFY_LEAF_SIGNATURE".to_string(), "npm error request to https://registry.npmjs.org/x failed".to_string()],
            "{reason:?}"
        );
    }
}

#[test]
fn only_a_start_that_never_came_up_asks_again_in_the_place_of_resuming() {
    assert!(Why::TimedOut.is_a_start());
    for reason in Reason::ALL {
        assert!(Why::NotReady(reason).is_a_start(), "{reason:?}");
    }
    assert!(!Why::Stopped.is_a_start() && !Why::NotInstalled.is_a_start());
}

#[test]
fn a_thread_that_was_up_and_was_told_the_note_later_is_not_a_start_that_failed() {
    // The note is the engine's word for a start. A Thread that came up and said something has a program that stopped, whatever else is in its transcript.
    let mut events = vec![Event::Reset, Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
    events.push(Event::Note { text: not_put_in_place_note(Reason::Certificate), bad: true });
    events.push(Event::Over);
    let log = told(&events);
    assert_eq!(ended_from_log(&log, None).why, Why::Stopped);
}

#[test]
fn the_card_of_a_session_that_could_not_be_asked_for_says_the_reason_and_keeps_what_npm_printed_for_details() {
    for reason in ending() {
        let events = told_for(reason, Some("00000000-0000-4000-8000-0000000000a1"));
        let log = told(&events);
        assert!(did_not_open(&log), "{reason:?}: asked for a session and never up is a card");
        let (words, printed) = failure_of(&log);
        assert_eq!(reason_line("Codex", &words), adapter_words::line("Codex", reason), "{reason:?}");
        assert_eq!(printed, vec!["npm error code UNABLE_TO_VERIFY_LEAF_SIGNATURE".to_string(), "npm error request to https://registry.npmjs.org/x failed".to_string()]);
        // The note that Cursio wrote for the window is not a line of what the program printed.
        let lines = detail_lines(&words, &printed);
        assert!(lines.iter().all(|line| crate::adapters::reason_in_note(line).is_none()), "{reason:?}: {lines:?}");
        assert!(lines.iter().any(|line| line.contains("request to https://registry.npmjs.org/x failed")), "{lines:?}");
    }
}

#[test]
fn the_words_of_a_reason_name_the_agent_say_one_thing_to_do_and_say_nothing_of_npm_or_a_code() {
    let mut said: Vec<String> = Vec::new();
    for reason in ending() {
        let line = adapter_words::line("Codex", reason);
        assert!(line.starts_with("Codex "), "{reason:?}: the agent is named first: {line}");
        assert!(!line.ends_with('.') && !line.contains('\n'), "{reason:?}: one line, no full stop at its end: {line}");
        for banned in ["npm", "npx", "ENOTFOUND", "E407", "E403", "ETIMEDOUT", "UNABLE_TO", "errno", "ENOSPC", "exit code", "registry.npmjs.org"] {
            assert!(!line.contains(banned), "{reason:?} says {banned}: {line}");
        }
        assert!(line.contains(". "), "{reason:?}: what happened, then the one thing to do: {line}");
        assert_ne!(line, did_not_start_line("Codex"), "{reason:?}: the cause is told, not the sentence of a start that took too long");
        said.push(line);
    }
    said.sort();
    said.dedup();
    assert_eq!(said.len(), ending().len(), "every cause has words of its own: {said:?}");
    // An agent that is not named is `The agent`, as in every other line of the window that names one.
    assert!(adapter_words::line("", Reason::Certificate).starts_with(tr!("The agent")));
    assert!(adapter_words::line("  ", Reason::Certificate).starts_with(tr!("The agent")));
    // A slow install and a start that did not end are the sentence of a start that was given up on, whichever way they are met; a folder that npm may not write to is told where the
    // start went on through npx and met it as well (`ended_from_log`), and has words of its own.
    for reason in Reason::ALL.into_iter().filter(|reason| !reason.npx_meets_it() && *reason != Reason::NoRight) {
        assert_eq!(adapter_words::line("Codex", reason), did_not_start_line("Codex"), "{reason:?}");
    }
    let folder = adapter_words::line("Codex", Reason::NoRight);
    assert!(folder.starts_with("Codex ") && folder.contains(". ") && !folder.ends_with('.') && !folder.contains('\n'), "{folder}");
    assert_ne!(folder, did_not_start_line("Codex"));
    assert!(!said.contains(&folder), "its words are its own: {folder}");
}

/// What `cursio acp` leaves in a Thread of Codex when the install could not be done for a cause that `npx` may not meet (a folder that npm may not write to) and the `npx` that the
/// start went on to met it as well: the engine's words of an agent that ended, with the first line that it printed, and what it printed after.
fn ended_through_npx(first: &str, rest: &str, ready: bool) -> ChatLog {
    told(&[
        Event::Reset,
        Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready, session: None },
        Event::Note { text: format!("the agent ended (exit code 1); the first it printed was: {first}"), bad: true },
        Event::Note { text: rest.to_string(), bad: false },
        Event::Over,
    ])
}

/// The line a pane of Codex was started with (`cursio acp` and the agent's own command after the `--`).
const CODEX: &str = "\"$CURSIO_BIN\" acp --name Codex -- npx -y @agentclientprotocol/codex-acp";

#[test]
fn a_start_that_went_on_through_npx_and_ended_with_npms_own_code_is_told_by_the_code() {
    let (first, rest) = ("npm error code EACCES", "npm error syscall mkdir\nnpm error path /Users/me/.npm/_cacache\nnpm error errno EACCES");
    let log = ended_through_npx(first, rest, false);
    assert_eq!(ended_from_log(&log, Some(CODEX)).why, Why::NotReady(Reason::NoRight));
    let mut ended = ended_through_npx(first, rest, false);
    assert_eq!(end_thread(&mut ended, None, true, Some(CODEX)).why, Why::NotReady(Reason::NoRight), "the same where the program's end is what tells it");
    // Only an agent that starts through an npm adapter has npm's words to read: another program's, or one whose command is not known, is as it was.
    assert_eq!(ended_from_log(&log, Some("\"$CURSIO_BIN\" acp --name omp -- omp acp")).why, Why::Stopped);
    assert_eq!(ended_from_log(&log, Some("npx -y @agentclientprotocol/codex-acp")).why, Why::Stopped, "no `cursio acp` in it, so no agent's command to read");
    assert_eq!(ended_from_log(&log, None).why, Why::Stopped);
    // npm's words that carry no code, and a program's own error, are no reason.
    let talking = ended_through_npx("npm error It is likely you do not have the permissions", "npm error to access this file as the current user", false);
    assert_eq!(ended_from_log(&talking, Some(CODEX)).why, Why::Stopped);
    let own = ended_through_npx("Error: connect ECONNREFUSED 127.0.0.1:8080", "at TCPConnectWrap.afterConnect", false);
    assert_eq!(ended_from_log(&own, Some(CODEX)).why, Why::Stopped);
    // A Thread that came up and then ended has a program that stopped, whatever npm said in it.
    let up = ended_through_npx(first, rest, true);
    assert_eq!(ended_from_log(&up, Some(CODEX)).why, Why::Stopped);
    // The cause that npx met is told in the words of its reason, with `Try again`.
    let why = ended_from_log(&log, Some(CODEX)).why;
    assert!(why.is_a_start());
    assert_eq!(crate::chat_states::ended::ended_line("Codex", Some(1), why), adapter_words::line("Codex", Reason::NoRight));
}

#[test]
fn the_transcript_does_not_say_the_end_a_second_time() {
    let log = told(&told_for(Reason::Offline, None));
    // The band says the stop and folds what was printed under `Details`: neither is a line of the transcript as well.
    let hidden: Vec<usize> = (0..log.items.len()).filter(|at| is_ended_item(&log.items, *at)).collect();
    assert_eq!(hidden.len(), 2, "the note, and what was printed under it, which the band folds under Details: {hidden:?}");
    assert!(!is_ended_note(&not_put_in_place_note(Reason::Offline)), "it is a note of its own: the engine's words of an end are not this one");
}
