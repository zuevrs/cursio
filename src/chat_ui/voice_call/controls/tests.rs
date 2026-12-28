use super::*;
use crate::voice::turns::{Binding, Mode, Pause, Snapshot, Way};

fn model(call: u64, phase: Phase) -> Model {
    let snapshot = Snapshot {
        call: Call(call),
        binding: Binding { thread: call, host: String::new(), agent: Agent::Codex, account: String::new(), generation: 0 },
        phase, mode: Mode::HandsFree, armed: true, muted: false, listening: phase == Phase::Listening,
        words: String::new(), saying: None, grace_left: None, levels: Vec::new(), notice: None,
        kept: None, ask_waits: false, reply_held: false, cut_in: CutIn::Off, kept_ways: Default::default(),
        message: None, message_caret: 0, message_blocked: None, last: None,
    };
    Model { agent: String::new(), thread: call.to_string(), computer: String::new(), key: String::new(),
        toggles: false, what: What::Call { snapshot: Box::new(snapshot) }, elapsed: None }
}

fn offers(model: &Model, event: Event) -> bool {
    actions(model).iter().any(|(_, _, current)| *current == event)
}

#[test]
fn switching_threads_invalidates_the_previous_press_and_device_recovery_waits() {
    let listening = model(1, Phase::Listening);
    assert!(offers(&listening, Event::StopListening));
    let interrupted = model(1, Phase::Paused(Pause::Device));
    assert!(owner(&listening) == owner(&interrupted));
    assert!(owner(&listening) != owner(&model(2, Phase::Listening)));
    let mut switched = model(1, Phase::Listening);
    let What::Call { snapshot } = &mut switched.what else { unreachable!() };
    snapshot.binding.thread = 2;
    assert!(owner(&listening) != owner(&switched));
    assert!(offers(&interrupted, Event::Resume));
    assert!(offers(&interrupted, Event::Choose(crate::call_panel::CallChoice::SoundSettings)));
    assert!(!offers(&interrupted, Event::Listen));
}

#[test]
fn barge_in_can_stop_speech_without_stopping_or_sending_work() {
    let mut speaking = model(2, Phase::Speaking);
    let What::Call { snapshot } = &mut speaking.what else { unreachable!() };
    snapshot.cut_in = CutIn::On(Way::Isolated);
    assert!(offers(&speaking, Event::StopSpeaking));
    assert!(offers(&speaking, Event::End));
    assert!(!offers(&speaking, Event::StopTask) && !offers(&speaking, Event::Send));
}

#[cfg(target_os = "macos")]
#[test]
fn both_live_modes_follow_the_requested_mute_and_release_on_device_loss() {
    use crate::codex_bridge::subscription::{Mic, Stage};
    for window in [false, true] {
        let mut live = model(1, Phase::Idle);
        for requested in [false, true, false] {
            let mic = Mic { requested, applied: !requested, ..Default::default() };
            live.what = What::Direct { call: 1, stage: Stage::Listening, mic, scoped: false, history: false, window };
            assert!(offers(&live, Event::DirectMute { call: 1, muted: !requested }));
            assert!(!offers(&live, Event::DirectMute { call: 1, muted: requested }));
            assert!(offers(&live, Event::End));
        }
        live.what = What::Direct { call: 1, stage: Stage::DeviceUnavailable, mic: Mic::default(), scoped: false, history: false, window };
        assert!(offers(&live, Event::Retry));
        assert!(!offers(&live, Event::DirectMute { call: 1, muted: false }));
        assert!(!offers(&live, Event::DirectWindow));
    }
}
