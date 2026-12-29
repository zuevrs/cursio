//! What the engine does with a request of an agent to go into a mode, with the switch `Plan without asking` on and off (`mode_switch.rs` is the rule, `engine/mode_asks.rs` what the rule is asked from).
//! Claude Code's `EnterPlanMode` is the request that the card names (the shape of the adapter's own call: kind `switch_mode`, no plan, a yes for this once and a no); its `ExitPlanMode` is the one that
//! leaves planning. No real agent runs here: the frames are those of the adapter's source, said by hand.

use super::*;
use crate::config::ChatTools;

/// Claude Code's own call to go into plan mode, as its adapter asks about it: no plan, and two offers.
fn enter_plan_mode(request: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": request, "method": "session/request_permission", "params": {
        "sessionId": "s1",
        "toolCall": {"toolCallId": "toolu_enter", "title": "EnterPlanMode", "kind": "switch_mode", "status": "pending", "rawInput": {}},
        "options": [
            {"optionId": "allow-once", "name": "Yes, enter plan mode", "kind": "allow_once"},
            {"optionId": "reject", "name": "No, start implementing now", "kind": "reject_once"},
        ],
    }})
}

/// Its call to leave plan mode: the plan in the call and the modes that it may go on in, the first two of them for good.
fn exit_plan_mode(request: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": request, "method": "session/request_permission", "params": {
        "sessionId": "s1",
        "toolCall": {
            "toolCallId": "toolu_exit", "title": "Approve Plan", "kind": "switch_mode", "status": "pending",
            "rawInput": {"plan": "1. Read the file\n2. Change it"},
            "content": [{"type": "content", "content": {"type": "text", "text": "1. Read the file\n2. Change it"}}],
        },
        "options": [
            {"optionId": "acceptEdits", "name": "Yes, and auto-accept edits", "kind": "allow_always"},
            {"optionId": "default", "name": "Yes, and manually approve edits", "kind": "allow_once"},
            {"optionId": "plan", "name": "No, keep planning", "kind": "reject_once"},
        ],
    }})
}

/// The modes of Claude Code's adapter, as it lists them with the session, and the one that the session begins in.
fn claude_modes(current: &str) -> Value {
    json!({"modes": {"currentModeId": current, "availableModes": [
        {"id": "default", "name": "Default"},
        {"id": "acceptEdits", "name": "Accept Edits"},
        {"id": "plan", "name": "Plan"},
        {"id": "auto", "name": "Auto"},
        {"id": "bypassPermissions", "name": "Bypass Permissions"},
    ]}})
}

/// A Thread of Claude Code in `mode`, up and at rest, with the switch set as `on` says (an engine that nobody sets it for has it off, as every window does until the config says otherwise).
fn claude_thread(mode: &str, on: Option<bool>) -> Talk {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..super::asleep::claude() });
    match on {
        Some(true) => talk.engine.switches_modes_by(|| true),
        Some(false) => talk.engine.switches_modes_by(|| false),
        None => {}
    }
    talk.up_saying(claude_modes(mode));
    talk.heard();
    talk
}

/// The words of the notes among what a window was told.
fn words_of(told: &[chat::Event]) -> Vec<String> {
    notes(told).into_iter().map(|(text, _)| text).collect()
}

/// The option that the last answer to the agent chose.
fn chosen(talk: &Talk) -> Option<String> {
    talk.sent.last().and_then(|line| line["result"]["outcome"]["optionId"].as_str()).map(str::to_string)
}

#[test]
fn with_the_switch_on_the_request_to_enter_plan_mode_is_answered_with_a_yes_once_and_the_thread_says_so() {
    let mut talk = claude_thread("default", Some(true));
    talk.hears(enter_plan_mode(70));
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "no card is drawn: {told:?}");
    assert!(talk.asks_is_empty(), "nothing waits for the person");
    assert_eq!(talk.sent.last().map(|line| line["id"].clone()), Some(json!(70)), "the request is answered at once");
    assert_eq!(chosen(&talk).as_deref(), Some("allow-once"), "with the offer that lets the call go once, and never the one that refuses");
    assert!(words_of(&told).contains(&"Switched to Plan mode".to_string()), "the Thread says what was done in the place of the card: {told:?}");
    assert!(notes(&told).iter().all(|(_, bad)| !bad), "it is no failure: {told:?}");
    assert!(talk.plain().contains("Switched to Plan mode"), "the pane's own screen says it too: {}", talk.plain());
}

#[test]
fn the_level_of_the_tools_does_not_hold_back_a_mode_that_only_plans() {
    for tools in [ChatTools::None, ChatTools::Read, ChatTools::Panes, ChatTools::All] {
        let mut talk = Talk::new(Options { prompt: Some("go".into()), tools, ..super::asleep::claude() });
        talk.engine.switches_modes_by(|| true);
        talk.up_saying(claude_modes("acceptEdits"));
        talk.heard();
        talk.hears(enter_plan_mode(71));
        assert_eq!(chosen(&talk).as_deref(), Some("allow-once"), "{tools:?}");
    }
}

#[test]
fn with_the_switch_off_the_same_request_is_the_card_that_it_always_was() {
    for on in [None, Some(false)] {
        let mut talk = claude_thread("default", on);
        talk.hears(enter_plan_mode(72));
        let told = talk.heard();
        let (ask, what, title, offers) = ask_of(&told);
        assert_eq!((what, title.as_str()), (chat::AskKind::Permission, "EnterPlanMode"), "{on:?}");
        assert_eq!(offers, ["Yes, enter plan mode", "No, start implementing now"], "{on:?}");
        assert!(words_of(&told).is_empty(), "nothing is said of an answer that was not given: {told:?}");
        assert!(talk.sent.iter().all(|line| line["id"] != json!(72)), "nothing is answered to the agent until the person answers: {on:?}");
        talk.says(chat::Input::Answer { ask, choice: Some(0) });
        assert_eq!(chosen(&talk).as_deref(), Some("allow-once"), "the person's yes goes as it went");
    }
}

#[test]
fn a_request_to_leave_planning_is_the_card_whether_the_switch_is_on_or_not() {
    for on in [Some(true), None] {
        let mut talk = claude_thread("plan", on);
        talk.hears(exit_plan_mode(73));
        let told = talk.heard();
        let (_, what, title, offers) = ask_of(&told);
        assert_eq!((what, title.as_str()), (chat::AskKind::Permission, "Approve Plan"), "{on:?}");
        assert_eq!(offers.len(), 3, "the offers are the agent's own: {offers:?}");
        assert!(talk.sent.iter().all(|line| line["id"] != json!(73)), "the person is the one who answers it: {on:?}");
        assert!(words_of(&told).is_empty(), "{told:?}");
    }
}

#[test]
fn conflicting_option_ids_cannot_answer_a_mode_request() {
    for id in ["allow-once", "  "] {
        let mut frame = enter_plan_mode(74);
        frame["params"]["options"][1]["optionId"] = json!(id);
        let mut talk = claude_thread("default", Some(true));
        talk.hears(frame);
        let told = talk.heard();
        assert_eq!(ask_of(&told).1, chat::AskKind::Permission);
        assert!(talk.sent.iter().all(|line| line["id"] != json!(74)));
    }
}

#[test]
fn a_request_to_enter_a_mode_that_offers_more_than_a_yes_once_is_the_card() {
    let mut frame = enter_plan_mode(74);
    frame["params"]["options"] = json!([
        {"optionId": "allow-always", "name": "Yes, and never ask again", "kind": "allow_always"},
        {"optionId": "allow-once", "name": "Yes, enter plan mode", "kind": "allow_once"},
        {"optionId": "reject", "name": "No, start implementing now", "kind": "reject_once"},
    ]);
    let mut talk = claude_thread("default", Some(true));
    talk.hears(frame);
    let told = talk.heard();
    assert_eq!(ask_of(&told).2, "EnterPlanMode");
    assert!(talk.sent.iter().all(|line| line["id"] != json!(74)), "an offer that lasts is the person's to take");
}

#[test]
fn a_request_with_a_plan_in_it_is_the_card_even_when_it_has_the_title_of_the_request_to_enter() {
    let mut frame = enter_plan_mode(75);
    frame["params"]["toolCall"]["rawInput"] = json!({"plan": "1. Do it"});
    let mut talk = claude_thread("default", Some(true));
    talk.hears(frame);
    let told = talk.heard();
    assert_eq!(ask_of(&told).2, "EnterPlanMode");
    assert!(talk.sent.iter().all(|line| line["id"] != json!(75)), "a plan is for the person to read");
}

#[test]
fn the_same_words_from_an_agent_whose_card_does_not_name_them_are_the_card() {
    // The title alone says nothing: only a card that names the call says which way the request goes.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.engine.switches_modes_by(|| true);
    talk.up_saying(claude_modes("default"));
    talk.heard();
    talk.hears(enter_plan_mode(76));
    let told = talk.heard();
    assert_eq!(ask_of(&told).2, "EnterPlanMode");
    assert!(talk.sent.iter().all(|line| line["id"] != json!(76)), "no answer was made for the person");
}

#[test]
fn where_nobody_is_there_to_ask_the_request_is_refused_as_it_always_was() {
    let mut talk = Talk::new(Options { interactive: false, chat: false, prompt: Some("go".into()), ..super::asleep::claude() });
    talk.engine.switches_modes_by(|| true);
    talk.up_saying(claude_modes("default"));
    talk.hears(enter_plan_mode(77));
    assert_eq!(chosen(&talk).as_deref(), Some("reject"), "with no person the safe answer is no, switch or none");
}
