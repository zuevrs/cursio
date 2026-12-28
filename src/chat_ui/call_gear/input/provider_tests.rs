use super::*;
use super::super::tests::{gear, snapshot};
use crate::config::voice_provider::{Cloud, CloudInput};

#[test]
fn only_configured_cloud_input_is_offered_and_never_a_live_bridge_or_speaker() {
    let cloud = CloudInput { provider: Cloud::OpenAI, key_env: "TEST_API_KEY".to_string().try_into().unwrap(), model: None };
    for config in [None, Some(&cloud)] {
        let Row::List { choices, .. } = row(Provider::System, config, true) else { panic!() };
        let mut external = 0;
        for choice in choices {
            let CallPanelEvent::Choose(CallChoice::Input { from: Provider::System, to }) = choice.event else { panic!() };
            assert_eq!(choice.ticked, Some(to == Provider::System));
            match to {
                Provider::External(Cloud::OpenAI) => external += 1,
                Provider::System | Provider::Parakeet => {}
                _ => panic!(),
            }
        }
        assert_eq!(external, usize::from(config.is_some()));
    }
}

#[test]
fn a_provider_pick_belongs_only_to_its_original_idle_call() {
    let mut state = snapshot(Phase::Idle, Mode::PushToTalk);
    let options = gear();
    let opened = Opened::new(&state, &options);
    let event = CallPanelEvent::Choose(CallChoice::Input { from: Provider::System, to: Provider::Parakeet });
    assert!(accepts(&state, &options, &opened, &event));
    state.phase = Phase::Listening;
    assert!(!accepts(&state, &options, &opened, &event));
    state.phase = Phase::Paused(Pause::Device);
    assert!(accepts(&state, &options, &opened, &event));
    state.binding.generation += 1;
    assert!(!accepts(&state, &options, &opened, &event));
    state.binding.generation -= 1;
    state.call.0 += 1;
    assert!(!accepts(&state, &options, &opened, &event));
}
