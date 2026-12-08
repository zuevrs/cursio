//! What the real answers of Droid make of a Thread: its answer to `initialize` (Droid 1.14.0, `droid exec --output-format acp-daemon`, read on 2026-11-18 with no sign-in and no session),
//! field for field, and what the engine does with a start, a sign-in that is wanted, a permission ask and a Stop when the agent says what Droid says. A real 1.17.0 (2026-11-21) answered `initialize` with
//! the same capabilities and, with the switch that takes the sign-in away, accepted `session/new` with five modes (`normal`, `spec`, `auto-low`, `auto-medium`, `auto-high`) and ended a turn as `end_turn`; the `agentInfo` version below is 1.14.0's. No real agent runs: the frames are typed here. What a signed-in Droid
//! says of a permission ask was SEEN on 2026-12-08: a real Droid 1.25.0 in its mode `normal` asked to run a shell command with the three options below, in these words, and ended the turn `cancelled`
//! when it was refused (`real_asks.rs` replays that ask from its frames); the tests below name the options of an ask as it worded them and read the engine's side only. Its Stop was seen once, in a real run of November 2026 (the version is not recorded): `session/cancel` is answered with `cancelled` and the process that a command had started stays.

use super::steer_claude::{cancels, log_of};
use super::*;

/// The whole real answer to `initialize`: the agent `@factory/cli` titled `Factory Droid`, a session that can be loaded, closed, forked, listed and resumed, prompts with pictures and
/// embedded context, MCP over http and sse, and two ways to sign in (`Login`, a pairing of a device, and the key of Factory's account).
fn hello() -> Value {
    json!({
        "protocolVersion": 1,
        "agentInfo": {"name": "@factory/cli", "title": "Factory Droid", "version": "1.14.0"},
        "agentCapabilities": {
            "loadSession": true,
            "promptCapabilities": {"image": true, "embeddedContext": true},
            "mcpCapabilities": {"http": true, "sse": true},
            "sessionCapabilities": {"close": {}, "fork": {}, "list": {}, "resume": {}},
        },
        "authMethods": [{"id": "device-pairing", "name": "Login"}, {"id": "factory-api-key", "name": "Factory API Key"}],
    })
}

/// The line that the catalogue starts Droid with: the card's own.
fn start_line() -> Vec<String> {
    ["droid", "exec", "--output-format", "acp-daemon"].iter().map(|word| word.to_string()).collect()
}

/// The options of an ask as a real Droid 1.25.0 worded them (SEEN on 2026-12-08, mode `normal`), with the protocol's three kinds. Mended to that fact: the words were a stand-in's
/// (`Allow always`, `Cancel`) before it was seen.
const ITS_OPTIONS: [(&str, &str, &str); 3] = [("proceed_once", "Allow", "allow_once"), ("proceed_always", "Allow & auto-run medium risk commands", "allow_always"), ("cancel", "No, cancel", "reject_once")];

/// A Thread with Droid that was begun as the catalogue begins it and said `first`, the session made: the prompt has gone to the agent.
fn droid(first: &str) -> Talk {
    let mut talk = Talk::new(Options { command: start_line(), prompt: Some(first.into()), ..chatty() });
    talk.ev(Ev::Start);
    assert_eq!(talk.sent[0]["method"], "initialize");
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": hello()}));
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    assert_eq!(prompts_sent(&talk), [first]);
    talk
}

#[test]
fn the_real_handshake_of_droid_makes_a_thread_that_the_card_names_and_that_can_fork_and_takes_pictures() {
    let mut talk = droid("first");
    let told = talk.heard();
    // The Thread is Droid by its card, not `Factory Droid 1.14.0` as the agent calls itself: the card is found by the program of the line.
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { who, ready: true, session: Some(session), .. } if who == "Droid" && session == "s1")), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Hello { who, .. } if who.contains("Factory"))), "{told:?}");
    // What it says it can do is told to the window: a fork (`sessionCapabilities.fork`) and pictures.
    assert!(told.iter().any(|event| matches!(event, chat::Event::Forkable { can: true })), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Takes { image: true })), "{told:?}");
    // Nobody is asked to sign in when the session is made, and no steering is claimed: the handshake has no `_meta.steering`.
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/prompt"]);
    assert!(told.iter().all(|event| !matches!(event, chat::Event::TakesInTurn { can: true })), "{told:?}");
    assert_eq!(talk.sent[0]["params"]["protocolVersion"], 1);
}

#[test]
fn a_droid_that_is_not_signed_in_offers_the_two_ways_that_its_handshake_names_and_goes_through_the_one_that_is_chosen() {
    let mut talk = Talk::new(Options { command: start_line(), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": hello()}));
    assert_eq!(talk.sent[1]["method"], "session/new");
    // SEEN on a real Droid 1.17.0 (2026-11-21): with nobody signed in, `session/new` was refused with the protocol's own code, -32000, and `Authentication required` (`initialize` was answered, 14 s on
    // a cold start). What the Thread does with it is the engine's, and the same for every agent.
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32000, "message": "Authentication required"}}));
    assert_eq!(talk.exit, None);
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    let told = talk.heard();
    let (ask, what, title, offers) = ask_of(&told);
    assert_eq!(what, chat::AskKind::Question);
    assert_eq!(title, "Droid is not signed in");
    // The names are the agent's own, as the real `initialize` lists them, in its order: nothing of Cursio's is added to the offer.
    assert_eq!(offers, ["Login", "Factory API Key"]);
    // The first: the agent signs itself in when it is asked (no `type` says a terminal), and the session is made when that is done.
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    let sent = talk.sent.last().unwrap();
    assert_eq!((&sent["method"], &sent["params"]["methodId"]), (&json!("authenticate"), &json!("device-pairing")));
    let id = sent["id"].as_u64().unwrap();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {}}));
    assert_eq!(talk.sent.last().unwrap()["method"], "session/new");
    let id = talk.sent.last().unwrap()["id"].as_u64().unwrap();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"sessionId": "s1"}}));
    assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Hello { who, ready: true, .. } if who == "Droid")));
    assert_eq!(talk.exit, None);
}

#[test]
fn an_ask_of_droid_is_worded_by_its_options_and_the_choice_goes_back_as_the_id_of_the_option_that_was_chosen() {
    let mut talk = droid("install it");
    talk.heard();
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "call-install-1", "title": "Run: npm install left-pad", "kind": "execute", "status": "pending",
        "rawInput": {"command": "npm install left-pad"}}));
    talk.hears(permission_request(7001, "call-install-1", &ITS_OPTIONS));
    let told = talk.heard();
    let (ask, what, title, offers) = ask_of(&told);
    assert_eq!(what, chat::AskKind::Permission);
    assert!(title.contains("npm install left-pad"), "the command is what is asked about: {title}");
    assert_eq!(offers, ["Allow", "Allow & auto-run medium risk commands", "No, cancel"]);
    // Nothing goes back before the person chooses.
    assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "{:?}", talk.sent_methods());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    let sent = talk.sent.last().unwrap();
    assert_eq!((sent["id"].clone(), sent["result"]["outcome"].clone()), (json!(7001), json!({"outcome": "selected", "optionId": "proceed_once"})));
    // An ask that is let go of is answered with the option that says no, where the agent offers one: here `No, cancel`, by its id.
    talk.hears(permission_request(7002, "call-install-1", &ITS_OPTIONS));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: None });
    assert!(talk.heard().contains(&chat::Event::Answered { id: ask, label: Some("No, cancel".into()), ok: false }));
    let sent = talk.sent.last().unwrap();
    assert_eq!((sent["id"].clone(), sent["result"]["outcome"].clone()), (json!(7002), json!({"outcome": "selected", "optionId": "cancel"})));
}

#[test]
fn a_stop_while_droid_asks_cancels_the_turn_once_and_the_turn_that_ends_cancelled_leaves_the_thread_quiet() {
    let mut talk = droid("slow one");
    let mut log = chat::ChatLog::default();
    log_of(talk.heard(), &mut log);
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "call-install-1", "title": "Run: npm install left-pad", "kind": "execute", "status": "pending"}));
    talk.hears(permission_request(7001, "call-install-1", &ITS_OPTIONS));
    let (ask, ..) = ask_of(&talk.heard());
    talk.says(chat::Input::Cancel);
    // The turn is asked to stop once, and what was asked is not answered by anybody: the window words it as not answered.
    assert_eq!(cancels(&talk), 1, "{:?}", talk.sent_methods());
    assert!(talk.heard().contains(&chat::Event::Answered { id: ask, label: None, ok: false }));
    // A second Stop asks nothing more; the agent ends the turn as cancelled (ASSUMED: that is how Droid ends one), and nothing is left at work.
    talk.says(chat::Input::Cancel);
    assert_eq!(cancels(&talk), 1, "{:?}", talk.sent_methods());
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    log_of(talk.heard(), &mut log);
    assert!(log.working.is_none());
}
