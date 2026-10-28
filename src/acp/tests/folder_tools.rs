//! The tool programs that a folder's own files name are handed to the agent only after the person has allowed them: the card is asked
//! once, before the session begins, by the one place that every session goes through, so that omp's own client (which is driven in this
//! process, from what the engine says) is asked through it and keeps the same word in the same file.

use super::*;
use crate::acp::folder_tools::{self, Folder, Held};
use crate::testkit::scratch::Scratch;

fn db() -> McpServerSpec {
    McpServerSpec {
        name: "db".into(),
        command: "/opt/db/server".into(),
        args: vec!["--port".into(), "4000".into()],
        env: vec![("TOKEN".into(), "secret".into())],
    }
}

fn db_fingerprint() -> String {
    folder_tools::fingerprint(&[db()])
}

/// What `tools::servers_here` makes for a folder that names `db` and has not been allowed it: the session as it is without, and what is
/// held for the card (the session as it is with).
fn held_for(folder: &Path, store: &Path) -> (Vec<McpServerSpec>, Held) {
    let named = Folder { servers: vec![db()], fingerprint: db_fingerprint(), allowed: false };
    let held = Held::new(folder, store, named, vec![cursio_server(&["mcp"]), db()], Vec::new());
    (vec![cursio_server(&["mcp"])], held)
}

fn asking(chat: bool, interactive: bool, folder: &Path, store: &Path) -> Options {
    let (without, held) = held_for(folder, store);
    Options { chat, interactive, mcp_servers: without, folder_tools: Some(held), ..options(interactive) }
}

fn hello(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {"protocolVersion": 1, "agentInfo": {"name": "fake"}, "agentCapabilities": {}, "authMethods": []}})
}

/// The names of the tool servers in a request that begins a session.
fn names_in(request: &Value) -> Vec<String> {
    request["params"]["mcpServers"].as_array().expect("the servers").iter().map(|server| server["name"].as_str().unwrap().to_string()).collect()
}

/// A place for a folder and for the file that keeps the word, with the folder made.
fn place(name: &str) -> (Scratch, PathBuf, PathBuf) {
    let scratch = Scratch::new(name);
    let folder = scratch.create().join("project");
    std::fs::create_dir_all(&folder).unwrap();
    let store = scratch.path().join("folder-tools.json");
    (scratch, folder, store)
}

/// The card that a window was told of: its number, kind, title, block, offers and shape.
fn card_of(told: &[chat::Event]) -> (u64, chat::AskKind, String, Vec<chat::Detail>, Vec<String>, chat::Shape) {
    told.iter()
        .rev()
        .find_map(|event| match event {
            chat::Event::Ask { id, what, title, details, offers, shape } => Some((*id, *what, title.clone(), details.clone(), offers.clone(), shape.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a question in {told:?}"))
}

/// A Thread whose agent has said hello, with the card of the folder up: the place, the conversation, and the card's number.
fn asked() -> (Scratch, PathBuf, PathBuf, Talk, u64) {
    let (scratch, folder, store) = place("folder-tools-engine");
    let mut talk = Talk::new(asking(true, true, &folder, &store));
    talk.ev(Ev::Start);
    talk.hears(hello(1));
    let told = talk.heard();
    let (id, ..) = card_of(&told);
    (scratch, folder, store, talk, id)
}

#[test]
fn a_folder_that_names_programs_is_asked_before_the_agent_is_asked_for_a_session() {
    let (_scratch, _folder, _store, talk, _id) = asked();
    assert_eq!(talk.sent_methods(), ["initialize"], "no session is asked for, with the programs or without them, until the person has said");
    assert_eq!(talk.engine.asks.len(), 1, "the card waits");
}

#[test]
fn the_card_says_how_many_programs_which_and_how_they_would_run() {
    let (_scratch, folder, store) = place("folder-tools-card");
    let mut talk = Talk::new(asking(true, true, &folder, &store));
    talk.ev(Ev::Start);
    talk.hears(hello(1));
    let told = talk.heard();
    let (_, what, title, details, offers, shape) = card_of(&told);
    assert_eq!(what, chat::AskKind::Question);
    assert_eq!(title, "This folder starts 1 tool program for the agent: db.\n\nThe agent starts them with your rights.");
    assert_eq!(offers, ["Allow", "Not now"]);
    assert_eq!(shape.ways, ["allow_once", "reject_once"], "the two ways are said as a permission says its two");
    assert_eq!(details, vec![chat::Detail::Output("db: /opt/db/server --port 4000 (environment: TOKEN)".to_string())]);
    let said = format!("{title}{details:?}{offers:?}");
    assert!(!said.contains("secret"), "the value of what the program is given is not told to the window");
    // The rail says that a person is waited for.
    let state = talk.told.last().expect("the pane is told");
    assert_eq!(state.state, Some(AgentState::Waiting));
    assert_eq!(state.message.as_deref(), Some("Question: This folder starts 1 tool program for the agent: db."));
}

#[test]
fn allow_hands_the_programs_to_the_agent_and_keeps_the_word_for_this_folder() {
    let (_scratch, folder, store, mut talk, id) = asked();
    assert!(!folder_tools::is_allowed(&store, &folder, &db_fingerprint()));
    talk.says(chat::Input::Answer { ask: id, choice: Some(0) });
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "the session begins once it is said");
    assert_eq!(names_in(&talk.sent[1]), ["cursio", "db"], "Cursio's own first, then what the folder names");
    assert!(folder_tools::is_allowed(&store, &folder, &db_fingerprint()), "kept for this folder and exactly this program");
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Answered { id: answered, label: Some(label), ok: true } if *answered == id && label == "Allow")),
        "{told:?}"
    );
    assert!(talk.plain().contains("allowed: db"), "{}", talk.plain());
}

#[test]
fn not_now_begins_the_session_with_cursios_own_tools_and_keeps_nothing() {
    let (_scratch, folder, store, mut talk, id) = asked();
    talk.says(chat::Input::Answer { ask: id, choice: Some(1) });
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    assert_eq!(names_in(&talk.sent[1]), ["cursio"], "the folder's program is not handed to the agent");
    assert!(!folder_tools::is_allowed(&store, &folder, &db_fingerprint()), "so the next Thread here is asked again");
    assert!(!store.exists(), "nothing is written for a no");
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Answered { id: answered, label: Some(label), ok: false } if *answered == id && label == "Not now")),
        "{told:?}"
    );
    assert!(talk.plain().contains("not started: db"), "{}", talk.plain());
}

#[test]
fn a_card_that_is_let_go_of_or_stopped_is_not_now() {
    for (name, input) in [("let go of", None), ("stopped", Some(chat::Input::Cancel))] {
        let (_scratch, folder, store, mut talk, id) = asked();
        talk.says(input.unwrap_or(chat::Input::Answer { ask: id, choice: None }));
        assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "{name}");
        assert_eq!(names_in(&talk.sent[1]), ["cursio"], "{name}: nothing the person did not allow");
        assert!(!folder_tools::is_allowed(&store, &folder, &db_fingerprint()), "{name}");
    }
}

#[test]
fn an_answer_to_another_card_or_to_a_row_that_is_not_there_is_no_answer() {
    let (_scratch, _folder, _store, mut talk, id) = asked();
    talk.says(chat::Input::Answer { ask: id + 7, choice: Some(0) });
    talk.says(chat::Input::Answer { ask: id, choice: Some(2) });
    assert_eq!(talk.sent_methods(), ["initialize"], "still asked");
    assert_eq!(talk.engine.asks.len(), 1);
}

#[test]
fn the_wait_for_the_person_is_no_start_that_runs_out() {
    let (_scratch, _folder, _store, mut talk, id) = asked();
    // An hour at the card is no agent that did not answer, and no session that was not given.
    for _ in 0..60 {
        talk.later(Duration::from_secs(60));
        talk.ev(Ev::Tick);
    }
    assert_eq!(talk.exit, None, "{}", talk.plain());
    assert_eq!(talk.engine.asks.len(), 1, "the card is still there");
    talk.says(chat::Input::Answer { ask: id, choice: Some(0) });
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
}

#[test]
fn once_asked_the_session_that_goes_on_is_not_asked_again() {
    let (_scratch, _folder, _store, mut talk, id) = asked();
    talk.says(chat::Input::Answer { ask: id, choice: Some(1) });
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    assert!(talk.asks_is_empty(), "the Thread has what it began with");
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
}

#[test]
fn the_screen_of_the_pane_asks_the_same_with_the_enter_on_the_way_that_starts_nothing() {
    let (_scratch, folder, store) = place("folder-tools-screen");
    let mut talk = Talk::new(asking(false, true, &folder, &store));
    talk.ev(Ev::Start);
    talk.hears(hello(1));
    let screen = talk.plain();
    assert!(screen.contains("This folder starts 1 tool program for the agent: db."), "{screen}");
    assert!(screen.contains("db: /opt/db/server --port 4000 (environment: TOKEN)"), "the program as it would run: {screen}");
    assert!(screen.contains("The agent starts them with your rights."), "{screen}");
    assert!(screen.contains("1. Allow") && screen.contains("2. Not now"), "{screen}");
    assert!(!screen.contains("secret"), "{screen}");
    assert_eq!(talk.sent_methods(), ["initialize"]);
    // Enter, with nothing chosen, is `Not now`.
    talk.types(b"\r");
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    assert_eq!(names_in(&talk.sent[1]), ["cursio"]);
    assert!(!folder_tools::is_allowed(&store, &folder, &db_fingerprint()));
}

#[test]
fn the_screen_allows_by_the_row_and_the_arrow_and_ctrl_c_is_not_now() {
    let (_scratch, folder, store) = place("folder-tools-keys");
    let mut talk = Talk::new(asking(false, true, &folder, &store));
    talk.ev(Ev::Start);
    talk.hears(hello(1));
    talk.types(b"\x1b[A\r");
    assert_eq!(names_in(&talk.sent[1]), ["cursio", "db"], "up to the first row and Enter is `Allow`");
    assert!(folder_tools::is_allowed(&store, &folder, &db_fingerprint()));

    let (_scratch, folder, store) = place("folder-tools-ctrl-c");
    let mut talk = Talk::new(asking(false, true, &folder, &store));
    talk.ev(Ev::Start);
    talk.hears(hello(1));
    talk.types(b"\x03");
    assert_eq!(talk.exit, None, "Ctrl-C at the card gives the card up and does not end the program");
    assert_eq!(names_in(&talk.sent[1]), ["cursio"]);
    assert!(!folder_tools::is_allowed(&store, &folder, &db_fingerprint()));
}

#[test]
fn where_nobody_can_be_asked_the_programs_are_not_started_and_the_screen_says_so() {
    let (_scratch, folder, store) = place("folder-tools-nobody");
    let mut talk = Talk::new(asking(false, false, &folder, &store));
    talk.ev(Ev::Start);
    talk.hears(hello(1));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "no card, no wait");
    assert_eq!(names_in(&talk.sent[1]), ["cursio"], "what nobody allowed is not started");
    assert!(talk.plain().contains("not started: db (nobody to ask)"), "{}", talk.plain());
    assert!(!store.exists());
}

#[test]
fn omp_with_a_window_has_no_terminal_and_is_asked_all_the_same() {
    // omp runs in this process with the window's chat and no keys of its own at the screen (`interactive` is false): the card is the
    // window's, as the link that an agent asks to open is (`elicit_link`).
    let (_scratch, folder, store) = place("folder-tools-omp");
    let mut talk = Talk::new(Options { omp_rpc: true, ..asking(true, false, &folder, &store) });
    talk.ev(Ev::Start);
    talk.hears(hello(1));
    let told = talk.heard();
    let (id, what, ..) = card_of(&told);
    assert_eq!(what, chat::AskKind::Question);
    assert_eq!(talk.sent_methods(), ["initialize"], "the session that omp's client is given servers by is not asked for yet");
    talk.says(chat::Input::Answer { ask: id, choice: Some(0) });
    assert_eq!(names_in(&talk.sent[1]), ["cursio", "db"]);
    assert!(folder_tools::is_allowed(&store, &folder, &db_fingerprint()), "the same word in the same file");
}

#[test]
fn a_session_that_goes_back_to_an_earlier_one_asks_before_it_does_too() {
    let (_scratch, folder, store) = place("folder-tools-resume");
    let mut talk = Talk::new(Options { resume: Some("old-session".into()), ..asking(true, true, &folder, &store) });
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "fake"}, "agentCapabilities": {"loadSession": true}, "authMethods": []}}));
    let told = talk.heard();
    let (id, ..) = card_of(&told);
    assert_eq!(talk.sent_methods(), ["initialize"], "`session/load` is a request that hands servers over as `session/new` is");
    talk.says(chat::Input::Answer { ask: id, choice: Some(1) });
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"]);
    assert_eq!(names_in(&talk.sent[1]), ["cursio"]);
}

// ---- what `servers_here` makes of a folder

use crate::acp::tools::servers_here;
use crate::config::ChatTools;

fn write_mcp(folder: &Path, text: &str) {
    std::fs::write(folder.join(".mcp.json"), text).unwrap();
}

const SH_SERVER: &str = r#"{"mcpServers": {"echo": {"command": "sh", "args": ["-c", "echo ok"]}}}"#;

#[test]
fn a_folder_is_asked_about_once_and_a_changed_program_is_asked_about_again() {
    let (_scratch, folder, _store) = place("folder-tools-here");
    write_mcp(&folder, SH_SERVER);
    // The first Thread in the folder: Cursio's own server and the question, and none of the folder's programs.
    let (servers, held) = servers_here(ChatTools::Panes, &folder);
    assert_eq!(servers.iter().map(|server| server.name.as_str()).collect::<Vec<_>>(), ["cursio"], "{servers:?}");
    let held = held.expect("the folder names a program that was not allowed");
    assert_eq!(held.servers.iter().map(|server| server.name.as_str()).collect::<Vec<_>>(), ["cursio", "echo"], "what it is with");
    held.keep().unwrap();
    // The next one has the program and no question.
    let (servers, held) = servers_here(ChatTools::Panes, &folder);
    assert_eq!(servers.iter().map(|server| server.name.as_str()).collect::<Vec<_>>(), ["cursio", "echo"]);
    assert_eq!(held, None, "allowed once is allowed");
    // A comment and the order of the keys change nothing.
    write_mcp(&folder, "// what this folder starts\n{\"mcpServers\": {\"echo\": {\"args\": [\"-c\", \"echo ok\"], \"command\": \"sh\"}}}");
    assert_eq!(servers_here(ChatTools::Panes, &folder).1, None);
    // Another argument is another program.
    write_mcp(&folder, r#"{"mcpServers": {"echo": {"command": "sh", "args": ["-c", "echo not ok"]}}}"#);
    let (servers, held) = servers_here(ChatTools::Panes, &folder);
    assert_eq!(servers.iter().map(|server| server.name.as_str()).collect::<Vec<_>>(), ["cursio"], "a program that was not allowed is not handed over");
    assert!(held.is_some());
}

#[test]
fn a_folder_that_names_no_program_asks_nothing_and_a_thread_without_tools_has_none() {
    let (_scratch, folder, _store) = place("folder-tools-none");
    let (servers, held) = servers_here(ChatTools::Panes, &folder);
    assert_eq!(servers.len(), 1, "Cursio's own alone");
    assert_eq!(held, None, "no file: nothing to ask");
    write_mcp(&folder, SH_SERVER);
    let (servers, held) = servers_here(ChatTools::None, &folder);
    assert!(servers.is_empty() && held.is_none(), "a Thread with no tools is handed nothing of a folder, and asks nothing about it");
}

#[test]
fn the_librarys_servers_are_never_asked_about() {
    // The Library is the person's own and is not in a folder's files: it is in the first answer and the second alike.
    let (_scratch, folder, _store) = place("folder-tools-library");
    write_mcp(&folder, SH_SERVER);
    let (without, held) = servers_here(ChatTools::Panes, &folder);
    let held = held.expect("asked");
    let library_in = |servers: &[McpServerSpec]| servers.iter().filter(|server| server.name != "cursio" && server.name != "echo").count();
    assert_eq!(library_in(&without), library_in(&held.servers), "the same Library servers with and without the folder's");
    assert!(!without.iter().any(|server| server.name == "echo"));
}
