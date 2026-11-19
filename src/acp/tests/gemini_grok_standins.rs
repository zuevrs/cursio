//! A real process in the place of Gemini CLI and of Grok, run through a real engine from its start to its end (`drive`): the lines of each agent go through a real
//! pipe in the order that its own handshake gives, so that a Thread's side of each agent is looked at while it is at work and not only a line at a time
//! (`gemini_dialect`, `grok_dialect`). The stand-in is a shell script that says the lines of its conversation one stage after another, each after the line of the
//! engine that it waits for, and writes down what the engine said. No agent runs: the script is the whole of it. What a real turn of each agent says is owed
//! (the ledger of owed checks).

use super::dialect_helpers::thread_of;
use super::drive::{Drive, drive, script};
use super::warm::scratch;
use super::*;
use crate::vendors::VendorId;
use std::path::{Path, PathBuf};

/// A stand-in agent that holds a conversation: the script waits for one line of the engine, writes it into a log, and says the lines of the next stage of `stages`
/// (a stage may say nothing); when the stages are over it ends. Its lines are in a file that the script reads by number, so that no line has to be quoted for a shell.
/// It gives the command that starts it, the log, and the file of its lines (which the test takes away when it is done).
fn conversation(test: &str, stages: &[Vec<Value>]) -> (Vec<String>, PathBuf, PathBuf) {
    let data = scratch(test, "lines");
    let log = scratch(test, "log");
    let (mut lines, mut body, mut said) = (String::new(), String::new(), 0);
    for stage in stages {
        body.push_str(&format!("read -r heard\nprintf '%s\\n' \"$heard\" >> '{}'\n", log.display()));
        if !stage.is_empty() {
            let from = said + 1;
            for line in stage {
                lines.push_str(&line.to_string());
                lines.push('\n');
                said += 1;
            }
            body.push_str(&format!("sed -n '{from},{said}p' '{}'\n", data.display()));
        }
    }
    std::fs::write(&data, lines).expect("the lines of the stand-in");
    (script(test, &body), log, data)
}

/// What the agent was told by the engine, one value for each line, in the order it was told.
fn heard_by(log: &Path) -> Vec<Value> {
    std::fs::read_to_string(log).expect("the log of the stand-in").lines().map(|line| serde_json::from_str(line).expect("a line of JSON")).collect()
}

/// A notice of the agent about its session: what `session/update` carries.
fn notice(update: Value) -> Value {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": update}})
}

/// The Thread of `vendor` as a program that gives one prompt and ends (`once`), with nobody to ask: the card's own line, and `approve` for what the agent asks.
fn once_with(vendor: VendorId, approve: Approve) -> Options {
    Options { approve, prompt: Some("run echo hello".into()), once: true, chat: false, interactive: false, ..thread_of(vendor) }
}

/// The end of the run is the engine saying that it ends with code 0.
const ENDS: &str = "Exit(0)";

#[test]
fn a_stand_in_that_talks_like_gemini_is_started_asked_allowed_and_ended_through_a_real_pipe() {
    use super::gemini_dialect::{ASK, hello, session};
    let stages = [
        vec![hello(1)],
        vec![json!({"jsonrpc": "2.0", "id": 2, "result": session()})],
        vec![notice(call("t1", "echo hello", "execute", "pending")), permission_request(70, "t1", &ASK)],
        vec![notice(said("hello from the stand-in")), json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}})],
    ];
    let (run, log, data) = conversation("gemini-standin", &stages);
    let said = drive(once_with(VendorId::Gemini, Approve::All), Drive { run: Some(run), until: Some(ENDS), ..Drive::default() });
    let heard = heard_by(&log);
    let methods: Vec<&str> = heard.iter().map(|line| line["method"].as_str().unwrap_or("(answer)")).collect();
    assert_eq!(methods, ["initialize", "session/new", "session/prompt", "(answer)"], "{said:#?}");
    assert_eq!(heard[2]["params"]["prompt"][0]["text"], "run echo hello", "the prompt the Thread began with: {:?}", heard[2]);
    // Nothing asked a person: the policy chose the one that allows once, by the kind that the agent gave it.
    assert_eq!(heard[3]["id"], 70);
    assert_eq!(heard[3]["result"]["outcome"], json!({"outcome": "selected", "optionId": "proceed_once"}), "{said:#?}");
    assert!(said.iter().any(|line| line.contains("hello from the stand-in")), "the answer of the agent is shown: {said:#?}");
    assert!(said.iter().any(|line| line == ENDS), "the run ends at the end of the turn: {said:#?}");
    let _ = (std::fs::remove_file(&log), std::fs::remove_file(&data));
}

#[test]
fn a_stand_in_that_talks_like_grok_is_started_refused_what_nobody_was_asked_and_ended_through_a_real_pipe() {
    use super::grok_dialect::{ASK, hello, session};
    let stages = [
        vec![hello(1)],
        vec![json!({"jsonrpc": "2.0", "id": 2, "result": session()})],
        vec![notice(call("t1", "Execute `echo hello`", "execute", "pending")), permission_request(70, "t1", &ASK)],
        vec![notice(said("hello from the stand-in")), json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}})],
    ];
    let (run, log, data) = conversation("grok-standin", &stages);
    let said = drive(once_with(VendorId::Grok, Approve::Ask), Drive { run: Some(run), until: Some(ENDS), ..Drive::default() });
    let heard = heard_by(&log);
    let methods: Vec<&str> = heard.iter().map(|line| line["method"].as_str().unwrap_or("(answer)")).collect();
    assert_eq!(methods, ["initialize", "session/new", "session/prompt", "(answer)"], "{said:#?}");
    // Nobody is there to ask, and saying no is the safe answer: of the four options of Grok's record it is the plain no that is chosen, and not the one that refuses for good.
    assert_eq!(heard[3]["id"], 70);
    assert_eq!(heard[3]["result"]["outcome"], json!({"outcome": "selected", "optionId": "reject-once"}), "{said:#?}");
    assert!(said.iter().any(|line| line.contains("hello from the stand-in")), "the answer of the agent is shown: {said:#?}");
    assert!(said.iter().any(|line| line == ENDS), "the run ends at the end of the turn: {said:#?}");
    let _ = (std::fs::remove_file(&log), std::fs::remove_file(&data));
}
