//! The wakeups of a loop that the agent keeps itself: Hermes Agent's `/loop` and Grok's. A wakeup comes with NO `session/prompt` open (T26 of the real wires, Hermes 0.23.6 and Grok
//! 1.0.89): a title, thoughts, the model's words and a `usage_update`. Until the cards said that these two begin turns of their own, the Thread drew them as plain text: no Working, no
//! Stop, the tab renamed `[/loop wakeup #1, every 1m]`, and the line `LOOP_COMPLETE` that Hermes' model is told to end every wakeup with shown as the person's text. The frames below are
//! typed from what the wires said; no real agent runs here.

use super::dialect_helpers::{say, thread_of};
use super::*;
use crate::vendors::VendorId;

fn hello(name: &str, version: &str) -> Value {
    json!({
        "protocolVersion": 1,
        "agentCapabilities": {"promptCapabilities": {"image": true, "embeddedContext": true}, "loadSession": true},
        "agentInfo": {"name": name, "version": version},
        "authMethods": [],
    })
}

/// A Thread of the agent of `vendor` that is up in its session and has nothing to do.
fn at_rest(vendor: VendorId, name: &str, version: &str) -> Talk {
    let mut talk = Talk::new(thread_of(vendor));
    talk.ev(Ev::Start);
    assert_eq!(talk.sent[0]["method"], "initialize");
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": hello(name, version)}));
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    talk
}

fn hermes() -> Talk {
    at_rest(VendorId::Hermes, "hermes-agent", "0.23.6")
}

fn title(text: &str) -> Value {
    json!({"sessionUpdate": "session_info_update", "title": text})
}

fn thought(text: &str) -> Value {
    json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": text}})
}

fn words(text: &str) -> Value {
    json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}})
}

fn usage() -> Value {
    json!({"sessionUpdate": "usage_update", "used": 9120, "size": 200000})
}

/// Lets `by` pass, and the engine is ticked once.
fn pass(talk: &mut Talk, by: Duration) {
    talk.later(by);
    talk.ev(Ev::Tick);
}

fn started(told: &[chat::Event]) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Started))
}

/// What the Thread said as the agent's words, as the window would join it.
fn said(told: &[chat::Event]) -> String {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Said { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// The names that the agent gave the session, in the order they were told.
fn titles(told: &[chat::Event]) -> Vec<Option<String>> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Titled { title } => Some(title.clone()),
            _ => None,
        })
        .collect()
}

/// The rows that the events make, as a window keeps them.
fn rows_of(told: &[chat::Event]) -> Vec<String> {
    let mut log = chat::ChatLog::default();
    for event in told.iter().cloned() {
        log.apply(event);
    }
    log.describe()
}

/// What a wakeup of Hermes says when it says `pieces` as its words: it begins with a thought, ends with the usage and a quiet, and the Thread's words are what comes back.
fn said_in_a_wakeup(pieces: &[&str]) -> String {
    let mut talk = hermes();
    talk.update(thought("The loop fired."));
    for piece in pieces {
        talk.update(words(piece));
    }
    talk.update(usage());
    pass(&mut talk, Duration::from_secs(2));
    let told = talk.heard();
    assert_eq!(dones(&told).len(), 1, "the wakeup ended: {told:?}");
    said(&told)
}

#[test]
fn a_wakeup_of_the_loop_of_hermes_is_a_turn_with_its_stop_that_keeps_the_tabs_name_and_says_no_loop_word() {
    let mut talk = hermes();
    // The person typed `/loop 1m say ok`: the adapter answered it at once, in its own words, and ended that prompt (SEEN on 0.23.6: 0.04 s).
    say(&mut talk, "/loop 1m say ok");
    let id = last_prompt(&talk);
    talk.update(words("\u{21bb} Loop set (every 1m): say ok\nFirst wakeup fires now, then on the cadence above."));
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
    let told = talk.heard();
    assert_eq!(dones(&told).len(), 1, "the command's own turn ended: {told:?}");
    let mut log = told;

    // The tab has the name that the agent gave the session for the person's work.
    talk.update(title("Set up a loop"));
    log.extend(talk.heard());
    assert_eq!(titles(&log).last().cloned(), Some(Some("Set up a loop".to_string())));

    // Five seconds on, the first wakeup comes with no prompt open. Its first frame is the label that the session is given while it runs.
    pass(&mut talk, Duration::from_secs(5));
    talk.update(title("[/loop wakeup #1, every 1m]"));
    let told = talk.heard();
    assert!(titles(&told).is_empty(), "the tab keeps its name for the label of a wakeup: {told:?}");

    // Then thoughts, which is the beginning of a turn of the agent's own: Working, with the Stop.
    talk.update(thought("The loop fired, the task is to say ok."));
    let told = talk.heard();
    assert!(started(&told), "the wakeup is work, not words from nowhere: {told:?}");
    assert!(talk.engine.in_own_turn());
    log.extend(told);

    // The model's words: `ok`, an account of the loop, and the word that ends it, which the model streams a few letters at a time.
    for piece in ["ok", "\n\nThe loop ran once", " and has", " nothing left.", "\n\n", "LOOP", "_COMPLETE"] {
        talk.update(words(piece));
    }
    talk.update(usage());
    pass(&mut talk, Duration::from_secs(2));
    // The agent then names the work for real.
    talk.update(title("Loop wakeup say ok"));
    let told = talk.heard();
    assert_eq!(dones(&told), [(chat::How::Fine, "done".to_string())], "the wakeup is over a moment after its usage: {told:?}");
    assert_eq!(titles(&told), [Some("Loop wakeup say ok".to_string())], "the title that names the work is the tab's");
    assert!(!talk.engine.in_own_turn());
    log.extend(told);

    let said = said(&log);
    assert!(said.contains("ok\n\nThe loop ran once and has nothing left."), "what the model said stays: {said:?}");
    assert!(!said.contains("LOOP_COMPLETE") && !said.contains("LOOP"), "no part of the word that ends the loop is the person's text: {said:?}");
    assert!(rows_of(&log).iter().all(|row| !row.contains("LOOP_COMPLETE")), "{:?}", rows_of(&log));
    assert_eq!(prompts_sent(&talk), ["/loop 1m say ok"], "no prompt was sent for a wakeup that nobody typed");
}

#[test]
fn the_word_that_ends_a_loop_goes_whole_in_pieces_or_with_its_line_break_and_stays_beside_other_words() {
    // Whole, as a line of its own, at the end.
    assert_eq!(said_in_a_wakeup(&["ok\n", "LOOP_COMPLETE"]), "ok\n");
    // With its line break, in one piece with what came before it.
    assert_eq!(said_in_a_wakeup(&["ok\n\nLOOP_COMPLETE\n"]), "ok\n\n");
    // In pieces, the break last.
    assert_eq!(said_in_a_wakeup(&["done\n", "LOO", "P_", "COMPLETE", "\n"]), "done\n");
    // With spaces around it.
    assert_eq!(said_in_a_wakeup(&["done\n", "  LOOP_COMPLETE  \n"]), "done\n");
    // As the whole of the words.
    assert_eq!(said_in_a_wakeup(&["LOOP_COMPLETE"]), "");
    // Twice, with a line between: the line stays, the words do not.
    assert_eq!(said_in_a_wakeup(&["a\nLOOP_COMPLETE\nb\nLOOP_COMPLETE\n"]), "a\nb\n");

    // Beside other words in the line, they are the model's own: before, after, with more letters, with a mark, in lower case, or begun and not finished.
    assert_eq!(said_in_a_wakeup(&["The word is ", "LOOP_COMPLETE"]), "The word is LOOP_COMPLETE");
    assert_eq!(said_in_a_wakeup(&["LOOP_COMPLETE and more"]), "LOOP_COMPLETE and more");
    assert_eq!(said_in_a_wakeup(&["LOOP_COMPLETE", "_NOT"]), "LOOP_COMPLETE_NOT");
    assert_eq!(said_in_a_wakeup(&["LOOP_COMPLETE", "!"]), "LOOP_COMPLETE!");
    assert_eq!(said_in_a_wakeup(&["loop_complete\n"]), "loop_complete\n");
    assert_eq!(said_in_a_wakeup(&["LOOP", "S ARE FUN"]), "LOOPS ARE FUN");
    assert_eq!(said_in_a_wakeup(&["ok\n", "LOO"]), "ok\nLOO", "a beginning that never became the word is shown when the turn ends");
}

#[test]
fn what_the_person_asked_in_a_turn_of_their_own_is_the_models_even_when_it_is_the_word_of_the_loop() {
    let mut talk = hermes();
    say(&mut talk, "Spell the word LOOP_COMPLETE for me");
    let id = last_prompt(&talk);
    talk.update(words("LOOP_COMPLETE"));
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
    let told = talk.heard();
    assert_eq!(said(&told), "LOOP_COMPLETE", "the card's word is left out of a wakeup only: {told:?}");
}

#[test]
fn the_label_of_a_wakeup_is_no_name_but_a_title_that_only_mentions_one_is() {
    let mut talk = hermes();
    talk.update(title("[/loop wakeup #12, every 5m]"));
    assert!(titles(&talk.heard()).is_empty(), "any number and cadence in the label are the label");
    talk.update(title("Loop wakeup say ok"));
    assert_eq!(titles(&talk.heard()), [Some("Loop wakeup say ok".to_string())]);
    talk.update(title("Notes on the [/loop wakeup] label"));
    assert_eq!(titles(&talk.heard()), [Some("Notes on the [/loop wakeup] label".to_string())], "only a title that begins with the label is the label");
}

#[test]
fn a_fire_of_the_loop_of_grok_is_a_turn_with_its_stop_that_ends_when_grok_is_quiet() {
    let mut talk = at_rest(VendorId::Grok, "grok", "1.0.89");
    // The frames of a fire (SEEN on 1.0.89, T26): a note of the schedule, the reminder that Grok gives its model, thoughts and words, a piece at a time, with no prompt open.
    talk.update(json!({"sessionUpdate": "scheduled_task_fired", "taskId": "01a248d2-4a25-7e82-a36f-d0844671bc96"}));
    talk.update(json!({
        "sessionUpdate": "user_message_chunk",
        "content": {"type": "text", "text": "<system-reminder>\nScheduled task 01a248d2-4a25-7e82-a36f-d0844671bc96 (every 1 minute). Earlier iterations, if any, appear above.\nRun the task below. End with a short line.\n</system-reminder>\nsay ok"},
    }));
    let mut log = talk.heard();
    assert!(!rows_of(&log).iter().any(|row| row.contains("system-reminder")), "the reminder of the schedule is no message of the person's: {:?}", rows_of(&log));
    for piece in ["Confirm", " to", " user", ":", " scheduled", "."] {
        talk.update(thought(piece));
    }
    log.extend(talk.heard());
    assert!(started(&log), "a fire is work with its Stop: {log:?}");
    assert!(talk.engine.in_own_turn());
    talk.update(words("ok"));
    // Grok says no usage for a fire: the end of it is a quiet.
    pass(&mut talk, Duration::from_secs(6));
    let told = talk.heard();
    assert!(dones(&told).is_empty(), "a model may think for some seconds: {told:?}");
    log.extend(told);
    pass(&mut talk, Duration::from_secs(8));
    let told = talk.heard();
    assert_eq!(dones(&told).len(), 1, "{told:?}");
    log.extend(told);
    assert_eq!(said(&log), "ok");
    assert!(!talk.engine.in_own_turn());
    assert_eq!(prompts_sent(&talk), Vec::<String>::new());
}

#[test]
fn an_agent_whose_card_names_no_own_turns_still_draws_what_comes_with_no_prompt_as_plain_text() {
    // The same frames with Gemini CLI's card, which says nothing of own turns, of a loop's word or of a wakeup's label: nothing of this changed for it.
    let mut talk = at_rest(VendorId::Gemini, "gemini-cli", "0.68.0");
    talk.update(title("[/loop wakeup #1, every 1m]"));
    assert_eq!(titles(&talk.heard()), [Some("[/loop wakeup #1, every 1m]".to_string())], "a title of an agent that has no such label is the tab's name");
    talk.update(thought("The loop fired."));
    talk.update(words("ok\n\nLOOP_COMPLETE"));
    talk.update(usage());
    pass(&mut talk, Duration::from_secs(20));
    let told = talk.heard();
    assert!(!started(&told), "no turn began: {told:?}");
    assert!(dones(&told).is_empty(), "and none ended: {told:?}");
    assert!(!talk.engine.in_own_turn());
    assert_eq!(said(&told), "ok\n\nLOOP_COMPLETE", "the words are as the agent said them");
}
