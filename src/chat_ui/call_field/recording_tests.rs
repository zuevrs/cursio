use super::*;

fn target() -> (Binding<String>, Declaration) {
    let binding = Binding { thread: 7, host: "remote".into(), agent: "custom".to_string(), account: "profile".into(), generation: 3 };
    let said = Declaration { audio: true, spoke: true, agent: binding.agent.clone(), account: binding.account.clone(), run: 4, ..Default::default() };
    (binding, said)
}

fn review(binding: &Binding<String>, said: &Declaration) -> AudioDraft {
    let owner = chat::AudioOwner { upload: (1, 3), session: "s1".into(), run: said.run, agent: said.agent.clone(), account: said.account.clone() };
    AudioDraft { owner, binding: binding.clone(), state: AudioState::Review(Recording::fixture(binding.clone(), &[1, 2, 3])) }
}

#[test]
fn removal_clears_the_attachment_and_a_rejected_send_keeps_the_recording() {
    let (binding, said) = target();
    let mut row = attach_row::Kept::default();
    row.audio = Some(review(&binding, &said));
    let AudioState::Review(recording) = &row.audio.as_ref().unwrap().state else { panic!() };
    let voice = crate::config::VoiceConfig { raw_audio: true, ..Default::default() };
    for existing in [usize::MAX, 10 * 1024 * 1024 - 49] {
        assert!(recording.submit(&voice, &binding, &said, false, existing).is_none());
    }
    assert!(recording.submit(&voice, &binding, &said, true, 0).is_none());
    assert!(recording.submit(&voice, &binding, &said, false, 10 * 1024 * 1024 - 50).is_some());
    row.audio.take().unwrap().remove();
    assert!(row.audio.is_none());
}

#[test]
fn a_new_agent_run_session_account_or_capability_cannot_inherit_the_chip() {
    let (binding, mut said) = target();
    let draft = review(&binding, &said);
    assert!(draft.accepts(&binding, "s1", &said));
    assert!(!draft.accepts(&binding, "s2", &said));
    for other in [
        Binding { agent: "other".into(), ..binding.clone() },
        Binding { generation: 4, ..binding.clone() },
        Binding { thread: 8, ..binding.clone() },
        Binding { account: String::new(), ..binding.clone() },
        Binding { host: String::new(), ..binding.clone() },
    ] { assert!(!draft.accepts(&other, "s1", &said)) }
    said.run += 1;
    assert!(!draft.accepts(&binding, "s1", &said));
    said.run -= 1;
    said.audio = false;
    assert!(!draft.accepts(&binding, "s1", &said));
}
