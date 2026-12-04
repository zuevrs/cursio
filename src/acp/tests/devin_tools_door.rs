//! Devin takes the tool servers of `session/new` and does not use them (a real 3000.14.30821, checked twice with one program of Cursio's in `mcpServers`: the session was made with no error, the
//! agent's own listing then said `Listed MCP servers: No servers found` and `Server cursio not found in configuration`, the program was never started, and the turn ended with `no cursio MCP
//! server is configured`). Its `initialize` names the file of its own list (`_meta.mcpConfigPath`), and that list is the only one it starts from. The card says `ToolsDoor::File` for it, so a Thread
//! that was to have Cursio's tools sends it none, tells it nothing of them in the first turn, and says in its footer that this Thread gave it none of Cursio's, with the way that is left.
//! The handshake is the real one as far as the engine reads it, with a folder of the test's own for the path; no Devin runs.

use super::*;
use crate::briefing::thread_briefing;
use crate::config::ChatTools;
use crate::hint::Kept;
use crate::vendors::{ToolsDoor, VendorId};

fn devin_command() -> Vec<String> {
    VendorId::Devin.spec().default_acp_command.expect("a card with a command to start it").split_whitespace().map(str::to_string).collect()
}

/// What `devin acp` answered to `initialize`: the agent `affogato` titled `Devin Agent`, `mcpCapabilities` of `http` and `sse` (no word of a program: the baseline needs none), and the file of its own list.
fn initialize() -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "affogato", "title": "Devin Agent", "version": "3000.14.30821"},
        "agentCapabilities": {
            "loadSession": true,
            "promptCapabilities": {"image": true, "audio": false, "embeddedContext": true},
            "mcpCapabilities": {"http": true, "sse": true},
            "sessionCapabilities": {"list": {}, "delete": {}, "additionalDirectories": {}, "close": {}},
        },
        "authMethods": [{"id": "devin-browser", "name": "Log in with browser"}],
        "_meta": {"mcpConfigPath": "/work/home/.config/devin/mcp_config.json"},
    }})
}

/// What it answered to `session/new`: the session's name, two words, and its modes.
fn new_session(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {
        "sessionId": "sour-pickup",
        "modes": {"currentModeId": "accept-edits", "availableModes": [{"id": "accept-edits", "name": "Code"}, {"id": "smart", "name": "Smart"}, {"id": "ask", "name": "Ask"}]},
    }})
}

/// A Thread of Devin that was to have Cursio's tools at `tools`, and the person's own tool server beside them.
fn devin_with_tools(tools: ChatTools) -> Options {
    let others = McpServerSpec { name: "docs".into(), command: "/opt/docs/docs-server".into(), args: Vec::new(), env: Vec::new() };
    Options { command: devin_command(), tools, mcp_servers: vec![cursio_server(&["mcp", "--panes"]), others], ..chatty() }
}

/// The request that asked for the session, as it went.
fn session_request(talk: &Talk) -> Value {
    talk.sent.iter().find(|line| line["method"] == "session/new").cloned().expect("the session was asked for")
}

/// A Thread that tells where it runs, up to the answer of its session: the footer is told when the session is, and the first turn carries the note.
fn up(options: Options) -> (Talk, Vec<chat::Event>) {
    let mut talk = Talk::new(options);
    talk.engine.tells_where_by(|| true);
    talk.engine.custom_instructions_by(String::new);
    talk.ev(Ev::Start);
    talk.hears(initialize());
    let id = session_request(&talk)["id"].as_u64().expect("an id");
    talk.hears(new_session(id));
    let told = talk.heard();
    (talk, told)
}

fn tools_word_of(told: &[chat::Event]) -> Option<chat::Quiet> {
    told.iter().find_map(|event| match event {
        chat::Event::Quiet { key: chat::QuietKey::Tools, quiet: Some(quiet) } => Some(quiet.clone()),
        _ => None,
    })
}

#[test]
fn the_card_of_devin_says_that_it_starts_only_the_tools_of_its_own_list() {
    let card = VendorId::Devin.spec();
    assert_eq!(card.tools_door, ToolsDoor::File);
    // The way that is left is the agent's own `mcp add`, which the card knows and the Tools page's `Give` runs.
    assert!(card.mcp_install, "a card whose agent takes tools only by its list is put on it by the agent's own command");
    let cli = card.mcp_cli_setup.expect("the agent's own command for it");
    assert_eq!(&cli.add_prefix[..2], ["mcp", "add"]);
}

#[test]
fn a_devin_thread_that_was_to_have_cursios_tools_is_given_no_tool_server_and_its_footer_says_it_has_none() {
    let (talk, told) = up(devin_with_tools(ChatTools::Panes));
    // Neither Cursio's program nor the person's own is sent: the agent would take the list and use none of it.
    assert_eq!(session_request(&talk)["params"]["mcpServers"], json!([]), "{:?}", session_request(&talk));
    assert!(talk.sent_methods().iter().all(|method| method != "session/fork"), "{:?}", talk.sent_methods());
    let quiet = tools_word_of(&told).unwrap_or_else(|| panic!("the footer says that this Thread gave it none of Cursio's tools: {told:?}"));
    assert_eq!(quiet.word, "No tools");
    assert!(quiet.reason.ends_with("starts only the tools on its own list, so this Thread has none of Cursio's."), "{}", quiet.reason);
    assert_eq!(quiet.what_to_do, "Add Cursio to that list in Settings, Tools.", "the way that is left is told, and it is not `nothing to do`");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. })), "and nothing is told as a fault: {told:?}");
}

#[test]
fn a_devin_thread_that_was_to_have_no_tools_of_cursio_says_nothing_of_them() {
    let (talk, told) = up(Options { mcp_servers: Vec::new(), ..devin_with_tools(ChatTools::None) });
    assert_eq!(session_request(&talk)["params"]["mcpServers"], json!([]));
    assert!(tools_word_of(&told).is_none(), "a Thread that was to have none has nothing to say of them: {told:?}");
}

#[test]
fn the_first_turn_of_a_devin_thread_is_not_told_that_cursios_tools_are_there() {
    let (mut talk, _) = up(devin_with_tools(ChatTools::Panes));
    talk.says(chat::Input::Say { text: "list the panes".into(), files: Vec::new() });
    let prompt = talk.sent.iter().rev().find(|line| line["method"] == "session/prompt").cloned().expect("the turn was sent");
    let blocks: Vec<String> = prompt["params"]["prompt"].as_array().expect("blocks").iter().map(|block| block["text"].as_str().unwrap_or_default().to_string()).collect();
    let note = &blocks[0];
    let card = Some(VendorId::Devin.spec());
    let with_tools = thread_briefing(card, ChatTools::Panes, false, false, Kept::TODAY).text();
    let without = thread_briefing(card, ChatTools::None, false, false, Kept::TODAY).text();
    assert_ne!(with_tools, without, "the briefing of a Thread that has tools is another text than one that has none, or this pin would read nothing");
    assert!(note.contains(&without), "the note of the first turn is the briefing of a Thread that has no tools of Cursio's: {note}");
    assert!(!note.contains(&with_tools), "and it does not claim tools that were not given: {note}");
    assert_eq!(blocks.last().map(String::as_str), Some("list the panes"), "{blocks:?}");
}

#[test]
fn an_agent_that_is_not_devin_is_given_its_list_as_it_always_was() {
    // The pin that the third door moved nobody else: a program the cards do not know is sent the program of Cursio and the person's own beside it, as before.
    let mut talk = Talk::new(Options { command: chatty().command, ..devin_with_tools(ChatTools::Panes) });
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"}, "agentCapabilities": {}, "authMethods": []}}));
    let names: Vec<String> = session_request(&talk)["params"]["mcpServers"].as_array().expect("a list").iter().filter_map(|server| server["name"].as_str().map(str::to_string)).collect();
    assert_eq!(names, ["cursio", "docs"], "{:?}", session_request(&talk));
}
