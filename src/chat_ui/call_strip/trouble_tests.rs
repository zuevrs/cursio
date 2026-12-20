//! What the strip of a spoken conversation is made of after a talk that did not work, and before a first call (`call_strip::plan`), as plain values: the head says what happened and the stage
//! never contradicts it, the microphone's trouble offers the way to look at it, and a first call is one row with the rest behind `Details`. No window is drawn here.

use super::*;
use crate::voice::turns::{Agent, Binding, Call, CutIn, Kept, KeptWhy};

pub(super) fn snapshot(phase: Phase, notice: Option<Notice>) -> Snapshot {
    Snapshot {
        call: Call(1),
        binding: Binding { thread: 1, host: String::new(), agent: Agent::Codex, account: String::new(), generation: 0 },
        phase,
        mode: Mode::PushToTalk,
        armed: false,
        muted: false,
        listening: false,
        words: String::new(),
        saying: None,
        grace_left: None,
        levels: Vec::new(),
        notice,
        kept: None,
        ask_waits: false,
        reply_held: false,
        cut_in: CutIn::Off,
        kept_ways: Default::default(),
        message: None,
        message_caret: 0,
        message_blocked: None,
        last: None,
    }
}

pub(super) fn model(snapshot: Snapshot) -> Model {
    Model { agent: "Codex".into(), thread: "ada".into(), computer: String::new(), key: String::new(), toggles: false, what: What::Call { snapshot: Box::new(snapshot) }, elapsed: None }
}

fn probes(plan: &Plan) -> Vec<&'static str> {
    plan.ways.iter().map(|way| way.probe).collect()
}

#[test]
fn a_talk_that_the_microphone_gave_nothing_to_is_the_head_and_never_a_line_under_ready() {
    for notice in [Notice::NoSound, Notice::Faint] {
        let shown = plan(&model(snapshot(Phase::Idle, Some(notice.clone()))), 780.0);
        assert_eq!(shown.title, call_panel::notice_words(&notice, "Codex"), "the head is what happened");
        assert_ne!(shown.title, call_panel::stage_word(&snapshot(Phase::Idle, None)), "and the stage word is not beside it");
        assert!(shown.said.is_empty() && shown.sign == Sign::Warn, "{notice:?}: nothing under it says another thing of the same moment");
        assert!(shown.note.is_empty(), "{notice:?}: a head that says what went wrong has no place beside it for its ways to cut: {:?}", shown.note);
        let names = probes(&shown);
        assert!(names.contains(&"call-check-mic") && names.contains(&"call-main") && names.last() == Some(&"call-end"), "{notice:?}: {names:?}");
        let check = shown.ways.iter().find(|way| way.probe == "call-check-mic").expect("the way to the microphone");
        // MENDED TO THE NEW FACT: this said that it opened the pane of the leave (`OpenAccess`), which is not what is wrong where the microphone is allowed and gives nothing. It goes to where an input is
        // chosen, the Sound settings that the gear and the Settings of Dictation open, and nothing else.
        assert_eq!(check.event, Some(CallPanelEvent::Choose(CallChoice::SoundSettings)), "it goes to where the input is chosen, and nothing else");
        let again = shown.ways.iter().find(|way| way.probe == "call-main").expect("the way that talks");
        assert_eq!(again.label, tr!("Try again"), "the way that talks again says so");
        assert_eq!(again.event, None, "and it is still the button that is held");
    }
}

#[test]
fn sound_with_no_words_is_said_as_that_and_does_not_send_a_person_to_the_microphone() {
    let shown = plan(&model(snapshot(Phase::Idle, Some(Notice::HeardNothing))), 780.0);
    assert_eq!(shown.title, call_panel::notice_words(&Notice::HeardNothing, "Codex"));
    assert!(!probes(&shown).contains(&"call-check-mic"), "sound did reach the recognizer: the microphone is not what to look at");
    assert!(probes(&shown).contains(&"call-main"));
}

#[test]
fn a_call_that_is_ready_has_no_trouble_in_its_head_and_one_that_failed_says_what_failed() {
    let ready = plan(&model(snapshot(Phase::Idle, None)), 780.0);
    assert_eq!(ready.title, call_panel::stage_word(&snapshot(Phase::Idle, None)));
    assert!(!probes(&ready).contains(&"call-check-mic"));
    // MENDED TO THE NEW FACT: the head of a call that is ready no longer names the agent and the Thread (it says `Voice chat`, `call_strip::head_note`); it still has its note, where one in trouble has none.
    assert!(!ready.note.is_empty(), "a call that is ready has its note beside the stage: {:?}", ready.note);
    let failed = plan(&model(snapshot(Phase::Idle, Some(Notice::Failed("Speech recognition is not available just now".into())))), 780.0);
    assert_eq!(failed.title, tr!("Listening failed"));
    assert_eq!(failed.said, "Speech recognition is not available just now", "the system's own words, under the head and not in it");
}

#[test]
fn words_that_did_not_go_and_a_question_on_the_screen_keep_their_own_lines_over_a_notice() {
    let mut kept = snapshot(Phase::Idle, Some(Notice::NoSound));
    kept.kept = Some(Kept { text: "run it".into(), why: KeptWhy::Uncertain });
    assert_eq!(plan(&model(kept), 780.0).title, call_panel::stage_word(&snapshot(Phase::Idle, None)), "what was said and is waiting is shown first");
    let mut asked = snapshot(Phase::Idle, Some(Notice::NoSound));
    asked.ask_waits = true;
    assert_eq!(plan(&model(asked), 780.0).title, call_panel::stage_word(&snapshot(Phase::Idle, None)));
}

#[test]
fn a_notice_at_another_stage_stays_under_the_head_of_that_stage() {
    let working = plan(&model(snapshot(Phase::Waiting, Some(Notice::NoSound))), 780.0);
    assert_eq!(working.title, call_panel::stage_word(&snapshot(Phase::Waiting, None)), "the agent is at work: that is still what the head says");
    assert_eq!(working.said, call_panel::notice_words(&Notice::NoSound, "Codex"));
}

fn first_call(place: Where, language: &str) -> Model {
    Model {
        agent: "Claude Code".into(),
        thread: "ada".into(),
        computer: String::new(),
        key: String::new(),
        toggles: false,
        what: What::Intro { place, input: None, language: language.into(), hands_free: false, lack: None },
        elapsed: None,
    }
}

#[test]
fn a_first_call_says_whom_it_is_with_where_the_voice_goes_and_in_which_language_in_its_one_row() {
    let on_the_mac = plan(&first_call(Where::OnThisMac, "Russian"), 780.0);
    assert!(on_the_mac.note.contains("ada") && on_the_mac.note.contains(tr!("On this Mac")) && on_the_mac.note.contains("Russian"), "{:?}", on_the_mac.note);
    let online = plan(&first_call(Where::AppleServers, "Russian"), 780.0);
    assert_ne!(on_the_mac.note, online.note, "where the sound goes is told, and it is not the same words for this Mac and for Apple's servers");
    assert_eq!(probes(&on_the_mac), ["call-not-now", "call-begin"], "one way on, and the way to put it away");
    assert!(on_the_mac.ways.iter().find(|way| way.probe == "call-begin").is_some_and(|way| way.main), "and the way on is the main one");
    let unsaid = plan(&first_call(Where::OnThisMac, ""), 780.0);
    assert!(!unsaid.note.ends_with('\u{b7}') && !unsaid.note.ends_with(' '), "a language that is not known leaves no empty piece: {:?}", unsaid.note);
}
