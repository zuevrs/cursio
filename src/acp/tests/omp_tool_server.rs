//! A tool server that a session lists and that does not start is left out of the tools, and the person is told once, in one quiet line of the Thread's own words
//! (b2948). It was left out and nothing said so: the agent had no tool of it and the person did not know why. The reason is told in the words of `io_words::why`,
//! never as `(os error 193)`. The bridge is asked in the lines that the engine writes; no real omp is run.

use super::*;
use crate::acp::omp_rpc::OmpRpcBridge;
use crate::acp::wire::Message;

fn new_session(id: u64, servers: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": "session/new", "params": {"cwd": ".", "mcpServers": servers}}).to_string()
}

/// The notes that the bridge told the Thread: how loud, and the words.
fn notes_of(told: &[Message]) -> Vec<(String, String)> {
    told.iter()
        .filter_map(|message| match message {
            Message::Notice { method, params } if method == "session/update" && params["update"]["sessionUpdate"] == "notice" => {
                let update = &params["update"];
                Some((update["level"].as_str().unwrap_or_default().to_string(), update["message"].as_str().unwrap_or_default().to_string()))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_tool_server_whose_program_is_not_there_is_told_once_in_one_quiet_line_that_names_it() {
    let mut bridge = OmpRpcBridge::new();
    let servers = json!([{"name": "docs", "command": "cursio-test-no-such-tool-server", "args": [], "env": []}]);

    let (_, told) = bridge.from_engine(&new_session(2, servers.clone()));
    let notes = notes_of(&told);
    assert_eq!(notes.len(), 1, "one line for the server that did not start: {told:?}");
    assert_eq!(notes[0].0, "info", "a quiet line, and no error");
    // Mended to the new fact (2026-11-22, when the work of several days was put on today's main): the line says `MCP server`, the word of the person who set the server up, and not
    // `tool server`, which `words_insiders_tests` keeps out of everything a person reads.
    assert_eq!(notes[0].1, "The MCP server docs did not start: cursio-test-no-such-tool-server is not on this computer");

    // The same list is read again by the next session of the same program (a load, a fork): the line is not said again.
    let (_, told) = bridge.from_engine(&new_session(3, servers));
    assert!(notes_of(&told).is_empty(), "told once for the session: {told:?}");
}

#[test]
fn a_program_that_cannot_be_run_is_told_by_its_reason_in_words_and_never_by_the_number_of_the_system() {
    // A file that is no program: Windows says that it is not a valid application (os error 193), Unix that it may not be run (os error 13). Each is a reason in words.
    let file = std::env::temp_dir().join(format!("cursio-tool-server-{}.txt", std::process::id()));
    std::fs::write(&file, "this is no program").expect("a file to name as a program");
    let servers = json!([{"name": "plain", "command": file.display().to_string(), "args": [], "env": []}]);

    let mut bridge = OmpRpcBridge::new();
    let (_, told) = bridge.from_engine(&new_session(2, servers));
    let _ = std::fs::remove_file(&file);

    let notes = notes_of(&told);
    assert_eq!(notes.len(), 1, "one line: {told:?}");
    let words = &notes[0].1;
    assert!(words.starts_with("The MCP server plain did not start: "), "{words}");
    assert!(!words.contains("os error"), "the reason is in words: {words}");
}
