//! The cards that a restart leaves where it could not bring a Thread back (`build288_restart_tells_the_truth`, the study of what survives a restart): the events of
//! `not_brought_back_events` are the ones `cursio acp` tells of a Thread that failed to come up, so the pane is the Thread of an agent that did not open, with its card and
//! its ways out, and not a bare shell with a line of words. Nothing here runs a program: the Thread is told what the program would tell.

use super::*;
use crate::testkit::acp::{parse_args as parse_acp_args, spawn_failure_events};
use crate::testkit::thread_states::describe;
use crate::chat::{ChatLog, Event};

fn told(events: &[Event]) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event.clone());
    }
    log
}

#[test]
fn a_session_that_is_gone_is_the_card_of_a_thread_that_did_not_open_and_names_the_agent() {
    let log = told(&not_brought_back_events("Codex", "/w", &NotBroughtBack::SessionGone("old-1".into())));
    assert!(did_not_open(&log), "it was asked for a session and could not come up: the card of a Thread that did not open");
    assert_eq!(log.session.as_deref(), Some("old-1"), "the card's `Try again` goes back to the session that was asked for");
    assert!(log.over && !log.ready);
    let state = state_of(&log, None, false);
    assert!(matches!(state, State::Failed { .. }), "{state:?}");
    let said = describe(&state, "Codex");
    // Mended to the new fact: the title of the card names the agent.
    assert!(said.starts_with("failed: Codex did not open this Thread: Codex no longer has the earlier messages"), "the reason is the card's own, in the agent's name: {said}");
}

#[test]
fn a_program_that_is_not_there_is_the_card_of_an_agent_that_is_not_installed() {
    let log = told(&not_brought_back_events("Codex", "/w", &NotBroughtBack::NotInstalled("codex".into())));
    assert!(log.over && !log.ready, "it never came up");
    assert!(!did_not_open(&log), "it held no session to go back to: the card is the one for an agent that is not installed");
    assert_eq!(ended_from_log(&log, None), Ended { code: Some(127), why: Why::NotInstalled });
    let said = format!("cursio: acp: cannot run codex: {}", crate::io_words::why(&std::io::Error::from_raw_os_error(2)));
    assert_eq!(ended_details_in(&log), vec![said], "what the program would have printed is under Details");
}

#[test]
fn the_events_of_a_program_that_is_not_there_are_the_ones_the_start_of_the_agent_tells() {
    let program = "/nonexistent/restart-truth-agent";
    let args: Vec<String> = ["--name", "Codex", "--cwd", "/tmp", "--", program, "acp"].into_iter().map(str::to_string).collect();
    let options = parse_acp_args(&args, true, true, 80).expect("valid acp args");
    // What the operating system says of a program that is not there (`ENOENT`), as a start that really failed is told it.
    let err = std::io::Error::from_raw_os_error(2);
    let (_, _, told_by_the_start) = spawn_failure_events(&options, program, &err);
    // The folder is written as the start writes it (a link in its path is followed), so the restart is given the folder that the start named.
    let Event::Hello { cwd, .. } = &told_by_the_start[0] else { panic!("a start tells who it is first: {:?}", told_by_the_start[0]) };
    assert_eq!(
        not_brought_back_events("Codex", cwd, &NotBroughtBack::NotInstalled(program.to_string())),
        told_by_the_start.to_vec(),
        "a start that failed and a restart that did not start are one card: the same events"
    );
}
