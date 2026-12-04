//! Gemini CLI tells a change of its mode as a message of its own: right after `session/set_mode` it sends ONE `agent_message_chunk` whose whole text is `[MODE_UPDATE] plan`, and when it switches itself (a person allowed
//! a write for the session) `[MODE_UPDATE] autoEdit`, and no `current_mode_update` comes with either (SEEN on 0.68.0 in the cells X3 and X4 of 2026-12-06: a run read `Executing step 1: [MODE_UPDATE] autoEdit Step 1
//! complete` as one line of the agent's words). Its card names the mode where the whole trimmed text is the token and a name (`mode_said_in_words`), and the engine takes such a chunk out of the words and says the mode
//! where `current_mode_update` says it. A chunk that only holds the token among other words stays as it is, and so does the same text of every other agent.
//!
//! The lines are the stand-in's own, made from the text that the real run showed; no agent runs here.

use super::dialect_helpers::{ends_turn, say, setting, thread_of};
use super::gemini_dialect::{hello, session};
use super::*;
use crate::vendors::VendorId;

/// A Thread that is up with Gemini's answers (its four modes, `default` the one in use, and its models); `vendor` is the card the Thread was started for.
fn up_as(vendor: VendorId) -> Talk {
    let mut talk = Talk::new(thread_of(vendor));
    talk.ev(Ev::Start);
    talk.hears(hello(1));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": session()}));
    talk.heard();
    talk
}

/// A Thread of an agent that says nothing of who it is (as every stand-in of these tests), started for the card of `vendor`, with the same four modes.
fn stand_in_as(vendor: VendorId) -> Talk {
    let mut talk = Talk::new(thread_of(vendor));
    up_with(&mut talk, json!({}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": session()}));
    talk.heard();
    talk
}

/// The mode that the Thread was told last among `told`, none where it was told no settings.
fn mode_told(told: &[chat::Event]) -> Option<String> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Settings { items } => Some(setting(items, "mode").current.clone()),
        _ => None,
    })
}

/// What the agent was told to have said, as the Thread drew it: the pieces of its words one after the other.
fn words_of(told: &[chat::Event]) -> String {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Said { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_whole_message_that_is_the_token_and_a_mode_is_the_mode_as_current_mode_update_says_it_and_no_words_of_the_agent() {
    let (mut in_words, mut as_update) = (up_as(VendorId::Gemini), up_as(VendorId::Gemini));
    in_words.update(said("[MODE_UPDATE] plan"));
    as_update.update(json!({"sessionUpdate": "current_mode_update", "currentModeId": "plan"}));
    let (by_words, by_update) = (in_words.heard(), as_update.heard());
    assert_eq!(mode_told(&by_words).as_deref(), Some("plan"), "{by_words:?}");
    // The window is told what it is told for `current_mode_update`, and no row of words is made of the chunk.
    assert_eq!(by_words, by_update);
    assert!(words_of(&by_words).is_empty() && !by_words.iter().any(|event| matches!(event, chat::Event::Said { .. })), "{by_words:?}");
}

#[test]
fn the_mode_that_a_person_chose_is_said_by_the_agent_in_words_and_the_hold_of_the_choice_is_over() {
    let mut talk = up_as(VendorId::Gemini);
    talk.says(chat::Input::Set { id: "mode".into(), value: "plan".into() });
    let ask = talk.sent.last().cloned().expect("a request");
    assert_eq!((&ask["method"], &ask["params"]["modeId"]), (&json!("session/set_mode"), &json!("plan")), "{ask}");
    // The chip shows the choice at once; the agent answers with nothing and says the mode in words, as the real Gemini does.
    assert_eq!(mode_told(&talk.heard()).as_deref(), Some("plan"));
    talk.hears(json!({"jsonrpc": "2.0", "id": ask["id"].clone(), "result": {}}));
    talk.update(said("[MODE_UPDATE] plan"));
    let told = talk.heard();
    assert!(words_of(&told).is_empty(), "{told:?}");
    // A switch of its own comes the same way, and the chip follows it.
    talk.update(said("[MODE_UPDATE] autoEdit"));
    let told = talk.heard();
    assert_eq!(mode_told(&told).as_deref(), Some("autoEdit"), "{told:?}");
    assert!(words_of(&told).is_empty(), "{told:?}");
}

#[test]
fn a_notice_in_the_middle_of_a_turn_is_left_out_of_the_line_it_stood_in_and_the_words_around_it_are_kept() {
    let mut talk = up_as(VendorId::Gemini);
    say(&mut talk, "write the file");
    talk.heard();
    talk.update(said("Executing step 1: "));
    talk.update(said("[MODE_UPDATE] autoEdit"));
    talk.update(said("Step 1 complete"));
    ends_turn(&mut talk, "end_turn");
    let told = talk.heard();
    let words = words_of(&told);
    assert!(words.starts_with("Executing step 1:") && words.ends_with("Step 1 complete") && !words.contains("MODE_UPDATE"), "{words:?}");
    assert_eq!(mode_told(&told).as_deref(), Some("autoEdit"), "{told:?}");
}

#[test]
fn the_text_that_is_the_token_and_a_name_is_taken_with_the_spaces_around_it_and_a_name_that_the_modes_do_not_list_is_left_out_and_sets_nothing() {
    let mut talk = up_as(VendorId::Gemini);
    talk.update(said("\n [MODE_UPDATE]   yolo \n"));
    let told = talk.heard();
    assert_eq!(mode_told(&told).as_deref(), Some("yolo"), "{told:?}");
    assert!(words_of(&told).is_empty(), "{told:?}");
    // Not a mode of this agent: no words of its own either, and the chip stays where it was.
    talk.update(said("[MODE_UPDATE] turbo"));
    let told = talk.heard();
    assert!(words_of(&told).is_empty() && mode_told(&told).is_none(), "{told:?}");
}

#[test]
fn words_that_only_hold_the_token_among_others_stay_the_agents_words_and_set_no_mode() {
    for words in [
        "I switched modes: [MODE_UPDATE] plan",
        "[MODE_UPDATE] plan and then the rest",
        "[MODE_UPDATE] plan\nPlan drafted.",
        "[MODE_UPDATE]",
        "[MODE_UPDATE]plan",
        "[mode_update] plan",
        "the token is [MODE_UPDATE] NAME",
    ] {
        let mut talk = up_as(VendorId::Gemini);
        talk.update(said(words));
        let told = talk.heard();
        assert_eq!(words_of(&told), words, "{words:?} stays as the agent said it");
        assert!(mode_told(&told).is_none(), "{words:?} sets no mode: {told:?}");
    }
}

#[test]
fn the_same_text_of_another_agent_stays_its_words_because_the_card_that_names_it_is_gemini_cli_only() {
    for vendor in VendorId::ALL {
        let said_so = vendor.spec().acp_quirks.mode_said_in_words("[MODE_UPDATE] plan");
        assert_eq!(said_so.is_some(), vendor == VendorId::Gemini, "{}: {said_so:?}", vendor.spec().key);
    }
    // And a Thread that was started for another card draws the text, with the mode where it was.
    for vendor in [VendorId::Grok, VendorId::Droid, VendorId::Devin, VendorId::Hermes, VendorId::OpenCode] {
        let mut talk = stand_in_as(vendor);
        talk.update(said("[MODE_UPDATE] plan"));
        let told = talk.heard();
        assert_eq!(words_of(&told), "[MODE_UPDATE] plan", "{}", vendor.spec().key);
        assert!(mode_told(&told).is_none(), "{}: {told:?}", vendor.spec().key);
    }
}

#[test]
fn a_name_longer_than_any_mode_is_words() {
    let card = VendorId::Gemini.spec().acp_quirks;
    assert_eq!(card.mode_said_in_words("[MODE_UPDATE] plan").as_deref(), Some("plan"));
    let long = format!("[MODE_UPDATE] {}", "a".repeat(200));
    assert_eq!(card.mode_said_in_words(&long), None);
}
