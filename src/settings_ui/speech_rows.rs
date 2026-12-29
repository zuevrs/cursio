//! The voice that reads a reply, on the Dictation page: which installed voice, how fast, and a `Try` that says a short sample with both (`voice::sample`), so that what is chosen can be heard
//! where it is chosen. The same two choices read a spoken conversation and a passage that is read aloud, and nothing else listens to them.
//!
//! Nothing here is a dummy: the voices are the ones that this Mac has installed (asked once, off the window's thread; on a PC, the ones that Windows lists), the pace is the one that the synthesizer is given, and a voice that the
//! file names and the Mac no longer has says so in its row, with the Mac's own voice reading until it is chosen again (a PC's own voice, on a PC). The sample is a thing apart: it asks no agent, sends and types nothing,
//! opens no microphone, and a spoken conversation that is on keeps the voice (the sample says so and is not said).

use super::*;
use crate::voice::sample::{self, Sample, Wrong};
use crate::voice::turns::{NoVoice, Voice, installed_voices};
use std::cell::{Cell, RefCell};
use std::time::Duration;

pub(super) enum RealtimeHint { Off, Live, Detail(String, bool) }

// A saved loopback address is not evidence that a compatible peer answered.
pub(super) fn realtime_hint(voice: &config::VoiceConfig) -> RealtimeHint {
    if voice.realtime_port == 0 && voice.realtime_model.is_empty() && voice.realtime_voice.is_empty() {
        return RealtimeHint::Off;
    }
    let title = tr!("Realtime");
    #[cfg(target_os = "macos")]
    {
        use crate::voice::turns::realtime::{Status, status};
        let model = &voice.realtime_model;
        match status(voice) {
            Status::Live => RealtimeHint::Live,
            Status::Checked => RealtimeHint::Detail(format!("{title} · {model} · {}", tr!("Ready")), false),
            Status::Connecting => RealtimeHint::Detail(format!("{title} · {model} · {}", tr!("Connecting")), false),
            Status::Unchecked => RealtimeHint::Detail(format!("{title} · {model} · {}", tr!("Not checked yet")), false),
            Status::Invalid => {
                let check = if !voice.on_device || crate::speech::providers::input(voice) != crate::speech::providers::Provider::System {
                    tr!("Live system recognition")
                } else if voice.realtime_port == 0 { tr!("Enter a port from 1 to 65535") }
                else { tr!("Model ID") };
                RealtimeHint::Detail(format!("{title} · {} · {check}", tr!("Voice unavailable")), true)
            }
            Status::Failed => RealtimeHint::Detail(format!("{title} · {model} · {}", tr!("Disconnected")), true),
        }
    }
    #[cfg(not(target_os = "macos"))]
    RealtimeHint::Detail(format!("{title} · {}", tr!("Not available on Windows")), true)
}

/// The row of the installed voice and the sample of it.
pub(super) const VOICE_TITLE: &str = tr_const!("Voice");
pub(super) const VOICE_ABOUT: &str = tr_const!("Your Mac reads other languages.");
const VOICE_ABOUT_PC: &str = tr_const!("Windows reads other languages.");
pub(super) const VOICE_WORDS: &str = "piper engine call language subscription voice speak speech read aloud reply say tts speaker installed accent siri try sample listen hear conversation";
/// The row of the pace.
pub(super) const SPEED_TITLE: &str = tr_const!("Speaking speed");
pub(super) const SPEED_ABOUT: &str = tr_const!("For voice calls and for Read aloud");
pub(super) const SPEED_WORDS: &str = "speed rate pace fast slow speak speech voice talk faster slower";

/// How often a sample that is being said is asked whether it is over.
const WATCH: Duration = Duration::from_millis(200);

/// What the page holds of the voice that reads a reply while it is open.
#[derive(Default)]
pub(super) struct Live {
    /// The installed voices, once they have been asked for.
    voices: RefCell<Option<Vec<Voice>>>,
    /// The voices were asked for (they are asked for once, the first time the rows are drawn).
    asked: Cell<bool>,
    /// The sample that is being said.
    sample: Option<Sample>,
    lookup: Option<sample::Lookup>,
    inventory: RefCell<Option<Task<()>>>,
    /// What the last `Try` could not do.
    refused: Option<Wrong>,
    /// The task that watches the sample to its end.
    watching: Option<Task<()>>,
}

use crate::voice::sample::catalog;

/// The short name inside a voice's id (`com.apple.voice.compact.en-US.Samantha` is `Samantha`; the id of a voice of Windows is the place of its token, `...\\Voices\\Tokens\\TTS_MS_EN-US_ZIRA_11.0`,
/// and its name is what follows the last backslash), for a voice that is named in the file and not installed any more.
fn short_name(id: &str) -> &str {
    if let Some((_, name)) = id.rsplit_once('\\') {
        return if name.is_empty() { id } else { name };
    }
    id.rsplit('.').next().filter(|name| !name.is_empty()).unwrap_or(id)
}

/// The choices of the list of voices: the Mac's own first, then the installed ones (the language of the window first), and the one that the file names where it is not among them, as what it is.
pub(crate) fn options_of(voices: &[Voice], chosen: &str) -> Vec<(SharedString, String)> {
    let mut options = vec![(SharedString::from(tr!("System")), String::new())];
    let ours = if crate::i18n::english() { "en" } else { "ru" };
    options.extend(catalog::available(voices, ours).into_iter().map(|(label, id)| (SharedString::from(label), id)));
    if !chosen.is_empty() && !options.iter().any(|(_, id)| id == chosen) {
        options.push((SharedString::from(format!("{} ({})", short_name(chosen), tr!("Not installed").to_lowercase())), chosen.to_string()));
    }
    options
}

/// Whether the voice that the file names is one that this Mac has not: only said when the list of voices is known and the file names one.
pub(super) fn is_gone(voices: Option<&[Voice]>, chosen: &str) -> bool {
    !chosen.trim().is_empty() && voices.is_some() && catalog::current(voices, chosen).is_empty()
}

/// The line under Reply voice when nothing is to be told: how a voice is used, in the words of the system that the window is on.
pub(super) fn voice_about() -> &'static str {
    if mac_only::windows_here() { VOICE_ABOUT_PC } else { VOICE_ABOUT }
}

/// What a sample that could not be said says, in the words of the row.
fn refused_words(why: &Wrong) -> String {
    match why {
        Wrong::Busy => tr!("A voice call has the voice now").to_string(),
        Wrong::Voice(NoVoice::Language(language)) =>
            tr_f!("No voice for {language}. Choose another voice.", language = language),
        Wrong::Voice(NoVoice::Failed(why)) if !why.is_empty() => why.clone(),
        Wrong::Voice(_) if mac_only::windows_here() => tr!("This PC has no voice to speak with").to_string(),
        Wrong::Voice(_) => tr!("This Mac has no voice to speak with").to_string(),
    }
}

impl SettingsView {
    /// The two rows: the installed voice with its `Try`, and the pace. The voices are asked for the first time they are drawn, and the saved choice is kept while they load.
    pub(super) fn speech_rows(&self, cx: &mut Context<Self>) -> [Item; 2] {
        let voice = &self.config.voice;
        let local = reply_engine(voice) != ReplyEngine::System;
        if !local {
            self.speech_read(cx);
        }
        let known = self.speech.voices.borrow().clone();
        let saved = voice.speech_voice.trim();
        let picker = if is_gone(known.as_deref(), saved) {
            let expected = saved.to_owned();
            let restore = widgets::button("voice-system-restore", tr!("System"), Kind::Secondary, self.theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if this.config.voice.speech_voice.trim() == expected && reply_engine(&this.config.voice) == ReplyEngine::System {
                        this.pick(Pick::SpeechVoice(String::new()), cx);
                    }
                }));
            div().child(named(restore, || "voice-system-restore".to_owned()))
        } else {
            let options = options_of(known.as_deref().unwrap_or_default(), "");
            let ids: Vec<_> = options.iter().map(|(_, id)| id.clone()).collect();
            let current = saved.to_owned();
            let view = cx.weak_entity();
            let theme = self.theme;
            let lead = Rc::new(move |index: usize| -> AnyElement {
                let Some(id) = ids.get(index).filter(|id| id.as_str() != current.as_str()).cloned() else {
                    return div().into_any_element();
                };
                let view = view.clone();
                let expected = current.clone();
                let button = controls::small_button(("voice-audition", index), assets::PLAY, theme)
                    .tip(tr!("Preview without saving"), None)
                    .on_click(move |_: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        let _ = view.update(cx, |this, cx| {
                            if this.config.voice.speech_voice.trim() == expected.as_str() {
                                this.speech_audition(id.clone(), cx);
                            }
                        });
                    });
                named(button, move || format!("voice-audition-{index}")).into_any_element()
            });
            let menu = self.choices_led("voice-speech-voice", options, saved.to_string(), Pick::SpeechVoice, Some(lead), cx);
            div().child(if known.is_some() { named(menu, || "voice-audition-ready".to_string()) } else { menu })
        };
        let playing = self.speech.sample.is_some() || self.speech.lookup.is_some();
        let label = if playing { tr!("Stop") } else { tr!("Test") };
        let try_it = named(
            widgets::button("voice-speech-try", label, Kind::Secondary, self.theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.speech_try(cx))),
            || "voice-speech-try".to_string(),
        );
        let control = div().flex().flex_wrap().items_center().gap(px(controls::SM))
            .children((!local).then_some(picker))
            .when(local, |control| {
                let edit = crate::controls::chip("voice-edit-local", tr!("Piper"), self.theme)
                    .icon(assets::CHEVRON_DOWN).on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
                        if !view.expanded_advanced.contains(dictation_page::MORE_ID) {
                            view.toggle_advanced(dictation_page::MORE_ID, window, cx);
                        }
                    }));
                control.child(named(edit, || "voice-edit-local".into()))
            }).child(try_it);
        #[cfg(target_os = "macos")]
        let control = {
            use crate::voice::turns::realtime;
            control.when(matches!(realtime::status(voice), realtime::Status::Failed), |row| {
                let retry = widgets::button("voice-realtime-retry", tr!("Retry"), Kind::Secondary, self.theme)
                    .on_click(cx.listener(|view, _: &ClickEvent, _, cx| {
                        let Some(check) = realtime::retry(&view.config.voice) else { return };
                        let work = cx.background_executor().spawn(async move { check() });
                        cx.spawn(async move |this, cx| {
                            work.await;
                            let _ = this.update(cx, |_, cx| cx.notify());
                        }).detach();
                        cx.notify();
                    }));
                row.child(named(retry, || "voice-realtime-retry".into()))
            })
        };
        let control = if self.speech.refused.is_some() {
            named(control, || "voice-speech-refused".to_string())
        } else if playing {
            named(control, || "voice-speech-playing".to_string())
        } else {
            control
        };
        let hint = Some(self.speech_hint());
        let speed = self.segments_said(
            "voice-speech-rate",
            &[(tr_const!("Slow"), config::SpeechRate::Slow), (tr_const!("Normal"), config::SpeechRate::Normal), (tr_const!("Fast"), config::SpeechRate::Fast)],
            voice.speech_rate,
            Pick::SpeechRate,
            cx,
        );
        [
            self.calm_told(VOICE_TITLE, hint, VOICE_WORDS, control),
            self.calm_row(calm::Row::new(SPEED_TITLE).hint(SPEED_ABOUT).words(SPEED_WORDS), speed),
        ]
    }

    /// The line under `Reply voice`: what a press just found when it could not say the sample, else how to replace a missing voice, and the rest of the time how a voice is used.
    pub(super) fn speech_hint(&self) -> (String, Hsla) {
        let known = self.speech.voices.borrow();
        let config = &self.config.voice;
        let saved = config.speech_voice.trim();
        let direct = realtime_hint(config);
        if self.speech.refused.is_none() && let RealtimeHint::Detail(hint, refused) = &direct {
            return (hint.clone(), if *refused { self.theme.warn } else { self.theme.text_dim });
        }
        let fallback = |words: &str| (format!("{} · {words}", short_name(saved)), self.theme.warn);
        match &self.speech.refused {
            Some(Wrong::Voice(NoVoice::Failed(message))) if !message.is_empty() => (message.clone(), self.theme.warn),
            Some(Wrong::Voice(_)) if reply_engine(config) == ReplyEngine::Piper =>
                (tr!("Piper failed. Check the executable and model or select System").to_string(), self.theme.warn),
            Some(Wrong::Voice(NoVoice::Unavailable)) if known.as_deref().is_some_and(|list| !list.is_empty()) =>
                (tr!("Voice unavailable. Select System or try again").to_string(), self.theme.warn),
            Some(why) => (refused_words(why), self.theme.warn),
            None if reply_engine(&self.config.voice) == ReplyEngine::Piper => {
                let name = std::path::Path::new(&self.config.voice.piper_model).file_stem().unwrap_or_default().to_string_lossy();
                let info = if matches!(direct, RealtimeHint::Live) {
                    tr_f!("Piper · {info}", info = tr!("Direct audio uses the model’s voice"))
                } else { name.into_owned() };
                (info, self.theme.text_dim)
            }
            None if reply_engine(&self.config.voice) == ReplyEngine::Incomplete =>
                (tr!("Piper configuration incomplete").to_string(), self.theme.warn),
            None if is_gone(known.as_deref(), saved) => fallback(tr!("Voice unavailable. Select System or try again")),
            None if known.as_deref().is_some_and(<[_]>::is_empty) => (tr!("No system voices found").to_string(), self.theme.warn),
            None if matches!(direct, RealtimeHint::Live) =>
                (tr!("Preview uses your device. Calls use the model’s voice.").to_string(), self.theme.text_dim),
            None => (format!("{} · {} · {}", tr!(voice_about()), tr!("Realtime"), tr!("Not set")), self.theme.text_dim),
        }
    }

    /// Whether a sample is being said.
    #[cfg(test)]
    pub(super) fn speech_is_playing(&self) -> bool {
        self.speech.sample.is_some()
    }

    /// The installed voices are asked for, once, off the window's thread: the list shows what it knows until they are in.
    fn speech_read(&self, cx: &mut Context<Self>) {
        if self.speech.asked.replace(true) {
            return;
        }
        let task = cx.spawn(async move |this, cx| {
            let voices = cx.background_executor().spawn(async move { installed_voices() }).await;
            this.update(cx, |view, cx| {
                let result = view.speech.lookup.take().and_then(|lookup| {
                    lookup.finish(&view.config.voice, &view.speech_language(), &voices)
                });
                *view.speech.voices.borrow_mut() = Some(voices);
                if let Some(result) = result {
                    view.speech_result(result, cx);
                }
                cx.notify();
            }).ok();
        });
        drop(self.speech.inventory.replace(Some(task)));
    }

    /// The language that the sample is told it is for: the one that dictation listens in, and the window's own where that is the system's.
    fn speech_language(&self) -> String {
        let code = self.test_language_code();
        if code.trim().is_empty() { (if crate::i18n::english() { "en" } else { "ru" }).to_string() } else { code }
    }

    /// `Try`: a short sample is said with the voice and the pace that are chosen, where a conversation is not using the voice.
    pub(super) fn speech_try(&mut self, cx: &mut Context<Self>) {
        if self.speech.lookup.is_some() || self.speech.sample.is_some() {
            self.speech_stop(cx);
            return;
        }
        let config = &self.config.voice;
        let language = self.speech_language();
        if reply_engine(config) == ReplyEngine::System && !config.speech_voice.trim().is_empty() {
            let request = sample::Lookup::begin(config, language);
            self.speech_scan(request, cx);
            return;
        }
        if reply_engine(config) == ReplyEngine::System && self.speech.voices.borrow().is_some() {
            self.speech.asked.set(false);
            self.speech_read(cx);
        }
        let result = sample::play_config(config, &language, None);
        self.speech_result(result, cx);
    }

    fn speech_audition(&mut self, id: String, cx: &mut Context<Self>) {
        if reply_engine(&self.config.voice) != ReplyEngine::System {
            return;
        }
        self.speech_stop(cx);
        let lookup = sample::Lookup::audition(&self.config.voice, self.speech_language(), id);
        self.speech_scan(lookup, cx);
    }

    fn speech_scan(&mut self, request: Result<sample::Lookup, Wrong>, cx: &mut Context<Self>) {
        match request {
            Ok(lookup) => {
                self.speech.lookup = Some(lookup);
                self.speech.refused = None;
                self.speech.asked.set(false);
                self.speech_read(cx);
                cx.notify();
            }
            Err(why) => self.speech_result(Err(why), cx),
        }
    }

    fn speech_result(&mut self, result: Result<Sample, Wrong>, cx: &mut Context<Self>) {
        match result {
            Ok(said) => {
                self.speech.sample = Some(said);
                self.speech.refused = None;
                self.speech_watch(cx);
            }
            Err(why) => {
                self.reset_piper_check();
                self.speech.sample = None;
                self.speech.refused = Some(why);
            }
        }
        cx.notify();
    }

    /// `Stop`: the sample is cut and the voice is let go of.
    pub(super) fn speech_stop(&mut self, cx: &mut Context<Self>) {
        self.speech.lookup = None;
        self.speech.sample = None;
        self.speech.refused = None;
        self.speech.watching = None;
        cx.notify();
    }

    /// The page is left or the window goes: a sample that is being said is cut and no word of an old refusal stays for the next visit.
    pub(super) fn speech_leave(&mut self, cx: &mut Context<Self>) {
        self.reset_piper_check();
        drop(self.speech.inventory.take());
        self.speech.asked.set(false);
        if self.speech.lookup.is_some() || self.speech.sample.is_some() || self.speech.refused.is_some() || self.speech.watching.is_some() {
            self.speech_stop(cx);
        }
    }

    /// The sample is asked whether it is over until it is, so that the button says `Try` again by itself.
    fn speech_watch(&mut self, cx: &mut Context<Self>) {
        self.speech.watching = Some(cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(WATCH).await;
            match this.update(cx, |this, cx| this.speech_ticked(cx)) {
                Ok(true) => {}
                _ => break,
            }
        }));
    }

    /// One look at the sample: whether it goes on.
    pub(super) fn speech_ticked(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(sample) = &self.speech.sample else { return false };
        let config = &self.config.voice;
        if !sample.matches_config(config) {
            self.speech_stop(cx);
            return false;
        }
        match sample.poll() {
            Ok(false) => return true,
            Err(why) => {
                self.reset_piper_check();
                self.speech.refused = Some(why);
            }
            Ok(true) => {}
        }

        self.speech.sample = None;
        cx.notify();
        false
    }
}

#[cfg(test)]
mod tests;
