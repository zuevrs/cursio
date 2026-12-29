//! The native bridge is an option for a particular bound session. Local
//! recognition and reading still use that same Thread and its tool policy.
use super::{Agent, Binding};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VoiceEngine {
    Realtime,
    #[default]
    Local,
}

impl VoiceEngine {
    pub fn select(binding: &Binding, linked: bool, selected: bool, installed: impl FnOnce() -> bool) -> Self {
        if selected && linked && binding.agent == Agent::Codex && binding.host.is_empty()
            && binding.account.is_empty() && installed()
        {
            Self::Realtime
        } else {
            Self::Local
        }
    }

    pub fn label(self, agent: &str) -> String {
        // The two engine identifiers are also their short names in the panel.
        format!("{agent} · {self:?}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_selected_live_native_session_uses_the_bridge() {
        let mut b = Binding { thread: 1, generation: 1, host: String::new(), account: String::new(), agent: Agent::Codex };
        assert_eq!(VoiceEngine::select(&b, true, true, || true), VoiceEngine::Realtime);
        assert_eq!(VoiceEngine::select(&b, true, true, || false), VoiceEngine::Local);
        for (linked, selected) in [(false, true), (true, false)] {
            assert_eq!(VoiceEngine::select(&b, linked, selected, || unreachable!()), VoiceEngine::Local);
        }
        b.account = "another".into();
        assert_eq!(VoiceEngine::select(&b, true, true, || unreachable!()), VoiceEngine::Local);
        b.account.clear();
        b.host = "other".into();
        assert_eq!(VoiceEngine::select(&b, true, true, || unreachable!()), VoiceEngine::Local);
        b.host.clear();
        for agent in [Agent::Omp, Agent::Claude] {
            b.agent = agent;
            assert_eq!(VoiceEngine::select(&b, true, true, || unreachable!()), VoiceEngine::Local);
        }
    }
}
