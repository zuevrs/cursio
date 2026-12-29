//! Input is pinned to one call. A changed destination must be selected again.
use super::*;
use crate::speech;
use crate::voice::turns::Pause;

pub(super) fn ready(provider: Provider, voice: &crate::config::VoiceConfig, language: &str) -> Result<Where, Lack> {
    let unavailable = || Lack { words: tr!("Voice input unavailable").into(), fix: Fix::OwnSettings, own_settings_too: false };
    if !provider.selectable_input(voice.cloud_input.as_ref()) { return Err(unavailable()) }
    let (place, access) = match provider {
        Provider::Parakeet => {
            if cfg!(feature = "offscreen") { return Err(crate::voice::turns::local_lack()) }
            (Where::Parakeet, speech::local_access(language))
        }
        Provider::External(id) => (Where::External(id), providers::cloud_access(voice.cloud_input.as_ref().ok_or_else(unavailable)?)),
        _ => return Err(unavailable()),
    };
    match access {
        speech::Access::Refused(words) => Err(Lack { words, fix: Fix::Microphone, own_settings_too: true }),
        _ => Ok(place),
    }
}

fn may_change(phase: Phase, kept: bool, speaking: bool) -> bool {
    !speaking && !kept && matches!(phase, Phase::Idle | Phase::Paused(Pause::Device | Pause::Person | Pause::Permission))
}

impl Shell {
    pub(in crate::shell) fn revoke_cloud_input(&mut self) {
        let now = self.call_clock();
        if matches!(self.talk.input, Some(Provider::External(_))) && let Some(turns) = self.talk.turns.as_mut() {
            turns.revoke_input(now);
        }
    }

    // Resolve the fallback before preflight so device checks and capture
    // use the same provider. Never replace a configured external destination.
    pub(super) fn call_provider(&self) -> Provider {
        let voice = &self.config.voice;
        let provider = providers::input(voice);
        if provider == Provider::Parakeet && ready(provider, voice, &self.call_language()).is_err() {
            Provider::System
        } else {
            provider
        }
    }

    pub(super) fn input_lack(&self) -> Option<Lack> {
        let voice = &self.config.voice;
        let input = self.call_provider();
        if input == Provider::System { return None }
        ready(input, voice, &self.call_language()).err()
    }

    pub(super) fn choose_input(&mut self, from: Provider, to: Provider, cx: &mut Context<Self>) {
        let now = self.call_clock();
        let Some(seat) = self.talk.seat.as_ref() else { return };
        let Some(snapshot) = self.talk.turns.as_ref().and_then(|turns| turns.snapshot(now)) else { return };
        if self.talk.input != Some(from) || !may_change(snapshot.phase, snapshot.kept.is_some(), snapshot.saying.is_some())
            || !seat.workspace.read(cx).voice_target(seat.pane, cx).is_ok_and(|target| target.binding == snapshot.binding)
            || !providers::registry(speech::local::catalogue::Platform::this()).any(|provider| provider == to) { return }
        let language = self.call_language();
        let voice = &self.config.voice;
        if to != Provider::System && let Err(lack) = ready(to, voice, &language) {
            self.call_say_input_error(lack.words, cx);
            return;
        }
        let Some(turns) = self.talk.turns.as_mut() else { return };
        if turns.select_input(to, language, voice.cloud_input.as_ref(), self.talk.online_ok) {
            self.talk.input = Some(to);
            self.publish_input(cx);
        }
    }

    fn call_say_input_error(&self, words: String, cx: &mut Context<Self>) {
        if let Some(seat) = &self.talk.seat
            && let Some((chat, false)) = seat.workspace.read(cx).voice_chat_to_say(seat.pane, cx) {
            chat.update(cx, |chat, cx| chat.input_error(words, cx));
        }
    }

    pub(super) fn publish_input(&self, cx: &mut Context<Self>) {
        if let Some(seat) = &self.talk.seat
            && let Some((chat, false)) = seat.workspace.read(cx).voice_chat_to_say(seat.pane, cx) {
            chat.update(cx, |chat, cx| chat.set_call_input(self.talk.input, cx));
        }
    }
}

#[cfg(test)]
mod recovery_tests;
