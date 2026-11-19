//! Gemini CLI against the engine, one line at a time: how it starts, takes the state and the asks of a Thread, is stopped and signs in, and with which words its modes
//! and models are written. The lines are Gemini's own as far as anybody has seen them: the answer to `initialize` of Gemini CLI 0.68.0 (nothing else was ever asked of
//! it) and its `session/new` as its source builds it (`chat_options::fixtures::gemini`). A line that is this file's own assumption has the word ASSUMED over it. A real
//! turn is owed, and what it has to look at is written in the ledger of owed checks.
//!
//! No agent runs here and no hook is ever fired. Over ACP the real Gemini never runs its `SessionStart` and `Notification` hooks (google-gemini/gemini-cli issue 30129,
//! seen in 0.66.0), so what a Thread of it shows has to come from ACP alone, and these tests give the engine nothing else.

use super::dialect_helpers::{ends_turn, say, state_of, thread_of};
use super::*;
use crate::chat_options::fixtures;
use crate::vendors::VendorId;
use crate::wire::AgentState;

/// A Thread of Gemini CLI as the window starts it: the line and the name of its card.
fn gemini() -> Options {
    thread_of(VendorId::Gemini)
}

/// What Gemini CLI 0.68.0 answered to `initialize` (asked on 2026-11-18 with `initialize` alone, in a private home): protocol 1, its name, `loadSession`, NO
/// `sessionCapabilities`, audio among what a prompt takes, the two kinds of tool server, and four ways to sign in. ASSUMED: the names of the four ways (only
/// their ids were read), so each is named by its id here.
pub(super) fn hello(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "gemini-cli", "title": "Gemini CLI", "version": "0.68.0"},
        "agentCapabilities": {
            "loadSession": true,
            "promptCapabilities": {"image": true, "audio": true, "embeddedContext": true},
            "mcpCapabilities": {"http": true, "sse": true},
        },
        "authMethods": [
            {"id": "oauth-personal", "name": "oauth-personal"},
            {"id": "gemini-api-key", "name": "gemini-api-key"},
            {"id": "vertex-ai", "name": "vertex-ai"},
            {"id": "gateway", "name": "gateway"},
        ],
    }})
}

/// ASSUMED: the permission of Gemini over ACP is the protocol's own (three options, with the kinds of the protocol); the ids `proceed_once`, `proceed_always` and
/// `cancel` are recalled from its source and not from a page.
pub(super) const ASK: [(&str, &str, &str); 3] = [
    ("proceed_once", "Allow", "allow_once"),
    ("proceed_always", "Allow for this session", "allow_always"),
    ("cancel", "Reject", "reject_once"),
];

/// What Gemini answers to `session/new`, as its source builds it (`acpUtils.ts`: the modes and the models of the older kind, and no option of the new kind).
pub(super) fn session() -> Value {
    let mut made = fixtures::gemini();
    made["sessionId"] = json!("s1");
    made
}

/// A Thread of Gemini that is up: `session/new` is answered as the source of Gemini builds it, and no turn has begun.
fn up() -> Talk {
    let mut talk = Talk::new(gemini());
    talk.ev(Ev::Start);
    talk.hears(hello(1));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": session()}));
    talk
}

#[test]
fn a_thread_of_gemini_takes_its_state_and_its_asks_from_acp_alone_and_waits_for_no_hook() {
    let mut talk = up();
    talk.heard();
    say(&mut talk, "run echo hello");
    assert_eq!(talk.sent_methods().last().map(String::as_str), Some("session/prompt"));
    assert_eq!(state_of(&talk), Some(AgentState::Working), "at work from the prompt, with no `SessionStart` or other hook said");
    // The ask comes over ACP (a request of the agent) and is a card at once: the real Gemini never runs its `Notification` hook there.
    talk.update(call("t1", "echo hello", "execute", "pending"));
    talk.hears(permission_request(70, "t1", &ASK));
    assert_eq!(state_of(&talk), Some(AgentState::Waiting), "waited for from the ask alone");
    let told = talk.heard();
    let (ask, what, _title, offers) = ask_of(&told);
    assert_eq!(what, chat::AskKind::Permission);
    assert_eq!(offers, ["Allow", "Allow for this session", "Reject"]);
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["id"], 70);
    assert_eq!(answer["result"]["outcome"], json!({"outcome": "selected", "optionId": "proceed_once"}));
    assert_eq!(state_of(&talk), Some(AgentState::Working));
    talk.update(said("hello"));
    ends_turn(&mut talk, "end_turn");
    assert_eq!(state_of(&talk), Some(AgentState::Done), "done at the end of the turn, which ACP says and no hook does");
}
