//! A question that the agent asks and does not wait for (`acp/engine/air_later.rs`, N12; Codex's `request_user_input_async`): a capsule in the window, no card over the
//! field, and a turn that is not said to wait. Every frame is made by hand from `.par/ref/air_bridges/codex-acp/async-questions.md`; no real agent is run.

use super::*;

const CODEX: &str = "codex-acp";

/// What Codex's bridge sends for `request_user_input_async`: a session-scoped form with a field for each question, which the bridge does not wait for.
fn async_form(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
        "mode": "form", "sessionId": "s1", "message": "A couple of details would help.",
        "requestedSchema": {"type": "object", "properties": {
            "q0": {"type": "string", "title": "Which environment?", "oneOf": [{"const": "Staging", "title": "Staging"}, {"const": "Production", "title": "Production"}]},
            "q1": {"type": "string", "title": "Keep it reversible?", "oneOf": [{"const": "yes", "title": "Yes"}, {"const": "no", "title": "No"}]},
        }},
        "_meta": {"codex": {"delivery": "async"}},
    }})
}

/// The same form as an agent that waits for it sends it: no word of delivery.
fn blocking_form(id: u64) -> Value {
    let mut form = async_form(id);
    form["params"].as_object_mut().expect("params").remove("_meta");
    form
}

/// A Thread of Codex's bridge in the middle of a turn, with a window.
fn at_work(options: Options) -> Talk {
    let mut talk = Talk::new(Options { command: vec![CODEX.into()], ..options });
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1, "agentInfo": {"name": CODEX, "version": "1"}, "agentCapabilities": {}, "authMethods": [],
    }}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.says(chat::Input::Say { text: "go".into(), files: Vec::new() });
    talk.heard();
    talk
}

fn withdraws(talk: &mut Talk, id: u64) {
    talk.hears(json!({"jsonrpc": "2.0", "method": "$/cancel_request", "params": {"requestId": id}}));
}

/// The capsule that a window was told of: its id, how many questions it holds.
fn capsule_of(told: &[chat::Event]) -> Option<(u64, usize)> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Later { id, count, .. } => Some((*id, *count)),
        _ => None,
    })
}

/// What a window made of what it was told.
fn log_of(events: Vec<chat::Event>) -> chat::ChatLog {
    let mut log = chat::ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

fn card_is_later(told: &[chat::Event]) -> bool {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Ask { shape, .. } => Some(shape.later),
        _ => None,
    }) == Some(true)
}

fn rail_waits(talk: &Talk) -> bool {
    talk.told.iter().any(|rail| rail.state == Some(AgentState::Waiting))
}

#[test]
fn a_form_that_is_not_waited_for_is_a_capsule_and_no_card_and_the_turn_is_not_said_to_wait() {
    let mut talk = at_work(chatty());
    talk.hears(async_form(70));
    let told = talk.heard();
    let (ask, count) = capsule_of(&told).unwrap_or_else(|| panic!("a capsule in {told:?}"));
    assert_eq!(count, 2, "two questions: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "no card over the field: {told:?}");
    assert!(talk.engine.asks.is_empty(), "nothing waits for the person");
    assert_eq!(talk.engine.later.len(), 1);
    assert!(!rail_waits(&talk), "the rail says Working and not Needs you: {:?}", talk.told);
    assert!(talk.sent.iter().all(|sent| sent.get("id") != Some(&json!(70))), "the agent is not answered yet: {:?}", talk.sent);
    // What a window makes of it: no ask is open, so the field and the live line are what they were, and a capsule stands.
    let log = log_of(told);
    assert!(log.asked().is_none());
    assert_eq!(log.later.iter().map(|(id, count, _)| (*id, *count)).collect::<Vec<_>>(), vec![(ask, 2)]);
}

#[test]
fn a_form_that_waits_is_the_card_it_was() {
    for meta in [None, Some(json!({"codex": {"delivery": "sync"}})), Some(json!({"codex": {"delivery": 5}})), Some(json!({"codex": "async"}))] {
        let mut talk = at_work(chatty());
        let mut form = blocking_form(71);
        if let Some(meta) = meta.clone() {
            form["params"]["_meta"] = meta;
        }
        talk.hears(form);
        let told = talk.heard();
        assert!(capsule_of(&told).is_none(), "{meta:?}: {told:?}");
        assert!(told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "{meta:?}: {told:?}");
        assert_eq!(talk.engine.asks.len(), 1, "{meta:?}");
        assert!(rail_waits(&talk), "{meta:?}");
    }
}

#[test]
fn without_a_window_the_form_is_asked_as_it_always_was() {
    let mut talk = at_work(options(true));
    talk.hears(async_form(72));
    assert_eq!(talk.engine.asks.len(), 1, "the card of the terminal");
    assert!(talk.engine.later.is_empty());
}

#[test]
fn the_capsule_opens_into_the_card_and_what_is_given_is_sent_when_all_of_it_is() {
    let mut talk = at_work(chatty());
    talk.hears(async_form(70));
    let (ask, _) = capsule_of(&talk.heard()).expect("a capsule");
    talk.says(chat::Input::OpenLater { ask });
    let told = talk.heard();
    assert!(told.contains(&chat::Event::LaterGone { id: ask }), "the capsule is gone: {told:?}");
    let (first, _, title, offers) = ask_of(&told);
    assert_eq!(first, ask, "it is the same question, now a card");
    assert!(title.contains("Which environment?"), "{title}");
    assert_eq!(offers, vec!["Staging".to_string(), "Production".to_string()]);
    assert!(card_is_later(&told), "the card says that the agent keeps working: {told:?}");
    assert!(!rail_waits(&talk), "and the rail does not say Needs you");
    // The first question is answered, and the next of the set stands in its place.
    talk.says(chat::Input::Answer { ask: first, choice: Some(0) });
    let told = talk.heard();
    let (second, _, title, _) = ask_of(&told);
    assert_ne!(second, first);
    assert!(title.contains("Keep it reversible?"), "{title}");
    assert!(card_is_later(&told), "{told:?}");
    assert!(talk.sent.iter().all(|sent| sent.get("id") != Some(&json!(70))), "nothing is sent until all of it is given");
    talk.says(chat::Input::Answer { ask: second, choice: Some(0) });
    let reply = talk.sent.last().expect("the answer");
    assert_eq!(reply["id"], 70, "{reply}");
    assert_eq!(reply["result"]["action"], "accept", "{reply}");
    assert_eq!(reply["result"]["content"], json!({"q0": "Staging", "q1": "yes"}), "{reply}");
    assert!(talk.engine.asks.is_empty() && talk.engine.later.is_empty());
    assert!(!rail_waits(&talk));
}

#[test]
fn a_card_that_is_let_go_of_declines_the_form_and_sends_no_answer_of_the_questions() {
    let mut talk = at_work(chatty());
    talk.hears(async_form(70));
    let (ask, _) = capsule_of(&talk.heard()).expect("a capsule");
    talk.says(chat::Input::OpenLater { ask });
    talk.heard();
    talk.says(chat::Input::Answer { ask, choice: None });
    let reply = talk.sent.last().expect("the agent is answered");
    assert_eq!(reply["id"], 70, "{reply}");
    assert_eq!(reply["result"]["action"], "cancel", "declined, and nothing of the questions in it: {reply}");
    assert!(reply["result"].get("content").is_none(), "{reply}");
    assert!(talk.engine.asks.is_empty() && talk.engine.later.is_empty());
}

#[test]
fn a_capsule_that_the_agent_takes_back_goes_and_the_agent_is_answered_as_cancelled() {
    let mut talk = at_work(chatty());
    talk.hears(async_form(70));
    let (ask, _) = capsule_of(&talk.heard()).expect("a capsule");
    let sent = talk.sent.len();
    withdraws(&mut talk, 70);
    let told = talk.heard();
    assert!(told.contains(&chat::Event::LaterGone { id: ask }), "{told:?}");
    assert!(talk.engine.later.is_empty());
    assert_eq!(talk.sent.len(), sent + 1, "{:?}", &talk.sent[sent..]);
    let reply = talk.sent.last().expect("the answer");
    assert_eq!((&reply["id"], reply["error"]["code"].as_i64()), (&json!(70), Some(-32800)), "{reply}");
    // A request that is unknown is let go of, as it was.
    withdraws(&mut talk, 99);
    assert_eq!(talk.sent.len(), sent + 1);
}

#[test]
fn a_card_that_the_agent_takes_back_says_that_the_answer_was_not_sent() {
    let mut talk = at_work(chatty());
    talk.hears(async_form(70));
    let (ask, _) = capsule_of(&talk.heard()).expect("a capsule");
    talk.says(chat::Input::OpenLater { ask });
    talk.heard();
    withdraws(&mut talk, 70);
    let told = talk.heard();
    assert!(talk.asks_is_empty(), "{told:?}");
    assert!(told.contains(&chat::Event::Answered { id: ask, label: None, ok: false }), "the card is gone: {told:?}");
    let notes: Vec<&str> = told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: false } => Some(text.as_str()), _ => None }).collect();
    assert_eq!(notes.len(), 1, "one line says it: {told:?}");
    assert!(notes[0].contains("no longer waits") && notes[0].contains("not sent"), "{notes:?}");
    let reply = talk.sent.last().expect("the answer");
    assert_eq!((&reply["id"], reply["error"]["code"].as_i64()), (&json!(70), Some(-32800)), "{reply}");
}

#[test]
fn the_capsule_goes_with_the_end_of_the_turn_and_never_stands_for_an_ask() {
    let mut log = chat::ChatLog::default();
    log.apply(chat::Event::Later { id: 5, count: 2, title: "Which environment?".into() });
    log.apply(chat::Event::Later { id: 5, count: 3, title: "Which environment?".into() });
    assert_eq!(log.later.len(), 1, "told again, it is the same capsule");
    assert_eq!(log.later[0].1, 3);
    assert!(log.asked().is_none(), "a capsule is no ask that waits");
    log.apply(chat::Event::Later { id: 6, count: 1, title: String::new() });
    log.apply(chat::Event::LaterGone { id: 5 });
    assert_eq!(log.later.iter().map(|(id, ..)| *id).collect::<Vec<_>>(), vec![6]);
    log.apply(chat::Event::Done { how: chat::How::Fine, words: String::new(), secs: 4 });
    assert!(log.later.is_empty(), "the turn ended: the bridge takes its questions back");
}
