//! What a pane keeps of the answer of an agent that is done (fix182, t2, b717). The head's grey line, the rail and the overview all show the
//! message of the pane's status, and they showed `| File | Size | |---|---:| | a.md |` when the answer began with a table: the lines of the
//! answer were run into one at the server's door, before any of them could pass over a table, a fence or a rule. The door now keeps the
//! words of an answer (`wire::tidy_said`) and what is asked or failed with as it was said.
//!
//! The words are the Stop hook of Claude Code as `hooks::status_request` makes a status of them, given to the server's own door
//! (`Server::handle`) as `server_held_tests.rs` does: a test pane (no program, no terminal), so no agent is started.
//!
//! What a pane KEEPS of a card that is asked is here too (b1013): Claude Code tells it twice, and the second telling must not take the words
//! of what is asked off the pane.

use super::*;
use serde_json::{Value, json};
use std::time::Duration;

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

    /// How the pane's status says the agent stands, now.
    fn state(&self) -> Option<AgentState> {
        lock(&self.server.pane(PANE).expect("the pane").inner).status.as_ref().map(|status| status.state)
    }

    /// What the rail says of the pane in a list: made of what the agent does or asks, typed (`doing`), and of its words, as the window makes it.
    fn line(&self) -> Option<String> {
        let pane = self.server.pane(PANE).expect("the pane");
        let inner = lock(&pane.inner);
        let status = inner.status.as_ref()?;
        let view = crate::activity::View { state: Some(status.state), doing: status.doing.as_ref(), message: status.message.as_deref(), quiet: Duration::ZERO };
        Some(view.line())
    }
}

/// What a hook line of Claude Code comes to when `cursio hook claude` has made a status of it: with what it did or asks, typed (`hooks::note_of`),
/// which `hook_command` puts with the words before it tells the pane.
fn status_of_hook(report: &Value) -> Request {
    let hooks = crate::vendors::by_key("claude").and_then(|vendor| vendor.spec().hooks).expect("the hooks of Claude Code");
    match hooks::with_session(hooks.parse_hook_stdin(report), report) {
        Verdict::Say(mut told) => {
            told.act = hooks::note_of(report);
            hooks::status_request(PANE, told)
        }
        _ => panic!("the hook line says something: {report}"),
    }
}

fn status(state: AgentState, message: &str) -> Request {
    Request::Status {
        background: None,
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

/// The notice that Claude Code sends some seconds after its `PermissionRequest`, with no more than that it needs a permission.
fn permission_notice() -> Value {
    json!({
        "hook_event_name": "Notification",
        "notification_type": "permission_prompt",
        "message": "Claude needs your permission",
        "session_id": "s-ask",
    })
}

/// A `PermissionRequest` of Claude Code for a tool and what it is given: said at once, as the card is drawn.
fn permission_request(tool: &str, input: Value) -> Value {
    json!({"hook_event_name": "PermissionRequest", "tool_name": tool, "tool_input": input, "session_id": "s-ask"})
}

fn prompt() -> Value {
    json!({"hook_event_name": "UserPromptSubmit", "prompt": "make the file", "session_id": "s-ask"})
}

#[test]
fn a_notice_that_a_permission_is_asked_leaves_the_words_of_what_is_asked_on_the_pane_and_alone_it_is_the_words() {
    // Claude Code tells a card twice (b1013, the real check C107 of Claude Code 2.1.295): `PermissionRequest` at once, with what the tool wants,
    // and seven seconds after it `Notification`, with no more than that Claude needs a permission. The person is to read what is asked.
    let card = seat();
    card.tell(status_of_hook(&prompt()));
    card.tell(status_of_hook(&permission_request("Bash", json!({"command": "touch x"}))));
    let asks = (Some(AgentState::Waiting), Some("Wants to run touch x".to_string()), Some("Needs approval: run touch x".to_string()));
    assert_eq!((card.state(), card.message(), card.line()), asks, "what the card asks, as the request said it");
    card.tell(status_of_hook(&permission_notice()));
    assert_eq!((card.state(), card.message(), card.line()), asks, "the notice adds nothing to what the card asks: the words and the typed ask stay");
    // The next card is told the same way and its notice keeps ITS words: what is kept is what the pane has when the notice comes.
    card.tell(status_of_hook(&permission_request("Edit", json!({"file_path": "/work/src/a.rs"}))));
    card.tell(status_of_hook(&permission_notice()));
    assert_eq!((card.state(), card.message().as_deref()), (Some(AgentState::Waiting), Some("Wants to edit a.rs")));
    drop(card);

    // A Claude Code that says no `PermissionRequest` has only the notice: it is all there is of the card, and it is the pane's words.
    let alone = seat();
    alone.tell(status_of_hook(&prompt()));
    alone.tell(status_of_hook(&permission_notice()));
    assert_eq!((alone.state(), alone.message().as_deref()), (Some(AgentState::Waiting), Some("Claude needs your permission")));
    assert_eq!(alone.line().as_deref(), Some("Needs you: Claude needs your permission"));
}
