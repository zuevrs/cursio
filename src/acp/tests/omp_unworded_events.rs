//! A line of omp's own protocol that the Thread has no word for is not shown under a failure as omp's own words (`fix139`, i9, b412). omp says
//! `{"type":"advisor_cost_changed"}` in the first second of a run (line 9 of the recorded wire `omp-18.13.3-rpc-pong`), `RpcEvent` does not read
//! it, so `cli.rs` hands it to the engine as talk, and the engine keeps the last lines of the agent's talk to show them at the end of a run that
//! went wrong. The real check of 2026-10-29 (C14) had a Thread that could not go back to its session say `no session: ...` and then, in a second
//! note, that raw line. The names of such events are a list on omp's card (`vendors::omp::UNWORDED_EVENTS`); every other line is shown as it was.

use super::cassette::Cassette;
use super::*;
use crate::acp::omp_rpc::parse_stdout_frame;
use crate::vendors::omp::UNWORDED_EVENTS;

const WIRE: &str = "omp-18.13.3-rpc-pong";
const ASKED: &str = "00000000-0000-4000-8000-00000000c014";
/// The session that omp began instead: an id of its own, with nothing of the one that was asked for in it.
const BEGUN: &str = "01a184c8-7000-7000-8000-0123456789ab";

/// What omp printed on the ninth line of its recorded wire: `advisor_cost_changed`, as it went over the pipe.
fn advisor_line() -> String {
    let wire = Cassette::load(WIRE);
    let line = wire.lines.iter().find(|line| line.at == 9).expect("the wire has nine lines");
    assert!(line.d == '<' && line.text.contains("advisor_cost_changed"), "line 9 of the wire is no longer the event that this test is about: {line:?}");
    line.text.clone()
}

/// An omp Thread that is asked to go back to a session that omp does not have, with the load not answered yet.
fn omp_resuming() -> Talk {
    let mut talk = Talk::new(Options { omp_rpc: true, resume: Some(ASKED.into()), ..chatty() });
    up_with(&mut talk, omp_capabilities());
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"], "omp is asked for the session it was given");
    talk
}

/// omp's answer to the load that makes the load a failure: the session that it began instead (`omp_resume_new.rs`).
fn answers_with_a_new_session(talk: &mut Talk) {
    let mut result = omp_session("anthropic/claude-sonnet-4-5", "auto", &["low", "high"], "default");
    result["sessionId"] = json!(BEGUN);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": result}));
}

/// The notes that the window was told, in order, by whether they are an error.
fn notes(told: &[chat::Event]) -> Vec<(String, bool)> {
    told.iter().filter_map(|event| match event { chat::Event::Note { text, bad } => Some((text.clone(), *bad)), _ => None }).collect()
}

#[test]
fn a_thread_that_could_not_go_back_does_not_show_an_event_that_omp_has_no_words_for_as_omps_own_words() {
    let mut talk = omp_resuming();
    talk.ev(Ev::Noise(advisor_line()));
    answers_with_a_new_session(&mut talk);
    let told = talk.heard();
    let said = notes(&told);
    assert_eq!(said, [(format!("no session: omp does not have the session {ASKED}"), true)], "only the failure is told, and no second note with the agent's raw line: {told:?}");
    assert!(!format!("{told:?}").contains("advisor_cost_changed"), "{told:?}");
}

#[test]
fn what_else_omp_printed_is_still_shown_under_the_failure() {
    let mut talk = omp_resuming();
    talk.ev(Ev::Noise("omp: the model list could not be read".to_string()));
    // An event of omp that nobody has named is shown as it was, and so is a line that only looks like a named one. The named one stands in
    // the middle: the engine keeps eight lines and a failure shows the last six, so an event that was kept would push the first line out.
    talk.ev(Ev::Noise(r#"{"type":"an_event_that_nobody_named"}"#.to_string()));
    talk.ev(Ev::Noise(advisor_line()));
    talk.ev(Ev::Noise(r#"[{"type":"advisor_cost_changed"}]"#.to_string()));
    talk.ev(Ev::Noise(r#"{"kind":"advisor_cost_changed"}"#.to_string()));
    talk.ev(Ev::Noise(r#"{"type":5}"#.to_string()));
    talk.ev(Ev::Noise("the advisor_cost_changed event".to_string()));
    answers_with_a_new_session(&mut talk);
    let said = notes(&talk.heard());
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].1 && !said[1].1, "the failure, and then what the agent printed: {said:?}");
    let shown: Vec<&str> = said[1].0.lines().collect();
    assert_eq!(
        shown,
        [
            "omp: the model list could not be read",
            r#"{"type":"an_event_that_nobody_named"}"#,
            r#"[{"type":"advisor_cost_changed"}]"#,
            r#"{"kind":"advisor_cost_changed"}"#,
            r#"{"type":5}"#,
            "the advisor_cost_changed event",
        ],
        "the line of the list is the only one that is left out"
    );
}

#[test]
fn an_event_with_more_in_it_and_spaces_around_it_is_the_same_event() {
    let mut talk = omp_resuming();
    talk.ev(Ev::Noise(r#"  {"type":"advisor_cost_changed","cost":0.00219668,"currency":"USD"}  "#.to_string()));
    talk.ev(Ev::Noise("an ordinary line".to_string()));
    answers_with_a_new_session(&mut talk);
    let said = notes(&talk.heard());
    assert_eq!(said.len(), 2, "{said:?}");
    assert_eq!(said[1].0, "an ordinary line", "{said:?}");
}

#[test]
fn only_omps_card_names_events_and_an_agent_without_one_is_shown_every_line() {
    // The same line in a Thread that is no omp's (`omp_rpc` off, and a command that is no omp's) is the agent's own talk as it was.
    let mut talk = Talk::new(Options { resume: Some(ASKED.into()), ..chatty() });
    up_with(&mut talk, omp_capabilities());
    talk.ev(Ev::Noise(advisor_line()));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32602, "message": "no such session"}}));
    let said = notes(&talk.heard());
    assert!(said.iter().any(|(text, bad)| !bad && text.contains("advisor_cost_changed")), "{said:?}");
}

/// The list is the events of the recorded wire that the decoder of omp's protocol does not read, and nothing else: a name that the decoder
/// reads is a name that has words of the Thread's, and an event of the wire that the decoder does not read has to be named here (or be read).
#[test]
fn the_list_is_what_the_recorded_wire_has_that_the_decoder_does_not_read() {
    let wire = Cassette::load(WIRE);
    let mut unread: Vec<String> = Vec::new();
    for line in wire.lines.iter().filter(|line| line.d == '<') {
        let Ok(value) = serde_json::from_str::<Value>(&line.text) else { continue };
        let Some(kind) = value.get("type").and_then(Value::as_str) else { continue };
        if parse_stdout_frame(&line.text).is_none() && !unread.iter().any(|seen| seen == kind) {
            unread.push(kind.to_string());
        }
    }
    unread.sort();
    let mut named: Vec<String> = UNWORDED_EVENTS.iter().map(|name| name.to_string()).collect();
    named.sort();
    assert_eq!(unread, named, "the events that omp printed and the decoder does not read, and the names on omp's card");
    for name in UNWORDED_EVENTS {
        let line = format!(r#"{{"type":"{name}"}}"#);
        assert!(parse_stdout_frame(&line).is_none(), "{name} is read by the decoder now: it has words, and is no name for this list");
    }
}
