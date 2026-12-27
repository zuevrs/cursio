//! What the head of the strip of a spoken conversation says of how long it has gone (`call_strip::plan`), as plain values: the clock of a conversation that goes, none before it has begun, and,
//! before a first call, the name of an assistant in place of the agent and the Thread. No window is drawn here.

use super::*;
use crate::voice::turns::{Agent, Binding, Call, CutIn};
use std::time::Duration;

fn snapshot(phase: Phase) -> Snapshot {
    Snapshot {
        call: Call(1),
        binding: Binding { thread: 1, host: String::new(), agent: Agent::Claude, account: String::new(), generation: 0 },
        phase,
        mode: Mode::PushToTalk,
        armed: false,
        muted: false,
        listening: false,
        words: String::new(),
        saying: None,
        grace_left: None,
        levels: Vec::new(),
        notice: None,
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

fn call(agent: &str, thread: &str, phase: Phase, secs: Option<u64>) -> Model {
    Model {
        agent: agent.into(),
        thread: thread.into(),
        computer: String::new(),
        key: String::new(),
        toggles: false,
        what: What::Call { snapshot: Box::new(snapshot(phase)) },
        elapsed: secs.map(Duration::from_secs),
    }
}

#[test]
fn a_conversation_that_goes_says_how_long_in_its_head_and_goes_on_saying_it() {
    for (secs, said) in [(0, "0:00"), (15, "0:15"), (75, "1:15"), (3599, "59:59"), (3725, "1:02:05")] {
        let shown = plan(&call("Codex", "fix-parser", Phase::Listening, Some(secs)), 780.0);
        assert!(shown.note.ends_with(said), "{secs} s is said as {said}: {:?}", shown.note);
    }
}

#[test]
fn a_conversation_that_is_over_keeps_the_time_it_went_and_one_that_has_not_begun_has_none() {
    let over = plan(&call("Codex", "fix-parser", Phase::Ended(crate::voice::turns::End::Person), Some(31)), 780.0);
    assert!(over.note.ends_with("0:31"), "{:?}", over.note);
    let before = plan(&call("Codex", "fix-parser", Phase::Idle, None), 780.0);
    assert!(!before.note.contains(':'), "no clock before it began: {:?}", before.note);
}

#[test]
fn the_row_before_a_first_call_names_the_assistant_and_has_no_second_name_beside_where_the_voice_goes() {
    let first = Model {
        agent: "ada".into(),
        thread: String::new(),
        computer: String::new(),
        key: String::new(),
        toggles: false,
        what: What::Intro { place: Where::OnThisMac, input: None, language: "Russian".into(), hands_free: false, lack: None },
        elapsed: None,
    };
    let shown = plan(&first, 780.0);
    assert!(shown.title.contains("ada"), "the first row is with the assistant: {:?}", shown.title);
    assert!(!shown.note.starts_with(" \u{b7}") && !shown.note.starts_with('\u{b7}'), "no empty place before where the voice goes: {:?}", shown.note);
    assert!(shown.note.contains("Russian"), "{:?}", shown.note);
}

#[cfg(target_os = "macos")]
#[test]
fn the_codex_preview_requires_its_own_press_and_can_end_while_connecting() {
    use crate::codex_bridge::subscription::Stage;
    let mut m = call("Codex", "one", Phase::Idle, None);
    for stage in [Stage::Offer, Stage::Connecting, Stage::Listening, Stage::Failed, Stage::AccountChanged, Stage::Ended] {
        m.what = What::Direct { scoped: false, mic: Default::default(), call: 9, stage, history: false, window: false };
        let card = plan(&m, 420.);
        let has = |event| card.ways.iter().any(|button| button.event.as_ref() == Some(&event));
        assert_eq!(has(CallPanelEvent::Direct), stage == Stage::Offer);
        assert!(!has(CallPanelEvent::DirectWithHistory));
        assert_eq!(has(CallPanelEvent::DirectTask), stage == Stage::Offer);
        assert_eq!(has(CallPanelEvent::End), matches!(stage, Stage::Connecting | Stage::Listening));
        assert_eq!(has(CallPanelEvent::Begin), !has(CallPanelEvent::End));
        assert_eq!(card.live, stage == Stage::Listening);
    }
}

#[cfg(target_os = "macos")]
#[test]
fn retry_explains_the_specific_resource_that_must_be_restored() {
    use crate::codex_bridge::subscription::Stage;
    let mut m = call("Codex", "one", Phase::Idle, None);
    let mut causes = std::collections::HashSet::new();
    for stage in [Stage::DeviceUnavailable, Stage::VoiceUnavailable, Stage::AccountChanged, Stage::WindowLost, Stage::Failed] {
        m.what = What::Direct { scoped: false, mic: Default::default(), call: 9, stage, history: false, window: false };
        let card = plan(&m, 420.);
        assert!(card.ways.iter().any(|button| button.event == Some(CallPanelEvent::Retry)));
        assert!(!card.said.is_empty() && causes.insert(card.said.to_string()));
    }
}

#[cfg(target_os = "macos")]
#[test]
fn the_microphone_and_consent_belong_to_one_attempt() {
    use crate::codex_bridge::subscription::{Mic, Stage};
    let mut m = call("Codex", "one", Phase::Idle, None);
    let mut token = None;
    for id in [42, 43] {
        m.what = What::Direct { scoped: false, call: id, mic: Mic::default(), stage: Stage::Offer, history: true, window: true };
        let offer = direct_stamp(&m);
        assert_ne!(token, offer);
        token = offer;
        let has = |card: &Plan, event| card.ways.iter().any(|way| way.event.as_ref() == Some(&event));
        let card = plan(&m, 320.);
        assert!(has(&card, CallPanelEvent::Direct) && has(&card, CallPanelEvent::DirectWindow));
        assert!(!has(&card, CallPanelEvent::DirectWithHistory) && !has(&card, CallPanelEvent::DirectTask));
        for requested in [false, true, false] {
            let mic = Mic { requested, applied: requested, ..Mic::default() };
            m.what = What::Direct { scoped: false, call: id, mic, stage: Stage::Listening, history: false, window: false };
            let active = plan(&m, 320.);
            assert_eq!(active.live, !requested);
            assert!(has(&active, CallPanelEvent::DirectMute { call: id, muted: !requested }));
            assert!(has(&active, CallPanelEvent::End));
            assert!(!has(&active, CallPanelEvent::Send));
        }
        m.what = What::Direct { scoped: false, call: id, mic: Mic::default(), stage: Stage::Failed, history: false, window: false };
        let stopped = plan(&m, 320.);
        assert!(has(&stopped, CallPanelEvent::Retry));
        assert!(!has(&stopped, CallPanelEvent::Direct));
        assert_ne!(direct_stamp(&m), offer);
    }
}
