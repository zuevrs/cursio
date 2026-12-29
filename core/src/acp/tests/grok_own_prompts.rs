//! Grok tells its OWN prompts in the voice of the person. A live run of 2026-12-06 (a private home and the local router): `/goal say hello once` made Grok stream a `user_message_chunk` of 15,070 characters, no
//! `messageId`, `_meta {modelId, promptIndex 0}`, that is the prompt of its plan writer («You are the Goal Plan Writer for the xAI Grok Build harness ... The user never sees it»), followed by about 1,170 thoughts, two
//! calls and a message `Done` of that sub-run in the same session; and `/loop 1m say ok` made every fire arrive with NO `session/prompt` open, as a `user_message_chunk` that begins
//! `<system-reminder>`, `Scheduled task ID (every 1 minute). Earlier iterations, if any, appear above.`, `Run the task below. End with a` (609 and 801 characters). The Thread drew both as the person's message.
//!
//! Its card says that, in a live session, the person's words are only what this window sent; any other chunk draws no row, and a fire of a scheduled task is one quiet note. The thoughts and the `Done` of the
//! plan writer cannot be told apart from the turn's own by an id and are left as they come. A replay is history and is untouched, and so is every other agent.
//!
//! The two chunks are the real ones CUT: what was kept of each is its beginning and the one sentence that the study's notes quoted, with a marker where the rest was (ASSUMED: the words between them, which the
//! notes did not keep). No Grok runs here.

use super::dialect_helpers::{ends_turn, say, thread_of};
use super::grok_dialect::{hello, session};
use super::*;
use crate::vendors::VendorId;
use crate::vendors::cursor::kind::{ProgramKind, forced};

/// The internal prompt of `/goal` as the live run told it, cut: its beginning, the sentence that says nobody sees it, and a marker for the other 14,700 characters. ASSUMED: the words between the two.
fn plan_writer() -> String {
    let start = "You are the Goal Plan Writer for the xAI Grok Build harness. Turn the goal that follows into a short plan of steps that the harness carries out one after the other, and write nothing else. ";
    let middle = "Each step is one line, in the order it is done, and says what is checked at its end. ";
    format!("{start}{middle}The user never sees it. [cut: 15,070 characters in all]")
}

/// The first fire of `/loop 1m say ok`, cut where the live note cut it: `ID` is what the study's note wrote in place of the task's id.
const FIRE: &str = "<system-reminder>\nScheduled task ID (every 1 minute). Earlier iterations, if any, appear above.\nRun the task below. End with a [cut: 609 characters in all]";

/// A later fire of the same task, which says more of what happened before (801 characters in the live run), cut the same way.
const LATER_FIRE: &str = "<system-reminder>\nScheduled task ID (every 1 minute). Earlier iterations, if any, appear above.\nRun the task below. End with a [cut: 801 characters in all]";

/// A Thread of Grok that is up and idle.
fn up_grok() -> Talk {
    let mut talk = Talk::new(thread_of(VendorId::Grok));
    talk.ev(Ev::Start);
    talk.hears(hello(1));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": session()}));
    talk.heard();
    talk
}

/// A Thread of Cursor Agent that is up and idle. Which program it runs is what the test says (`forced`): no real agent runs.
fn up_cursor() -> Talk {
    let mut talk = Talk::new(thread_of(VendorId::Cursor));
    up_with(&mut talk, json!({}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    talk
}

/// A chunk of Grok's own prompt as the live run told it: no `messageId`, and the model and the index of the prompt in `_meta`.
fn own_prompt(text: &str) -> Value {
    json!({"sessionUpdate": "user_message_chunk", "content": {"type": "text", "text": text}, "_meta": {"modelId": "stand-in-model", "promptIndex": 0}})
}

fn thought(text: &str) -> Value {
    json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": text}})
}

/// The words of the messages of the person that a window was told of.
fn people_in(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::User { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// The quiet notes that a window was told of.
fn notes_in(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad: false } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// The words of the agent that a window was told of, the pieces one after the other.
fn words_in(told: &[chat::Event]) -> String {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Said { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_prompt_of_the_plan_writer_that_grok_tells_in_a_turn_is_no_message_of_the_person() {
    let mut talk = up_grok();
    say(&mut talk, "/goal say hello once");
    assert_eq!(people_in(&talk.heard()), ["/goal say hello once"], "the person's own line is the one message");
    talk.update(own_prompt(&plan_writer()));
    talk.update(thought("Planning the goal"));
    talk.update(said("Done"));
    ends_turn(&mut talk, "end_turn");
    let told = talk.heard();
    assert!(people_in(&told).is_empty(), "the plan writer's prompt draws no message: {told:?}");
    assert!(notes_in(&told).is_empty(), "and no note: it is no fire of a task: {told:?}");
    // The thoughts and the `Done` of the plan writer cannot be told apart by an id: they stay where they came.
    assert!(told.iter().any(|event| matches!(event, chat::Event::Thought { .. })), "{told:?}");
    assert_eq!(words_in(&told), "Done");
}

#[test]
fn each_fire_of_a_scheduled_task_that_comes_with_no_turn_open_is_one_quiet_note_and_no_message_of_the_person() {
    let mut talk = up_grok();
    talk.update(own_prompt(FIRE));
    talk.update(thought("Running the task"));
    talk.update(said("ok"));
    let told = talk.heard();
    assert_eq!(notes_in(&told), ["Scheduled task ran (every 1 minute)"], "{told:?}");
    assert!(people_in(&told).is_empty(), "{told:?}");
    assert_eq!(words_in(&told), "ok", "what the task said is the agent's words, as it was");
    // The next fire is its own note, in the same words, and the first is not told again.
    talk.update(own_prompt(LATER_FIRE));
    talk.update(said("ok"));
    let later = talk.heard();
    assert_eq!(notes_in(&later), ["Scheduled task ran (every 1 minute)"], "{later:?}");
    assert!(people_in(&later).is_empty(), "{later:?}");
}

#[test]
fn a_chunk_that_is_what_the_window_sent_stays_a_message_and_so_does_a_long_one_that_was_cut_for_the_row() {
    let mut talk = up_grok();
    say(&mut talk, "hello there");
    talk.heard();
    talk.update(json!({"sessionUpdate": "user_message_chunk", "messageId": "m1", "content": {"type": "text", "text": "hello there"}}));
    talk.update(said("hi"));
    let told = talk.heard();
    assert_eq!(people_in(&told), ["hello there"], "{told:?}");
    ends_turn(&mut talk, "end_turn");
    talk.heard();
    // A message longer than a row keeps is told again cut, with an ellipsis at its end, and is still what was sent.
    let long = "word ".repeat(1500);
    say(&mut talk, &long);
    talk.heard();
    talk.update(json!({"sessionUpdate": "user_message_chunk", "messageId": "m2", "content": {"type": "text", "text": long}}));
    talk.update(said("noted"));
    let told = talk.heard();
    let people = people_in(&told);
    assert_eq!(people.len(), 1, "{told:?}");
    assert!(people[0].starts_with("word word word") && people[0].ends_with('\u{2026}'), "{}", people[0].chars().rev().take(20).collect::<String>());
}

#[test]
fn another_chunk_while_a_message_of_the_person_is_at_work_is_not_it_even_when_it_is_short() {
    let mut talk = up_grok();
    say(&mut talk, "run the task");
    talk.heard();
    talk.update(own_prompt("Summarise what the helper found."));
    talk.update(said("ok"));
    let told = talk.heard();
    assert!(people_in(&told).is_empty() && notes_in(&told).is_empty(), "{told:?}");
}

#[test]
fn a_reminder_that_names_no_scheduled_task_draws_nothing_at_all() {
    let mut talk = up_grok();
    talk.update(own_prompt("<system-reminder>\nThe plan file changed on disk.\n</system-reminder>"));
    talk.update(said("ok"));
    let told = talk.heard();
    assert!(people_in(&told).is_empty() && notes_in(&told).is_empty(), "{told:?}");
}

#[test]
fn what_is_told_again_from_a_saved_session_is_history_and_is_drawn_as_it_was() {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..thread_of(VendorId::Grok) });
    up_with(&mut talk, json!({"loadSession": true}));
    in_session(&mut talk, "sess-9", user_said("m0", "fix the parser"));
    in_session(&mut talk, "sess-9", said("Looking at it."));
    in_session(&mut talk, "sess-9", own_prompt(&plan_writer()));
    in_session(&mut talk, "sess-9", said("Done"));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    let told = talk.heard();
    let people = people_in(&told);
    assert_eq!(people.len(), 2, "both are told, as a replay always told them: {told:?}");
    assert_eq!(people[0], "fix the parser");
    assert!(people[1].starts_with("You are the Goal Plan Writer"), "{}", people[1]);
}

#[test]
fn another_agents_words_in_the_voice_of_the_person_are_drawn_as_they_were() {
    for vendor in [VendorId::Droid, VendorId::Devin, VendorId::Hermes] {
        let mut talk = Talk::new(thread_of(vendor));
        up_with(&mut talk, json!({}));
        talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
        talk.heard();
        talk.update(own_prompt(FIRE));
        talk.update(said("ok"));
        let told = talk.heard();
        assert_eq!(people_in(&told), [FIRE], "{}: {told:?}", vendor.spec().key);
        assert!(notes_in(&told).is_empty(), "{}: {told:?}", vendor.spec().key);
    }
}

#[test]
fn a_fire_of_a_scheduled_task_under_cursor_agents_updated_program_is_one_quiet_note_as_under_grok() {
    let _is = forced(ProgramKind::Unified);
    let mut talk = up_cursor();
    talk.update(own_prompt(FIRE));
    talk.update(said("ok"));
    let told = talk.heard();
    assert_eq!(notes_in(&told), ["Scheduled task ran (every 1 minute)"], "{told:?}");
    assert!(people_in(&told).is_empty(), "{told:?}");
    // The next fire is its own note, in the same words, and the first is not told again.
    talk.update(own_prompt(LATER_FIRE));
    talk.update(said("ok"));
    let later = talk.heard();
    assert_eq!(notes_in(&later), ["Scheduled task ran (every 1 minute)"], "{later:?}");
    assert!(people_in(&later).is_empty(), "{later:?}");
}

#[test]
fn where_the_program_of_cursor_agent_is_its_own_older_one_or_not_known_the_same_words_are_drawn_as_they_were() {
    for kind in [ProgramKind::Legacy, ProgramKind::Unknown] {
        let _is = forced(kind);
        let mut talk = up_cursor();
        talk.update(own_prompt(FIRE));
        talk.update(said("ok"));
        let told = talk.heard();
        assert_eq!(people_in(&told), [FIRE], "{kind:?}: {told:?}");
        assert!(notes_in(&told).is_empty(), "{kind:?}: {told:?}");
    }
}

#[test]
fn the_card_that_names_a_fire_reads_the_lines_of_a_scheduled_task_and_no_other_text() {
    let grok = VendorId::Grok.spec().acp_quirks;
    let cursor = VendorId::Cursor.spec().acp_quirks;
    assert!(grok.live_user_words_are_ours_only());
    // Cursor Agent's card reads the same lines with the same function where its program is the unified one, which is Grok's own.
    let unified = forced(ProgramKind::Unified);
    assert!(cursor.live_user_words_are_ours_only());
    for (text, note) in [
        (FIRE, Some("Scheduled task ran (every 1 minute)")),
        (LATER_FIRE, Some("Scheduled task ran (every 1 minute)")),
        ("  <system-reminder>\n  Scheduled task abc123 (every 5 minutes). Earlier iterations appear above.", Some("Scheduled task ran (every 5 minutes)")),
        // The agent's words for how often are repeated as it said them, and only when they are a few plain words.
        ("<system-reminder>\nScheduled task ID (every weekday at 9am).", Some("Scheduled task ran (every weekday at 9am)")),
        ("<system-reminder>\nScheduled task ID (every <b>1</b> minute).", Some("Scheduled task ran")),
        ("<system-reminder>\nScheduled task ID runs now.", Some("Scheduled task ran")),
        // Not a fire: no reminder, a reminder about something else, the words said in the middle of a text.
        ("Scheduled task ID (every 1 minute).", None),
        ("<system-reminder>\nThe plan file changed.", None),
        ("note: <system-reminder>\nScheduled task ID (every 1 minute).", None),
        ("", None),
    ] {
        assert_eq!(grok.scheduled_task_note(text).as_deref(), note, "{text:?}");
        assert_eq!(cursor.scheduled_task_note(text).as_deref(), note, "cursor: {text:?}");
    }
    drop(unified);
    // Mended to the new fact: the flag was Grok's alone, and it is Cursor Agent's too where its program is the unified one (above). Where no program is known, which is read as Cursor Agent's own older one,
    // no other card asks for it and none words a fire.
    for vendor in VendorId::ALL {
        let card = vendor.spec().acp_quirks;
        assert_eq!(card.live_user_words_are_ours_only(), vendor == VendorId::Grok, "{}", vendor.spec().key);
        assert_eq!(card.scheduled_task_note(FIRE).is_some(), vendor == VendorId::Grok, "{}", vendor.spec().key);
    }
}
