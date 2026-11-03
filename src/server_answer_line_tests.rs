//! What a pane keeps of the answer of an agent that is done (fix182, t2, b717). The head's grey line, the rail and the overview all show the
//! message of the pane's status, and they showed `| File | Size | |---|---:| | a.md |` when the answer began with a table: the lines of the
//! answer were run into one at the server's door, before any of them could pass over a table, a fence or a rule. The door now keeps the
//! words of an answer (`wire::tidy_said`) and what is asked or failed with as it was said.
//!
//! The words are the Stop hook of Claude Code as `hooks::status_request` makes a status of them, given to the server's own door
//! (`Server::handle`) as `server_held_tests.rs` does: a test pane (no program, no terminal), so no agent is started.

use super::*;
use serde_json::{Value, json};

/// An unusual number: a pane's number is the key of stores that every test of the binary shares.
const PANE: u32 = 4320;

/// An answer as the owner saw it (b717): a table first, then the words that say what it found.
const TABLE_FIRST: &str = "| File | Size |\n|---|---:|\n| fix181_agents_by_hand.md | 11,311 B |\n\nThe biggest is fix181_agents_by_hand.md.";

struct Seat {
    server: Arc<Server>,
    window: Arc<Client>,
    _heard: mpsc::Receiver<Arc<Vec<u8>>>,
    /// What would be typed into the pane: kept so that the pane's input has somewhere to go.
    _typed: mpsc::Receiver<Vec<u8>>,
}

fn seat() -> Seat {
    let server = Server::new_test_server();
    let typed = server.add_test_pane(PANE, None, "claude", None);
    let (window, heard) = light_tests::window(1);
    lock(&server.pane(PANE).expect("the pane").inner).subscribers.push(window.clone());
    Seat { server, window, _heard: heard, _typed: typed }
}

impl Seat {
    fn tell(&self, request: Request) {
        assert!(self.server.handle(&self.window, request), "the connection goes on");
    }

    /// What the pane's status says as its message, now.
    fn message(&self) -> Option<String> {
        lock(&self.server.pane(PANE).expect("the pane").inner).status.as_ref().and_then(|status| status.message.clone())
    }
}

/// What a hook line of Claude Code comes to when `cursio hook claude` has made a status of it.
fn status_of_hook(report: &Value) -> Request {
    let hooks = crate::vendors::by_key("claude").and_then(|vendor| vendor.spec().hooks).expect("the hooks of Claude Code");
    match hooks::with_session(hooks.parse_hook_stdin(report), report) {
        Verdict::Say(told) => hooks::status_request(PANE, told),
        _ => panic!("the hook line says something: {report}"),
    }
}

fn status(state: AgentState, message: &str) -> Request {
    Request::Status {
        pane: PANE,
        state: Some(state),
        message: Some(message.to_string()),
        task: None,
        activity: None,
        agent: None,
        subagent: None,
        session: None,
        act: None,
    }
}

#[test]
fn a_stop_that_began_with_a_table_leaves_the_words_after_it_as_the_panes_message() {
    let seat = seat();
    seat.tell(status_of_hook(&json!({"hook_event_name": "UserPromptSubmit", "prompt": "newest files", "session_id": "s-line"})));
    seat.tell(status_of_hook(&json!({"hook_event_name": "Stop", "last_assistant_message": TABLE_FIRST, "session_id": "s-line"})));
    assert_eq!(seat.message().as_deref(), Some("The biggest is fix181_agents_by_hand.md."));
}

#[test]
fn what_a_door_is_told_is_kept_by_what_the_agent_says_it_is_in() {
    let seat = seat();
    // Done: the words of the answer, lines of code and rules and a table passed over, the marks of a list and a heading off.
    seat.tell(status(AgentState::Done, "## Result\n\n```sh\ncargo test\n```\n---\n- Built the app\n- Ran the tests"));
    assert_eq!(seat.message().as_deref(), Some("Result Built the app Ran the tests"));

    // Waiting and Error: one line, as it was said. The lines of a question are all of it, and a table is what it is.
    seat.tell(status(AgentState::Waiting, "Run this?\n1. yes\n2. no"));
    assert_eq!(seat.message().as_deref(), Some("Run this? 1. yes 2. no"));
    seat.tell(status(AgentState::Error, "failed:\n| a | b |\n|---|---|"));
    assert_eq!(seat.message().as_deref(), Some("failed: | a | b | |---|---|"));
}

#[test]
fn an_answer_of_a_table_alone_has_no_words_and_the_pane_says_none() {
    let seat = seat();
    seat.tell(status(AgentState::Done, "| a | b |\n|---|---|\n| 1 | 2 |"));
    assert_eq!(seat.message(), None);
}
