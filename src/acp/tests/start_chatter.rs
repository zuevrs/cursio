//! What a failed start offers under its words (`Engine::fatal`): the last lines that the agent printed, without the lines of its own log of what it was doing. Hermes Agent's first start in a
//! new window ended with `no session: Internal error` and, under it, the last line of its own log (a line that begins with a date and `[INFO]`: a plugin registering a web provider) as if that were the
//! reason; Resume Thread then worked. A line of such a log is never offered as the reason, our own sentence takes its place, and a line that is an error stays. The agent here is a stand-in that prints the
//! lines of the test and answers `session/new` with the error that Hermes gave.

use super::*;
use crate::wire::AgentState;

/// Hermes Agent as a Thread starts it, in a window (the window is told what the engine says of the failure).
fn hermes() -> Options {
    Options { command: vec!["hermes".into(), "acp".into()], chat: true, ..options(true) }
}

const SAID: &str = "no session: Internal error";

/// Whether a line is our own sentence for a start that did not finish. It is known by what it names, the agent and the one thing to press, and not by its words: no line that the stand-in
/// prints names that thing.
fn is_our_sentence(line: &str) -> bool {
    line.contains("Hermes Agent") && line.contains("Resume Thread")
}

/// A Hermes that said `initialize`, was asked for a session, printed `lines` in order, and answered with an internal error.
fn failed_after(lines: &[&str]) -> Talk {
    let mut talk = Talk::new(hermes());
    up_with(&mut talk, json!({}));
    assert_eq!(talk.sent[1]["method"], "session/new");
    for line in lines {
        talk.ev(Ev::Log((*line).to_string()));
    }
    let asked = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "error": {"code": -32603, "message": "Internal error"}}));
    assert_eq!(talk.exit, Some(1), "a start that gave no session ends: {}", talk.plain());
    talk
}

/// What the window was told: the words of the failure, and the lines that were offered under them (the quiet note that follows).
fn told_of(talk: &Talk) -> (Vec<String>, Vec<String>) {
    let notes = |wanted: bool| -> Vec<String> {
        talk.chat
            .iter()
            .filter_map(|event| match event {
                chat::Event::Note { text, bad } if *bad == wanted => Some(text.clone()),
                _ => None,
            })
            .flat_map(|text| text.lines().map(str::to_string).collect::<Vec<_>>())
            .collect()
    };
    (notes(true), notes(false))
}

#[test]
fn a_start_that_printed_nothing_but_its_own_log_is_said_not_to_have_finished_and_offers_no_line_of_that_log() {
    let talk = failed_after(&[
        "2026-11-22 10:00:01,100 [INFO] gateway: the ACP server is starting",
        "2026-11-22 10:00:41,300 [INFO] plugins: registered web provider `search`",
    ]);
    let (said, offered) = told_of(&talk);
    assert_eq!(said, [SAID], "the failure is told as it was");
    assert!(matches!(offered.as_slice(), [line] if is_our_sentence(line)), "{offered:?}");
    // A terminal shows that sentence whole (a line is cut to the width of the terminal, which is eighty columns here) and no line of the log.
    let screen = talk.plain();
    assert!(screen.contains(offered[0].as_str()) && !screen.contains("registered web provider"), "{screen}");
    // The state of the pane says the failure, and no line of the log.
    assert!(talk.told.iter().all(|told| told.message.as_deref().is_none_or(|message| !message.contains("[INFO]"))), "{:?}", talk.told);
}

#[test]
fn a_start_whose_last_line_is_an_error_offers_that_line_and_not_the_log_before_it() {
    let talk = failed_after(&[
        "2026-11-22 10:00:01,100 [INFO] gateway: the ACP server is starting",
        "[ERROR] gateway: the plugin `search` could not start: no key",
    ]);
    let (said, offered) = told_of(&talk);
    assert_eq!(said, [SAID]);
    assert_eq!(offered, ["[ERROR] gateway: the plugin `search` could not start: no key"]);
}

#[test]
fn an_error_that_the_log_held_stays_when_the_agent_went_on_to_say_more_of_its_own_log_after_it() {
    let talk = failed_after(&[
        "2026-11-22 10:00:01,100 [INFO] gateway: the ACP server is starting",
        "2026-11-22 10:00:02,200 [ERROR] gateway: the plugin `search` could not start",
        "2026-11-22 10:00:03,300 [INFO] gateway: shutting down",
    ]);
    let (_, offered) = told_of(&talk);
    assert_eq!(offered, ["2026-11-22 10:00:02,200 [ERROR] gateway: the plugin `search` could not start"]);
}

#[test]
fn a_trace_is_offered_whole_to_its_last_line() {
    let trace = ["Traceback (most recent call last):", "  File \"gateway.py\", line 3, in start", "KeyError: 'provider'"];
    let talk = failed_after(&trace);
    let (said, offered) = told_of(&talk);
    assert_eq!(said, [SAID]);
    assert_eq!(offered, trace);
}

#[test]
fn an_agent_that_printed_nothing_is_offered_no_line_and_no_sentence_of_ours() {
    let talk = failed_after(&[]);
    let (said, offered) = told_of(&talk);
    assert_eq!(said, [SAID]);
    assert!(offered.is_empty(), "{offered:?}");
}

/// Pi as a Thread starts it, from a PATH that has no `pi` (C202 of 2026-12-05): the adapter starts and answers `initialize`, and then cannot start the program that it adapts.
fn pi_without_its_program(failure: Value, printed: &[&str]) -> Talk {
    let mut talk = Talk::new(Options { command: vec!["npx".into(), "-y".into(), "pi-acp@0.0.35".into()], chat: true, ..options(true) });
    up_with(&mut talk, json!({}));
    assert_eq!(talk.sent[1]["method"], "session/new");
    for line in printed {
        talk.ev(Ev::Log((*line).to_string()));
    }
    let asked = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "error": failure}));
    assert_eq!(talk.exit, Some(1), "a start that gave no session ends: {}", talk.plain());
    talk
}

/// The adapter's own sentence for a program that is not there, as the real one said it (the way to install it is the adapter's own words).
const SENTENCE: &str = "Internal error: Could not start pi: executable not found (command: pi). Pi needs to be installed before it can run in ACP clients. Install it via npm install -g @earendil-works/pi-coding-agent or ensure pi is on your PATH. Then try again.";

/// What the adapter prints to its error output for that failure: the request that failed, with its parameters, and the error object, in the way that a program inspects an object.
const DUMP: [&str; 9] = [
    "Error handling request {",
    "  jsonrpc: '2.0',",
    "  method: 'session/new',",
    "  id: 2,",
    "  params: { cwd: '/private/tmp/live/work-pi', mcpServers: [] }",
    "} {",
    "  code: -32603,",
    "  message: 'Internal error: Could not start pi: executable not found (command: pi). Pi needs to be installed before it can run in ACP clients.',",
    "}",
];

#[test]
fn a_program_that_is_not_there_is_one_note_with_the_agents_sentence_and_not_a_second_with_the_dump_of_its_request() {
    let talk = pi_without_its_program(json!({"code": -32603, "message": SENTENCE}), &DUMP);
    let (said, offered) = told_of(&talk);
    assert_eq!(said, [format!("no session: {SENTENCE}")], "the sentence as the adapter said it");
    assert!(offered.is_empty(), "no second note under the sentence: {offered:?}");
    // The Thread's own events carry no line of the dump at all, and neither does what the pane is told or the terminal that shows the failure.
    let all = format!("{:?}", talk.chat);
    assert!(!all.contains("params:") && !all.contains("mcpServers"), "{all}");
    assert!(talk.told.iter().all(|told| told.message.as_deref().is_none_or(|message| !message.contains("params:"))), "{:?}", talk.told);
    assert!(!talk.plain().contains("mcpServers"), "{}", talk.plain());
    assert_eq!(talk.told.last().and_then(|told| told.state), Some(AgentState::Error));
}

#[test]
fn a_failure_with_the_name_of_a_code_and_not_a_sentence_still_offers_what_the_agent_printed() {
    // `Internal error (storage_unavailable)` says nothing that a person can act on, so the last lines of the output are still offered under it, as before.
    let talk = pi_without_its_program(json!({"code": -32603, "message": "Internal error", "data": {"details": "storage_unavailable"}}), &DUMP);
    let (said, offered) = told_of(&talk);
    assert_eq!(said, ["no session: Internal error (storage_unavailable)"]);
    assert_eq!(offered, DUMP[3..], "the last six lines");
    // A sentence of the agent's own with nothing printed beside it is one note, as it always was.
    let talk = pi_without_its_program(json!({"code": -32603, "message": SENTENCE}), &[]);
    let (said, offered) = told_of(&talk);
    assert_eq!((said.len(), offered.len()), (1, 0));
}
