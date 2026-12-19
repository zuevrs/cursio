//! What tells apart the things that a person looks at while a spoken conversation goes (`call_strip::plan`): the clock, which only says how long the conversation has gone; a microphone that
//! listens; one that gives no sound; and sound that came to no words. And what a first call says, before Start, of the way that it is held in. No window is drawn here.

use super::trouble_tests::{model, snapshot};
use super::*;
use std::collections::BTreeSet;

/// The conversation as it stands in `mode` and `phase`, with `notice` of the talk before.
fn call_in(mode: Mode, phase: Phase, armed: bool, notice: Option<Notice>) -> Model {
    let mut snapshot = snapshot(phase, notice);
    snapshot.mode = mode;
    snapshot.armed = armed;
    snapshot.listening = phase == Phase::Listening;
    model(snapshot)
}

#[test]
fn what_a_person_looks_for_is_said_in_heads_that_are_all_different() {
    let heads = [
        ("held and waiting for the hold", plan(&call_in(Mode::PushToTalk, Phase::Idle, false, None), 780.0).title),
        ("hands-free and not listening", plan(&call_in(Mode::HandsFree, Phase::Idle, false, None), 780.0).title),
        ("listening", plan(&call_in(Mode::HandsFree, Phase::Listening, true, None), 780.0).title),
        ("no sound from the microphone", plan(&call_in(Mode::PushToTalk, Phase::Idle, false, Some(Notice::NoSound)), 780.0).title),
        ("sound too faint", plan(&call_in(Mode::PushToTalk, Phase::Idle, false, Some(Notice::Faint)), 780.0).title),
        ("sound and no words", plan(&call_in(Mode::PushToTalk, Phase::Idle, false, Some(Notice::HeardNothing)), 780.0).title),
        ("hands-free that heard nobody speak", plan(&call_in(Mode::HandsFree, Phase::Idle, false, Some(Notice::Silence)), 780.0).title),
    ];
    let different: BTreeSet<&str> = heads.iter().map(|(_, head)| head.as_str()).collect();
    assert_eq!(different.len(), heads.len(), "two of these say the same words, and a person cannot tell the two apart: {heads:#?}");
}

#[test]
fn a_conversation_that_waits_for_the_hold_says_so_beside_a_clock_that_runs_and_is_not_taken_for_a_microphone_that_is_open() {
    let mut waiting = call_in(Mode::PushToTalk, Phase::Idle, false, None);
    waiting.elapsed = Some(std::time::Duration::from_secs(9));
    let shown = plan(&waiting, 780.0);
    assert!(shown.note.ends_with("0:09"), "the clock runs from the beginning of the conversation, whatever the microphone does: {:?}", shown.note);
    assert_eq!(shown.title, call_panel::main_words(Main::HoldToTalk, Mode::PushToTalk), "and the head says what the held button is for, so that a clock that runs asks nothing of the person");
    assert!(!shown.live && shown.sign != Sign::WaveLive, "nothing is lit that is not listening");
    let listening = plan(&call_in(Mode::HandsFree, Phase::Listening, true, None), 780.0);
    assert!(listening.live && listening.sign == Sign::WaveLive, "a microphone that listens is lit");
}

#[test]
fn a_hands_free_conversation_that_does_not_listen_names_the_button_that_begins_it_and_one_that_is_about_to_says_it_will() {
    let hint = |armed: bool| call_panel::hint_words(&snapshot_of(Mode::HandsFree, armed), "Codex", "", false);
    assert_ne!(hint(false), hint(true), "listening now and not listening are not told in the same words");
    assert!(hint(false).contains(call_panel::main_words(Main::Listen, Mode::HandsFree)), "the way that begins listening is named as the button has it: {:?}", hint(false));
    assert_eq!(call::main_of(&snapshot_of(Mode::HandsFree, false)), Main::Listen, "and it is the main button of that stage");
    assert_ne!(call_panel::stage_word(&snapshot_of(Mode::HandsFree, false)), call_panel::stage_word(&snapshot_of(Mode::HandsFree, true)), "as the head is");
}

fn snapshot_of(mode: Mode, armed: bool) -> Snapshot {
    let mut snapshot = snapshot(Phase::Idle, None);
    snapshot.mode = mode;
    snapshot.armed = armed;
    snapshot
}

fn first_call(hands_free: bool) -> Model {
    Model {
        agent: "Claude Code".into(),
        thread: "ada".into(),
        computer: String::new(),
        key: "\u{2303}\u{2325}V".into(),
        toggles: false,
        what: What::Intro { place: Where::OnThisMac, input: None, language: "Russian".into(), hands_free, lack: None },
        elapsed: None,
    }
}

#[test]
fn a_first_call_tells_the_way_it_is_held_in_and_where_it_is_hands_free_does_not_tell_the_person_to_hold() {
    let (free, held) = (plan(&first_call(true), 780.0), plan(&first_call(false), 780.0));
    assert_ne!(free.note, held.note, "the row that has Start says which way the conversation is held in");
    assert_ne!(free.said, held.said, "and so does what is behind Details");
    assert!(!free.said.contains("until you hold"), "Start is what opens the microphone of a hands-free call, so it is never told that nothing is heard until a hold: {:?}", free.said);
    assert!(free.said.contains("press Start"), "and it says that Start is the press: {:?}", free.said);
    assert!(held.said.contains("until you hold"), "where the person holds to talk, nothing is heard until the hold: {:?}", held.said);
}
