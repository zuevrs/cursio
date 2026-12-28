use super::*;
use crate::voice::turns::{Agent, tests::fixtures};

#[test]
fn device_loss_and_reselection_leave_the_standalone_call_bound_without_a_share() {
    let (mut turns, mic, _) = fixtures::devices();
    let now = Instant::now();
    let binding = fixtures::binding(Agent::Codex);
    let call = turns.start(binding.clone(), fixtures::hands_free_config(), fixtures::open_look(Agent::Codex), now).unwrap();
    let _ = turns.listen(now);
    assert!(!mic.borrow().opened.is_empty());
    assert!(!turns.select_input(Provider::Parakeet, String::new(), None, false));
    turns.mic_lost("disconnected".into(), now);
    assert_eq!(turns.snapshot(now).unwrap().phase, Phase::Paused(Pause::Device));
    assert!(turns.select_input(Provider::Parakeet, String::new(), None, false));
    assert_eq!(turns.call(), Some(call));
    assert_eq!(turns.binding(), Some(&binding));
    assert!(!turns.snapshot(now).unwrap().listening);
    assert!(!turns.select_input(Provider::External(crate::config::voice_provider::Cloud::Grok), String::new(), None, false));
    assert_eq!(turns.binding(), Some(&binding));
}

#[test]
fn switching_never_restarts_a_busy_call_or_retargets_a_paused_thread() {
    for phase in [Phase::Listening, Phase::Speaking, Phase::Finalizing, Phase::Paused(Pause::Target)] {
        assert!(!may_change(phase, false, false));
    }
    for phase in [Phase::Idle, Phase::Paused(Pause::Device)] {
        assert!(may_change(phase, false, false));
        assert!(!may_change(phase, true, false));
        assert!(!may_change(phase, false, true));
    }
}
