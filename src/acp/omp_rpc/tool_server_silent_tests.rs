//! A tool server that does not answer (b4835). omp's own list names the tool servers of a session; Cursio starts each one and asks it for its tools while the bridge is held, and asks it
//! again for every call of a tool. A server that took a question and said nothing held the whole Thread at its start (a read of its pipe waited for ever), and a call that it never
//! answered held the turn. Now each question has a time, what ran out is told in words (the server did not start, or did not answer the call), and a person who stops the turn ends the
//! wait at once. The servers here are programs of the test's own folder; no real tool server is started, and no environment variable is set.
//!
//! A server that says nothing keeps its output open: a script that ENDS in `exec cat > /dev/null` gives its output to the null device, which closes it for the reader, and that is a
//! server that closed its output (`closes_its_output`), not a silent one. A server that is asked for its first answer is given a long time to start, because a loaded machine takes
//! long to start any program; only the time of a question that is meant to run out is short.

#![cfg(unix)]

use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::stage;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The times that a silent server is given: the question is meant to run out, so they are short, and nothing a machine does makes a silent server say a word.
const SHORT: Waits = Waits { start: Duration::from_millis(600), call: Duration::from_millis(600) };

/// The times of a server that is meant to answer: long enough for a loaded machine to start a program and read what it says.
const GENEROUS: Waits = Waits { start: Duration::from_secs(30), call: Duration::from_secs(30) };

/// A server that reads what it is told and never says a word, its output open.
fn silent(folder: &std::path::Path) -> String {
    stage::executable(&folder.join("silent-server"), "#!/bin/sh\ncat > /dev/null\n").display().to_string()
}

/// A server that closes its output at once and goes on reading: the program that replaces the shell writes to the null device, and the pipe to Cursio has no writer left.
fn closes_its_output(folder: &std::path::Path) -> String {
    stage::executable(&folder.join("closing-server"), "#!/bin/sh\nexec cat > /dev/null\n").display().to_string()
}

/// A server that answers `initialize` and then says nothing to anything, its output open.
fn quiet_after_start(folder: &std::path::Path) -> String {
    let script = "#!/bin/sh\n\
        IFS= read -r asked\n\
        printf '%s\\n' '{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":\"2024-11-05\",\"capabilities\":{}}}'\n\
        cat > /dev/null\n";
    stage::executable(&folder.join("quiet-server"), script).display().to_string()
}

/// A server that answers the three questions of a session (`initialize`, `tools/list` and one `tools/call`), at once.
fn answering(folder: &std::path::Path) -> String {
    let script = "#!/bin/sh\n\
        IFS= read -r initialize\n\
        printf '%s\\n' '{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{}}'\n\
        IFS= read -r initialized\n\
        IFS= read -r list\n\
        printf '%s\\n' '{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"tools\":[{\"name\":\"ping\",\"description\":\"says pong\",\"inputSchema\":{\"type\":\"object\"}}]}}'\n\
        IFS= read -r call\n\
        printf '%s\\n' '{\"jsonrpc\":\"2.0\",\"id\":3,\"result\":{\"content\":[{\"type\":\"text\",\"text\":\"pong\"}]}}'\n\
        cat > /dev/null\n";
    stage::executable(&folder.join("answering-server"), script).display().to_string()
}

/// A flag that nobody sets: a call that is not stopped.
fn never() -> crate::mcp::Cancel {
    crate::mcp::Cancel::new(AtomicBool::new(false))
}

/// The client of a server that was started, or the reason it was not.
fn started(program: &str, waits: Waits) -> StdioMcpClient {
    match StdioMcpClient::spawn_within(program, &[], &[], waits) {
        Ok(client) => client,
        Err(why) => panic!("the server did not start: {why}"),
    }
}

#[test]
fn a_tool_server_that_never_answers_does_not_start_and_does_not_hold_the_caller() {
    let scratch = Scratch::new("omp-tool-silent");
    let program = silent(scratch.create());
    let began = Instant::now();
    let Err(why) = StdioMcpClient::spawn_within(&program, &[], &[], SHORT) else { panic!("a server that says nothing did not start") };
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(30)), "the question had no end: it was waited for {:?}", began.elapsed());
    assert!(why.contains("did not answer"), "{why}");
}

#[test]
fn a_tool_server_that_closes_its_output_ends_the_wait_at_once_and_says_so() {
    let scratch = Scratch::new("omp-tool-closing");
    let program = closes_its_output(scratch.create());
    let began = Instant::now();
    let Err(why) = StdioMcpClient::spawn_within(&program, &[], &[], GENEROUS) else { panic!("a server that closed its output did not start") };
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(25)), "the wait went on for {:?} after the output was closed", began.elapsed());
    assert!(why.contains("closed stdout"), "{why}");
}

#[test]
fn a_tool_server_that_goes_quiet_after_it_started_says_that_it_did_not_answer_the_list_and_the_call() {
    let scratch = Scratch::new("omp-tool-quiet");
    let program = quiet_after_start(scratch.create());
    let mut client = started(&program, GENEROUS);
    client.waits = SHORT;
    let listed = client.list_tools();
    assert!(listed.as_ref().err().is_some_and(|why| why.contains("did not answer")), "{:?}", listed.as_ref().err());
    let called = client.call_tool("ping", &json!({}), &never());
    assert_eq!(called.is_error, Some(true), "{:?}", called.result);
    assert!(called.result.to_string().contains("did not answer"), "{:?}", called.result);
}

#[test]
fn a_call_that_the_person_stops_ends_at_once_though_the_server_was_given_all_the_time_it_wanted() {
    let scratch = Scratch::new("omp-tool-stopped");
    let program = quiet_after_start(scratch.create());
    let mut client = started(&program, GENEROUS);
    client.waits = Waits { start: Duration::from_secs(20), call: Duration::from_secs(300) };
    let stop = never();
    let began = Instant::now();
    let called = std::thread::scope(|scope| {
        let stopper = std::sync::Arc::clone(&stop);
        scope.spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            stopper.store(true, Ordering::Relaxed);
        });
        client.call_tool("ping", &json!({}), &stop)
    });
    assert!(began.elapsed() < Duration::from_secs(60), "a stopped call was waited for {:?}", began.elapsed());
    assert_eq!(called.is_error, Some(true), "{:?}", called.result);
    assert!(called.result.to_string().contains("cancelled"), "{:?}", called.result);
}

#[test]
fn a_tool_server_that_answers_in_time_is_heard_as_it_was() {
    let scratch = Scratch::new("omp-tool-answering");
    let program = answering(scratch.create());
    let mut client = started(&program, GENEROUS);
    let Ok(tools) = client.list_tools() else { panic!("it did not list its tools") };
    assert_eq!(tools.iter().map(|tool| tool.name.as_str()).collect::<Vec<_>>(), ["ping"]);
    let called = client.call_tool("ping", &json!({}), &never());
    assert_ne!(called.is_error, Some(true), "{:?}", called.result);
    assert!(called.result.to_string().contains("pong"), "{:?}", called.result);
}

#[test]
fn a_session_whose_tool_server_says_nothing_goes_on_and_the_thread_is_told_which_server_and_why() {
    let scratch = Scratch::new("omp-tool-bridge");
    let program = silent(scratch.create());
    let mut bridge = OmpRpcBridge::new();
    bridge.tool_waits = SHORT;
    let params = json!({"mcpServers": [{"name": "quiet", "command": program, "args": [], "env": []}]});
    let began = Instant::now();
    let notes = bridge.configure_mcp_servers(&params, &mut Vec::new());
    assert!(began.elapsed() < Duration::from_secs(60), "the session waited {:?} for a server that says nothing", began.elapsed());
    let said: Vec<String> = notes
        .iter()
        .filter_map(|note| match note {
            Message::Notice { params, .. } => params["update"]["message"].as_str().map(str::to_string),
            _ => None,
        })
        .collect();
    assert!(said.iter().any(|line| line.contains("quiet") && line.contains("did not answer")), "{said:?}");
    assert!(bridge.host_tool_backends.is_empty(), "no tool of a server that did not start is offered");
}

#[test]
fn a_tool_server_that_answers_is_offered_to_the_session_and_not_spoken_of() {
    let scratch = Scratch::new("omp-tool-offered");
    let program = answering(scratch.create());
    let mut bridge = OmpRpcBridge::new();
    bridge.tool_waits = GENEROUS;
    let params = json!({"mcpServers": [{"name": "pinger", "command": program, "args": [], "env": []}]});
    let notes = bridge.configure_mcp_servers(&params, &mut Vec::new());
    assert!(notes.is_empty(), "a server that answered is not spoken of");
    assert_eq!(bridge.host_tool_backends.len(), 1);
}
