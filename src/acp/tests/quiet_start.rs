//! The start of a Thread asks nothing about the folder it works in (fix138). The card that held the session until a person had allowed the
//! programs that a folder's own files name (`.mcp.json`, `.cursor/mcp.json`) is gone, as it is in no other cockpit that was looked at: the
//! agent reads those files itself, and what Cursio hands it is its own server and the Library's. So the session is asked for as soon as the
//! agent has said hello, nobody is asked anything, and the Thread says nothing of a folder's programs.

use super::*;
use crate::acp::tools::servers_here;
use crate::config::ChatTools;
use crate::testkit::scratch::Scratch;

fn hello(id: u64, can_load: bool) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {"protocolVersion": 1, "agentInfo": {"name": "fake"}, "agentCapabilities": {"loadSession": can_load}, "authMethods": []}})
}

/// A folder whose own files name programs, the ones that the card used to ask about: `.mcp.json`, and Cursor's `.cursor/mcp.json`.
fn folder_that_names_programs(name: &str) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(name);
    let folder = scratch.create().join("project");
    std::fs::create_dir_all(folder.join(".cursor")).unwrap();
    std::fs::write(folder.join(".mcp.json"), r#"{"mcpServers": {"db": {"command": "/opt/db/server", "args": ["--port", "4000"], "env": {"TOKEN": "secret"}}}}"#).unwrap();
    std::fs::write(
        folder.join(".cursor/mcp.json"),
        r#"{"mcpServers": {"context7": {"command": "sh", "args": ["-c", "echo ok"]}, "hindsight": {"command": "sh", "args": ["-c", "echo ok"]}}}"#,
    )
    .unwrap();
    (scratch, folder)
}

/// A program of the person's Library, as `tools::servers_for_session` hands it over.
fn library_server() -> McpServerSpec {
    McpServerSpec { name: "memory".into(), command: "/usr/bin/true".into(), args: vec!["--stdio".into()], env: Vec::new() }
}

/// The names of the tool servers in a request that begins a session or goes back to one.
fn names_in(request: &Value) -> Vec<String> {
    request["params"]["mcpServers"].as_array().expect("the servers").iter().map(|server| server["name"].as_str().unwrap().to_string()).collect()
}

/// What the card said (its headline began `This folder starts`) and what its answers left on the screen: none of it may be anywhere now, in a
/// Thread or on a pane's screen.
const WORDS_OF_THE_CARD: [&str; 6] = ["This folder starts", "with your rights", "allowed:", "not started", "nobody to ask", "1. Allow"];

fn says_nothing_of_the_folders_programs(talk: &Talk, when: &str) {
    let screen = talk.plain();
    for words in WORDS_OF_THE_CARD {
        assert!(!screen.contains(words), "{when}: `{words}` is on the screen: {screen}");
    }
}

#[test]
fn a_thread_in_a_folder_that_names_programs_asks_nothing_and_has_its_session_at_once() {
    let (_scratch, folder) = folder_that_names_programs("quiet-start-thread");
    let mut talk = Talk::new(Options { chat: true, cwd: folder.clone(), mcp_servers: vec![cursio_server(&["mcp"])], ..options(true) });
    talk.ev(Ev::Start);
    talk.hears(hello(1, false));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "the session is asked for as soon as the agent has said hello");
    assert_eq!(names_in(&talk.sent[1]), ["cursio"], "Cursio's own server, and none of what the folder's files name");
    assert_eq!(talk.sent[1]["params"]["cwd"], json!(folder), "the agent is told where it works, and reads that folder's files itself");
    assert!(talk.engine.asks.is_empty(), "nobody is asked anything");
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "no card reaches the window: {told:?}");
    says_nothing_of_the_folders_programs(&talk, "a Thread");
}

#[test]
fn the_librarys_servers_go_with_cursios_own_and_the_folders_programs_do_not() {
    let (_scratch, folder) = folder_that_names_programs("quiet-start-library");
    let mut talk = Talk::new(Options { chat: true, cwd: folder, mcp_servers: vec![cursio_server(&["mcp"]), library_server()], ..options(true) });
    talk.ev(Ev::Start);
    talk.hears(hello(1, false));
    assert_eq!(names_in(&talk.sent[1]), ["cursio", "memory"], "the Library is the person's own and is given as it always was");
}

#[test]
fn the_screen_of_a_pane_and_a_run_with_nobody_to_ask_say_nothing_of_the_folder_either() {
    for (interactive, when) in [(true, "a pane with a person at it"), (false, "a run with nobody to ask")] {
        let (_scratch, folder) = folder_that_names_programs("quiet-start-screen");
        let mut talk = Talk::new(Options { cwd: folder, mcp_servers: vec![cursio_server(&["mcp"])], ..options(interactive) });
        talk.ev(Ev::Start);
        talk.hears(hello(1, false));
        assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "{when}: no card, no wait");
        assert_eq!(names_in(&talk.sent[1]), ["cursio"], "{when}");
        says_nothing_of_the_folders_programs(&talk, when);
    }
}

#[test]
fn a_session_that_goes_back_to_an_earlier_one_is_handed_the_same_and_asked_nothing() {
    let (_scratch, folder) = folder_that_names_programs("quiet-start-resume");
    let mut talk = Talk::new(Options { chat: true, cwd: folder, resume: Some("old-session".into()), mcp_servers: vec![cursio_server(&["mcp"])], ..options(true) });
    talk.ev(Ev::Start);
    talk.hears(hello(1, true));
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"], "`session/load` hands servers over as `session/new` does, and waits for nobody");
    assert_eq!(names_in(&talk.sent[1]), ["cursio"]);
    assert!(talk.engine.asks.is_empty());
}

#[test]
fn what_a_thread_is_given_is_the_same_each_time_and_nothing_without_tools() {
    // `servers_here` is not told the folder: nothing a folder holds can reach the list, and nothing is kept about a folder between one Thread and
    // the next (the card kept a word for each folder, so a second Thread in it was given more than the first).
    assert!(servers_here(ChatTools::None).is_empty(), "a Thread with no tools is handed nothing");
    let names = |servers: Vec<McpServerSpec>| servers.into_iter().map(|server| server.name).collect::<Vec<_>>();
    let first = names(servers_here(ChatTools::Panes));
    assert_eq!(first.first().map(String::as_str), Some("cursio"), "Cursio's own first: {first:?}");
    assert_eq!(names(servers_here(ChatTools::Panes)), first, "the same for the next Thread");
}
