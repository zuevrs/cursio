//! Gemini CLI against the engine, one line at a time: how it starts, takes the state and the asks of a Thread, is stopped and signs in, and with which words its modes
//! and models are written. The lines are Gemini's own as far as anybody has seen them: the answers to `initialize` and `session/new` of a real Gemini CLI 0.68.0 on 2026-11-21
//! (`gemini_real_wires` has the whole of them, and the turns of a read tool and of a shell tool), and in `session()` the three older models that its source builds, which other tests
//! of the chat share. A line that is this file's own assumption has the word ASSUMED over it; none is left, for the error that a `session/new` gives where the person is not signed in was
//! seen on a real 0.72.1 on 2026-12-08 (`real_signed_out.rs`). The three options of an ask are all SEEN: the last of them, which the notes of the first request had cut off, on a real 0.72.1 on 2026-12-08 (`real_asks.rs`).
//!
//! No agent runs here and no hook is ever fired. Over ACP the real Gemini does not run its `SessionStart` and `Notification` hooks (google-gemini/gemini-cli issue 30129, seen in
//! 0.66.0 and again in 0.68.0, which ran no `BeforeTool` or `AfterTool` there either), so what a Thread of it shows has to come from ACP alone, and these tests give the engine
//! nothing else.

use super::dialect_helpers::{ends_turn, footers, ids, methods_since, ready, say, setting, state_of, thread_of, values};
use super::*;
use crate::chat_options::fixtures;
use crate::vendors::VendorId;
use crate::wire::AgentState;

/// A Thread of Gemini CLI as the window starts it: the line and the name of its card.
fn gemini() -> Options {
    thread_of(VendorId::Gemini)
}

/// What Gemini CLI 0.68.0 answered to `initialize` (a real run of 2026-11-21, in a private home): protocol 1, its name, `loadSession`, NO `sessionCapabilities`, audio among what a
/// prompt takes, the two kinds of tool server, and four ways to sign in, each with a name and a line of its own; two of them carry a `_meta` (the key's provider, and the gateway's
/// protocol). None has a `type`.
pub(super) fn hello(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {
        "protocolVersion": 1,
        "authMethods": [
            {"id": "oauth-personal", "name": "Log in with Google", "description": "Log in with your Google account"},
            {"id": "gemini-api-key", "name": "Gemini API key", "description": "Use an API key with Gemini Developer API", "_meta": {"api-key": {"provider": "google"}}},
            {"id": "vertex-ai", "name": "Vertex AI", "description": "Use an API key with Vertex AI GenAI API"},
            {"id": "gateway", "name": "AI API Gateway", "description": "Use a custom AI API Gateway", "_meta": {"gateway": {"protocol": "google", "restartRequired": "false"}}},
        ],
        "agentInfo": {"name": "gemini-cli", "title": "Gemini CLI", "version": "0.68.0"},
        "agentCapabilities": {
            "loadSession": true,
            "promptCapabilities": {"image": true, "audio": true, "embeddedContext": true},
            "mcpCapabilities": {"http": true, "sse": true},
        },
    }})
}

/// The options of a permission of Gemini over ACP, in the order that the real program sent them (an ask to run a shell command): the one for the whole session FIRST, then the
/// plain one, then the one that says no. All three are SEEN, with their ids, names and kinds: the first two on 0.68.0, and the third (`cancel`, `Reject`, `reject_once`) on 0.72.1 on
/// 2026-12-08, where `real_asks.rs` replays the whole ask. Before 2026-11-21 this table had the plain one first, which was recalled from the source and not seen.
pub(super) const ASK: [(&str, &str, &str); 3] = [
    ("proceed_always", "Allow for this session", "allow_always"),
    ("proceed_once", "Allow", "allow_once"),
    ("cancel", "Reject", "reject_once"),
];

/// What Gemini answers to `session/new` with the models that its source lists (the three older ones that the chat's other tests share, `chat_options::fixtures::gemini`): the real
/// answer of 0.68.0 has the same four modes and six other models (`gemini_real_wires` types it whole), and neither has an option of the new kind.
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
    // Mended to the order that the real program sends (the offer for the whole session first): the plain one is the second, and a person who answers it is answered `proceed_once`.
    assert_eq!(offers, ["Allow for this session", "Allow", "Reject"]);
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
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
    // SEEN on 2026-12-08 (Gemini CLI 0.72.1, `real_signed_out/gemini-0.72.1.json`, replayed by `real_signed_out.rs`): a signed-out Gemini refuses `session/new` with -32000, in words of its own
    // (`Gemini API key is missing or not configured.`) and not the protocol's `Authentication required`; the engine reads the code, so the protocol's words here do the same.
    talk.hears(wants_signing_in(2));
    assert_eq!(talk.exit, None);
    let told = talk.heard();
    let (ask, what, title, offers) = ask_of(&told);
    assert_eq!(what, chat::AskKind::Question);
    assert_eq!(title, "Gemini CLI is not signed in");
    // The offers are the names that the real program gave the four ways (a name for each, as the protocol has them), and the one that is chosen is told to it by its id.
    assert_eq!(offers, ["Log in with Google", "Gemini API key", "Vertex AI", "AI API Gateway"]);
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    let sent = talk.sent.last().unwrap().clone();
    assert_eq!((sent["method"].as_str(), &sent["params"]), (Some("authenticate"), &json!({"methodId": "gemini-api-key"})));
    // Signed in (the real program answered `authenticate` of `gemini-api-key` with `{}`), it goes on to the session.
    talk.hears(json!({"jsonrpc": "2.0", "id": sent["id"].clone(), "result": {}}));
    assert_eq!(talk.sent.last().unwrap()["method"], "session/new");
}

// The Google way is the other one. Its page was never run (the real run of 2026-11-21 had a key), and Antigravity's own Google page ended in a code to paste (the owner, 2026-11-21) that a Thread has
// no place for, so the card sends THIS way to the terminal of the pane (`sign_in_route.rs`); the key way above has no page and stays what the real program did. The pin above is main's and stands as it was.
#[test]
fn the_google_way_of_gemini_signs_in_at_the_terminal_and_the_agent_is_not_asked_to_authenticate_for_it() {
    let mut talk = Talk::new(gemini());
    talk.ev(Ev::Start);
    talk.hears(hello(1));
    // SEEN, as in the test above: a signed-out Gemini answers `session/new` with the code -32000, which is what the engine reads.
    talk.hears(wants_signing_in(2));
    let told = talk.heard();
    let (ask, _, _, offers) = ask_of(&told);
    assert_eq!(offers[0], "Log in with Google");
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    // The card's line is run at the terminal: `gemini`, which asks on its first screen how to sign in, with nothing added; the agent is never sent `authenticate`.
    assert!(!talk.sent_methods().iter().any(|method| method == "authenticate"), "{:?}", talk.sent_methods());
    assert_eq!(talk.logins.len(), 1, "the card's line is run at the terminal");
    assert_eq!(talk.login_programs[0].as_deref(), Some("gemini"));
    assert!(talk.logins[0].0.is_empty(), "its first screen, with nothing added: {:?}", talk.logins[0].0);
    // Quit after the sign-in, the agent is begun again and greeted, and it goes on to the session.
    talk.ev(Ev::LoginDone(Ok(())));
    assert_eq!(talk.sent.last().unwrap()["method"], "initialize", "the agent is begun again: it reads what the sign-in left");
    talk.hears(hello(last_id(&talk)));
    assert_eq!(talk.sent.last().unwrap()["method"], "session/new");
}

// The other three ways of the list have no page that was seen to end in a code: the key (`gemini-api-key`, the test above), Vertex AI (an API key too, by its own words) and the gateway (a
// protocol's `_meta` the client fills). Each is sent `authenticate` by the agent and nothing is run at the terminal.
#[test]
fn the_ways_of_gemini_that_have_no_page_are_sent_authenticate_and_nothing_is_run_at_the_terminal() {
    for (choice, id) in [(1usize, "gemini-api-key"), (2, "vertex-ai"), (3, "gateway")] {
        let mut talk = Talk::new(gemini());
        talk.ev(Ev::Start);
        talk.hears(hello(1));
        talk.hears(wants_signing_in(2));
        let told = talk.heard();
        let (ask, _, _, _) = ask_of(&told);
        talk.says(chat::Input::Answer { ask, choice: Some(choice) });
        let sent = talk.sent.last().unwrap().clone();
        assert_eq!((sent["method"].as_str(), &sent["params"]), (Some("authenticate"), &json!({"methodId": id})), "way {id}");
        assert!(talk.logins.is_empty(), "way {id}: no page, so nothing is run at the terminal: {:?}", talk.logins);
    }
}
