//! `Ask to stop` and `Ask to steer` on a helper of Claude Code, Codex, dsh or Cursor Agent, which have no stop or steer of one helper to press (the card of each says which asks it has a tool for): the panel puts a sentence that names the helper to the agent that holds it, the way a
//! message typed while a turn works goes (`Input::Say`, and `Input::SendNow` where the agent takes a message into the turn). The sentence and the inputs are `plan::ask_words` and `plan::ask_inputs`, which the panel
//! uses too, so that these tests drive the one path and not a copy of it. Stand-in agents only, never a real one.

use super::*;
use crate::acp::plan::{ask_inputs, ask_words, Ask};

const CHILD: &str = "s1:subagent:019a1b2c-7d3e";
/// What the agent calls that helper: its thread, without the session in front of it that the card's id has.
const THREAD: &str = "019a1b2c-7d3e";

fn codex_command() -> Vec<String> {
    vec!["npx".into(), "-y".into(), "@agentclientprotocol/codex-acp".into()]
}

fn claude_command() -> Vec<String> {
    vec!["npx".into(), "-y".into(), "@agentclientprotocol/claude-agent-acp".into()]
}

/// A Thread whose agent is at work on a prompt (the turn is id 3), with a helper at work in it. `top_meta` is the `_meta` at the top of the agent's `initialize` answer, where Claude Code's adapter says that it
/// takes a message into a turn.
fn at_work(command: Vec<String>, top_meta: Option<Value>) -> Talk {
    let mut talk = Talk::new(Options { command, prompt: Some("look at the tests with a helper".into()), ..chatty() });
    talk.ev(Ev::Start);
    let mut result = json!({
        "protocolVersion": 1,
        "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
        "agentCapabilities": {},
        "authMethods": [],
    });
    if let Some(meta) = top_meta {
        result["_meta"] = meta;
    }
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": result}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    assert_eq!(prompts_sent(&talk), ["look at the tests with a helper"]);
    talk.update(json!({"sessionUpdate": "subagent_update", "sessionId": CHILD, "capabilities": {}, "title": "hubble", "description": "explorer"}));
    talk.update(json!({"sessionUpdate": "subagent_update", "sessionId": CHILD, "state": {"state": "running"}}));
    talk.heard();
    talk
}

/// The inputs of an ask are given to the Thread one after the other, as the window gives them.
fn ask(talk: &mut Talk, ask: Ask, steer_at: Option<usize>) -> String {
    let words = ask_words(ask, "hubble", CHILD);
    for input in ask_inputs(&words, steer_at) {
        talk.says(input);
    }
    words
}

fn sent_of(talk: &Talk, method: &str) -> Vec<Value> {
    talk.sent.iter().filter(|line| line["method"] == method).cloned().collect()
}

#[test]
fn the_sentence_of_each_ask_names_the_helper_by_its_title_and_its_id_in_one_line() {
    for ask in [Ask::Stop, Ask::Steer] {
        let words = ask_words(ask, "hubble", CHILD);
        assert!(words.contains("\"hubble\"") && words.contains(THREAD), "the helper is named by both: {words:?}");
        assert!(words.to_lowercase().contains("subagent"), "in the Thread's own word for a helper: {words:?}");
        assert!(!words.contains('\n') && !words.contains('{'), "{words:?}");
    }
    assert!(ask_words(Ask::Stop, "hubble", CHILD).starts_with("Please stop"));
    assert!(ask_words(Ask::Steer, "hubble", CHILD).ends_with(": "), "a steer ends where the person goes on");
}

#[test]
fn a_codex_helper_is_named_by_its_thread_alone_and_any_other_id_is_whole() {
    // The card of a Codex helper is `SESSION:subagent:THREAD`; its agent knows the thread, and two long ids in a sentence are no help to anyone.
    for ask in [Ask::Stop, Ask::Steer] {
        let words = ask_words(ask, "hubble", CHILD);
        assert!(words.contains(&format!("({THREAD})")) && !words.contains("s1:") && !words.contains("subagent:"), "{words:?}");
    }
    assert!(ask_words(Ask::Stop, "Write the tests", "toolu_01AbCdEf").contains("(toolu_01AbCdEf)"), "a Claude Code helper's id is its call's, whole");
    assert!(ask_words(Ask::Stop, "x", "s1:subagent:").contains("(s1:subagent:)"), "an id with nothing after the mark is whole, not empty");
}

#[test]
fn a_title_that_runs_over_lines_or_is_very_long_is_still_one_short_line() {
    let long = format!("explore\nthe tests\r\n{}", "x".repeat(500));
    for ask in [Ask::Stop, Ask::Steer] {
        let words = ask_words(ask, &long, CHILD);
        assert!(!words.contains('\n') && !words.contains('\r'), "{words:?}");
        assert!(words.chars().count() < 260, "a sentence, not what the title was: {} letters", words.chars().count());
        assert!(words.contains(THREAD), "the id is whole whatever the title was: {words:?}");
    }
    assert!(ask_words(Ask::Stop, "explore\nthe tests", CHILD).contains("\"explore the tests\""));
}

#[test]
fn the_sentences_are_said_in_russian_when_the_window_speaks_it() {
    let english = [ask_words(Ask::Stop, "hubble", CHILD), ask_words(Ask::Steer, "hubble", CHILD)];
    let _speaking = crate::i18n::forced::speak(crate::i18n::Lang::Ru);
    for (ask, before) in [(Ask::Stop, &english[0]), (Ask::Steer, &english[1])] {
        let words = ask_words(ask, "hubble", CHILD);
        assert_ne!(&words, before, "there is a Russian row for it");
        assert!(words.contains("hubble") && words.contains(THREAD) && !words.contains('{'), "{words:?}");
        assert!(words.chars().any(|letter| ('\u{430}'..='\u{44f}').contains(&letter)), "it is in Russian: {words:?}");
    }
}

#[test]
fn an_ask_to_stop_is_taken_into_the_turn_of_a_codex_thread_as_a_steer_and_nothing_is_cancelled() {
    let mut talk = at_work(codex_command(), None);
    let words = ask(&mut talk, Ask::Stop, Some(0));
    let steers = sent_of(&talk, "turn/steer");
    assert_eq!(steers.len(), 1, "{:?}", talk.sent_methods());
    let sent = steers[0]["params"]["input"][0]["text"].as_str().unwrap_or_default();
    assert_eq!(sent, words, "the agent is given the sentence, whole");
    assert_eq!(steers[0]["params"]["threadId"], "s1");
    assert_eq!(cancels(&talk), 0, "the turn and its helpers are not stopped for it");
    assert_eq!(prompts_sent(&talk), ["look at the tests with a helper"], "no turn of its own is begun for it");
    assert!(talk.engine.waiting().is_empty(), "it left the queue as the agent has it");
}

#[test]
fn an_ask_to_stop_is_taken_into_the_turn_of_a_claude_code_thread_by_its_steering_request() {
    let mut talk = at_work(claude_command(), Some(json!({"steering": {"supported": true}})));
    let words = ask(&mut talk, Ask::Stop, Some(0));
    let steers = sent_of(&talk, "_session/steering");
    assert_eq!(steers.len(), 1, "{:?}", talk.sent_methods());
    assert_eq!(steers[0]["params"]["prompt"][0]["text"].as_str().unwrap_or_default(), words);
    assert_eq!(cancels(&talk), 0);
    assert_eq!(prompts_sent(&talk), ["look at the tests with a helper"]);
}

#[test]
fn what_the_person_finishes_after_an_ask_to_steer_goes_as_the_message_that_is_typed_goes() {
    // The panel puts the start of the sentence in the field. What the person sends is a message with those words and theirs, by the one way that a typed message takes.
    let mut talk = at_work(codex_command(), None);
    let start = ask_words(Ask::Steer, "hubble", CHILD);
    let typed = format!("{start}look only at the parser");
    talk.says(chat::Input::Say { text: typed.clone(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 0, text: typed.clone() });
    let steers = sent_of(&talk, "turn/steer");
    assert_eq!(steers.len(), 1, "{:?}", talk.sent_methods());
    assert_eq!(steers[0]["params"]["input"][0]["text"].as_str().unwrap_or_default(), typed);
    assert_eq!(cancels(&talk), 0);
}

#[test]
fn an_ask_is_the_same_two_inputs_as_a_typed_message_and_a_thread_that_cannot_steer_only_queues_it() {
    let words = ask_words(Ask::Stop, "hubble", CHILD);
    let both = ask_inputs(&words, Some(0));
    assert!(matches!(both.as_slice(), [chat::Input::Say { text, files }, chat::Input::SendNow { at: 0, text: again }] if *text == words && files.is_empty() && *again == words), "{both:?}");
    let alone = ask_inputs(&words, None);
    assert!(matches!(alone.as_slice(), [chat::Input::Say { .. }]), "no second way is made up for an agent that has no steering: {alone:?}");

    // A Claude Code Thread that did not say it takes a message into a turn: the sentence waits among the messages and is sent when the turn ends. The panel does not offer the ask there.
    let mut plain = at_work(claude_command(), None);
    ask(&mut plain, Ask::Stop, None);
    assert_eq!(plain.engine.waiting(), [words.as_str()], "it waits as a typed message does");
    assert_eq!(cancels(&plain), 0);
    assert!(sent_of(&plain, "_session/steering").is_empty() && sent_of(&plain, "turn/steer").is_empty());
}

#[test]
fn the_cards_say_which_agents_are_asked_in_words_about_a_helper_and_no_other_agent_is_offered_an_ask() {
    use crate::vendors::{HelperAsks, VendorId};
    let with_asks = [VendorId::Claude, VendorId::Codex, VendorId::Dsh, VendorId::Cursor];
    for id in VendorId::ALL {
        let said = id.spec().acp_quirks.helper_asks();
        if with_asks.contains(&id) {
            assert_eq!(said, HelperAsks::BOTH, "{}: its model has a tool of its own to end a helper and to send it a word", id.spec().key);
        } else {
            // omp has a stop and a steer of its own (its bridge), and an agent with no tool for it would only answer that it cannot: it is offered no ask.
            assert_eq!(said, HelperAsks::NONE, "{}: no ask without a card that says it", id.spec().key);
        }
    }
    assert!(!HelperAsks::NONE.any() && HelperAsks::BOTH.any() && HelperAsks { stop: false, steer: true }.any());
}

#[test]
fn the_asks_that_a_panel_offers_are_the_cards_less_the_stop_that_the_window_has_and_only_where_a_message_reaches_the_agent() {
    use crate::acp::plan::asks_offered;
    use crate::vendors::HelperAsks;
    let (stop, steer) = (HelperAsks { stop: true, steer: false }, HelperAsks { stop: false, steer: true });
    // (what the card allows, a Stop of the window's own, a turn at work, a message goes into the turn) and the asks that are offered.
    let table: [(HelperAsks, bool, bool, bool, Option<HelperAsks>); 12] = [
        (HelperAsks::BOTH, false, true, true, Some(HelperAsks::BOTH)),
        (HelperAsks::BOTH, true, true, true, Some(steer)),
        (HelperAsks::BOTH, false, true, false, None),
        (HelperAsks::BOTH, true, true, false, None),
        // Not at work: the message is a turn of its own, whether the agent takes one into a turn or not (a helper may go on after the turn that began it).
        (HelperAsks::BOTH, false, false, false, Some(HelperAsks::BOTH)),
        (HelperAsks::BOTH, true, false, false, Some(steer)),
        (stop, false, false, false, Some(stop)),
        // The one ask that a card has is the one that a Stop of the window's takes: nothing is left.
        (stop, true, false, false, None),
        (steer, true, true, true, Some(steer)),
        (HelperAsks::NONE, false, false, true, None),
        (HelperAsks::NONE, true, true, true, None),
        (HelperAsks::NONE, false, true, false, None),
    ];
    for (card, real_stop, working, may_steer, offered) in table {
        assert_eq!(asks_offered(card, real_stop, working, may_steer), offered, "card {card:?}, Stop of its own {real_stop}, at work {working}, takes a message in {may_steer}");
    }
}

#[test]
fn an_ask_to_an_agent_that_is_not_at_work_is_a_turn_of_its_own_and_nothing_is_cancelled() {
    // A Codex helper may be at work when the turn that began it is over: the person asks for it to stop, and the agent is given the sentence as a message of its own.
    let mut talk = at_work(codex_command(), None);
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    talk.heard();
    let words = ask(&mut talk, Ask::Stop, None);
    assert_eq!(prompts_sent(&talk).last().map(String::as_str), Some(words.as_str()), "{:?}", prompts_sent(&talk));
    assert_eq!(cancels(&talk), 0);
    assert!(sent_of(&talk, "turn/steer").is_empty(), "there is no turn to steer");
}
