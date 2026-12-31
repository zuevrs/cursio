use super::*;
use crate::call_panel::CallPanelEvent as Event;
use crate::voice::turns::{Agent, Binding, Call, CutIn, Lack};

fn model(what: What) -> Model {
    Model { agent: String::new(), thread: "one".into(), computer: String::new(), key: String::new(),
        toggles: false, what, elapsed: None }
}

fn snapshot(phase: Phase) -> Snapshot {
    Snapshot {
        call: Call(1),
        binding: Binding { thread: 1, host: String::new(), agent: Agent::Codex, account: String::new(), generation: 0 },
        phase, mode: Mode::HandsFree, armed: true, muted: false, listening: phase == Phase::Listening,
        words: String::new(), saying: None, grace_left: None, levels: vec![0.5], notice: None,
        kept: None, ask_waits: false, reply_held: false, cut_in: CutIn::Off, kept_ways: Default::default(),
        message: None, message_caret: 0, message_blocked: None, last: None,
    }
}

fn strip(snapshot: Snapshot) -> Plan {
    plan(&model(What::Call { snapshot: Box::new(snapshot) }), 0.0)
}

fn offers(plan: &Plan, event: Event) -> bool {
    plan.ways.iter().any(|way| way.event.as_ref() == Some(&event))
}

#[test]
fn one_press_starts_a_ready_call_but_never_skips_consent() {
    let intro = |place, lack| model(What::Intro { place, input: None, language: String::new(), hands_free: true, lack });
    let ready = intro(Where::OnThisMac, None);
    assert!(automatic_start(&ready));
    assert!(!offers(&plan(&ready, 0.0), Event::Begin));
    for place in [Where::Checking, Where::Nowhere] {
        assert!(!automatic_start(&intro(place, None)));
    }
    let consent = intro(Where::AppleServers, Some(Lack { fix: Fix::Consent, words: String::new(), own_settings_too: false }));
    assert!(!automatic_start(&consent));
    assert!(offers(&plan(&consent, 0.0), Event::AllowOnline));
}

#[test]
fn hands_free_controls_follow_capture_and_interrupt_without_stopping_the_task() {
    let listening = strip(snapshot(Phase::Listening));
    assert!(listening.live && !listening.levels.is_empty());
    assert!(offers(&listening, Event::StopListening));
    let mut muted = snapshot(Phase::Idle);
    muted.muted = true;
    muted.armed = false;
    let muted = strip(muted);
    assert!(!muted.live && muted.levels.is_empty());
    assert!(offers(&muted, Event::Listen));
    for phase in [Phase::Sending, Phase::Waiting, Phase::Speaking] {
        let working = strip(snapshot(phase));
        assert!(offers(&working, Event::StopSpeaking) && offers(&working, Event::End));
        assert!(!offers(&working, Event::StopTask) && !offers(&working, Event::Send));
    }
}

#[test]
fn push_to_talk_still_requires_a_hold() {
    for phase in [Phase::Idle, Phase::Listening, Phase::Waiting, Phase::Speaking] {
        let mut call = snapshot(phase);
        call.mode = Mode::PushToTalk;
        assert!(holds_to_talk(Some(&model(What::Call { snapshot: Box::new(call) }))));
    }
}

#[test]
fn the_compact_hold_releases_once_on_the_same_call_only() {
    let mut call = snapshot(Phase::Idle);
    call.mode = Mode::PushToTalk;
    let mut model = model(What::Call { snapshot: Box::new(call) });
    let owner = identity(Some(&model));
    let held = std::cell::Cell::new(false);
    assert_eq!(hold_event(Some(&model), owner, &held, true), Some(Event::TalkDown));
    if let What::Call { snapshot } = &mut model.what { snapshot.phase = Phase::Listening; }
    assert_eq!(hold_event(Some(&model), owner, &held, true), None);
    assert_eq!(hold_event(Some(&model), Some((false, 99)), &held, false), None);
    assert_eq!(hold_event(Some(&model), owner, &held, false), Some(Event::TalkUp));
    assert_eq!(hold_event(Some(&model), owner, &held, false), None);
}

#[test]
fn losing_input_offers_sound_settings_and_waits_for_resume() {
    let sound = Event::Choose(CallChoice::SoundSettings);
    let lost = strip(snapshot(Phase::Paused(Pause::Device)));
    assert!(lost.warn && !lost.live && offers(&lost, sound.clone()));
    assert!(offers(&lost, Event::Resume) && offers(&lost, Event::End));
    assert!(!offers(&lost, Event::Listen) && !offers(&lost, Event::OpenAccess));
    let denied = strip(snapshot(Phase::Paused(Pause::Permission)));
    assert!(offers(&denied, Event::OpenAccess) && !offers(&denied, sound));
}

#[test]
fn screen_status_joins_the_call_without_replacing_its_controls() {
    let mut call = strip(snapshot(Phase::Listening));
    let status = "share paused";
    call.include_screen(crate::chat_ui::call_screen::ScreenHud {
        status: status.into(), hint: "", warn: true, settling: false,
    });
    assert_eq!(call.note, status);
    assert!(call.warn && call.live && offers(&call, Event::StopListening) && offers(&call, Event::End));
}

#[test]
fn an_unsent_phrase_never_creates_a_second_editor_or_send_action() {
    for phase in [Phase::Editing, Phase::Paused(Pause::Device)] {
        let mut call = snapshot(phase);
        call.message = Some("unfinished".into());
        let shown = strip(call);
        assert!(!shown.field && !offers(&shown, Event::Send) && !offers(&shown, Event::Edit));
    }
}

#[cfg(target_os = "macos")]
#[test]
fn a_window_offer_requires_an_explicit_choice() {
    use crate::codex_bridge::subscription::{Mic, Stage};
    let offer = |scoped| model(What::Direct {
        call: 1, stage: Stage::Offer, mic: Mic::default(), scoped, history: true, window: true,
    });
    assert!(automatic_start(&offer(false)));
    assert!(!automatic_start(&offer(true)));
    let scoped = plan(&offer(true), 0.0);
    assert!(offers(&scoped, Event::Direct));
    // A scoped offer lets the person grant control explicitly without granting history.
    assert!(offers(&scoped, Event::DirectWindow));
    assert!(!offers(&scoped, Event::DirectWithHistory));
}

#[test]
fn the_header_mutes_listening_but_interrupts_a_reply_without_muting() {
    let press = |snapshot| {
        let model = model(What::Call { snapshot: Box::new(snapshot) });
        let mut controls = header_actions(&model);
        assert_eq!(controls.pop().unwrap().event, Some(Event::End));
        assert_eq!(controls.len(), 1);
        controls.pop().unwrap().event
    };
    assert_eq!(press(snapshot(Phase::Listening)), Some(Event::StopListening));
    let mut muted = snapshot(Phase::Idle);
    muted.armed = false;
    assert_eq!(press(muted), Some(Event::Listen));
    for phase in [Phase::Sending, Phase::Waiting, Phase::Speaking] {
        // Interrupt and listen must preserve hands-free capture during a reply.
        assert_eq!(press(snapshot(phase)), Some(Event::StopSpeaking));
    }
    assert_eq!(press(snapshot(Phase::Paused(Pause::Person))), Some(Event::Resume));
    let mut hold = snapshot(Phase::Idle);
    hold.mode = Mode::PushToTalk;
    assert_eq!(press(hold), None);
}

#[test]
fn only_an_explicit_mute_or_personal_pause_moves_the_call_switch() {
    for phase in [Phase::Finalizing, Phase::Idle, Phase::Waiting, Phase::Speaking,
        Phase::Paused(Pause::Device), Phase::Paused(Pause::Inactive), Phase::Paused(Pause::Permission)] {
        let mut state = snapshot(phase);
        state.armed = false;
        let call = |snapshot| model(What::Call { snapshot: Box::new(snapshot) });
        assert!(!call(state.clone()).user_muted());
        state.muted = true;
        assert!(call(state).user_muted());
    }
    assert!(model(What::Call { snapshot: Box::new(snapshot(Phase::Paused(Pause::Person))) }).user_muted());
}

#[cfg(target_os = "macos")]
#[test]
fn the_next_direct_press_uses_the_switch_even_before_the_host_acknowledges() {
    use crate::codex_bridge::subscription::{Mic, Stage};
    for requested in [false, true] {
        let model = model(What::Direct { call: 3, scoped: false, stage: Stage::Listening,
            mic: Mic { requested, applied: !requested, ..Mic::default() }, history: false, window: false });
        assert_eq!(model.user_muted(), requested);
        assert_eq!(header_actions(&model)[0].event, Some(Event::DirectMute { call: 3, muted: !requested }));
    }
}
