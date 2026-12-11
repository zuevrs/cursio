//! Grok against the engine, one line at a time: how it starts, answers, asks, is stopped and signs in, and with which words its model and its level of thinking are
//! written. The lines are the shapes that were taken before the real answers of Grok 1.0.89 were read: its `initialize` of 2026-11-18 (asked alone, in a private home, and naming ONE way to sign in), and for
//! `session/new` and for a permission the recorded wire of an older Grok (1.0.41, a third party's capture). What 1.0.89 really answered on 2026-11-21 (two ways to sign in, a `session/new` with `models`, no modes
//! and ONE option, `model`, with no level of thinking, and a turn that read a file) is in `grok_real_wire.rs`; this file stays as it is, for `gemini_grok_standins.rs` reads it. A line that is this file's own
//! assumption has the word ASSUMED over it. A real Grok 1.0.106 asked a permission on 2026-12-08 with the same four options, word for word (`real_asks.rs` replays that ask from its frames).

use super::dialect_helpers::{ends_turn, footers, ids, methods_since, ready, say, setting, state_of, thread_of, values};
use super::*;
use crate::vendors::VendorId;
use crate::wire::AgentState;

/// A Thread of Grok as the window starts it: the line and the name of its card (the line has the flag that keeps its update check from stalling the start).
fn grok() -> Options {
    thread_of(VendorId::Grok)
}

/// What Grok 1.0.89 answered to `initialize` (asked on 2026-11-18 with `initialize` alone, in a private home): protocol 1, NO `agentInfo`, `loadSession`, a session
/// list, resume and close, pictures but no audio, the two kinds of tool server, and one way to sign in, `grok.com`, which it names `Grok`.
pub(super) fn hello(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {
        "protocolVersion": 1,
        "agentCapabilities": {
            "loadSession": true,
            "promptCapabilities": {"image": true, "audio": false, "embeddedContext": true},
            "mcpCapabilities": {"http": true, "sse": true},
            "sessionCapabilities": {"list": {}, "resume": {}, "close": {}},
        },
        "authMethods": [{"id": "grok.com", "name": "Grok"}],
    }})
}

/// The `session/new` that the recorded wire of Grok 1.0.41 shows (a third party's capture), with the model and the level of its thinking as options, no modes, and the older `models` beside them. The real 1.0.89
/// answered with `models` and a `configOptions` of `model` alone (`grok_real_wire.rs`): the level of thinking is ASSUMED to be offered, as it was at 1.0.41, for a model that has levels, and was not seen.
pub(super) fn session() -> Value {
    json!({
        "sessionId": "s1",
        "models": {"currentModelId": "grok-4.7", "availableModels": [{"modelId": "grok-4.7", "name": "Grok 4.7"}, {"modelId": "grok-4.6", "name": "Grok 4.6"}]},
        "configOptions": [
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "grok-4.7",
             "options": [{"value": "grok-4.7", "name": "Grok 4.7"}, {"value": "grok-4.6", "name": "Grok 4.6"}]},
            {"id": "reasoning_effort", "name": "Reasoning Effort", "category": "thought_level", "type": "select", "currentValue": "high",
             "options": [{"value": "xhigh", "name": "Extra High"}, {"value": "high", "name": "High"}, {"value": "medium", "name": "Medium"}, {"value": "low", "name": "Low"}]},
        ],
    })
}

/// The four options that the recorded permission of Grok has (1.0.41), with its words. A real 1.0.106 sent the same four, word for word, on 2026-12-08 (`real_asks.rs`).
pub(super) const ASK: [(&str, &str, &str); 4] = [
    ("always-allow", "Yes, and don't ask again for bash commands", "allow_always"),
    ("allow-once", "Yes, proceed", "allow_once"),
    ("reject-once", "No, and tell Grok what to do differently", "reject_once"),
    ("reject-always", "No, and don't ask again for this command", "reject_always"),
];

/// A Thread of Grok that is up: no turn has begun.
fn up() -> Talk {
    let mut talk = Talk::new(grok());
    talk.ev(Ev::Start);
    talk.hears(hello(1));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": session()}));
    talk
}

#[test]
fn a_thread_of_grok_is_started_with_the_line_of_its_card_has_no_agent_info_and_is_ready_with_the_model_and_the_level_of_its_options() {
    // The line of the card, with the flag that the headless page gives to a program that drives Grok and the one that keeps the Thread's agent apart from a shared process (mended to the new fact).
    assert_eq!(grok().command, ["grok", "--no-auto-update", "agent", "--no-leader", "stdio"]);
    let mut talk = Talk::new(grok());
    talk.ev(Ev::Start);
    talk.hears(hello(1));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": session()}));
    let told = talk.heard();
    assert!(ready(&told), "{told:?}");
    let items = settings_told(&told);
    assert_eq!(ids(&items), ["model", "reasoning_effort"]);
    let (model, effort) = (setting(&items, "model"), setting(&items, "reasoning_effort"));
    assert_eq!((model.current.as_str(), values(model)), ("grok-4.7", vec!["grok-4.7", "grok-4.6"]));
    assert_eq!((effort.category.as_str(), effort.current.as_str(), values(effort)), ("thought_level", "high", vec!["xhigh", "high", "medium", "low"]));
    // Its handshake: pictures yes.
    assert!(told.iter().any(|event| matches!(event, chat::Event::Takes { image: true })), "{told:?}");
}

#[test]
fn the_model_and_the_level_of_grok_are_asked_for_with_the_option_method() {
    let mut talk = up();
    talk.heard();
    talk.says(chat::Input::Set { id: "reasoning_effort".into(), value: "low".into() });
    let asked = talk.sent.last().unwrap().clone();
    assert_eq!(asked["method"], "session/set_config_option");
    assert_eq!(asked["params"], json!({"sessionId": "s1", "configId": "reasoning_effort", "value": "low"}));
}

#[test]
fn a_thread_of_grok_asks_with_the_four_options_of_its_record_and_answers_by_the_one_that_is_chosen() {
    let mut talk = up();
    talk.heard();
    say(&mut talk, "run echo hello");
    assert_eq!(state_of(&talk), Some(AgentState::Working));
    talk.update(call("t1", "Execute `echo hello`", "execute", "pending"));
    talk.hears(permission_request(70, "t1", &ASK));
    assert_eq!(state_of(&talk), Some(AgentState::Waiting));
    let told = talk.heard();
    let (ask, what, _title, offers) = ask_of(&told);
    assert_eq!(what, chat::AskKind::Permission);
    assert_eq!(offers.len(), 4, "{offers:?}");
    let reject = offers.iter().position(|offer| offer.starts_with("No, and tell Grok")).expect("the plain no is offered");
    talk.says(chat::Input::Answer { ask, choice: Some(reject) });
    let answer = talk.sent.last().unwrap();
    assert_eq!(answer["id"], 70);
    assert_eq!(answer["result"]["outcome"], json!({"outcome": "selected", "optionId": "reject-once"}));
    ends_turn(&mut talk, "end_turn");
    assert_eq!(state_of(&talk), Some(AgentState::Done));
}

#[test]
fn a_stop_in_a_thread_of_grok_is_session_cancel_before_the_answer_to_the_open_ask_and_the_turn_ends_stopped() {
    let mut talk = up();
    talk.heard();
    say(&mut talk, "run sleep 600");
    talk.update(call("t1", "Execute `sleep 600`", "execute", "in_progress"));
    talk.hears(permission_request(70, "t1", &ASK));
    let mut log = chat::ChatLog::default();
    super::steer_claude::log_of(talk.heard(), &mut log);
    let from = talk.sent.len();
    talk.says(chat::Input::Cancel);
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

// MENDED to the new fact (the route of Grok's card, `SignInRoute::AtTerminal`): this pinned `authenticate` with `{"methodId": "grok.com"}` and nothing else, and it still is what the
// agent is sent when the card's route is the agent's own (`sign_in_route.rs`). The page that Grok's `authenticate` opened ended in a code to paste (the owner's own sign-in, 2026-11-21, on 1.0.89) and a
// Thread has no place for a code, so the one way that Grok lists is run as the card's own line at the terminal of the pane and Grok is never asked to `authenticate`. (`grok login` of 1.0.106 is a device flow:
// the code is printed there and confirmed on the page, nothing is pasted; a real run of 2026-12-08.)
#[test]
fn a_signed_out_grok_is_offered_the_one_way_it_lists_and_signs_in_by_its_own_line_at_the_terminal_of_the_pane_and_never_by_authenticate() {
    let mut talk = Talk::new(grok());
    talk.ev(Ev::Start);
    talk.hears(hello(1));
    // SEEN on 2026-12-08 (Grok 1.0.106, `real_signed_out/grok-1.0.106.json`, replayed by `real_signed_out.rs`): a signed-out Grok refuses `session/new` with -32000 and `Authentication required`, adding the
    // sentence `no auth method id provided` in `data`; the engine reads the code, so the bare words here do the same. (Its own screen with no sign-in was seen on 1.0.89 and says
    // `A browser window will open for authentication.`)
    talk.hears(wants_signing_in(2));
    let told = talk.heard();
    let (ask, what, title, offers) = ask_of(&told);
    assert_eq!(what, chat::AskKind::Question);
    // Mended to the new fact: the card of Grok is called Grok Build since it is one program with Cursor Agent (`vendors/grok.rs`).
    assert_eq!(title, "Grok Build is not signed in");
    assert_eq!(offers, ["Grok"]);
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert!(!talk.sent_methods().iter().any(|method| method == "authenticate"), "no page is driven by the agent: {:?}", talk.sent_methods());
    // Its own line, `grok login`, named by the program that the Thread was started with. What a real `grok login` shows there, and whether its page ends in the same code, is owed to a real sign-in.
    assert_eq!((talk.logins.clone(), talk.login_programs.clone()), (vec![(vec!["login".to_string()], Vec::new())], vec![Some("grok".to_string())]));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Login { on: true })), "the pane shows its screen for it");
    // It ends by itself, so the person is back where they were at its end, signed in: the agent is begun again.
    talk.ev(Ev::LoginDone(Ok(())));
    assert_eq!(talk.sent_methods().last().map(String::as_str), Some("initialize"));
}
