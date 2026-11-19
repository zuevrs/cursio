//! Gemini CLI against the engine, one line at a time: how it starts, takes the state and the asks of a Thread, is stopped and signs in, and with which words its modes
//! and models are written. The lines are Gemini's own as far as anybody has seen them: the answer to `initialize` of Gemini CLI 0.68.0 (nothing else was ever asked of
//! it) and its `session/new` as its source builds it (`chat_options::fixtures::gemini`). A line that is this file's own assumption has the word ASSUMED over it. A real
//! turn is owed, and what it has to look at is written in the ledger of owed checks.
//!
//! No agent runs here and no hook is ever fired. Over ACP the real Gemini never runs its `SessionStart` and `Notification` hooks (google-gemini/gemini-cli issue 30129,
//! seen in 0.66.0), so what a Thread of it shows has to come from ACP alone, and these tests give the engine nothing else.

use super::dialect_helpers::{ends_turn, footers, ids, methods_since, ready, say, setting, state_of, thread_of, values};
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

#[test]
fn a_thread_of_gemini_asks_initialize_and_then_the_session_and_is_ready_with_its_older_modes_and_models() {
    let mut talk = Talk::new(gemini());
    talk.ev(Ev::Start);
    assert_eq!(talk.sent_methods(), ["initialize"]);
    talk.hears(hello(1));
    // Four ways to sign in are listed and none is gone through before the session says that one is needed.
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": session()}));
    let told = talk.heard();
    assert!(ready(&told), "{told:?}");
    // The older lists of its source: modes (Plan among them) and models, and no option of the new kind.
    let items = settings_told(&told);
    assert_eq!(ids(&items), ["mode", "model"]);
    let (mode, model) = (setting(&items, "mode"), setting(&items, "model"));
    assert_eq!((mode.current.as_str(), values(mode)), ("default", vec!["default", "autoEdit", "yolo", "plan"]));
    assert_eq!((model.current.as_str(), values(model)), ("auto-gemini-3", vec!["auto-gemini-3", "gemini-3-pro-preview", "gemini-3-flash-preview"]));
    // What its handshake says it takes: pictures, and no session list, so the Thread's own list is not asked for one.
    assert!(told.iter().any(|event| matches!(event, chat::Event::Takes { image: true })), "{told:?}");
    assert!(!talk.sent_methods().iter().any(|method| method == "session/list"));
}

#[test]
fn the_mode_and_the_model_of_gemini_are_asked_for_with_the_older_methods_that_its_page_names() {
    let mut talk = up();
    talk.heard();
    talk.says(chat::Input::Set { id: "mode".into(), value: "yolo".into() });
    let asked = talk.sent.last().unwrap().clone();
    assert_eq!(asked["method"], "session/set_mode");
    assert_eq!(asked["params"], json!({"sessionId": "s1", "modeId": "yolo"}));
    talk.hears(json!({"jsonrpc": "2.0", "id": asked["id"].clone(), "result": {}}));
    // Its page calls the model's method `unstable_setSessionModel`; the engine writes it as `session/set_model` for any agent that lists `models` and no
    // `configOptions`, which is what Gemini's source builds, so the card needs no word of its own for it.
    talk.says(chat::Input::Set { id: "model".into(), value: "gemini-3-flash-preview".into() });
    let asked = talk.sent.last().unwrap().clone();
    assert_eq!(asked["method"], "session/set_model");
    assert_eq!(asked["params"], json!({"sessionId": "s1", "modelId": "gemini-3-flash-preview"}));
    assert!(!talk.sent_methods().iter().any(|method| method == "session/set_config_option"), "{:?}", talk.sent_methods());
}

#[test]
fn a_stop_in_a_thread_of_gemini_is_session_cancel_before_the_answer_to_the_open_ask_and_the_turn_ends_stopped() {
    let mut talk = up();
    talk.heard();
    say(&mut talk, "run sleep 600");
    talk.update(call("t1", "sleep 600", "execute", "in_progress"));
    talk.hears(permission_request(70, "t1", &ASK));
    let mut log = chat::ChatLog::default();
    super::steer_claude::log_of(talk.heard(), &mut log);
    let from = talk.sent.len();
    talk.says(chat::Input::Cancel);
    // The protocol's order: the word that stops the turn first, then the open request is answered `cancelled`.
    assert_eq!(methods_since(&talk, from), ["session/cancel", "(answer)"], "{:?}", talk.sent_methods());
    assert_eq!(talk.sent[from]["params"], json!({"sessionId": "s1"}));
    let answer = talk.sent.iter().find(|line| line["id"] == 70 && line.get("result").is_some()).expect("the request was answered");
    assert_eq!(answer["result"]["outcome"]["outcome"], "cancelled");
    ends_turn(&mut talk, "cancelled");
    super::steer_claude::log_of(talk.heard(), &mut log);
    let ends = footers(&log);
    assert_eq!(ends.len(), 1, "the turn ends once: {:?}", log.describe());
    assert!(ends[0].starts_with("footer stopped: cancelled"), "{ends:?}");
}

#[test]
fn a_signed_out_gemini_is_offered_the_four_ways_it_lists_and_signs_in_by_the_one_that_is_chosen() {
    let mut talk = Talk::new(gemini());
    talk.ev(Ev::Start);
    talk.hears(hello(1));
    // ASSUMED: a signed-out Gemini answers `session/new` with the protocol's `Authentication required` (-32000), as pi's recorded wire does.
    talk.hears(wants_signing_in(2));
    assert_eq!(talk.exit, None);
    let told = talk.heard();
    let (ask, what, title, offers) = ask_of(&told);
    assert_eq!(what, chat::AskKind::Question);
    assert_eq!(title, "Gemini CLI is not signed in");
    assert_eq!(offers, ["oauth-personal", "gemini-api-key", "vertex-ai", "gateway"]);
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    let sent = talk.sent.last().unwrap().clone();
    assert_eq!((sent["method"].as_str(), &sent["params"]), (Some("authenticate"), &json!({"methodId": "gemini-api-key"})));
    // Signed in, it goes on to the session.
    talk.hears(json!({"jsonrpc": "2.0", "id": sent["id"].clone(), "result": {}}));
    assert_eq!(talk.sent.last().unwrap()["method"], "session/new");
}
