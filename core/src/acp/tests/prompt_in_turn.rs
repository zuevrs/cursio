//! Droid and Devin take a message INTO the turn that runs, as a second `session/prompt`.
//!
//! Both say so in `initialize`: Droid with `agentCapabilities._meta.factory.promptWhileRunning`, Devin with `agentCapabilities._meta["cognition.ai/midTurnPrompts"]` (the first line of
//! `vendors/traces/droid/droid_read.jsonl` and of `devin/devin_read.jsonl`, real answers of 1.25.0 and 3000.14.30821). A real run of each (the cells X2 of 2026-12-06) sent a second prompt while a
//! command of the first turn ran: the agent did not stop, read the message after the command, and answered BOTH requests together when the turn was over. So a message that Send now sends goes at once
//! as a plain prompt, with no `session/cancel` and no command moved to the background, and the one care is that two prompts are open and their answers come at the same time: the answer of the second
//! is the message's answer and never a turn that ended, and the turn ends once. Hermes Agent and Grok queue a second prompt and Antigravity ends the first turn with it, so their cards name no flag and
//! they keep holding the message (`vendors::VendorAcpQuirks::prompt_in_turn_flag`). No real agent runs here: the frames are typed, except the two recorded `initialize` answers, which are read from the files.

use super::dialect_helpers::thread_of;
use super::steer_claude::{log_of, users_in};
use super::*;
use crate::vendors::VendorId;

/// Droid's answer to `initialize`, as the real 1.25.0 gives it (but for the flag, which is `says` here: true, false, or not there at all, as in the older 1.14.0).
fn droid_hello(says: Option<bool>) -> Value {
    let mut result = json!({
        "protocolVersion": 1,
        "agentInfo": {"name": "@factory/cli", "title": "Factory Droid", "version": "1.25.0"},
        "agentCapabilities": {"loadSession": true, "promptCapabilities": {"image": true, "embeddedContext": true}, "mcpCapabilities": {"http": true, "sse": true}},
        "authMethods": [],
    });
    if let Some(flag) = says {
        result["agentCapabilities"]["_meta"] = json!({"terminal-auth": true, "factory": {"modelsList": true, "promptWhileRunning": flag, "messageRetraction": true}});
    }
    result
}

/// Devin's answer to `initialize`, as the real 3000.14.30821 gives it (but for the flag, as above).
fn devin_hello(says: Option<bool>) -> Value {
    let mut result = json!({
        "protocolVersion": 1,
        "agentInfo": {"name": "affogato", "title": "Devin Agent", "version": "3000.14.30821"},
        "agentCapabilities": {"loadSession": true, "promptCapabilities": {"image": true, "audio": false, "embeddedContext": true}, "mcpCapabilities": {"http": true, "sse": true}},
        "authMethods": [],
    });
    if let Some(flag) = says {
        result["agentCapabilities"]["_meta"] = json!({"cognition.ai/midTurnPrompts": flag});
    }
    result
}

/// An answer to `initialize` that names no agent of ours and carries Droid's flag: which card is asked is the line's, and it is that card's word whether the flag is read.
fn another_agents_hello() -> Value {
    json!({
        "protocolVersion": 1,
        "agentInfo": {"name": "stand-in", "version": "1"},
        "agentCapabilities": {
            "loadSession": true,
            "promptCapabilities": {"image": true, "embeddedContext": true},
            "_meta": {"factory": {"promptWhileRunning": true}, "cognition.ai/midTurnPrompts": true},
        },
        "authMethods": [],
    })
}

/// The answer to `initialize` that a recording in `vendors/traces` keeps as its first line.
fn recorded_hello(file: &str) -> Value {
    let path = crate::testkit::tree::root().join("core/src/vendors/traces").join(file);
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("the recording {}: {why}", path.display()));
    let first: Value = serde_json::from_str(raw.lines().next().expect("a first line")).expect("a line of JSON");
    first["result"].clone()
}

/// A Thread of the agent of `card` that was begun and said `first`, whose handshake is `hello`: the turn is at work.
fn at_work(card: VendorId, hello: Value) -> Talk {
    let mut talk = Talk::new(Options { prompt: Some("first".into()), ..thread_of(card) });
    talk.ev(Ev::Start);
    assert_eq!(talk.sent[0]["method"], "initialize");
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": hello}));
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    assert_eq!(prompts_sent(&talk), ["first"]);
    talk
}

/// The ids of the prompts that were sent, in order.
fn prompt_ids(talk: &Talk) -> Vec<u64> {
    talk.sent.iter().filter(|line| line["method"] == "session/prompt").filter_map(|line| line["id"].as_u64()).collect()
}

fn turn_ends(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}})
}

/// A message that waits behind the turn and is sent now.
fn send_now(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 0, text: text.into() });
}

/// What a window of the Thread has of the agent: its name, as `Hello` says it.
fn greeted(log: &mut chat::ChatLog, who: &str) {
    log.apply(chat::Event::Hello { who: who.into(), cwd: "/work/project".into(), ready: true, session: Some("s1".into()) });
}

fn takes_in_turn_told(told: &[chat::Event]) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::TakesInTurn { can: true }))
}

#[test]
fn send_now_puts_the_message_into_the_turn_of_a_droid_that_says_it_takes_one_as_a_prompt_of_its_own_and_stops_nothing() {
    let mut talk = at_work(VendorId::Droid, droid_hello(Some(true)));
    let mut log = chat::ChatLog::default();
    // The window is told that this agent takes a message into the turn, so the tip of Send now no longer says that it starts a new one.
    let told = talk.heard();
    assert!(takes_in_turn_told(&told), "{told:?}");
    log_of(told, &mut log);
    greeted(&mut log, "Droid");
    assert_eq!(log.send_now_tip(), None);

    // Two messages wait behind the turn, and Send now is pressed on the second.
    talk.says(chat::Input::Say { text: "later".into(), files: vec![] });
    talk.says(chat::Input::Say { text: "also check Cargo.toml".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 1, text: "also check Cargo.toml".into() });
    log_of(talk.heard(), &mut log);

    // Nothing is stopped: the message goes at once as a plain prompt of its own, with the session and the words, and the first turn is still the one at work.
    assert_eq!(cancels(&talk), 0, "{:?}", talk.sent_methods());
    assert_eq!(prompts_sent(&talk), ["first", "also check Cargo.toml"]);
    let sent = talk.sent.last().unwrap();
    assert_eq!(sent["method"], "session/prompt");
    assert_eq!(sent["params"]["sessionId"], "s1");
    assert_eq!(sent["params"]["prompt"], json!([{"type": "text", "text": "also check Cargo.toml"}]));
    // It left the strip and is told as begun, once; the one that waited stays where it is.
    assert_eq!(talk.engine.waiting(), ["later"]);
    assert_eq!(users_in(&log, true), ["later"]);
    assert_eq!(users_in(&log, false), ["first", "also check Cargo.toml"]);
}

#[test]
fn devin_that_says_it_takes_mid_turn_prompts_is_given_the_message_the_same_way() {
    let mut talk = at_work(VendorId::Devin, devin_hello(Some(true)));
    let told = talk.heard();
    assert!(takes_in_turn_told(&told), "{told:?}");
    send_now(&mut talk, "also check Cargo.toml");
    assert_eq!(cancels(&talk), 0, "{:?}", talk.sent_methods());
    assert_eq!(prompts_sent(&talk), ["first", "also check Cargo.toml"]);
    let (first, second) = (prompt_ids(&talk)[0], prompt_ids(&talk)[1]);
    talk.heard();
    talk.hears(turn_ends(first));
    talk.hears(turn_ends(second));
    assert_eq!(dones(&talk.heard()).len(), 1, "one turn, ended once");
}

#[test]
fn the_real_handshakes_of_droid_and_devin_are_read_for_the_flag() {
    // The first line of each recording is what the real agent answered to `initialize`: the card reads true from it, and the Thread says that it takes a message into the turn.
    for (card, file, who) in [(VendorId::Droid, "droid/droid_read.jsonl", "Droid"), (VendorId::Devin, "devin/devin_read.jsonl", "Devin")] {
        let hello = recorded_hello(file);
        let flag = card.spec().acp_quirks.prompt_in_turn_flag().unwrap_or_else(|| panic!("the card of {who} names the flag"));
        assert_eq!(hello.pointer(flag).and_then(Value::as_bool), Some(true), "{who}: the recording says it");
        let mut talk = at_work(card, hello);
        let told = talk.heard();
        assert!(takes_in_turn_told(&told), "{who}: {told:?}");
        send_now(&mut talk, "also check Cargo.toml");
        assert_eq!(cancels(&talk), 0, "{who}: {:?}", talk.sent_methods());
        assert_eq!(prompts_sent(&talk), ["first", "also check Cargo.toml"], "{who}");
    }
    // No other card names a flag: Hermes Agent and Grok queue a second prompt, Antigravity ends the first turn with it, and nobody else was seen to take one.
    // Mended to the new fact (dsh over its SDK): dsh's card names the flag that its own bridge answers `initialize` with (`acp::dsh_sdk`), which no dsh on ACP says; its `send_now` stays the one of ACP.
    for card in VendorId::ALL {
        if !matches!(card, VendorId::Droid | VendorId::Devin | VendorId::Dsh) {
            assert_eq!(card.spec().acp_quirks.prompt_in_turn_flag(), None, "{}", card.spec().key);
        }
    }
}

#[test]
fn the_answers_of_the_two_prompts_end_the_turn_once_whichever_comes_first() {
    for first_answer_first in [true, false] {
        let mut talk = at_work(VendorId::Droid, droid_hello(Some(true)));
        send_now(&mut talk, "also check Cargo.toml");
        let ids = prompt_ids(&talk);
        assert_eq!(ids.len(), 2, "{:?}", talk.sent_methods());
        assert_ne!(ids[0], ids[1]);
        talk.heard();

        let (one, other) = if first_answer_first { (ids[0], ids[1]) } else { (ids[1], ids[0]) };
        talk.hears(turn_ends(one));
        let mut told = talk.heard();
        if !first_answer_first {
            // The answer of the message that went into the turn is the message's, and no turn ended with it: the Thread is at work still.
            assert!(dones(&told).is_empty(), "{told:?}");
        }
        talk.hears(turn_ends(other));
        told.extend(talk.heard());
        let ended = dones(&told);
        assert_eq!(ended.len(), 1, "one turn, ended once, with the answers {first_answer_first}: {told:?}");
        assert_eq!(ended[0].0, chat::How::Fine);
        assert!(notes(&told).is_empty(), "no fault: {told:?}");

        // The Thread is quiet once: the next message is a turn of its own, with no stop before it.
        talk.says(chat::Input::Say { text: "a new one".into(), files: vec![] });
        assert_eq!(prompts_sent(&talk), ["first", "also check Cargo.toml", "a new one"]);
        assert_eq!(cancels(&talk), 0);
        let third = last_prompt(&talk);
        talk.heard();
        talk.hears(turn_ends(third));
        assert_eq!(dones(&talk.heard()).len(), 1, "and that turn is a normal one");
    }
}

#[test]
fn a_message_that_waits_behind_begins_when_the_first_answer_ends_the_turn_and_the_late_answer_of_the_steered_prompt_changes_nothing() {
    let mut talk = at_work(VendorId::Droid, droid_hello(Some(true)));
    talk.says(chat::Input::Say { text: "later".into(), files: vec![] });
    send_now(&mut talk, "also check Cargo.toml");
    let (first, second) = (prompt_ids(&talk)[0], prompt_ids(&talk)[1]);
    assert_eq!(talk.engine.waiting(), ["later"]);
    talk.heard();

    talk.hears(turn_ends(first));
    assert_eq!(dones(&talk.heard()).len(), 1);
    assert_eq!(prompts_sent(&talk), ["first", "also check Cargo.toml", "later"], "the one that waited is the next turn");
    let third = last_prompt(&talk);

    // The answer of the steered prompt comes behind: nothing waits for it, it is no end of the turn that is at work now, and nothing is sent again.
    talk.hears(turn_ends(second));
    let told = talk.heard();
    assert!(dones(&told).is_empty(), "{told:?}");
    assert!(notes(&told).is_empty(), "{told:?}");
    assert_eq!(prompts_sent(&talk), ["first", "also check Cargo.toml", "later"]);
    talk.hears(turn_ends(third));
    assert_eq!(dones(&talk.heard()).len(), 1, "the next turn ends by its own answer");
}

#[test]
fn a_prompt_that_went_into_the_turn_is_not_given_back_for_a_late_answer() {
    // Other ways of taking a message into the turn are given back after `SEND_NOW_WITHIN`: here the agent reads it at its next step, which may be after a command of a minute.
    let mut talk = at_work(VendorId::Droid, droid_hello(Some(true)));
    send_now(&mut talk, "also check Cargo.toml");
    talk.heard();
    talk.later(Duration::from_secs(30));
    talk.ev(Ev::Tick);
    let told = talk.heard();
    assert!(notes(&told).is_empty(), "{told:?}");
    assert!(talk.engine.waiting().is_empty());
    assert_eq!(prompts_sent(&talk), ["first", "also check Cargo.toml"], "and it is not sent twice");
}

#[test]
fn a_prompt_that_the_agent_refuses_while_the_turn_runs_gives_the_message_back_with_the_note() {
    let mut talk = at_work(VendorId::Droid, droid_hello(Some(true)));
    send_now(&mut talk, "also check Cargo.toml");
    let (first, second) = (prompt_ids(&talk)[0], prompt_ids(&talk)[1]);
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": second, "error": {"code": -32603, "message": "busy"}}));
    let told = talk.heard();
    assert!(
        notes(&told).iter().any(|(text, bad)| *bad && text.contains("did not take it while it works") && text.contains("back in the queue")),
        "{told:?}"
    );
    assert_eq!(talk.engine.waiting(), ["also check Cargo.toml"], "first in line again");
    // The first turn goes on, and the message is the next turn when it ends.
    talk.hears(turn_ends(first));
    assert_eq!(prompts_sent(&talk), ["first", "also check Cargo.toml", "also check Cargo.toml"]);
}

#[test]
fn a_droid_or_devin_that_does_not_say_it_takes_a_prompt_in_the_turn_is_asked_to_stop_and_the_message_is_sent_after() {
    // The older Droid (1.14.0) has no `_meta`; a flag that is false says no too.
    for (card, hello) in [
        (VendorId::Droid, droid_hello(None)),
        (VendorId::Droid, droid_hello(Some(false))),
        (VendorId::Devin, devin_hello(None)),
        (VendorId::Devin, devin_hello(Some(false))),
    ] {
        let who = card.spec().key;
        let mut talk = at_work(card, hello);
        let told = talk.heard();
        assert!(!told.iter().any(|event| matches!(event, chat::Event::TakesInTurn { .. })), "{who}: an agent that says nothing is told as saying nothing: {told:?}");
        let mut log = chat::ChatLog::default();
        log_of(told, &mut log);
        greeted(&mut log, card.spec().display_name);
        assert_eq!(log.send_now_tip(), Some(crate::vendors::SEND_NOW_NEW_TURN_TIP), "{who}: the honest line stays");

        talk.says(chat::Input::Say { text: "queued".into(), files: vec![] });
        talk.heard();
        talk.says(chat::Input::SendNow { at: 0, text: "queued".into() });
        assert_eq!(cancels(&talk), 1, "{who}: it is asked to stop, as it was: {:?}", talk.sent_methods());
        assert_eq!(prompts_sent(&talk), ["first"], "{who}: no second prompt goes into the turn");
        assert_eq!(talk.engine.waiting(), ["queued"], "{who}: the message waits for the end of the turn");
        let first = last_prompt(&talk);
        talk.hears(json!({"jsonrpc": "2.0", "id": first, "result": {"stopReason": "cancelled"}}));
        assert_eq!(prompts_sent(&talk), ["first", "queued"], "{who}");
    }
}

#[test]
fn an_agent_whose_card_names_no_flag_is_never_sent_a_prompt_into_its_turn_whatever_its_handshake_carries() {
    // Hermes Agent and Grok queue a second prompt, which is not what Droid does with it: even a handshake that carries Droid's and Devin's flags is not read by their cards, and they stop and send as before.
    for card in [VendorId::Hermes, VendorId::Grok] {
        let who = card.spec().key;
        let mut talk = at_work(card, another_agents_hello());
        let told = talk.heard();
        assert!(!takes_in_turn_told(&told), "{who}: {told:?}");
        send_now(&mut talk, "queued");
        assert_eq!(cancels(&talk), 1, "{who}: {:?}", talk.sent_methods());
        assert_eq!(prompts_sent(&talk), ["first"], "{who}");
        assert_eq!(talk.engine.waiting(), ["queued"], "{who}");
    }
}
