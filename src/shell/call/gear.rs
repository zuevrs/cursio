//! What the window does for the gear of the strip of a conversation (`chat_ui/call_gear.rs`): the choices that a person makes while the call goes, and what the Thread is given to draw them from.
//!
//! The language, the voice and the speed are the settings' own. A choice is written where the Settings write it (`Shell::pick`), so that the Settings show it afterwards and a restart keeps it, and the
//! conversation is told only what it has to be told: the language that the next words are listened in. The voice and the speed are the process's (`set_preferences`, which `apply_config` sets), and
//! the next reply is read with them. Nothing that is being said or read is changed under the person, the Thread and what is typed in its field are not touched, and the call is the same call
//! before and after.
//!
//! Hearing the voice is the conversation's own act (`Turns::sample`): the call has the voice, so the Settings' `Try` is refused during one, and the microphone is shut while the sentence is said, as
//! it is for a reply. Nothing is sent to the agent, and no reply is made of it. A voice that is picked from the list is heard so, once, where the call is quiet.

use super::*;
use crate::settings_ui::ReplyEngine;
mod selection;
use selection::{BROKEN, PIPER};

fn piper_configured(voice: &crate::config::VoiceConfig) -> bool {
    crate::settings_ui::voice_terms_page::engine::engine(cfg!(target_os = "macos"), false, &voice.piper_binary, &voice.piper_model) == ReplyEngine::Piper
}

impl Shell {
    fn piper_ready(&self) -> bool {
        let voice = &self.config.voice;
        self.talk.piper_check.as_ref().is_some_and(|(binary, model, ready)| {
            *ready && *binary == voice.piper_binary && *model == voice.piper_model
        })
    }

    /// A choice of the gear was made. A conversation that has not begun has no gear, so a choice that comes then is nobody's.
    pub(super) fn call_chose(&mut self, choice: &CallChoice, window: &mut Window, cx: &mut Context<Self>) {
        if self.call_gear(self.call_clock()).is_none() {
            return;
        }
        match choice {
            CallChoice::Input { from, to } => self.choose_input(*from, *to, cx),
            CallChoice::Language(code) => {
                if !crate::settings_ui::language_options("").iter().any(|(_, id)| id == code)
                    || !self.picks(&[Pick::DictationLanguage(code.clone())], window, cx)
                {
                    return;
                }
                // The words that are being said go on in the language they began in; the next ones are heard in the new one.
                let language = self.call_language();
                if let Some(turns) = self.talk.turns.as_mut() {
                    turns.set_language(language);
                }
            }
            CallChoice::RefreshVoices => self.talk.voices_asked = false,
            CallChoice::Voice(id) => {
                let service = self.talk.turns.as_ref().is_some_and(|turns| turns.local_service());
                let voice = &self.config.voice;
                let local = crate::settings_ui::reply_engine(voice) != ReplyEngine::System;
                // Recheck after the popup has been open. Changing engines cuts the
                // current utterance, even when only the next voice was requested.
                let ready = self.piper_ready();
                // Enabling a service in Settings applies to new calls only.
                // Do not redirect a sample from the current call to that service.
                if service != (cfg!(any(target_os = "macos", windows)) && voice.speech_service_enabled) {
                    return;
                }
                let Some(changes) = selection::changes(id, service, local, self.call_is_quiet(), ready, |id| {
                    self.talk.voices.borrow().as_ref().is_some_and(|voices| crate::voice::sample::catalog::selected(voices, id).is_some())
                }) else {
                    return;
                };
                // apply_config revokes an active service after the entire write succeeds.
                if !self.picks(&changes, window, cx) {
                    return;
                }
                #[cfg(any(target_os = "macos", windows))]
                if !service && (local != (id == PIPER) || self.call_is_quiet()) && let Some(turns) = self.talk.turns.as_mut() {
                    turns.reply_voice(&self.config.voice);
                }
                if self.call_is_quiet() {
                    self.call_hear(window, cx);
                }
            }
            CallChoice::Speed(rate) => self.pick(&Pick::SpeechRate(*rate), window, cx),
            CallChoice::Hear => self.call_hear(window, cx),
            CallChoice::SoundSettings => {
                self.talk.voices_asked = false;
                // The same door as the strip's button: where this macOS has no such pane, System Settings itself is opened instead, once.
                crate::settings_ui::open_system_pane(crate::os_words::by_system(|| crate::screen::SOUND_PANE, || call::WINDOWS_SOUND_PANE), cx);
            }
        }
        let now = self.call_clock();
        self.call_refresh(now, cx);
    }

    /// The way that a conversation is held in was chosen (a row of the wave's menu, the gear's `Mode`): it is the way that the next one begins, written where the Settings write theirs and only where
    /// it is not what they say already. This begins nothing and opens no microphone: what a press of the wave does is asked of the file when it is pressed, and a window that is opened or restored
    /// presses nothing. A test build writes nothing unless it has a settings file of its own (`CURSIO_CONFIG`), so that no test puts a choice in the person's file.
    pub(in crate::shell) fn call_mode_chosen(&mut self, hands_free: bool, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(test)]
        if std::env::var_os("CURSIO_CONFIG").is_none() {
            return;
        }
        let mode = crate::config::CallMode::of(hands_free);
        if self.config.voice.call_mode != mode {
            self.pick(&Pick::CallMode(mode), window, cx);
        }
    }

    /// One sentence is said with the voice and the speed that are chosen: by the conversation, which shuts the microphone for it and puts what it was doing back after it, and where words of the
    /// person's are in the making it says so and says nothing.
    fn call_hear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.call_gear(self.call_clock()).is_some_and(|gear| gear.can_hear) {
            return;
        }
        let chosen = crate::voice::sample::chosen_in(&self.config.voice);
        let voice_language = if crate::settings_ui::reply_engine(&self.config.voice) == crate::settings_ui::ReplyEngine::Piper {
            None
        } else {
            self.talk.voices.borrow().as_ref().and_then(|voices| crate::voice::sample::catalog::selected(voices, &chosen.voice).map(|voice| voice.language.clone()))
        };
        // The person's own language where dictation has one, and the window's where it is the system's.
        let code = self.call_language();
        let language = if code.trim().is_empty() { (if crate::i18n::english() { "en" } else { "ru" }).to_string() } else { code };
        let words = crate::voice::sample::words_for(&chosen, &language, voice_language.as_deref());
        self.call_do(window, cx, |turns, now| {
            turns.sample(words, now);
            None
        });
    }

    /// Whether the call is quiet: ready, with nothing being said, heard, put together or kept that did not go.
    fn call_is_quiet(&self) -> bool {
        let now = self.call_clock();
        self.talk.turns.as_ref().and_then(|turns| turns.snapshot(now)).is_some_and(|snapshot| crate::voice::call::quiet(&snapshot))
    }

    /// What the Thread is given of the gear, or nothing where no conversation has begun or it is over.
    fn call_gear(&self, now: Instant) -> Option<Gear> {
        self.talk.seat.as_ref().filter(|seat| seat.intro.is_none())?;
        let turns = self.talk.turns.as_ref()?;
        let snapshot = turns.snapshot(now)?;
        if matches!(snapshot.phase, Phase::Ended(_)) {
            return None;
        }
        let voice = &self.config.voice;
        let known = self.talk.voices.borrow();
        let worded = |options: Vec<(SharedString, String)>| options.into_iter().map(|(label, value)| (label.to_string(), value)).collect::<Vec<_>>();
        let engine = crate::settings_ui::reply_engine(voice);
        let mut voices = worded(crate::settings_ui::voice_options(known.as_deref().unwrap_or_default(), ""));
        // Keep a missing preference visible without offering it as an installed voice.
        let mut selected = voice.speech_voice.trim().to_owned();
        if selected.chars().any(char::is_control) {
            selected = BROKEN.into();
        }
        let ready = self.piper_ready();
        if ready && providers::registry(crate::speech::local::catalogue::Platform::this()).any(|p| p == Provider::Piper) {
            voices.insert(1, (tr!("Piper (local)").to_string(), PIPER.to_string()));
        }
        match engine {
            ReplyEngine::System => {}
            ReplyEngine::Piper if ready => selected = PIPER.into(),
            ReplyEngine::Piper | ReplyEngine::Incomplete | ReplyEngine::Unsupported => selected = BROKEN.into(),
        }
        if turns.local_service() {
            selected = crate::call_panel::SERVICE_VOICE.into();
            voices.insert(0, (tr!("Local speech service").to_string(), selected.clone()));
        }
        // A newly enabled service belongs to the next call. Until then
        // the speaker still owns the old route, including any pending audio.
        let pending = cfg!(any(target_os = "macos", windows)) && voice.speech_service_enabled && !turns.local_service();
        if pending {
            selected = crate::call_panel::NEXT_CALL_VOICE.into();
            voices = vec![(tr!("Service enabled for new calls").to_string(), selected.clone())];
        }
        let available = voices.iter().any(|(_, id)| id == &selected);
        Some(Gear {
            language: voice.language.clone(),
            languages: worded(crate::settings_ui::language_options(&voice.language)),
            voice: selected,
            voices,
            speed: voice.speech_rate,
            can_hear: !pending && !turns.local_service() && selection::preview(available, snapshot.saying.is_some(), snapshot.kept.is_some(), turns.can_sample()),
        })
    }

    /// The Thread is given the gear when it changes: what is chosen, the voices once they are known, and whether the voice can be heard now.
    pub(super) fn call_gear_refresh(&mut self, now: Instant, cx: &mut Context<Self>) {
        let Some(seat) = self.talk.seat.as_ref() else { return };
        if seat.intro.is_none() && self.talk.turns.as_ref().is_some_and(|turns| turns.active()) {
            let voice = &self.config.voice;
            if seat.gear.is_none() || self.talk.piper_check.as_ref().is_none_or(|(binary, model, _)| {
                *binary != voice.piper_binary || *model != voice.piper_model
            }) {
                self.talk.voices_asked = false;
            }
            self.call_read_voices(cx);
        }
        let gear = self.call_gear(now);
        let Some(seat) = self.talk.seat.as_mut() else { return };
        if seat.gear == gear {
            return;
        }
        seat.gear = gear.clone();
        let (workspace, pane) = (seat.workspace.clone(), seat.pane);
        workspace.update(cx, |workspace, cx| workspace.voice_set_gear(pane, gear, cx));
    }

    /// The installed voices are asked for once per scan, off the window's thread: the gear lists the system's own voice until they are in.
    fn call_read_voices(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.talk.voices_asked, true) {
            return;
        }
        let voice = &self.config.voice;
        let configured = piper_configured(voice);
        let binary = voice.piper_binary.clone();
        let model = voice.piper_model.clone();
        self.talk.piper_check = Some((binary.clone(), model.clone(), false));
        // The offscreen list is a bundled fixture. Make it available before
        // the first scripted click, without scheduling a device scan.
        if cfg!(feature = "offscreen") {
            *self.talk.voices.borrow_mut() = Some(crate::voice::turns::installed_voices());
            return;
        }
        // An older device scan must never replace a newer result.
        self.talk.voices = std::rc::Rc::default();
        let shared = self.talk.voices.clone();
        cx.spawn(async move |this, cx| {
            let (voices, check) = cx.background_executor().spawn(async move {
                let ready = configured && crate::settings_ui::voice_terms_page::local_voice_ready(&binary, &model);
                (crate::voice::turns::installed_voices(), (binary, model, ready))
            }).await;
            this.update(cx, |this, cx| {
                if !std::rc::Rc::ptr_eq(&shared, &this.talk.voices) {
                    return;
                }
                *shared.borrow_mut() = Some(voices);
                this.talk.piper_check = Some(check);
                let now = this.call_clock();
                this.call_gear_refresh(now, cx);
            })
            .ok();
        })
        .detach();
    }
}

#[cfg(test)]
mod persistence {
    use super::selection::{PIPER, changes};
    use crate::config::Config;
    use crate::config_edit::{Pick, apply};

    #[test]
    fn changing_the_call_source_round_trips_the_actual_voice_profile() {
        let mut text = String::from(
            "[voice]\nspeech_service_enabled = true\nspeech_service_port = 6166\nspeech_service_model = 'reader'\n\
             speech_service_voice = 'warm'\npiper_binary = '/opt/bin/render'\npiper_model = '/data/alto.onnx'\n\
             subscription_voice = 'tone-83'\nspeech_voice = 'lost'\n"
        );
        let mut expected = Config::parse(&text).unwrap().voice;
        for token in ["device-λ", PIPER, "", PIPER, "device-λ"] {
            let picks = changes(token, expected.speech_service_enabled, !expected.piper_disabled, true, true, |id| id == "device-λ").unwrap();
            let edits = picks.iter().flat_map(Pick::changes).collect::<Vec<_>>();
            text = apply(&text, &edits).unwrap();
            expected.speech_service_enabled = false;
            expected.piper_disabled = token != PIPER;
            if token != PIPER {
                expected.speech_voice = token.into();
            }
            assert_eq!(Config::parse(&text).unwrap().voice, expected);
        }
    }
}
